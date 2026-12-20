//! Holomovement seed record and observer projection operators (HM6 core).
//!
//! The seed is the invertible/canonical record of the pre-space complex, its
//! observation boundary data and any active whole/field sectors. A generator
//! writes it; observers project measured channels from the same p-set state.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::complex::Complex;
use crate::field_functional::ModeFieldFunctional;
use crate::prespace::{PSet, PreSpaceComplex, Provenance, RegionId};
use crate::whole::WholeChart;

pub const HOLOMOVEMENT_SEED_SCHEMA: &str = "rheo-holomovement-seed/1";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObservationOperator {
    pub id: u64,
    pub frame_index: u64,
    /// Region measurement weights (dual pairing coefficients).
    pub region_weights: Vec<(RegionId, Complex)>,
    pub mask_fraction: f64,
    pub provenance: Provenance,
}

impl ObservationOperator {
    pub fn new(
        id: u64,
        frame_index: u64,
        region_weights: Vec<(RegionId, Complex)>,
        mask_fraction: f64,
        provenance: Provenance,
    ) -> Result<Self, String> {
        if region_weights.is_empty() {
            return Err("observation operator needs at least one region weight".into());
        }
        if region_weights
            .iter()
            .any(|(_, weight)| !weight.is_finite())
        {
            return Err("observation region weight is not finite".into());
        }
        if !mask_fraction.is_finite() || !(0.0..=1.0).contains(&mask_fraction) {
            return Err("observation mask fraction is outside [0, 1]".into());
        }
        Ok(Self {
            id,
            frame_index,
            region_weights,
            mask_fraction,
            provenance,
        })
    }

    /// Dual-pairing projection of one p-set channel: `Σ_i w_i e_i^p`.
    pub fn project_channel(&self, pset: &PSet, channel: usize) -> Result<Complex, String> {
        if channel >= pset.channels {
            return Err(format!(
                "p-set channel {channel} is outside {} channels",
                pset.channels
            ));
        }
        let mut sum = Complex::ZERO;
        for (region, weight) in &self.region_weights {
            let values = pset
                .values(*region)
                .ok_or_else(|| format!("observation references unknown region {region:?}"))?;
            sum += *weight * values[channel];
        }
        Ok(sum)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HolomovementSeed {
    pub schema: String,
    pub pre_space: PreSpaceComplex,
    pub observations: Vec<ObservationOperator>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub whole: Option<WholeChart>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<ModeFieldFunctional>,
}

impl HolomovementSeed {
    pub fn new(
        pre_space: PreSpaceComplex,
        observations: Vec<ObservationOperator>,
        whole: Option<WholeChart>,
        field: Option<ModeFieldFunctional>,
    ) -> Result<Self, String> {
        let seed = Self {
            schema: HOLOMOVEMENT_SEED_SCHEMA.to_string(),
            pre_space,
            observations,
            whole,
            field,
        };
        seed.validate()?;
        Ok(seed)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.schema != HOLOMOVEMENT_SEED_SCHEMA {
            return Err(format!(
                "holomovement seed schema {:?} is not {HOLOMOVEMENT_SEED_SCHEMA}",
                self.schema
            ));
        }
        self.pre_space.validate()?;
        let regions: BTreeSet<RegionId> = self.pre_space.regions.keys().copied().collect();
        let mut ids = BTreeSet::new();
        for observation in &self.observations {
            let mut seen = BTreeSet::new();
            for (region, weight) in &observation.region_weights {
                if !regions.contains(region) {
                    return Err("observation references a region outside pre-space".into());
                }
                if !weight.is_finite() {
                    return Err("observation weight is not finite".into());
                }
                if !seen.insert(*region) {
                    return Err("observation has duplicate region weights".into());
                }
            }
            if !observation.mask_fraction.is_finite()
                || !(0.0..=1.0).contains(&observation.mask_fraction)
                || observation.region_weights.is_empty()
            {
                return Err("observation operator is invalid".into());
            }
            if !ids.insert(observation.id) {
                return Err("duplicate observation id".into());
            }
        }
        if let Some(whole) = &self.whole {
            if whole.norm_sq() <= 1.0e-15 {
                return Err("whole state in seed is zero".into());
            }
        }
        if let Some(field) = &self.field {
            // ModeFieldFunctional is validated on construction; check finite.
            if field.modes.is_empty()
                || field
                    .modes
                    .iter()
                    .any(|mode| !mode.frequency.is_finite() || !mode.alpha.is_finite())
            {
                return Err("field sector in seed is invalid".into());
            }
        }
        Ok(())
    }

    pub fn observation(&self, id: u64) -> Option<&ObservationOperator> {
        self.observations
            .iter()
            .find(|observation| observation.id == id)
    }

    pub fn project_channel(&self, observation_id: u64, channel: usize) -> Result<Complex, String> {
        let observation = self
            .observation(observation_id)
            .ok_or_else(|| format!("observation id {observation_id} not found"))?;
        observation.project_channel(&self.pre_space.p_sets, channel)
    }

    pub fn encode_json(&self) -> Result<String, String> {
        self.validate()?;
        serde_json::to_string(self).map_err(|error| error.to_string())
    }

    pub fn decode_json(text: &str) -> Result<Self, String> {
        let seed: Self = serde_json::from_str(text).map_err(|error| error.to_string())?;
        seed.validate()?;
        Ok(seed)
    }

    pub fn digest(&self) -> Result<String, String> {
        self.validate()?;
        let bytes = serde_json::to_vec(self).map_err(|error| error.to_string())?;
        let mut hasher = Sha256::new();
        hasher.update(bytes);
        Ok(format!("{:x}", hasher.finalize()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::complex::Complex;
    use crate::order::OrderHierarchy;
    use crate::prespace::{
        ContactMatrix, PSet, PreSpaceComplex, Provenance, RegionChart, RegionId,
    };

    fn mini_complex() -> PreSpaceComplex {
        let regions = vec![
            RegionChart {
                id: RegionId(0),
                scale: 0,
                rank: 2,
                measure: 1.0,
                boundary: vec![crate::prespace::BoundaryLink {
                    neighbor: RegionId(1),
                    orientation: 1,
                    measure: 1.0,
                }],
                provenance: Provenance::Observed,
                uncertainty: 0.0,
            },
            RegionChart {
                id: RegionId(1),
                scale: 0,
                rank: 2,
                measure: 1.0,
                boundary: vec![crate::prespace::BoundaryLink {
                    neighbor: RegionId(0),
                    orientation: 1,
                    measure: 1.0,
                }],
                provenance: Provenance::Inferred,
                uncertainty: 0.1,
            },
        ];
        let mut pset = PSet::new(2).unwrap();
        pset.set(RegionId(0), vec![Complex::new(1.0, 0.0), Complex::new(2.0, -1.0)])
            .unwrap();
        pset.set(RegionId(1), vec![Complex::new(0.5, 0.0), Complex::new(-1.0, 0.5)])
            .unwrap();
        let mut contact = ContactMatrix::new();
        contact.set(RegionId(0), RegionId(1), Complex::ONE).unwrap();
        contact.set(RegionId(1), RegionId(0), Complex::ONE).unwrap();
        let orders = vec![OrderHierarchy::from_samples(&[0.0, 1.0, 2.0], 2).unwrap()];
        PreSpaceComplex::new(regions, pset, contact, orders).unwrap()
    }

    #[test]
    fn observation_projects_dual_pairing_channel() {
        let complex = mini_complex();
        let observation = ObservationOperator::new(
            7,
            42,
            vec![
                (RegionId(0), Complex::new(0.5, 0.0)),
                (RegionId(1), Complex::new(0.25, 0.0)),
            ],
            0.8,
            Provenance::Observed,
        )
        .unwrap();
        let projected = observation.project_channel(&complex.p_sets, 0).unwrap();
        assert!((projected - Complex::new(0.625, 0.0)).norm() < 1.0e-12);
        let seed = HolomovementSeed::new(complex, vec![observation], None, None).unwrap();
        assert_eq!(seed.project_channel(7, 0).unwrap(), projected);
        let text = seed.encode_json().unwrap();
        let decoded = HolomovementSeed::decode_json(&text).unwrap();
        assert_eq!(seed.digest().unwrap(), decoded.digest().unwrap());
        assert!(seed.project_channel(99, 0).is_err());
    }

    #[test]
    fn unknown_region_or_duplicate_observation_is_rejected() {
        let complex = mini_complex();
        let bad = ObservationOperator::new(
            1,
            0,
            vec![(RegionId(9), Complex::ONE)],
            0.5,
            Provenance::Observed,
        )
        .unwrap();
        assert!(HolomovementSeed::new(complex.clone(), vec![bad], None, None).is_err());
        let obs = ObservationOperator::new(
            2,
            0,
            vec![(RegionId(0), Complex::ONE)],
            0.5,
            Provenance::Observed,
        )
        .unwrap();
        assert!(HolomovementSeed::new(complex, vec![obs.clone(), obs], None, None).is_err());
    }
}
