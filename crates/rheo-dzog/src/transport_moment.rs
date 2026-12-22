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
        // Every surface/transport closure must read the one shared Holon
        // support. Aerial haze is a view-path radiance closure, not a surface
        // moment, and is the only declared exception.
        if self.kind != TransportMomentKind::AerialHaze && !self.reads_shared_support {
            return Err(format!(
                "transport moment {} must read the one shared support",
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
    /// Derive the haze closure from the core pre-space projection p-set
    /// channels (openness/aperture/region scale).
    pub fn from_core_projection(
        projection: &rheo_holomovement::CoreRenderProjection,
    ) -> Self {
        let closure = projection.aerial_haze_closure();
        Self {
            start_distance: closure.start_distance,
            extinction: closure.extinction,
            max_scatter: closure.max_scatter,
            gain: closure.gain,
            path_scale: closure.path_scale,
            openness: closure.openness,
        }
    }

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

/// Seed-derived luminaire/trim reflectance closure.
///
/// Replaces fixed shader literals for luminaire whitening/radiance and crown
/// trim level/tint. The values are measured from the seed material records
/// (mean albedo luma, mean chroma) and observed feature emission records;
/// formula normalisation/clamp constants remain named priors in the registry.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct MaterialClosure {
    /// Mix from pure white toward the seed luminaire tint.
    pub lamp_white_mix: f32,
    /// Seed luminaire core radiance.
    pub lamp_radiance: f32,
    /// Crown trim luminance level passed to `role_luma_base`.
    pub trim_level: f32,
    /// Mix of crown trim toward warm-neutral paint.
    pub trim_neutral_tint: f32,
    pub material_luma: f32,
    pub material_chroma: f32,
    pub emission_mean: f32,
    pub emission_peak: f32,
}

impl MaterialClosure {
    /// Derive the luminaire/trim reflectance closure directly from a core
    /// material closure record.
    pub fn from_core_material(closure: &rheo_holomovement::CoreMaterialClosure) -> Self {
        Self {
            lamp_white_mix: closure.lamp_white_mix,
            lamp_radiance: closure.lamp_radiance,
            trim_level: closure.trim_level,
            trim_neutral_tint: closure.trim_neutral_tint,
            material_luma: closure.material_luma,
            material_chroma: closure.material_chroma,
            emission_mean: closure.emission_mean,
            emission_peak: closure.emission_peak,
        }
    }

    /// Derive the luminaire/trim reflectance closure from a core observer
    /// projection's global material/feature p-set channels.
    pub fn from_core_projection(
        projection: &rheo_holomovement::CoreRenderProjection,
    ) -> Self {
        Self::from_core_material(&projection.material_closure())
    }

    pub fn from_seed(seed: &ImplicateSeed) -> Self {
        let weight_sum: f64 = seed
            .materials
            .iter()
            .map(|material| f64::from(material.weight.max(1.0e-6)))
            .sum();
        let mut luma = 0.0f64;
        let mut chroma = 0.0f64;
        if weight_sum > 0.0 {
            for material in &seed.materials {
                let weight = f64::from(material.weight.max(1.0e-6));
                let l = 0.2126 * f64::from(material.albedo[0])
                    + 0.7152 * f64::from(material.albedo[1])
                    + 0.0722 * f64::from(material.albedo[2]);
                luma += l * weight;
                let max = material.albedo[0].max(material.albedo[1]).max(material.albedo[2]);
                let min = material.albedo[0].min(material.albedo[1]).min(material.albedo[2]);
                chroma += f64::from(max - min) * weight;
            }
        } else if !seed.materials.is_empty() {
            let n = seed.materials.len() as f64;
            for material in &seed.materials {
                let l = 0.2126 * f64::from(material.albedo[0])
                    + 0.7152 * f64::from(material.albedo[1])
                    + 0.0722 * f64::from(material.albedo[2]);
                luma += l;
                let max = material.albedo[0].max(material.albedo[1]).max(material.albedo[2]);
                let min = material.albedo[0].min(material.albedo[1]).min(material.albedo[2]);
                chroma += f64::from(max - min);
            }
            luma /= n;
            chroma /= n;
        }
        let inv = if weight_sum > 0.0 {
            1.0 / weight_sum
        } else if !seed.materials.is_empty() {
            1.0 / seed.materials.len() as f64
        } else {
            1.0
        };
        let material_luma = (luma * inv) as f32;
        let material_chroma = (chroma * inv) as f32;
        let total_feature_weight: f32 = seed.features.iter().map(|f| f.weight.max(0.0)).sum();
        let emission_mean = if total_feature_weight > 0.0 {
            seed.features
                .iter()
                .map(|f| f.emission.max(0.0) * f.weight.max(0.0))
                .sum::<f32>()
                / total_feature_weight
        } else {
            0.0
        };
        let emission_peak = seed
            .features
            .iter()
            .map(|f| f.emission.max(0.0))
            .fold(0.0f32, f32::max);
        let lamp_white_mix = (0.10 + 0.08 * emission_mean.clamp(0.0, 1.0)).clamp(0.06, 0.25);
        let lamp_radiance = (0.78 + 0.14 * emission_peak.clamp(0.0, 1.0)).clamp(0.78, 1.05);
        let trim_level = (0.80 + 0.48 * material_luma.clamp(0.0, 1.0)).clamp(0.80, 1.10);
        let trim_neutral_tint =
            (0.55 - 0.35 * material_chroma.clamp(0.0, 1.0)).clamp(0.20, 0.55);
        Self {
            lamp_white_mix,
            lamp_radiance,
            trim_level,
            trim_neutral_tint,
            material_luma,
            material_chroma,
            emission_mean,
            emission_peak,
        }
    }

    pub fn to_uniform(&self) -> [f32; 4] {
        [
            self.lamp_white_mix,
            self.lamp_radiance,
            self.trim_level,
            self.trim_neutral_tint,
        ]
    }
}

/// Seed-derived ambient/direct/bounce/sky balance used as the default when a
/// bundle has no fitted lighting override. Replaces the fixed `ArchFit` default
/// literals with measurements from the seed material/feature records; formula
/// normalisation priors stay named in the moment registry.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LightingClosure {
    pub ambient: [f32; 3],
    pub light_gain: f32,
    pub bounce_gain: f32,
    pub sky_gain: f32,
    pub material_luma: f32,
    pub material_chroma: f32,
    pub emission_peak: f32,
    /// Radiance-to-light calibration: emitted power × this is the light
    /// intensity at unit falloff. Seed-derived from measured material luma
    /// and emission peak (was a fixed 12.0 before G6).
    pub emissive_gain: f32,
    /// Downward ceiling-luminaire lobe gain. Derived from the seed contrast
    /// (emission peak and darkness of material albedo).
    pub ceiling_spot_gain: f32,
    /// Local display-panel spill gain: measured material chroma drives how
    /// much colour a panel spills into its room.
    pub screen_spill_gain: f32,
    /// Wall-sconce hemisphere gain, same measured chroma law at lower weight.
    pub wall_lamp_gain: f32,
    /// Observed-support high-pass carrier gain.
    pub observed_detail_gain: f32,
    /// GI field display weight.
    pub gi_display_gain: f32,
    /// Terrain-dust concavity gain.
    pub dust_gain: f32,
    /// Surface relief normal-perturbation gain.
    pub relief_gain: f32,
    /// AO field blend weight.
    pub ao_blend: f32,
    /// Direct-light calibration.
    pub direct_gain: f32,
}

impl LightingClosure {
    /// Derive the complete renderer lighting closure from the core pre-space
    /// observer projection (core-seed bundles): material luma/chroma and
    /// contrast replace the legacy seed-material closure on that path.
    pub fn from_core_projection(
        projection: &rheo_holomovement::CoreRenderProjection,
    ) -> Self {
        let luma = (projection.material_luma as f32).clamp(0.0, 1.0);
        let chroma = (projection.saturation as f32).clamp(0.0, 1.0);
        let peak = (projection.luma_mean as f32).clamp(0.0, 1.0);
        let fill = (0.03 + 0.06 * luma).clamp(0.025, 0.09);
        let ambient = [fill, fill, fill];
        let light_gain = (0.35 + 0.20 * luma + 0.35 * peak).clamp(0.35, 1.10);
        let bounce_gain = (0.75 + 0.55 * luma).clamp(0.70, 1.20);
        let sky_gain = (0.85 + 0.35 * luma).clamp(0.80, 1.20);
        let emissive_gain = (6.0 + 12.0 * peak + 12.0 * luma).clamp(8.0, 14.0);
        let ceiling_spot_gain = (1.5 + 3.4 * peak + 2.5 * (1.0 - luma)).clamp(2.5, 7.0);
        let screen_spill_gain = (0.6 + 5.2 * chroma).clamp(0.6, 2.4);
        let wall_lamp_gain = (0.25 + 1.6 * chroma).clamp(0.2, 1.0);
        let observed_detail_gain = (0.65 + 0.6 * luma).clamp(0.65, 0.85);
        let gi_display_gain = (0.08 + 0.10 * bounce_gain).clamp(0.08, 0.20);
        let dust_gain = (0.20 + 0.8 * chroma).clamp(0.2, 0.5);
        let relief_gain = (0.35 + 0.8 * chroma).clamp(0.35, 0.65);
        let ao_blend = (0.55 + 0.8 * luma).clamp(0.65, 0.85);
        let direct_gain = (0.85 + 0.6 * luma).clamp(0.85, 1.05);
        Self {
            ambient,
            light_gain,
            bounce_gain,
            sky_gain,
            material_luma: luma,
            material_chroma: chroma,
            emission_peak: peak,
            emissive_gain,
            ceiling_spot_gain,
            screen_spill_gain,
            wall_lamp_gain,
            observed_detail_gain,
            gi_display_gain,
            dust_gain,
            relief_gain,
            ao_blend,
            direct_gain,
        }
    }

    pub fn from_seed(seed: &ImplicateSeed) -> Self {
        let material = MaterialClosure::from_seed(seed);
        let luma = material.material_luma.clamp(0.0, 1.0);
        let chroma = material.material_chroma.clamp(0.0, 1.0);
        let peak = material.emission_peak.clamp(0.0, 1.0);
        let fill = (0.03 + 0.06 * luma).clamp(0.025, 0.09);
        // Ambient fill is neutral: measured material albedo already carries
        // the scene's hue, and a fixed warm/green ambient tint would double-
        // tint every measured palette and desaturate gray supports.
        let ambient = [fill, fill, fill];
        let light_gain = (0.35 + 0.20 * luma + 0.35 * peak).clamp(0.35, 1.10);
        let bounce_gain = (0.75 + 0.55 * luma).clamp(0.70, 1.20);
        let sky_gain = (0.85 + 0.35 * luma).clamp(0.80, 1.20);
        // Seed-derived closure laws replace the fixed per-style renderer
        // gains. Each formula is a normalisation prior around the measured
        // material luma/chroma/emission, not a game style.
        let emissive_gain = (6.0 + 12.0 * peak + 12.0 * luma).clamp(8.0, 14.0);
        let ceiling_spot_gain = (1.5 + 3.4 * peak + 2.5 * (1.0 - luma)).clamp(2.5, 7.0);
        let screen_spill_gain = (0.6 + 5.2 * chroma).clamp(0.6, 2.4);
        let wall_lamp_gain = (0.25 + 1.6 * chroma).clamp(0.2, 1.0);
        let observed_detail_gain = (0.65 + 0.6 * luma).clamp(0.65, 0.85);
        let gi_display_gain = (0.08 + 0.10 * bounce_gain).clamp(0.08, 0.20);
        let dust_gain = (0.20 + 0.8 * chroma).clamp(0.2, 0.5);
        let relief_gain = (0.35 + 0.8 * chroma).clamp(0.35, 0.65);
        let ao_blend = (0.55 + 0.8 * luma).clamp(0.65, 0.85);
        let direct_gain = (0.85 + 0.6 * luma).clamp(0.85, 1.05);
        Self {
            ambient,
            light_gain,
            bounce_gain,
            sky_gain,
            material_luma: luma,
            material_chroma: chroma,
            emission_peak: peak,
            emissive_gain,
            ceiling_spot_gain,
            screen_spill_gain,
            wall_lamp_gain,
            observed_detail_gain,
            gi_display_gain,
            dust_gain,
            relief_gain,
            ao_blend,
            direct_gain,
        }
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
            measure: "continuous exact-architecture contact AO (q2_contact_ao: 8 cosine-weighted short arch-BVH rays, radius 0.58 m, strength 0.86, no support-cell grid) + Holon plane-wedge field AO on DDA/field surfaces only".into(),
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
                "contact falloff scales 0.42/0.68/0.86/0.34 m; arch BVH contact radius 0.58 m strength 0.86; DDA wedge cell*1.5".into(),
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
                "named shader consts ROLE_LUMA_*: floor 1.12, ceiling 0.125, facade 0.50, stone 0.30, beam 0.22, portal frame 0.085, reveal 0.07, corridor wall 0.105, wall 0.36, wall panel 0.56, decal 0.42; trim level/tint and trim reflectance gain 1.16 seed-closed via MaterialClosure; arch surface descriptors 34-44 (panel/screen/rib/accent/vent/machine)".into(),
                "named shader consts BRICK_BASE_WIDTH 0.52 / BRICK_ROW_ASPECT 0.4615 / BRICK_JOINT_U 0.030 / BRICK_JOINT_V 0.035; WOOD_PLANK_WIDTH 0.26 / WOOD_BOARD_ASPECT 2.2 / WOOD_SEAM 0.014 / WOOD_END_SEAM 0.010".into(),
                "architecture material-form family: observed panel p-sets keep tiled floor/coffered ceiling/painted accents; stone/wood p-sets use smooth cast floor slab, plain dark ceiling and muted cloth accent (arch4.z flag from seed material forms); closed interior roofs block direct sky flux; masonry smooth surfaces read the trilinear global GI support instead of the sparse local chart".into(),
                "MaterialClosure seed normalisation 0.80/0.48/0.55/0.35 and clamps".into(),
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
                "emissive light gain, ceiling/screen/wall emitter lobes and display gains seed-closed via LightingClosure (G6); output normalisation priors at most 14.0/7.0/2.4/1.0".into(),
                "default ambient [0.04,0.05,0.035] / light gain 0.75 fallback when no fit override; LightingClosure seed default 0.35/0.20/0.35 etc".into(),
                "arch luminaire quad emission 2.0; observed ceiling-feature emission gain 4.0; lamp white mix/radiance seed-closed via MaterialClosure".into(),
                "architecture ceiling/screen/wall cones: outer/inner cone constants 0.62/0.86, 0.02/0.55, 0.10/0.62; downward-facing pendant classification".into(),
                "architecture contrast: measured field/texture flatness selects ambient pool contrast (1.0+0.5*pool) and direct light contrast (9.2*LightingClosure.light_gain*pool^3; Q2 reference mean ~47, clipping <0.1%; ceiling-spot/thick-wall exposure balance; multi-height chambers)".into(),
                "active selection ranks flux/(6+0.25*d^2)".into(),
                "display law: observed-radiance frames use identity display (exposure 1); inferred reflectance frames use the one filmic curve + sRGB with exposure closed per bundle to the nearest observed view central world luma (3 GI settle probes, inverse-filmic iteration; env overrides skip)".into(),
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
        let mut private = transport_moment_registry();
        private[0].reads_shared_support = false;
        assert!(validate_transport_moment_registry(&private).is_err());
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
    #[test]
    fn material_closure_derives_from_seed_and_tracks_changes() {
        let seed = closure_seed();
        let low = MaterialClosure::from_seed(&seed);
        assert!(low.lamp_white_mix.is_finite() && low.lamp_white_mix >= 0.06);
        assert!(low.trim_level >= 0.80 && low.trim_level <= 1.10);
        assert!(low.trim_neutral_tint >= 0.20 && low.trim_neutral_tint <= 0.55);
        let mut changed = seed.clone();
        changed.materials = vec![crate::implicate::SeedMaterial {
            albedo: [0.80, 0.20, 0.20],
            roughness: 0.5,
            form: 0,
            weight: 1.0,
        }];
        changed.features = vec![crate::implicate::SeedFeature {
            room: 0,
            support: 2,
            material: 0,
            anchor: [0.0, 0.5],
            half_extent: [0.1, 0.1],
            emission: 0.9,
            weight: 1.0,
            provenance: crate::provenance::ProvenanceRecord::template_grammar(0),
        }];
        let high = MaterialClosure::from_seed(&changed);
        assert!(high.material_chroma > low.material_chroma);
        assert!(high.emission_peak > low.emission_peak);
        assert!(high.lamp_white_mix > low.lamp_white_mix);
        assert!(high.lamp_radiance > low.lamp_radiance);
        assert_ne!(high.to_uniform(), low.to_uniform());
    }
    #[test]
    fn lighting_closure_derives_from_seed_and_tracks_changes() {
        let seed = closure_seed();
        let low = LightingClosure::from_seed(&seed);
        assert!(low.ambient.iter().all(|v| v.is_finite() && *v > 0.0));
        assert!(low.light_gain >= 0.35 && low.light_gain <= 1.10);
        assert!(low.bounce_gain >= 0.70 && low.bounce_gain <= 1.20);
        assert!(low.sky_gain >= 0.80 && low.sky_gain <= 1.20);
        assert!(low.emissive_gain >= 8.0 && low.emissive_gain <= 14.0);
        assert!(low.ceiling_spot_gain >= 2.5 && low.ceiling_spot_gain <= 7.0);
        assert!(low.screen_spill_gain >= 0.6 && low.screen_spill_gain <= 2.4);
        assert!(low.wall_lamp_gain >= 0.2 && low.wall_lamp_gain <= 1.0);
        assert!(low.observed_detail_gain >= 0.65 && low.observed_detail_gain <= 0.85);
        assert!(low.gi_display_gain >= 0.08 && low.gi_display_gain <= 0.20);
        assert!(low.dust_gain >= 0.2 && low.dust_gain <= 0.5);
        assert!(low.relief_gain >= 0.35 && low.relief_gain <= 0.65);
        assert!(low.ao_blend >= 0.65 && low.ao_blend <= 0.85);
        assert!(low.direct_gain >= 0.85 && low.direct_gain <= 1.05);
        let mut bright = seed.clone();
        bright.materials = vec![crate::implicate::SeedMaterial {
            albedo: [0.9, 0.85, 0.8],
            roughness: 0.4,
            form: 0,
            weight: 1.0,
        }];
        let high = LightingClosure::from_seed(&bright);
        assert!(high.material_luma > low.material_luma);
        assert!(high.ambient[1] >= low.ambient[1]);
        assert!(high.light_gain > low.light_gain);
        assert!(high.bounce_gain > low.bounce_gain);
        assert!(high.emissive_gain > low.emissive_gain);
        assert!(high.observed_detail_gain >= low.observed_detail_gain);
        assert!(high.ao_blend > low.ao_blend);
        // A chromatic seed spills more colour and carries a stronger wall-lamp
        // lobe than a neutral grey seed.
        let mut chromatic = seed.clone();
        chromatic.materials = vec![crate::implicate::SeedMaterial {
            albedo: [0.85, 0.20, 0.25],
            roughness: 0.5,
            form: 0,
            weight: 1.0,
        }];
        let high_chroma = LightingClosure::from_seed(&chromatic);
        assert!(high_chroma.screen_spill_gain > low.screen_spill_gain);
        assert!(high_chroma.wall_lamp_gain > low.wall_lamp_gain);
        assert!(high_chroma.dust_gain > low.dust_gain);
        assert!(high_chroma.relief_gain > low.relief_gain);
    }
}
