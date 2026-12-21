//! One versioned observed-world contract (`rheo-observed-world/2`).
//!
//! The whole-video observer produces this record; the seed builder appends it
//! to the enfolded `ImplicateSeed`, the biomes fuse it through the wholeness
//! channels, and `world report`/gates read the same fields. Legacy
//! `observed/rooms` is only a diagnostic projection of this contract.
//!
//! Version 2 promotes the record to the one world contract: regions carry
//! world-support/portal/level detail, materials carry spatial-form and
//! appearance ownership, features carry 3D object/attachment/temporal detail,
//! and contacts carry portal/motor relation detail. Legacy v1 JSON decodes
//! with these fields absent; default-valued legacy fields are omitted on
//! re-encode so old section digests stay byte-identical.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::implicate::{
    ImplicateSeed, MAX_SEED_FEATURES, MAX_SEED_MATERIALS, MAX_SEED_ROOMS, SeedFeature,
    SeedMaterial, SeedRoom,
};
use crate::observed_level::ObservedRoomSet;
use crate::provenance::{Origin, ProducerRelation, ProvenanceRecord};
use crate::residual_refine::ResidualReport;
use crate::implicate::SeedBiomeMethods as _;

/// Schema string carried by every current `ObservedWorld` and its JSON section.
pub const OBSERVED_WORLD_SCHEMA: &str = "rheo-observed-world/2";
/// Legacy v1 schema accepted on decode for pre-v2 bundles and diagnostics.
pub const OBSERVED_WORLD_LEGACY_SCHEMA: &str = "rheo-observed-world/1";
/// Bundle section name for the production observed-world contract.
pub const OBSERVED_WORLD_SECTION: &str = "observed/world";
/// Maximum observed regions bound (matches the legacy room-set bound).
pub const MAX_OBSERVED_WORLD_REGIONS: usize = 64;
/// Maximum observed features bound.
pub const MAX_OBSERVED_WORLD_FEATURES: usize = 1024;
/// Maximum stored trajectory samples per tracked process.
pub const MAX_TRACK_SAMPLES: usize = 32;
/// Maximum stored events per tracked process.
pub const MAX_TRACK_EVENTS: usize = 64;

/// Whether an appearance record holds radiative observations or de-lit
/// reflectance. Light is applied once to reflectance pages only.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AppearanceFace {
    #[default]
    Reflectance,
    Radiance,
}

/// Explicit face/coverage/UV/atlas/mip contract for every material page.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AppearanceRecord {
    pub face: AppearanceFace,
    pub coverage: f32,
    pub uv_u: [f32; 3],
    pub uv_v: [f32; 3],
    pub atlas_owner: u16,
    pub atlas_slot: u16,
    pub mip_owner: u16,
    pub sample_before_form: bool,
}

impl AppearanceRecord {
    pub fn observed_reflectance(coverage: f32, atlas_slot: u16) -> Self {
        Self {
            face: AppearanceFace::Reflectance,
            coverage: coverage.clamp(0.0, 1.0),
            uv_u: [1.0, 0.0, 0.0],
            uv_v: [0.0, 1.0, 0.0],
            atlas_owner: 0,
            atlas_slot,
            mip_owner: 0,
            sample_before_form: false,
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if !self.coverage.is_finite() || !(0.0..=1.0).contains(&self.coverage) {
            return Err("appearance coverage is invalid".into());
        }
        if self
            .uv_u
            .iter()
            .chain(self.uv_v.iter())
            .any(|v| !v.is_finite())
        {
            return Err("appearance uv basis is invalid".into());
        }
        Ok(())
    }
}

/// Measured spatial form of a material p-set (structure, not tint). The
/// frequencies/orientations are normalized stats; later slices fill them from
/// observed patches and drive the band-limited surface-form compiler.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SpatialFormStats {
    /// Normalized energy per spatial-frequency band (coarse -> fine).
    pub band_energy: [f32; 4],
    /// Horizontal/vertical gradient anisotropy ratio (log scale, 0 = iso).
    pub orientation_anisotropy: f32,
    /// Mean gradient/edge energy normalized by luma.
    pub edge_density: f32,
    /// Relative structure contrast.
    pub contrast: f32,
    /// Characteristic seam/brick/grille period in normalized units (0 unknown).
    pub periodicity_scale: f32,
    /// Mean connected-component size in normalized patch units.
    pub component_size_mean: f32,
    /// Estimated relief depth cue in [0, 1].
    pub relief: f32,
    /// Estimated roughness cue in [0, 1].
    pub roughness: f32,
}

impl SpatialFormStats {
    pub fn validate(&self) -> Result<(), String> {
        if self.band_energy.iter().any(|v| !v.is_finite() || *v < 0.0)
            || self.orientation_anisotropy.is_finite() == false
            || !self.edge_density.is_finite()
            || self.edge_density < 0.0
            || !self.contrast.is_finite()
            || self.contrast < 0.0
            || !self.periodicity_scale.is_finite()
            || self.periodicity_scale < 0.0
            || !self.component_size_mean.is_finite()
            || self.component_size_mean < 0.0
            || !self.relief.is_finite()
            || !(0.0..=1.0).contains(&self.relief)
            || !self.roughness.is_finite()
            || !(0.0..=1.0).contains(&self.roughness)
        {
            return Err("spatial form stats are invalid".into());
        }
        Ok(())
    }
}

/// Symbolic motif cell classes stored in the 8x8 rectified order grid.
pub const APPEARANCE_ORDER_GRID_SIDE: usize = 8;
pub const APPEARANCE_ORDER_CLASS_VOID: u8 = 0;
pub const APPEARANCE_ORDER_CLASS_MORTAR: u8 = 1;
pub const APPEARANCE_ORDER_CLASS_FACE: u8 = 2;
pub const APPEARANCE_ORDER_CLASS_EDGE: u8 = 3;

/// Pack a symbolic motif class (bits 6..7) and relative tone (bits 0..3) into
/// one order-grid cell; bits 4..5 stay reserved zero.
pub fn appearance_order_grid_cell(class: u8, tone: u8) -> u8 {
    (class.min(3) << 6) | (tone.min(15) & 0x0f)
}

/// Symbolic class of one packed order-grid cell.
pub fn appearance_order_grid_class(cell: u8) -> u8 {
    cell >> 6
}

/// Relative tone (0..15) of one packed order-grid cell.
pub fn appearance_order_grid_tone(cell: u8) -> u8 {
    cell & 0x0f
}

fn appearance_order_harmonics_identity(value: &[f32; 8]) -> bool {
    value.iter().all(|v| v.abs() <= 1.0e-6)
}

fn appearance_order_grid_identity(value: &[[u8; 8]; 8]) -> bool {
    value.iter().flatten().all(|cell| *cell == 0)
}

fn appearance_order_grid_meta_identity(value: &[f32; 4]) -> bool {
    value.iter().all(|v| v.abs() <= 1.0e-6)
}

/// Compact measured appearance order over a support region (X6.7a/X6.7h).
///
/// This is a field/order invariant, not a source page: four deterministic
/// colour clusters (absolute de-lit reflectance albedo + area share), a 4x4
/// relative-luminance field over the support band, and (where pose/depth
/// exists) a compact rectified 8x8 symbolic motif grid plus low-order
/// harmonic basis. Inferred carriers synthesize their pattern from this order;
/// no observed page, tile or source pixel is sampled. `weights` all zero marks
/// an unmeasured/identity order.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AppearanceOrder {
    /// Absolute reflectance palette colours (same normalization as albedo).
    pub palette: [[f32; 3]; 4],
    /// Area shares of the four palette clusters; sum is 1 when measured.
    pub weights: [f32; 4],
    /// 4x4 relative-luminance field over the support region (1.0 = mean).
    pub field: [[f32; 4]; 4],
    /// Measured spatial order of the repeating motif:
    /// `[width/height aspect, row stagger, joint half-width fraction, size variation]`.
    /// Zero structure means an unmeasured/flat order (no lattice).
    #[serde(default)]
    pub structure: [f32; 4],
    /// Measured motif texture response:
    /// `[block tone variation, within-block texture contrast, course-height
    /// variation, organic contour/edge irregularity]`.
    #[serde(default)]
    pub texture: [f32; 4],
    /// Low-order rectified motif harmonic basis:
    /// `[phase_u, phase_v, orientation_cos2, orientation_sin2,
    ///   harmonic_u, harmonic_v, harmonic_diag, harmonic_fine]`.
    /// All zero when no rectified support frame was measured.
    #[serde(
        default,
        skip_serializing_if = "appearance_order_harmonics_identity"
    )]
    pub harmonics: [f32; 8],
    /// Compact 8x8 rectified symbolic motif grid. Each cell packs class in
    /// bits 6..7 (void/mortar/face/edge) and relative tone in bits 0..3;
    /// bits 4..5 are reserved zero. Symbolic order only, never source pixels.
    #[serde(default, skip_serializing_if = "appearance_order_grid_identity")]
    pub grid: [[u8; 8]; 8],
    /// Rectified motif grid metadata:
    /// `[fill, confidence, tone_contrast, orientation_strength]`.
    #[serde(default, skip_serializing_if = "appearance_order_grid_meta_identity")]
    pub grid_meta: [f32; 4],
}

impl Default for AppearanceOrder {
    fn default() -> Self {
        Self {
            palette: [[0.42; 3]; 4],
            weights: [0.0; 4],
            field: [[1.0; 4]; 4],
            structure: [0.0; 4],
            texture: [0.0; 4],
            harmonics: [0.0; 8],
            grid: [[0; 8]; 8],
            grid_meta: [0.0; 4],
        }
    }
}

impl AppearanceOrder {
    pub fn is_identity(&self) -> bool {
        self.weights.iter().all(|weight| *weight <= 1.0e-6)
            && self
                .field
                .iter()
                .flatten()
                .all(|value| (*value - 1.0).abs() <= 1.0e-4)
            && self.structure.iter().all(|value| value.abs() <= 1.0e-6)
            && self.texture.iter().all(|value| value.abs() <= 1.0e-6)
            && self.harmonics.iter().all(|value| value.abs() <= 1.0e-6)
            && self.grid.iter().flatten().all(|cell| *cell == 0)
            && self.grid_meta.iter().all(|value| value.abs() <= 1.0e-6)
    }

    /// One packed symbolic cell from the measured rectified 8x8 motif grid.
    pub fn grid_cell(&self, x: usize, y: usize) -> u8 {
        self.grid
            .get(y.min(APPEARANCE_ORDER_GRID_SIDE - 1))
            .and_then(|row| row.get(x.min(APPEARANCE_ORDER_GRID_SIDE - 1)))
            .copied()
            .unwrap_or(0)
    }

    /// Whether any symbolic grid cell was measured.
    pub fn has_grid(&self) -> bool {
        self.grid.iter().flatten().any(|cell| *cell != 0)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self
            .palette
            .iter()
            .flatten()
            .any(|value| !value.is_finite() || *value < 0.0 || *value > 4.0)
        {
            return Err("appearance order palette is invalid".into());
        }
        if self
            .weights
            .iter()
            .any(|weight| !weight.is_finite() || *weight < 0.0 || *weight > 1.0)
        {
            return Err("appearance order weights are invalid".into());
        }
        let sum: f32 = self.weights.iter().sum();
        if sum > 1.0e-4 && (sum - 1.0).abs() > 0.02 {
            return Err("appearance order weights must sum to one".into());
        }
        if self
            .field
            .iter()
            .flatten()
            .any(|value| !value.is_finite() || *value < 0.1 || *value > 4.0)
        {
            return Err("appearance order field is invalid".into());
        }
        if self.structure.iter().any(|value| !value.is_finite())
            || self.structure[0] < 0.0
            || self.structure[0] > 4.0
            || !(0.0..=1.0).contains(&self.structure[1])
            || self.structure[2] < 0.0
            || self.structure[2] > 0.5
            || self.structure[3] < 0.0
            || self.structure[3] > 0.8
        {
            return Err("appearance order structure is invalid".into());
        }
        if self.texture.iter().any(|value| !value.is_finite() || !(0.0..=1.0).contains(value)) {
            return Err("appearance order texture is invalid".into());
        }
        if self.harmonics.iter().any(|value| !value.is_finite())
            || !(0.0..=1.0).contains(&self.harmonics[0])
            || !(0.0..=1.0).contains(&self.harmonics[1])
            || !(-1.0..=1.0).contains(&self.harmonics[2])
            || !(-1.0..=1.0).contains(&self.harmonics[3])
            || self.harmonics[4..].iter().any(|value| !(0.0..=1.0).contains(value))
        {
            return Err("appearance order harmonics are invalid".into());
        }
        for row in &self.grid {
            for &cell in row {
                if cell & 0x30 != 0
                    || (appearance_order_grid_class(cell) == APPEARANCE_ORDER_CLASS_VOID
                        && appearance_order_grid_tone(cell) != 0)
                {
                    return Err("appearance order grid symbol is invalid".into());
                }
            }
        }
        if self
            .grid_meta
            .iter()
            .any(|value| !value.is_finite() || !(0.0..=1.0).contains(value))
        {
            return Err("appearance order grid metadata is invalid".into());
        }
        if self.has_grid() && self.grid_meta[0] <= 0.0 {
            return Err("appearance order grid must carry measured fill".into());
        }
        if !self.has_grid() && self.grid_meta[0] > 0.0 {
            return Err("appearance order grid metadata has no measured grid".into());
        }
        Ok(())
    }
}

/// Material p-set detail: optics, measured form statistics, coverage,
/// provenance and the appearance face/ownership contract.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MaterialAppearance {
    pub metallic: f32,
    pub emission: f32,
    pub spatial_form: SpatialFormStats,
    pub coverage: f32,
    pub confidence: f32,
    pub provenance: ProvenanceRecord,
    pub appearance: AppearanceRecord,
    /// Deterministic form prediction before residual re-enfolding. Absent on
    /// legacy records and on forms the residual pass skipped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prior_spatial_form: Option<SpatialFormStats>,
    /// Compact measured appearance order (palette + field). Absent/identity on
    /// legacy records; never a source page.
    #[serde(default, skip_serializing_if = "AppearanceOrder::is_identity")]
    pub order: AppearanceOrder,
}

impl MaterialAppearance {
    pub fn validate(&self) -> Result<(), String> {
        if !self.metallic.is_finite()
            || !(0.0..=1.0).contains(&self.metallic)
            || !self.emission.is_finite()
            || self.emission < 0.0
            || !self.coverage.is_finite()
            || !(0.0..=1.0).contains(&self.coverage)
            || !self.confidence.is_finite()
            || !(0.0..=1.0).contains(&self.confidence)
        {
            return Err("material appearance is invalid".into());
        }
        self.spatial_form.validate()?;
        if let Some(prior) = &self.prior_spatial_form {
            prior.validate()?;
        }
        self.provenance.validate()?;
        self.appearance.validate()?;
        self.order.validate()?;
        Ok(())
    }
}

/// Measured world-space radiance statistics for one observed support patch.
/// Display-referred mean RGB / luma with world-space sample count; kept beside
/// the de-lit reflectance p-set so brightness/emission contrast (e.g. a lit
/// ceiling grid vs wall panels) is not normalized away.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct MeasuredRadiance {
    pub mean_rgb: [f32; 3],
    pub luma_mean: f32,
    pub luma_std: f32,
    pub samples: u32,
}

impl MeasuredRadiance {
    pub fn validate(&self) -> Result<(), String> {
        if self.mean_rgb.iter().any(|v| !v.is_finite() || *v < 0.0 || *v > 1.0)
            || !self.luma_mean.is_finite()
            || !(0.0..=1.0).contains(&self.luma_mean)
            || !self.luma_std.is_finite()
            || self.luma_std < 0.0
            || self.samples == 0
        {
            return Err("measured radiance is invalid".into());
        }
        Ok(())
    }
}

/// One measured support-surface patch of a region.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SurfacePatch {
    /// 0 floor, 1 wall, 2 ceiling, 3 other.
    pub support: u16,
    pub normal: [f32; 3],
    pub center: Option<[f32; 3]>,
    pub extent: [f32; 2],
    pub material: u16,
    pub coverage: f32,
    pub confidence: f32,
    /// Measured world-space radiance on this support patch (optional for
    /// legacy/planar records).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measured_radiance: Option<MeasuredRadiance>,
}

impl SurfacePatch {
    pub fn validate(&self, materials: usize) -> Result<(), String> {
        if self.support > 3 {
            return Err("surface patch support is invalid".into());
        }
        if self.material as usize >= materials {
            return Err("surface patch material is outside materials".into());
        }
        let normal_len = (self.normal[0] * self.normal[0]
            + self.normal[1] * self.normal[1]
            + self.normal[2] * self.normal[2])
            .sqrt();
        if self.normal.iter().any(|v| !v.is_finite())
            || (normal_len - 1.0).abs() > 1.0e-2
            || self.extent.iter().any(|v| !v.is_finite() || *v < 0.0)
            || self
                .center
                .is_some_and(|c| c.iter().any(|v| !v.is_finite()))
            || !self.coverage.is_finite()
            || !(0.0..=1.0).contains(&self.coverage)
            || !self.confidence.is_finite()
            || !(0.0..=1.0).contains(&self.confidence)
        {
            return Err("surface patch is invalid".into());
        }
        if let Some(radiance) = &self.measured_radiance {
            radiance.validate()?;
        }
        Ok(())
    }
}

/// One measured region support plane frame preserved in the compact biome:
/// world-space center, unit normal, half extents and material p-set. This is a
/// measured spatial frame of the region, not a room box.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct MeasuredSupportFrame {
    pub center: [f32; 3],
    pub normal: [f32; 3],
    pub extent: [f32; 2],
    pub material: u16,
}

impl MeasuredSupportFrame {
    pub fn validate(&self) -> Result<(), String> {
        let len = (self.normal[0] * self.normal[0]
            + self.normal[1] * self.normal[1]
            + self.normal[2] * self.normal[2])
            .sqrt();
        if self
            .center
            .iter()
            .chain(self.normal.iter())
            .chain(self.extent.iter())
            .any(|v| !v.is_finite())
            || (len - 1.0).abs() > 1.0e-2
            || self.extent.iter().any(|v| *v < 0.0)
        {
            return Err("measured support frame is invalid".into());
        }
        Ok(())
    }

    /// Deterministic in-plane tangent basis matching the observer support patch
    /// construction.
    pub fn tangent_basis(normal: [f32; 3]) -> ([f32; 3], [f32; 3]) {
        let helper = if normal[1].abs() < 0.9 {
            [0.0, 1.0, 0.0]
        } else {
            [1.0, 0.0, 0.0]
        };
        let cross = |a: [f32; 3], b: [f32; 3]| {
            [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ]
        };
        let normalize = |v: [f32; 3]| {
            let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            if len > 1.0e-6 {
                [v[0] / len, v[1] / len, v[2] / len]
            } else {
                [1.0, 0.0, 0.0]
            }
        };
        let tu = normalize(cross(normal, helper));
        let tv = normalize(cross(normal, tu));
        (tu, tv)
    }

    /// Signed distance from a world point to this measured support plane.
    pub fn plane_distance(&self, point: [f32; 3]) -> f32 {
        self.normal[0] * (point[0] - self.center[0])
            + self.normal[1] * (point[1] - self.center[1])
            + self.normal[2] * (point[2] - self.center[2])
    }
}

/// Regional portal/aperture evidence. Shares are normalized observer-band
/// measurements in v2; later contact-graph extraction adds world-space
/// geometry while keeping the same fields.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PortalGeometry {
    pub width_share: f32,
    pub height_share: f32,
    pub offset_share: f32,
    pub open_sky_share: f32,
}

impl PortalGeometry {
    pub fn validate(&self) -> Result<(), String> {
        if [
            self.width_share,
            self.height_share,
            self.offset_share,
            self.open_sky_share,
        ]
        .iter()
        .any(|v| !v.is_finite())
            || self.width_share < 0.0
            || self.height_share < 0.0
            || !(0.0..=1.0).contains(&self.open_sky_share)
        {
            return Err("portal geometry is invalid".into());
        }
        Ok(())
    }
}

/// Measured support subspace of a region. A 2D scan is honestly labelled
/// `Planar`; depth/pose-backed surfaces are `Metric3D`; raycast captures can
/// carry `Raycast` without a separate code path.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SupportSpace {
    #[default]
    Planar,
    #[serde(rename = "metric3d")]
    Metric3D,
    Raycast,
}

/// Region support/level detail: surface patches, floor/ceiling levels, sky
/// openness, portal evidence and provenance.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RegionSupport {
    #[serde(default)]
    pub support_space: SupportSpace,
    pub surface_patches: Vec<SurfacePatch>,
    /// Floor, wall, ceiling material p-set references.
    pub support_materials: [u16; 3],
    /// Indices into `ObservedWorld.features`/objects owned by this region.
    pub feature_refs: Vec<u16>,
    pub floor_level: Option<f32>,
    pub ceiling_level: Option<f32>,
    pub sky_openness: f32,
    pub portal: Option<PortalGeometry>,
    pub plane_family: [f32; 3],
    pub provenance: ProvenanceRecord,
}

impl RegionSupport {
    pub fn validate(&self, materials: usize) -> Result<(), String> {
        for patch in &self.surface_patches {
            patch.validate(materials)?;
        }
        if self
            .support_materials
            .iter()
            .any(|m| *m as usize >= materials)
        {
            return Err("region support material is outside materials".into());
        }
        if self.floor_level.is_some_and(|v| !v.is_finite())
            || self.ceiling_level.is_some_and(|v| !v.is_finite())
            || !self.sky_openness.is_finite()
            || !(0.0..=1.0).contains(&self.sky_openness)
            || self.portal.is_some_and(|p| p.validate().is_err())
        {
            return Err("region support is invalid".into());
        }
        let len = (self.plane_family[0] * self.plane_family[0]
            + self.plane_family[1] * self.plane_family[1]
            + self.plane_family[2] * self.plane_family[2])
            .sqrt();
        if self.plane_family.iter().any(|v| !v.is_finite()) || (len - 1.0).abs() > 1.0e-2 {
            return Err("region support plane family is not a unit normal".into());
        }
        self.provenance.validate()?;
        Ok(())
    }
}

/// Support/attachment relation of an object or feature p-set.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ObjectAttachment {
    #[default]
    Surface,
    Free,
    CameraViewport,
    CameraHeld,
    Observer,
}

/// Temporal mode of an object or feature p-set. All modes run on one clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TemporalMode {
    #[default]
    Static,
    Animated,
    Moving,
    Transient,
    ObserverAttached,
}

/// Compact measured 8x8 silhouette occupancy and footprint attachment cue for
/// one feature/object p-set. This is symbolic order, never a source page:
/// `mask` stores one bit per cell, `occupancy` matches the set-bit share,
/// `aspect`/`orientation` describe the measured support-plane contour, and
/// `attachment_depth`/`bevel` bound the seated protrusion or recess in metres.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FeatureSilhouette {
    /// Eight row bits, bit 7 = leftmost cell, row 0 = top of the measured bbox.
    pub mask: [u8; 8],
    /// Occupied cell share in `[0, 1]`; matches `mask` popcount / 64.
    pub occupancy: f32,
    /// Measured width/height aspect ratio in `[0.25, 4]`.
    pub aspect: f32,
    /// Measured in-plane principal orientation in radians.
    pub orientation: f32,
    /// Signed support-normal offset in metres: positive protrudes, negative
    /// recesses, zero is flush. Never exceeds `bevel` in magnitude.
    pub attachment_depth: f32,
    /// Measured bevel/recess allowance in metres (`>= |attachment_depth|`).
    pub bevel: f32,
    /// Boundary irregularity / organic outline cue in `[0, 1]`.
    pub outline: f32,
}

impl FeatureSilhouette {
    pub const SIDE: usize = 8;

    pub fn occupied_cells(mask: &[u8; 8]) -> u32 {
        mask.iter().map(|row| u32::from(row.count_ones())).sum()
    }

    pub fn occupancy_of(mask: &[u8; 8]) -> f32 {
        Self::occupied_cells(mask) as f32 / (Self::SIDE * Self::SIDE) as f32
    }

    /// Boundary-edge share of occupied cells: a compact organic contour cue.
    pub fn outline_of(mask: &[u8; 8]) -> f32 {
        let occupied = Self::occupied_cells(mask);
        if occupied == 0 {
            return 0.0;
        }
        let mut boundary = 0u32;
        for row in 0..Self::SIDE {
            for col in 0..Self::SIDE {
                if mask[row] & (1u8 << (Self::SIDE - 1 - col)) == 0 {
                    continue;
                }
                if row == 0 || mask[row - 1] & (1u8 << (Self::SIDE - 1 - col)) == 0 {
                    boundary += 1;
                }
                if row + 1 == Self::SIDE
                    || mask[row + 1] & (1u8 << (Self::SIDE - 1 - col)) == 0
                {
                    boundary += 1;
                }
                if col == 0 || mask[row] & (1u8 << (Self::SIDE - col)) == 0 {
                    boundary += 1;
                }
                if col + 1 == Self::SIDE || mask[row] & (1u8 << (Self::SIDE - 2 - col)) == 0 {
                    boundary += 1;
                }
            }
        }
        (boundary as f32 / (occupied * 4) as f32).clamp(0.0, 1.0)
    }

    pub fn cell_occupied(&self, row: usize, col: usize) -> bool {
        row < Self::SIDE
            && col < Self::SIDE
            && self.mask[row] & (1u8 << (Self::SIDE - 1 - col)) != 0
    }

    pub fn validate(&self) -> Result<(), String> {
        let occupied = Self::occupied_cells(&self.mask);
        if occupied == 0
            || !self.occupancy.is_finite()
            || !(0.0..=1.0).contains(&self.occupancy)
            || (self.occupancy - Self::occupancy_of(&self.mask)).abs() > 0.02
        {
            return Err("feature silhouette occupancy is invalid".into());
        }
        if !self.aspect.is_finite()
            || !(0.25..=4.0).contains(&self.aspect)
            || !self.orientation.is_finite()
            || self.orientation.abs() > std::f32::consts::PI + 0.01
            || !self.attachment_depth.is_finite()
            || self.attachment_depth.abs() > 0.25
            || !self.bevel.is_finite()
            || !(0.001..=0.25).contains(&self.bevel)
            || self.attachment_depth.abs() > self.bevel + 1.0e-4
            || !self.outline.is_finite()
            || !(0.0..=1.0).contains(&self.outline)
        {
            return Err("feature silhouette attachment/bevel/outline is invalid".into());
        }
        Ok(())
    }
}

/// Object/feature p-set detail on its owning region/support.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct ObjectDetail {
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
    /// Compact measured silhouette/attachment cue; absent on legacy records.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub silhouette: Option<FeatureSilhouette>,
}

impl ObjectDetail {
    pub fn validate(&self) -> Result<(), String> {
        if self
            .anchor_world
            .is_some_and(|a| a.iter().any(|v| !v.is_finite()))
            || self
                .orientation
                .is_some_and(|o| o.iter().any(|v| !v.is_finite()))
            || self
                .extent_world
                .is_some_and(|e| e.iter().any(|v| !v.is_finite() || *v < 0.0))
            || self.depth.is_some_and(|v| !v.is_finite() || v < 0.0)
            || self.relief.is_some_and(|v| !v.is_finite() || v < 0.0)
            || self
                .lifetime_s
                .is_some_and(|l| l.iter().any(|v| !v.is_finite()) || l[1] < l[0])
            || self.cadence_hz.is_some_and(|v| !v.is_finite() || v < 0.0)
        {
            return Err("object detail is invalid".into());
        }
        if let Some(silhouette) = &self.silhouette {
            silhouette.validate()?;
        }
        Ok(())
    }
}

/// One bounded silhouette/bbox/scale trajectory sample of a tracked process.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TrackSample {
    /// Source frame index this sample was observed in.
    pub frame: usize,
    /// Normalised window bbox `[x0, y0, x1, y1]`.
    pub bbox: [f32; 4],
    /// Support-local anchor `[across, vertical]`.
    pub anchor: [f32; 2],
    /// Support-local half extent scale `[across, vertical]`.
    pub scale: [f32; 2],
    /// Component pixel fill inside its bbox `[0, 1]`.
    pub silhouette_fill: f32,
    /// Component pixel share of its frame `[0, 1]`.
    pub area_share: f32,
}

impl TrackSample {
    pub fn validate(&self) -> Result<(), String> {
        if self.bbox.iter().any(|v| !v.is_finite())
            || self.bbox[0] > self.bbox[2]
            || self.bbox[1] > self.bbox[3]
            || self
                .anchor
                .iter()
                .chain(self.scale.iter())
                .any(|v| !v.is_finite())
            || self.scale.iter().any(|v| *v < 0.0)
            || !self.silhouette_fill.is_finite()
            || !(0.0..=1.0).contains(&self.silhouette_fill)
            || !self.area_share.is_finite()
            || !(0.0..=1.0).contains(&self.area_share)
        {
            return Err("track sample is invalid".into());
        }
        Ok(())
    }
}

/// Deterministic summary of a process trajectory.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TrackTrajectory {
    /// Number of associated observations behind the summary.
    pub samples: usize,
    pub start_frame: usize,
    pub end_frame: usize,
    pub start_anchor: [f32; 2],
    pub end_anchor: [f32; 2],
    pub path_length: f32,
    pub endpoint_displacement: f32,
    pub mean_scale: [f32; 2],
    pub min_scale: [f32; 2],
    pub max_scale: [f32; 2],
    pub mean_area_share: f32,
    pub mean_silhouette_fill: f32,
}

impl TrackTrajectory {
    pub fn validate(&self) -> Result<(), String> {
        if self.start_frame > self.end_frame
            || [
                self.start_anchor[0],
                self.start_anchor[1],
                self.end_anchor[0],
                self.end_anchor[1],
                self.path_length,
                self.endpoint_displacement,
                self.mean_scale[0],
                self.mean_scale[1],
                self.min_scale[0],
                self.min_scale[1],
                self.max_scale[0],
                self.max_scale[1],
                self.mean_area_share,
                self.mean_silhouette_fill,
            ]
            .iter()
            .any(|v| !v.is_finite())
            || self.path_length < 0.0
            || self.endpoint_displacement < 0.0
            || self.mean_scale.iter().any(|v| *v < 0.0)
            || self.min_scale.iter().any(|v| *v < 0.0)
            || self.max_scale.iter().any(|v| *v < 0.0)
            || !(0.0..=1.0).contains(&self.mean_area_share)
            || !(0.0..=1.0).contains(&self.mean_silhouette_fill)
        {
            return Err("track trajectory is invalid".into());
        }
        Ok(())
    }
}

/// Honest observed process event kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackEventKind {
    Appearance,
    Disappearance,
    Fission,
    Fusion,
}

impl TrackEventKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Appearance => "appearance",
            Self::Disappearance => "disappearance",
            Self::Fission => "fission",
            Self::Fusion => "fusion",
        }
    }

    pub fn rank(self) -> u8 {
        match self {
            Self::Appearance => 0,
            Self::Fission => 1,
            Self::Fusion => 2,
            Self::Disappearance => 3,
        }
    }
}

/// One measured temporal process event with frame/lifetime and provenance.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TrackEvent {
    pub kind: TrackEventKind,
    /// Source frame index where the event was observed.
    pub frame: usize,
    /// Lifetime window of the track carrying this event.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lifetime_s: Option<[f32; 2]>,
    /// Support-local anchor of the related track at a fission/fusion event.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub related_anchor: Option<[f32; 2]>,
    pub confidence: f32,
    pub provenance: ProvenanceRecord,
}

/// Measured actor/process track evidence: bounded trajectory samples,
/// summary, IoU track confidence and honest events. Legacy records omit it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct ProcessTrack {
    #[serde(default)]
    pub samples: Vec<TrackSample>,
    #[serde(default)]
    pub trajectory: TrackTrajectory,
    /// Mean bbox IoU of associated observations in `[0, 1]`.
    #[serde(default)]
    pub iou_confidence: f32,
    #[serde(default)]
    pub events: Vec<TrackEvent>,
}

/// Observed/mirrored provenance with an observer producer is lawful only on
/// observer-attached processes; event provenance follows the same rule.
pub(crate) fn process_provenance_allowed(
    provenance: &ProvenanceRecord,
    observer_attached: bool,
) -> bool {
    if provenance.validate().is_ok() {
        return true;
    }
    observer_attached
        && provenance.origin == Origin::Observed
        && matches!(
            provenance.producer,
            ProducerRelation::ObserverViewport | ProducerRelation::ObserverHeld
        )
}

impl ProcessTrack {
    pub fn validate(&self) -> Result<(), String> {
        if self.samples.len() > MAX_TRACK_SAMPLES || self.events.len() > MAX_TRACK_EVENTS {
            return Err("process track exceeds record bounds".into());
        }
        for sample in &self.samples {
            sample.validate()?;
        }
        self.trajectory.validate()?;
        if !self.iou_confidence.is_finite() || !(0.0..=1.0).contains(&self.iou_confidence) {
            return Err("process track iou confidence is invalid".into());
        }
        for event in &self.events {
            if !event.confidence.is_finite() || !(0.0..=1.0).contains(&event.confidence) {
                return Err("process track event confidence is invalid".into());
            }
            if event
                .lifetime_s
                .is_some_and(|l| l.iter().any(|v| !v.is_finite()) || l[1] < l[0])
            {
                return Err("process track event lifetime is invalid".into());
            }
            if event
                .related_anchor
                .is_some_and(|a| a.iter().any(|v| !v.is_finite()))
            {
                return Err("process track event related anchor is invalid".into());
            }
            if !process_provenance_allowed(&event.provenance, true) {
                return Err("process track event provenance is invalid".into());
            }
        }
        Ok(())
    }

    pub fn event_count(&self, kind: TrackEventKind) -> usize {
        self.events
            .iter()
            .filter(|event| event.kind == kind)
            .count()
    }
}

/// Recurrent projective motor relation between two contacted regions.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TransitionMotor {
    pub rotor: [f32; 4],
    pub translation: [f32; 3],
    pub scale: f32,
}

impl TransitionMotor {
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
            return Err("transition motor is invalid".into());
        }
        Ok(())
    }
}

/// Contact-graph relation detail: portal, dihedral/level relation, motor,
/// confidence and provenance.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ContactRelation {
    pub portal: Option<PortalGeometry>,
    pub dihedral: Option<f32>,
    pub level_delta: Option<f32>,
    pub motor: Option<TransitionMotor>,
    pub confidence: f32,
    pub provenance: ProvenanceRecord,
}

impl ContactRelation {
    pub fn validate(&self) -> Result<(), String> {
        if self.portal.is_some_and(|p| p.validate().is_err())
            || self.dihedral.is_some_and(|v| !v.is_finite())
            || self.level_delta.is_some_and(|v| !v.is_finite())
            || self.motor.is_some_and(|m| m.validate().is_err())
            || !self.confidence.is_finite()
            || !(0.0..=1.0).contains(&self.confidence)
        {
            return Err("contact relation is invalid".into());
        }
        self.provenance.validate()?;
        Ok(())
    }
}

/// Conceptual aliases for the one world-record schema. The types keep their
/// historical Rust names; reports use the same fields.
pub type WorldRegion = ObservedRegion;
pub type MaterialPset = ObservedMaterial;
pub type ObjectPset = ObservedFeature;
pub type RegionContact = ObservedContact;

/// Observed provenance helper for producers inside the world record.
pub const fn observed_evidence_provenance() -> ProvenanceRecord {
    ProvenanceRecord::new(Origin::Observed, ProducerRelation::ObservedEvidence, 0)
}

/// One observed material p-set with explicit support and merge evidence.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObservedMaterial {
    pub albedo: [f32; 3],
    pub roughness: f32,
    pub form: u32,
    pub weight: f32,
    /// Number of observed pixels/frames supporting this p-set.
    pub support_count: u32,
    /// Number of lower-support p-sets deterministically merged into this one.
    pub merged_from: u32,
    /// v2 material detail (optics, spatial form, appearance ownership).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub appearance: Option<MaterialAppearance>,
}

impl ObservedMaterial {
    pub fn from_seed(material: SeedMaterial, support_count: u32) -> Self {
        Self {
            albedo: material.albedo,
            roughness: material.roughness,
            form: material.form,
            weight: material.weight,
            support_count,
            merged_from: 0,
            appearance: None,
        }
    }

    pub fn with_appearance(mut self, appearance: MaterialAppearance) -> Self {
        self.appearance = Some(appearance);
        self
    }

    pub fn to_seed(&self) -> SeedMaterial {
        SeedMaterial {
            albedo: self.albedo,
            roughness: self.roughness,
            form: self.form,
            weight: self.weight,
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        self.to_seed().validate()?;
        if self.merged_from > 0 && self.support_count == 0 {
            return Err("observed material merged without support".into());
        }
        if let Some(appearance) = &self.appearance {
            appearance.validate()?;
        }
        Ok(())
    }
}

/// Explicit deterministic policy for folding materials into the seed budget.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MaterialMergePolicy {
    pub budget: usize,
    pub requested: usize,
    pub retained: usize,
    pub merged: u32,
    pub strategy: String,
}

/// One rich observed region invariant: material p-sets/forms, measured
/// extents and openness, aperture/portal evidence, light distribution,
/// feature supports, chronology weight and contact neighbours.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObservedRegion {
    pub id: u16,
    /// Wall, accent/trim, floor, ceiling material indices.
    pub materials: [u16; 4],
    /// Form id of each role material.
    pub forms: [u32; 4],
    /// Wall material-form descriptor (the biome's form invariant).
    pub wall_form: u32,
    /// Temporal weight (fraction of valid sampled frames in this region).
    pub weight: f32,
    /// Number of sampled frames assigned to this region.
    pub support_count: u32,
    /// Support/coverage confidence in `[0, 1]`.
    pub confidence: f32,
    /// Measured relative extents: width, depth, height.
    pub extent: [f32; 3],
    pub aspect: f32,
    /// Fraction of the wall band not covered by the wall p-set.
    pub openness: f32,
    /// Fraction of the upper band not covered by the ceiling p-set (open sky
    /// or a high/varied ceiling).
    pub ceiling_openness: f32,
    /// Measured aperture/feature share of the wall band.
    pub aperture: f32,
    /// Longest wall-band gap share (measured portal width evidence).
    pub portal_width: f32,
    /// Wall-band luminance distribution: mean and contrast, normalised 0..1.
    pub light: [f32; 2],
    /// Number of feature records per support (floor, wall, ceiling).
    pub features_by_support: [usize; 3],
    pub max_feature_emission: f32,
    /// Contact neighbours (`u16::MAX` = none).
    pub contact: [u16; 4],
    /// Temporal transition share for each contact slot.
    pub contact_weights: [f32; 4],
    /// v2 world-support/portal/level detail.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub support: Option<RegionSupport>,
}

impl ObservedRegion {
    pub fn validate(&self, materials: usize, regions: usize) -> Result<(), String> {
        for (name, index) in [
            ("wall", self.materials[0]),
            ("accent", self.materials[1]),
            ("floor", self.materials[2]),
            ("ceiling", self.materials[3]),
        ] {
            if index as usize >= materials {
                return Err(format!(
                    "observed region {name} material {index} is outside 0..{materials}"
                ));
            }
        }
        if self.extent.iter().any(|v| !v.is_finite() || *v <= 0.0) {
            return Err("observed region extent is invalid".into());
        }
        if !self.aspect.is_finite()
            || self.aspect <= 0.0
            || !self.openness.is_finite()
            || !(0.0..=1.0).contains(&self.openness)
            || !self.ceiling_openness.is_finite()
            || !(0.0..=1.0).contains(&self.ceiling_openness)
            || !self.aperture.is_finite()
            || !(0.0..=1.0).contains(&self.aperture)
            || !self.portal_width.is_finite()
            || !(0.0..=1.0).contains(&self.portal_width)
            || !self.confidence.is_finite()
            || !(0.0..=1.0).contains(&self.confidence)
            || self
                .light
                .iter()
                .any(|v| !v.is_finite() || !(0.0..=1.0).contains(v))
            || !self.weight.is_finite()
            || self.weight < 0.0
            || !self.max_feature_emission.is_finite()
            || self.max_feature_emission < 0.0
        {
            return Err("observed region fields are invalid".into());
        }
        for (neighbor, weight) in self.contact.iter().zip(self.contact_weights) {
            if *neighbor != u16::MAX && *neighbor as usize >= regions {
                return Err("observed region contact is outside regions".into());
            }
            if !weight.is_finite() || !(0.0..=1.0).contains(&weight) {
                return Err("observed region contact weight is invalid".into());
            }
        }
        if let Some(support) = &self.support {
            support.validate(materials)?;
        }
        Ok(())
    }
}

/// One observed feature/object support on its own region's surface.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObservedFeature {
    pub region: u16,
    /// 0 floor, 1 wall, 2 ceiling.
    pub support: u16,
    pub material: u16,
    pub anchor: [f32; 2],
    pub half_extent: [f32; 2],
    pub emission: f32,
    pub weight: f32,
    /// Observed pixel support of this feature p-set.
    pub support_count: u32,
    /// Pixel-share confidence in `[0, 1]`.
    pub confidence: f32,
    pub provenance: crate::provenance::ProvenanceRecord,
    /// v2 object/feature attachment, geometry and temporal detail.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub object: Option<ObjectDetail>,
    /// Measured actor/process track evidence (observer/free processes only;
    /// world-surface objects leave this absent).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub track: Option<ProcessTrack>,
}

/// Whether a feature p-set is a world-surface object that may be baked into
/// the world seed/architecture. Free actors and observer-attached processes
/// stay in the one world record but never enter world surfaces.
pub fn feature_is_world_surface(feature: &ObservedFeature) -> bool {
    feature.object.as_ref().is_none_or(|object| {
        !object.observer_attached && object.attachment == ObjectAttachment::Surface
    })
}

impl ObservedFeature {
    /// Compile this object/actor carrier's `SurfaceForm` from its measured
    /// material p-set, preserving measured form/roughness/scale/atlas/mip and
    /// stripping observed pages from inferred provenance.
    pub fn surface_form(
        &self,
        slot: u16,
        material: &ObservedMaterial,
    ) -> crate::surface_form::SurfaceForm {
        crate::surface_form::SurfaceForm::from_observed_feature(slot, self, material)
    }

    pub fn to_seed(&self) -> SeedFeature {
        SeedFeature {
            room: self.region,
            support: self.support,
            material: self.material,
            anchor: self.anchor,
            half_extent: self.half_extent,
            emission: self.emission,
            weight: self.weight,
            provenance: self.provenance,
        }
    }

    pub fn validate(&self, regions: usize, materials: usize) -> Result<(), String> {
        self.to_seed().validate(regions, materials)?;
        if !self.confidence.is_finite() || !(0.0..=1.0).contains(&self.confidence) {
            return Err("observed feature confidence is invalid".into());
        }
        if let Some(object) = &self.object {
            object.validate()?;
        }
        if let Some(track) = &self.track {
            track.validate()?;
            let observer_attached = self
                .object
                .as_ref()
                .is_some_and(|object| object.observer_attached || object.attachment != ObjectAttachment::Surface);
            if !process_provenance_allowed(&self.provenance, observer_attached) {
                return Err("observed feature track provenance is invalid".into());
            }
            if track
                .events
                .iter()
                .any(|event| !process_provenance_allowed(&event.provenance, observer_attached))
            {
                return Err("observed feature track event provenance is invalid".into());
            }
        }
        Ok(())
    }
}

/// Undirected temporal contact between two observed regions.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObservedContact {
    pub a: u16,
    pub b: u16,
    pub transitions: u32,
    pub weight: f32,
    /// v2 contact-graph relation detail.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relation: Option<ContactRelation>,
}

impl ObservedContact {
    pub fn validate(&self, regions: usize) -> Result<(), String> {
        if self.a as usize >= regions || self.b as usize >= regions || self.a == self.b {
            return Err("observed contact endpoints are invalid".into());
        }
        if !self.weight.is_finite() || !(0.0..=1.0).contains(&self.weight) {
            return Err("observed contact weight is invalid".into());
        }
        if let Some(relation) = &self.relation {
            relation.validate()?;
        }
        Ok(())
    }
}

/// One versioned whole-video observation contract shared by observer, seed,
/// unfoldment, report and play.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObservedWorld {
    pub schema: String,
    /// Sampled source frames supplied to the observer.
    pub frame_count: usize,
    /// Valid world frames assigned to a region.
    pub valid_frames: usize,
    /// Explicitly refused/unknown frames (flat, border card, UI card, overlay).
    pub unknown_frames: usize,
    pub unknown_fraction: f32,
    /// Refusal reasons for `unknown_frames`: [flat, border, card, overlay].
    pub dropped_frames: [usize; 4],
    /// Per sampled frame: observed region id, or `u16::MAX` when refused.
    pub chronology: Vec<u16>,
    pub regions: Vec<ObservedRegion>,
    pub materials: Vec<ObservedMaterial>,
    pub features: Vec<ObservedFeature>,
    pub contacts: Vec<ObservedContact>,
    pub merge_policy: MaterialMergePolicy,
    pub provenance: Origin,
    /// Live observed-support residual refinement summary (additive, v2).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub residual: Option<ResidualReport>,
}

impl ObservedWorld {
    pub fn is_legacy_schema(&self) -> bool {
        self.schema == OBSERVED_WORLD_LEGACY_SCHEMA
    }

    pub fn validate(&self) -> Result<(), String> {
        let current = self.schema == OBSERVED_WORLD_SCHEMA;
        if !current && self.schema != OBSERVED_WORLD_LEGACY_SCHEMA {
            return Err(format!(
                "observed world schema {:?} is not {OBSERVED_WORLD_SCHEMA} or legacy {OBSERVED_WORLD_LEGACY_SCHEMA}",
                self.schema
            ));
        }
        if self.regions.len() > MAX_OBSERVED_WORLD_REGIONS
            || self.features.len() > MAX_OBSERVED_WORLD_FEATURES
            || self.materials.len() > MAX_SEED_MATERIALS
        {
            return Err("observed world exceeds one of its record bounds".into());
        }
        if self.chronology.len() != self.frame_count {
            return Err("observed world chronology does not cover frame_count".into());
        }
        if self.valid_frames + self.unknown_frames != self.frame_count {
            return Err("observed world frame counts do not add up".into());
        }
        if self.dropped_frames.iter().sum::<usize>() != self.unknown_frames {
            return Err("observed world dropped-frame counts do not add up".into());
        }
        if !self.unknown_fraction.is_finite() || !(0.0..=1.0).contains(&self.unknown_fraction) {
            return Err("observed world unknown fraction is invalid".into());
        }
        for region in &self.regions {
            region.validate(self.materials.len(), self.regions.len())?;
            if current && region.support.is_none() {
                return Err("observed-world/2 region is missing support detail".into());
            }
        }
        for material in &self.materials {
            material.validate()?;
            if current && material.appearance.is_none() {
                return Err("observed-world/2 material is missing appearance detail".into());
            }
        }
        for feature in &self.features {
            feature.validate(self.regions.len(), self.materials.len())?;
            if current && feature.object.is_none() {
                return Err("observed-world/2 feature is missing object detail".into());
            }
        }
        for contact in &self.contacts {
            contact.validate(self.regions.len())?;
            if current && contact.relation.is_none() {
                return Err("observed-world/2 contact is missing relation detail".into());
            }
        }
        for (index, region) in self.regions.iter().enumerate() {
            if region.id as usize != index {
                return Err("observed world region ids must be sequential".into());
            }
        }
        for &slot in &self.chronology {
            if slot != u16::MAX && slot as usize >= self.regions.len() {
                return Err("observed world chronology references an unknown region".into());
            }
        }
        if self.merge_policy.budget != MAX_SEED_MATERIALS
            || self.merge_policy.retained > self.merge_policy.requested
            || self.merge_policy.retained + self.merge_policy.merged as usize
                != self.merge_policy.requested
            || self.merge_policy.strategy.trim().is_empty()
        {
            return Err("observed world material merge policy is invalid".into());
        }
        if let Some(residual) = &self.residual {
            residual.validate()?;
        }
        Ok(())
    }

    /// Versioned JSON encoding used as the bundle `observed/world` section.
    /// Absent contact slots are emitted as the region's own id (zero-weight
    /// self reference) rather than `u16::MAX`, so consumers that treat every
    /// raw slot as a node never see a phantom 65535 neighbour.
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        let mut wire = self.clone();
        for region in &mut wire.regions {
            let id = region.id;
            for neighbor in &mut region.contact {
                if *neighbor == u16::MAX {
                    *neighbor = id;
                }
            }
        }
        serde_json::to_vec(&wire).map_err(|error| format!("observed world encode: {error}"))
    }

    /// Inverse of `encode`: validates bounds and chronological slots on load,
    /// and canonicalises absent self-contact slots to `u16::MAX` in memory.
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        let mut world: Self = serde_json::from_slice(bytes)
            .map_err(|error| format!("observed world decode: {error}"))?;
        for region in &mut world.regions {
            let id = region.id;
            for neighbor in &mut region.contact {
                if *neighbor == id {
                    *neighbor = u16::MAX;
                }
            }
        }
        world.validate()?;
        Ok(world)
    }

    /// Drop features owned by regions that hold no valid chronology frame
    /// after persistence filtering, and resynchronise each region's measured
    /// support counts. A feature can only be observed where its place is
    /// still present in the final chronology. Returns dropped features.
    pub fn reconcile_feature_chronology(&mut self) -> usize {
        let mut present = vec![false; self.regions.len()];
        for &slot in &self.chronology {
            if slot != u16::MAX && (slot as usize) < present.len() {
                present[slot as usize] = true;
            }
        }
        let before = self.features.len();
        self.features.retain(|feature| {
            present
                .get(feature.region as usize)
                .copied()
                .unwrap_or(false)
        });
        for region in &mut self.regions {
            let mut counts = [0usize; 3];
            let mut max_emission = 0.0f32;
            for feature in &self.features {
                if feature.region == region.id {
                    counts[(feature.support as usize).min(2)] += 1;
                    max_emission = max_emission.max(feature.emission.max(0.0));
                }
            }
            region.features_by_support = counts;
            region.max_feature_emission = max_emission;
        }
        before.saturating_sub(self.features.len())
    }

    /// Confidence budget for observed feature p-sets: retain the top
    /// `share` fraction by measured confidence (deterministic original-order
    /// tie break) and resynchronise each region's support counts and refs.
    /// Low-confidence transient tracks are the first to go; stable, repeated
    /// feature p-sets survive. Returns the number of dropped features.
    pub fn retain_feature_confidence_share(&mut self, share: f32) -> usize {
        if self.features.is_empty() {
            return 0;
        }
        let share = if share.is_finite() { share.clamp(0.0, 1.0) } else { 1.0 };
        let keep = ((self.features.len() as f32) * share).floor() as usize;
        let mut order: Vec<usize> = (0..self.features.len()).collect();
        order.sort_by(|&a, &b| {
            self.features[b]
                .confidence
                .total_cmp(&self.features[a].confidence)
                .then_with(|| a.cmp(&b))
        });
        let mut keep_mask = vec![false; self.features.len()];
        for &index in order.iter().take(keep) {
            keep_mask[index] = true;
        }
        let before = self.features.len();
        let old = std::mem::take(&mut self.features);
        self.features = old
            .into_iter()
            .zip(keep_mask)
            .filter_map(|(feature, keep)| keep.then_some(feature))
            .collect();
        for (room_index, region) in self.regions.iter_mut().enumerate() {
            let mut counts = [0usize; 3];
            let mut max_emission = 0.0f32;
            let mut refs: Vec<u16> = Vec::new();
            for (index, feature) in self.features.iter().enumerate() {
                if feature.region as usize != room_index {
                    continue;
                }
                max_emission = max_emission.max(feature.emission.max(0.0));
                let surface_owned = feature.object.as_ref().is_none_or(|object| {
                    !object.observer_attached
                        && object.attachment == ObjectAttachment::Surface
                });
                if surface_owned {
                    counts[(feature.support as usize).min(2)] += 1;
                    refs.push(index.min(u16::MAX as usize) as u16);
                }
            }
            region.features_by_support = counts;
            region.max_feature_emission = max_emission;
            if let Some(support) = region.support.as_mut() {
                support.feature_refs = refs;
            }
        }
        before.saturating_sub(self.features.len())
    }

    /// Gap-safe temporal persistence filter over measured place labels:
    /// within each uninterrupted valid segment, each frame takes the majority
    /// label of its `±radius` valid neighbours (ties keep the current label,
    /// then the smaller id). Refused frames stay unknown and segment
    /// boundaries are never bridged. Returns the number of changed labels.
    pub fn smooth_place_chronology(&mut self, radius: usize) -> usize {
        if radius == 0 || self.chronology.is_empty() {
            return 0;
        }
        let original = self.chronology.clone();
        let mut segments: Vec<Vec<usize>> = Vec::new();
        let mut current: Vec<usize> = Vec::new();
        for (index, &slot) in original.iter().enumerate() {
            if slot == u16::MAX {
                if !current.is_empty() {
                    segments.push(std::mem::take(&mut current));
                }
            } else {
                current.push(index);
            }
        }
        if !current.is_empty() {
            segments.push(current);
        }
        let mut changed = 0usize;
        for segment in segments {
            let labels: Vec<u16> = segment.iter().map(|&i| original[i]).collect();
            for (k, &frame) in segment.iter().enumerate() {
                let lo = k.saturating_sub(radius);
                let hi = (k + radius + 1).min(labels.len());
                let mut best_label = labels[k];
                let mut best_count = 0usize;
                let mut counts: std::collections::BTreeMap<u16, usize> =
                    std::collections::BTreeMap::new();
                for &label in &labels[lo..hi] {
                    *counts.entry(label).or_default() += 1;
                }
                for (&label, &count) in &counts {
                    let better = count > best_count
                        || (count == best_count
                            && label == labels[k]
                            && best_label != labels[k])
                        || (count == best_count && best_label != labels[k] && label < best_label);
                    if better {
                        best_label = label;
                        best_count = count;
                    }
                }
                if self.chronology[frame] != best_label {
                    self.chronology[frame] = best_label;
                    changed += 1;
                }
            }
        }
        changed
    }

    /// Majority-smooth chronology while keeping each region's representative
    /// median frame (and unknown frames) fixed: two consensus passes sharpen
    /// place runs, then the smoothed labels are repaired by deterministic
    /// greedy relabeling until every region's median target remains its
    /// centred frame. Temporal persistence then sharpens transition statistics
    /// without shifting the per-region representative source frame used by
    /// visual identity pairing.
    pub fn smooth_place_chronology_anchored(&mut self, radius: usize) -> usize {
        if radius == 0 || self.chronology.is_empty() {
            return 0;
        }
        let raw = self.chronology.clone();
        let n_regions = self
            .regions
            .len()
            .max(
                raw.iter()
                    .filter(|&&r| r != u16::MAX)
                    .map(|&r| r as usize + 1)
                    .max()
                    .unwrap_or(0),
            );
        if n_regions == 0 {
            return 0;
        }
        let mut targets: Vec<Option<usize>> = vec![None; n_regions];
        for (region, target) in targets.iter_mut().enumerate() {
            let count = raw
                .iter()
                .filter(|&&slot| slot == region as u16)
                .count();
            if count == 0 {
                continue;
            }
            let mut seen = 0usize;
            for (index, &slot) in raw.iter().enumerate() {
                if slot == region as u16 {
                    if seen == count / 2 {
                        *target = Some(index);
                        break;
                    }
                    seen += 1;
                }
            }
        }
        self.smooth_place_chronology(radius);
        self.smooth_place_chronology(radius);
        let mut fixed = vec![false; raw.len()];
        for (region, target) in targets.iter().enumerate() {
            if let Some(frame) = *target {
                self.chronology[frame] = region as u16;
                fixed[frame] = true;
            }
        }
        let penalty = |diff: i32| -> i32 {
            if (0..=1).contains(&diff) {
                0
            } else {
                diff.abs().min((diff - 1).abs())
            }
        };
        let mut balance = vec![0i32; n_regions];
        for (region, target) in targets.iter().enumerate() {
            let Some(median) = *target else {
                continue;
            };
            let before = self.chronology[..median]
                .iter()
                .filter(|&&slot| slot == region as u16)
                .count() as i32;
            let after = self.chronology[median + 1..]
                .iter()
                .filter(|&&slot| slot == region as u16)
                .count() as i32;
            balance[region] = before - after;
        }
        let mut violation: i32 = (0..n_regions)
            .filter(|&region| targets[region].is_some())
            .map(|region| penalty(balance[region]))
            .sum();
        for _ in 0..4096 {
            if violation == 0 {
                break;
            }
            let mut best: Option<(i32, usize, usize)> = None;
            for (index, &slot) in self.chronology.iter().enumerate() {
                if fixed[index] || slot == u16::MAX {
                    continue;
                }
                let current = slot as usize;
                if current >= n_regions || targets[current].is_none() {
                    continue;
                }
                let median_current = targets[current].unwrap_or(index);
                let remove = if index < median_current { -1 } else { 1 };
                for candidate in 0..n_regions {
                    if candidate == current || targets[candidate].is_none() {
                        continue;
                    }
                    let median_candidate = targets[candidate].unwrap_or(index);
                    let add = if index < median_candidate { 1 } else { -1 };
                    let next_violation = violation - penalty(balance[current])
                        - penalty(balance[candidate])
                        + penalty(balance[current] + remove)
                        + penalty(balance[candidate] + add);
                    if next_violation < violation
                        && best.is_none_or(|(best_v, _, _)| next_violation < best_v)
                    {
                        best = Some((next_violation, index, candidate));
                    }
                }
            }
            let Some((next_violation, index, candidate)) = best else {
                break;
            };
            let current = self.chronology[index] as usize;
            if let Some(median) = targets[current] {
                balance[current] += if index < median { -1 } else { 1 };
            }
            if let Some(median) = targets[candidate] {
                balance[candidate] += if index < median { 1 } else { -1 };
            }
            self.chronology[index] = candidate as u16;
            violation = next_violation;
        }
        raw.iter()
            .zip(self.chronology.iter())
            .filter(|(before, after)| before != after)
            .count()
    }

    pub fn digest(&self) -> Result<[u8; 32], String> {
        Ok(Sha256::digest(self.encode()?).into())
    }

    /// Diagnostic projection: the legacy fixed-room section derived from the
    /// same observed regions/materials/features. Production unfolds the world
    /// contract directly; this keeps old diagnostics and gates comparable.
    pub fn project_room_set(&self) -> Result<ObservedRoomSet, String> {
        let materials: Vec<SeedMaterial> = self.materials.iter().map(|m| m.to_seed()).collect();
        let rooms: Vec<SeedRoom> = self
            .regions
            .iter()
            .map(|region| SeedRoom {
                wall: region.materials[0],
                accent: region.materials[1],
                floor: region.materials[2],
                ceiling: region.materials[3],
                weight: region.weight,
                width_scale: region.extent[0],
                depth_scale: region.extent[1],
                height_scale: region.extent[2],
                opening_share: region.aperture,
                neighbors: region.contact,
            })
            .collect();
        let features: Vec<SeedFeature> = self
            .features
            .iter()
            .filter(|feature| feature_is_world_surface(feature))
            .map(|f| f.to_seed())
            .collect();
        let set = ObservedRoomSet {
            materials,
            rooms,
            features,
        };
        set.validate()?;
        Ok(set)
    }

    /// Total neighbour edges counted once (`neighbor > region.id`).
    pub fn neighbor_edges(&self) -> usize {
        self.regions
            .iter()
            .map(|region| {
                region
                    .contact
                    .iter()
                    .filter(|neighbor| {
                        **neighbor != u16::MAX
                            && (**neighbor as usize) < self.regions.len()
                            && **neighbor > region.id
                    })
                    .count()
            })
            .sum()
    }

    /// Compile the one deterministic surface-form table from material p-sets.
    pub fn surface_forms(&self) -> Vec<crate::surface_form::SurfaceForm> {
        crate::surface_form::SurfaceForm::table_from_world(self)
    }

    /// One compiled material row by world material index.
    pub fn surface_form(&self, material: u16) -> Option<crate::surface_form::SurfaceForm> {
        self.materials
            .get(material as usize)
            .map(|pset| crate::surface_form::SurfaceForm::from_observed_material(material, pset))
    }

    /// Compile one observed feature/object/actor row from its owning material.
    /// Preserves measured roughness/form/scale/atlas/mip/provenance; inferred
    /// carriers own no observed page/radiance.
    pub fn feature_surface_form(&self, feature_index: usize) -> Option<crate::surface_form::SurfaceForm> {
        let feature = self.features.get(feature_index)?;
        let material = self.materials.get(feature.material as usize)?;
        Some(crate::surface_form::SurfaceForm::from_observed_feature(
            feature.material,
            feature,
            material,
        ))
    }

    /// One compiled form per observed feature (world objects, free actors,
    /// observer-attached processes) in feature order.
    pub fn feature_surface_forms(&self) -> Vec<crate::surface_form::SurfaceForm> {
        (0..self.features.len())
            .filter_map(|index| self.feature_surface_form(index))
            .collect()
    }

    /// Versioned document of the one compiled material-form table.
    pub fn surface_form_document(&self) -> crate::surface_form::SurfaceFormDocument {
        crate::surface_form::SurfaceFormDocument::from_world(self)
    }

    /// Measured contact-graph metrics (branching, loops, components,
    /// symmetry and chronology coverage). Pure and deterministic.
    pub fn contact_graph_metrics(&self) -> ContactGraphMetrics {
        let n = self.regions.len();
        let mut adjacency: Vec<std::collections::BTreeSet<usize>> =
            vec![std::collections::BTreeSet::new(); n];
        let mut edges = std::collections::BTreeSet::new();
        let mut symmetric_edges = 0usize;
        for contact in &self.contacts {
            let a = contact.a as usize;
            let b = contact.b as usize;
            if a >= n || b >= n || a == b {
                continue;
            }
            let pair = if a < b { (a, b) } else { (b, a) };
            if edges.insert(pair) {
                adjacency[a].insert(b);
                adjacency[b].insert(a);
                let a_slot = self.regions[a].contact.contains(&contact.b);
                let b_slot = self.regions[b].contact.contains(&contact.a);
                if a_slot && b_slot {
                    symmetric_edges += 1;
                }
            }
        }
        let degrees: Vec<usize> = adjacency.iter().map(|set| set.len()).collect();
        let branch_regions = degrees.iter().filter(|degree| **degree > 2).count();
        let leaf_regions = degrees.iter().filter(|degree| **degree == 1).count();
        let isolated_regions = degrees.iter().filter(|degree| **degree == 0).count();
        let max_degree = degrees.iter().copied().max().unwrap_or(0);
        let mut visited = vec![false; n];
        let mut components = 0usize;
        for start in 0..n {
            if visited[start] {
                continue;
            }
            components += 1;
            let mut stack = vec![start];
            visited[start] = true;
            while let Some(node) = stack.pop() {
                for &next in &adjacency[node] {
                    if !visited[next] {
                        visited[next] = true;
                        stack.push(next);
                    }
                }
            }
        }
        let edge_count = edges.len();
        let loops = edge_count.saturating_sub(n) + components;
        let mut valid_pairs = 0usize;
        let mut contact_pairs = 0usize;
        for pair in self.chronology.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            if a == u16::MAX || b == u16::MAX || a == b {
                continue;
            }
            valid_pairs += 1;
            let ai = a as usize;
            let bi = b as usize;
            if ai < n && bi < n && adjacency[ai].contains(&bi) {
                contact_pairs += 1;
            }
        }
        ContactGraphMetrics {
            regions: n,
            edges: edge_count,
            components,
            branch_regions,
            leaf_regions,
            isolated_regions,
            loops,
            max_degree,
            mean_degree: if n > 0 {
                2.0 * edge_count as f32 / n as f32
            } else {
                0.0
            },
            symmetric_edge_fraction: if edge_count > 0 {
                symmetric_edges as f32 / edge_count as f32
            } else {
                0.0
            },
            chronology_contact_coverage: if valid_pairs > 0 {
                contact_pairs as f32 / valid_pairs as f32
            } else {
                0.0
            },
        }
    }
}

/// Contact-graph structure of an observed world record.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct ContactGraphMetrics {
    pub regions: usize,
    pub edges: usize,
    pub components: usize,
    pub branch_regions: usize,
    pub leaf_regions: usize,
    pub isolated_regions: usize,
    /// Independent cycles (`E - V + components` for the undirected graph).
    pub loops: usize,
    pub max_degree: usize,
    pub mean_degree: f32,
    pub symmetric_edge_fraction: f32,
    pub chronology_contact_coverage: f32,
}

/// Offsets and merge evidence from binding an `ObservedWorld` into a seed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObservedWorldBinding {
    pub world_digest: [u8; 32],
    pub material_base: u16,
    pub material_count: usize,
    /// Exact world material index -> seed material index map (including merges).
    pub material_map: Vec<u16>,
    pub room_base: u16,
    pub feature_base: u16,
    pub merge: MaterialMergePolicy,
}

fn albedo_distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    let dr = a[0] - b[0];
    let dg = a[1] - b[1];
    let db = a[2] - b[2];
    dr * dr + dg * dg + db * db
}

/// Bind the observed-world contract onto an enfolded seed with one provenance
/// law and an explicit material-budget merge policy (support-ranked retain,
/// nearest-albedo/form merge for the rest; never a silent tail truncation).
pub fn append_observed_world(
    seed: &mut ImplicateSeed,
    world: &ObservedWorld,
) -> Result<ObservedWorldBinding, String> {
    world.validate()?;
    let digest = world.digest()?;
    let base = seed.materials.len();
    if world.regions.len() + seed.rooms.len() > MAX_SEED_ROOMS {
        return Err(format!(
            "observed world rooms {} + seed rooms {} exceed {MAX_SEED_ROOMS}",
            world.regions.len(),
            seed.rooms.len()
        ));
    }
    if world.features.len() + seed.features.len() > MAX_SEED_FEATURES {
        return Err(format!(
            "observed world features {} + seed features {} exceed {MAX_SEED_FEATURES}",
            world.features.len(),
            seed.features.len()
        ));
    }
    let free = MAX_SEED_MATERIALS.saturating_sub(base);
    let requested = world.materials.len();
    let retained_count = requested.min(free);
    // Support-ranked retain: strongest p-sets keep their own slot.
    let mut ranked: Vec<usize> = (0..requested).collect();
    ranked.sort_by(|&a, &b| {
        world.materials[b]
            .support_count
            .cmp(&world.materials[a].support_count)
            .then_with(|| {
                world.materials[b]
                    .weight
                    .total_cmp(&world.materials[a].weight)
            })
            .then_with(|| a.cmp(&b))
    });
    let mut retained = vec![false; requested];
    for &index in ranked.iter().take(retained_count) {
        retained[index] = true;
    }
    // Append retained materials in original world order so room roles keep
    // their relative indices; build the world -> seed index map.
    let mut map = vec![0u16; requested];
    let mut retained_seed_indices: Vec<(u16, u32, [f32; 3])> = (0..base)
        .map(|index| {
            let m = seed.materials[index];
            (index as u16, m.form, m.albedo)
        })
        .collect();
    let mut merged = 0u32;
    for (index, material) in world.materials.iter().enumerate() {
        if retained[index] {
            let seed_index = seed.materials.len() as u16;
            let mut m = material.to_seed();
            m.weight = material.weight;
            seed.push_material(m)?;
            map[index] = seed_index;
            retained_seed_indices.push((seed_index, material.form, material.albedo));
        }
    }
    for (index, material) in world.materials.iter().enumerate() {
        if retained[index] {
            continue;
        }
        // Nearest albedo with a small same-form preference; deterministic tie
        // by lowest seed material index.
        let mut best: Option<(f32, u16)> = None;
        for &(seed_index, form, albedo) in &retained_seed_indices {
            let penalty = if form == material.form { 0.0 } else { 0.0025 };
            let score = albedo_distance(material.albedo, albedo) + penalty;
            if best.is_none_or(|(best_score, best_index)| {
                score < best_score - 1.0e-9
                    || ((score - best_score).abs() <= 1.0e-9 && seed_index < best_index)
            }) {
                best = Some((score, seed_index));
            }
        }
        let Some((_, target)) = best else {
            return Err("observed world material merge has no retained target".into());
        };
        map[index] = target;
        merged += 1;
    }
    let policy = MaterialMergePolicy {
        budget: MAX_SEED_MATERIALS,
        requested,
        retained: retained_count,
        merged,
        strategy: "support-ranked retain, nearest-albedo+form merge (deterministic)".into(),
    };
    let room_base = seed.rooms.len() as u16;
    for region in &world.regions {
        seed.rooms.push(SeedRoom {
            wall: map[region.materials[0] as usize],
            accent: map[region.materials[1] as usize],
            floor: map[region.materials[2] as usize],
            ceiling: map[region.materials[3] as usize],
            weight: region.weight,
            width_scale: region.extent[0],
            depth_scale: region.extent[1],
            height_scale: region.extent[2],
            opening_share: region.aperture,
            neighbors: region.contact.map(|neighbor| {
                if neighbor == u16::MAX {
                    u16::MAX
                } else {
                    room_base + neighbor
                }
            }),
        });
    }
    let feature_base = seed.features.len() as u16;
    for feature in world
        .features
        .iter()
        .filter(|feature| feature_is_world_surface(feature))
    {
        seed.features.push(SeedFeature {
            room: room_base + feature.region,
            support: feature.support,
            material: map[feature.material as usize],
            anchor: feature.anchor,
            half_extent: feature.half_extent,
            emission: feature.emission,
            weight: feature.weight,
            provenance: feature.provenance,
        });
    }
    seed.validate()?;
    Ok(ObservedWorldBinding {
        world_digest: digest,
        material_base: base as u16,
        material_count: retained_count,
        material_map: map,
        room_base,
        feature_base,
        merge: policy,
    })
}

/// Recover the deterministic world -> seed material map for a seed that was
/// already bound to `world`: the appended rooms/features are the tail of the
/// seed arrays (base rooms/features preserved before them). Remaining world
/// materials map to the nearest existing seed material by albedo+form.
pub fn bound_material_map(seed: &ImplicateSeed, world: &ObservedWorld) -> Result<Vec<u16>, String> {
    if seed.materials.is_empty() || world.materials.is_empty() {
        return Err("cannot map materials for an empty seed or world".into());
    }
    let mut map = vec![u16::MAX; world.materials.len()];
    let mut assigned = vec![false; world.materials.len()];
    if seed.rooms.len() >= world.regions.len() {
        let room_base = seed.rooms.len() - world.regions.len();
        for (index, region) in world.regions.iter().enumerate() {
            let room = &seed.rooms[room_base + index];
            for (world_material, seed_material) in
                region
                    .materials
                    .iter()
                    .zip([room.wall, room.accent, room.floor, room.ceiling])
            {
                let slot = *world_material as usize;
                if slot < map.len() {
                    map[slot] = seed_material;
                    assigned[slot] = true;
                }
            }
            if let Some(support) = &region.support {
                for (support_index, world_material) in support.support_materials.iter().enumerate()
                {
                    let slot = *world_material as usize;
                    if slot < map.len() && !assigned[slot] {
                        let role = match support_index {
                            0 => room.floor,
                            1 => room.wall,
                            _ => room.ceiling,
                        };
                        map[slot] = role;
                        assigned[slot] = true;
                    }
                }
            }
        }
    }
    let surface_features: Vec<&ObservedFeature> = world
        .features
        .iter()
        .filter(|feature| feature_is_world_surface(feature))
        .collect();
    if seed.features.len() >= surface_features.len() {
        let feature_base = seed.features.len() - surface_features.len();
        for (index, feature) in surface_features.iter().enumerate() {
            let slot = feature.material as usize;
            if slot < map.len() && !assigned[slot] {
                map[slot] = seed.features[feature_base + index].material;
                assigned[slot] = true;
            }
        }
    }
    for (index, material) in world.materials.iter().enumerate() {
        if assigned[index] {
            continue;
        }
        let mut best: Option<(f32, u16)> = None;
        for (seed_index, seed_material) in seed.materials.iter().enumerate() {
            let penalty = if seed_material.form == material.form {
                0.0
            } else {
                0.0025
            };
            let score = albedo_distance(material.albedo, seed_material.albedo) + penalty;
            if best.is_none_or(|(best_score, best_index)| {
                score < best_score - 1.0e-9
                    || ((score - best_score).abs() <= 1.0e-9 && (seed_index as u16) < best_index)
            }) {
                best = Some((score, seed_index as u16));
            }
        }
        let Some((_, seed_index)) = best else {
            return Err("bound material map has no target material".into());
        };
        map[index] = seed_index;
        assigned[index] = true;
    }
    if map.iter().any(|index| *index == u16::MAX) {
        return Err("bound material map is incomplete".into());
    }
    Ok(map)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::implicate::{ImplicateSeed, SeedBounds};

    fn world() -> ObservedWorld {
        let material = |form: u32, support: u32| ObservedMaterial {
            albedo: [0.2 + 0.05 * (support % 8) as f32, 0.3, 0.4],
            roughness: 0.7,
            form,
            weight: 0.5,
            support_count: support,
            merged_from: 0,
            appearance: Some(MaterialAppearance {
                metallic: 0.0,
                emission: 0.0,
                spatial_form: SpatialFormStats {
                    roughness: 0.7,
                    ..SpatialFormStats::default()
                },
                coverage: 1.0,
                confidence: 0.75,
                provenance: observed_evidence_provenance(),
                appearance: AppearanceRecord::observed_reflectance(1.0, 0),
                prior_spatial_form: None,
                order: Default::default(),
            }),
        };
        let support = || {
            Some(RegionSupport {
                support_space: SupportSpace::Planar,
                surface_patches: Vec::new(),
                support_materials: [2, 0, 3],
                feature_refs: Vec::new(),
                floor_level: None,
                ceiling_level: None,
                sky_openness: 0.1,
                portal: None,
                plane_family: [0.0, 0.0, 1.0],
                provenance: observed_evidence_provenance(),
            })
        };
        let object = || {
            Some(ObjectDetail {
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
            })
        };
        let relation = || {
            Some(ContactRelation {
                portal: None,
                dihedral: None,
                level_delta: None,
                motor: None,
                confidence: 0.75,
                provenance: observed_evidence_provenance(),
            })
        };
        ObservedWorld {
            schema: OBSERVED_WORLD_SCHEMA.into(),
            frame_count: 4,
            valid_frames: 3,
            unknown_frames: 1,
            unknown_fraction: 0.25,
            dropped_frames: [0, 0, 1, 0],
            chronology: vec![0, 0, u16::MAX, 1],
            regions: vec![
                ObservedRegion {
                    id: 0,
                    materials: [0, 1, 2, 3],
                    forms: [9, 9, 0, 0],
                    wall_form: 9,
                    weight: 0.667,
                    support_count: 2,
                    confidence: 0.8,
                    extent: [1.0, 1.1, 0.9],
                    aspect: 0.91,
                    openness: 0.2,
                    ceiling_openness: 0.1,
                    aperture: 0.15,
                    portal_width: 0.1,
                    light: [0.4, 0.2],
                    features_by_support: [0, 1, 0],
                    max_feature_emission: 0.1,
                    contact: [1, u16::MAX, u16::MAX, u16::MAX],
                    contact_weights: [1.0, 0.0, 0.0, 0.0],
                    support: support(),
                },
                ObservedRegion {
                    id: 1,
                    materials: [4, 5, 2, 3],
                    forms: [1, 1, 0, 0],
                    wall_form: 1,
                    weight: 0.333,
                    support_count: 1,
                    confidence: 0.4,
                    extent: [0.9, 1.0, 1.1],
                    aspect: 0.9,
                    openness: 0.4,
                    ceiling_openness: 0.0,
                    aperture: 0.3,
                    portal_width: 0.25,
                    light: [0.3, 0.15],
                    features_by_support: [0, 0, 0],
                    max_feature_emission: 0.0,
                    contact: [0, u16::MAX, u16::MAX, u16::MAX],
                    contact_weights: [1.0, 0.0, 0.0, 0.0],
                    support: support(),
                },
            ],
            materials: vec![
                material(9, 10),
                material(9, 2),
                material(0, 12),
                material(0, 10),
                material(1, 5),
                material(1, 1),
            ],
            features: vec![ObservedFeature {
                region: 0,
                support: 1,
                material: 1,
                anchor: [0.0, 0.5],
                half_extent: [0.05, 0.05],
                emission: 0.1,
                weight: 0.05,
                support_count: 120,
                confidence: 0.05,
                provenance: observed_evidence_provenance(),
                object: object(),
                track: None,
            }],
            contacts: vec![ObservedContact {
                a: 0,
                b: 1,
                transitions: 3,
                weight: 0.75,
                relation: relation(),
            }],
            merge_policy: MaterialMergePolicy {
                budget: MAX_SEED_MATERIALS,
                requested: 6,
                retained: 6,
                merged: 0,
                strategy: "support-ranked retain, nearest-albedo+form merge (deterministic)".into(),
            },
            provenance: Origin::Observed,
            residual: None,
        }
    }

    #[test]
    fn legacy_v1_record_decodes_with_v2_details_absent_and_roundtrips() {
        let mut legacy = world();
        legacy.schema = OBSERVED_WORLD_LEGACY_SCHEMA.into();
        for material in &mut legacy.materials {
            material.appearance = None;
        }
        for region in &mut legacy.regions {
            region.support = None;
        }
        for feature in &mut legacy.features {
            feature.object = None;
        }
        for contact in &mut legacy.contacts {
            contact.relation = None;
        }
        legacy.validate().unwrap();
        let bytes = legacy.encode().unwrap();
        let text = String::from_utf8_lossy(&bytes);
        for key in [
            "\"appearance\":",
            "\"surface_patches\":",
            "\"object\":",
            "\"relation\":",
            "\"residual\":",
            "\"prior_spatial_form\":",
            "\"track\":",
            "\"process_tracks\":",
        ] {
            if let Some(pos) = text.find(key) {
                panic!(
                    "legacy encode contains {key}: {}",
                    &text[pos.saturating_sub(80)..(pos + 80).min(text.len())]
                );
            }
        }
        let decoded = ObservedWorld::decode(&bytes).unwrap();
        assert_eq!(decoded, legacy);
        assert_eq!(decoded.encode().unwrap(), bytes);
    }

    #[test]
    fn contact_graph_metrics_report_branches_loops_and_chronology_coverage() {
        let mut world = world();
        let base_region = world.regions[0].clone();
        world.regions = (0..4)
            .map(|index| {
                let mut region = base_region.clone();
                region.id = index as u16;
                region.contact = [u16::MAX; 4];
                region
            })
            .collect();
        world.contacts = vec![
            ObservedContact {
                a: 0,
                b: 1,
                transitions: 1,
                weight: 0.25,
                relation: None,
            },
            ObservedContact {
                a: 1,
                b: 2,
                transitions: 1,
                weight: 0.25,
                relation: None,
            },
            ObservedContact {
                a: 2,
                b: 0,
                transitions: 1,
                weight: 0.25,
                relation: None,
            },
            ObservedContact {
                a: 2,
                b: 3,
                transitions: 1,
                weight: 0.25,
                relation: None,
            },
        ];
        world.chronology = vec![0, 1, 2, 3, 0, u16::MAX, 3, 2];
        let metrics = world.contact_graph_metrics();
        assert_eq!(metrics.regions, 4);
        assert_eq!(metrics.edges, 4);
        assert_eq!(metrics.components, 1);
        assert_eq!(metrics.loops, 1);
        assert_eq!(metrics.branch_regions, 1);
        assert_eq!(metrics.leaf_regions, 1);
        assert_eq!(metrics.isolated_regions, 0);
        assert_eq!(metrics.max_degree, 3);
        assert!((metrics.chronology_contact_coverage - 0.8).abs() < 1.0e-6);
    }

    #[test]
    fn reconcile_feature_chronology_drops_unobserved_region_features() {
        let mut w = world();
        let mut second = w.features[0].clone();
        second.region = 1;
        second.support = 0;
        second.emission = 0.2;
        w.features.push(second);
        w.chronology = vec![0, 0, u16::MAX, u16::MAX];
        w.regions[0].features_by_support = [0, 1, 0];
        w.regions[1].features_by_support = [1, 0, 0];
        let dropped = w.reconcile_feature_chronology();
        assert_eq!(dropped, 1, "only region-0 feature survives");
        assert_eq!(w.regions[0].features_by_support, [0, 1, 0]);
        assert_eq!(w.regions[0].max_feature_emission, 0.1);
        assert_eq!(w.regions[1].features_by_support, [0, 0, 0]);
        assert_eq!(w.regions[1].max_feature_emission, 0.0);
        assert_eq!(w.features.len(), 1);
        assert_eq!(w.features[0].region, 0);
    }

    #[test]
    fn encode_replaces_absent_contact_sentinels_with_self_and_decode_restores() {
        let mut w = world();
        w.regions[0].contact = [1, u16::MAX, u16::MAX, u16::MAX];
        w.regions[0].contact_weights = [1.0, 0.0, 0.0, 0.0];
        w.regions[1].contact = [0, u16::MAX, u16::MAX, u16::MAX];
        w.regions[1].contact_weights = [1.0, 0.0, 0.0, 0.0];
        let wire = w.encode().expect("encode");
        let raw: serde_json::Value = serde_json::from_slice(&wire).expect("json");
        let contacts = raw["regions"][0]["contact"].as_array().expect("contact slots");
        assert_eq!(contacts[0].as_u64(), Some(1));
        assert!(contacts[1..].iter().all(|v| v.as_u64() == Some(0)));
        assert!(contacts.iter().all(|v| v.as_u64() != Some(u16::MAX as u64)));
        let back = ObservedWorld::decode(&wire).expect("decode");
        assert_eq!(back.regions[0].contact, [1, u16::MAX, u16::MAX, u16::MAX]);
        back.validate().expect("canonical world validates");
    }

    #[test]
    fn retain_feature_confidence_share_keeps_stable_tracks_and_resyncs_refs() {
        let mut w = world();
        let mut low = w.features[0].clone();
        low.support = 0;
        low.confidence = 0.05;
        low.provenance = observed_evidence_provenance();
        let mut high = w.features[0].clone();
        high.support = 2;
        high.confidence = 0.9;
        w.features = vec![low, high];
        let dropped = w.retain_feature_confidence_share(0.5);
        assert_eq!(dropped, 1);
        assert_eq!(w.features.len(), 1);
        assert_eq!(w.features[0].support, 2);
        assert!((w.features[0].confidence - 0.9).abs() < 1.0e-6);
        assert_eq!(w.regions[0].features_by_support, [0, 0, 1]);
        assert_eq!(w.regions[0].support.as_ref().unwrap().feature_refs, vec![0]);
        w.validate().expect("pruned world validates");
    }

    #[test]
    fn smooth_place_chronology_keeps_segments_and_ties() {
        let mut w = world();
        w.chronology = vec![0, 0, 1, 1, 1, 2, u16::MAX, 0, 1];
        let changed = w.smooth_place_chronology(2);
        assert!(changed > 0);
        assert_eq!(w.chronology[6], u16::MAX);
        assert_eq!(w.chronology[7], 0);
        assert_eq!(w.chronology[8], 1);
        assert_eq!(w.chronology[5], 1, "window majority turns the trailing outlier");
        w.validate().unwrap_or(());
    }

    #[test]
    fn anchored_chronology_smoothing_preserves_region_medians_and_unknowns() {
        let mut w = world();
        w.chronology = vec![0, 0, 1, 1, 1, 0, 1, 1, 1, 0, 0, u16::MAX, 1, 0];
        let frames_before = {
            let mut lists: std::collections::BTreeMap<u16, Vec<usize>> =
                std::collections::BTreeMap::new();
            for (index, &slot) in w.chronology.iter().enumerate() {
                if slot != u16::MAX {
                    lists.entry(slot).or_default().push(index);
                }
            }
            lists
        };
        let medians_before: std::collections::BTreeMap<u16, usize> = frames_before
            .iter()
            .map(|(&region, list)| (region, list[list.len() / 2]))
            .collect();
        w.smooth_place_chronology_anchored(2);
        assert_eq!(w.chronology[11], u16::MAX);
        let mut frames_after: std::collections::BTreeMap<u16, Vec<usize>> =
            std::collections::BTreeMap::new();
        for (index, &slot) in w.chronology.iter().enumerate() {
            if slot != u16::MAX {
                frames_after.entry(slot).or_default().push(index);
            }
        }
        for (region, expected) in medians_before {
            let list = frames_after.get(&region).expect("region survives");
            assert_eq!(list[list.len() / 2], expected);
        }
    }

    #[test]
    fn v2_requires_region_material_object_and_contact_detail() {
        let mut without_support = world();
        without_support.regions[0].support = None;
        assert!(
            without_support
                .validate()
                .unwrap_err()
                .contains("region is missing support")
        );
        let mut without_appearance = world();
        without_appearance.materials[0].appearance = None;
        assert!(
            without_appearance
                .validate()
                .unwrap_err()
                .contains("material is missing appearance")
        );
        let mut without_object = world();
        without_object.features[0].object = None;
        assert!(
            without_object
                .validate()
                .unwrap_err()
                .contains("feature is missing object")
        );
        let mut without_relation = world();
        without_relation.contacts[0].relation = None;
        assert!(
            without_relation
                .validate()
                .unwrap_err()
                .contains("contact is missing relation")
        );
    }

    #[test]
    fn contract_round_trips_and_projects_legacy_rooms() {
        let world = world();
        world.validate().unwrap();
        let bytes = world.encode().unwrap();
        let decoded = ObservedWorld::decode(&bytes).unwrap();
        assert_eq!(decoded, world);
        let rooms = world.project_room_set().unwrap();
        assert_eq!(rooms.rooms.len(), 2);
        assert_eq!(rooms.rooms[0].neighbors[0], 1);
        assert_eq!(rooms.features[0].material, 1);
        // Refusal accounting is explicit.
        assert_eq!(world.unknown_frames, 1);
        assert_eq!(world.chronology[2], u16::MAX);
    }

    #[test]
    fn binding_merges_over_budget_materials_explicitly_and_preserves_roles() {
        let mut seed = ImplicateSeed::new(
            0.25,
            SeedBounds::new([-2.0; 3], [2.0; 3]).unwrap(),
            1,
            [3u8; 32],
        )
        .unwrap();
        // Fill seed material budget so only three world materials fit.
        for index in 0..(MAX_SEED_MATERIALS - 3) {
            seed.push_material(SeedMaterial {
                albedo: [0.5, 0.5, 0.5],
                roughness: 0.5,
                form: 0,
                weight: 0.01,
            })
            .unwrap();
            let _ = index;
        }
        let world = world();
        world.validate().unwrap();
        let binding = append_observed_world(&mut seed, &world).unwrap();
        assert_eq!(seed.materials.len(), MAX_SEED_MATERIALS);
        assert_eq!(binding.merge.requested, 6);
        assert_eq!(binding.merge.retained, 3);
        assert_eq!(binding.merge.merged, 3);
        let rooms = world.project_room_set().unwrap();
        assert_eq!(seed.rooms.len(), 2);
        assert_eq!(seed.features.len(), 1);
        assert!(seed.rooms.iter().all(|room| {
            (room.wall as usize) < seed.materials.len()
                && (room.accent as usize) < seed.materials.len()
                && (room.floor as usize) < seed.materials.len()
                && (room.ceiling as usize) < seed.materials.len()
        }));
        for room in &rooms.rooms {
            for index in [room.wall, room.accent, room.floor, room.ceiling] {
                assert!((index as usize) < world.materials.len());
            }
        }
        // Explicitly label form consistency: retained wall p-set maps to a
        // material with the same form.
        let wall_form = seed.materials[seed.rooms[0].wall as usize].form;
        assert_eq!(wall_form, 9);
        assert_eq!(binding.material_map.len(), world.materials.len());
        let recovered = bound_material_map(&seed, &world).unwrap();
        assert_eq!(recovered, binding.material_map);
        let biome = crate::implicate::SeedBiome::from_observed_world(
            &seed,
            &world,
            &binding.material_map,
            [9u8; 32],
        )
        .unwrap();
        assert_eq!(biome.regions.len(), world.regions.len());
        assert_eq!(biome.objects.len(), world.features.len());
        let detail = biome.regions[0].detail.unwrap();
        assert_eq!(detail.forms[0], 9);
        assert!((detail.openness - world.regions[0].openness).abs() < 1e-6);
        assert!((detail.measured_light[0] - world.regions[0].light[0]).abs() < 1e-6);
        assert_eq!(detail.support_materials.len(), 3);
        let support = world.regions[0].support.as_ref().expect("metric support");
        for slot in 0..3 {
            let expected = world.materials[support.support_materials[slot] as usize]
                .appearance
                .as_ref()
                .map(|appearance| appearance.spatial_form);
            assert_eq!(detail.support_spatial[slot], expected);
        }
        assert!(biome.contacts[0].detail.is_some());
        assert_eq!(biome.world_merge.is_some(), true);
        seed.biome = Some(biome.clone());
        let encoded = seed.encode().unwrap();
        let decoded = ImplicateSeed::decode(&encoded).unwrap();
        assert_eq!(decoded.biome, Some(biome));
        let forms = world.surface_forms();
        assert_eq!(forms.len(), world.materials.len());
        assert!(forms.iter().all(|form| form.validate().is_ok()));
        assert_eq!(forms[0].form, 9);
        assert!(forms.iter().any(|form| form.coverage > 0.0));
    }

    #[test]
    fn observer_and_free_processes_never_enter_surface_projection_or_seed() {
        use crate::provenance::ProducerRelation;
        let mut world = world();
        let mut observer = world.features[0].clone();
        observer.anchor = [0.25, 0.4];
        observer.object = Some(ObjectDetail {
            anchor_world: None,
            orientation: Some([1.0, 0.0, 0.0]),
            extent_world: None,
            depth: None,
            relief: Some(0.3),
            attachment: ObjectAttachment::CameraViewport,
            temporal: TemporalMode::ObserverAttached,
            lifetime_s: Some([0.0, 3.0]),
            cadence_hz: None,
            observer_attached: true,
            silhouette: None,
        });
        observer.provenance =
            ProvenanceRecord::new(Origin::Observed, ProducerRelation::ObserverViewport, 0);
        let mut actor = world.features[0].clone();
        actor.anchor = [-0.25, 0.5];
        actor.object = Some(ObjectDetail {
            anchor_world: None,
            orientation: Some([0.0, 1.0, 0.0]),
            extent_world: None,
            depth: None,
            relief: Some(0.4),
            attachment: ObjectAttachment::Free,
            temporal: TemporalMode::Moving,
            lifetime_s: Some([0.0, 5.0]),
            cadence_hz: None,
            observer_attached: false,
            silhouette: None,
        });
        world.features.push(observer);
        world.features.push(actor);
        world.validate().unwrap();
        let projected = world.project_room_set().unwrap();
        assert_eq!(projected.features.len(), 1);
        let mut seed = ImplicateSeed::new(
            0.25,
            SeedBounds::new([-2.0; 3], [2.0; 3]).unwrap(),
            1,
            [3u8; 32],
        )
        .unwrap();
        let binding = append_observed_world(&mut seed, &world).unwrap();
        assert_eq!(seed.features.len(), 1);
        assert_eq!(
            bound_material_map(&seed, &world).unwrap(),
            binding.material_map
        );
        let biome = crate::implicate::SeedBiome::from_observed_world(
            &seed,
            &world,
            &binding.material_map,
            [9u8; 32],
        )
        .unwrap();
        assert_eq!(biome.objects.len(), 2);
        assert!(biome.objects.iter().all(|object| !object.observer_attached));

        let clock = crate::process::ProcessClock::at_zero(30.0).unwrap();
        let processes = crate::process::ProcessSet::from_observed_world(&world, clock).unwrap();
        assert_eq!(processes.processes.len(), 3);
        assert_eq!(processes.world_geometry_count(), 1);
        assert_eq!(processes.observer_attached_count(), 1);
        assert!(processes.processes.iter().all(|record| record.validate().is_ok()));
        assert!(!processes.processes[1].is_world_geometry());
        assert!(!processes.processes[2].is_world_geometry());
    }

    #[test]
    fn record_budgets_refuse_overflow_and_append_is_atomic() {
        let mut over_regions = world();
        let base_region = over_regions.regions[0].clone();
        over_regions.regions = (0..=MAX_OBSERVED_WORLD_REGIONS)
            .map(|index| {
                let mut region = base_region.clone();
                region.id = index as u16;
                region.contact = [u16::MAX; 4];
                region.contact_weights = [0.0; 4];
                region
            })
            .collect();
        over_regions.contacts.clear();
        over_regions.chronology = vec![0; over_regions.frame_count];
        over_regions.valid_frames = over_regions.frame_count;
        over_regions.unknown_frames = 0;
        over_regions.dropped_frames = [0; 4];
        over_regions.unknown_fraction = 0.0;
        let error = over_regions.validate().unwrap_err();
        assert!(error.contains("bounds"), "{error}");

        let mut over_features = world();
        let feature = over_features.features[0].clone();
        over_features.features = vec![feature; MAX_OBSERVED_WORLD_FEATURES + 1];
        let error = over_features.validate().unwrap_err();
        assert!(error.contains("bounds"), "{error}");

        let mut over_materials = world();
        let material = over_materials.materials[0].clone();
        over_materials.materials = vec![material; MAX_SEED_MATERIALS + 1];
        let error = over_materials.validate().unwrap_err();
        assert!(error.contains("bounds"), "{error}");

        let world = world();
        let base_seed = || {
            let mut seed = ImplicateSeed::new(
                0.25,
                SeedBounds::new([-2.0; 3], [2.0; 3]).unwrap(),
                1,
                [3u8; 32],
            )
            .unwrap();
            seed.push_material(SeedMaterial {
                albedo: [0.5, 0.5, 0.5],
                roughness: 0.5,
                form: 0,
                weight: 1.0,
            })
            .unwrap();
            seed
        };

        // Room budget overflow refuses before mutating the seed.
        let mut seed = base_seed();
        seed.rooms = vec![
            SeedRoom {
                wall: 0,
                accent: 0,
                floor: 0,
                ceiling: 0,
                weight: 1.0,
                width_scale: 1.0,
                depth_scale: 1.0,
                height_scale: 1.0,
                opening_share: 0.0,
                neighbors: [u16::MAX; 4],
            };
            MAX_SEED_ROOMS
        ];
        seed.validate().unwrap();
        let before = seed.clone();
        let error = append_observed_world(&mut seed, &world).unwrap_err();
        assert!(error.contains("rooms"), "{error}");
        assert_eq!(seed, before);

        // Feature budget overflow refuses before mutating the seed.
        let mut seed = base_seed();
        seed.features = vec![
            SeedFeature {
                room: 0,
                support: 1,
                material: 0,
                anchor: [0.0, 0.5],
                half_extent: [0.1, 0.1],
                emission: 0.0,
                weight: 0.5,
                provenance: observed_evidence_provenance(),
            };
            MAX_SEED_FEATURES
        ];
        let before = seed.clone();
        let error = append_observed_world(&mut seed, &world).unwrap_err();
        assert!(error.contains("features"), "{error}");
        assert_eq!(seed, before);
    }

    #[test]
    fn unknown_frames_and_truncated_or_malformed_decode_are_refused() {
        let mut refused = world();
        refused.valid_frames = 0;
        refused.unknown_frames = refused.frame_count;
        refused.dropped_frames = [1, 1, 1, 1];
        refused.chronology = vec![u16::MAX; refused.frame_count];
        refused.unknown_fraction = 1.0;
        refused.validate().unwrap();
        let bytes = refused.encode().unwrap();
        let decoded = ObservedWorld::decode(&bytes).unwrap();
        assert_eq!(decoded, refused);
        assert!(decoded.chronology.iter().all(|slot| *slot == u16::MAX));
        assert_eq!(decoded.project_room_set().unwrap().features.len(), 1);

        let mut bad_sum = world();
        bad_sum.dropped_frames = [0, 0, 0, 0];
        assert!(bad_sum.validate().is_err());
        let mut bad_region = world();
        bad_region.chronology[0] = 99;
        assert!(bad_region.validate().is_err());
        let mut bad_counts = world();
        bad_counts.unknown_frames += 1;
        bad_counts.dropped_frames[2] += 1;
        assert!(bad_counts.validate().is_err());
        let mut bad_schema = world();
        bad_schema.schema = "rheo-observed-world/9".into();
        assert!(bad_schema.validate().is_err());
        assert!(bad_schema.encode().is_err());

        let bytes = world().encode().unwrap();
        for cut in [0, 1, bytes.len() / 2, bytes.len() - 1] {
            assert!(ObservedWorld::decode(&bytes[..cut]).is_err());
        }
        assert!(ObservedWorld::decode(b"not json").is_err());
        assert!(ObservedWorld::decode(b"{}").is_err());

        let mut legacy = world();
        legacy.schema = OBSERVED_WORLD_LEGACY_SCHEMA.into();
        for material in &mut legacy.materials {
            material.appearance = None;
        }
        for region in &mut legacy.regions {
            region.support = None;
        }
        for feature in &mut legacy.features {
            feature.object = None;
        }
        for contact in &mut legacy.contacts {
            contact.relation = None;
        }
        let bytes = legacy.encode().unwrap();
        assert!(ObservedWorld::decode(&bytes[..bytes.len() - 1]).is_err());
        assert_eq!(ObservedWorld::decode(&bytes).unwrap(), legacy);
    }

    #[test]
    fn biome_projection_refuses_mismatched_or_out_of_range_material_maps() {
        let world = world();
        let mut seed = ImplicateSeed::new(
            0.25,
            SeedBounds::new([-2.0; 3], [2.0; 3]).unwrap(),
            1,
            [3u8; 32],
        )
        .unwrap();
        seed.push_material(SeedMaterial {
            albedo: [0.5, 0.5, 0.5],
            roughness: 0.5,
            form: 0,
            weight: 1.0,
        })
        .unwrap();
        let error = crate::implicate::SeedBiome::from_observed_world(
            &seed,
            &world,
            &[0u16],
            [9u8; 32],
        )
        .unwrap_err();
        assert!(error.contains("length"), "{error}");
        let error = crate::implicate::SeedBiome::from_observed_world(
            &seed,
            &world,
            &vec![999u16; world.materials.len()],
            [9u8; 32],
        )
        .unwrap_err();
        assert!(error.contains("unknown seed material"), "{error}");
    }

    #[test]
    fn object_detail_missing_metric_evidence_is_accepted_and_invalid_depth_refused() {
        let world = world();
        let mut feature = world.features[0].clone();
        feature.object = Some(ObjectDetail::default());
        feature
            .validate(world.regions.len(), world.materials.len())
            .unwrap();
        assert!(feature_is_world_surface(&feature));
        let zero = ObjectDetail {
            anchor_world: Some([0.0; 3]),
            extent_world: Some([0.0; 3]),
            depth: Some(0.0),
            ..ObjectDetail::default()
        };
        zero.validate().unwrap();
        for bad in [
            ObjectDetail {
                depth: Some(-1.0),
                ..ObjectDetail::default()
            },
            ObjectDetail {
                depth: Some(f32::NAN),
                ..ObjectDetail::default()
            },
            ObjectDetail {
                orientation: Some([f32::INFINITY, 0.0, 0.0]),
                ..ObjectDetail::default()
            },
            ObjectDetail {
                extent_world: Some([0.1, -0.1, 0.1]),
                ..ObjectDetail::default()
            },
            ObjectDetail {
                lifetime_s: Some([2.0, 1.0]),
                ..ObjectDetail::default()
            },
            ObjectDetail {
                cadence_hz: Some(-1.0),
                ..ObjectDetail::default()
            },
        ] {
            assert!(bad.validate().is_err());
            let mut candidate = world.features[0].clone();
            candidate.object = Some(bad);
            assert!(
                candidate
                    .validate(world.regions.len(), world.materials.len())
                    .is_err()
            );
        }
        let mut legacy_feature = world.features[0].clone();
        legacy_feature.object = None;
        legacy_feature
            .validate(world.regions.len(), world.materials.len())
            .unwrap();
    }

    fn sample_track(provenance: ProvenanceRecord, frame_base: usize) -> ProcessTrack {
        let sample = |frame: usize, shift: f32| TrackSample {
            frame: frame_base + frame,
            bbox: [0.2 + shift, 0.2, 0.4 + shift, 0.5],
            anchor: [0.1 + shift, 0.5],
            scale: [0.05, 0.08],
            silhouette_fill: 0.8,
            area_share: 0.03,
        };
        ProcessTrack {
            samples: vec![sample(0, 0.0), sample(1, 0.02), sample(2, 0.04)],
            trajectory: TrackTrajectory {
                samples: 3,
                start_frame: frame_base,
                end_frame: frame_base + 2,
                start_anchor: [0.1, 0.5],
                end_anchor: [0.14, 0.5],
                path_length: 0.08,
                endpoint_displacement: 0.04,
                mean_scale: [0.05, 0.08],
                min_scale: [0.05, 0.08],
                max_scale: [0.05, 0.08],
                mean_area_share: 0.03,
                mean_silhouette_fill: 0.8,
            },
            iou_confidence: 0.85,
            events: vec![
                TrackEvent {
                    kind: TrackEventKind::Appearance,
                    frame: frame_base,
                    lifetime_s: Some([frame_base as f32, (frame_base + 2) as f32]),
                    related_anchor: None,
                    confidence: 0.8,
                    provenance,
                },
                TrackEvent {
                    kind: TrackEventKind::Disappearance,
                    frame: frame_base + 2,
                    lifetime_s: Some([frame_base as f32, (frame_base + 2) as f32]),
                    related_anchor: None,
                    confidence: 0.8,
                    provenance,
                },
            ],
        }
    }

    #[test]
    fn actor_process_tracks_carry_through_biome_and_process_without_seed_leak() {
        use crate::provenance::ProducerRelation;
        let mut world = world();
        assert!(world.features[0].track.is_none());
        let mut observer = world.features[0].clone();
        observer.anchor = [0.25, 0.4];
        observer.object = Some(ObjectDetail {
            anchor_world: None,
            orientation: Some([1.0, 0.0, 0.0]),
            extent_world: None,
            depth: None,
            relief: Some(0.3),
            attachment: ObjectAttachment::CameraViewport,
            temporal: TemporalMode::ObserverAttached,
            lifetime_s: Some([0.0, 3.0]),
            cadence_hz: None,
            observer_attached: true,
            silhouette: None,
        });
        observer.provenance =
            ProvenanceRecord::new(Origin::Observed, ProducerRelation::ObserverViewport, 0);
        observer.track = Some(sample_track(observer.provenance, 0));
        let mut actor = world.features[0].clone();
        actor.anchor = [-0.25, 0.5];
        actor.object = Some(ObjectDetail {
            anchor_world: None,
            orientation: Some([0.0, 1.0, 0.0]),
            extent_world: None,
            depth: None,
            relief: Some(0.4),
            attachment: ObjectAttachment::Free,
            temporal: TemporalMode::Moving,
            lifetime_s: Some([0.0, 5.0]),
            cadence_hz: None,
            observer_attached: false,
            silhouette: None,
        });
        actor.track = Some(sample_track(actor.provenance, 2));
        world.features.push(observer);
        world.features.push(actor);
        world.validate().unwrap();
        let bytes = world.encode().unwrap();
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("\"track\""));
        assert!(text.contains("\"events\""));
        let decoded = ObservedWorld::decode(&bytes).unwrap();
        assert_eq!(decoded, world);
        assert_eq!(decoded.features[1].track, world.features[1].track);
        assert_eq!(decoded.features[2].track, world.features[2].track);
        // World-surface projection and seed keep only the surface feature.
        let projected = world.project_room_set().unwrap();
        assert_eq!(projected.features.len(), 1);
        let mut seed = ImplicateSeed::new(
            0.25,
            SeedBounds::new([-2.0; 3], [2.0; 3]).unwrap(),
            1,
            [3u8; 32],
        )
        .unwrap();
        let binding = append_observed_world(&mut seed, &world).unwrap();
        assert_eq!(seed.features.len(), 1);
        // Biome carries both actor/observer tracks additively in metadata,
        // never as world-surface objects or seed features.
        let biome = crate::implicate::SeedBiome::from_observed_world(
            &seed,
            &world,
            &binding.material_map,
            [9u8; 32],
        )
        .unwrap();
        biome.validate(seed.materials.len(), seed.levels).unwrap();
        assert_eq!(biome.objects.len(), 2);
        assert!(biome.objects.iter().all(|object| !object.observer_attached));
        let meta = biome.world_merge.as_ref().expect("biome world meta");
        assert_eq!(meta.process_tracks.len(), 2);
        assert_eq!(meta.process_tracks[0].track, *world.features[1].track.as_ref().unwrap());
        assert_eq!(meta.process_tracks[1].track, *world.features[2].track.as_ref().unwrap());
        let biome_json = serde_json::to_vec(&biome).unwrap();
        let biome_decoded: crate::implicate::SeedBiome =
            serde_json::from_slice(&biome_json).unwrap();
        assert_eq!(biome_decoded, biome);
        biome_decoded
            .validate(seed.materials.len(), seed.levels)
            .unwrap();
        seed.biome = Some(biome.clone());
        let report =
            crate::world_report::build_world_report_with_observed_world(Some(&seed), None, Some(&world), None);
        let observed_report = report.observed_world.expect("observed world report");
        assert_eq!(observed_report.process_track_count, 2);
        assert_eq!(observed_report.process_event_count, 4);
        assert_eq!(observed_report.process_appearance_count, 2);
        assert_eq!(observed_report.process_disappearance_count, 2);
        assert!((observed_report.process_track_confidence_mean - 0.85).abs() < 1.0e-6);
        assert_eq!(
            report.biome.expect("biome report").process_track_count,
            2
        );
        // Process conversion carries the same measured track evidence for
        // observed-world features and for biome-preserved processes.
        let clock = crate::process::ProcessClock::at_zero(30.0).unwrap();
        let processes = crate::process::ProcessSet::from_observed_world(&world, clock).unwrap();
        assert_eq!(processes.processes.len(), 3);
        assert!(processes.processes[0].track.is_none());
        assert_eq!(processes.processes[1].track, world.features[1].track);
        assert_eq!(processes.processes[2].track, world.features[2].track);
        let process_bytes = processes.encode().unwrap();
        let process_decoded = crate::process::ProcessSet::decode(&process_bytes).unwrap();
        assert_eq!(process_decoded, processes);
        let from_biome = crate::process::ProcessSet::from_seed_biome(&biome, clock).unwrap();
        assert_eq!(from_biome.processes.len(), 3);
        assert_eq!(
            from_biome
                .processes
                .iter()
                .filter(|record| record.track.is_some())
                .count(),
            2
        );
        assert!(from_biome
            .processes
            .iter()
            .filter(|record| record.is_world_geometry())
            .all(|record| record.track.is_none()));

        // Legacy v2 decode: the same bytes without any added track keys
        // decode with defaults absent and re-encode without injecting fields.
        let legacy = self::world();
        let legacy_bytes = legacy.encode().unwrap();
        let legacy_text = String::from_utf8_lossy(&legacy_bytes);
        assert!(!legacy_text.contains("\"track\""));
        let legacy_decoded = ObservedWorld::decode(&legacy_bytes).unwrap();
        assert_eq!(legacy_decoded, legacy);
        assert_eq!(legacy_decoded.encode().unwrap(), legacy_bytes);
    }

    #[test]
    fn observed_world_feature_forms_carry_measured_ownership_and_no_inferred_pages() {
        use crate::provenance::ProducerRelation;
        let mut world = world();
        let door = 1usize;
        world.materials[door].form = crate::observed_level::MATERIAL_FORM_DOOR;
        world.materials[door].roughness = 0.41;
        {
            let detail = world.materials[door].appearance.as_mut().unwrap();
            detail.spatial_form = SpatialFormStats {
                band_energy: [0.1, 0.2, 0.3, 0.4],
                orientation_anisotropy: 0.25,
                edge_density: 0.35,
                contrast: 0.3,
                periodicity_scale: 0.33,
                component_size_mean: 0.05,
                relief: 0.5,
                roughness: 0.41,
            };
            detail.appearance.coverage = 0.75;
            detail.appearance.atlas_owner = 2;
            detail.appearance.atlas_slot = 13;
            detail.appearance.mip_owner = 4;
            detail.appearance.sample_before_form = true;
        }
        world.features[0].material = door as u16;
        let actor = world.features[0].clone();
        let observer = world.features[0].clone();
        let inferred = world.features[0].clone();
        world.features.push(actor);
        world.features.push(observer);
        world.features.push(inferred);
        world.features[1].object = Some(ObjectDetail {
            attachment: ObjectAttachment::Free,
            temporal: TemporalMode::Moving,
            ..ObjectDetail::default()
        });
        world.features[1].anchor = [-0.25, 0.5];
        world.features[2].object = Some(ObjectDetail {
            attachment: ObjectAttachment::CameraViewport,
            temporal: TemporalMode::ObserverAttached,
            observer_attached: true,
            ..ObjectDetail::default()
        });
        world.features[2].provenance =
            ProvenanceRecord::new(Origin::Observed, ProducerRelation::ObserverViewport, 0);
        world.features[3].object = Some(ObjectDetail {
            attachment: ObjectAttachment::Free,
            temporal: TemporalMode::Moving,
            ..ObjectDetail::default()
        });
        world.features[3].provenance = ProvenanceRecord::inferred_closure(0);
        world.validate().unwrap();

        let material_form = world.surface_form(door as u16).unwrap();
        material_form.validate().unwrap();
        assert_eq!(material_form.form, 10);
        assert!((material_form.roughness - 0.41).abs() < 1.0e-6);
        assert!((material_form.form_scale - 0.33).abs() < 1.0e-6);
        assert_eq!(material_form.appearance.atlas_slot, 13);

        let forms = world.feature_surface_forms();
        assert_eq!(forms.len(), world.features.len());
        for form in &forms {
            form.validate().unwrap();
            assert_eq!(form.form, 10);
            assert!((form.roughness - 0.41).abs() < 1.0e-6);
            assert!((form.form_scale - 0.33).abs() < 1.0e-6);
        }
        // World object and free actor preserve measured atlas/mip ownership.
        for index in [0usize, 1] {
            let form = &forms[index];
            assert_eq!(form.appearance.atlas_owner, 2);
            assert_eq!(form.appearance.atlas_slot, 13);
            assert_eq!(form.appearance.mip_owner, 4);
            assert!(form.appearance.sample_before_form);
            assert_eq!(form.observed_page_slot(), Some(13));
        }
        // Observer layer keeps measured owner metadata under its own provenance.
        assert_eq!(forms[2].provenance.producer, ProducerRelation::ObserverViewport);
        assert_eq!(forms[2].appearance.atlas_slot, 13);
        // Inferred actor keeps measured form/roughness/scale but no observed page.
        let inferred = &forms[3];
        assert_eq!(inferred.provenance, ProvenanceRecord::inferred_closure(0));
        assert_eq!(inferred.appearance.face, AppearanceFace::Reflectance);
        assert_eq!(inferred.appearance.coverage, 0.0);
        assert_eq!(inferred.appearance.atlas_owner, 0);
        assert_eq!(inferred.appearance.atlas_slot, 0);
        assert_eq!(inferred.appearance.mip_owner, 0);
        assert!(!inferred.appearance.sample_before_form);
        assert_eq!(inferred.observed_page_slot(), None);
        let document = world.surface_form_document();
        let encoded = document.encode().unwrap();
        assert_eq!(
            crate::surface_form::SurfaceFormDocument::decode(&encoded)
                .unwrap()
                .digest()
                .unwrap(),
            document.digest().unwrap()
        );
    }

    #[test]
    fn appearance_order_symbolic_grid_roundtrips_and_keeps_defaults_absent() {
        let default = AppearanceOrder::default();
        let encoded = serde_json::to_string(&default).unwrap();
        assert!(!encoded.contains("harmonics"));
        assert!(!encoded.contains("\"grid\""));
        assert!(!encoded.contains("grid_meta"));
        assert!(default.is_identity());
        default.validate().unwrap();

        let mut order = AppearanceOrder {
            palette: [[0.1, 0.1, 0.5], [0.2, 0.2, 0.7], [0.05, 0.05, 0.3], [0.02, 0.02, 0.1]],
            weights: [0.5, 0.25, 0.05, 0.2],
            field: [[1.0; 4]; 4],
            structure: [1.4, 0.5, 0.08, 0.2],
            texture: [0.2, 0.4, 0.1, 0.3],
            ..AppearanceOrder::default()
        };
        let legacy = serde_json::to_string(&order).unwrap();
        assert!(!legacy.contains("harmonics"));
        assert!(!legacy.contains("\"grid\""));
        let legacy_back: AppearanceOrder = serde_json::from_str(&legacy).unwrap();
        assert_eq!(legacy_back, order);

        order.harmonics = [0.25, 0.75, 0.6, 0.8, 0.2, 0.15, 0.1, 0.05];
        order.grid[0][0] = appearance_order_grid_cell(APPEARANCE_ORDER_CLASS_MORTAR, 2);
        order.grid[0][1] = appearance_order_grid_cell(APPEARANCE_ORDER_CLASS_FACE, 9);
        order.grid[1][0] = appearance_order_grid_cell(APPEARANCE_ORDER_CLASS_EDGE, 15);
        order.grid_meta = [0.75, 0.8, 0.5, 0.7];
        assert!(order.has_grid());
        assert!(!order.is_identity());
        order.validate().unwrap();
        let encoded = serde_json::to_string(&order).unwrap();
        assert!(encoded.contains("harmonics") && encoded.contains("grid_meta"));
        let decoded: AppearanceOrder = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, order);
        assert_eq!(
            appearance_order_grid_class(order.grid_cell(0, 0)),
            APPEARANCE_ORDER_CLASS_MORTAR
        );
        assert_eq!(appearance_order_grid_tone(order.grid_cell(1, 0)), 9);

        let mut bad_phase = order;
        bad_phase.harmonics[0] = 1.5;
        assert!(bad_phase.validate().is_err());
        let mut bad_reserved = order;
        bad_reserved.grid[0][0] |= 0x10;
        assert!(bad_reserved.validate().is_err());
        let mut bad_void = order;
        bad_void.grid[0][2] = 0x01;
        assert!(bad_void.validate().is_err());
        let mut bad_meta = order;
        bad_meta.grid_meta[0] = 0.0;
        assert!(bad_meta.validate().is_err());
        let mut metadata_only = order;
        metadata_only.grid = [[0; 8]; 8];
        assert!(metadata_only.validate().is_err());
    }

    #[test]
    fn feature_silhouette_roundtrips_and_rejects_invalid_depth_occupancy() {
        let mask = [
            0b00011000u8,
            0b00111100,
            0b01111110,
            0b11111111,
            0b01111110,
            0b00111100,
            0b00011000,
            0b00000000,
        ];
        let silhouette = FeatureSilhouette {
            mask,
            occupancy: FeatureSilhouette::occupancy_of(&mask),
            aspect: 0.8,
            orientation: 0.0,
            attachment_depth: 0.02,
            bevel: 0.024,
            outline: FeatureSilhouette::outline_of(&mask),
        };
        silhouette.validate().unwrap();
        assert_eq!(FeatureSilhouette::occupied_cells(&mask), 32);
        assert_eq!(silhouette.occupancy, 0.5);
        let mut bad_occupancy = silhouette;
        bad_occupancy.occupancy = 0.7;
        assert!(bad_occupancy.validate().is_err());
        let mut bad_depth = silhouette;
        bad_depth.attachment_depth = 0.03;
        bad_depth.bevel = 0.02;
        assert!(bad_depth.validate().is_err());
        let mut bad_mask = silhouette;
        bad_mask.mask = [0; 8];
        bad_mask.occupancy = 0.0;
        assert!(bad_mask.validate().is_err());
        let legacy = ObjectDetail::default();
        let legacy_json = serde_json::to_string(&legacy).unwrap();
        assert!(!legacy_json.contains("silhouette"));
        let detail = ObjectDetail {
            silhouette: Some(silhouette),
            ..Default::default()
        };
        let encoded = serde_json::to_string(&detail).unwrap();
        let decoded: ObjectDetail = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, detail);
    }

    #[test]
    fn biome_support_frames_preserve_measured_region_planes() {
        let mut world = world();
        let patch = SurfacePatch {
            support: 1,
            normal: [0.0, 0.0, 1.0],
            center: Some([1.0, 2.0, 3.0]),
            extent: [2.0, 1.5],
            material: 0,
            coverage: 1.0,
            confidence: 0.8,
            measured_radiance: None,
        };
        world.regions[0]
            .support
            .as_mut()
            .unwrap()
            .surface_patches
            .push(patch);
        world.validate().unwrap();
        let mut seed = ImplicateSeed::new(
            0.25,
            SeedBounds::new([-4.0; 3], [4.0; 3]).unwrap(),
            2,
            [0u8; 32],
        )
        .unwrap();
        for material in &world.materials {
            seed.push_material(material.to_seed()).unwrap();
        }
        let binding = append_observed_world(&mut seed, &world).unwrap();
        let biome = crate::implicate::SeedBiome::from_observed_world(
            &seed,
            &world,
            &binding.material_map,
            [1u8; 32],
        )
        .unwrap();
        let frame = biome.regions[0]
            .detail
            .unwrap()
            .support_frames[1]
            .expect("wall support frame");
        assert_eq!(frame.center, [1.0, 2.0, 3.0]);
        assert_eq!(frame.normal, [0.0, 0.0, 1.0]);
        assert_eq!(frame.extent, [2.0, 1.5]);
        assert_eq!(frame.material, binding.material_map[0]);
        assert!(biome.regions[1].detail.unwrap().support_frames[0].is_none());
        frame.validate().unwrap();
        assert!(frame.plane_distance([1.0, 2.0, 3.0]).abs() < 1e-6);
        assert!((frame.plane_distance([1.0, 2.0, 3.5]) - 0.5).abs() < 1e-6);
        let (tu, tv) = MeasuredSupportFrame::tangent_basis(frame.normal);
        let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        assert!(dot(tu, tv).abs() < 1e-6);
        assert!(dot(tu, frame.normal).abs() < 1e-6);
        assert!(dot(tv, frame.normal).abs() < 1e-6);
        let mut bad = frame;
        bad.normal = [0.0; 3];
        assert!(bad.validate().is_err());
        bad = frame;
        bad.extent = [-1.0, 1.0];
        assert!(bad.validate().is_err());
    }
}
