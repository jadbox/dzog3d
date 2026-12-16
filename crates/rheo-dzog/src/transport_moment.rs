//! Registry of analytic fast transport moments.
//!
//! AO, haze, material/role shading, sky/ambient and luminaire flux are kept
//! because they are useful fast closures, but each must be named, measured on
//! the same Holon support/seed records, and later compared against the one
//! reference field transport (`flux(p, n)` / cascade). This module only owns
//! the explicit registry and its honesty fields; it never creates a second
//! geometry or transport world.

use serde::{Deserialize, Serialize};

use crate::provenance::Origin;

/// The five analytic fast moments currently active on the exact-architecture
/// render path.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransportMomentKind {
    ContactAo,
    AerialHaze,
    MaterialFormReflectance,
    SkyAmbient,
    LuminaireFlux,
}

/// One named analytic moment with its measure, inputs and remaining gaps.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TransportMoment {
    pub kind: TransportMomentKind,
    pub id: String,
    /// Human-readable mathematical/algorithmic measure.
    pub measure: String,
    /// Records/sections this moment reads.
    pub inputs: Vec<String>,
    pub enabled_by_default: bool,
    pub enabled: bool,
    pub provenance: Origin,
    /// True when all scales/colours come from seed records; false records
    /// remaining fixed priors that B2 must seed or gate.
    pub seed_derived: bool,
    /// True when the moment reads the one Holon support authority.
    pub reads_shared_support: bool,
    /// Fixed constants still present in this moment, named for B2/B4.
    pub fixed_priors: Vec<String>,
    /// Spatial/energy agreement tolerance vs the field transport (None = not
    /// measured yet; B4 fills this).
    pub agreement_tolerance: Option<f32>,
}

impl TransportMoment {
    pub fn validate(&self) -> Result<(), String> {
        if self.id.trim().is_empty() {
            return Err("transport moment id is empty".into());
        }
        if self.measure.trim().is_empty() || self.inputs.is_empty() {
            return Err(format!("transport moment {} lacks measure/inputs", self.id));
        }
        if !self.enabled && self.enabled_by_default {
            return Err(format!(
                "transport moment {} is disabled although default-enabled",
                self.id
            ));
        }
        if self.provenance == Origin::Observed {
            return Err(format!(
                "transport moment {} is an inferred closure, not observed evidence",
                self.id
            ));
        }
        if let Some(tolerance) = self.agreement_tolerance {
            if !tolerance.is_finite() || tolerance < 0.0 {
                return Err(format!("transport moment {} tolerance is invalid", self.id));
            }
        }
        Ok(())
    }
}

/// Build the explicit moment registry. All moments stay enabled by default
/// during the one-field-transport experiment (B4 decides retention by measured
/// agreement/cost, never by deleting useful visual code first).
pub fn transport_moment_registry() -> Vec<TransportMoment> {
    vec![
        TransportMoment {
            kind: TransportMomentKind::ContactAo,
            id: "contact_ao".into(),
            measure: "seed-metric seam contact darkening (q2_contact_ao) + Holon plane-wedge crease AO; horizontal floor mask disabled to avoid open-doorway threshold bands".into(),
            inputs: vec![
                "holon_support_plane_wedge".into(),
                "room_metric_frame".into(),
                "surface_normal".into(),
            ],
            enabled_by_default: true,
            enabled: true,
            provenance: Origin::Inferred,
            seed_derived: true,
            reads_shared_support: true,
            fixed_priors: vec![
                "contact falloff scales 0.42/0.68/0.86/0.34 m".into(),
                "wall/ceiling AO weights and min AO floors".into(),
            ],
            agreement_tolerance: None,
        },
        TransportMoment {
            kind: TransportMomentKind::AerialHaze,
            id: "aerial_haze".into(),
            measure: "aerial in-scatter along view path: haze_t = clamp(1-exp(-(t-1.8)*0.070),0,0.62), mix*0.42".into(),
            inputs: vec![
                "seed_sky_horizon".into(),
                "seed_sky_zenith".into(),
                "view_path_length".into(),
            ],
            enabled_by_default: true,
            enabled: true,
            provenance: Origin::Inferred,
            seed_derived: false,
            reads_shared_support: false,
            fixed_priors: vec![
                "start distance 1.8 m".into(),
                "extinction 0.070".into(),
                "max haze 0.62".into(),
                "haze gain 0.42".into(),
            ],
            agreement_tolerance: None,
        },
        TransportMoment {
            kind: TransportMomentKind::MaterialFormReflectance,
            id: "material_form_reflectance".into(),
            measure: "seed material/form/role reflectance with FormSpec micro-form, brick/wood derivatives and harmonic appearance bands".into(),
            inputs: vec![
                "seed_material_records".into(),
                "seed_form_scales".into(),
                "seed_appearance_bands".into(),
                "holon_surface_carrier".into(),
            ],
            enabled_by_default: true,
            enabled: true,
            provenance: Origin::Inferred,
            seed_derived: true,
            reads_shared_support: true,
            fixed_priors: vec![
                "architectural role luminance levels".into(),
                "masonry board/brick fallback ratios".into(),
            ],
            agreement_tolerance: None,
        },
        TransportMoment {
            kind: TransportMomentKind::SkyAmbient,
            id: "sky_ambient".into(),
            measure: "hemisphere sky/sun visibility over the one Holon support + seed sky/ambient records".into(),
            inputs: vec![
                "holon_support".into(),
                "seed_sky_records".into(),
                "hemisphere_visibility".into(),
            ],
            enabled_by_default: true,
            enabled: true,
            provenance: Origin::Inferred,
            seed_derived: true,
            reads_shared_support: true,
            fixed_priors: vec![
                "cosine hemisphere quadrature order 8".into(),
            ],
            agreement_tolerance: None,
        },
        TransportMoment {
            kind: TransportMomentKind::LuminaireFlux,
            id: "luminaire_flux".into(),
            measure: "delta light transport from seed emissive luminaire records + observed emitters + fitted ambient/direct balance".into(),
            inputs: vec![
                "seed_emissive_materials".into(),
                "architecture_luminaires".into(),
                "observed_emitters".into(),
                "holon_support".into(),
            ],
            enabled_by_default: true,
            enabled: true,
            provenance: Origin::Inferred,
            seed_derived: true,
            reads_shared_support: true,
            fixed_priors: vec![
                "emissive light gain 12.0".into(),
                "default ambient [0.04,0.05,0.035] / light gain 0.75".into(),
            ],
            agreement_tolerance: None,
        },
    ]
}

/// Validate a registry and ensure every kind appears exactly once.
pub fn validate_transport_moment_registry(
    moments: &[TransportMoment],
) -> Result<(), String> {
    let mut seen = Vec::new();
    for moment in moments {
        moment.validate()?;
        if seen.contains(&moment.kind) {
            return Err(format!("duplicate transport moment kind {:?}", moment.kind));
        }
        seen.push(moment.kind);
    }
    for kind in [
        TransportMomentKind::ContactAo,
        TransportMomentKind::AerialHaze,
        TransportMomentKind::MaterialFormReflectance,
        TransportMomentKind::SkyAmbient,
        TransportMomentKind::LuminaireFlux,
    ] {
        if !seen.contains(&kind) {
            return Err(format!("missing transport moment kind {:?}", kind));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_is_complete_unique_and_all_moments_default_enabled() {
        let moments = transport_moment_registry();
        validate_transport_moment_registry(&moments).unwrap();
        assert_eq!(moments.len(), 5);
        assert!(moments.iter().all(|moment| moment.enabled));
        assert!(moments.iter().all(|moment| moment.enabled_by_default));
        assert!(moments.iter().all(|moment| moment.provenance == Origin::Inferred));
        assert!(moments.iter().all(|moment| moment.agreement_tolerance.is_none()));
        assert!(moments.iter().any(|moment| moment.kind == TransportMomentKind::ContactAo));
        assert!(moments.iter().any(|moment| moment.kind == TransportMomentKind::AerialHaze));
        assert!(moments
            .iter()
            .any(|moment| moment.kind == TransportMomentKind::MaterialFormReflectance));
        assert!(moments.iter().any(|moment| moment.kind == TransportMomentKind::SkyAmbient));
        assert!(moments.iter().any(|moment| moment.kind == TransportMomentKind::LuminaireFlux));
        // Unseeded moment must honestly expose its fixed priors.
        let haze = moments
            .iter()
            .find(|moment| moment.kind == TransportMomentKind::AerialHaze)
            .unwrap();
        assert!(!haze.seed_derived);
        assert!(!haze.fixed_priors.is_empty());
    }

    #[test]
    fn duplicate_or_invalid_moment_is_rejected() {
        let mut moments = transport_moment_registry();
        let duplicate = moments[0].clone();
        moments.push(duplicate);
        assert!(validate_transport_moment_registry(&moments).is_err());
        let mut bad = transport_moment_registry();
        bad[0].provenance = Origin::Observed;
        assert!(validate_transport_moment_registry(&bad).is_err());
    }
}
