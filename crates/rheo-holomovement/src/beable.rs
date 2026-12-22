//! HM7 conditional beables, limit cycles and shared-present interventions.
//!
//! One excitation field lives on the shared pre-space contact complex. Its
//! evolution is a single Hermitian Cayley propagator driven by the contact
//! matrix; there are no per-object timers or actor-type branches. Contact
//! edits (doors/apertures/tears) and capture/fission are changes to the same
//! state, and counterfactual branches share an immutable present snapshot.

use std::collections::BTreeMap;

use crate::complex::{Complex, ComplexMatrix};
use crate::clock::HolomovementClock;
use crate::prespace::{PreSpaceComplex, RegionId};
use crate::propagator::ContinuousGenerator;

/// Localized excitation amplitudes over pre-space regions (conditional beable
/// support). Probability is `|ψ_i|²`; phase gradients and contact weights give
/// the guidance current.
#[derive(Clone, Debug, PartialEq)]
pub struct BeableExcitation {
    pub amplitudes: BTreeMap<RegionId, Complex>,
}

impl BeableExcitation {
    pub fn new(complex: &PreSpaceComplex, amplitudes: BTreeMap<RegionId, Complex>) -> Result<Self, String> {
        complex.validate()?;
        if amplitudes.is_empty() {
            return Err("beable excitation has empty support".into());
        }
        for (region, amplitude) in &amplitudes {
            if !complex.regions.contains_key(region) {
                return Err("beable excitation references an unknown region".into());
            }
            if !amplitude.is_finite() {
                return Err("beable excitation amplitude is not finite".into());
            }
        }
        let excitation = Self { amplitudes };
        if excitation.norm_sq() <= 1.0e-15 {
            return Err("beable excitation has zero probability mass".into());
        }
        Ok(excitation)
    }

    pub fn norm_sq(&self) -> f64 {
        self.amplitudes.values().map(|value| value.norm_sq()).sum()
    }

    pub fn probability(&self, region: RegionId) -> f64 {
        self.amplitudes
            .get(&region)
            .map_or(0.0, |value| value.norm_sq())
    }

    pub fn normalize(&mut self) -> Result<(), String> {
        let norm = self.norm_sq().sqrt();
        if norm <= 1.0e-15 {
            return Err("cannot normalize zero-probability excitation".into());
        }
        for value in self.amplitudes.values_mut() {
            *value = value.scale(1.0 / norm);
        }
        Ok(())
    }

    /// Discrete probability/guidance current between two regions:
    /// `J_ab = Im(conj(ψ_a) C_ab ψ_b)`. Positive current flows a -> b.
    pub fn current(&self, complex: &PreSpaceComplex, a: RegionId, b: RegionId) -> Result<f64, String> {
        if !complex.regions.contains_key(&a) || !complex.regions.contains_key(&b) {
            return Err("current references an unknown region".into());
        }
        let psi_a = self.amplitudes.get(&a).copied().unwrap_or(Complex::ZERO);
        let psi_b = self.amplitudes.get(&b).copied().unwrap_or(Complex::ZERO);
        let contact = complex.contact.get(a, b);
        let value = psi_a.conj() * contact * psi_b;
        Ok(value.im)
    }

    /// Preferred outgoing contact neighbor from the measured current; ties
    /// break by contact norm and region id, never by actor/game role.
    pub fn guidance_neighbor(
        &self,
        complex: &PreSpaceComplex,
        region: RegionId,
    ) -> Result<Option<RegionId>, String> {
        if !complex.regions.contains_key(&region) {
            return Err("guidance references an unknown region".into());
        }
        let mut best: Option<(f64, f64, RegionId)> = None;
        for neighbor in complex.contact.neighbors(region) {
            let current = self.current(complex, region, neighbor)?;
            let contact = complex.contact.get(region, neighbor).norm();
            let key = (current.abs(), contact, neighbor);
            if best.is_none_or(|(best_current, best_contact, best_region)| {
                key.0 > best_current + 1.0e-12
                    || ((key.0 - best_current).abs() <= 1.0e-12
                        && (key.1 > best_contact + 1.0e-12
                            || ((key.1 - best_contact).abs() <= 1.0e-12
                                && key.2 < best_region)))
            }) {
                best = Some(key);
            }
        }
        Ok(best.map(|(_, _, region)| region))
    }

    /// Fuse excitations on two regions (capture: both occupations combine into
    /// one localized excitation with conserved probability).
    pub fn capture(&mut self, target: RegionId, captured: RegionId) -> Result<(), String> {
        if target == captured {
            return Err("capture requires two distinct regions".into());
        }
        if !self.amplitudes.contains_key(&target) || !self.amplitudes.contains_key(&captured) {
            return Err("capture regions are not both in excitation support".into());
        }
        let before = self.norm_sq();
        let a = self.amplitudes.get(&captured).copied().unwrap_or(Complex::ZERO);
        let b = self.amplitudes.get(&target).copied().unwrap_or(Complex::ZERO);
        let phase = if b.norm_sq() > 1.0e-15 {
            b.scale(1.0 / b.norm())
        } else if a.norm_sq() > 1.0e-15 {
            a.scale(1.0 / a.norm())
        } else {
            Complex::ONE
        };
        self.amplitudes
            .insert(target, phase.scale((a.norm_sq() + b.norm_sq()).sqrt()));
        self.amplitudes.remove(&captured);
        let after = self.norm_sq();
        if (before - after).abs() > 1.0e-9 {
            return Err("capture did not conserve probability mass".into());
        }
        Ok(())
    }

    /// Fission: split probability/phase mass from `region` onto an existing
    /// adjacent region, conserving total mass and relative phase.
    pub fn fission(&mut self, region: RegionId, child: RegionId, fraction: f64) -> Result<(), String> {
        if region == child || !fraction.is_finite() || !(0.0..=0.5).contains(&fraction) {
            return Err("fission requires distinct regions and fraction in [0, 0.5]".into());
        }
        let source = self
            .amplitudes
            .get(&region)
            .copied()
            .ok_or_else(|| "fission source is not in excitation support".to_string())?;
        if source.norm_sq() <= 1.0e-15 {
            return Err("fission source has zero probability mass".into());
        }
        let child_amp = source.scale(fraction.sqrt());
        let source_amp = source.scale((1.0 - fraction).sqrt());
        self.amplitudes.insert(region, source_amp);
        self.amplitudes.entry(child).or_insert(Complex::ZERO);
        let existing = self.amplitudes.get(&child).copied().unwrap_or(Complex::ZERO);
        self.amplitudes.insert(child, existing + child_amp);
        Ok(())
    }
}

/// One shared-present core state: pre-space complex, excitation and one clock.
#[derive(Clone, Debug, PartialEq)]
pub struct SharedBeableState {
    pub complex: PreSpaceComplex,
    pub excitation: BeableExcitation,
    pub clock: HolomovementClock,
}

impl SharedBeableState {
    pub fn new(
        complex: PreSpaceComplex,
        excitation: BeableExcitation,
        clock: HolomovementClock,
    ) -> Result<Self, String> {
        complex.validate()?;
        if !excitation.amplitudes.keys().all(|region| complex.regions.contains_key(region)) {
            return Err("shared beable state excitation is outside pre-space".into());
        }
        Ok(Self {
            complex,
            excitation,
            clock,
        })
    }

    /// Edit a contact weight (door/aperture/tear/impact) on the one complex.
    pub fn intervene_contact(
        &mut self,
        a: RegionId,
        b: RegionId,
        weight: Complex,
    ) -> Result<(), String> {
        if a == b || !complex_has_regions(&self.complex, a, b) || !weight.is_finite() {
            return Err("contact intervention is invalid".into());
        }
        self.complex.contact.set(a, b, weight)?;
        self.complex.contact.set(b, a, weight.conj())?;
        Ok(())
    }

    /// Apply one shared-clock step `ψ' = T ψ` using the Hermitian contact
    /// generator `H_ij = (C_ij + conj(C_ji))/2` and the Cayley propagator.
    pub fn step(&mut self) -> Result<(), String> {
        let ids = self.complex.region_ids();
        let n = ids.len();
        let mut rows = vec![vec![Complex::ZERO; n]; n];
        for (row, from) in ids.iter().enumerate() {
            for (col, to) in ids.iter().enumerate() {
                let forward = self.complex.contact.get(*from, *to);
                let reverse = self.complex.contact.get(*to, *from);
                rows[row][col] = (forward + reverse.conj()).scale(0.5);
            }
        }
        let matrix = ComplexMatrix::from_rows(&rows)?;
        let generator = ContinuousGenerator::new(matrix)?;
        let propagator = generator.cayley_propagator(self.clock.dt())?;
        let state: Vec<Complex> = ids
            .iter()
            .map(|region| self.excitation.amplitudes.get(region).copied().unwrap_or(Complex::ZERO))
            .collect();
        let evolved = propagator.unfold(&state)?;
        for (region, value) in ids.iter().zip(evolved) {
            if value.norm_sq() > 1.0e-15 {
                self.excitation.amplitudes.insert(*region, value);
            } else {
                self.excitation.amplitudes.remove(region);
            }
        }
        self.clock.advance_one()?;
        Ok(())
    }

    /// Branch from the exact shared present (same complex/excitation/clock);
    /// the edited branch diverges only after its own subsequent steps.
    pub fn branch_with_contact_edit(
        &self,
        a: RegionId,
        b: RegionId,
        weight: Complex,
    ) -> Result<(Self, Self), String> {
        let present = self.clone();
        let mut edited = self.clone();
        edited.intervene_contact(a, b, weight)?;
        Ok((present, edited))
    }

    pub fn digest(&self) -> Result<String, String> {
        self.complex.digest()
    }
}

fn complex_has_regions(complex: &PreSpaceComplex, a: RegionId, b: RegionId) -> bool {
    complex.regions.contains_key(&a) && complex.regions.contains_key(&b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::order::OrderHierarchy;
    use crate::prespace::{RegionChart, Provenance};
    use crate::prespace::PSet;

    fn two_region_complex(contact: Complex) -> PreSpaceComplex {
        let regions = vec![
            RegionChart {
                id: RegionId(0),
                scale: 0,
                rank: 1,
                measure: 1.0,
                boundary: Vec::new(),
                provenance: Provenance::Observed,
                uncertainty: 0.0,
            },
            RegionChart {
                id: RegionId(1),
                scale: 0,
                rank: 1,
                measure: 1.0,
                boundary: Vec::new(),
                provenance: Provenance::Inferred,
                uncertainty: 0.1,
            },
        ];
        let mut pset = PSet::new(1).unwrap();
        pset.set(RegionId(0), vec![Complex::ONE]).unwrap();
        pset.set(RegionId(1), vec![Complex::ONE]).unwrap();
        let mut contacts = crate::prespace::ContactMatrix::new();
        contacts.set(RegionId(0), RegionId(1), contact).unwrap();
        contacts.set(RegionId(1), RegionId(0), contact.conj()).unwrap();
        PreSpaceComplex::new(
            regions,
            pset,
            contacts,
            vec![OrderHierarchy::from_samples(&[0.0, 1.0, 2.0], 2).unwrap()],
        )
        .unwrap()
    }

    #[test]
    fn current_guidance_and_contact_intervention_guide_the_shared_beable() {
        let complex = two_region_complex(Complex::new(0.5, 0.8));
        let mut amplitudes = BTreeMap::new();
        amplitudes.insert(RegionId(0), Complex::ONE);
        amplitudes.insert(RegionId(1), Complex::new(0.0, 0.5));
        let excitation = BeableExcitation::new(&complex, amplitudes).unwrap();
        let current = excitation.current(&complex, RegionId(0), RegionId(1)).unwrap();
        assert!(current.abs() > 1.0e-9);
        let neighbor = excitation.guidance_neighbor(&complex, RegionId(0)).unwrap();
        assert_eq!(neighbor, Some(RegionId(1)));
        let clock = HolomovementClock::new(0.1).unwrap();
        let mut state = SharedBeableState::new(complex, excitation, clock).unwrap();
        let before = state.excitation.norm_sq();
        state.step().unwrap();
        assert!((state.excitation.norm_sq() - before).abs() < 1.0e-9);
        assert_eq!(state.clock.tick(), 1);
        let present_digest = state.digest().unwrap();
        let present_excitation = state.excitation.clone();
        let (mut baseline, mut edited) = state
            .branch_with_contact_edit(RegionId(0), RegionId(1), Complex::new(0.2, -0.4))
            .unwrap();
        assert_eq!(baseline.digest().unwrap(), present_digest);
        assert_eq!(edited.excitation, present_excitation);
        assert_eq!(edited.clock, baseline.clock);
        edited.step().unwrap();
        baseline.step().unwrap();
        assert_ne!(baseline.excitation, edited.excitation);
    }

    #[test]
    fn capture_and_fission_conserve_probability_mass() {
        let complex = two_region_complex(Complex::ONE);
        let mut amplitudes = BTreeMap::new();
        amplitudes.insert(RegionId(0), Complex::new(0.6, 0.0));
        amplitudes.insert(RegionId(1), Complex::new(0.0, 0.8));
        let mut excitation = BeableExcitation::new(&complex, amplitudes).unwrap();
        let mass = excitation.norm_sq();
        excitation.capture(RegionId(0), RegionId(1)).unwrap();
        assert!((excitation.norm_sq() - mass).abs() < 1.0e-9);
        excitation.fission(RegionId(0), RegionId(1), 0.25).unwrap();
        assert!((excitation.norm_sq() - mass).abs() < 1.0e-9);
        assert!(excitation.probability(RegionId(1)) > 0.0);
    }
}
