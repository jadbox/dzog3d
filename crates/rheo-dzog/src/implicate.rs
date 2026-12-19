//! The Implicate Seed: the enfolded invariants of an observed world.
//!
//! The seed is not a scene, a mesh or a depthmap. It is the sparse set of
//! p-sets, boundary planes, contacts and PGA motors that an observed world
//! enfolds, plus the heat distinctions and the continuous appearance field the
//! unfoldment reads. See `tasks.md` §1–2 and the whitepaper §3.1.3.
//!
//! The record is deterministic and content-addressed. `encode` writes a
//! little-endian `SEED2` payload; `decode` verifies the digest and every bound.
//! No image, renderer or video type appears here: the core owns the law, the
//! `dzog-seed` crate owns evidence analysis.

use bytemuck::{Pod, Zeroable};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::observed_world::{
    FeatureSilhouette, MeasuredRadiance, ObjectAttachment, SpatialFormStats, TemporalMode,
};
use crate::provenance::{Origin, ProducerRelation, ProvenanceRecord};

/// Seed container magic.
pub const SEED_MAGIC: [u8; 4] = *b"SEED";
/// Current seed format: version 3 appends an optional JSON `SeedBiome` after
/// the fixed `SEED2` records; version 2 legacy payloads decode unchanged.
pub const SEED_VERSION: u16 = 3;
/// Fixed header length in bytes.
pub const SEED_HEADER_BYTES: usize = 124;
/// Upper bounds keep a malformed or accidental scene from exhausting memory.
pub const MAX_SEED_ATOMS: usize = 131_072;
pub const MAX_SEED_MOTORS: usize = 4_096;
pub const MAX_SEED_MATERIALS: usize = 256;
pub const MAX_SEED_APPEARANCE: usize = 4_096;
pub const MAX_SEED_ROOMS: usize = 256;
pub const MAX_SEED_FEATURES: usize = 1024;
/// The unfoldment supports up to eight scales (ℓ = 0 is the support cell).
pub const MAX_SEED_LEVELS: u8 = 8;

/// One PGA boundary plane in the seed: normalized normal, offset, aperture and
/// two-sided transmission.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeedPlane {
    pub normal: [f32; 3],
    pub offset: f32,
    pub aperture: f32,
    pub transmission: f32,
}

impl Default for SeedPlane {
    fn default() -> Self {
        Self {
            normal: [0.0, 0.0, 0.0],
            offset: 0.0,
            aperture: 0.0,
            transmission: 1.0,
        }
    }
}

impl SeedPlane {
    pub fn new(
        normal: [f32; 3],
        offset: f32,
        aperture: f32,
        transmission: f32,
    ) -> Result<Self, String> {
        let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
        if !length.is_finite() {
            return Err("seed plane normal is not finite".into());
        }
        if length > 1.0e-6 && (length - 1.0).abs() > 1.0e-3 {
            return Err(format!("seed plane normal length {length} is not unit"));
        }
        if !offset.is_finite()
            || !aperture.is_finite()
            || !transmission.is_finite()
            || !(0.0..=1.0).contains(&aperture)
            || !(0.0..=1.0).contains(&transmission)
        {
            return Err("seed plane aperture/transmission is invalid".into());
        }
        let normal = if length > 1.0e-6 {
            [normal[0] / length, normal[1] / length, normal[2] / length]
        } else {
            [0.0; 3]
        };
        Ok(Self {
            normal,
            offset,
            aperture,
            transmission,
        })
    }

    /// The plane is a free-space marker when the normal is zero.
    pub fn is_free_space(&self) -> bool {
        self.normal == [0.0; 3]
    }
}

/// The four distinction channels. Each is normalized to `[0, 1]`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SeedHeat {
    /// Geometry: normal/depth discontinuity.
    pub geometry: f32,
    /// Material: chromatic albedo and roughness gradient.
    pub material: f32,
    /// Aperture: sky, glazing, water horizon, transmission confidence.
    pub aperture: f32,
    /// Scale: local structure-tensor frequency.
    pub scale: f32,
}

impl SeedHeat {
    pub fn new(geometry: f32, material: f32, aperture: f32, scale: f32) -> Result<Self, String> {
        let values = [geometry, material, aperture, scale];
        if values
            .iter()
            .any(|v| !v.is_finite() || !(0.0..=1.0).contains(v))
        {
            return Err("seed heat channel is outside [0, 1]".into());
        }
        Ok(Self {
            geometry,
            material,
            aperture,
            scale,
        })
    }

    pub fn as_array(self) -> [f32; 4] {
        [self.geometry, self.material, self.aperture, self.scale]
    }
}

/// One sparse p-set atom at one scale.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeedAtom {
    pub position: [f32; 3],
    pub plane: SeedPlane,
    /// Two-sided distinction `[A, B, curvature, aperture]`.
    pub distinction: [f32; 4],
    pub heat: SeedHeat,
    /// Scale index, 0 is the support cell.
    pub scale: u8,
    /// Material index into `ImplicateSeed::materials`.
    pub material: u16,
    pub provenance: Origin,
    /// Number of observed samples that support the atom; 0 is inferred.
    pub observations: u16,
    /// RMS distance of the observed samples to the fitted plane, in metres.
    pub residual: f32,
}

impl SeedAtom {
    /// Validate one atom; the codec and the enfolder share this law.
    pub fn validate(&self, levels: u8, materials: usize) -> Result<(), String> {
        if self.position.iter().any(|v| !v.is_finite()) {
            return Err("seed atom position is not finite".into());
        }
        if self.scale >= levels {
            return Err(format!(
                "seed atom scale {} is outside 0..{levels}",
                self.scale
            ));
        }
        if self.material as usize >= materials {
            return Err(format!(
                "seed atom material {} is outside 0..{materials}",
                self.material
            ));
        }
        if self.distinction.iter().any(|v| !v.is_finite()) {
            return Err("seed atom distinction is not finite".into());
        }
        if !(0.0..=1.0).contains(&self.distinction[3]) {
            return Err("seed atom aperture is outside [0, 1]".into());
        }
        if self.plane.is_free_space() {
            if self.plane.offset != 0.0 {
                return Err("free-space seed plane has a non-zero offset".into());
            }
        } else {
            let length = (self.plane.normal[0] * self.plane.normal[0]
                + self.plane.normal[1] * self.plane.normal[1]
                + self.plane.normal[2] * self.plane.normal[2])
                .sqrt();
            if (length - 1.0).abs() > 1.0e-3 {
                return Err("seed atom plane normal is not unit".into());
            }
            if !self.plane.offset.is_finite() {
                return Err("seed atom plane offset is not finite".into());
            }
        }
        if !(0.0..=1.0).contains(&self.plane.aperture)
            || !(0.0..=1.0).contains(&self.plane.transmission)
        {
            return Err("seed atom plane is outside [0, 1]".into());
        }
        if !self.residual.is_finite() || self.residual < 0.0 {
            return Err("seed atom residual is invalid".into());
        }
        Ok(())
    }
}

/// One recurrent PGA motor: a translation plus a rotor, with its observed
/// weight at a scale.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeedMotor {
    pub translation: [f32; 3],
    /// Quaternion `(x, y, z, w)`.
    pub rotor: [f32; 4],
    pub weight: f32,
    pub scale: u8,
}

impl SeedMotor {
    pub fn new(
        translation: [f32; 3],
        rotor: [f32; 4],
        weight: f32,
        scale: u8,
    ) -> Result<Self, String> {
        if translation.iter().any(|v| !v.is_finite()) || rotor.iter().any(|v| !v.is_finite()) {
            return Err("seed motor is not finite".into());
        }
        if !weight.is_finite() || weight < 0.0 {
            return Err("seed motor weight is negative or not finite".into());
        }
        let length =
            (rotor[0] * rotor[0] + rotor[1] * rotor[1] + rotor[2] * rotor[2] + rotor[3] * rotor[3])
                .sqrt();
        if length <= 1.0e-6 {
            return Err("seed motor rotor is degenerate".into());
        }
        if (length - 1.0).abs() > 1.0e-3 {
            return Err(format!("seed motor rotor length {length} is not unit"));
        }
        Ok(Self {
            translation,
            rotor,
            weight,
            scale,
        })
    }

    /// Rotate one vector by the motor's rotor.
    pub fn rotate(&self, value: [f32; 3]) -> [f32; 3] {
        let [x, y, z, w] = self.rotor;
        let v = [value[0], value[1], value[2]];
        let t = [
            2.0 * (y * v[2] - z * v[1]),
            2.0 * (z * v[0] - x * v[2]),
            2.0 * (x * v[1] - y * v[0]),
        ];
        [
            v[0] + w * t[0] + (y * t[2] - z * t[1]),
            v[1] + w * t[1] + (z * t[0] - x * t[2]),
            v[2] + w * t[2] + (x * t[1] - y * t[0]),
        ]
    }
}

/// One observed material p-set: the reflectance record and its weight.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeedMaterial {
    pub albedo: [f32; 3],
    pub roughness: f32,
    /// Material form id from `rheo_dzog::material::MaterialForm`.
    pub form: u32,
    pub weight: f32,
}

impl SeedMaterial {
    pub fn validate(&self) -> Result<(), String> {
        if self
            .albedo
            .iter()
            .any(|v| !v.is_finite() || !(0.0..=1.0).contains(v))
        {
            return Err("seed material albedo is outside [0, 1]".into());
        }
        if !self.roughness.is_finite() || !(0.0..=1.0).contains(&self.roughness) {
            return Err("seed material roughness is outside [0, 1]".into());
        }
        if !self.weight.is_finite() || self.weight < 0.0 {
            return Err("seed material weight is negative or not finite".into());
        }
        Ok(())
    }
}

/// One continuous appearance band. The field is
/// `albedo(material) + Σ coefficient · cos(2π frequency·x + phase)`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeedAppearanceBand {
    pub material: u16,
    pub frequency: [f32; 3],
    pub phase: [f32; 3],
    pub coefficient: [f32; 3],
}

impl SeedAppearanceBand {
    pub fn validate(&self, materials: usize) -> Result<(), String> {
        if self.material as usize >= materials {
            return Err(format!(
                "seed appearance material {} is outside 0..{materials}",
                self.material
            ));
        }
        if self
            .frequency
            .iter()
            .chain(self.phase.iter())
            .chain(self.coefficient.iter())
            .any(|v| !v.is_finite())
        {
            return Err("seed appearance band is not finite".into());
        }
        Ok(())
    }

    /// Evaluate the RGB modulation at one position.
    pub fn evaluate(&self, position: [f32; 3]) -> [f32; 3] {
        let base = std::f32::consts::TAU
            * (self.frequency[0] * position[0]
                + self.frequency[1] * position[1]
                + self.frequency[2] * position[2]);
        [
            self.coefficient[0] * (base + self.phase[0]).cos(),
            self.coefficient[1] * (base + self.phase[1]).cos(),
            self.coefficient[2] * (base + self.phase[2]).cos(),
        ]
    }
}

/// Seed bounds in metres.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeedBounds {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

impl SeedBounds {
    pub fn new(min: [f32; 3], max: [f32; 3]) -> Result<Self, String> {
        if min.iter().chain(max.iter()).any(|v| !v.is_finite()) {
            return Err("seed bounds are not finite".into());
        }
        if (0..3).any(|axis| max[axis] < min[axis]) {
            return Err("seed bounds are inverted".into());
        }
        Ok(Self { min, max })
    }

    pub fn contains(&self, point: [f32; 3]) -> bool {
        (0..3).all(|axis| point[axis] >= self.min[axis] && point[axis] <= self.max[axis])
    }

    pub fn size(&self) -> [f32; 3] {
        [
            self.max[0] - self.min[0],
            self.max[1] - self.min[1],
            self.max[2] - self.min[2],
        ]
    }
}

/// Summary a reader can gate on without scanning the atoms.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SeedStats {
    pub atoms: u32,
    pub observed_atoms: u32,
    pub inferred_atoms: u32,
    pub free_space_atoms: u32,
    pub motors: u32,
    pub materials: u32,
    pub appearance_bands: u32,
    /// Mean of each heat channel over all atoms.
    pub heat_mean: [f32; 4],
    /// Mean RMS plane-fit residual over all atoms, in metres.
    pub plane_rms_mean: f32,
    /// Median RMS plane-fit residual; edges and foliage do not dominate it.
    pub plane_rms_median: f32,
}

/// One observed room archetype in the seed's level motif: the spatial
/// material p-sets measured for wall, accent (door/trim), floor and ceiling.
/// Indices refer to `ImplicateSeed::materials`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeedRoom {
    pub wall: u16,
    pub accent: u16,
    pub floor: u16,
    pub ceiling: u16,
    /// Fraction of the observed level sample carrying this room theme.
    pub weight: f32,
    /// Observed relative room extents (variation measured over the level).
    pub width_scale: f32,
    pub depth_scale: f32,
    pub height_scale: f32,
    /// Observed aperture/feature share of the wall band.
    pub opening_share: f32,
    /// Up to four observed neighbouring room indices (u16::MAX = none).
    pub neighbors: [u16; 4],
}

impl SeedRoom {
    pub fn validate(&self, materials: usize, rooms: usize) -> Result<(), String> {
        for (name, index) in [
            ("wall", self.wall),
            ("accent", self.accent),
            ("floor", self.floor),
            ("ceiling", self.ceiling),
        ] {
            if index as usize >= materials {
                return Err(format!(
                    "seed room {name} material {index} is outside 0..{materials}"
                ));
            }
        }
        if !self.weight.is_finite() || self.weight < 0.0 {
            return Err("seed room weight is negative or not finite".into());
        }
        for (name, value) in [
            ("width_scale", self.width_scale),
            ("depth_scale", self.depth_scale),
            ("height_scale", self.height_scale),
        ] {
            if !value.is_finite() || !(0.25..=4.0).contains(&value) {
                return Err(format!("seed room {name} is invalid"));
            }
        }
        if !self.opening_share.is_finite() || !(0.0..=1.0).contains(&self.opening_share) {
            return Err("seed room opening_share is invalid".into());
        }
        for neighbor in self.neighbors {
            if neighbor != u16::MAX && neighbor as usize >= rooms {
                return Err("seed room neighbor is outside rooms".into());
            }
        }
        Ok(())
    }
}

/// One observed support-anchored feature/decoration: a prop, fixture or
/// decal patch expressed relationally (support plane, local anchor, extent,
/// material, emission), never by a game object type.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeedFeature {
    /// Owning observed room index in `ImplicateSeed::rooms`.
    pub room: u16,
    /// 0 floor, 1 wall, 2 ceiling.
    pub support: u16,
    pub material: u16,
    /// Normalised local anchor: [-0.5, 0.5] across the room, [0, 1] vertically.
    pub anchor: [f32; 2],
    /// Normalised half-extent across/vertically on the support.
    pub half_extent: [f32; 2],
    pub emission: f32,
    pub weight: f32,
    /// Explicit producer provenance of this feature record.
    pub provenance: ProvenanceRecord,
}

impl SeedFeature {
    pub fn validate(&self, rooms: usize, materials: usize) -> Result<(), String> {
        if self.room as usize >= rooms {
            return Err(format!(
                "seed feature room {} is outside 0..{rooms}",
                self.room
            ));
        }
        if self.material as usize >= materials {
            return Err(format!(
                "seed feature material {} is outside 0..{materials}",
                self.material
            ));
        }
        if self.support > 2 {
            return Err("seed feature support is not floor/wall/ceiling".into());
        }
        if self.anchor.iter().chain(self.half_extent.iter()).any(|v| !v.is_finite())
            || self.half_extent.iter().any(|v| *v < 0.0)
            || !self.emission.is_finite()
            || self.emission < 0.0
            || !self.weight.is_finite()
            || self.weight < 0.0
        {
            return Err("seed feature anchor/extent/emission/weight is invalid".into());
        }
        Ok(())
    }

    /// Compile this feature/object carrier's `SurfaceForm` from the owning
    /// seed material row (measured form/roughness/spatial prior preserved).
    pub fn surface_form(
        &self,
        slot: u16,
        material: &SeedMaterial,
    ) -> crate::surface_form::SurfaceForm {
        crate::surface_form::SurfaceForm::from_seed_feature(slot, self, material)
    }
}

/// Upper bounds keep a malformed or accidental biome record from exhausting
/// memory.
pub const MAX_BIOME_REGIONS: usize = 256;
pub const MAX_BIOME_CONTACTS: usize = 1024;
pub const MAX_BIOME_MOTORS: usize = 1024;

/// Preserved measured region invariants beyond the compact legacy
/// `BiomeRegion` fields. All fields are additive; legacy biome JSON omits
/// the detail and stays byte-compatible.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BiomeRegionDetail {
    pub openness: f32,
    pub ceiling_openness: f32,
    pub sky_openness: f32,
    pub portal_width: f32,
    pub portal_height: f32,
    pub portal_offset: f32,
    pub aspect: f32,
    pub confidence: f32,
    pub support_count: u32,
    pub contact_weights: [f32; 4],
    pub forms: [u32; 4],
    /// Floor, wall, ceiling material p-set references (mapped to seed slots).
    pub support_materials: [u16; 3],
    pub floor_level: Option<f32>,
    pub ceiling_level: Option<f32>,
    pub measured_light: [f32; 2],
    pub features_by_support: [u32; 3],
    pub max_feature_emission: f32,
    pub plane_family: [f32; 3],
    pub provenance: ProvenanceRecord,
    /// Measured world-space radiance for floor/wall/ceiling support patches
    /// (order matches `support_materials`). Absent on legacy records.
    #[serde(default, skip_serializing_if = "support_radiance_absent")]
    pub support_radiance: [Option<MeasuredRadiance>; 3],
    /// Measured spatial form statistics for floor/wall/ceiling support
    /// materials (order matches `support_materials`). Absent on legacy records.
    #[serde(default, skip_serializing_if = "support_spatial_absent")]
    pub support_spatial: [Option<SpatialFormStats>; 3],
}

fn support_radiance_absent(value: &[Option<MeasuredRadiance>; 3]) -> bool {
    value.iter().all(Option::is_none)
}

fn support_spatial_absent(value: &[Option<SpatialFormStats>; 3]) -> bool {
    value.iter().all(Option::is_none)
}

impl BiomeRegionDetail {
    pub fn validate(&self, materials: usize) -> Result<(), String> {
        for radiance in self.support_radiance.iter().flatten() {
            radiance.validate()?;
        }
        for spatial in self.support_spatial.iter().flatten() {
            spatial.validate()?;
        }
        if [
            self.openness,
            self.ceiling_openness,
            self.sky_openness,
            self.portal_width,
            self.portal_height,
            self.portal_offset,
            self.aspect,
            self.confidence,
            self.max_feature_emission,
        ]
        .iter()
        .any(|v| !v.is_finite())
            || !(0.0..=1.0).contains(&self.openness)
            || !(0.0..=1.0).contains(&self.ceiling_openness)
            || !(0.0..=1.0).contains(&self.sky_openness)
            || self.portal_width < 0.0
            || self.portal_height < 0.0
            || !(0.0..=1.0).contains(&self.confidence)
            || self.aspect <= 0.0
            || self.contact_weights.iter().any(|w| !w.is_finite() || !(0.0..=1.0).contains(w))
            || self.measured_light.iter().any(|v| !v.is_finite() || !(0.0..=1.0).contains(v))
            || self.floor_level.is_some_and(|v| !v.is_finite())
            || self.ceiling_level.is_some_and(|v| !v.is_finite())
            || self.max_feature_emission < 0.0
        {
            return Err("biome region detail is invalid".into());
        }
        if self.plane_family.iter().any(|v| !v.is_finite()) {
            return Err("biome region detail plane family is not finite".into());
        }
        if self
            .support_materials
            .iter()
            .any(|m| *m as usize >= materials)
        {
            return Err("biome region detail support material is outside materials".into());
        }
        if self.forms.iter().any(|f| *f > 255) {
            return Err("biome region detail form code is invalid".into());
        }
        if self.features_by_support.iter().any(|c| *c > 1_000_000) {
            return Err("biome region detail feature support is invalid".into());
        }
        self.provenance.validate()?;
        Ok(())
    }
}

/// One observed biome region: a spatial material/plane/contact invariant
/// derived from the observed room motif and seed atoms/features. It is a
/// compact record, not a room template.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BiomeRegion {
    pub id: u16,
    /// Material p-sets: wall, accent/trim, floor, ceiling.
    pub materials: [u16; 4],
    /// Dominant observed wall plane-family normal (unit length).
    pub plane_family: [f32; 3],
    /// Observed relative extents: width, depth, height.
    pub extent: [f32; 3],
    /// Contact neighbours in the same region set (`u16::MAX` = none).
    pub contact: [u16; 4],
    /// Wall material-form descriptor.
    pub form: u32,
    /// Observed aperture/opening share.
    pub aperture: f32,
    /// Feature/light distribution summary: [mean emission, total feature
    /// weight].
    pub light: [f32; 2],
    pub weight: f32,
    pub provenance: Origin,
    /// Losslessly preserved measured world-region fields (v2 worlds).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<BiomeRegionDetail>,
}

impl BiomeRegion {
    pub fn validate(&self, materials: usize) -> Result<(), String> {
        for (name, index) in self.materials.iter().enumerate() {
            if *index as usize >= materials {
                return Err(format!(
                    "biome region material {name}={index} is outside 0..{materials}"
                ));
            }
        }
        if self.plane_family.iter().any(|v| !v.is_finite())
            || self.extent.iter().any(|v| !v.is_finite() || *v <= 0.0)
            || self.light.iter().any(|v| !v.is_finite() || *v < 0.0)
            || !self.aperture.is_finite()
            || !(0.0..=1.0).contains(&self.aperture)
            || !self.weight.is_finite()
            || self.weight < 0.0
        {
            return Err("biome region fields are invalid".into());
        }
        let n = self.plane_family;
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if len <= 1.0e-6 || (len - 1.0).abs() > 1.0e-2 {
            return Err("biome region plane_family is not a unit normal".into());
        }
        if let Some(detail) = &self.detail {
            detail.validate(materials)?;
        }
        Ok(())
    }
}

/// Contact-graph detail preserved from the observed world record.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BiomeContactDetail {
    pub transitions: u32,
    pub measured_weight: f32,
    pub confidence: f32,
    pub portal_width: f32,
    pub portal_height: f32,
    pub portal_offset: f32,
    pub open_sky_share: f32,
    pub dihedral: Option<f32>,
    pub level_delta: Option<f32>,
    pub motor: Option<BiomeTransitionMotor>,
    pub provenance: ProvenanceRecord,
}

/// Recurrent contact transition motor (unit rotor + translation + scale).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BiomeTransitionMotor {
    pub rotor: [f32; 4],
    pub translation: [f32; 3],
    pub scale: f32,
}

impl BiomeTransitionMotor {
    pub fn validate(&self) -> Result<(), String> {
        let len = (self.rotor[0] * self.rotor[0]
            + self.rotor[1] * self.rotor[1]
            + self.rotor[2] * self.rotor[2]
            + self.rotor[3] * self.rotor[3])
            .sqrt();
        if self
            .rotor
            .iter()
            .chain(self.translation.iter())
            .chain(std::iter::once(&self.scale))
            .any(|v| !v.is_finite())
            || (len - 1.0).abs() > 1.0e-3
            || self.scale <= 0.0
        {
            return Err("biome contact motor is invalid".into());
        }
        Ok(())
    }
}

impl BiomeContactDetail {
    pub fn validate(&self) -> Result<(), String> {
        if [
            self.measured_weight,
            self.confidence,
            self.portal_width,
            self.portal_height,
            self.portal_offset,
            self.open_sky_share,
        ]
        .iter()
        .any(|v| !v.is_finite())
            || !(0.0..=1.0).contains(&self.measured_weight)
            || !(0.0..=1.0).contains(&self.confidence)
            || self.portal_width < 0.0
            || self.portal_height < 0.0
            || !(0.0..=1.0).contains(&self.open_sky_share)
            || self.dihedral.is_some_and(|v| !v.is_finite())
            || self.level_delta.is_some_and(|v| !v.is_finite())
            || self.motor.is_some_and(|m| m.validate().is_err())
        {
            return Err("biome contact detail is invalid".into());
        }
        self.provenance.validate()?;
        Ok(())
    }
}

/// One contact-matrix edge between observed biome regions.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BiomeContact {
    pub a: u16,
    pub b: u16,
    pub aperture: f32,
    pub transmission: f32,
    pub weight: f32,
    pub provenance: Origin,
    /// Losslessly preserved measured contact/portal relation (v2 worlds).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<BiomeContactDetail>,
}

impl BiomeContact {
    pub fn validate(&self, regions: usize) -> Result<(), String> {
        if self.a as usize >= regions || self.b as usize >= regions || self.a == self.b {
            return Err("biome contact endpoints are outside distinct regions".into());
        }
        if !self.aperture.is_finite()
            || !self.transmission.is_finite()
            || !(0.0..=1.0).contains(&self.aperture)
            || !(0.0..=1.0).contains(&self.transmission)
            || !self.weight.is_finite()
            || self.weight < 0.0
        {
            return Err("biome contact aperture/transmission/weight is invalid".into());
        }
        if let Some(detail) = &self.detail {
            detail.validate()?;
        }
        Ok(())
    }
}

/// One recurrent projective motor attached to a biome region.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BiomeMotor {
    pub region: u16,
    pub rotor: [f32; 4],
    pub translation: [f32; 3],
    pub weight: f32,
    pub scale: u8,
    pub provenance: Origin,
}

impl BiomeMotor {
    pub fn validate(&self, regions: usize, levels: u8) -> Result<(), String> {
        if self.region as usize >= regions || self.scale >= levels {
            return Err("biome motor region/scale is out of bounds".into());
        }
        if self.translation.iter().any(|v| !v.is_finite())
            || self.rotor.iter().any(|v| !v.is_finite())
            || !self.weight.is_finite()
            || self.weight < 0.0
        {
            return Err("biome motor fields are invalid".into());
        }
        let len = (self.rotor[0] * self.rotor[0]
            + self.rotor[1] * self.rotor[1]
            + self.rotor[2] * self.rotor[2]
            + self.rotor[3] * self.rotor[3])
            .sqrt();
        if (len - 1.0).abs() > 1.0e-3 {
            return Err("biome motor rotor is not unit".into());
        }
        Ok(())
    }
}

/// Preserved object p-set in the biome record (world objects only; observer
/// attached processes never enter the world biome).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BiomeObject {
    pub region: u16,
    pub support: u16,
    pub material: u16,
    pub anchor: [f32; 2],
    pub half_extent: [f32; 2],
    pub emission: f32,
    pub weight: f32,
    pub support_count: u32,
    pub confidence: f32,
    pub anchor_world: Option<[f32; 3]>,
    pub orientation: Option<[f32; 3]>,
    pub extent_world: Option<[f32; 3]>,
    pub depth: Option<f32>,
    pub relief: Option<f32>,
    pub attachment: ObjectAttachment,
    pub temporal: TemporalMode,
    pub lifetime_s: Option<[f32; 2]>,
    pub cadence_hz: Option<f32>,
    pub observer_attached: bool,
    /// Measured silhouette/attachment cue propagated from the observed object
    /// detail; absent on legacy/seed-only objects.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub silhouette: Option<FeatureSilhouette>,
    pub provenance: ProvenanceRecord,
}

impl BiomeObject {
    pub fn validate(&self, regions: usize, materials: usize) -> Result<(), String> {
        if self.region as usize >= regions || self.material as usize >= materials || self.support > 2 {
            return Err("biome object region/support/material is outside bounds".into());
        }
        if self.anchor.iter().chain(self.half_extent.iter()).any(|v| !v.is_finite())
            || self.half_extent.iter().any(|v| *v < 0.0)
            || !self.emission.is_finite()
            || self.emission < 0.0
            || !self.weight.is_finite()
            || self.weight < 0.0
            || !self.confidence.is_finite()
            || !(0.0..=1.0).contains(&self.confidence)
            || self.anchor_world.is_some_and(|a| a.iter().any(|v| !v.is_finite()))
            || self.orientation.is_some_and(|o| o.iter().any(|v| !v.is_finite()))
            || self.extent_world.is_some_and(|e| e.iter().any(|v| !v.is_finite() || *v < 0.0))
            || self.depth.is_some_and(|v| !v.is_finite() || v < 0.0)
            || self.relief.is_some_and(|v| !v.is_finite() || v < 0.0)
            || self.lifetime_s.is_some_and(|l| l.iter().any(|v| !v.is_finite()) || l[1] < l[0])
            || self.cadence_hz.is_some_and(|v| !v.is_finite() || v < 0.0)
        {
            return Err("biome object fields are invalid".into());
        }
        if let Some(silhouette) = &self.silhouette {
            silhouette.validate()?;
        }
        self.provenance.validate()?;
        Ok(())
    }

    /// Compile this object carrier's `SurfaceForm` from the owning seed
    /// material row (measured form/roughness preserved, no observed pages).
    pub fn surface_form(
        &self,
        material: &SeedMaterial,
    ) -> crate::surface_form::SurfaceForm {
        crate::surface_form::SurfaceForm::from_seed_material_carrier(
            self.material,
            material,
            self.emission,
            self.provenance,
        )
    }
}

/// One observed actor/process track carried by the biome record (non-surface
/// provenance; never a world-surface object or seed feature).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BiomeProcessTrack {
    pub region: u16,
    pub support: u16,
    pub material: u16,
    pub anchor: [f32; 2],
    pub half_extent: [f32; 2],
    pub emission: f32,
    pub weight: f32,
    pub support_count: u32,
    pub confidence: f32,
    pub attachment: ObjectAttachment,
    pub temporal: TemporalMode,
    pub lifetime_s: Option<[f32; 2]>,
    pub cadence_hz: Option<f32>,
    pub observer_attached: bool,
    pub provenance: ProvenanceRecord,
    pub track: crate::observed_world::ProcessTrack,
}

impl BiomeProcessTrack {
    pub fn validate(&self, regions: usize, materials: usize) -> Result<(), String> {
        if self.region as usize >= regions || self.material as usize >= materials || self.support > 2 {
            return Err("biome process track region/support/material is outside bounds".into());
        }
        if self.anchor.iter().chain(self.half_extent.iter()).any(|v| !v.is_finite())
            || self.half_extent.iter().any(|v| *v < 0.0)
            || !self.emission.is_finite()
            || self.emission < 0.0
            || !self.weight.is_finite()
            || self.weight < 0.0
            || !self.confidence.is_finite()
            || !(0.0..=1.0).contains(&self.confidence)
            || self
                .lifetime_s
                .is_some_and(|l| l.iter().any(|v| !v.is_finite()) || l[1] < l[0])
            || self.cadence_hz.is_some_and(|v| !v.is_finite() || v < 0.0)
        {
            return Err("biome process track fields are invalid".into());
        }
        if !crate::observed_world::process_provenance_allowed(
            &self.provenance,
            self.observer_attached,
        ) {
            return Err("biome process track provenance is invalid".into());
        }
        self.track.validate()?;
        if self.track.events.iter().any(|event| {
            !crate::observed_world::process_provenance_allowed(
                &event.provenance,
                self.observer_attached,
            )
        }) {
            return Err("biome process track event provenance is invalid".into());
        }
        Ok(())
    }

    /// Compile this actor/process carrier's `SurfaceForm` from the owning seed
    /// material row (measured form/roughness preserved, no observed pages).
    pub fn surface_form(&self, material: &SeedMaterial) -> crate::surface_form::SurfaceForm {
        crate::surface_form::SurfaceForm::from_seed_material_carrier(
            self.material,
            material,
            self.emission,
            self.provenance,
        )
    }
}

/// Preserved world material-merge policy bound to the observed digest.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BiomeMergePolicy {
    pub budget: usize,
    pub requested: usize,
    pub retained: usize,
    pub merged: u32,
    pub strategy: String,
    /// Observed actor/process tracks carried additively by the biome record
    /// (observer/free processes only; never world-surface objects).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub process_tracks: Vec<BiomeProcessTrack>,
}

/// Ordered whole-video biome invariants with source and observer digests.
/// One undivided record: regions (material/aperture/plane-family p-sets),
/// contact matrix edges, recurrent motors, and the two provenance digests.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeedBiome {
    pub source_digest: [u8; 32],
    pub observer_digest: [u8; 32],
    pub regions: Vec<BiomeRegion>,
    pub contacts: Vec<BiomeContact>,
    pub motors: Vec<BiomeMotor>,
    /// World object p-sets preserved from the v2 observed record.
    /// (Serde default keeps legacy biome JSON compact and byte-stable.)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub objects: Vec<BiomeObject>,
    /// World-record material merge policy (v2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub world_merge: Option<BiomeMergePolicy>,
}

impl SeedBiome {
    pub fn validate(&self, materials: usize, levels: u8) -> Result<(), String> {
        if self.regions.len() > MAX_BIOME_REGIONS
            || self.contacts.len() > MAX_BIOME_CONTACTS
            || self.motors.len() > MAX_BIOME_MOTORS
            || self.objects.len() > MAX_SEED_FEATURES
        {
            return Err("seed biome exceeds one of its record bounds".into());
        }
        for (index, region) in self.regions.iter().enumerate() {
            if region.id as usize != index {
                return Err("seed biome region ids must be sequential".into());
            }
            region.validate(materials)?;
            for neighbor in region.contact {
                if neighbor != u16::MAX && neighbor as usize >= self.regions.len() {
                    return Err("seed biome region contact is outside regions".into());
                }
            }
        }
        for contact in &self.contacts {
            contact.validate(self.regions.len())?;
        }
        for motor in &self.motors {
            motor.validate(self.regions.len(), levels)?;
        }
        for object in &self.objects {
            object.validate(self.regions.len(), materials)?;
            if object.observer_attached {
                return Err("observer-attached object cannot enter the world biome".into());
            }
        }
        if let Some(meta) = &self.world_merge {
            if meta.process_tracks.len() > MAX_SEED_FEATURES {
                return Err("seed biome process track set exceeds its record bound".into());
            }
            for track in &meta.process_tracks {
                track.validate(self.regions.len(), materials)?;
            }
        }
        Ok(())
    }

    /// Lossless biome projection of the v2 `ObservedWorld` contract. Material
    /// indices are mapped through the explicit world -> seed map produced by
    /// `append_observed_world`; measured region/contact fields and world
    /// objects are preserved rather than recomputed from lossy room records.
    pub fn from_observed_world(
        seed: &ImplicateSeed,
        world: &crate::observed_world::ObservedWorld,
        material_map: &[u16],
        observer_digest: [u8; 32],
    ) -> Result<Self, String> {
        if material_map.len() != world.materials.len() {
            return Err("observed world material map length does not match materials".into());
        }
        if material_map
            .iter()
            .any(|index| *index as usize >= seed.materials.len())
        {
            return Err("observed world material map references an unknown seed material".into());
        }
        let map_mat = |index: u16| -> Result<u16, String> {
            material_map
                .get(index as usize)
                .copied()
                .ok_or_else(|| format!("observed world material {index} is unmapped"))
        };
        let mut regions = Vec::with_capacity(world.regions.len());
        for (index, region) in world.regions.iter().enumerate() {
            let materials = [
                map_mat(region.materials[0])?,
                map_mat(region.materials[1])?,
                map_mat(region.materials[2])?,
                map_mat(region.materials[3])?,
            ];
            let support = region.support.as_ref();
            let plane_family = support
                .map(|s| s.plane_family)
                .unwrap_or([0.0, 0.0, 1.0]);
            let plane_family = if plane_family.iter().all(|v| v.is_finite()) {
                let len = (plane_family[0] * plane_family[0]
                    + plane_family[1] * plane_family[1]
                    + plane_family[2] * plane_family[2])
                    .sqrt();
                if len > 1.0e-6 {
                    [
                        plane_family[0] / len,
                        plane_family[1] / len,
                        plane_family[2] / len,
                    ]
                } else {
                    [0.0, 0.0, 1.0]
                }
            } else {
                [0.0, 0.0, 1.0]
            };
            let world_support_materials = match support {
                Some(s) => s.support_materials,
                None => [region.materials[2], region.materials[0], region.materials[3]],
            };
            let support_materials = match support {
                Some(s) => [
                    map_mat(s.support_materials[0])?,
                    map_mat(s.support_materials[1])?,
                    map_mat(s.support_materials[2])?,
                ],
                None => [materials[2], materials[0], materials[3]],
            };
            let world_material_spatial = |world_index: u16| -> Option<SpatialFormStats> {
                world
                    .materials
                    .get(world_index as usize)
                    .and_then(|material| material.appearance.as_ref())
                    .map(|appearance| appearance.spatial_form)
            };
            let support_spatial = [
                world_material_spatial(world_support_materials[0]),
                world_material_spatial(world_support_materials[1]),
                world_material_spatial(world_support_materials[2]),
            ];
            let mut total_feature_weight = 0.0f32;
            let mut weighted_emission = 0.0f32;
            let mut features_by_support = [0u32; 3];
            let mut max_feature_emission = 0.0f32;
            for feature in world
                .features
                .iter()
                .filter(|feature| feature.region == region.id)
            {
                if feature.object.as_ref().is_some_and(|o| o.observer_attached) {
                    continue;
                }
                total_feature_weight += feature.weight;
                weighted_emission += feature.emission * feature.weight;
                features_by_support[(feature.support as usize).min(2)] += 1;
                max_feature_emission = max_feature_emission.max(feature.emission.max(0.0));
            }
            let mean_emission = if total_feature_weight > 1.0e-6 {
                weighted_emission / total_feature_weight
            } else {
                0.0
            };
            let portal = support.and_then(|s| s.portal);
            let mut support_radiance: [Option<MeasuredRadiance>; 3] = [None; 3];
            if let Some(s) = support {
                for patch in &s.surface_patches {
                    let slot = patch.support as usize;
                    if slot < 3
                        && let Some(radiance) = patch.measured_radiance
                        && support_radiance[slot]
                            .is_none_or(|existing| radiance.samples > existing.samples)
                    {
                        support_radiance[slot] = Some(radiance);
                    }
                }
            }
            let detail = BiomeRegionDetail {
                openness: region.openness,
                ceiling_openness: region.ceiling_openness,
                sky_openness: support.map(|s| s.sky_openness).unwrap_or(region.ceiling_openness),
                portal_width: portal.map(|p| p.width_share).unwrap_or(region.portal_width),
                portal_height: portal.map(|p| p.height_share).unwrap_or(region.aperture),
                portal_offset: portal.map(|p| p.offset_share).unwrap_or(0.0),
                aspect: region.aspect,
                confidence: region.confidence,
                support_count: region.support_count,
                contact_weights: region.contact_weights,
                forms: region.forms,
                support_materials,
                floor_level: support.and_then(|s| s.floor_level),
                ceiling_level: support.and_then(|s| s.ceiling_level),
                measured_light: region.light,
                features_by_support,
                max_feature_emission,
                plane_family,
                provenance: support
                    .map(|s| s.provenance)
                    .unwrap_or_else(crate::observed_world::observed_evidence_provenance),
                support_radiance,
                support_spatial,
            };
            regions.push(BiomeRegion {
                id: index as u16,
                materials,
                plane_family,
                extent: region.extent,
                contact: region.contact,
                form: region.wall_form,
                aperture: region.aperture,
                light: [mean_emission, total_feature_weight],
                weight: region.weight,
                provenance: Origin::Observed,
                detail: Some(detail),
            });
        }
        let mut contacts = Vec::with_capacity(world.contacts.len());
        for contact in &world.contacts {
            if contact.a as usize >= regions.len() || contact.b as usize >= regions.len() {
                continue;
            }
            let a_region = regions[contact.a as usize];
            let b_region = regions[contact.b as usize];
            let aperture = 0.5 * (a_region.aperture + b_region.aperture);
            let relation = contact.relation;
            let portal = relation.and_then(|r| r.portal);
            let detail = BiomeContactDetail {
                transitions: contact.transitions,
                measured_weight: contact.weight,
                confidence: relation.map(|r| r.confidence).unwrap_or(contact.weight),
                portal_width: portal.map(|p| p.width_share).unwrap_or(0.0),
                portal_height: portal.map(|p| p.height_share).unwrap_or(0.0),
                portal_offset: portal.map(|p| p.offset_share).unwrap_or(0.0),
                open_sky_share: portal.map(|p| p.open_sky_share).unwrap_or(0.0),
                dihedral: relation.and_then(|r| r.dihedral),
                level_delta: relation.and_then(|r| r.level_delta),
                motor: relation.and_then(|r| r.motor).map(|m| BiomeTransitionMotor {
                    rotor: m.rotor,
                    translation: m.translation,
                    scale: m.scale,
                }),
                provenance: relation
                    .map(|r| r.provenance)
                    .unwrap_or_else(crate::observed_world::observed_evidence_provenance),
            };
            contacts.push(BiomeContact {
                a: contact.a,
                b: contact.b,
                aperture,
                transmission: (1.0 - aperture).clamp(0.0, 1.0),
                weight: a_region.weight.min(b_region.weight),
                provenance: Origin::Observed,
                detail: Some(detail),
            });
        }
        let motors = if regions.is_empty() {
            Vec::new()
        } else {
            let measured: Vec<BiomeMotor> = world
                .contacts
                .iter()
                .filter_map(|contact| {
                    let motor = contact.relation?.motor?;
                    Some(BiomeMotor {
                        region: contact.a,
                        rotor: motor.rotor,
                        translation: motor.translation,
                        weight: contact.weight.max(1.0e-4),
                        scale: 1,
                        provenance: Origin::Observed,
                    })
                })
                .collect();
            if measured.is_empty() {
                seed.motors
                    .iter()
                    .map(|motor| BiomeMotor {
                        region: 0,
                        rotor: motor.rotor,
                        translation: motor.translation,
                        weight: motor.weight,
                        scale: motor.scale,
                        provenance: Origin::Observed,
                    })
                    .collect()
            } else {
                measured
            }
        };
        let objects = world
            .features
            .iter()
            .filter(|feature| {
                !feature
                    .object
                    .as_ref()
                    .is_some_and(|object| object.observer_attached)
            })
            .map(|feature| -> Result<BiomeObject, String> {
                let detail = feature.object.unwrap_or(crate::observed_world::ObjectDetail {
                    anchor_world: None,
                    orientation: None,
                    extent_world: None,
                    depth: None,
                    relief: None,
                    attachment: ObjectAttachment::Surface,
                    temporal: TemporalMode::Static,
                    lifetime_s: None,
                    cadence_hz: None,
                    observer_attached: false,
                    silhouette: None,
                });
                Ok(BiomeObject {
                    region: feature.region,
                    support: feature.support,
                    material: map_mat(feature.material)?,
                    anchor: feature.anchor,
                    half_extent: feature.half_extent,
                    emission: feature.emission,
                    weight: feature.weight,
                    support_count: feature.support_count,
                    confidence: feature.confidence,
                    anchor_world: detail.anchor_world,
                    orientation: detail.orientation,
                    extent_world: detail.extent_world,
                    depth: detail.depth,
                    relief: detail.relief,
                    attachment: detail.attachment,
                    temporal: detail.temporal,
                    lifetime_s: detail.lifetime_s,
                    cadence_hz: detail.cadence_hz,
                    observer_attached: detail.observer_attached,
                    silhouette: detail.silhouette,
                    provenance: feature.provenance,
                })
            })
            .collect::<Result<Vec<_>, String>>()?;
        let process_tracks = world
            .features
            .iter()
            .filter_map(|feature| -> Option<Result<BiomeProcessTrack, String>> {
                let track = feature.track.as_ref()?;
                let detail = feature.object.unwrap_or(crate::observed_world::ObjectDetail {
                    anchor_world: None,
                    orientation: None,
                    extent_world: None,
                    depth: None,
                    relief: None,
                    attachment: ObjectAttachment::Surface,
                    temporal: TemporalMode::Static,
                    lifetime_s: None,
                    cadence_hz: None,
                    observer_attached: false,
                    silhouette: None,
                });
                Some(map_mat(feature.material).map(|material| BiomeProcessTrack {
                    region: feature.region,
                    support: feature.support,
                    material,
                    anchor: feature.anchor,
                    half_extent: feature.half_extent,
                    emission: feature.emission,
                    weight: feature.weight,
                    support_count: feature.support_count,
                    confidence: feature.confidence,
                    attachment: detail.attachment,
                    temporal: detail.temporal,
                    lifetime_s: detail.lifetime_s,
                    cadence_hz: detail.cadence_hz,
                    observer_attached: detail.observer_attached,
                    provenance: feature.provenance,
                    track: track.clone(),
                }))
            })
            .collect::<Result<Vec<_>, String>>()?;
        let biome = Self {
            source_digest: seed.source_digest,
            observer_digest,
            regions,
            contacts,
            motors,
            objects,
            world_merge: Some(BiomeMergePolicy {
                budget: world.merge_policy.budget,
                requested: world.merge_policy.requested,
                retained: world.merge_policy.retained,
                merged: world.merge_policy.merged,
                strategy: world.merge_policy.strategy.clone(),
                process_tracks,
            }),
        };
        biome.validate(seed.materials.len(), seed.levels)?;
        Ok(biome)
    }

    /// Extract the biome record from an observed enfolded seed. The observer
    /// digest is supplied by the whole-video observation pass; no view-local
    /// or game-specific branch enters the record.
    pub fn from_implicate(
        seed: &ImplicateSeed,
        observer_digest: [u8; 32],
    ) -> Result<Self, String> {
        let mut regions = Vec::with_capacity(seed.rooms.len());
        for (index, room) in seed.rooms.iter().enumerate() {
            let mut normal_sum = [0.0f64; 3];
            for atom in &seed.atoms {
                if atom.material != room.wall || atom.provenance != Origin::Observed {
                    continue;
                }
                let n = atom.plane.normal;
                let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                if len <= 1.0e-6 || !len.is_finite() || n[1].abs() > 0.75 {
                    continue;
                }
                for axis in 0..3 {
                    normal_sum[axis] += (n[axis] / len) as f64;
                }
            }
            let normal_len = (normal_sum[0] * normal_sum[0]
                + normal_sum[1] * normal_sum[1]
                + normal_sum[2] * normal_sum[2])
                .sqrt();
            let plane_family = if normal_len > 1.0e-5 {
                [
                    (normal_sum[0] / normal_len) as f32,
                    (normal_sum[1] / normal_len) as f32,
                    (normal_sum[2] / normal_len) as f32,
                ]
            } else {
                [0.0, 0.0, 1.0]
            };
            let mut total_feature_weight = 0.0f32;
            let mut weighted_emission = 0.0f32;
            for feature in &seed.features {
                if feature.room as usize != index {
                    continue;
                }
                total_feature_weight += feature.weight;
                weighted_emission += feature.emission * feature.weight;
            }
            let mean_emission = if total_feature_weight > 1.0e-6 {
                weighted_emission / total_feature_weight
            } else {
                0.0
            };
            let contacts = room.neighbors;
            regions.push(BiomeRegion {
                id: index as u16,
                materials: [room.wall, room.accent, room.floor, room.ceiling],
                plane_family,
                extent: [room.width_scale, room.depth_scale, room.height_scale],
                contact: contacts,
                form: seed
                    .materials
                    .get(room.wall as usize)
                    .map(|m| m.form)
                    .unwrap_or(0),
                aperture: room.opening_share.clamp(0.0, 1.0),
                light: [mean_emission, total_feature_weight],
                weight: room.weight,
                provenance: Origin::Observed,
                detail: None,
            });
        }
        let mut contacts = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        for (index, region) in regions.iter().enumerate() {
            for neighbor in region.contact {
                if neighbor == u16::MAX || neighbor as usize >= regions.len() {
                    continue;
                }
                if neighbor as usize == index {
                    continue;
                }
                let pair = if index < neighbor as usize {
                    (index as u16, neighbor)
                } else {
                    (neighbor, index as u16)
                };
                if !seen.insert(pair) {
                    continue;
                }
                let other = &regions[pair.1 as usize];
                let aperture = 0.5 * (region.aperture + other.aperture);
                contacts.push(BiomeContact {
                    a: pair.0,
                    b: pair.1,
                    aperture,
                    transmission: (1.0 - aperture).clamp(0.0, 1.0),
                    weight: region.weight.min(other.weight),
                    provenance: Origin::Observed,
                    detail: None,
                });
            }
        }
        let motors = if regions.is_empty() {
            Vec::new()
        } else {
            seed.motors
                .iter()
                .map(|motor| BiomeMotor {
                    region: 0,
                    rotor: motor.rotor,
                    translation: motor.translation,
                    weight: motor.weight,
                    scale: motor.scale,
                    provenance: Origin::Observed,
                })
                .collect()
        };
        let biome = Self {
            source_digest: seed.source_digest,
            observer_digest,
            regions,
            contacts,
            motors,
            objects: Vec::new(),
            world_merge: None,
        };
        biome.validate(seed.materials.len(), seed.levels)?;
        Ok(biome)
    }

    pub fn summary(&self) -> String {
        let hex = |digest: &[u8; 32]| -> String {
            digest[..4]
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        };
        format!(
            "biome regions={} contacts={} motors={} source={} observer={}",
            self.regions.len(),
            self.contacts.len(),
            self.motors.len(),
            hex(&self.source_digest),
            hex(&self.observer_digest)
        )
    }
}

/// The enfolded invariants of one observed world.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImplicateSeed {
    pub support_cell: f32,
    pub bounds: SeedBounds,
    /// Number of scales; valid atom scales are `0..levels`.
    pub levels: u8,
    /// SHA-256 of the source evidence (not of this payload).
    pub source_digest: [u8; 32],
    pub atoms: Vec<SeedAtom>,
    pub motors: Vec<SeedMotor>,
    pub materials: Vec<SeedMaterial>,
    pub appearance: Vec<SeedAppearanceBand>,
    /// Ordered observed room set of the source level. Empty for seeds that did
    /// not observe a level motif (e.g. the Q2 corridor seed); when present, the
    /// inference closure repeats this whole level motif rather than one room.
    #[serde(default)]
    pub rooms: Vec<SeedRoom>,
    #[serde(default)]
    pub features: Vec<SeedFeature>,
    /// Compact whole-video biome invariants (SEED version 3).
    #[serde(default)]
    pub biome: Option<SeedBiome>,
}

impl ImplicateSeed {
    pub fn new(
        support_cell: f32,
        bounds: SeedBounds,
        levels: u8,
        source_digest: [u8; 32],
    ) -> Result<Self, String> {
        if !support_cell.is_finite() || support_cell <= 0.0 {
            return Err("seed support cell is invalid".into());
        }
        if levels == 0 || levels > MAX_SEED_LEVELS {
            return Err(format!(
                "seed levels {levels} is outside 1..={MAX_SEED_LEVELS}"
            ));
        }
        Ok(Self {
            support_cell,
            bounds,
            levels,
            source_digest,
            atoms: Vec::new(),
            motors: Vec::new(),
            materials: Vec::new(),
            appearance: Vec::new(),
            rooms: Vec::new(),
            features: Vec::new(),
            biome: None,
        })
    }

    /// Compile the one surface-form table for this seed's material p-sets.
    pub fn surface_forms(&self) -> Vec<crate::surface_form::SurfaceForm> {
        crate::surface_form::SurfaceForm::table_from_seed(self)
    }

    /// Append one observed material and return its index.
    pub fn push_material(&mut self, material: SeedMaterial) -> Result<u16, String> {
        material.validate()?;
        if self.materials.len() >= MAX_SEED_MATERIALS {
            return Err(format!(
                "seed materials {} exceed {MAX_SEED_MATERIALS}",
                self.materials.len()
            ));
        }
        self.materials.push(material);
        Ok((self.materials.len() - 1) as u16)
    }

    /// Append one atom after checking it against this seed's levels/materials.
    pub fn push_atom(&mut self, atom: SeedAtom) -> Result<(), String> {
        atom.validate(self.levels, self.materials.len())?;
        if self.atoms.len() >= MAX_SEED_ATOMS {
            return Err(format!(
                "seed atoms {} exceed {MAX_SEED_ATOMS}",
                self.atoms.len()
            ));
        }
        if !self.bounds.contains(atom.position) {
            return Err(format!(
                "seed atom {:?} is outside bounds {:?}",
                atom.position, self.bounds
            ));
        }
        self.atoms.push(atom);
        Ok(())
    }

    pub fn push_motor(&mut self, motor: SeedMotor) -> Result<(), String> {
        if motor.scale >= self.levels {
            return Err(format!(
                "seed motor scale {} is outside 0..{}",
                motor.scale, self.levels
            ));
        }
        if self.motors.len() >= MAX_SEED_MOTORS {
            return Err(format!(
                "seed motors {} exceed {MAX_SEED_MOTORS}",
                self.motors.len()
            ));
        }
        self.motors.push(motor);
        Ok(())
    }

    pub fn push_appearance(&mut self, band: SeedAppearanceBand) -> Result<(), String> {
        band.validate(self.materials.len())?;
        if self.appearance.len() >= MAX_SEED_APPEARANCE {
            return Err(format!(
                "seed appearance bands {} exceed {MAX_SEED_APPEARANCE}",
                self.appearance.len()
            ));
        }
        self.appearance.push(band);
        Ok(())
    }

    /// The continuous appearance field at a point:
    /// `material albedo + Σ band coefficient · cos(2π f·x + phase)`.
    pub fn appearance_at(&self, material: u16, position: [f32; 3]) -> [f32; 3] {
        let mut color = self
            .materials
            .get(material as usize)
            .map(|m| m.albedo)
            .unwrap_or([0.5; 3]);
        for band in &self.appearance {
            if band.material == material {
                let value = band.evaluate(position);
                for channel in 0..3 {
                    color[channel] += value[channel];
                }
            }
        }
        [
            color[0].clamp(0.0, 1.0),
            color[1].clamp(0.0, 1.0),
            color[2].clamp(0.0, 1.0),
        ]
    }

    pub fn stats(&self) -> SeedStats {
        let mut stats = SeedStats {
            atoms: self.atoms.len() as u32,
            motors: self.motors.len() as u32,
            materials: self.materials.len() as u32,
            appearance_bands: self.appearance.len() as u32,
            ..SeedStats::default()
        };
        let mut heat = [0.0f64; 4];
        let mut residual = 0.0f64;
        let mut residuals = Vec::with_capacity(self.atoms.len());
        for atom in &self.atoms {
            residual += atom.residual as f64;
            residuals.push(atom.residual);
            match atom.provenance {
                Origin::Observed => stats.observed_atoms += 1,
                Origin::Inferred => stats.inferred_atoms += 1,
                _ => {}
            }
            if atom.plane.is_free_space() {
                stats.free_space_atoms += 1;
            }
            for channel in 0..4 {
                heat[channel] += atom.heat.as_array()[channel] as f64;
            }
        }
        if !self.atoms.is_empty() {
            for channel in 0..4 {
                stats.heat_mean[channel] = (heat[channel] / self.atoms.len() as f64) as f32;
            }
            stats.plane_rms_mean = (residual / self.atoms.len() as f64) as f32;
            residuals.sort_unstable_by(f32::total_cmp);
            stats.plane_rms_median = residuals[residuals.len() / 2];
        }
        stats
    }

    /// Validate the whole seed. `decode` calls this; the enfolder calls it
    /// before writing so a bad seed never reaches a bundle.
    pub fn validate(&self) -> Result<(), String> {
        if !self.support_cell.is_finite() || self.support_cell <= 0.0 {
            return Err("seed support cell is invalid".into());
        }
        if self.levels == 0 || self.levels > MAX_SEED_LEVELS {
            return Err(format!("seed levels {} is invalid", self.levels));
        }
        if self.atoms.len() > MAX_SEED_ATOMS
            || self.motors.len() > MAX_SEED_MOTORS
            || self.materials.len() > MAX_SEED_MATERIALS
            || self.appearance.len() > MAX_SEED_APPEARANCE
            || self.rooms.len() > MAX_SEED_ROOMS
            || self.features.len() > MAX_SEED_FEATURES
        {
            return Err("seed exceeds one of its record bounds".into());
        }
        for material in &self.materials {
            material.validate()?;
        }
        for atom in &self.atoms {
            atom.validate(self.levels, self.materials.len())?;
            if !self.bounds.contains(atom.position) {
                return Err("seed atom is outside bounds".into());
            }
        }
        for motor in &self.motors {
            if motor.scale >= self.levels {
                return Err("seed motor scale is outside levels".into());
            }
            if !motor.translation.iter().all(|v| v.is_finite())
                || !motor.rotor.iter().all(|v| v.is_finite())
                || !motor.weight.is_finite()
                || motor.weight < 0.0
            {
                return Err("seed motor is invalid".into());
            }
            let length = (motor.rotor[0] * motor.rotor[0]
                + motor.rotor[1] * motor.rotor[1]
                + motor.rotor[2] * motor.rotor[2]
                + motor.rotor[3] * motor.rotor[3])
                .sqrt();
            if (length - 1.0).abs() > 1.0e-3 {
                return Err("seed motor rotor is not unit".into());
            }
        }
        for band in &self.appearance {
            band.validate(self.materials.len())?;
        }
        for room in &self.rooms {
            room.validate(self.materials.len(), self.rooms.len())?;
        }
        for feature in &self.features {
            feature.validate(self.rooms.len(), self.materials.len())?;
        }
        if let Some(biome) = &self.biome {
            biome.validate(self.materials.len(), self.levels)?;
        }
        Ok(())
    }

    /// Encode the `SEED2` payload.
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        let atom_records: Vec<AtomRecord> = self.atoms.iter().map(atom_record).collect();
        let motor_records: Vec<MotorRecord> = self.motors.iter().map(motor_record).collect();
        let material_records: Vec<MaterialRecord> =
            self.materials.iter().map(material_record).collect();
        let appearance_records: Vec<AppearanceRecord> =
            self.appearance.iter().map(appearance_record).collect();
        let room_records: Vec<RoomRecord> = self.rooms.iter().map(room_record).collect();
        let feature_records: Vec<FeatureRecord> =
            self.features.iter().map(feature_record).collect();
        let atom_bytes: &[u8] = bytemuck::cast_slice(&atom_records);
        let motor_bytes: &[u8] = bytemuck::cast_slice(&motor_records);
        let material_bytes: &[u8] = bytemuck::cast_slice(&material_records);
        let appearance_bytes: &[u8] = bytemuck::cast_slice(&appearance_records);
        let room_bytes: &[u8] = bytemuck::cast_slice(&room_records);
        let feature_bytes: &[u8] = bytemuck::cast_slice(&feature_records);
        let biome_bytes = self
            .biome
            .as_ref()
            .map(|biome| serde_json::to_vec(biome).map_err(|e| format!("seed biome: {e}")))
            .transpose()?
            .unwrap_or_default();
        let mut out = Vec::with_capacity(
            SEED_HEADER_BYTES
                + atom_bytes.len()
                + motor_bytes.len()
                + material_bytes.len()
                + appearance_bytes.len()
                + room_bytes.len()
                + feature_bytes.len()
                + biome_bytes.len(),
        );
        let mut header = SeedHeader {
            magic: SEED_MAGIC,
            version: SEED_VERSION,
            header_bytes: SEED_HEADER_BYTES as u16,
            flags: (self.rooms.len() as u32 & 0xffff)
                | ((self.features.len() as u32 & 0xffff) << 16),
            atom_count: self.atoms.len() as u32,
            motor_count: self.motors.len() as u32,
            material_count: self.materials.len() as u32,
            appearance_count: self.appearance.len() as u32,
            levels: self.levels,
            pad: [0; 3],
            support_cell: self.support_cell,
            bounds_min: self.bounds.min,
            bounds_max: self.bounds.max,
            source_digest: self.source_digest,
            payload_digest: [0; 32],
        };
        out.extend_from_slice(bytemuck::bytes_of(&header));
        out.extend_from_slice(atom_bytes);
        out.extend_from_slice(motor_bytes);
        out.extend_from_slice(material_bytes);
        out.extend_from_slice(appearance_bytes);
        out.extend_from_slice(room_bytes);
        out.extend_from_slice(feature_bytes);
        out.extend_from_slice(&biome_bytes);
        let digest = payload_digest(&out[SEED_HEADER_BYTES..]);
        header.payload_digest = digest;
        out[..SEED_HEADER_BYTES].copy_from_slice(bytemuck::bytes_of(&header));
        Ok(out)
    }

    /// Decode and fully validate a `SEED2` payload.
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < SEED_HEADER_BYTES {
            return Err("seed payload is shorter than its header".into());
        }
        let header: SeedHeader = *bytemuck::from_bytes(&bytes[..SEED_HEADER_BYTES]);
        if header.magic != SEED_MAGIC {
            return Err("seed magic is not SEED".into());
        }
        if header.version != SEED_VERSION && header.version != 2 {
            return Err(format!(
                "seed version {} is not {SEED_VERSION} or legacy 2",
                header.version
            ));
        }
        if header.header_bytes as usize != SEED_HEADER_BYTES {
            return Err(format!(
                "seed header is {} bytes, expected {SEED_HEADER_BYTES}",
                header.header_bytes
            ));
        }
        let atoms = header.atom_count as usize;
        let motors = header.motor_count as usize;
        let materials = header.material_count as usize;
        let appearance = header.appearance_count as usize;
        let rooms = (header.flags & 0xffff) as usize;
        let features = (header.flags >> 16) as usize;
        if atoms > MAX_SEED_ATOMS
            || motors > MAX_SEED_MOTORS
            || materials > MAX_SEED_MATERIALS
            || appearance > MAX_SEED_APPEARANCE
            || rooms > MAX_SEED_ROOMS
            || features > MAX_SEED_FEATURES
        {
            return Err("seed section exceeds one of its record bounds".into());
        }
        let expected = SEED_HEADER_BYTES
            + atoms * std::mem::size_of::<AtomRecord>()
            + motors * std::mem::size_of::<MotorRecord>()
            + materials * std::mem::size_of::<MaterialRecord>()
            + appearance * std::mem::size_of::<AppearanceRecord>()
            + rooms * std::mem::size_of::<RoomRecord>()
            + features * std::mem::size_of::<FeatureRecord>();
        if bytes.len() < expected {
            return Err(format!(
                "seed payload is {} bytes, shorter than {expected}",
                bytes.len()
            ));
        }
        if header.version == 2 && bytes.len() != expected {
            return Err(format!(
                "legacy seed payload is {} bytes, expected {expected}",
                bytes.len()
            ));
        }
        let digest = payload_digest(&bytes[SEED_HEADER_BYTES..]);
        if digest != header.payload_digest {
            return Err("seed payload digest does not match".into());
        }
        let mut offset = SEED_HEADER_BYTES;
        let atom_slice = &bytes[offset..offset + atoms * std::mem::size_of::<AtomRecord>()];
        offset += atoms * std::mem::size_of::<AtomRecord>();
        let motor_slice = &bytes[offset..offset + motors * std::mem::size_of::<MotorRecord>()];
        offset += motors * std::mem::size_of::<MotorRecord>();
        let material_slice =
            &bytes[offset..offset + materials * std::mem::size_of::<MaterialRecord>()];
        offset += materials * std::mem::size_of::<MaterialRecord>();
        let appearance_slice =
            &bytes[offset..offset + appearance * std::mem::size_of::<AppearanceRecord>()];
        offset += appearance * std::mem::size_of::<AppearanceRecord>();
        let room_slice = &bytes[offset..offset + rooms * std::mem::size_of::<RoomRecord>()];
        offset += rooms * std::mem::size_of::<RoomRecord>();
        let feature_slice =
            &bytes[offset..offset + features * std::mem::size_of::<FeatureRecord>()];
        offset += features * std::mem::size_of::<FeatureRecord>();
        let biome = if header.version == SEED_VERSION && offset < bytes.len() {
            Some(
                serde_json::from_slice::<SeedBiome>(&bytes[offset..])
                    .map_err(|e| format!("seed biome decode: {e}"))?,
            )
        } else {
            None
        };
        let bounds = SeedBounds::new(header.bounds_min, header.bounds_max)?;
        let mut seed = Self::new(
            header.support_cell,
            bounds,
            header.levels,
            header.source_digest,
        )?;
        seed.materials = bytemuck::cast_slice::<u8, MaterialRecord>(material_slice)
            .iter()
            .map(material_from)
            .collect();
        seed.atoms = bytemuck::cast_slice::<u8, AtomRecord>(atom_slice)
            .iter()
            .map(atom_from)
            .collect::<Result<Vec<_>, _>>()?;
        seed.motors = bytemuck::cast_slice::<u8, MotorRecord>(motor_slice)
            .iter()
            .map(motor_from)
            .collect();
        seed.appearance = bytemuck::cast_slice::<u8, AppearanceRecord>(appearance_slice)
            .iter()
            .map(appearance_from)
            .collect();
        seed.rooms = bytemuck::cast_slice::<u8, RoomRecord>(room_slice)
            .iter()
            .map(room_from)
            .collect();
        seed.features = bytemuck::cast_slice::<u8, FeatureRecord>(feature_slice)
            .iter()
            .map(feature_from)
            .collect();
        seed.biome = biome;
        seed.validate()?;
        Ok(seed)
    }
}

/// Stable provenance code. It is a format code, not the evidence rank.
pub(crate) fn origin_code(origin: Origin) -> u8 {
    match origin {
        Origin::Observed => 0,
        Origin::Mirrored => 1,
        Origin::Inferred => 2,
        Origin::Hypothesized => 3,
        Origin::Relit => 4,
        Origin::Hybrid => 5,
        Origin::Imported => 6,
        Origin::NewInstance => 7,
        Origin::Unsupported => 8,
        Origin::Unknown => 9,
    }
}

pub(crate) fn origin_from(code: u8) -> Result<Origin, String> {
    match code {
        0 => Ok(Origin::Observed),
        1 => Ok(Origin::Mirrored),
        2 => Ok(Origin::Inferred),
        3 => Ok(Origin::Hypothesized),
        4 => Ok(Origin::Relit),
        5 => Ok(Origin::Hybrid),
        6 => Ok(Origin::Imported),
        7 => Ok(Origin::NewInstance),
        8 => Ok(Origin::Unsupported),
        9 => Ok(Origin::Unknown),
        other => Err(format!("seed provenance code {other} is unknown")),
    }
}

fn payload_digest(bytes: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher.finalize().into()
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct SeedHeader {
    magic: [u8; 4],
    version: u16,
    header_bytes: u16,
    flags: u32,
    atom_count: u32,
    motor_count: u32,
    material_count: u32,
    appearance_count: u32,
    levels: u8,
    pad: [u8; 3],
    support_cell: f32,
    bounds_min: [f32; 3],
    bounds_max: [f32; 3],
    source_digest: [u8; 32],
    payload_digest: [u8; 32],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct AtomRecord {
    position: [f32; 3],
    normal: [f32; 3],
    offset: f32,
    plane_aperture: f32,
    transmission: f32,
    distinction: [f32; 4],
    heat: [f32; 4],
    scale: u8,
    provenance: u8,
    observations: u16,
    material: u16,
    pad: u16,
    residual: f32,
}

fn atom_record(atom: &SeedAtom) -> AtomRecord {
    AtomRecord {
        position: atom.position,
        normal: atom.plane.normal,
        offset: atom.plane.offset,
        plane_aperture: atom.plane.aperture,
        transmission: atom.plane.transmission,
        distinction: atom.distinction,
        heat: atom.heat.as_array(),
        scale: atom.scale,
        provenance: origin_code(atom.provenance),
        observations: atom.observations,
        material: atom.material,
        pad: 0,
        residual: atom.residual,
    }
}

fn atom_from(record: &AtomRecord) -> Result<SeedAtom, String> {
    Ok(SeedAtom {
        position: record.position,
        plane: SeedPlane {
            normal: record.normal,
            offset: record.offset,
            aperture: record.plane_aperture,
            transmission: record.transmission,
        },
        distinction: record.distinction,
        heat: SeedHeat {
            geometry: record.heat[0],
            material: record.heat[1],
            aperture: record.heat[2],
            scale: record.heat[3],
        },
        scale: record.scale,
        material: record.material,
        provenance: origin_from(record.provenance)?,
        observations: record.observations,
        residual: record.residual,
    })
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct MotorRecord {
    translation: [f32; 3],
    rotor: [f32; 4],
    weight: f32,
    scale: u8,
    pad: [u8; 3],
}

fn motor_record(motor: &SeedMotor) -> MotorRecord {
    MotorRecord {
        translation: motor.translation,
        rotor: motor.rotor,
        weight: motor.weight,
        scale: motor.scale,
        pad: [0; 3],
    }
}

fn motor_from(record: &MotorRecord) -> SeedMotor {
    SeedMotor {
        translation: record.translation,
        rotor: record.rotor,
        weight: record.weight,
        scale: record.scale,
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct MaterialRecord {
    albedo: [f32; 3],
    roughness: f32,
    form: u32,
    weight: f32,
}

fn material_record(material: &SeedMaterial) -> MaterialRecord {
    MaterialRecord {
        albedo: material.albedo,
        roughness: material.roughness,
        form: material.form,
        weight: material.weight,
    }
}

fn material_from(record: &MaterialRecord) -> SeedMaterial {
    SeedMaterial {
        albedo: record.albedo,
        roughness: record.roughness,
        form: record.form,
        weight: record.weight,
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct RoomRecord {
    wall: u16,
    accent: u16,
    floor: u16,
    ceiling: u16,
    weight: f32,
    width_scale: f32,
    depth_scale: f32,
    height_scale: f32,
    opening_share: f32,
    neighbors: [u16; 4],
}

fn room_record(room: &SeedRoom) -> RoomRecord {
    RoomRecord {
        wall: room.wall,
        accent: room.accent,
        floor: room.floor,
        ceiling: room.ceiling,
        weight: room.weight,
        width_scale: room.width_scale,
        depth_scale: room.depth_scale,
        height_scale: room.height_scale,
        opening_share: room.opening_share,
        neighbors: room.neighbors,
    }
}

fn room_from(record: &RoomRecord) -> SeedRoom {
    SeedRoom {
        wall: record.wall,
        accent: record.accent,
        floor: record.floor,
        ceiling: record.ceiling,
        weight: record.weight,
        width_scale: record.width_scale,
        depth_scale: record.depth_scale,
        height_scale: record.height_scale,
        opening_share: record.opening_share,
        neighbors: record.neighbors,
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct FeatureRecord {
    room: u16,
    support: u16,
    material: u16,
    pad: u16,
    anchor: [f32; 2],
    half_extent: [f32; 2],
    emission: f32,
    weight: f32,
}

pub(crate) fn feature_provenance_code(record: ProvenanceRecord) -> u16 {
    let generation = (record.generation & 0x7f) as u16;
    0x8000
        | (u16::from(origin_code(record.origin) & 0x0f) << 10)
        | (u16::from(record.producer.code() & 0x07) << 7)
        | generation
}

pub(crate) fn feature_provenance_from(code: u16) -> ProvenanceRecord {
    if code & 0x8000 == 0 {
        // Legacy seeds left the pad zero (or the prior origin-only code);
        // feature placement was inferred.
        return ProvenanceRecord::inferred_closure(0);
    }
    let origin = origin_from(((code >> 10) & 0x0f) as u8).unwrap_or(Origin::Inferred);
    let producer = ProducerRelation::from_code(((code >> 7) & 0x07) as u8)
        .unwrap_or(ProducerRelation::InferredClosure);
    let generation = u32::from(code & 0x7f);
    let record = ProvenanceRecord::new(origin, producer, generation);
    if record.validate().is_ok() {
        record
    } else {
        ProvenanceRecord::inferred_closure(generation)
    }
}

fn feature_record(feature: &SeedFeature) -> FeatureRecord {
    FeatureRecord {
        room: feature.room,
        support: feature.support,
        material: feature.material,
        pad: feature_provenance_code(feature.provenance),
        anchor: feature.anchor,
        half_extent: feature.half_extent,
        emission: feature.emission,
        weight: feature.weight,
    }
}

fn feature_from(record: &FeatureRecord) -> SeedFeature {
    SeedFeature {
        room: record.room,
        support: record.support,
        material: record.material,
        anchor: record.anchor,
        half_extent: record.half_extent,
        emission: record.emission,
        weight: record.weight,
        provenance: feature_provenance_from(record.pad),
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct AppearanceRecord {
    material: u16,
    pad: u16,
    frequency: [f32; 3],
    phase: [f32; 3],
    coefficient: [f32; 3],
}

fn appearance_record(band: &SeedAppearanceBand) -> AppearanceRecord {
    AppearanceRecord {
        material: band.material,
        pad: 0,
        frequency: band.frequency,
        phase: band.phase,
        coefficient: band.coefficient,
    }
}

fn appearance_from(record: &AppearanceRecord) -> SeedAppearanceBand {
    SeedAppearanceBand {
        material: record.material,
        frequency: record.frequency,
        phase: record.phase,
        coefficient: record.coefficient,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_seed() -> ImplicateSeed {
        let bounds = SeedBounds::new([-8.0, -2.0, -8.0], [8.0, 4.0, 8.0]).unwrap();
        let mut seed = ImplicateSeed::new(0.25, bounds, 4, [7u8; 32]).unwrap();
        let wood = seed
            .push_material(SeedMaterial {
                albedo: [0.34, 0.24, 0.16],
                roughness: 0.7,
                form: 3,
                weight: 1.0,
            })
            .unwrap();
        let stone = seed
            .push_material(SeedMaterial {
                albedo: [0.55, 0.53, 0.49],
                roughness: 0.9,
                form: 1,
                weight: 0.8,
            })
            .unwrap();
        seed.push_atom(SeedAtom {
            position: [1.0, 0.0, -2.0],
            plane: SeedPlane::new([0.0, 1.0, 0.0], 0.0, 1.0, 1.0).unwrap(),
            distinction: [1.0, 1.0, 0.0, 1.0],
            heat: SeedHeat::new(0.2, 0.4, 0.1, 0.3).unwrap(),
            scale: 2,
            material: wood,
            provenance: Origin::Observed,
            observations: 6,
            residual: 0.01,
        })
        .unwrap();
        seed.push_atom(SeedAtom {
            position: [2.0, 1.0, -2.0],
            plane: SeedPlane::new([0.0, 0.0, 1.0], 1.0, 0.5, 0.0).unwrap(),
            distinction: [0.8, 0.6, 0.2, 0.5],
            heat: SeedHeat::new(0.7, 0.2, 0.6, 0.5).unwrap(),
            scale: 0,
            material: stone,
            provenance: Origin::Inferred,
            observations: 0,
            residual: 0.0,
        })
        .unwrap();
        seed.push_motor(SeedMotor::new([0.0, 0.0, 4.4], [0.0, 0.0, 0.0, 1.0], 9.0, 2).unwrap())
            .unwrap();
        seed.push_appearance(SeedAppearanceBand {
            material: wood,
            frequency: [0.5, 0.0, 0.25],
            phase: [0.1, 0.0, 0.2],
            coefficient: [0.02, 0.01, 0.005],
        })
        .unwrap();
        seed.rooms.push(SeedRoom {
            wall: wood,
            accent: stone,
            floor: stone,
            ceiling: wood,
            weight: 0.75,
            width_scale: 1.0,
            depth_scale: 1.0,
            height_scale: 1.0,
            opening_share: 0.2,
            neighbors: [u16::MAX; 4],
        });
        seed.features.push(SeedFeature {
            room: 0,
            support: 1,
            material: wood,
            anchor: [0.0, 0.5],
            half_extent: [0.15, 0.2],
            emission: 0.0,
            weight: 0.5,
            provenance: ProvenanceRecord::inferred_closure(0),
        });
        seed
    }

    #[test]
    fn round_trip_preserves_every_field() {
        let seed = sample_seed();
        let bytes = seed.encode().unwrap();
        let decoded = ImplicateSeed::decode(&bytes).unwrap();
        assert_eq!(seed, decoded);
        assert_eq!(seed.stats(), decoded.stats());
    }

    #[test]
    fn room_set_round_trips_and_is_validated() {
        let seed = sample_seed();
        let bytes = seed.encode().unwrap();
        let decoded = ImplicateSeed::decode(&bytes).unwrap();
        assert_eq!(decoded.rooms.len(), 1);
        assert_eq!(decoded.rooms, seed.rooms);
        assert_eq!(decoded.features, seed.features);
        assert_eq!(decoded, seed);
        let mut bad = seed.clone();
        bad.rooms[0].wall = 999;
        assert!(bad.validate().is_err());
        assert!(bad.encode().is_err());
    }

    #[test]
    fn empty_seed_round_trips() {
        let bounds = SeedBounds::new([0.0; 3], [1.0; 3]).unwrap();
        let seed = ImplicateSeed::new(0.25, bounds, 1, [0u8; 32]).unwrap();
        let bytes = seed.encode().unwrap();
        assert_eq!(bytes.len(), SEED_HEADER_BYTES);
        assert_eq!(ImplicateSeed::decode(&bytes).unwrap(), seed);
    }

    #[test]
    fn corrupt_payload_is_rejected() {
        let seed = sample_seed();
        let mut bytes = seed.encode().unwrap();
        let last = bytes.len() - 1;
        bytes[last] ^= 0x40;
        assert!(ImplicateSeed::decode(&bytes).is_err());
    }

    #[test]
    fn truncated_and_magic_errors_are_rejected() {
        let seed = sample_seed();
        let bytes = seed.encode().unwrap();
        assert!(ImplicateSeed::decode(&bytes[..SEED_HEADER_BYTES - 1]).is_err());
        let mut wrong = bytes.clone();
        wrong[0] = b'X';
        assert!(ImplicateSeed::decode(&wrong).is_err());
        let mut version = bytes;
        version[4] = 9;
        assert!(ImplicateSeed::decode(&version).is_err());
    }

    #[test]
    fn out_of_bounds_atom_is_rejected() {
        let mut seed = sample_seed();
        let mut atom = seed.atoms[0];
        atom.position = [100.0, 0.0, 0.0];
        assert!(seed.push_atom(atom).is_err());
    }

    #[test]
    fn origin_codes_round_trip() {
        for origin in [
            Origin::Observed,
            Origin::Mirrored,
            Origin::Inferred,
            Origin::Hypothesized,
            Origin::Relit,
            Origin::Hybrid,
            Origin::Imported,
            Origin::NewInstance,
            Origin::Unsupported,
            Origin::Unknown,
        ] {
            assert_eq!(origin_from(origin_code(origin)).unwrap(), origin);
        }
        assert!(origin_from(10).is_err());
    }

    #[test]
    fn appearance_field_is_continuous_and_bounded() {
        let seed = sample_seed();
        let a = seed.appearance_at(0, [1.0, 0.0, -2.0]);
        let b = seed.appearance_at(0, [1.001, 0.0, -2.0]);
        assert!(a.iter().chain(b.iter()).all(|v| (0.0..=1.0).contains(v)));
        assert!((a[0] - b[0]).abs() < 0.05);
    }

    #[test]
    fn stats_count_provenance() {
        let stats = sample_seed().stats();
        assert_eq!(stats.atoms, 2);
        assert_eq!(stats.observed_atoms, 1);
        assert_eq!(stats.inferred_atoms, 1);
        assert_eq!(stats.motors, 1);
        assert_eq!(stats.materials, 2);
        assert_eq!(stats.appearance_bands, 1);
    }

    #[test]
    fn serde_json_round_trips() {
        let seed = sample_seed();
        let json = serde_json::to_string(&seed).unwrap();
        let decoded: ImplicateSeed = serde_json::from_str(&json).unwrap();
        assert_eq!(seed, decoded);
    }
    #[test]
    fn biome_round_trips_in_seed_v3_and_legacy_v2_decodes() {
        let mut seed = sample_seed();
        let biome = SeedBiome::from_implicate(&seed, [7u8; 32]).unwrap();
        assert_eq!(biome.regions.len(), 1);
        assert_eq!(biome.regions[0].id, 0);
        assert_eq!(biome.motors.len(), 1);
        assert_eq!(biome.regions[0].materials, [0, 1, 1, 0]);
        assert_eq!(biome.regions[0].light, [0.0, 0.5]);
        seed.biome = Some(biome.clone());
        let bytes = seed.encode().unwrap();
        let decoded = ImplicateSeed::decode(&bytes).unwrap();
        assert_eq!(decoded.biome, Some(biome));
        assert_eq!(decoded, seed);

        let mut bad = seed.clone();
        bad.biome.as_mut().unwrap().regions[0].materials[0] = 999;
        assert!(bad.validate().is_err());
        assert!(bad.encode().is_err());

        // Legacy SEED2 (no biome) decodes unchanged.
        let legacy = sample_seed();
        let mut v2 = legacy.encode().unwrap();
        v2[4..6].copy_from_slice(&2u16.to_le_bytes());
        let decoded_legacy = ImplicateSeed::decode(&v2).unwrap();
        assert_eq!(decoded_legacy, legacy);
        assert!(decoded_legacy.biome.is_none());
        // Version 2 with trailing biome bytes is rejected.
        let mut bad_v2 = bytes.clone();
        bad_v2[4..6].copy_from_slice(&2u16.to_le_bytes());
        assert!(ImplicateSeed::decode(&bad_v2).is_err());
    }

    #[test]
    fn feature_provenance_round_trips_and_legacy_pad_is_inferred() {
        for (origin, producer) in [
            (Origin::Observed, ProducerRelation::ObservedEvidence),
            (Origin::Inferred, ProducerRelation::InferredClosure),
            (Origin::Inferred, ProducerRelation::TemplateGrammar),
            (Origin::Hypothesized, ProducerRelation::InferredClosure),
            (Origin::Observed, ProducerRelation::SeedContact),
        ] {
            let record = ProvenanceRecord::new(origin, producer, 5);
            assert_eq!(
                feature_provenance_from(feature_provenance_code(record)),
                record
            );
        }
        assert_eq!(
            feature_provenance_from(0),
            ProvenanceRecord::inferred_closure(0)
        );
    }

    #[test]
    fn seed_and_biome_record_budgets_reject_overflow() {
        let seed = sample_seed();
        let biome = SeedBiome::from_implicate(&seed, [7u8; 32]).unwrap();
        let materials = seed.materials.len();
        let levels = seed.levels;

        let mut over_regions = biome.clone();
        let base_region = biome.regions[0];
        over_regions.regions = (0..=MAX_BIOME_REGIONS)
            .map(|index| {
                let mut region = base_region;
                region.id = index as u16;
                region.contact = [u16::MAX; 4];
                region
            })
            .collect();
        assert!(over_regions.validate(materials, levels).is_err());

        let mut over_contacts = biome.clone();
        over_contacts.contacts = vec![
            BiomeContact {
                a: 0,
                b: 1,
                aperture: 0.1,
                transmission: 0.9,
                weight: 0.5,
                provenance: Origin::Observed,
                detail: None,
            };
            MAX_BIOME_CONTACTS + 1
        ];
        assert!(over_contacts.validate(materials, levels).is_err());

        let mut over_motors = biome.clone();
        let motor = biome.motors[0];
        over_motors.motors = vec![motor; MAX_BIOME_MOTORS + 1];
        assert!(over_motors.validate(materials, levels).is_err());

        let mut over_objects = biome.clone();
        over_objects.objects = vec![
            BiomeObject {
                region: 0,
                support: 1,
                material: 0,
                anchor: [0.0, 0.5],
                half_extent: [0.1, 0.1],
                emission: 0.0,
                weight: 0.5,
                support_count: 1,
                confidence: 0.5,
                anchor_world: None,
                orientation: None,
                extent_world: None,
                depth: None,
                relief: None,
                attachment: ObjectAttachment::Surface,
                temporal: TemporalMode::Static,
                lifetime_s: None,
                cadence_hz: None,
                observer_attached: false,
                provenance: ProvenanceRecord::new(
                    Origin::Observed,
                    ProducerRelation::ObservedEvidence,
                    0,
                ),
                silhouette: None,
            };
            MAX_SEED_FEATURES + 1
        ];
        assert!(over_objects.validate(materials, levels).is_err());

        let mut over_features = sample_seed();
        let feature = over_features.features[0];
        over_features.features = vec![feature; MAX_SEED_FEATURES + 1];
        assert!(over_features.validate().is_err());
        assert!(over_features.encode().is_err());

        let mut over_materials = sample_seed();
        let material = over_materials.materials[0];
        over_materials.materials = vec![material; MAX_SEED_MATERIALS + 1];
        assert!(over_materials.validate().is_err());
        assert!(over_materials.encode().is_err());

        let mut over_rooms = sample_seed();
        let room = over_rooms.rooms[0];
        over_rooms.rooms = vec![room; MAX_SEED_ROOMS + 1];
        assert!(over_rooms.validate().is_err());
        assert!(over_rooms.encode().is_err());
    }

    #[test]
    fn truncated_seed_v3_biome_and_malformed_json_tail_are_rejected() {
        let mut seed = sample_seed();
        let biome = SeedBiome::from_implicate(&seed, [7u8; 32]).unwrap();
        seed.biome = Some(biome);
        let bytes = seed.encode().unwrap();
        assert!(bytes.len() > SEED_HEADER_BYTES);
        for cut in [
            0,
            1,
            SEED_HEADER_BYTES - 1,
            SEED_HEADER_BYTES,
            bytes.len() - 1,
        ] {
            assert!(ImplicateSeed::decode(&bytes[..cut]).is_err());
        }
        let mut corrupt = bytes.clone();
        let last = corrupt.len() - 1;
        corrupt[last] ^= 0x7f;
        assert!(ImplicateSeed::decode(&corrupt).is_err());

        let legacy = sample_seed();
        let bytes = legacy.encode().unwrap();
        for cut in [0, SEED_HEADER_BYTES - 1, SEED_HEADER_BYTES, bytes.len() - 1] {
            assert!(ImplicateSeed::decode(&bytes[..cut]).is_err());
        }

        // Additive JSON field: a seed without the biome key decodes unchanged.
        let mut value = serde_json::to_value(&seed).unwrap();
        value.as_object_mut().unwrap().remove("biome");
        let decoded: ImplicateSeed = serde_json::from_value(value).unwrap();
        assert!(decoded.biome.is_none());
        assert_eq!(decoded.atoms, seed.atoms);
    }
}
