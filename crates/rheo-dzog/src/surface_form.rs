//! One surface-form record and compiler (F2.1).
//!
//! A material p-set is radiance *and* form. This module compiles the observed
//! material/appearance record (and legacy `SeedMaterial` fallback) into one
//! deterministic [`SurfaceForm`] table row consumed by architecture, observed
//! surfaces, objects and actors. No renderer role/style enum enters the form:
//! spectral bands, anisotropy, relief, roughness, coverage, appearance face
//! and provenance are data.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::observed_world::{
    AppearanceFace, AppearanceRecord, MaterialAppearance, ObservedMaterial, ObservedWorld,
    SpatialFormStats,
};
use crate::provenance::{Origin, ProducerRelation, ProvenanceRecord};

/// Schema string carried by serialized surface-form tables.
pub const SURFACE_FORM_SCHEMA: &str = "rheo-surface-form/1";

/// Versioned serialization envelope for one compiled surface-form table.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SurfaceFormDocument {
    pub schema: String,
    pub forms: Vec<SurfaceForm>,
}

impl SurfaceFormDocument {
    pub fn new(forms: Vec<SurfaceForm>) -> Self {
        Self {
            schema: SURFACE_FORM_SCHEMA.into(),
            forms,
        }
    }

    pub fn from_world(world: &ObservedWorld) -> Self {
        Self::new(SurfaceForm::table_from_world(world))
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.schema != SURFACE_FORM_SCHEMA {
            return Err(format!(
                "surface form schema {:?} is not {SURFACE_FORM_SCHEMA}",
                self.schema
            ));
        }
        for (index, form) in self.forms.iter().enumerate() {
            form.validate()
                .map_err(|error| format!("surface form row {index}: {error}"))?;
        }
        Ok(())
    }

    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        serde_json::to_vec(self).map_err(|error| format!("surface form encode: {error}"))
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let document: Self = serde_json::from_slice(bytes)
            .map_err(|error| format!("surface form decode: {error}"))?;
        document.validate()?;
        Ok(document)
    }

    pub fn digest(&self) -> Result<[u8; 32], String> {
        Ok(Sha256::digest(self.encode()?).into())
    }
}

/// One compiled material/form row. `seed` is the stable procedural phase for
/// this material identity; `appearance` owns face/UV/atlas/mip precedence.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SurfaceForm {
    pub albedo: [f32; 3],
    pub roughness: f32,
    pub metallic: f32,
    pub emission: f32,
    pub form: u32,
    pub form_scale: f32,
    pub spatial: SpatialFormStats,
    pub appearance: AppearanceRecord,
    pub coverage: f32,
    pub confidence: f32,
    pub seed: u32,
    pub provenance: ProvenanceRecord,
}

fn surface_seed(slot: u16, albedo: [f32; 3], form: u32) -> u32 {
    // FNV-1a over the material identity; deterministic across processes.
    let mut hash = 0x811c_9dc5u32;
    let mut feed = |bytes: &[u8]| {
        for &byte in bytes {
            hash ^= byte as u32;
            hash = hash.wrapping_mul(0x0100_0193);
        }
    };
    feed(&slot.to_le_bytes());
    feed(&form.to_le_bytes());
    for value in albedo {
        feed(&value.to_bits().to_le_bytes());
    }
    hash
}

fn hash32(mut value: u32) -> u32 {
    value ^= value >> 16;
    value = value.wrapping_mul(0x7feb_352d);
    value ^= value >> 15;
    value = value.wrapping_mul(0x846c_a68b);
    value ^ value >> 16
}

fn unit_hash(value: u32) -> f32 {
    (hash32(value) & 0x00ff_ffff) as f32 / 16_777_215.0
}

impl SurfaceForm {
    /// Compile a current observed material p-set (v2 detail present).
    pub fn from_observed_material(slot: u16, material: &ObservedMaterial) -> Self {
        let appearance = material.appearance.as_ref();
        let detail = appearance.cloned().unwrap_or_else(|| MaterialAppearance {
            metallic: 0.0,
            emission: 0.0,
            spatial_form: SpatialFormStats {
                roughness: material.roughness,
                ..SpatialFormStats::default()
            },
            coverage: 1.0,
            confidence: 1.0,
            provenance: ProvenanceRecord::new(
                Origin::Unknown,
                ProducerRelation::ObservedEvidence,
                0,
            ),
            appearance: AppearanceRecord::observed_reflectance(1.0, slot),
            prior_spatial_form: None,
        });
        SurfaceForm {
            albedo: material.albedo,
            roughness: material.roughness,
            metallic: detail.metallic,
            emission: detail.emission,
            form: material.form,
            form_scale: detail.spatial_form.periodicity_scale,
            spatial: detail.spatial_form,
            appearance: detail.appearance,
            coverage: detail.coverage,
            confidence: detail.confidence,
            seed: surface_seed(slot, material.albedo, material.form),
            provenance: detail.provenance,
        }
    }

    /// Compile an inferred/seed material (no observed page detail). The face
    /// is always `Reflectance` and provenance is explicit.
    pub fn from_seed_material(
        slot: u16,
        material: &crate::implicate::SeedMaterial,
        provenance: ProvenanceRecord,
    ) -> Self {
        SurfaceForm {
            albedo: material.albedo,
            roughness: material.roughness,
            metallic: 0.0,
            emission: 0.0,
            form: material.form,
            form_scale: 0.0,
            spatial: SpatialFormStats {
                roughness: material.roughness,
                ..SpatialFormStats::default()
            },
            // An inferred form owns no observed page or atlas slot.
            appearance: AppearanceRecord::observed_reflectance(0.0, 0),
            coverage: 0.0,
            confidence: 0.0,
            seed: surface_seed(slot, material.albedo, material.form),
            provenance,
        }
    }

    /// Compile one complete table from the observed world record.
    pub fn table_from_world(world: &ObservedWorld) -> Vec<SurfaceForm> {
        world
            .materials
            .iter()
            .enumerate()
            .map(|(index, material)| {
                Self::from_observed_material(index.min(u16::MAX as usize) as u16, material)
            })
            .collect()
    }

    /// Stable digest of a compiled table (schema + rows, little-endian safe
    /// through the canonical JSON encoding).
    pub fn table_digest(forms: &[SurfaceForm]) -> Result<[u8; 32], String> {
        SurfaceFormDocument::new(forms.to_vec()).digest()
    }

    /// The observed atlas page this form may sample, if its provenance and
    /// coverage permit one. Inferred/unknown forms own no observed page.
    pub fn observed_page_slot(&self) -> Option<u16> {
        (self.provenance.origin.writes_evidence() && self.appearance.coverage > 0.0)
            .then_some(self.appearance.atlas_slot)
    }

    /// Observed radiance pages live only on observed provenance. Inferred
    /// surfaces carry de-lit reflectance form and never claim a radiance page.
    pub fn validate(&self) -> Result<(), String> {
        if self
            .albedo
            .iter()
            .any(|value| !value.is_finite() || !(0.0..=1.0).contains(value))
        {
            return Err("surface form albedo is invalid".into());
        }
        if !self.roughness.is_finite()
            || !(0.0..=1.0).contains(&self.roughness)
            || !self.metallic.is_finite()
            || !(0.0..=1.0).contains(&self.metallic)
            || !self.emission.is_finite()
            || self.emission < 0.0
            || !self.form_scale.is_finite()
            || self.form_scale < 0.0
            || !self.coverage.is_finite()
            || !(0.0..=1.0).contains(&self.coverage)
            || !self.confidence.is_finite()
            || !(0.0..=1.0).contains(&self.confidence)
        {
            return Err("surface form scalar field is invalid".into());
        }
        self.spatial.validate()?;
        self.appearance.validate()?;
        self.provenance.validate()?;
        if !self.provenance.origin.writes_evidence()
            && self.appearance.face == AppearanceFace::Radiance
        {
            return Err("inferred surface form cannot carry an observed radiance face".into());
        }
        Ok(())
    }

    /// Deterministic band-limited synthesis prior for this compiled form.
    /// A residual pass compares this prediction with the source measurement
    /// and folds the difference back into the observed reflectance row.
    pub fn predicted_spatial(&self) -> SpatialFormStats {
        let mut state = self.seed
            ^ self.form.wrapping_mul(0x9e37_79b9)
            ^ self.form_scale.to_bits().rotate_left(7);
        let mut next = || {
            state = state.wrapping_add(0x9e37_79b9);
            unit_hash(state)
        };
        let noise: [f32; 4] = std::array::from_fn(|_| next());
        let form_band = (self.form as usize) % 4;
        let mut band_energy = [0.0f32; 4];
        for (index, energy) in band_energy.iter_mut().enumerate() {
            let basis = if index == form_band { 0.48 } else { 0.17 };
            let measured_hint = self.spatial.band_energy[index].clamp(0.0, 1.0);
            *energy = (0.45 * basis + 0.35 * measured_hint + 0.20 * noise[index]).max(0.0);
        }
        let total: f32 = band_energy.iter().sum();
        if total > 1.0e-6 {
            for energy in &mut band_energy {
                *energy /= total;
            }
        }
        let form_unit = (self.form % 11) as f32 / 10.0;
        let edge_density = (0.025 + 0.10 * form_unit + 0.035 * noise[0]).clamp(0.0, 1.0);
        let contrast = (0.06 + 0.22 * form_unit + 0.08 * noise[1]).clamp(0.0, 1.0);
        let roughness = (0.30 + 0.30 * form_unit + 0.15 * noise[2]).clamp(0.05, 0.95);
        let relief = (0.45 * edge_density + 0.55 * roughness).clamp(0.0, 1.0);
        let orientation_anisotropy =
            ((noise[3] * 2.0 - 1.0) * 2.0 + (form_unit * 2.0 - 1.0) * 0.8).clamp(-4.0, 4.0);
        let scale = if self.form_scale.is_finite() && self.form_scale > 0.0 {
            self.form_scale
        } else if self.spatial.periodicity_scale.is_finite()
            && self.spatial.periodicity_scale > 0.0
        {
            self.spatial.periodicity_scale
        } else {
            (4 + (self.form % 5) * 4) as f32 / 320.0
        };
        let periodicity_scale = (scale * (0.8 + 0.4 * noise[0])).clamp(0.0, 1.0);
        let component_size_mean =
            (0.008 + 0.035 * noise[1] + 0.5 * periodicity_scale * periodicity_scale)
                .clamp(0.0, 1.0);
        SpatialFormStats {
            band_energy,
            orientation_anisotropy,
            edge_density,
            contrast,
            periodicity_scale,
            component_size_mean,
            relief,
            roughness,
        }
    }

    /// Dominant band index (`0..4` coarse -> fine), if any band is measured.
    pub fn dominant_band(&self) -> Option<usize> {
        let (mut best, mut value) = (None, 0.0f32);
        for (index, energy) in self.spatial.band_energy.iter().copied().enumerate() {
            if energy > value {
                best = Some(index);
                value = energy;
            }
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::implicate::{MAX_SEED_MATERIALS, SeedMaterial};
    use crate::observed_world::{
        MaterialMergePolicy, OBSERVED_WORLD_SCHEMA, ObjectDetail, ObservedFeature, ObservedRegion,
        RegionSupport, SupportSpace, observed_evidence_provenance,
    };

    fn material(form: u32) -> ObservedMaterial {
        ObservedMaterial {
            albedo: [0.3, 0.4, 0.5],
            roughness: 0.42,
            form,
            weight: 0.5,
            support_count: 12,
            merged_from: 0,
            appearance: Some(MaterialAppearance {
                metallic: 0.25,
                emission: 0.1,
                spatial_form: SpatialFormStats {
                    band_energy: [0.1, 0.2, 0.5, 0.2],
                    orientation_anisotropy: -0.4,
                    edge_density: 0.2,
                    contrast: 0.3,
                    periodicity_scale: 0.025,
                    component_size_mean: 0.02,
                    relief: 0.4,
                    roughness: 0.42,
                },
                coverage: 0.8,
                confidence: 0.7,
                provenance: ProvenanceRecord::new(
                    Origin::Observed,
                    ProducerRelation::ObservedEvidence,
                    0,
                ),
                appearance: AppearanceRecord::observed_reflectance(0.8, 5),
                prior_spatial_form: None,
            }),
        }
    }

    #[test]
    fn compiler_is_deterministic_and_preserves_form_provenance_and_ownership() {
        let left = SurfaceForm::from_observed_material(5, &material(9));
        let right = SurfaceForm::from_observed_material(5, &material(9));
        assert_eq!(left, right);
        left.validate().unwrap();
        assert_eq!(left.form, 9);
        assert_eq!(left.dominant_band(), Some(2));
        assert_eq!(left.appearance.atlas_slot, 5);
        assert_eq!(left.provenance.origin, Origin::Observed);
        assert_eq!(left.coverage, 0.8);
        let other_slot = SurfaceForm::from_observed_material(6, &material(9));
        assert_ne!(left.seed, other_slot.seed);
        let other_form = SurfaceForm::from_observed_material(5, &material(1));
        assert_ne!(left.seed, other_form.seed);
    }

    #[test]
    fn legacy_material_without_detail_is_labelled_unknown_not_observed() {
        let mut legacy = material(9);
        legacy.appearance = None;
        let form = SurfaceForm::from_observed_material(2, &legacy);
        form.validate().unwrap();
        assert_eq!(form.provenance.origin, Origin::Unknown);
        assert_eq!(form.appearance.face, AppearanceFace::Reflectance);
        assert_eq!(form.coverage, 1.0);
    }

    #[test]
    fn predicted_spatial_form_is_deterministic_band_prior_from_identity() {
        let form = SurfaceForm::from_observed_material(5, &material(9));
        let first = form.predicted_spatial();
        let second = form.predicted_spatial();
        assert_eq!(first, second);
        first.validate().unwrap();
        let band_sum: f32 = first.band_energy.iter().sum();
        assert!((band_sum - 1.0).abs() < 1.0e-4, "band sum {band_sum}");
        assert!(first.roughness >= 0.05 && first.roughness <= 0.95);
        assert!(first.relief >= 0.0 && first.relief <= 1.0);
        let mut other_form = form;
        other_form.form = 1;
        assert_ne!(first, other_form.predicted_spatial());
        let mut other_seed = form;
        other_seed.seed ^= 1;
        assert_ne!(first, other_seed.predicted_spatial());
    }

    #[test]
    fn inferred_surface_cannot_claim_observed_radiance_face() {
        let seed_material = SeedMaterial {
            albedo: [0.2, 0.2, 0.2],
            roughness: 0.8,
            form: 0,
            weight: 1.0,
        };
        let mut form = SurfaceForm::from_seed_material(
            0,
            &seed_material,
            ProvenanceRecord::inferred_closure(0),
        );
        form.validate().unwrap();
        form.appearance.face = AppearanceFace::Radiance;
        assert!(form.validate().unwrap_err().contains("radiance face"));
    }

    fn observed_material(
        form: u32,
        roughness: f32,
        scale: f32,
        albedo: [f32; 3],
        emission: f32,
        slot: u16,
        coverage: f32,
    ) -> ObservedMaterial {
        ObservedMaterial {
            albedo,
            roughness,
            form,
            weight: 1.0,
            support_count: 4,
            merged_from: 0,
            appearance: Some(MaterialAppearance {
                metallic: 0.0,
                emission,
                spatial_form: SpatialFormStats {
                    band_energy: [0.1, 0.2, 0.3, 0.4],
                    orientation_anisotropy: 0.2,
                    edge_density: 0.3,
                    contrast: 0.25,
                    periodicity_scale: scale,
                    component_size_mean: 0.04,
                    relief: 0.5,
                    roughness,
                },
                coverage,
                confidence: 0.8,
                provenance: ProvenanceRecord::new(
                    Origin::Observed,
                    ProducerRelation::ObservedEvidence,
                    0,
                ),
                appearance: AppearanceRecord::observed_reflectance(coverage, slot),
                prior_spatial_form: None,
            }),
        }
    }

    fn test_world(
        materials: Vec<ObservedMaterial>,
        features: Vec<ObservedFeature>,
    ) -> ObservedWorld {
        let count = materials.len();
        ObservedWorld {
            schema: OBSERVED_WORLD_SCHEMA.into(),
            frame_count: 1,
            valid_frames: 1,
            unknown_frames: 0,
            unknown_fraction: 0.0,
            dropped_frames: [0; 4],
            chronology: vec![0],
            regions: vec![ObservedRegion {
                id: 0,
                materials: [0, 0, 0, 0],
                forms: [9; 4],
                wall_form: 9,
                weight: 1.0,
                support_count: 1,
                confidence: 0.8,
                extent: [1.0; 3],
                aspect: 1.0,
                openness: 0.1,
                ceiling_openness: 0.1,
                aperture: 0.1,
                portal_width: 0.1,
                light: [0.4, 0.2],
                features_by_support: [0; 3],
                max_feature_emission: 0.0,
                contact: [u16::MAX; 4],
                contact_weights: [0.0; 4],
                support: Some(RegionSupport {
                    support_space: SupportSpace::Planar,
                    surface_patches: Vec::new(),
                    support_materials: [0, 0, 0],
                    feature_refs: Vec::new(),
                    floor_level: None,
                    ceiling_level: None,
                    sky_openness: 0.1,
                    portal: None,
                    plane_family: [0.0, 0.0, 1.0],
                    provenance: observed_evidence_provenance(),
                }),
            }],
            materials,
            features,
            contacts: Vec::new(),
            merge_policy: MaterialMergePolicy {
                budget: MAX_SEED_MATERIALS,
                requested: count,
                retained: count,
                merged: 0,
                strategy: "test".into(),
            },
            provenance: Origin::Observed,
            residual: None,
        }
    }

    #[test]
    fn serialization_round_trip_and_schema_version_are_enforced() {
        let form = SurfaceForm::from_observed_material(5, &material(9));
        form.validate().unwrap();
        let json = serde_json::to_string(&form).unwrap();
        let decoded: SurfaceForm = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, form);
        decoded.validate().unwrap();
        for field in [
            "\"albedo\"",
            "\"roughness\"",
            "\"metallic\"",
            "\"emission\"",
            "\"form\"",
            "\"form_scale\"",
            "\"spatial\"",
            "\"appearance\"",
            "\"coverage\"",
            "\"confidence\"",
            "\"seed\"",
            "\"provenance\"",
        ] {
            assert!(json.contains(field), "serialized surface form missing {field}");
        }
        let document = SurfaceFormDocument::new(vec![form]);
        assert_eq!(document.schema, SURFACE_FORM_SCHEMA);
        let encoded = document.encode().unwrap();
        let back = SurfaceFormDocument::decode(&encoded).unwrap();
        assert_eq!(back, document);
        assert_eq!(back.digest().unwrap(), document.digest().unwrap());
        // Unknown/legacy schema strings are refused, never reinterpreted.
        let mut versioned: serde_json::Value = serde_json::from_slice(&encoded).unwrap();
        versioned["schema"] = serde_json::Value::String("rheo-surface-form/0".into());
        let bytes = serde_json::to_vec(&versioned).unwrap();
        let error = SurfaceFormDocument::decode(&bytes).unwrap_err();
        assert!(error.contains("schema"), "{error}");
        let mut invalid = document.clone();
        invalid.forms[0].roughness = 2.0;
        assert!(invalid.validate().is_err());
    }

    #[test]
    fn appearance_atlas_mip_and_sample_ownership_is_provenance_gated() {
        let mut source = material(9);
        let expected = AppearanceRecord {
            face: AppearanceFace::Radiance,
            coverage: 0.65,
            uv_u: [0.8, 0.1, 0.0],
            uv_v: [-0.1, 0.9, 0.0],
            atlas_owner: 2,
            atlas_slot: 11,
            mip_owner: 3,
            sample_before_form: true,
        };
        {
            let detail = source.appearance.as_mut().unwrap();
            detail.appearance = expected;
            detail.provenance =
                ProvenanceRecord::new(Origin::Observed, ProducerRelation::ObservedEvidence, 4);
        }
        let form = SurfaceForm::from_observed_material(11, &source);
        form.validate().unwrap();
        assert_eq!(form.appearance, expected);
        assert_eq!(form.observed_page_slot(), Some(11));
        // Mirrored evidence is still observed-support provenance.
        let mut mirrored = form;
        mirrored.provenance.origin = Origin::Mirrored;
        mirrored.validate().unwrap();
        assert_eq!(mirrored.observed_page_slot(), Some(11));
        // Inferred forms own no observed page and cannot claim radiance.
        let mut inferred = form;
        inferred.provenance.origin = Origin::Inferred;
        assert_eq!(inferred.observed_page_slot(), None);
        assert!(inferred.validate().unwrap_err().contains("radiance face"));
        inferred.appearance.face = AppearanceFace::Reflectance;
        inferred.validate().unwrap();
        // Legacy material without v2 detail is labelled Unknown, not Observed.
        let mut legacy = material(9);
        legacy.appearance = None;
        let legacy_form = SurfaceForm::from_observed_material(2, &legacy);
        legacy_form.validate().unwrap();
        assert_eq!(legacy_form.provenance.origin, Origin::Unknown);
        assert_eq!(legacy_form.appearance.face, AppearanceFace::Reflectance);
        assert_eq!(legacy_form.observed_page_slot(), None);
        // Seed/inferred forms synthesize reflectance data with no page.
        let seed = SeedMaterial {
            albedo: [0.25, 0.25, 0.25],
            roughness: 0.8,
            form: 10,
            weight: 1.0,
        };
        let inferred_seed = SurfaceForm::from_seed_material(
            7,
            &seed,
            ProvenanceRecord::inferred_closure(0),
        );
        inferred_seed.validate().unwrap();
        assert_eq!(inferred_seed.appearance.face, AppearanceFace::Reflectance);
        assert_eq!(inferred_seed.appearance.coverage, 0.0);
        assert_eq!(inferred_seed.observed_page_slot(), None);
        assert_eq!(inferred_seed.form, 10);
        assert_eq!(inferred_seed.roughness, 0.8);
    }

    #[test]
    fn merged_world_table_preserves_per_material_form_roughness_scale_and_carriers() {
        let materials = vec![
            observed_material(1, 0.31, 0.12, [0.2, 0.3, 0.4], 0.0, 5, 0.8),
            observed_material(9, 0.62, 0.34, [0.4, 0.35, 0.3], 0.0, 6, 0.7),
            observed_material(10, 0.47, 0.56, [0.5, 0.5, 0.5], 0.2, 7, 0.9),
        ];
        let features = vec![
            ObservedFeature {
                region: 0,
                support: 1,
                material: 2,
                anchor: [0.0, 0.5],
                half_extent: [0.1, 0.2],
                emission: 0.0,
                weight: 1.0,
                support_count: 8,
                confidence: 0.8,
                provenance: observed_evidence_provenance(),
                object: Some(ObjectDetail::default()),
                track: None,
            },
            ObservedFeature {
                region: 0,
                support: 0,
                material: 0,
                anchor: [0.1, 0.2],
                half_extent: [0.05, 0.05],
                emission: 0.0,
                weight: 0.5,
                support_count: 4,
                confidence: 0.6,
                provenance: observed_evidence_provenance(),
                object: Some(ObjectDetail::default()),
                track: None,
            },
        ];
        let world = test_world(materials, features);
        world.validate().unwrap();
        let table = SurfaceForm::table_from_world(&world);
        assert_eq!(table.len(), 3);
        assert_eq!(table[0].form, 1);
        assert!((table[0].roughness - 0.31).abs() < 1.0e-6);
        assert!((table[0].form_scale - 0.12).abs() < 1.0e-6);
        assert_eq!(table[1].form, 9);
        assert!((table[1].roughness - 0.62).abs() < 1.0e-6);
        assert!((table[1].form_scale - 0.34).abs() < 1.0e-6);
        // Door material is preserved on the feature carrier, not collapsed to
        // form 0 / decal or fixed fallback values.
        assert_eq!(table[2].form, 10);
        assert!((table[2].roughness - 0.47).abs() < 1.0e-6);
        assert!((table[2].form_scale - 0.56).abs() < 1.0e-6);
        assert!((table[2].emission - 0.2).abs() < 1.0e-6);
        for (index, form) in table.iter().enumerate() {
            form.validate().unwrap();
            assert!((form.roughness - 0.75).abs() > 1.0e-3, "row {index} lost roughness");
            assert_ne!(form.form, 0, "row {index} lost material form");
        }
        let seeds: std::collections::BTreeSet<u32> =
            table.iter().map(|form| form.seed).collect();
        assert_eq!(seeds.len(), table.len());
        for feature in &world.features {
            let form = &table[feature.material as usize];
            assert_eq!(form.appearance, world.materials[feature.material as usize]
                .appearance
                .as_ref()
                .unwrap()
                .appearance);
        }
    }

    #[test]
    fn material_identity_seed_and_table_digest_are_stable_and_sensitive() {
        let a = SurfaceForm::from_observed_material(5, &material(9));
        assert_eq!(a.seed, 0xf1ba_0485, "stable material identity seed");
        let again = SurfaceForm::from_observed_material(5, &material(9));
        assert_eq!(again.seed, a.seed);
        assert_ne!(SurfaceForm::from_observed_material(6, &material(9)).seed, a.seed);
        assert_ne!(SurfaceForm::from_observed_material(5, &material(1)).seed, a.seed);
        let table = vec![
            a,
            SurfaceForm::from_observed_material(6, &material(1)),
        ];
        let digest = SurfaceForm::table_digest(&table).unwrap();
        assert_eq!(SurfaceForm::table_digest(&table).unwrap(), digest);
        let document = SurfaceFormDocument::new(table.clone());
        assert_eq!(document.digest().unwrap(), digest);
        let encoded = document.encode().unwrap();
        assert_eq!(
            SurfaceFormDocument::decode(&encoded).unwrap().digest().unwrap(),
            digest
        );
        let mut changed = table.clone();
        changed[0].seed ^= 1;
        assert_ne!(SurfaceForm::table_digest(&changed).unwrap(), digest);
        let mut reordered = table.clone();
        reordered.swap(0, 1);
        assert_ne!(SurfaceForm::table_digest(&reordered).unwrap(), digest);
        // table_from_world rows use the same stable material identity.
        let world = test_world(
            vec![material(9), material(1)],
            Vec::new(),
        );
        let world_table = SurfaceForm::table_from_world(&world);
        assert_eq!(world_table[0].seed, SurfaceForm::from_observed_material(0, &material(9)).seed);
        assert_eq!(
            world_table,
            SurfaceFormDocument::from_world(&world).forms
        );
        assert_eq!(
            SurfaceForm::table_digest(&world_table).unwrap(),
            SurfaceFormDocument::from_world(&world).digest().unwrap()
        );
    }
}
