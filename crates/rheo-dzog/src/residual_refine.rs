//! Deterministic residual re-enfolding on observed supports (F2.3).
//!
//! The source frames are the whole; a material p-set is a prediction of their
//! measured spatial form. One bounded step compares prediction to measurement
//! and folds the residual back into the observed surface record (band energies,
//! anisotropy, edge density, contrast, relief, roughness and albedo mix), never
//! inventing observed radiance for inferred surfaces. Repeated steps converge to
//! the measured form; a fixed step budget keeps the loop cheap and deterministic.

use serde::{Deserialize, Serialize};

use crate::observed_world::{
    AppearanceFace, ObservedFeature, ObservedMaterial, ObservedWorld, SpatialFormStats,
    feature_is_world_surface,
};
use crate::provenance::Origin;
use crate::residual_accept::{
    ResidualAcceptance, ResidualChannel, ResidualChannelSummary, ResidualDecision,
    contacts_connected,
};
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

/// One measured object/feature-form target computed from observed residual
/// masks (extent, relief, albedo, material form and spatial-form statistics).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObjectTarget {
    pub half_extent: [f32; 2],
    pub relief: f32,
    pub albedo: [f32; 3],
    pub form: u32,
    pub spatial: SpatialFormStats,
    pub weight: f32,
}

impl ObjectTarget {
    pub fn validate(&self) -> Result<(), String> {
        if self
            .half_extent
            .iter()
            .any(|v| !v.is_finite() || *v < 0.0)
            || !self.relief.is_finite()
            || !(0.0..=1.0).contains(&self.relief)
            || self
                .albedo
                .iter()
                .any(|v| !v.is_finite() || !(0.0..=1.0).contains(v))
            || !self.weight.is_finite()
            || self.weight < 0.0
        {
            return Err("object residual target is invalid".into());
        }
        self.spatial.validate()?;
        Ok(())
    }
}

fn is_zero_usize(value: &usize) -> bool {
    *value == 0
}

fn is_zero_f32(value: &f32) -> bool {
    *value == 0.0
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
    /// Additive observed object/feature residual counts and deltas.
    #[serde(default, skip_serializing_if = "is_zero_usize")]
    pub updated_objects: usize,
    #[serde(default, skip_serializing_if = "is_zero_usize")]
    pub skipped_object_inferred: usize,
    #[serde(default, skip_serializing_if = "is_zero_usize")]
    pub skipped_object_radiance: usize,
    #[serde(default, skip_serializing_if = "is_zero_usize")]
    pub skipped_object_process: usize,
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub object_mean_delta_before: f32,
    #[serde(default, skip_serializing_if = "is_zero_f32")]
    pub object_mean_delta_after: f32,
    /// Sparse acceptance decision for the residual pass. Absent on legacy
    /// reports and on direct single-channel helpers that do not run the
    /// acceptance law.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub acceptance: Option<ResidualDecision>,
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
            || !self.object_mean_delta_before.is_finite()
            || self.object_mean_delta_before < 0.0
            || !self.object_mean_delta_after.is_finite()
            || self.object_mean_delta_after < 0.0
        {
            return Err("residual report delta is invalid".into());
        }
        if let Some(decision) = &self.acceptance {
            decision.validate()?;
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
        updated_objects: 0,
        skipped_object_inferred: 0,
        skipped_object_radiance: 0,
        skipped_object_process: 0,
        object_mean_delta_before: 0.0,
        object_mean_delta_after: 0.0,
        acceptance: None,
    })
}

/// Live observed-support residual re-enfolding. Compile the world's surface
/// form table, replace each observed reflectance prediction with its
/// deterministic band-limited synthesis prior, compare with measured source
/// targets through the bounded fixed-point loop and fold the refined spatial
/// form, roughness and albedo mix back into the world's material p-sets.
/// Inferred forms and observed radiance pages are untouched and counted.
fn refine_observed_world_materials(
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
    Ok(report)
}

pub fn refine_observed_world(
    world: &mut ObservedWorld,
    targets: &[Option<MaterialTarget>],
    config: ResidualConfig,
) -> Result<ResidualReport, String> {
    let report = refine_observed_world_materials(world, targets, config)?;
    world.residual = Some(report.clone());
    Ok(report)
}

enum ObjectClass {
    Eligible,
    Process,
    Inferred,
    Radiance,
}

fn classify_observed_object(
    feature: &ObservedFeature,
    material: Option<&ObservedMaterial>,
) -> ObjectClass {
    if !feature_is_world_surface(feature) {
        return ObjectClass::Process;
    }
    if feature.provenance.origin != Origin::Observed {
        return ObjectClass::Inferred;
    }
    let Some(appearance) = material.and_then(|material| material.appearance.as_ref()) else {
        return ObjectClass::Inferred;
    };
    if appearance.provenance.origin != Origin::Observed {
        return ObjectClass::Inferred;
    }
    if appearance.appearance.face == AppearanceFace::Radiance {
        return ObjectClass::Radiance;
    }
    ObjectClass::Eligible
}

fn object_delta(feature: &ObservedFeature, material: &ObservedMaterial, target: &ObjectTarget) -> f32 {
    let extent = 0.5
        * ((feature.half_extent[0] - target.half_extent[0]).abs()
            + (feature.half_extent[1] - target.half_extent[1]).abs());
    let relief = (feature
        .object
        .as_ref()
        .and_then(|object| object.relief)
        .unwrap_or(0.0)
        - target.relief)
        .abs();
    let albedo = (0..3)
        .map(|channel| (material.albedo[channel] - target.albedo[channel]).abs())
        .sum::<f32>()
        / 3.0;
    let spatial = match material.appearance.as_ref() {
        Some(appearance) => form_delta(&appearance.spatial_form, &target.spatial),
        None => form_delta(
            &SpatialFormStats {
                roughness: material.roughness,
                ..SpatialFormStats::default()
            },
            &target.spatial,
        ),
    };
    let form = if material.form == target.form { 0.0 } else { 0.25 };
    (extent + relief + albedo + spatial + form) / 5.0
}

fn refine_observed_objects_impl(
    world: &mut ObservedWorld,
    targets: &[Option<ObjectTarget>],
    config: ResidualConfig,
) -> Result<ResidualReport, String> {
    config.validate()?;
    if world.features.len() != targets.len() {
        return Err("residual features and object targets length mismatch".into());
    }
    for target in targets.iter().flatten() {
        target.validate()?;
    }
    let mut skipped_object_inferred = 0usize;
    let mut skipped_object_radiance = 0usize;
    let mut skipped_object_process = 0usize;
    let mut before_sum = 0.0f32;
    let mut count = 0usize;
    let mut updated_flags = vec![false; world.features.len()];
    let mut steps_run = 0usize;
    let mut converged = false;
    for step in 1..=config.max_steps as usize {
        let mut max_delta = 0.0f32;
        let mut step_updated = 0usize;
        for index in 0..world.features.len() {
            // Classify without holding a mutable borrow of the feature.
            let class = classify_observed_object(
                &world.features[index],
                world.materials.get(world.features[index].material as usize),
            );
            match class {
                ObjectClass::Process => {
                    if step == 1 {
                        skipped_object_process += 1;
                    }
                    continue;
                }
                ObjectClass::Inferred => {
                    if step == 1 {
                        skipped_object_inferred += 1;
                    }
                    continue;
                }
                ObjectClass::Radiance => {
                    if step == 1 {
                        skipped_object_radiance += 1;
                    }
                    continue;
                }
                ObjectClass::Eligible => {}
            }
            if world.features[index].object.is_none() {
                continue;
            }
            let Some(target) = targets[index] else {
                continue;
            };
            if !target.weight.is_finite() || target.weight <= 0.0 {
                continue;
            }
            let material_index = world.features[index].material as usize;
            let before = object_delta(
                &world.features[index],
                &world.materials[material_index],
                &target,
            );
            if step == 1 {
                before_sum += before;
                count += 1;
            }
            if before <= config.tolerance {
                max_delta = max_delta.max(before);
                continue;
            }
            let feature = &mut world.features[index];
            feature.half_extent[0] =
                blend_f32(feature.half_extent[0], target.half_extent[0], config.rate, 0.0, 1.0);
            feature.half_extent[1] =
                blend_f32(feature.half_extent[1], target.half_extent[1], config.rate, 0.0, 1.0);
            if let Some(object) = feature.object.as_mut() {
                object.relief = Some(blend_f32(
                    object.relief.unwrap_or(0.0),
                    target.relief,
                    config.rate,
                    0.0,
                    1.0,
                ));
            }
            let material = &mut world.materials[material_index];
            for channel in 0..3 {
                material.albedo[channel] = blend_f32(
                    material.albedo[channel],
                    target.albedo[channel],
                    config.rate * 0.5,
                    0.0,
                    1.0,
                );
            }
            material.form = target.form;
            material.roughness = highlight_spatial_step(material, &target.spatial, config.rate);
            updated_flags[index] = true;
            step_updated += 1;
            let after = object_delta(
                &world.features[index],
                &world.materials[material_index],
                &target,
            );
            max_delta = max_delta.max(after);
        }
        steps_run = step;
        if step_updated == 0 || max_delta <= config.tolerance {
            converged = true;
            break;
        }
    }
    for (index, feature) in world.features.iter().enumerate() {
        let material_index = feature.material as usize;
        let class = classify_observed_object(feature, world.materials.get(material_index));
        if !matches!(class, ObjectClass::Eligible) || feature.object.is_none() {
            continue;
        }
        let Some(target) = targets[index] else {
            continue;
        };
        if target.weight.is_finite() && target.weight > 0.0 {
            feature.validate(world.regions.len(), world.materials.len())?;
        }
    }
    for material in &world.materials {
        material.validate()?;
    }
    let mut after_sum = 0.0f32;
    for (index, feature) in world.features.iter().enumerate() {
        let material_index = feature.material as usize;
        let class = classify_observed_object(feature, world.materials.get(material_index));
        if !matches!(class, ObjectClass::Eligible) || feature.object.is_none() {
            continue;
        }
        let Some(target) = targets[index] else {
            continue;
        };
        if target.weight.is_finite() && target.weight > 0.0 {
            after_sum += object_delta(feature, &world.materials[material_index], &target);
        }
    }
    let updated_objects = updated_flags.into_iter().filter(|flag| *flag).count();
    Ok(ResidualReport {
        schema: RESIDUAL_SCHEMA.into(),
        steps: steps_run,
        updated_materials: 0,
        mean_delta_before: 0.0,
        mean_delta_after: 0.0,
        converged,
        skipped_inferred: 0,
        skipped_radiance: 0,
        updated_objects,
        skipped_object_inferred,
        skipped_object_radiance,
        skipped_object_process,
        object_mean_delta_before: if count > 0 {
            before_sum / count as f32
        } else {
            0.0
        },
        object_mean_delta_after: if count > 0 {
            after_sum / count as f32
        } else {
            0.0
        },
        acceptance: None,
    })
}

fn highlight_spatial_step(
    material: &mut ObservedMaterial,
    target: &SpatialFormStats,
    rate: f32,
) -> f32 {
    if let Some(appearance) = material.appearance.as_mut() {
        appearance.spatial_form = step_spatial(&appearance.spatial_form, target, rate);
        appearance.spatial_form.roughness = appearance.spatial_form.roughness.clamp(0.05, 0.95);
        appearance.spatial_form.relief = appearance.spatial_form.relief.clamp(0.0, 1.0);
        appearance.spatial_form.roughness
    } else {
        material.roughness
    }
}

/// Refine observed-support object/feature p-sets toward measured residual-mask
/// targets. Only observed world-surface objects with observed reflectance
/// materials are updated; inferred forms, observed radiance pages and
/// observer/free processes are untouched and counted. Deterministic bounded
/// fixed point / step budget.
pub fn refine_observed_objects(
    world: &mut ObservedWorld,
    targets: &[Option<ObjectTarget>],
    config: ResidualConfig,
) -> Result<ResidualReport, String> {
    let report = refine_observed_objects_impl(world, targets, config)?;
    world.residual = Some(report.clone());
    Ok(report)
}

fn weighted_material_error(
    world: &ObservedWorld,
    targets: &[Option<MaterialTarget>],
    prior: bool,
    holdout: Option<&[Option<SpatialFormStats>]>,
) -> (f32, f32) {
    let mut sum = 0.0f32;
    let mut weight_sum = 0.0f32;
    for (index, form) in world.surface_forms().iter().enumerate() {
        if form.provenance.origin != Origin::Observed
            || form.appearance.face == AppearanceFace::Radiance
        {
            continue;
        }
        if let Some(holdout) = holdout {
            let Some(Some(target)) = holdout.get(index) else {
                continue;
            };
            if form.spatial == SpatialFormStats::default() {
                continue;
            }
            let predicted = if prior { form.predicted_spatial() } else { form.spatial };
            let delta = form_delta(&predicted, target);
            if delta.is_finite() {
                sum += delta;
                weight_sum += 1.0;
            }
            continue;
        }
        let Some(target) = targets.get(index).and_then(|target| *target) else {
            continue;
        };
        if !target.weight.is_finite() || target.weight <= 0.0 {
            continue;
        }
        let predicted = if prior { form.predicted_spatial() } else { form.spatial };
        let delta = form_delta(&predicted, &target.spatial);
        if delta.is_finite() {
            sum += delta * target.weight;
            weight_sum += target.weight;
        }
    }
    (sum, weight_sum)
}

fn weighted_object_error(
    world: &ObservedWorld,
    targets: &[Option<ObjectTarget>],
) -> (f32, f32) {
    let mut sum = 0.0f32;
    let mut weight_sum = 0.0f32;
    for (index, feature) in world.features.iter().enumerate() {
        let material_index = feature.material as usize;
        if !matches!(
            classify_observed_object(feature, world.materials.get(material_index)),
            ObjectClass::Eligible
        ) || feature.object.is_none()
        {
            continue;
        }
        let Some(target) = targets.get(index).and_then(|target| *target) else {
            continue;
        };
        if !target.weight.is_finite() || target.weight <= 0.0 {
            continue;
        }
        let delta = object_delta(feature, &world.materials[material_index], &target);
        if delta.is_finite() {
            sum += delta * target.weight;
            weight_sum += target.weight;
        }
    }
    (sum, weight_sum)
}

fn observed_upgrade_count(original: &ObservedWorld, candidate: &ObservedWorld) -> usize {
    let mut upgraded = 0usize;
    for (before, after) in original.materials.iter().zip(candidate.materials.iter()) {
        if before == after {
            continue;
        }
        let eligible = before.appearance.as_ref().is_some_and(|appearance| {
            appearance.provenance.origin == Origin::Observed
                && appearance.appearance.face == AppearanceFace::Reflectance
        });
        if !eligible {
            upgraded += 1;
        }
    }
    for (before, after) in original.features.iter().zip(candidate.features.iter()) {
        if before == after {
            continue;
        }
        let material = original.materials.get(before.material as usize);
        let eligible = matches!(
            classify_observed_object(before, material),
            ObjectClass::Eligible
        );
        if !eligible {
            upgraded += 1;
        }
    }
    upgraded
}

fn channel_summary(
    channel: ResidualChannel,
    measured: bool,
    before_sum: f32,
    before_weight: f32,
    after_sum: f32,
    after_weight: f32,
    updates: usize,
    skipped: usize,
    note: Option<&str>,
) -> ResidualChannelSummary {
    ResidualChannelSummary {
        channel,
        measured,
        error_before: if before_weight > 0.0 {
            before_sum / before_weight
        } else {
            0.0
        },
        error_after: if after_weight > 0.0 {
            after_sum / after_weight
        } else {
            0.0
        },
        updates,
        skipped,
        note: note.map(str::to_string),
    }
}

/// Combined material + object residual re-enfolding on observed supports with
/// the G2 sparse acceptance law. The candidate is applied to a clone; it is
/// committed only when held-out error and whole-consistency energy both fall,
/// the observed contact graph stays connected, and no observed pixel/radiance
/// is upgraded. Otherwise the world is left unchanged and the refusal cause is
/// recorded in the returned report.
pub fn refine_observed_world_with_objects_and_holdout(
    world: &mut ObservedWorld,
    material_targets: &[Option<MaterialTarget>],
    object_targets: &[Option<ObjectTarget>],
    holdout_targets: Option<&[Option<SpatialFormStats>]>,
    config: ResidualConfig,
) -> Result<ResidualReport, String> {
    config.validate()?;
    if world.features.len() != object_targets.len() {
        return Err("residual features and object targets length mismatch".into());
    }
    let original = world.clone();
    let mut candidate = original.clone();
    let mut report = refine_observed_world_materials(&mut candidate, material_targets, config)?;
    if !candidate.features.is_empty() {
        let object_report =
            refine_observed_objects_impl(&mut candidate, object_targets, config)?;
        report.updated_objects = object_report.updated_objects;
        report.skipped_object_inferred = object_report.skipped_object_inferred;
        report.skipped_object_radiance = object_report.skipped_object_radiance;
        report.skipped_object_process = object_report.skipped_object_process;
        report.object_mean_delta_before = object_report.object_mean_delta_before;
        report.object_mean_delta_after = object_report.object_mean_delta_after;
        report.steps = report.steps.max(object_report.steps);
        report.converged = report.converged && object_report.converged;
    }
    let (mat_before, mat_w_before) = weighted_material_error(&original, material_targets, true, None);
    let (mat_after, mat_w_after) =
        weighted_material_error(&candidate, material_targets, false, None);
    let (obj_before, obj_w_before) = weighted_object_error(&original, object_targets);
    let (obj_after, obj_w_after) = weighted_object_error(&candidate, object_targets);
    let consistency_before = (mat_before + obj_before) / (mat_w_before + obj_w_before).max(1.0);
    let consistency_after = (mat_after + obj_after) / (mat_w_after + obj_w_after).max(1.0);
    let holdout_used = holdout_targets.is_some();
    let (held_before, held_w_before, held_after, held_w_after, heldout_supports) =
        if let Some(holdout) = holdout_targets {
            let (hb, hw_b) = weighted_material_error(&original, material_targets, true, Some(holdout));
            let (ha, hw_a) =
                weighted_material_error(&candidate, material_targets, false, Some(holdout));
            if hw_b > 0.0 && hw_a > 0.0 {
                (hb, hw_b, ha, hw_a, (hw_b.round() as usize).max(1))
            } else {
                (
                    mat_before + obj_before,
                    mat_w_before + obj_w_before,
                    mat_after + obj_after,
                    mat_w_after + obj_w_after,
                    0,
                )
            }
        } else {
            (
                mat_before + obj_before,
                mat_w_before + obj_w_before,
                mat_after + obj_after,
                mat_w_after + obj_w_after,
                0,
            )
        };
    let heldout_error_before = held_before / held_w_before.max(1.0);
    let heldout_error_after = held_after / held_w_after.max(1.0);
    let contacts: Vec<(u16, u16)> = original
        .contacts
        .iter()
        .map(|contact| (contact.a, contact.b))
        .collect();
    let connected_before = contacts_connected(original.regions.len(), &contacts);
    let connected_after = contacts_connected(candidate.regions.len(), &contacts);
    let upgraded = observed_upgrade_count(&original, &candidate);
    let acceptance = ResidualAcceptance {
        heldout_error_before,
        heldout_error_after,
        consistency_before,
        consistency_after,
        contact_connected_before: connected_before,
        contact_connected_after: connected_after,
        observed_pixels_upgraded: upgraded,
    };
    let channels = vec![
        channel_summary(
            ResidualChannel::Geometry,
            false,
            0.0,
            0.0,
            0.0,
            0.0,
            0,
            0,
            Some("no independent geometry residual target in observer pass"),
        ),
        channel_summary(
            ResidualChannel::Material,
            true,
            mat_before,
            mat_w_before,
            mat_after,
            mat_w_after,
            report.updated_materials,
            report.skipped_inferred + report.skipped_radiance,
            if holdout_used && heldout_supports > 0 {
                Some("held-out support stats from withheld cluster frames")
            } else {
                None
            },
        ),
        channel_summary(
            ResidualChannel::Aperture,
            false,
            0.0,
            0.0,
            0.0,
            0.0,
            0,
            0,
            Some("no independent aperture residual target in observer pass"),
        ),
        channel_summary(
            ResidualChannel::Light,
            false,
            0.0,
            0.0,
            0.0,
            0.0,
            0,
            0,
            Some("no independent light residual target in observer pass"),
        ),
        channel_summary(
            ResidualChannel::Objects,
            true,
            obj_before,
            obj_w_before,
            obj_after,
            obj_w_after,
            report.updated_objects,
            report.skipped_object_inferred
                + report.skipped_object_radiance
                + report.skipped_object_process,
            None,
        ),
        channel_summary(
            ResidualChannel::LevelTopology,
            false,
            0.0,
            0.0,
            0.0,
            0.0,
            0,
            0,
            Some("contact connectivity checked; topology is not rewritten"),
        ),
    ];
    let evaluated = acceptance.evaluate();
    let accepted = evaluated.is_ok();
    let decision = ResidualDecision {
        acceptance,
        accepted,
        refusal: evaluated.err(),
        channels,
        heldout_supports,
    };
    decision.validate()?;
    report.acceptance = Some(decision);
    if accepted {
        *world = candidate;
    } else {
        report.updated_materials = 0;
        report.updated_objects = 0;
    }
    world.residual = Some(report.clone());
    Ok(report)
}

/// Combined material + object residual re-enfolding on observed supports.
/// Additive counts/deltas from both passes live in one report.
pub fn refine_observed_world_with_objects(
    world: &mut ObservedWorld,
    material_targets: &[Option<MaterialTarget>],
    object_targets: &[Option<ObjectTarget>],
    config: ResidualConfig,
) -> Result<ResidualReport, String> {
    refine_observed_world_with_objects_and_holdout(
        world,
        material_targets,
        object_targets,
        None,
        config,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::implicate::MAX_SEED_MATERIALS;
    use crate::observed_world::{
        AppearanceRecord, MaterialAppearance, MaterialMergePolicy, OBSERVED_WORLD_SCHEMA,
        ObjectAttachment, ObjectDetail, ObservedFeature, ObservedMaterial, ObservedRegion,
        RegionSupport, SupportSpace, TemporalMode, observed_evidence_provenance,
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
            order: Default::default(),
            order_style: Default::default(),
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
                order: Default::default(),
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

    fn residual_feature(
        material: u16,
        provenance: ProvenanceRecord,
        attachment: ObjectAttachment,
        temporal: TemporalMode,
        observer_attached: bool,
    ) -> ObservedFeature {
        ObservedFeature {
            region: 0,
            support: 1,
            material,
            anchor: [0.0, 0.5],
            half_extent: [0.05, 0.05],
            emission: 0.1,
            weight: 0.5,
            support_count: 8,
            confidence: 0.8,
            provenance,
            object: Some(ObjectDetail {
                relief: Some(0.1),
                attachment,
                temporal,
                observer_attached,
                ..ObjectDetail::default()
            }),
            track: None,
        }
    }

    fn world_with_object_features() -> ObservedWorld {
        let prior = SpatialFormStats {
            edge_density: 0.1,
            contrast: 0.15,
            relief: 0.2,
            roughness: 0.3,
            ..SpatialFormStats::default()
        };
        let mut world = world_with_materials(vec![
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
            world_material(
                Origin::Observed,
                AppearanceFace::Reflectance,
                prior,
                [0.35, 0.35, 0.35],
                3,
            ),
        ]);
        let observer_provenance = ProvenanceRecord::new(
            Origin::Observed,
            ProducerRelation::ObserverViewport,
            0,
        );
        world.features = vec![
            residual_feature(
                0,
                observed_evidence_provenance(),
                ObjectAttachment::Surface,
                TemporalMode::Static,
                false,
            ),
            residual_feature(
                1,
                ProvenanceRecord::inferred_closure(1),
                ObjectAttachment::Surface,
                TemporalMode::Static,
                false,
            ),
            residual_feature(
                2,
                observed_evidence_provenance(),
                ObjectAttachment::Surface,
                TemporalMode::Static,
                false,
            ),
            residual_feature(
                3,
                observed_evidence_provenance(),
                ObjectAttachment::Free,
                TemporalMode::Moving,
                false,
            ),
            residual_feature(
                3,
                observer_provenance,
                ObjectAttachment::CameraViewport,
                TemporalMode::ObserverAttached,
                true,
            ),
        ];
        world.regions[0].features_by_support = [0, 5, 0];
        world.validate().unwrap();
        world
    }

    #[test]
    fn residual_refuses_when_heldout_error_rises_and_leaves_world_unchanged() {
        let world = world_with_object_features();
        let mut world = world;
        let predicted = world.surface_forms()[0].predicted_spatial();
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
        let mut material_targets = vec![None; world.materials.len()];
        material_targets[0] = Some(MaterialTarget {
            spatial: measured,
            albedo: [0.7, 0.6, 0.5],
            weight: 1.0,
        });
        let mut holdout_targets = vec![None; world.materials.len()];
        holdout_targets[0] = Some(predicted);
        let object_targets = vec![None; world.features.len()];
        let original = world.clone();
        let report = refine_observed_world_with_objects_and_holdout(
            &mut world,
            &material_targets,
            &object_targets,
            Some(&holdout_targets),
            ResidualConfig::default(),
        )
        .unwrap();
        let decision = report.acceptance.as_ref().expect("decision");
        decision.validate().unwrap();
        assert!(!decision.accepted);
        assert_eq!(report.updated_materials, 0);
        assert_eq!(world.materials, original.materials);
        assert_eq!(world.features, original.features);
        assert_eq!(world.regions, original.regions);
        assert!(decision
            .refusal
            .as_deref()
            .unwrap_or("")
            .contains("held-out error did not fall"));
        assert_eq!(decision.channels.len(), 6);
    }

    #[test]
    fn observed_object_residual_updates_observed_surface_and_skips_other_records() {
        let measured = SpatialFormStats {
            band_energy: [0.1, 0.2, 0.4, 0.3],
            orientation_anisotropy: 1.2,
            edge_density: 0.8,
            contrast: 0.85,
            periodicity_scale: 0.05,
            component_size_mean: 0.03,
            relief: 0.9,
            roughness: 0.85,
        };
        let target = ObjectTarget {
            half_extent: [0.15, 0.12],
            relief: 0.8,
            albedo: [0.7, 0.5, 0.3],
            form: 10,
            spatial: measured,
            weight: 1.0,
        };
        let targets = vec![
            Some(target),
            Some(target),
            Some(target),
            Some(target),
            Some(target),
        ];
        let material_targets = vec![None; 4];
        let config = ResidualConfig {
            max_steps: 12,
            rate: 0.7,
            tolerance: 1.0e-3,
        };
        let mut world = world_with_object_features();
        let untouched_features: Vec<ObservedFeature> = world.features[1..].to_vec();
        let untouched_materials: Vec<ObservedMaterial> = world.materials[1..].to_vec();
        let before = object_delta(
            &world.features[0],
            &world.materials[0],
            &target,
        );
        let report =
            refine_observed_world_with_objects(&mut world, &material_targets, &targets, config)
                .unwrap();
        assert!(report.converged);
        assert_eq!(report.updated_objects, 1);
        assert_eq!(report.skipped_object_inferred, 1);
        assert_eq!(report.skipped_object_radiance, 1);
        assert_eq!(report.skipped_object_process, 2);
        assert_eq!(report.updated_materials, 0);
        assert!(report.object_mean_delta_after < report.object_mean_delta_before);
        assert!(report.object_mean_delta_before > 0.01);
        assert_eq!(world.residual.as_ref(), Some(&report));
        let updated = &world.features[0];
        let updated_material = &world.materials[0];
        let after = object_delta(updated, updated_material, &target);
        assert!(
            after < before * 0.05,
            "object delta before {before} after {after}"
        );
        assert!((updated.half_extent[0] - target.half_extent[0]).abs() < 1.0e-2);
        assert!((updated.half_extent[1] - target.half_extent[1]).abs() < 1.0e-2);
        assert!(
            (updated.object.as_ref().unwrap().relief.unwrap() - target.relief).abs() < 1.0e-2
        );
        assert_eq!(updated_material.form, target.form);
        assert!(updated_material.albedo[0] > 0.5);
        assert!(
            updated_material
                .appearance
                .as_ref()
                .unwrap()
                .spatial_form
                .edge_density
                > 0.6
        );
        // Inferred, radiance and observer/free records stay untouched.
        assert_eq!(&world.features[1..], untouched_features.as_slice());
        assert_eq!(&world.materials[1..], untouched_materials.as_slice());
        world.validate().unwrap();
        let encoded = world.encode().unwrap();
        let decoded = ObservedWorld::decode(&encoded).unwrap();
        assert_eq!(decoded, world);
        assert_eq!(decoded.residual.as_ref(), Some(&report));
        // Deterministic repeat.
        let mut repeat = world_with_object_features();
        let repeat_report = refine_observed_world_with_objects(
            &mut repeat,
            &material_targets,
            &targets,
            config,
        )
        .unwrap();
        assert_eq!(report, repeat_report);
        assert_eq!(world, repeat);
        // Direct object pass exposes the same additive fields.
        let mut direct = world_with_object_features();
        let direct_report = refine_observed_objects(&mut direct, &targets, config).unwrap();
        assert_eq!(direct_report.updated_objects, 1);
        assert_eq!(direct_report.skipped_object_process, 2);
        assert_eq!(direct_report.object_mean_delta_after, report.object_mean_delta_after);
        assert_eq!(direct.features, world.features);
        // Legacy residual summary JSON without additive object fields decodes
        // with zero defaults and re-encodes compactly without injecting them.
        let legacy = r#"{"schema":"rheo-residual-refine/1","steps":4,"updated_materials":2,"mean_delta_before":0.08,"mean_delta_after":0.002,"converged":true,"skipped_inferred":1,"skipped_radiance":1}"#;
        let decoded: ResidualReport = serde_json::from_str(legacy).unwrap();
        decoded.validate().unwrap();
        assert_eq!(decoded.updated_objects, 0);
        assert_eq!(decoded.skipped_object_process, 0);
        assert!(decoded.acceptance.is_none());
        assert_eq!(serde_json::to_string(&decoded).unwrap(), legacy);
    }
}
