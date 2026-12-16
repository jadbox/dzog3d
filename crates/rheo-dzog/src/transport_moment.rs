//! Registry of analytic fast transport moments.
//!
//! AO, haze, material/role shading, sky/ambient and luminaire flux are kept
//! because they are useful fast closures, but each must be named, measured on
//! the same Holon support/seed records, and later compared against the one
//! reference field transport (`flux(p, n)` / cascade). This module only owns
//! the explicit registry and its honesty fields; it never creates a second
//! geometry or transport world.

use serde::{Deserialize, Serialize};

use crate::implicate::ImplicateSeed;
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

/// Seed-derived parameters for the aerial-haze moment.
///
/// The seed carries no explicit air-medium record, so the closure measures two
/// seed invariants: the observed opening/aperture share and the recurrent
/// motor path scale. Formula normalisation constants remain named priors in
/// the registry; the rendered haze itself varies with the seed instead of
/// being four fixed shader literals.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AerialHazeClosure {
    /// Distance where in-scatter starts (metres).
    pub start_distance: f32,
    /// Extinction per metre.
    pub extinction: f32,
    /// Maximum in-scatter fraction.
    pub max_scatter: f32,
    /// In-scatter gain.
    pub gain: f32,
    /// Seed recurrent motor path scale (metres).
    pub path_scale: f32,
    /// Seed aperture/opening share.
    pub openness: f32,
}

impl AerialHazeClosure {
    /// Measure the haze closure from one seed.
    pub fn from_seed(seed: &ImplicateSeed) -> Self {
        let stats = seed.stats();
        let heat_aperture = stats.heat_mean[2].clamp(0.0, 1.0);
        let total_weight: f32 = seed.rooms.iter().map(|room| room.weight).sum();
        let room_open = if total_weight > 0.0 {
            (seed
                .rooms
                .iter()
                .map(|room| room.opening_share.clamp(0.0, 1.0) * room.weight)
                .sum::<f32>()
                / total_weight)
                .clamp(0.0, 1.0)
        } else {
            heat_aperture
        };
        let openness = (0.5 * room_open + heat_aperture).clamp(0.005, 0.5);

        let mut weighted_length = 0.0f64;
        let mut weight_sum = 0.0f64;
        for motor in &seed.motors {
            let length = (motor.translation[0].powi(2)
                + motor.translation[1].powi(2)
                + motor.translation[2].powi(2))
            .sqrt();
            if motor.weight > 0.0 && length.is_finite() && length > 1.0e-3 {
                weighted_length += f64::from(length) * f64::from(motor.weight);
                weight_sum += f64::from(motor.weight);
            }
        }
        let bounds = seed.bounds.size();
        let horizontal = bounds[0].max(bounds[2]).max(seed.support_cell);
        let path_scale = if weight_sum > 0.0 {
            (weighted_length / weight_sum) as f32
        } else {
            horizontal * 0.5
        }
        .clamp(seed.support_cell.max(0.25), horizontal.max(seed.support_cell.max(0.25)));

        let start_distance = (0.55 * path_scale).clamp(0.75, 3.0);
        let extinction = (2.5 * openness / path_scale).clamp(0.002, 0.25);
        let max_scatter = (0.5 + 1.5 * openness).clamp(0.35, 0.85);
        let gain = (0.25 + 2.2 * openness).clamp(0.2, 0.75);
        Self {
            start_distance,
            extinction,
            max_scatter,
            gain,
            path_scale,
            openness,
        }
    }

    /// Analytic in-scatter fraction along a view path of length `t` metres.
    pub fn scatter_fraction(&self, t: f32) -> f32 {
        if !t.is_finite() {
            return 0.0;
        }
        (1.0 - (-(t - self.start_distance).max(0.0) * self.extinction).exp())
            .clamp(0.0, self.max_scatter)
    }

    pub fn to_uniform(&self) -> [f32; 4] {
        [self.start_distance, self.extinction, self.max_scatter, self.gain]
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
            measure: "aerial in-scatter along view path from AerialHazeClosure::from_seed: haze_t = clamp(1-exp(-(t-start)*extinction),0,max), mix*gain; start=clamp(0.55*path,0.75,3), extinction=clamp(2.5*openness/path,0.002,0.25), max=clamp(0.5+1.5*openness,0.35,0.85), gain=clamp(0.25+2.2*openness,0.2,0.75)".into(),
            inputs: vec![
                "seed_sky_horizon".into(),
                "seed_sky_zenith".into(),
                "seed_motors".into(),
                "seed_atom_aperture_heat".into(),
                "seed_room_opening_share".into(),
                "view_path_length".into(),
            ],
            enabled_by_default: true,
            enabled: true,
            provenance: Origin::Inferred,
            seed_derived: true,
            reads_shared_support: false,
            fixed_priors: vec![
                "closure normalisation 0.55/2.5/0.5/1.5/0.25/2.2".into(),
                "closure clamps [0.75,3.0]/[0.002,0.25]/[0.35,0.85]/[0.2,0.75]".into(),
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
    use crate::implicate::SeedHeat;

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
        // Seed-derived haze still honestly exposes its closure priors.
        let haze = moments
            .iter()
            .find(|moment| moment.kind == TransportMomentKind::AerialHaze)
            .unwrap();
        assert!(haze.seed_derived);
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
    fn closure_seed() -> ImplicateSeed {
        use crate::implicate::{SeedBounds, SeedHeat, SeedMotor, SeedPlane, SeedRoom};
        let mut seed = ImplicateSeed::new(
            0.25,
            SeedBounds { min: [-1.0; 3], max: [6.0, 4.0, 5.0] },
            4,
            [0u8; 32],
        )
        .unwrap();
        let mut atom = crate::implicate::SeedAtom {
            position: [1.0; 3],
            plane: SeedPlane::default(),
            distinction: [0.0; 4],
            heat: SeedHeat::new(0.0, 0.0, 0.04, 0.0).unwrap(),
            scale: 0,
            material: 0,
            provenance: Origin::Observed,
            observations: 1,
            residual: 0.0,
        };
        atom.heat = SeedHeat::new(0.0, 0.0, 0.04, 0.0).unwrap();
        seed.atoms.push(atom);
        seed.motors.push(SeedMotor {
            translation: [3.0, 0.0, 0.0],
            rotor: [0.0, 0.0, 0.0, 1.0],
            weight: 10.0,
            scale: 1,
        });
        seed.rooms.push(SeedRoom {
            wall: 0,
            accent: 0,
            floor: 0,
            ceiling: 0,
            weight: 1.0,
            width_scale: 1.0,
            depth_scale: 1.0,
            height_scale: 1.0,
            opening_share: 0.12,
            neighbors: [u16::MAX; 4],
        });
        seed
    }

    #[test]
    fn aerial_haze_closure_derives_from_seed_records() {
        let mut seed = closure_seed();
        let closed = AerialHazeClosure::from_seed(&seed);
        assert!(closed.extinction.is_finite() && closed.extinction > 0.0);
        assert!((closed.path_scale - 3.0).abs() < 1.0e-3);
        assert!(closed.scatter_fraction(0.0) == 0.0);
        assert!(closed.scatter_fraction(100.0).abs() <= closed.max_scatter + 1.0e-6);
        assert!(closed.scatter_fraction(10.0) > closed.scatter_fraction(2.0));
        // More open aperture heat must increase extinction and gain.
        seed.atoms[0].heat = SeedHeat::new(0.0, 0.0, 0.40, 0.0).unwrap();
        let open = AerialHazeClosure::from_seed(&seed);
        assert!(open.openness > closed.openness);
        assert!(open.extinction > closed.extinction);
        assert!(open.gain > closed.gain);
        // Different motor path scale changes both distance and extinction.
        seed.motors[0].translation = [9.0, 0.0, 0.0];
        let long = AerialHazeClosure::from_seed(&seed);
        assert!(long.path_scale > open.path_scale);
        assert!(long.start_distance > open.start_distance);
        assert!(long.extinction < open.extinction);
        assert_eq!(open.to_uniform()[1], open.extinction);
    }
}
