//! HM5 core pre-space visibility/radiance/material projection and explicit
//! classical-limit comparison.
//!
//! The core projection is the propagated observer slice over the shared
//! pre-space p-set complex. Its classical-limit oracle is the direct
//! (zero-contact-step) observer projection: the Q/contact correction is the
//! recorded residual, so classical agreement is an explicit limit rather than
//! a second authoritative renderer.

use serde::{Deserialize, Serialize};

use crate::prespace::{PreSpaceComplex, Provenance, RegionId};
use crate::projection::{project_observer_display, project_observer_display_propagated};
use crate::seed::ObservationOperator;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProjectedRegionSample {
    pub region: RegionId,
    pub visibility: f64,
    pub radiance: f64,
    pub material_luma: f64,
    pub saturation: f64,
    pub contact_support: f64,
    pub observed: bool,
}

/// Bounded renderer calibration derived from the core observer projection:
/// ambient/sky scale from core luma, direct scale from core contrast, and
/// material/bounce scale from core material luma.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CoreLightingCalibration {
    pub ambient_scale: f64,
    pub direct_scale: f64,
    pub material_scale: f64,
}

/// Core aerial in-scatter closure derived from p-set openness/aperture and
/// visibility-weighted region scale.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CoreAerialHazeClosure {
    pub start_distance: f32,
    pub extinction: f32,
    pub max_scatter: f32,
    pub gain: f32,
    pub path_scale: f32,
    pub openness: f32,
}

/// Core material/luminaire closure derived from the pre-space p-set channels.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CoreMaterialClosure {
    pub lamp_white_mix: f32,
    pub lamp_radiance: f32,
    pub trim_level: f32,
    pub trim_neutral_tint: f32,
    pub material_luma: f32,
    pub material_chroma: f32,
    pub emission_mean: f32,
    pub emission_peak: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CoreRenderProjection {
    pub schema: String,
    pub observer_id: u64,
    pub steps: u32,
    pub visibility_mass: f64,
    pub luma_mean: f64,
    pub luma_contrast: f64,
    pub saturation: f64,
    pub material_luma: f64,
    pub openness: f64,
    pub aperture: f64,
    pub region_scale: f64,
    pub macro_material_luma: f64,
    pub macro_material_chroma: f64,
    pub macro_emission_mean: f64,
    pub macro_emission_peak: f64,
    pub regions: Vec<ProjectedRegionSample>,
    pub observed_regions: usize,
    pub inferred_regions: usize,
    /// L1 residual between the propagated core projection and its direct
    /// classical-limit oracle over display channels and per-region fields.
    pub classical_limit_residual: f64,
    pub classical_limit_visibility_mass: f64,
    pub classical_limit_luma_mean: f64,
    pub classical_limit_luma_contrast: f64,
    pub classical_limit_saturation: f64,
    pub classical_limit_material_luma: f64,
    pub classical_limit_openness: f64,
    pub classical_limit_aperture: f64,
    pub classical_limit_region_scale: f64,
    pub classical_limit_macro_material_luma: f64,
    pub classical_limit_macro_material_chroma: f64,
    pub classical_limit_macro_emission_mean: f64,
    pub classical_limit_macro_emission_peak: f64,
}

impl CoreRenderProjection {
    pub fn project(
        complex: &PreSpaceComplex,
        observer: &ObservationOperator,
        dt: f64,
        steps: u32,
    ) -> Result<Self, String> {
        complex.validate()?;
        let classical = project_observer_display(complex, observer)?;
        let core = project_observer_display_propagated(complex, observer, dt, steps)?;
        let residual_channels = (core.luma_mean - classical.luma_mean).abs()
            + (core.luma_contrast - classical.luma_contrast).abs()
            + (core.saturation - classical.saturation).abs()
            + (core.material_luma - classical.material_luma).abs()
            + (core.openness - classical.openness).abs()
            + (core.aperture - classical.aperture).abs()
            + (core.region_scale - classical.region_scale).abs()
            + (core.macro_material_luma - classical.macro_material_luma).abs()
            + (core.macro_material_chroma - classical.macro_material_chroma).abs()
            + (core.macro_emission_mean - classical.macro_emission_mean).abs()
            + (core.macro_emission_peak - classical.macro_emission_peak).abs();
        let mut residual_regions = 0.0f64;
        let mut regions = Vec::with_capacity(core.regions.len());
        for row in &core.regions {
            let class_row = classical
                .regions
                .iter()
                .find(|candidate| candidate.region == row.region);
            if let Some(class_row) = class_row {
                residual_regions += (row.visibility - class_row.visibility).abs()
                    + (row.radiance - class_row.radiance).abs()
                    + (row.material_luma - class_row.material_luma).abs()
                    + (row.saturation - class_row.saturation).abs()
                    + (row.contact_support - class_row.contact_support).abs();
            }
            let detail = complex
                .regions
                .get(&row.region)
                .ok_or_else(|| "render projection lost region chart".to_string())?;
            regions.push(ProjectedRegionSample {
                region: row.region,
                visibility: row.visibility,
                radiance: row.radiance,
                material_luma: row.material_luma,
                saturation: row.saturation,
                contact_support: row.contact_support,
                observed: matches!(detail.provenance, Provenance::Observed),
            });
        }
        let region_count = regions.len().max(1) as f64;
        let classical_limit_residual =
            (residual_channels + residual_regions / region_count) / 12.0;
        let observed_regions = regions.iter().filter(|row| row.observed).count();
        Ok(Self {
            schema: "rheo-holomovement-render-projection/1".into(),
            observer_id: observer.id,
            steps,
            visibility_mass: core.visibility_mass,
            luma_mean: core.luma_mean,
            luma_contrast: core.luma_contrast,
            saturation: core.saturation,
            material_luma: core.material_luma,
            openness: core.openness,
            aperture: core.aperture,
            region_scale: core.region_scale,
            macro_material_luma: core.macro_material_luma,
            macro_material_chroma: core.macro_material_chroma,
            macro_emission_mean: core.macro_emission_mean,
            macro_emission_peak: core.macro_emission_peak,
            regions,
            observed_regions,
            inferred_regions: complex.regions.len().saturating_sub(observed_regions),
            classical_limit_residual,
            classical_limit_visibility_mass: classical.visibility_mass,
            classical_limit_luma_mean: classical.luma_mean,
            classical_limit_luma_contrast: classical.luma_contrast,
            classical_limit_saturation: classical.saturation,
            classical_limit_material_luma: classical.material_luma,
            classical_limit_openness: classical.openness,
            classical_limit_aperture: classical.aperture,
            classical_limit_region_scale: classical.region_scale,
            classical_limit_macro_material_luma: classical.macro_material_luma,
            classical_limit_macro_material_chroma: classical.macro_material_chroma,
            classical_limit_macro_emission_mean: classical.macro_emission_mean,
            classical_limit_macro_emission_peak: classical.macro_emission_peak,
        })
    }

    pub fn lighting_calibration(&self) -> CoreLightingCalibration {
        CoreLightingCalibration {
            ambient_scale: (0.85 + 0.30 * self.luma_mean).clamp(0.85, 1.25),
            direct_scale: (0.70 + 1.20 * self.luma_contrast).clamp(0.70, 1.30),
            material_scale: (0.5 + self.material_luma).clamp(0.5, 1.5),
        }
    }

    /// Core material/luminaire closure from the observed global material and
    /// feature p-set channels (11..14).
    pub fn material_closure(&self) -> CoreMaterialClosure {
        let material_luma = self.macro_material_luma.clamp(0.0, 1.0) as f32;
        let material_chroma = self.macro_material_chroma.clamp(0.0, 1.0) as f32;
        let emission_mean = self.macro_emission_mean.clamp(0.0, 1.0) as f32;
        let emission_peak = self.macro_emission_peak.clamp(0.0, 1.0) as f32;
        CoreMaterialClosure {
            lamp_white_mix: (0.10 + 0.08 * emission_mean.clamp(0.0, 1.0)).clamp(0.06, 0.25),
            lamp_radiance: (0.78 + 0.14 * emission_peak.clamp(0.0, 1.0)).clamp(0.78, 1.05),
            trim_level: (0.80 + 0.48 * material_luma.clamp(0.0, 1.0)).clamp(0.80, 1.10),
            trim_neutral_tint: (0.55 - 0.35 * material_chroma.clamp(0.0, 1.0))
                .clamp(0.20, 0.55),
            material_luma,
            material_chroma,
            emission_mean,
            emission_peak,
        }
    }

    /// Core aerial in-scatter closure from p-set openness/aperture/scale.
    pub fn aerial_haze_closure(&self) -> CoreAerialHazeClosure {
        let openness = (0.5 * self.openness.clamp(0.0, 1.0)
            + self.aperture.clamp(0.0, 1.0))
        .clamp(0.005, 0.5) as f32;
        let path_scale = (self.region_scale as f32).clamp(0.25, 8.0);
        CoreAerialHazeClosure {
            start_distance: (0.55 * path_scale).clamp(0.75, 3.0),
            extinction: (2.5 * openness / path_scale).clamp(0.002, 0.25),
            max_scatter: (0.5 + 1.5 * openness).clamp(0.35, 0.85),
            gain: (0.25 + 2.2 * openness).clamp(0.2, 0.75),
            path_scale,
            openness,
        }
    }

    pub fn all_finite(&self) -> bool {
        self.visibility_mass.is_finite()
            && self.luma_mean.is_finite()
            && self.luma_contrast.is_finite()
            && self.saturation.is_finite()
            && self.material_luma.is_finite()
            && self.openness.is_finite()
            && self.aperture.is_finite()
            && self.region_scale.is_finite()
            && self.macro_material_luma.is_finite()
            && self.macro_material_chroma.is_finite()
            && self.macro_emission_mean.is_finite()
            && self.macro_emission_peak.is_finite()
            && self.classical_limit_residual.is_finite()
            && self.regions.iter().all(|row| {
                row.visibility.is_finite()
                    && row.radiance.is_finite()
                    && row.material_luma.is_finite()
                    && row.saturation.is_finite()
                    && row.contact_support.is_finite()
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::complex::Complex;
    use crate::order::OrderHierarchy;
    use crate::prespace::{ContactMatrix, PSet, PreSpaceComplex, Provenance, RegionChart, RegionId};
    use crate::projection::pre_space_display_observer;

    fn complex(contact: f64) -> PreSpaceComplex {
        let regions = vec![
            RegionChart {
                id: RegionId(0),
                scale: 0,
                rank: 2,
                measure: 1.0,
                boundary: Vec::new(),
                provenance: Provenance::Observed,
                uncertainty: 0.0,
            },
            RegionChart {
                id: RegionId(1),
                scale: 0,
                rank: 2,
                measure: 1.0,
                boundary: Vec::new(),
                provenance: Provenance::Inferred,
                uncertainty: 0.1,
            },
        ];
        let mut pset = PSet::new(11).unwrap();
        for (region, light, saturation) in [(0, 0.2, 0.3), (1, 0.8, 0.6)] {
            let mut values = vec![Complex::new(1.0, 0.0); 11];
            values[0] = Complex::new(if region == 0 { 2.0 } else { 1.0 }, 0.0);
            values[3] = Complex::new(light, 0.0);
            values[4] = Complex::new(0.1, 0.0);
            values[7] = Complex::new(0.2, 0.0);
            values[9] = Complex::new(0.5, 0.0);
            values[10] = Complex::new(saturation, 0.0);
            pset.set(RegionId(region), values).unwrap();
        }
        let mut matrix = ContactMatrix::new();
        if contact > 0.0 {
            matrix
                .set(RegionId(0), RegionId(1), Complex::new(contact, 0.0))
                .unwrap();
            matrix
                .set(RegionId(1), RegionId(0), Complex::new(contact, 0.0))
                .unwrap();
        }
        PreSpaceComplex::new(
            regions,
            pset,
            matrix,
            vec![OrderHierarchy::from_samples(&[0.0, 1.0, 2.0], 2).unwrap()],
        )
        .unwrap()
    }

    #[test]
    fn render_projection_records_classical_limit_residual_and_provenance() {
        let coupled = complex(0.6);
        let observer = pre_space_display_observer(&coupled).unwrap();
        let zero = CoreRenderProjection::project(&coupled, &observer, 0.1, 0).unwrap();
        assert_eq!(zero.classical_limit_residual, 0.0);
        assert!(zero.all_finite());
        assert_eq!(zero.observed_regions, 1);
        assert_eq!(zero.inferred_regions, 1);
        let step = CoreRenderProjection::project(&coupled, &observer, 0.1, 1).unwrap();
        assert!(step.classical_limit_residual > 0.0);
        assert!(step.all_finite());
        assert_eq!(step.schema, "rheo-holomovement-render-projection/1");
        let disconnected = complex(0.0);
        let observer = pre_space_display_observer(&disconnected).unwrap();
        let zero = CoreRenderProjection::project(&disconnected, &observer, 0.1, 0).unwrap();
        assert_eq!(zero.classical_limit_residual, 0.0);
        assert!(zero.regions[0].observed);
        assert!(!zero.regions[1].observed);
        let calibration = step.lighting_calibration();
        assert!(calibration.ambient_scale.is_finite() && calibration.ambient_scale > 0.0);
        assert!(calibration.direct_scale.is_finite() && calibration.direct_scale > 0.0);
        assert!(calibration.material_scale.is_finite() && calibration.material_scale > 0.0);
        let haze = step.aerial_haze_closure();
        assert!(haze.start_distance.is_finite() && haze.start_distance >= 0.75);
        assert!(haze.extinction.is_finite() && haze.extinction > 0.0);
        assert!(haze.gain.is_finite() && haze.gain > 0.0);
        assert!((0.005..=0.5).contains(&haze.openness));
        let material = step.material_closure();
        assert!(material.lamp_white_mix.is_finite());
        assert!(material.trim_level.is_finite());
        assert!(material.material_luma.is_finite());
    }
}
