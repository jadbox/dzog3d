//! One material projection: elastic, plastic, damage.
//!
//! Bulk solids, thin shells, and contacts read the same `MaterialSection`.
//! This is the small-strain uniaxial projection: a monotonic loading path
//! returns stress, accumulated plastic strain, dissipated work, and damage.
//! A dent is plastic strain; a fracture is damage reaching 1 (support removal);
//! neither is scripted.

use crate::material::MaterialSection;

/// The state carried along a loading path.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UniaxialState {
    pub stress: f32,
    /// The strain this state was last stepped with: the measurement a
    /// calibration reads, independent of the caller's sampling.
    pub strain: f32,
    pub plastic_strain: f32,
    /// Dissipated plastic work per unit volume (J/m³).
    pub dissipation: f32,
    /// 0 = intact, 1 = failed.
    pub damage: f32,
    pub failed: bool,
}

impl UniaxialState {
    pub fn step(&mut self, material: &MaterialSection, strain: f32) {
        self.strain = strain;
        let youngs = material.youngs_modulus().max(1.0e-6);
        let previous = self.stress;
        let trial = youngs * (strain - self.plastic_strain);
        // Tension yields and damages; compression is carried elastically. The
        // sign test is the loading relation, not a material type.
        let flow = material.yield_stress() + material.damage.hardening * self.plastic_strain;
        if trial > flow && strain > 0.0 {
            let increment = (trial - flow) / (youngs + material.damage.hardening);
            self.plastic_strain += increment;
            self.stress = youngs * (strain - self.plastic_strain);
            let work = 0.5 * (previous.max(0.0) + self.stress.max(0.0)) * increment;
            self.dissipation += work.max(0.0);
            if material.damage.fracture_energy > 0.0 {
                self.damage =
                    (self.dissipation / material.damage.fracture_energy).clamp(0.0, 1.0);
            }
        } else {
            self.stress = trial;
        }
        if self.damage >= 1.0 {
            self.failed = true;
            self.stress = 0.0;
        }
    }
}

/// One step of the uniaxial projection from rest.
pub fn uniaxial(material: &MaterialSection, strain: f32) -> UniaxialState {
    let mut state = UniaxialState::default();
    state.step(material, strain);
    state
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(bulk: f32, shear: f32, yield_strain: f32, hardening: f32, energy: f32) -> MaterialSection {
        MaterialSection {
            stiffness: bulk,
            damage: crate::material::MaterialDamage {
                shear,
                yield_strain,
                hardening,
                fracture_energy: energy,
                ..Default::default()
            },
            ..MaterialSection::default()
        }
    }

    #[test]
    fn elastic_below_yield_and_plastic_above() {
        let material = solid(10.0e9, 8.0e9, 5.0e-4, 0.0, 1.0e5);
        let youngs = material.youngs_modulus();
        let elastic = uniaxial(&material, 0.5 * 5.0e-4);
        assert!((elastic.stress - youngs * 0.5 * 5.0e-4).abs() < 1.0);
        assert_eq!(elastic.plastic_strain, 0.0);
        let plastic = uniaxial(&material, 5.0 * 5.0e-4);
        assert!(plastic.plastic_strain > 0.0);
        assert!((plastic.stress - material.yield_stress()).abs() < 1.0e-3 * youngs);
    }

    #[test]
    fn damage_accumulates_plastic_work_and_fails() {
        let material = solid(10.0e9, 8.0e9, 5.0e-4, 0.0, 1.0e4);
        let mut state = UniaxialState::default();
        let mut failed_at = None;
        for step in 0..200 {
            state.step(&material, 1.0e-3 + step as f32 * 1.0e-4);
            if state.failed && failed_at.is_none() {
                failed_at = Some(step);
            }
        }
        assert!(failed_at.is_some(), "brittle material did not fail");
        assert_eq!(state.damage, 1.0);
        assert_eq!(state.stress, 0.0);
    }

    #[test]
    fn hardening_carries_more_stress_and_toughness_delays_failure() {
        // Yield and fracture energy are separate record fields: hardening
        // raises the flow stress, toughness delays failure.
        let brittle = solid(10.0e9, 8.0e9, 5.0e-4, 0.0, 1.0e4);
        let ductile = solid(10.0e9, 8.0e9, 5.0e-4, 2.0e9, 1.0e5);
        let strain = 5.0e-3;
        let brittle_state = uniaxial(&brittle, strain);
        let ductile_state = uniaxial(&ductile, strain);
        assert!(ductile_state.stress > brittle_state.stress);
        assert!(brittle_state.failed, "brittle material did not fail");
        assert!(!ductile_state.failed, "tough material failed at the same strain");
        assert!(ductile_state.damage < brittle_state.damage);
    }
}
