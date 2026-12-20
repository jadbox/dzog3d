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

use crate::implicate::{ImplicateSeed, SeedFeature, SeedMaterial};
use crate::observed_world::{
    AppearanceFace, AppearanceOrder, AppearanceRecord, MaterialAppearance, ObservedFeature,
    ObservedMaterial, ObservedWorld, SpatialFormStats,
};
use crate::provenance::{Origin, ProducerRelation, ProvenanceRecord};
use crate::tuning::AppearanceOrderStyle;

/// Schema string carried by serialized surface-form tables.
pub const SURFACE_FORM_SCHEMA: &str = "rheo-surface-form/1";

/// One deterministic descriptor/prior table for every architecture, observed,
/// object and actor carrier. IDs below are the legacy `ARCH_FORM_*` values
/// (re-exported by `unfoldment` for compatibility); the table lives here so
/// `SurfaceForm` is the one source of form/optics/spatial data.
pub const SURFACE_FORM_DESCRIPTOR_WALL_MASONRY: u32 = 34;
pub const SURFACE_FORM_DESCRIPTOR_WALL_TIMBER: u32 = 35;
pub const SURFACE_FORM_DESCRIPTOR_CROWN_TRIM: u32 = 36;
pub const SURFACE_FORM_DESCRIPTOR_DARK_REVEAL: u32 = 37;
pub const SURFACE_FORM_DESCRIPTOR_DECAL: u32 = 38;
pub const SURFACE_FORM_DESCRIPTOR_WALL_PANEL: u32 = 39;
pub const SURFACE_FORM_DESCRIPTOR_SCREEN: u32 = 40;
pub const SURFACE_FORM_DESCRIPTOR_RIB: u32 = 41;
pub const SURFACE_FORM_DESCRIPTOR_ACCENT: u32 = 42;
pub const SURFACE_FORM_DESCRIPTOR_VENT: u32 = 43;
pub const SURFACE_FORM_DESCRIPTOR_MACHINE: u32 = 44;
pub const SURFACE_FORM_DESCRIPTOR_DOOR: u32 = 45;
pub const SURFACE_FORM_DESCRIPTOR_FLOOR: u32 = 46;
pub const SURFACE_FORM_DESCRIPTOR_CEILING: u32 = 47;
pub const SURFACE_FORM_DESCRIPTOR_LAMP: u32 = 48;

/// Named surface prior. Values are used only where the measured carrier or
/// material p-set left a field unmeasured (zero/absent); measured values always
/// win. No hue or renderer role enters a prior: entries are material-form /
/// carrier-class descriptors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfaceFormPrior {
    pub descriptor: u32,
    pub name: &'static str,
    /// Canonical measured material form this descriptor represents.
    pub material_form: u32,
    pub roughness: f32,
    pub metallic: f32,
    pub form_scale: f32,
    pub spatial: SpatialFormStats,
}

const fn prior_spatial(
    band_energy: [f32; 4],
    orientation_anisotropy: f32,
    edge_density: f32,
    contrast: f32,
    periodicity_scale: f32,
    component_size_mean: f32,
    relief: f32,
    roughness: f32,
) -> SpatialFormStats {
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

const fn prior(
    descriptor: u32,
    name: &'static str,
    material_form: u32,
    roughness: f32,
    metallic: f32,
    form_scale: f32,
    spatial: SpatialFormStats,
) -> SurfaceFormPrior {
    SurfaceFormPrior {
        descriptor,
        name,
        material_form,
        roughness,
        metallic,
        form_scale,
        spatial,
    }
}

/// One named prior per surface descriptor. These are architectural/material
/// *form* priors, not measured reflectance: measured fields override them.
pub const SURFACE_FORM_PRIORS: [SurfaceFormPrior; 15] = [
    prior(
        SURFACE_FORM_DESCRIPTOR_WALL_MASONRY,
        "masonry",
        0,
        0.72,
        0.0,
        0.52,
        prior_spatial([0.10, 0.20, 0.34, 0.36], 0.55, 0.38, 0.34, 0.52, 0.52, 0.55, 0.72),
    ),
    prior(
        SURFACE_FORM_DESCRIPTOR_WALL_TIMBER,
        "timber",
        1,
        0.58,
        0.0,
        0.26,
        prior_spatial([0.38, 0.42, 0.30, 0.18], 0.78, 0.16, 0.32, 0.26, 0.26, 0.50, 0.58),
    ),
    prior(
        SURFACE_FORM_DESCRIPTOR_CROWN_TRIM,
        "crown-trim",
        0,
        0.45,
        0.10,
        0.50,
        prior_spatial([0.16, 0.20, 0.18, 0.10], 0.20, 0.18, 0.22, 0.50, 0.35, 0.25, 0.45),
    ),
    prior(
        SURFACE_FORM_DESCRIPTOR_DARK_REVEAL,
        "dark-reveal",
        0,
        0.80,
        0.0,
        0.50,
        prior_spatial([0.12, 0.10, 0.08, 0.05], 0.0, 0.06, 0.12, 0.50, 0.45, 0.05, 0.80),
    ),
    prior(
        SURFACE_FORM_DESCRIPTOR_DECAL,
        "decal",
        0,
        0.50,
        0.0,
        0.50,
        prior_spatial([0.12, 0.10, 0.08, 0.05], 0.0, 0.06, 0.12, 0.50, 0.45, 0.05, 0.50),
    ),
    prior(
        SURFACE_FORM_DESCRIPTOR_WALL_PANEL,
        "wall-panel",
        9,
        0.36,
        0.15,
        0.62,
        prior_spatial([0.08, 0.16, 0.36, 0.40], 0.30, 0.42, 0.30, 0.62, 0.45, 0.45, 0.36),
    ),
    prior(
        SURFACE_FORM_DESCRIPTOR_SCREEN,
        "screen",
        9,
        0.28,
        0.10,
        0.62,
        prior_spatial([0.08, 0.16, 0.36, 0.40], 0.30, 0.42, 0.30, 0.62, 0.45, 0.45, 0.28),
    ),
    prior(
        SURFACE_FORM_DESCRIPTOR_RIB,
        "rib",
        5,
        0.55,
        0.10,
        0.16,
        prior_spatial([0.10, 0.28, 0.34, 0.20], 0.80, 0.35, 0.30, 0.16, 0.18, 0.40, 0.55),
    ),
    prior(
        SURFACE_FORM_DESCRIPTOR_ACCENT,
        "accent",
        2,
        0.45,
        0.0,
        0.50,
        prior_spatial([0.16, 0.28, 0.36, 0.20], 0.40, 0.10, 0.28, 0.50, 0.45, 0.35, 0.45),
    ),
    prior(
        SURFACE_FORM_DESCRIPTOR_VENT,
        "vent",
        9,
        0.58,
        0.20,
        0.62,
        prior_spatial([0.08, 0.16, 0.36, 0.40], 0.30, 0.42, 0.30, 0.62, 0.45, 0.45, 0.58),
    ),
    prior(
        SURFACE_FORM_DESCRIPTOR_MACHINE,
        "machine",
        9,
        0.42,
        0.35,
        0.62,
        prior_spatial([0.08, 0.16, 0.36, 0.40], 0.30, 0.42, 0.30, 0.62, 0.45, 0.45, 0.42),
    ),
    prior(
        SURFACE_FORM_DESCRIPTOR_DOOR,
        "door",
        10,
        0.45,
        0.20,
        0.68,
        prior_spatial([0.08, 0.14, 0.28, 0.40], 0.68, 0.56, 0.42, 0.68, 0.30, 0.72, 0.45),
    ),
    prior(
        SURFACE_FORM_DESCRIPTOR_FLOOR,
        "floor",
        0,
        0.72,
        0.0,
        1.28,
        prior_spatial([0.10, 0.20, 0.34, 0.36], 0.55, 0.38, 0.34, 1.28, 0.52, 0.52, 0.72),
    ),
    prior(
        SURFACE_FORM_DESCRIPTOR_CEILING,
        "ceiling",
        0,
        0.72,
        0.0,
        0.65,
        prior_spatial([0.10, 0.20, 0.34, 0.36], 0.55, 0.38, 0.34, 0.65, 0.52, 0.52, 0.72),
    ),
    prior(
        SURFACE_FORM_DESCRIPTOR_LAMP,
        "lamp",
        0,
        0.72,
        0.0,
        0.50,
        prior_spatial([0.10, 0.20, 0.34, 0.36], 0.55, 0.38, 0.34, 0.50, 0.52, 0.52, 0.72),
    ),
];

/// Resolve a measured seed material form to its canonical surface descriptor.
/// Carrier-specific descriptors (decal, screen, rib, accent, vent, machine,
/// trim, reveal) are explicit carrier fields set by their producers, never
/// inferred here from a role id.
pub fn material_form_descriptor(material_form: u32) -> u32 {
    match material_form {
        0 => SURFACE_FORM_DESCRIPTOR_WALL_MASONRY,
        1 => SURFACE_FORM_DESCRIPTOR_WALL_TIMBER,
        2 => SURFACE_FORM_DESCRIPTOR_ACCENT,
        5 => SURFACE_FORM_DESCRIPTOR_RIB,
        9 => SURFACE_FORM_DESCRIPTOR_WALL_PANEL,
        10 => SURFACE_FORM_DESCRIPTOR_DOOR,
        other => other,
    }
}

/// Named prior for one explicit descriptor id.
pub fn surface_form_prior(descriptor: u32) -> Option<&'static SurfaceFormPrior> {
    SURFACE_FORM_PRIORS
        .iter()
        .find(|prior| prior.descriptor == descriptor)
}

fn material_form_prior(material_form: u32) -> &'static SurfaceFormPrior {
    let descriptor = match material_form {
        1 => SURFACE_FORM_DESCRIPTOR_WALL_TIMBER,
        2 => SURFACE_FORM_DESCRIPTOR_ACCENT,
        5 => SURFACE_FORM_DESCRIPTOR_RIB,
        9 => SURFACE_FORM_DESCRIPTOR_WALL_PANEL,
        10 => SURFACE_FORM_DESCRIPTOR_DOOR,
        _ => SURFACE_FORM_DESCRIPTOR_WALL_MASONRY,
    };
    surface_form_prior(descriptor).unwrap_or(&SURFACE_FORM_PRIORS[0])
}

fn carrier_prior(descriptor: u32, material_form: u32) -> SurfaceFormPrior {
    if let Some(&prior) = surface_form_prior(descriptor) {
        return prior;
    }
    let mut prior = *material_form_prior(material_form);
    prior.descriptor = descriptor;
    prior
}

/// Measured carrier fields for the one surface-form compiler. Architecture
/// quads/triangles, observed surfaces, objects and actors all compile through
/// [`SurfaceForm::from_carrier`]; named priors fill only unmeasured fields.
#[derive(Clone, Copy, Debug)]
pub struct SurfaceCarrierSample {
    pub slot: u16,
    pub role: u32,
    pub material_form: u32,
    /// Explicit descriptor id; `None` resolves from measured `material_form`.
    pub descriptor: Option<u32>,
    pub albedo: [f32; 3],
    pub roughness: f32,
    pub metallic: f32,
    pub emission: f32,
    pub form_scale: f32,
    pub spatial: Option<SpatialFormStats>,
    /// Measured appearance order carried from the observed material p-set;
    /// synthesized on inferred carriers, never an observed page read.
    pub order: Option<AppearanceOrder>,
    pub appearance: Option<AppearanceRecord>,
    pub coverage: Option<f32>,
    pub confidence: Option<f32>,
    pub provenance: ProvenanceRecord,
}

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

    pub fn from_seed(seed: &ImplicateSeed) -> Self {
        Self::new(SurfaceForm::table_from_seed(seed))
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
    /// Compact measured appearance order (palette + field), synthesized into
    /// inferred carriers without sampling an observed page.
    #[serde(default, skip_serializing_if = "AppearanceOrder::is_identity")]
    pub order: AppearanceOrder,
    /// Renderer synthesis style for `order` (defaults preserve compiled law).
    #[serde(default, skip_serializing_if = "AppearanceOrderStyle::is_default")]
    pub order_style: AppearanceOrderStyle,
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

/// Deterministic band-limited spatial prior seeded by material identity. The
/// named prior supplies the form family profile; identity supplies a bounded
/// phase/amplitude variation so two material p-sets never collapse to one
/// artificial texture while still validating as normalized bands.
fn identity_spatial(
    slot: u16,
    albedo: [f32; 3],
    material_form: u32,
    base: SpatialFormStats,
    roughness: f32,
    form_scale: f32,
) -> SpatialFormStats {
    let seed = surface_seed(slot, albedo, material_form);
    let mut state = seed ^ 0x9e37_79b9;
    let mut next = || {
        state = state.wrapping_add(0x9e37_79b9);
        unit_hash(state)
    };
    let mut band_energy = [0.0f32; 4];
    for (index, energy) in band_energy.iter_mut().enumerate() {
        *energy = (base.band_energy[index].max(0.0) * (0.9 + 0.2 * next())).max(0.0);
    }
    let sum: f32 = band_energy.iter().sum();
    if sum > 1.0e-6 {
        for energy in &mut band_energy {
            *energy /= sum;
        }
    } else {
        band_energy = [0.25; 4];
    }
    let orientation = (base.orientation_anisotropy + (next() * 2.0 - 1.0) * 0.08).clamp(-4.0, 4.0);
    let edge_density = (base.edge_density * (0.9 + 0.2 * next())).max(0.0);
    let contrast = (base.contrast * (0.9 + 0.2 * next())).max(0.0);
    let component_size_mean = (base.component_size_mean * (0.9 + 0.2 * next())).max(0.0);
    let relief = (base.relief * (0.9 + 0.2 * next())).clamp(0.0, 1.0);
    SpatialFormStats {
        band_energy,
        orientation_anisotropy: orientation,
        edge_density,
        contrast,
        periodicity_scale: form_scale.max(0.0),
        component_size_mean,
        relief,
        roughness: roughness.clamp(0.0, 1.0),
    }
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
            order: Default::default(),
        });
        Self::assemble(
            material.albedo,
            material.roughness,
            detail.metallic,
            detail.emission,
            material.form,
            detail.spatial_form.periodicity_scale,
            detail.spatial_form,
            detail.order,
            detail.appearance,
            detail.coverage,
            detail.confidence,
            surface_seed(slot, material.albedo, material.form),
            detail.provenance,
        )
    }

    /// Compile an inferred/seed material (no observed page detail). The face
    /// is always `Reflectance` and provenance is explicit; measured form,
    /// roughness and albedo are preserved, while the band-limited spatial
    /// basis and scale use the one named prior (seeded by material identity)
    /// only because a bare `SeedMaterial` carries no spatial measurement.
    pub fn from_seed_material(
        slot: u16,
        material: &SeedMaterial,
        provenance: ProvenanceRecord,
    ) -> Self {
        let prior = *material_form_prior(material.form);
        let roughness = if material.roughness.is_finite() {
            material.roughness.clamp(0.0, 1.0)
        } else {
            prior.roughness
        };
        let form_scale = prior.form_scale;
        let spatial = identity_spatial(
            slot,
            material.albedo,
            material.form,
            prior.spatial,
            roughness,
            form_scale,
        );
        Self::assemble(
            material.albedo,
            roughness,
            prior.metallic,
            0.0,
            material.form,
            form_scale,
            spatial,
            AppearanceOrder::default(),
            // An inferred form owns no observed page or atlas slot.
            AppearanceRecord::observed_reflectance(0.0, 0),
            0.0,
            0.0,
            surface_seed(slot, material.albedo, material.form),
            provenance,
        )
    }

    /// Compile one architecture/observed/object carrier row from measured
    /// fields through the one descriptor/prior table. Measurements always win;
    /// priors fill only unmeasured scale/spatial/optics.
    pub fn from_carrier(sample: &SurfaceCarrierSample) -> Self {
        let descriptor = match (sample.material_form, sample.descriptor) {
            // An explicit luminaire descriptor is an optical closure identity:
            // a door-form fixture body is still a lamp.
            (10, Some(SURFACE_FORM_DESCRIPTOR_LAMP)) => SURFACE_FORM_DESCRIPTOR_LAMP,
            // Measured door form stays authoritative over other carrier hints.
            (10, _) => SURFACE_FORM_DESCRIPTOR_DOOR,
            (_, Some(descriptor)) => descriptor,
            (_, None) => material_form_descriptor(sample.material_form),
        };
        let prior = carrier_prior(descriptor, sample.material_form);
        let roughness = if sample.roughness.is_finite() {
            sample.roughness.clamp(0.0, 1.0)
        } else {
            prior.roughness
        };
        let metallic = if sample.metallic.is_finite() {
            sample.metallic.clamp(0.0, 1.0)
        } else {
            prior.metallic
        };
        let emission = if sample.emission.is_finite() {
            sample.emission.max(0.0)
        } else {
            0.0
        };
        let form_scale = if sample.form_scale.is_finite() && sample.form_scale > 0.0 {
            sample.form_scale
        } else {
            prior.form_scale
        };
        let spatial = match sample.spatial {
            Some(spatial) => spatial,
            None => identity_spatial(
                sample.slot,
                sample.albedo,
                sample.material_form,
                prior.spatial,
                roughness,
                form_scale,
            ),
        };
        let writes_evidence = sample.provenance.origin.writes_evidence();
        let mut appearance = match sample.appearance {
            Some(appearance) => appearance,
            None => AppearanceRecord::observed_reflectance(
                if writes_evidence {
                    sample.coverage.unwrap_or(0.0).clamp(0.0, 1.0)
                } else {
                    0.0
                },
                0,
            ),
        };
        if let Some(coverage) = sample.coverage {
            appearance.coverage = coverage.clamp(0.0, 1.0);
        }
        if !writes_evidence {
            // Inferred carriers never own observed reflectance pages/radiance.
            appearance.face = AppearanceFace::Reflectance;
            appearance.coverage = 0.0;
            appearance.atlas_owner = 0;
            appearance.atlas_slot = 0;
            appearance.mip_owner = 0;
            appearance.sample_before_form = false;
        }
        let coverage = if writes_evidence {
            appearance.coverage
        } else {
            0.0
        };
        let confidence = sample.confidence.unwrap_or(if writes_evidence {
            1.0
        } else {
            0.0
        });
        Self::assemble(
            [
                sample.albedo[0].clamp(0.0, 1.0),
                sample.albedo[1].clamp(0.0, 1.0),
                sample.albedo[2].clamp(0.0, 1.0),
            ],
            roughness,
            metallic,
            emission,
            descriptor,
            form_scale,
            spatial,
            sample.order.unwrap_or_default(),
            appearance,
            coverage,
            confidence.clamp(0.0, 1.0),
            surface_seed(sample.slot, sample.albedo, sample.material_form),
            sample.provenance,
        )
    }

    /// Compile one observed feature/object/actor row from its measured material
    /// p-set, preserving measured form/roughness/scale/atlas/mip/provenance.
    /// Inferred carriers keep measured form but own no observed page/radiance.
    pub fn from_observed_feature(
        slot: u16,
        feature: &ObservedFeature,
        material: &ObservedMaterial,
    ) -> Self {
        let mut form = Self::from_observed_material(slot, material);
        let material_provenance = form.provenance;
        form.provenance = ProvenanceRecord::new(
            material_provenance.origin.join(feature.provenance.origin),
            feature.provenance.producer,
            feature.provenance
                .generation
                .max(material_provenance.generation),
        );
        if feature.emission.is_finite() {
            form.emission = form.emission.max(feature.emission.max(0.0));
        }
        if !form.provenance.origin.writes_evidence() {
            form.appearance.face = AppearanceFace::Reflectance;
            form.appearance.coverage = 0.0;
            form.appearance.atlas_owner = 0;
            form.appearance.atlas_slot = 0;
            form.appearance.mip_owner = 0;
            form.appearance.sample_before_form = false;
            form.coverage = 0.0;
        }
        form.seed = surface_seed(slot, form.albedo, form.form);
        form
    }

    /// Compile one seed feature/object/actor row from the seed material table.
    /// Measured form/roughness/albedo pass through; the carrier emission and
    /// provenance are the feature's own.
    pub fn from_seed_feature(slot: u16, feature: &SeedFeature, material: &SeedMaterial) -> Self {
        Self::from_seed_material_carrier(
            slot,
            material,
            feature.emission,
            feature.provenance,
        )
    }

    /// Compile a form-unmeasured carrier from its explicit material form id
    /// using only named priors (no material table was carried with the carrier).
    pub fn from_material_form_prior(
        slot: u16,
        material_form: u32,
        emission: f32,
        provenance: ProvenanceRecord,
    ) -> Self {
        let prior = *material_form_prior(material_form);
        let albedo = [0.5; 3];
        let roughness = prior.roughness;
        let form_scale = prior.form_scale;
        let spatial = identity_spatial(
            slot,
            albedo,
            material_form,
            prior.spatial,
            roughness,
            form_scale,
        );
        Self::assemble(
            albedo,
            roughness,
            prior.metallic,
            if emission.is_finite() {
                emission.max(0.0)
            } else {
                0.0
            },
            material_form,
            form_scale,
            spatial,
            AppearanceOrder::default(),
            AppearanceRecord::observed_reflectance(0.0, 0),
            0.0,
            0.0,
            surface_seed(slot, albedo, material_form),
            provenance,
        )
    }

    /// Compile one seed material carrier (biome object/track) with measured
    /// form/roughness and the caller's carrier emission/provenance.
    pub fn from_seed_material_carrier(
        slot: u16,
        material: &SeedMaterial,
        emission: f32,
        provenance: ProvenanceRecord,
    ) -> Self {
        let mut form = Self::from_seed_material(slot, material, provenance);
        if emission.is_finite() {
            form.emission = emission.max(0.0);
        }
        if !form.provenance.origin.writes_evidence() {
            form.appearance = AppearanceRecord::observed_reflectance(0.0, 0);
            form.coverage = 0.0;
        }
        form
    }

    fn assemble(
        albedo: [f32; 3],
        roughness: f32,
        metallic: f32,
        emission: f32,
        form: u32,
        form_scale: f32,
        spatial: SpatialFormStats,
        order: AppearanceOrder,
        appearance: AppearanceRecord,
        coverage: f32,
        confidence: f32,
        seed: u32,
        provenance: ProvenanceRecord,
    ) -> Self {
        SurfaceForm {
            albedo,
            roughness,
            metallic,
            emission,
            form,
            form_scale,
            spatial,
            order,
            order_style: AppearanceOrderStyle::default(),
            appearance,
            coverage,
            confidence,
            seed,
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

    /// Compile the one surface-form table from a seed's material p-sets.
    pub fn table_from_seed(seed: &ImplicateSeed) -> Vec<SurfaceForm> {
        Self::table_from_seed_with_provenance(seed, ProvenanceRecord::inferred_closure(0))
    }

    /// Compile a seed material table with explicit carrier provenance.
    pub fn table_from_seed_with_provenance(
        seed: &ImplicateSeed,
        provenance: ProvenanceRecord,
    ) -> Vec<SurfaceForm> {
        seed.materials
            .iter()
            .enumerate()
            .map(|(index, material)| {
                Self::from_seed_material(
                    index.min(u16::MAX as usize) as u16,
                    material,
                    provenance,
                )
            })
            .collect()
    }

    /// Compile one row per observed feature (world objects, free actors and
    /// observer-attached processes). Rows preserve measured material ownership;
    /// inferred rows carry no observed page/radiance.
    pub fn feature_table_from_world(world: &ObservedWorld) -> Vec<SurfaceForm> {
        world
            .features
            .iter()
            .filter_map(|feature| {
                world
                    .materials
                    .get(feature.material as usize)
                    .map(|material| {
                        Self::from_observed_feature(feature.material, feature, material)
                    })
            })
            .collect()
    }

    /// Compile one row per seed feature (world surface objects).
    pub fn feature_table_from_seed(seed: &ImplicateSeed) -> Vec<SurfaceForm> {
        seed.features
            .iter()
            .filter_map(|feature| {
                seed.materials
                    .get(feature.material as usize)
                    .map(|material| {
                        Self::from_seed_feature(feature.material, feature, material)
                    })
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
        self.order.validate()?;
        self.order_style.validate()?;
        self.appearance.validate()?;
        if let Err(error) = self.provenance.validate() {
            // Observer viewport/held support is measured observer evidence
            // carried by an observer-attached process; the process record
            // owns the attachment context, so the form permits the same pair.
            let observer_producer = matches!(
                self.provenance.producer,
                ProducerRelation::ObserverViewport | ProducerRelation::ObserverHeld
            );
            if !(observer_producer && self.provenance.origin == Origin::Observed) {
                return Err(error);
            }
        }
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
                order: Default::default(),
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
                order: Default::default(),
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
        let feature_forms = world.feature_surface_forms();
        assert_eq!(feature_forms.len(), world.features.len());
        for (feature, form) in world.features.iter().zip(&feature_forms) {
            form.validate().unwrap();
            let material = &world.materials[feature.material as usize];
            assert_eq!(form.form, material.form);
            assert_eq!(form.form_scale, table[feature.material as usize].form_scale);
            assert_eq!(form.appearance, material.appearance.as_ref().unwrap().appearance);
            assert_eq!(form.provenance.origin, Origin::Observed);
        }
    }

    #[test]
    fn architecture_observed_object_actor_forms_derive_from_one_surface_form_law() {
        let door_seed = SeedMaterial {
            albedo: [0.42, 0.42, 0.42],
            roughness: 0.41,
            form: 10,
            weight: 1.0,
        };
        let provenance =
            ProvenanceRecord::new(Origin::Observed, ProducerRelation::SeedContact, 1);
        let seed_form = SurfaceForm::from_seed_material(5, &door_seed, provenance);
        seed_form.validate().unwrap();
        assert_eq!(seed_form.form, 10);
        assert!((seed_form.roughness - 0.41).abs() < 1.0e-6);
        assert!(seed_form.form_scale > 0.0);
        let band_sum: f32 = seed_form.spatial.band_energy.iter().sum();
        assert!((band_sum - 1.0).abs() < 1.0e-4, "band sum {band_sum}");

        let carrier = SurfaceForm::from_carrier(&SurfaceCarrierSample {
            slot: 5,
            role: 10,
            material_form: 10,
            descriptor: None,
            albedo: [0.42, 0.42, 0.42],
            roughness: 0.41,
            metallic: 0.2,
            emission: 0.0,
            form_scale: 0.0,
            spatial: None,
            order: None,
            appearance: None,
            coverage: None,
            confidence: None,
            provenance: ProvenanceRecord::inferred_closure(0),
        });
        carrier.validate().unwrap();
        assert_eq!(carrier.form, SURFACE_FORM_DESCRIPTOR_DOOR);
        assert_eq!(carrier.form, material_form_descriptor(10));
        assert_eq!(carrier.form_scale, seed_form.form_scale);
        assert_eq!(carrier.roughness, seed_form.roughness);
        assert_eq!(carrier.spatial, seed_form.spatial);
        assert_eq!(carrier.observed_page_slot(), None);

        let mut material = observed_material(10, 0.41, 0.27, [0.42; 3], 0.05, 11, 0.65);
        {
            let detail = material.appearance.as_mut().unwrap();
            detail.appearance.atlas_owner = 2;
            detail.appearance.mip_owner = 3;
            detail.appearance.sample_before_form = true;
        }
        let feature = ObservedFeature {
            region: 0,
            support: 1,
            material: 11,
            anchor: [0.0, 0.5],
            half_extent: [0.05, 0.08],
            emission: 0.3,
            weight: 0.5,
            support_count: 3,
            confidence: 0.8,
            provenance: observed_evidence_provenance(),
            object: Some(ObjectDetail::default()),
            track: None,
        };
        let actor_form = SurfaceForm::from_observed_feature(11, &feature, &material);
        actor_form.validate().unwrap();
        assert_eq!(actor_form.form, 10);
        assert_eq!(actor_form.seed, SurfaceForm::from_observed_material(11, &material).seed);
        assert!((actor_form.roughness - 0.41).abs() < 1.0e-6);
        assert!((actor_form.form_scale - 0.27).abs() < 1.0e-6);
        assert_eq!(actor_form.appearance, material.appearance.as_ref().unwrap().appearance);
        assert_eq!(actor_form.observed_page_slot(), Some(11));
        assert_eq!(actor_form.provenance.origin, Origin::Observed);
        assert_eq!(actor_form.emission, 0.3);
    }

    #[test]
    fn descriptor_priors_share_high_band_architecture_envelope() {
        for descriptor in [
            SURFACE_FORM_DESCRIPTOR_WALL_MASONRY,
            SURFACE_FORM_DESCRIPTOR_WALL_PANEL,
            SURFACE_FORM_DESCRIPTOR_SCREEN,
            SURFACE_FORM_DESCRIPTOR_VENT,
            SURFACE_FORM_DESCRIPTOR_MACHINE,
        ] {
            let prior = surface_form_prior(descriptor).expect("prior");
            let b = prior.spatial.band_energy;
            assert!(
                b[3] > b[0] && b[2] > b[1] && b[3] >= b[1],
                "descriptor {descriptor} must carry the high-band envelope: {b:?}"
            );
        }
    }

    #[test]
    fn door_wood_panel_masonry_descriptors_are_material_form_and_hue_blind() {
        assert_eq!(material_form_descriptor(10), SURFACE_FORM_DESCRIPTOR_DOOR);
        assert_eq!(material_form_descriptor(1), SURFACE_FORM_DESCRIPTOR_WALL_TIMBER);
        assert_eq!(material_form_descriptor(9), SURFACE_FORM_DESCRIPTOR_WALL_PANEL);
        assert_eq!(material_form_descriptor(0), SURFACE_FORM_DESCRIPTOR_WALL_MASONRY);
        assert_eq!(material_form_descriptor(3), 3);
        assert_eq!(material_form_descriptor(12), 12);
        for descriptor in [
            SURFACE_FORM_DESCRIPTOR_WALL_MASONRY,
            SURFACE_FORM_DESCRIPTOR_WALL_TIMBER,
            SURFACE_FORM_DESCRIPTOR_WALL_PANEL,
            SURFACE_FORM_DESCRIPTOR_DOOR,
        ] {
            let prior = surface_form_prior(descriptor).expect("named prior row");
            assert!(!prior.name.is_empty());
            assert!(prior.form_scale > 0.0);
            prior.spatial.validate().unwrap();
        }
        let compile = |albedo: [f32; 3]| {
            SurfaceForm::from_carrier(&SurfaceCarrierSample {
                slot: 2,
                role: 10,
                material_form: 9,
                descriptor: None,
                albedo,
                roughness: 0.36,
                metallic: 0.15,
                emission: 0.0,
                form_scale: 0.0,
                spatial: None,
                order: None,
                appearance: None,
                coverage: None,
                confidence: None,
                provenance: ProvenanceRecord::inferred_closure(0),
            })
        };
        let red = compile([0.8, 0.1, 0.1]);
        let blue = compile([0.1, 0.1, 0.8]);
        assert_eq!(red.form, SURFACE_FORM_DESCRIPTOR_WALL_PANEL);
        assert_eq!(red.form, blue.form);
        assert_eq!(red.roughness, blue.roughness);
        assert_eq!(red.form_scale, blue.form_scale);
        assert_ne!(red.seed, blue.seed);
        // Carrier-specific descriptors are explicit data, not role branches;
        // measured door form stays authoritative when an explicit carrier
        // descriptor is supplied.
        assert_eq!(material_form_descriptor(10), SURFACE_FORM_DESCRIPTOR_DOOR);
        assert_eq!(material_form_descriptor(9), SURFACE_FORM_DESCRIPTOR_WALL_PANEL);
        let door = SurfaceForm::from_carrier(&SurfaceCarrierSample {
            slot: 3,
            role: 13,
            material_form: 10,
            descriptor: Some(SURFACE_FORM_DESCRIPTOR_SCREEN),
            albedo: [0.4; 3],
            roughness: 0.45,
            metallic: 0.0,
            emission: 0.0,
            form_scale: 0.0,
            spatial: None,
            order: None,
            appearance: None,
            coverage: None,
            confidence: None,
            provenance: ProvenanceRecord::inferred_closure(0),
        });
        assert_eq!(door.form, SURFACE_FORM_DESCRIPTOR_DOOR);
        let floor = surface_form_prior(SURFACE_FORM_DESCRIPTOR_FLOOR).expect("floor prior");
        let ceiling =
            surface_form_prior(SURFACE_FORM_DESCRIPTOR_CEILING).expect("ceiling prior");
        let lamp = surface_form_prior(SURFACE_FORM_DESCRIPTOR_LAMP).expect("lamp prior");
        assert!((floor.form_scale - 1.28).abs() < 1.0e-6);
        assert!((ceiling.form_scale - 0.65).abs() < 1.0e-6);
        assert!((lamp.form_scale - 0.50).abs() < 1.0e-6);
        let door_lamp = SurfaceForm::from_carrier(&SurfaceCarrierSample {
            slot: 4,
            role: 8,
            material_form: 10,
            descriptor: Some(SURFACE_FORM_DESCRIPTOR_LAMP),
            albedo: [0.4; 3],
            roughness: 0.6,
            metallic: 0.0,
            emission: 0.0,
            form_scale: 0.0,
            spatial: None,
            order: None,
            appearance: None,
            coverage: None,
            confidence: None,
            provenance: ProvenanceRecord::inferred_closure(0),
        });
        assert_eq!(door_lamp.form, SURFACE_FORM_DESCRIPTOR_LAMP);
    }

    #[test]
    fn object_and_actor_forms_preserve_owner_pages_only_for_evidence() {
        let mut material = observed_material(9, 0.47, 0.56, [0.5; 3], 0.2, 7, 0.9);
        {
            let detail = material.appearance.as_mut().unwrap();
            detail.appearance.face = AppearanceFace::Radiance;
            detail.appearance.coverage = 0.72;
            detail.appearance.atlas_owner = 2;
            detail.appearance.mip_owner = 3;
            detail.appearance.sample_before_form = true;
        }
        let mut feature = ObservedFeature {
            region: 0,
            support: 1,
            material: 7,
            anchor: [0.0, 0.5],
            half_extent: [0.05, 0.08],
            emission: 0.3,
            weight: 0.5,
            support_count: 3,
            confidence: 0.8,
            provenance: observed_evidence_provenance(),
            object: Some(ObjectDetail::default()),
            track: None,
        };
        let observed = SurfaceForm::from_observed_feature(7, &feature, &material);
        observed.validate().unwrap();
        assert_eq!(observed.form, 9);
        assert!((observed.roughness - 0.47).abs() < 1.0e-6);
        assert!((observed.form_scale - 0.56).abs() < 1.0e-6);
        assert_eq!(observed.appearance.face, AppearanceFace::Radiance);
        assert_eq!(observed.appearance.atlas_owner, 2);
        assert_eq!(observed.appearance.mip_owner, 3);
        assert!(observed.appearance.sample_before_form);
        assert_eq!(observed.observed_page_slot(), Some(7));

        feature.provenance = ProvenanceRecord::inferred_closure(0);
        let inferred = SurfaceForm::from_observed_feature(7, &feature, &material);
        inferred.validate().unwrap();
        assert_eq!(inferred.form, 9);
        assert!((inferred.roughness - 0.47).abs() < 1.0e-6);
        assert!((inferred.form_scale - 0.56).abs() < 1.0e-6);
        assert_eq!(inferred.appearance.face, AppearanceFace::Reflectance);
        assert_eq!(inferred.appearance.coverage, 0.0);
        assert_eq!(inferred.appearance.atlas_owner, 0);
        assert_eq!(inferred.appearance.atlas_slot, 0);
        assert_eq!(inferred.appearance.mip_owner, 0);
        assert!(!inferred.appearance.sample_before_form);
        assert_eq!(inferred.observed_page_slot(), None);
        assert_eq!(inferred.provenance, ProvenanceRecord::inferred_closure(0));
    }

    #[test]
    fn seed_table_and_feature_carriers_derive_from_one_law_without_pages() {
        let bounds = crate::implicate::SeedBounds::new([-2.0; 3], [2.0; 3]).unwrap();
        let mut seed = crate::implicate::ImplicateSeed::new(
            0.25,
            bounds,
            1,
            [1u8; 32],
        )
        .unwrap();
        for (albedo, roughness, form) in [
            ([0.42, 0.42, 0.42], 0.41, 10),
            ([0.5, 0.5, 0.5], 0.36, 9),
            ([0.6, 0.4, 0.2], 0.58, 1),
            ([0.4, 0.4, 0.4], 0.72, 0),
        ] {
            seed.push_material(SeedMaterial {
                albedo,
                roughness,
                form,
                weight: 1.0,
            })
            .unwrap();
        }
        let table = seed.surface_forms();
        assert_eq!(table.len(), 4);
        for (form, material) in table.iter().zip(&seed.materials) {
            form.validate().unwrap();
            assert_eq!(form.form, material.form);
            assert!((form.roughness - material.roughness).abs() < 1.0e-6);
            assert!(form.form_scale > 0.0);
            assert!(form.spatial.band_energy.iter().sum::<f32>() > 0.99);
            assert_eq!(form.observed_page_slot(), None);
        }
        let document = SurfaceFormDocument::from_seed(&seed);
        let encoded = document.encode().unwrap();
        let decoded = SurfaceFormDocument::decode(&encoded).unwrap();
        assert_eq!(decoded, document);
        assert_eq!(decoded.digest().unwrap(), SurfaceForm::table_digest(&table).unwrap());

        let feature = crate::implicate::SeedFeature {
            room: 0,
            support: 1,
            material: 0,
            anchor: [0.0, 0.5],
            half_extent: [0.05, 0.08],
            emission: 0.8,
            weight: 1.0,
            provenance: ProvenanceRecord::inferred_closure(0),
        };
        let feature_form = SurfaceForm::from_seed_feature(0, &feature, &seed.materials[0]);
        feature_form.validate().unwrap();
        assert_eq!(feature_form.form, 10);
        assert!((feature_form.roughness - 0.41).abs() < 1.0e-6);
        assert_eq!(feature_form.emission, 0.8);
        assert_eq!(feature_form.appearance.coverage, 0.0);
        assert_eq!(feature_form.observed_page_slot(), None);

        let prior_form = SurfaceForm::from_material_form_prior(
            0,
            9,
            0.25,
            ProvenanceRecord::new(Origin::Observed, ProducerRelation::ObservedEvidence, 0),
        );
        prior_form.validate().unwrap();
        assert_eq!(prior_form.form, 9);
        assert_ne!(prior_form.roughness, 0.75);
        assert!(prior_form.form_scale > 0.0);
        assert_eq!(prior_form.emission, 0.25);
        assert_eq!(prior_form.observed_page_slot(), None);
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
    #[test]
    fn appearance_order_survives_observed_and_inferred_carrier_compile() {
        use crate::observed_world::AppearanceOrder;
        let mut grid = [[0u8; 8]; 8];
        grid[0][0] = crate::observed_world::appearance_order_grid_cell(
            crate::observed_world::APPEARANCE_ORDER_CLASS_MORTAR,
            3,
        );
        grid[0][1] = crate::observed_world::appearance_order_grid_cell(
            crate::observed_world::APPEARANCE_ORDER_CLASS_FACE,
            9,
        );
        let order = AppearanceOrder {
            palette: [[0.05, 0.05, 0.6], [0.3, 0.3, 0.8], [0.02, 0.02, 0.3], [0.4, 0.4, 0.4]],
            weights: [0.5, 0.3, 0.15, 0.05],
            field: [[1.0; 4]; 4],
            structure: [1.5, 0.5, 0.08, 0.2],
            texture: [0.2, 0.3, 0.0, 0.0],
            harmonics: [0.25, 0.75, 1.0, 0.0, 0.2, 0.1, 0.08, 0.05],
            grid,
            grid_meta: [0.9, 0.8, 0.5, 0.7],
        };
        let mut material = observed_material(9, 0.4, 0.5, [0.05, 0.05, 0.7], 0.2, 7, 0.9);
        material.appearance.as_mut().unwrap().order = order;
        let observed = SurfaceForm::from_observed_material(5, &material);
        assert_eq!(observed.order, order);
        observed.validate().unwrap();
        let carrier = SurfaceForm::from_carrier(&SurfaceCarrierSample {
            slot: 5,
            role: 2,
            material_form: 0,
            descriptor: None,
            albedo: [0.05, 0.05, 0.7],
            roughness: 0.5,
            metallic: 0.0,
            emission: 0.0,
            form_scale: 0.3,
            spatial: None,
            order: Some(order),
            appearance: None,
            coverage: None,
            confidence: None,
            provenance: ProvenanceRecord::inferred_closure(0),
        });
        assert_eq!(carrier.order, order);
        assert_eq!(carrier.observed_page_slot(), None);
        carrier.validate().unwrap();
    }

}
