//! Deterministic residual re-enfolding on observed supports (F2.3).
//!
//! The source frames are the whole; a material p-set is a prediction of their
//! measured spatial form. One bounded step compares prediction to measurement
//! and folds the residual back into the observed surface record (band energies,
//! anisotropy, edge density, contrast, relief, roughness and albedo mix), never
//! inventing observed radiance for inferred surfaces. Repeated steps converge to
//! the measured form; a fixed step budget keeps the loop cheap and deterministic.

use serde::{Deserialize, Serialize};

use crate::observed_world::{AppearanceFace, ObservedWorld, SpatialFormStats};
use crate::provenance::Origin;
use crate::surface_form::SurfaceForm;

/// Deterministic residual loop configuration.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ResidualConfig {
    pub max_steps: u8,
    pub rate: f32,
    pub tolerance: f32,
}

impl Default for ResidualConfig {
    fn default() -> Self {
        Self {
            max_steps: 4,
            rate: 0.5,
            tolerance: 1.0e-3,
        }
    }
}

impl ResidualConfig {
    pub fn validate(&self) -> Result<(), String> {
        if self.max_steps == 0 || self.max_steps > 32 {
            return Err("residual max_steps is outside 1..=32".into());
        }
        if !self.rate.is_finite() || !(0.0..=1.0).contains(&self.rate) || self.rate == 0.0 {
            return Err("residual rate must be in (0, 1]".into());
        }
        if !self.tolerance.is_finite() || self.tolerance < 0.0 {
            return Err("residual tolerance is invalid".into());
        }
        Ok(())
    }
}

/// One measured material-form target (from source frames per region/support).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct MaterialTarget {
    pub spatial: SpatialFormStats,
    pub albedo: [f32; 3],
    pub weight: f32,
}

/// Result of one residual loop run.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ResidualReport {
    pub schema: String,
    pub steps: usize,
    pub updated_materials: usize,
    pub mean_delta_before: f32,
    pub mean_delta_after: f32,
    pub converged: bool,
    pub skipped_inferred: usize,
    pub skipped_radiance: usize,
}

impl ResidualReport {
    pub fn validate(&self) -> Result<(), String> {
        if self.schema != RESIDUAL_SCHEMA {
            return Err(format!(
                "residual report schema {:?} is not {RESIDUAL_SCHEMA}",
                self.schema
            ));
        }
        if self.steps == 0 || self.steps > 32 {
            return Err("residual report step count is outside 1..=32".into());
        }
        if !self.mean_delta_before.is_finite()
            || self.mean_delta_before < 0.0
            || !self.mean_delta_after.is_finite()
            || self.mean_delta_after < 0.0
        {
            return Err("residual report delta is invalid".into());
        }
        Ok(())
    }
}

pub const RESIDUAL_SCHEMA: &str = "rheo-residual-refine/1";

/// Weighted L1 distance between two measured spatial-form statistics.
pub fn form_delta(a: &SpatialFormStats, b: &SpatialFormStats) -> f32 {
    let mut sum = 0.0f32;
    for index in 0..4 {
        sum += (a.band_energy[index] - b.band_energy[index]).abs();
    }
    sum += (a.orientation_anisotropy - b.orientation_anisotropy).abs() * 0.25;
    sum += (a.edge_density - b.edge_density).abs();
    sum += (a.contrast - b.contrast).abs();
    sum += (a.periodicity_scale - b.periodicity_scale).abs() * 2.0;
    sum += (a.component_size_mean - b.component_size_mean).abs();
    sum += (a.relief - b.relief).abs();
    sum += (a.roughness - b.roughness).abs();
    sum / 11.0
}

fn stat_delta(a: &SpatialFormStats, b: &SpatialFormStats) -> f32 {
    form_delta(a, b)
}

fn blend_f32(from: f32, to: f32, rate: f32, lo: f32, hi: f32) -> f32 {
    (from + (to - from) * rate).clamp(lo, hi)
}

fn step_spatial(from: &SpatialFormStats, to: &SpatialFormStats, rate: f32) -> SpatialFormStats {
    let mut band_energy = from.band_energy;
    for index in 0..4 {
        band_energy[index] = blend_f32(
            from.band_energy[index],
            to.band_energy[index],
            rate,
            0.0,
            1.0,
        );
    }
    SpatialFormStats {
        band_energy,
        orientation_anisotropy: blend_f32(
            from.orientation_anisotropy,
            to.orientation_anisotropy,
            rate,
            -4.0,
            4.0,
        ),
        edge_density: blend_f32(from.edge_density, to.edge_density, rate, 0.0, 1.0),
        contrast: blend_f32(from.contrast, to.contrast, rate, 0.0, 1.0),
        periodicity_scale: blend_f32(
            from.periodicity_scale,
            to.periodicity_scale,
            rate,
            0.0,
            1.0,
        ),
        component_size_mean: blend_f32(
            from.component_size_mean,
            to.component_size_mean,
            rate,
            0.0,
            1.0,
        ),
        relief: blend_f32(from.relief, to.relief, rate, 0.0, 1.0),
        roughness: blend_f32(from.roughness, to.roughness, rate, 0.0, 1.0),
    }
}

/// Refine a surface-form table toward measured material targets. Only observed
/// reflectance forms are updated; inferred forms and observed radiance pages
/// are left untouched and counted. Deterministic fixed point / step budget.
pub fn refine_surface_forms(
    forms: &mut [SurfaceForm],
    targets: &[Option<MaterialTarget>],
    config: ResidualConfig,
) -> Result<ResidualReport, String> {
    config.validate()?;
    if forms.len() != targets.len() {
        return Err("residual forms and targets length mismatch".into());
    }
    let mut updated_flags = vec![false; forms.len()];
    let mut skipped_inferred = 0usize;
    let mut skipped_radiance = 0usize;
    let mut before_sum = 0.0f32;
    let mut count = 0usize;
    let mut steps_run = 0usize;
    let mut converged = false;
    for step in 1..=config.max_steps as usize {
        let mut max_delta = 0.0f32;
        let mut step_updated = 0usize;
        for (index, (form, target)) in forms.iter_mut().zip(targets).enumerate() {
            if form.provenance.origin != Origin::Observed {
                if step == 1 {
                    skipped_inferred += 1;
                }
                continue;
            }
            if form.appearance.face == AppearanceFace::Radiance {
                if step == 1 {
                    skipped_radiance += 1;
                }
                continue;
            }
            let Some(target) = target else {
                continue;
            };
            if !target.weight.is_finite() || target.weight <= 0.0 {
                continue;
            }
            let delta = stat_delta(&form.spatial, &target.spatial);
            if step == 1 {
                before_sum += delta;
                count += 1;
            }
            if delta <= config.tolerance {
                max_delta = max_delta.max(delta);
                continue;
            }
            form.spatial = step_spatial(&form.spatial, &target.spatial, config.rate);
            for channel in 0..3 {
                form.albedo[channel] = blend_f32(
                    form.albedo[channel],
                    target.albedo[channel],
                    config.rate * 0.5,
                    0.0,
                    1.0,
                );
            }
            form.roughness = form.spatial.roughness;
            form.validate()?;
            updated_flags[index] = true;
            step_updated += 1;
            let after = stat_delta(&form.spatial, &target.spatial);
            max_delta = max_delta.max(after);
        }
        steps_run = step;
        if step_updated == 0 || max_delta <= config.tolerance {
            converged = true;
            break;
        }
    }
    let updated = updated_flags.into_iter().filter(|flag| *flag).count();
    let mut after_sum = 0.0f32;
    for (form, target) in forms.iter().zip(targets) {
        if form.provenance.origin != Origin::Observed
            || form.appearance.face == AppearanceFace::Radiance
        {
            continue;
        }
        let Some(target) = target else {
            continue;
        };
        if target.weight.is_finite() && target.weight > 0.0 {
            after_sum += stat_delta(&form.spatial, &target.spatial);
        }
    }
    Ok(ResidualReport {
        schema: RESIDUAL_SCHEMA.into(),
        steps: steps_run,
        updated_materials: updated,
        mean_delta_before: if count > 0 { before_sum / count as f32 } else { 0.0 },
        mean_delta_after: if count > 0 { after_sum / count as f32 } else { 0.0 },
        converged,
        skipped_inferred,
        skipped_radiance,
    })
}

/// Live observed-support residual re-enfolding. Compile the world's surface
/// form table, replace each observed reflectance prediction with its
/// deterministic band-limited synthesis prior, compare with measured source
/// targets through the bounded fixed-point loop and fold the refined spatial
/// form, roughness and albedo mix back into the world's material p-sets.
/// Inferred forms and observed radiance pages are untouched and counted.
pub fn refine_observed_world(
    world: &mut ObservedWorld,
    targets: &[Option<MaterialTarget>],
    config: ResidualConfig,
) -> Result<ResidualReport, String> {
    config.validate()?;
    if world.materials.len() != targets.len() {
        return Err("residual materials and targets length mismatch".into());
    }
    let mut forms = world.surface_forms();
    let mut priors: Vec<Option<SpatialFormStats>> = vec![None; forms.len()];
    for (index, (form, target)) in forms.iter_mut().zip(targets).enumerate() {
        if form.provenance.origin != Origin::Observed
            || form.appearance.face == AppearanceFace::Radiance
        {
            continue;
        }
        let Some(target) = target else {
            continue;
        };
        if !target.weight.is_finite() || target.weight <= 0.0 {
            continue;
        }
        let prediction = form.predicted_spatial();
        form.spatial = prediction;
        form.roughness = prediction.roughness;
        priors[index] = Some(prediction);
    }
    let report = refine_surface_forms(&mut forms, targets, config)?;
    for (index, (material, form)) in world.materials.iter_mut().zip(forms.iter()).enumerate() {
        let Some(target) = targets.get(index).and_then(|target| *target) else {
            continue;
        };
        if !target.weight.is_finite() || target.weight <= 0.0 {
            continue;
        }
        if form.provenance.origin != Origin::Observed
            || form.appearance.face == AppearanceFace::Radiance
        {
            continue;
        }
        form.validate()?;
        material.albedo = form.albedo;
        material.roughness = form.roughness;
        if let Some(appearance) = material.appearance.as_mut() {
            appearance.metallic = form.metallic;
            appearance.emission = form.emission;
            appearance.spatial_form = form.spatial;
            appearance.coverage = form.coverage;
            appearance.confidence = form.confidence;
            appearance.provenance = form.provenance;
            appearance.appearance = form.appearance;
            appearance.prior_spatial_form = priors[index];
        }
    }
    world.residual = Some(report.clone());
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::implicate::MAX_SEED_MATERIALS;
    use crate::observed_world::{
        AppearanceRecord, MaterialAppearance, MaterialMergePolicy, OBSERVED_WORLD_SCHEMA,
        ObservedMaterial, ObservedRegion, RegionSupport, SupportSpace, observed_evidence_provenance,
    };
    use crate::provenance::{ProducerRelation, ProvenanceRecord};

    fn form(origin: Origin, face: AppearanceFace, spatial: SpatialFormStats) -> SurfaceForm {
        SurfaceForm {
            albedo: [0.2, 0.2, 0.2],
            roughness: spatial.roughness,
            metallic: 0.0,
            emission: 0.0,
            form: 9,
            form_scale: 1.0,
            spatial,
            appearance: AppearanceRecord {
                face,
                ..AppearanceRecord::observed_reflectance(1.0, 0)
            },
            coverage: 1.0,
            confidence: 1.0,
            seed: 7,
            provenance: ProvenanceRecord::new(origin, ProducerRelation::ObservedEvidence, 0),
        }
    }

    #[test]
    fn residual_loop_converges_boundedly_on_observed_reflectance_only() {
        let start = SpatialFormStats {
            edge_density: 0.05,
            contrast: 0.1,
            roughness: 0.2,
            relief: 0.2,
            ..SpatialFormStats::default()
        };
        let target_stats = SpatialFormStats {
            band_energy: [0.1, 0.2, 0.4, 0.3],
            orientation_anisotropy: 1.2,
            edge_density: 0.4,
            contrast: 0.5,
            periodicity_scale: 0.05,
            component_size_mean: 0.03,
            relief: 0.7,
            roughness: 0.6,
        };
        let mut forms = vec![
            form(Origin::Observed, AppearanceFace::Reflectance, start),
            form(Origin::Inferred, AppearanceFace::Reflectance, start),
            form(Origin::Observed, AppearanceFace::Radiance, start),
        ];
        let targets = vec![
            Some(MaterialTarget {
                spatial: target_stats,
                albedo: [0.6, 0.5, 0.4],
                weight: 1.0,
            }),
            Some(MaterialTarget {
                spatial: target_stats,
                albedo: [0.6, 0.5, 0.4],
                weight: 1.0,
            }),
            Some(MaterialTarget {
                spatial: target_stats,
                albedo: [0.6, 0.5, 0.4],
                weight: 1.0,
            }),
        ];
        let report =
            refine_surface_forms(&mut forms, &targets, ResidualConfig::default()).unwrap();
        assert!(report.mean_delta_after < report.mean_delta_before);
        assert_eq!(report.skipped_inferred, 1);
        assert_eq!(report.skipped_radiance, 1);
        assert_eq!(forms[1].spatial, start);
        assert_eq!(forms[2].spatial, start);
        assert!(forms[0].spatial.edge_density > start.edge_density);
        assert!(forms[0].spatial.edge_density <= target_stats.edge_density + 1.0e-5);
        // Deterministic repeat and tighter fixed-point budget.
        let mut again = forms.clone();
        // Reset to start and repeat.
        again[0] = form(Origin::Observed, AppearanceFace::Reflectance, start);
        let report2 =
            refine_surface_forms(&mut again, &targets, ResidualConfig::default()).unwrap();
        assert_eq!(report, report2);
        let mut tight = vec![form(Origin::Observed, AppearanceFace::Reflectance, start)];
        let target = vec![targets[0]];
        let cfg = ResidualConfig {
            max_steps: 12,
            rate: 0.7,
            tolerance: 1.0e-4,
        };
        let tight_report = refine_surface_forms(&mut tight, &target, cfg).unwrap();
        assert!(tight_report.converged);
        assert!(tight_report.mean_delta_after < 1.0e-3);
    }

    fn world_material(
        origin: Origin,
        face: AppearanceFace,
        spatial: SpatialFormStats,
        albedo: [f32; 3],
        slot: u16,
    ) -> ObservedMaterial {
        ObservedMaterial {
            albedo,
            roughness: spatial.roughness,
            form: 9,
            weight: 0.5,
            support_count: 8,
            merged_from: 0,
            appearance: Some(MaterialAppearance {
                metallic: 0.0,
                emission: 0.0,
                spatial_form: spatial,
                coverage: 0.6,
                confidence: 0.7,
                provenance: match origin {
                    Origin::Observed => observed_evidence_provenance(),
                    _ => ProvenanceRecord::inferred_closure(0),
                },
                appearance: AppearanceRecord {
                    face,
                    ..AppearanceRecord::observed_reflectance(0.6, slot)
                },
                prior_spatial_form: None,
            }),
        }
    }

    fn world_with_materials(materials: Vec<ObservedMaterial>) -> ObservedWorld {
        let count = materials.len();
        ObservedWorld {
            schema: OBSERVED_WORLD_SCHEMA.into(),
            frame_count: 2,
            valid_frames: 2,
            unknown_frames: 0,
            unknown_fraction: 0.0,
            dropped_frames: [0; 4],
            chronology: vec![0, 0],
            regions: vec![ObservedRegion {
                id: 0,
                materials: [0, 0, 0, 0],
                forms: [9; 4],
                wall_form: 9,
                weight: 1.0,
                support_count: 2,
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
            features: Vec::new(),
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
    fn observed_world_residual_improves_prior_mismatch_and_skips_inferred_radiance() {
        let prior = SpatialFormStats {
            band_energy: [0.4, 0.3, 0.2, 0.1],
            orientation_anisotropy: 0.1,
            edge_density: 0.05,
            contrast: 0.08,
            periodicity_scale: 0.01,
            component_size_mean: 0.01,
            relief: 0.15,
            roughness: 0.2,
        };
        let measured = SpatialFormStats {
            band_energy: [0.1, 0.2, 0.4, 0.3],
            orientation_anisotropy: 1.2,
            edge_density: 0.85,
            contrast: 0.9,
            periodicity_scale: 0.05,
            component_size_mean: 0.03,
            relief: 0.92,
            roughness: 0.95,
        };
        let mut original = world_with_materials(vec![
            world_material(
                Origin::Observed,
                AppearanceFace::Reflectance,
                prior,
                [0.2, 0.2, 0.2],
                0,
            ),
            world_material(
                Origin::Inferred,
                AppearanceFace::Reflectance,
                prior,
                [0.25, 0.25, 0.25],
                1,
            ),
            world_material(
                Origin::Observed,
                AppearanceFace::Radiance,
                prior,
                [0.3, 0.3, 0.3],
                2,
            ),
        ]);
        let targets = vec![
            Some(MaterialTarget {
                spatial: measured,
                albedo: [0.6, 0.5, 0.4],
                weight: 1.0,
            });
            3
        ];
        let config = ResidualConfig {
            max_steps: 10,
            ..ResidualConfig::default()
        };
        let prediction = original.surface_forms()[0].predicted_spatial();
        let prior_delta = form_delta(&prediction, &measured);
        assert!(prior_delta > 0.05, "prediction prior delta {prior_delta}");
        let report = refine_observed_world(&mut original, &targets, config).unwrap();
        assert!(report.steps >= 1 && report.steps <= config.max_steps as usize);
        assert!(report.converged);
        assert_eq!(report.updated_materials, 1);
        assert_eq!(report.skipped_inferred, 1);
        assert_eq!(report.skipped_radiance, 1);
        assert!(report.mean_delta_after < report.mean_delta_before * 0.05);
        assert_eq!(original.residual.as_ref(), Some(&report));
        let observed = original.materials[0].appearance.as_ref().unwrap();
        assert_eq!(observed.prior_spatial_form, Some(prediction));
        let after_delta = form_delta(&observed.spatial_form, &measured);
        assert!(
            after_delta < prior_delta * 0.05,
            "prior {prior_delta} after {after_delta}"
        );
        assert!(observed.spatial_form.edge_density > prediction.edge_density);
        assert!(observed.spatial_form.roughness > prediction.roughness);
        let inferred = original.materials[1].appearance.as_ref().unwrap();
        assert_eq!(inferred.spatial_form, prior);
        assert_eq!(inferred.prior_spatial_form, None);
        assert_eq!(inferred.appearance.face, AppearanceFace::Reflectance);
        assert_eq!(original.materials[1].albedo, [0.25, 0.25, 0.25]);
        let radiance = original.materials[2].appearance.as_ref().unwrap();
        assert_eq!(radiance.spatial_form, prior);
        assert_eq!(radiance.prior_spatial_form, None);
        assert_eq!(radiance.appearance.face, AppearanceFace::Radiance);
        assert_eq!(original.materials[2].albedo, [0.3, 0.3, 0.3]);
        let table = original.surface_forms();
        assert_eq!(table[0].spatial, observed.spatial_form);
        assert_eq!(table[1].spatial, prior);
        assert_eq!(table[2].spatial, prior);
        original.validate().unwrap();
        let encoded = original.encode().unwrap();
        let decoded = ObservedWorld::decode(&encoded).unwrap();
        assert_eq!(decoded, original);
        assert_eq!(decoded.residual.as_ref(), Some(&report));
        // Deterministic repeat from the same observed record.
        let mut repeat = world_with_materials(vec![
            world_material(
                Origin::Observed,
                AppearanceFace::Reflectance,
                prior,
                [0.2, 0.2, 0.2],
                0,
            ),
            world_material(
                Origin::Inferred,
                AppearanceFace::Reflectance,
                prior,
                [0.25, 0.25, 0.25],
                1,
            ),
            world_material(
                Origin::Observed,
                AppearanceFace::Radiance,
                prior,
                [0.3, 0.3, 0.3],
                2,
            ),
        ]);
        let repeat_report = refine_observed_world(&mut repeat, &targets, config).unwrap();
        assert_eq!(report, repeat_report);
        assert_eq!(original, repeat);
    }

    #[test]
    fn residual_config_rejects_invalid_bounds_and_budget_bounds_steps() {
        assert!(ResidualConfig {
            max_steps: 0,
            ..ResidualConfig::default()
        }
        .validate()
        .is_err());
        assert!(ResidualConfig {
            max_steps: 33,
            ..ResidualConfig::default()
        }
        .validate()
        .is_err());
        assert!(ResidualConfig {
            rate: 0.0,
            ..ResidualConfig::default()
        }
        .validate()
        .is_err());
        assert!(ResidualConfig {
            rate: 1.5,
            ..ResidualConfig::default()
        }
        .validate()
        .is_err());
        assert!(ResidualConfig {
            tolerance: -1.0,
            ..ResidualConfig::default()
        }
        .validate()
        .is_err());
        let mut forms = Vec::new();
        assert!(refine_surface_forms(&mut forms, &[None], ResidualConfig::default()).is_err());
        let start = SpatialFormStats::default();
        let measured = SpatialFormStats {
            band_energy: [0.25; 4],
            orientation_anisotropy: 1.0,
            edge_density: 0.5,
            contrast: 0.5,
            periodicity_scale: 0.05,
            component_size_mean: 0.05,
            relief: 0.6,
            roughness: 0.7,
        };
        let mut budget = vec![form(Origin::Observed, AppearanceFace::Reflectance, start)];
        let target = vec![Some(MaterialTarget {
            spatial: measured,
            albedo: [0.6, 0.5, 0.4],
            weight: 1.0,
        })];
        let report = refine_surface_forms(
            &mut budget,
            &target,
            ResidualConfig {
                max_steps: 1,
                rate: 0.5,
                tolerance: 1.0e-6,
            },
        )
        .unwrap();
        assert_eq!(report.steps, 1);
        assert_eq!(report.updated_materials, 1);
        assert!(!report.converged);
        assert!(report.mean_delta_after < report.mean_delta_before);
        report.validate().unwrap();
    }
}
