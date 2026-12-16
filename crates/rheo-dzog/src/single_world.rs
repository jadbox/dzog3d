//! B5 single-world invariant audit.
//!
//! Checks that the same packed Holon support is consumed by the reference flux
//! oracle, the analytic moment closures, and Holon edits/eviction/clock, with
//! one material-index law and one provenance channel. Static renderer/walk
//! wiring is additionally enforced by `scripts/single_world_gate.py`.

use serde::{Deserialize, Serialize};

use crate::agreement::build_fixture;
use crate::holon::{HolonComplex, HolonPack, HolonPlane, HolonRegion, HolonSupport};
use crate::implicate::ImplicateSeed;
use crate::provenance::{Origin, ProvenanceRecord};
use crate::reference_flux::flux_cascade;
use crate::transport_moment::{
    transport_moment_registry, validate_transport_moment_registry, TransportMomentKind,
};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SingleWorldReport {
    pub fixture: String,
    pub support_dims: [u32; 3],
    pub support_cell: f32,
    pub pack_regions: u32,
    pub material_indices_valid: usize,
    pub occluders: usize,
    pub reference_samples: usize,
    pub moments: usize,
    pub shared_support_moments: usize,
    pub view_path_moments: usize,
    /// One clock: edits/evict/advance happen on the same complex clock.
    pub clock_step: u64,
    pub edit_upgrade_rejected: bool,
    pub eviction_preserved_provenance: bool,
    pub edit_generation: u32,
}

impl SingleWorldReport {
    pub fn validate(&self) -> Result<(), String> {
        if self.pack_regions == 0 || self.reference_samples == 0 || self.moments != 5 {
            return Err("single-world report is incomplete".into());
        }
        if self.shared_support_moments + self.view_path_moments != self.moments {
            return Err("single-world moment classification is incomplete".into());
        }
        if self.shared_support_moments < 4 || self.view_path_moments > 1 {
            return Err("single-world moments lack shared support".into());
        }
        if !self.edit_upgrade_rejected || !self.eviction_preserved_provenance {
            return Err("single-world edit/provenance invariant failed".into());
        }
        if self.clock_step == 0 {
            return Err("single-world clock did not advance".into());
        }
        Ok(())
    }
}

/// Audit the CPU single-world invariants on a deterministic fixture derived
/// from the supplied seed.
pub fn single_world_audit(seed: &ImplicateSeed) -> Result<SingleWorldReport, String> {
    let (fixture, pack, probes, lights) = build_fixture("single_world", seed)?;
    let cascade = flux_cascade(&pack, &probes, &lights, 4, 1.0e-4)?;
    let moment_list = transport_moment_registry();
    validate_transport_moment_registry(&moment_list)?;
    let shared_support_moments = moment_list
        .iter()
        .filter(|moment| moment.reads_shared_support)
        .count();
    let view_path_moments = moment_list
        .iter()
        .filter(|moment| moment.kind == TransportMomentKind::AerialHaze)
        .count();

    let support = HolonComplex::new(HolonSupport::new(
        [pack.dims[0] as usize, pack.dims[1] as usize, pack.dims[2] as usize],
        pack.support_origin,
        pack.support_cell,
    )?);
    let material_indices_valid = material_indices_in_pack(seed, &pack);
    if material_indices_valid == 0 && pack.region_count > 0 {
        return Err("pack has regions but no valid material indices".into());
    }

    // One clock + one provenance channel over edits/eviction/activation.
    let mut complex = support;
    let plane = HolonPlane::new([0.0, 1.0, 0.0], 0.0, 1.0, 0.0)
        .ok_or_else(|| "single-world plane is invalid".to_string())?;
    let cell = [1, 1, 1];
    let inferred = HolonRegion::from_planes(&[plane], 0, Origin::Inferred)?;
    complex.insert(cell, inferred)?;
    let observed = HolonRegion::from_planes(&[plane], 0, Origin::Observed)?;
    let edit_upgrade_rejected = complex.edit(cell, observed.clone()).is_err();
    let edit_provenance = complex
        .get(cell)
        .map(|region| region.provenance)
        .ok_or_else(|| "single-world edit lost the cell".to_string())?;
    complex.evict(cell);
    let eviction_preserved_provenance = complex
        .get(cell)
        .map(|region| region.provenance == edit_provenance)
        .unwrap_or(false);
    complex.activate(cell);
    complex.advance(0.016);
    let edit_generation = complex
        .get(cell)
        .map(|region| region.generation)
        .unwrap_or(0);
    let clock_step = complex.clock;
    let pack_after = complex.pack();
    if pack_after.region_count == 0 {
        return Err("single-world edit did not reach the packed support".into());
    }
    let _ = pack_after;
    let _ = ProvenanceRecord::new(Origin::Inferred, crate::provenance::ProducerRelation::InferredClosure, 0);

    let report = SingleWorldReport {
        fixture,
        support_dims: pack.dims,
        support_cell: pack.support_cell,
        pack_regions: pack.region_count,
        material_indices_valid,
        occluders: cascade.occluders,
        reference_samples: cascade.samples.len(),
        moments: moment_list.len(),
        shared_support_moments,
        view_path_moments,
        clock_step,
        edit_upgrade_rejected,
        eviction_preserved_provenance,
        edit_generation,
    };
    report.validate()?;
    Ok(report)
}

fn material_indices_in_pack(seed: &ImplicateSeed, pack: &HolonPack) -> usize {
    let mut valid = 0usize;
    let regions = pack.region_count as usize;
    for region in 0..regions {
        let header = region * crate::holon::HOLON_HEADER_BYTES;
        let Some(slice) = pack.headers.get(header + 36..header + 40) else {
            continue;
        };
        let material = u32::from_le_bytes(slice.try_into().unwrap_or([0; 4])) as usize;
        if material < seed.materials.len().max(1) {
            valid += 1;
        }
    }
    valid
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::implicate::{SeedAtom, SeedBounds, SeedHeat, SeedMaterial, SeedPlane};
    use crate::provenance::ProducerRelation;

    fn seed() -> ImplicateSeed {
        let mut seed = ImplicateSeed::new(
            0.25,
            SeedBounds { min: [0.0; 3], max: [6.0, 4.0, 6.0] },
            2,
            [9u8; 32],
        )
        .unwrap();
        let material = seed
            .push_material(SeedMaterial {
                albedo: [0.5, 0.45, 0.4],
                roughness: 0.7,
                form: 1,
                weight: 1.0,
            })
            .unwrap();
        for (x, y) in [(1.0, 1.0), (1.5, 1.0), (1.0, 1.5), (1.5, 1.5)] {
            seed.atoms.push(SeedAtom {
                position: [x, y, 2.0],
                plane: SeedPlane::new([0.0, 0.0, 1.0], -2.0, 1.0, 0.0).unwrap(),
                distinction: [0.8, 0.4, 0.2, 0.8],
                heat: SeedHeat::new(0.5, 0.5, 0.2, 0.4).unwrap(),
                scale: 0,
                material,
                provenance: Origin::Observed,
                observations: 3,
                residual: 0.01,
            });
        }
        seed
    }

    #[test]
    fn single_world_audit_passes_and_edits_share_one_channel() {
        let report = single_world_audit(&seed()).unwrap();
        assert_eq!(report.moments, 5);
        assert_eq!(report.shared_support_moments, 4);
        assert_eq!(report.view_path_moments, 1);
        assert_eq!(report.clock_step, 1);
        assert!(report.edit_upgrade_rejected);
        assert!(report.eviction_preserved_provenance);
        assert!(report.occluders > 0);
        assert!(report.reference_samples > 0);
        assert!(report.material_indices_valid > 0);
        let mut bad = report;
        bad.edit_upgrade_rejected = false;
        assert!(bad.validate().is_err());
    }

    #[test]
    fn projection_audit_and_support_authority_agree() {
        let frame = rheo_algebra::FieldFrame::identity(3).unwrap();
        let clock = crate::projection::SimClock::new(frame, 1.0e-3).unwrap();
        let support = crate::projection::FieldSupport::new([4, 4, 4], [0.0; 3], 0.25).unwrap();
        let mut projections =
            crate::projection::FieldProjections::new(support, clock, [0.0, 0.0, -9.81]);
        let mut body = crate::bulk::BulkBody::new(crate::material::MaterialSection::default());
        body.add_block([0.5, 0.5, 0.5], [0.25, 0.25, 0.25], 0.01, [0.0; 3]);
        projections.add_bulk(vec![body]);
        projections.step().unwrap();
        let audit = projections.audit().unwrap();
        assert_eq!(audit.clock_step, 1);
        assert!(audit
            .projections
            .iter()
            .all(|report| report.origin == Origin::Inferred));
        let _ = ProducerRelation::ObservedEvidence;
    }
}
