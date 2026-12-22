//! Synthetic base-appearance + field-shading room renderer.
//!
//! This module follows `dzogplan.md` §3.9: a base appearance pass owns the room,
//! panel and target colours; a field pass adds dynamic light from the GI probe
//! volume, structural shadow rays over panels/capsules/spheres,
//! colored optical transport, reciprocal caustics, metal reflection, spheres
//! with physical materials and capsules. The field never
//! invents base colour. It is the engine-side harness for demo3d, not the
//! production RheoRay card/surfel resolver.
//!
//! `RoomScene` carries the synthetic base room and the dynamic field inputs.
//! The shader is a single combined pass for simplicity; the two layers remain
//! separable in the API.

use crate::field_scene::{
    DynamicProvenance, PreparedFrame, SECTION_NORMAL_DERIVATIVE, SECTION_NORMAL_GRADIENT,
    SECTION_NORMAL_WELDED, SECTION_PRIMITIVE_CAPSULE, SECTION_PRIMITIVE_SPHERE, SectionActivity,
    SectionKind, SectionProvenance, SectionStability, SectionTable, SectionTemplate,
};
use crate::holon_upload::HolonTable;
use crate::pages::PageLod;
use crate::presentation_transport::{
    composition_index, PresentationRecord, PresentationRecordKind, ProcessMetadataGpu,
    MAX_PRESENTED_BILLBOARDS, MAX_SCREEN_LAYERS, PROCESS_METADATA_ROW_BYTES,
    PROCESS_METADATA_SLOTS,
};
use crate::renderer_constants::{CameraField, CAMERA_BYTES};
use crate::residency::{Residency, Resident, ResidentKind};
use crate::surface_query::{
    carrier_form_placeholder, SurfaceCarrier, SurfaceCarrierGpu, SurfaceCarrierGpuTable,
    SurfaceCarrierRecord, SURFACE_CARRIER_GPU_ROW_BYTES, SURFACE_CARRIER_KIND_COUNT,
};
use rheo_dzog::optics::OpticalField;
pub use rheo_dzog::optics::SurfaceDetail;
use rheo_dzog::volumetric::ParticipatingMedium;

/// Raw WGSL template for the room shader. Its generated prelude (shared
/// constants and camera layout) is injected by
/// [`crate::renderer_constants::expand_room_shader`]; [`room_shader_source`]
/// returns the complete deterministic source.
pub const ROOM_WGSL_TEMPLATE: &str = include_str!("room.wgsl");
pub const FXAA_SHADER: &str = include_str!("fxaa.wgsl");
pub const PRESENTATION_SHADER: &str = include_str!("presentation.wgsl");
pub const BLOOM_SHADER: &str = include_str!("bloom.wgsl");
pub const TAA_SHADER: &str = include_str!("taa.wgsl");
pub const FXAA_LDR_SHADER: &str = include_str!("fxaa_ldr.wgsl");
pub const GI_CASCADE_SHADER: &str = include_str!("gi_cascade.wgsl");
/// A shader is data. `RHEO_SHADER_DIR` points the renderer at a WGSL directory
/// on disk so a shader edit costs a restart, not a rebuild of this crate and of
/// every binary that embeds it. Without the variable the embedded source is the
/// truth.
/// Content-addressed driver pipeline cache. The key is a hash of the shader
/// source that produced the pipelines, so a WGSL edit always misses and a
/// repeated probe always hits. A driver that cannot cache (non-Vulkan) simply
/// returns a fresh in-memory cache: correctness is unchanged, only speed.
fn pipeline_cache_for(device: &wgpu::Device, source: &str) -> (wgpu::PipelineCache, u64) {
    let mut hash = 1469598103934665603u64;
    for byte in source.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(1099511628211);
    }
    let path = pipeline_cache_path(hash);
    let data = std::fs::read(&path).ok();
    // SAFETY: the cache data is only ever the driver's own opaque blob,
    // produced by this same function and keyed by the shader source. wgpu
    // marks the call unsafe because a corrupt blob is the caller's problem;
    // a failed load falls back to a fresh cache (`fallback: true`).
    let cache = unsafe {
        device.create_pipeline_cache(&wgpu::PipelineCacheDescriptor {
            label: Some("dzog pipeline cache"),
            data: data.as_deref(),
            fallback: true,
        })
    };
    if rheo_env::var_os("DZOG_PIPELINE_CACHE_LOG").is_some() {
        eprintln!(
            "pipeline cache {hash:016x}: {} bytes {}",
            data.as_ref().map_or(0, |d| d.len()),
            path.display()
        );
    }
    (cache, hash)
}

fn pipeline_cache_path(hash: u64) -> std::path::PathBuf {
    let base = rheo_env::var_os("XDG_CACHE_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| rheo_env::var_os("HOME").map(|home| std::path::PathBuf::from(home).join(".cache")))
        .unwrap_or_else(std::env::temp_dir);
    base.join("dzog").join(format!("pipelines_{hash:016x}.bin"))
}

/// Persist the cache after the pipelines were created. Write to a temporary
/// name and rename, so a killed process can never leave a truncated cache.
fn save_pipeline_cache(cache: &wgpu::PipelineCache, hash: u64) {
    let Some(data) = cache.get_data() else {
        return;
    };
    // The key must be the *runtime* source hash that loaded the cache. Hashing
    // the embedded SHADER here instead poisoned the cache: a probe's pipelines
    // were saved under the clean shader's key and reused by the next clean run,
    // which made every subsequent probe appear to have no effect.
    let path = pipeline_cache_path(hash);
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let tmp = path.with_extension("tmp");
    if std::fs::write(&tmp, &data).is_ok() {
        let _ = std::fs::rename(&tmp, &path);
    }
}

fn shader_text(file: &str, embedded: &'static str) -> std::borrow::Cow<'static, str> {
    let Some(dir) = rheo_env::var_os("RHEO_SHADER_DIR") else {
        return std::borrow::Cow::Borrowed(embedded);
    };
    let path = std::path::Path::new(&dir).join(file);
    match std::fs::read_to_string(&path) {
        Ok(text) => std::borrow::Cow::Owned(text),
        Err(error) => {
            eprintln!("shader override {}: {error}", path.display());
            std::borrow::Cow::Borrowed(embedded)
        }
    }
}

/// Complete deterministic room shader source: the shared constants/camera
/// prelude generated from Rust plus the raw `room.wgsl` template (or an
/// external `RHEO_SHADER_DIR` override expanded through the same path).
pub fn room_shader_source() -> String {
    let raw = shader_text("room.wgsl", ROOM_WGSL_TEMPLATE);
    crate::renderer_constants::expand_room_shader(raw.as_ref())
}

fn room_shader_text() -> std::borrow::Cow<'static, str> {
    std::borrow::Cow::Owned(room_shader_source())
}

/// Complete deterministic screen-layer shader source (generated prelude +
/// raw `presentation.wgsl`, or an external `RHEO_SHADER_DIR` override).
pub fn presentation_shader_source() -> String {
    let raw = shader_text("presentation.wgsl", PRESENTATION_SHADER);
    crate::renderer_constants::expand_room_shader(raw.as_ref())
}

// One active-set light pool. Scenes may declare more; the frame selects the
// most important lights and labels the remainder `Stale`. This is streaming
// capacity, not a scene cap.
pub const MAX_LIGHTS: usize = 256;
pub const MAX_PORTALS: usize = 8;
/// Panel upload cap: dense-field reconstructions segment into hundreds
/// of support panels (48 planes -> 162 panels; dense trimming -> 670
/// panels, both measured, ledger 8.77/8.84).
/// Buffer is 64 B/panel; the bind-group range limit (64 KB) caps this
/// at 1024 — a storage bound, not a quality knob (loops are
/// count-driven; panels trace via the observed BVH).
pub const MAX_PANELS: usize = 1024;
// Streaming capacity, not a scene cap: an observed body decomposes into many
// capsules (a 9-creature lift is 803), and the frame's active set decides what
// is uploaded. 512 refused the first non-Wolf3D reconstruction outright.
pub const MAX_CAPSULES: usize = 1024;
pub const MAX_SPHERES: usize = 512;
pub const MAX_FIELD_CHARTS: usize = 16;
/// The outdoor page extends the room field in +z to the terrace. The waterfall
/// is at z = 31; the room ends at 24. A named first-slice depth, not a second
/// field type.
pub const OUTDOOR_PAGE_DEPTH: f32 = 12.0;
/// The local chart is small and bounded by the global field. The global
/// cascade depth (13 in the room scene) is wasted on a 16^3 chart; two passes
/// keep the local GI and cut the per-frame cost.
pub const FIELD_CHART_BOUNCES: u32 = 2;
/// Upper bound for the static observed page buffers. One million triangles is
/// 128 MB of triangle records; page residency, not this cap, is the budget.
pub const MAX_OBSERVED_TEXTURES: usize = 256;
pub const OBSERVED_TEXTURE_SIZE: usize = 128;
/// Legacy five-tile field swatch layout: `set_field_texture` uploads a legacy
/// 640x128 bundle texture into the field atlas at origin (0, 0). Its mip
/// levels stay row 0 columns 0..=4. Kept as the reserved columns of the
/// observed material atlas so old bundles and the material-atlas ownership
/// test stay valid; the production field atlas is a separate texture with its
/// own mip chain and never shares `observed_textures` storage.
pub const FIELD_ATLAS_TILES: usize = 5;
/// Production field atlas tile geometry (F1.2): one 128px de-lit reflectance
/// tile per seed material, row-major in a 16x16 grid. The texture is separate
/// from `observed_textures`, so field mips never collide with material atlas
/// tiles 5..256.
pub const FIELD_TILE_SIZE: usize = OBSERVED_TEXTURE_SIZE;
pub const FIELD_ATLAS_COLUMNS: usize = 16;
pub const FIELD_ATLAS_ROWS: usize = 16;
pub const FIELD_ATLAS_SLOTS: usize = FIELD_ATLAS_COLUMNS * FIELD_ATLAS_ROWS;
pub const FIELD_ATLAS_SIZE: usize = FIELD_TILE_SIZE * FIELD_ATLAS_COLUMNS;
pub const FIELD_ATLAS_MIPS: usize = 8;
/// Highest LOD index of the 8-level field atlas mip chain.
pub const FIELD_ATLAS_LOD_MAX: f32 = (FIELD_ATLAS_MIPS - 1) as f32;
pub const OBSERVED_ATLAS_TILES: usize = 16;
/// Upper bound on the material -> tile map the shader can index. A level with
/// more materials than this falls back to mean colour above the bound.
pub const MAX_MATERIAL_INDICES: usize = 4096;
pub const OBSERVED_ATLAS_SIZE: usize = OBSERVED_TEXTURE_SIZE * OBSERVED_ATLAS_TILES;

/// Material tile candidates in the observed material atlas tile grid:
/// tiles 5..256. Tiles 0..5 remain reserved row 0 columns 0..=4 for legacy
/// field swatch input; the production field atlas is a separate texture and
/// has its own 256-slot ownership.
pub fn material_tile_candidates() -> std::ops::Range<usize> {
    FIELD_ATLAS_TILES..OBSERVED_ATLAS_TILES * OBSERVED_ATLAS_TILES
}

// 176 B/triangle with three f32 corner normals; the device storage-binding
// limit is 128 MiB, so 762k is the ceiling. Keep headroom above 500k.
/// Observed-triangle budget: a stride-2 fused surface of the film-run
/// capture is 1.25M tris; 700k forced over-cap meshes into silent
/// fallback (complex pages churn = visible snap). 1.4M fits stride-2.
pub const MAX_OBSERVED_TRIS: usize = 1_400_000;
/// Witness-warp view-array sizes (room.wgsl `witness_color`): views are
/// resampled host-side to these dims; uv01 mapping stays exact.
pub const WITNESS_LAYERS: u32 = 96;
pub const WITNESS_COLOR_W: u32 = 960;
pub const WITNESS_COLOR_H: u32 = 540;
/// Depth row width must keep `W * 4` a multiple of wgpu's 256-byte copy
/// alignment: 480*4 = 1920 is not, and the upload failed silently (the live
/// warp never fired — 0.2% agreement at an observed pose where it should be
/// ~99%). 512*4 = 2048 = 8*256.
pub const WITNESS_DEPTH_W: u32 = 512;
pub const WITNESS_DEPTH_H: u32 = 270;

/// One recorded view resampled to the witness-array dims (metres depth).
pub struct WitnessUpload {
    pub color_rgba: Vec<u8>,
    pub depth: Vec<f32>,
}

/// One witness slot: a recorded view's pose in renderer basis form.
/// `layer` indexes the uploaded arrays; `src_size` is the source image
/// size the focal/cx/cy were measured in.
pub struct WitnessSlot {
    pub layer: usize,
    pub position: [f32; 3],
    pub right: [f32; 3],
    pub up: [f32; 3],
    pub fwd: [f32; 3],
    pub focal: f32,
    pub cx: f32,
    pub cy: f32,
    pub src_size: [f32; 2],
}
pub const MAX_OBSERVED_NODES: usize = 2_097_152;
/// Witness slot budget: the nearest views' radiance is blended, so a view
/// entering or leaving the set must carry a negligible weight. The old 3
/// slots truncated at 0.5 m (10% weight) and popped at every Voronoi midpoint.
pub const MAX_WITNESS_SLOTS: usize = 8;
/// A dynamic section refits a fixed range at the top of the observed buffers.
/// The section's page root is a shallow median-split tree over that range; the
/// range never moves and the static generation is untouched.
pub const MAX_DYNAMIC_TRIS: usize = 160_000;
/// One kd-tree per piece, at most `2 * leaves - 1` nodes. Sized for the whole
/// dynamic triangle arena so a sustained fire cannot exhaust it.
pub const MAX_DYNAMIC_NODES: usize = 2 * MAX_DYNAMIC_TRIS / 2 + 4096;
pub const DYNAMIC_TRI_BASE: usize = MAX_OBSERVED_TRIS - MAX_DYNAMIC_TRIS;
pub const DYNAMIC_NODE_BASE: usize = MAX_OBSERVED_NODES - MAX_DYNAMIC_NODES;
pub const MAX_OBSERVED_LIGHTMAPS: usize = 32;
pub const OBSERVED_LIGHTMAP_DIMS: usize = 128;
pub const FIELD_CHART_DIMS: [usize; 3] = [16, 16, 16];
/// Field chart columns in the 4x4 chart atlas (`MAX_FIELD_CHARTS` charts).
pub const FIELD_SLOTS_X: usize = 4;
pub const FIELD_ATLAS_DIMS: [usize; 3] = [64, 64, 16];
pub const FIELD_INDEX_DIMS: [usize; 3] = [32, 16, 32];
/// GI active-brick dimensions for the sparse allocation model.
pub const GI_BRICK_DIMS: [usize; 3] = [4, 4, 4];
pub const GI_ATLAS_SLOTS: [usize; 3] = [8, 8, 8];
pub const GI_ATLAS_DIMS: [usize; 3] = [
    GI_ATLAS_SLOTS[0] * GI_BRICK_DIMS[0],
    GI_ATLAS_SLOTS[1] * GI_BRICK_DIMS[1],
    GI_ATLAS_SLOTS[2] * GI_BRICK_DIMS[2],
];
/// The atlas holds the room's whole field: 8 x 8 x 8 slots. A 24 x 18 x 36
/// field needs 270 bricks, so the old 256 budget silently dropped the far
/// wall's bricks to the coarse grid (measured 14 dropped every frame), which
/// read as crawling squares under motion. 512 leaves headroom without a second
/// pass over the one support.
pub const MAX_GI_BRICKS: usize = 512;
/// Same cap; the dropped set is reported, never hidden.
const GI_BRICK_BUDGET: usize = 512;
/// Fixed heightfield texture size. The terrain is a boundary section, not a
/// room; its bounds and samples are data.
pub const TERRAIN_DIMS: [usize; 2] = [256, 256];
pub const TERRAIN_BLEND: f32 = 24.0;
pub const MAX_PAGE_RECORDS: usize = 64;
pub const PAGE_TABLE_BYTES: usize = 32 + MAX_PAGE_RECORDS * 32;
pub const GI_COARSE_DIV: usize = 4;
/// Chart edge margin shared by the scatter composition and the local GI blend.
/// The WGSL `FIELD_EDGE` constant mirrors this value.
pub const CHART_EDGE_MARGIN: f32 = 0.12;
pub const GI_SCALE: f32 = 16.0;
/// Sub-cell sampling factor of the one aperture record shared by GI and direct
/// shadow rays. One coarse support cell is represented as APERTURE_SUB^3
/// sub-cells; the coarse byte/fraction is their derived average.
pub const APERTURE_SUB: usize = 4;
/// Bytes per radiance texel: RGBA16Float.
const GI_RADIANCE_BYTES: usize = 8;
/// Bytes per moment texel: RGBA8.
const GI_MOMENT_BYTES: usize = 4;
/// Three radiance volumes (storage, sample, direct) and one moment volume.
const GI_VOLUME_BYTES: usize = GI_RADIANCE_BYTES * 3 + GI_MOMENT_BYTES;
pub const GI_MAX_BOUNCES: u32 = 64;
/// Minimum extinction scale encoded in the RGBA8 optical texture (1/m).
pub const OPTICAL_SCALE: f32 = 1.0;
const SCATTER_SCALE: f32 = 0.2;
const FIELD_SCATTER_SCALE: f32 = 0.5;
pub(crate) const SHADOW_EPSILON: f32 = 0.05;
/// Shared ray-origin offset (Rust CPU shadow query and WGSL shader). One
/// value; the old dual 0.01/0.02 mirror is gone.
pub(crate) const SURFACE_EPSILON: f32 = 0.02;
const GI_OPTICAL_STEPS: usize = 12;
const SHADOW_DIMS: [u32; 3] = [16, 16, 16];
const SHADOW_WGSL: &str = include_str!("shadow_field.wgsl");

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoomLight {
    pub position: [f32; 3],
    pub color: [f32; 3],
    pub intensity: f32,
    /// Emitting-radius for caustic transport and soft sources.
    pub radius: f32,
    /// Spot direction from the light. Ignored when `outer_cos <= -0.999`.
    pub direction: [f32; 3],
    pub outer_cos: f32,
    pub inner_cos: f32,
    /// Whether this source casts structural shadow rays.
    pub shadows: bool,
    /// Whether this source contributes reciprocal caustics.
    pub caustics: bool,
    /// Sector provenance label. Light transport uses portal geometry, not this
    /// id; the renderer never branches on it.
    pub room: u32,
}

impl Default for RoomLight {
    fn default() -> Self {
        Self {
            position: [0.0; 3],
            color: [1.0; 3],
            intensity: 0.0,
            radius: 0.0,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: false,
            caustics: false,
            room: 0,
        }
    }
}

/// Physical appearance of a surface. The renderer branches on these
/// relations (opaque vs transmissive, emissive), never on an object name.
pub use crate::material::MaterialSection;

/// Compatibility name for the one material record.
pub type PhysicalMaterial = MaterialSection;

/// Derive the GI pass count from the energy threshold and maximum albedo.
/// The cascade has no fixed bounce count; the safety cap only bounds the frame.
pub fn gi_bounce_count(albedo: f32, threshold: f32) -> u32 {
    let albedo = albedo.clamp(0.0, 0.999);
    let threshold = threshold.clamp(0.0, 1.0);
    if albedo <= 0.0 || threshold >= 1.0 {
        return 0;
    }
    if threshold <= 0.0 {
        return GI_MAX_BOUNCES;
    }
    let count = (threshold.ln() / albedo.ln()).ceil();
    count.clamp(0.0, GI_MAX_BOUNCES as f32) as u32
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Normalized overlap weights for the partition-of-unity chart composition.
/// Priority selects the active set; it does not create a hard winner.
pub fn chart_partition_weights(edges: &[f32]) -> Vec<f32> {
    let weights: Vec<f32> = edges
        .iter()
        .map(|&edge| smoothstep(0.0, CHART_EDGE_MARGIN, edge))
        .collect();
    let sum: f32 = weights.iter().sum();
    if sum <= 0.0 {
        return vec![0.0; edges.len()];
    }
    weights.iter().map(|weight| weight / sum).collect()
}

const CHART_SECTION_EPSILON: f32 = 1.0e-6;

/// A chart axis with zero extent is a section, not an empty box. The 2D
/// `d_z = 0` chart is the same record with one cell in z; the sampler uses the
/// section coordinate 0.5 instead of dividing by zero.
/// Section coordinate of a world point. A zero-extent axis returns 0.5; this is
/// the `d_z = 0` palette path, not a separate sampler.
pub fn chart_uv(chart: &FieldChart, p: [f32; 3]) -> [f32; 3] {
    [0, 1, 2].map(|axis| {
        let extent = chart.max[axis] - chart.min[axis];
        if extent.abs() <= CHART_SECTION_EPSILON {
            0.5
        } else {
            (p[axis] - chart.min[axis]) / extent
        }
    })
}

/// Whether a point lies in the chart section. A zero-extent axis uses the
/// tolerance as a section thickness; 3D charts use exact bounds.
pub fn chart_contains(chart: &FieldChart, p: [f32; 3], tolerance: [f32; 3]) -> bool {
    (0..3).all(|axis| {
        let extent = chart.max[axis] - chart.min[axis];
        if extent.abs() <= CHART_SECTION_EPSILON {
            (p[axis] - chart.min[axis]).abs() <= tolerance[axis]
        } else {
            p[axis] >= chart.min[axis] && p[axis] <= chart.max[axis]
        }
    })
}

fn build_field_index(
    charts: &[FieldChart],
    selected: &[usize],
    room_min: [f32; 3],
    room_max: [f32; 3],
) -> Vec<u8> {
    let dims = FIELD_INDEX_DIMS;
    let tolerance = [
        (room_max[0] - room_min[0]) / dims[0] as f32 * 0.5,
        (room_max[1] - room_min[1]) / dims[1] as f32 * 0.5,
        (room_max[2] - room_min[2]) / dims[2] as f32 * 0.5,
    ];
    let evicted: Vec<&FieldChart> = charts
        .iter()
        .enumerate()
        .filter(|(index, _)| !selected.contains(index))
        .map(|(_, chart)| chart)
        .collect();
    let mut bytes = vec![0u8; dims[0] * dims[1] * dims[2] * 2];
    for z in 0..dims[2] {
        for y in 0..dims[1] {
            for x in 0..dims[0] {
                let p = [
                    room_min[0] + (x as f32 + 0.5) / dims[0] as f32 * (room_max[0] - room_min[0]),
                    room_min[1] + (y as f32 + 0.5) / dims[1] as f32 * (room_max[1] - room_min[1]),
                    room_min[2] + (z as f32 + 0.5) / dims[2] as f32 * (room_max[2] - room_min[2]),
                ];
                let inside = |chart: &FieldChart| chart_contains(chart, p, tolerance);
                let mut slot = 0u8;
                let mut count = 0u32;
                for (index, &chart_index) in selected.iter().enumerate() {
                    if inside(&charts[chart_index]) {
                        if count == 0 {
                            slot = (index + 1) as u8;
                        }
                        count += 1;
                    }
                }
                let stale = evicted.iter().any(|chart| inside(chart));
                let offset = ((z * dims[1] + y) * dims[0] + x) * 2;
                bytes[offset] = if count == 0 {
                    0
                } else if count == 1 {
                    slot
                } else {
                    17
                };
                // Only a cell with no active section is degraded; the evicted
                // chart falls back to the global field there.
                bytes[offset + 1] = u8::from(count == 0 && stale);
            }
        }
    }
    bytes
}

fn chart_edge_weight(uv: [f32; 3]) -> f32 {
    let edge = uv
        .iter()
        .map(|value| value.min(1.0 - value))
        .fold(f32::INFINITY, f32::min);
    smoothstep(0.0, CHART_EDGE_MARGIN, edge)
}

/// The cascade's diffuse albedo `A(x)`: a local form field, not a constant.
/// Active charts compose by the same smooth partition of unity as the scatter
/// sampler; the scene albedo is the whole and the fallback.
/// Deposit a boundary form where the cascade evaluates it. The triangle's
/// centroid is usually a wall cell; the form belongs to the free cell the
/// boundary faces, so step along the normal before splatting.
fn free_gi_cell(
    p: [f32; 3],
    normal: [f32; 3],
    sign: Option<f32>,
    support: Option<&[u8]>,
    room_min: [f32; 3],
    room_max: [f32; 3],
    dims: [usize; 3],
) -> Option<usize> {
    let scale = [
        dims[0] as f32 / (room_max[0] - room_min[0]).max(1.0e-6),
        dims[1] as f32 / (room_max[1] - room_min[1]).max(1.0e-6),
        dims[2] as f32 / (room_max[2] - room_min[2]).max(1.0e-6),
    ];
    let cell_of = |point: [f32; 3]| -> Option<[usize; 3]> {
        let mut cell = [0usize; 3];
        for axis in 0..3 {
            let value = (point[axis] - room_min[axis]) * scale[axis];
            if !value.is_finite() || value < 0.0 || value >= dims[axis] as f32 {
                return None;
            }
            cell[axis] = value as usize;
        }
        Some(cell)
    };
    let free = |cell: [usize; 3]| -> bool {
        match support {
            Some(support) => support[(cell[2] * dims[1] + cell[1]) * dims[0] + cell[0]] != 0,
            None => true,
        }
    };
    let Some(base) = cell_of(p) else {
        return None;
    };
    let index = |cell: [usize; 3]| (cell[2] * dims[1] + cell[1]) * dims[0] + cell[0];
    if free(base) {
        // A free centroid is the front side; the anti-normal side must not
        // duplicate the sample.
        return if sign.map_or(true, |value| value > 0.0) {
            Some(index(base))
        } else {
            None
        };
    }
    if normal.iter().all(|value| *value == 0.0) {
        return None;
    }
    let step_to = |step: usize, value: f32| -> Option<usize> {
        let offset = [
            normal[0] * value * step as f32 / scale[0],
            normal[1] * value * step as f32 / scale[1],
            normal[2] * value * step as f32 / scale[2],
        ];
        let cell = cell_of([p[0] + offset[0], p[1] + offset[1], p[2] + offset[2]])?;
        free(cell).then_some(index(cell))
    };
    match sign {
        Some(value) => {
            for step in 1..=3 {
                if let Some(cell) = step_to(step, value) {
                    return Some(cell);
                }
            }
        }
        None => {
            for step in 1..=3 {
                for value in [1.0f32, -1.0] {
                    if let Some(cell) = step_to(step, value) {
                        return Some(cell);
                    }
                }
            }
        }
    }
    None
}

fn cell_size_sq(room_min: [f32; 3], room_max: [f32; 3], dims: [usize; 3]) -> f32 {
    let mut total = 0.0;
    for axis in 0..3 {
        let size = (room_max[axis] - room_min[axis]).max(1.0e-6) / dims[axis] as f32;
        total += size * size;
    }
    total
}

fn build_gi_albedo(
    charts: &[FieldChart],
    selected: &[usize],
    observed: Option<&ObservedGeometry>,
    materials: Option<&[SyntheticMaterial]>,
    support: Option<&[u8]>,
    room_min: [f32; 3],
    room_max: [f32; 3],
    dims: [usize; 3],
    fallback: f32,
) -> Vec<u8> {
    let tolerance = [
        (room_max[0] - room_min[0]) / dims[0] as f32 * 0.5,
        (room_max[1] - room_min[1]) / dims[1] as f32 * 0.5,
        (room_max[2] - room_min[2]) / dims[2] as f32 * 0.5,
    ];
    let cells = dims[0] * dims[1] * dims[2];
    // The base form is the observed boundary's per-channel albedo, area
    // weighted per cell. A grey constant cannot carry a red wall's bounce.
    let mut observed_sum = vec![[0.0f32; 4]; cells];
    if let Some(observed) = observed {
        let scale = [
            dims[0] as f32 / (room_max[0] - room_min[0]).max(1.0e-6),
            dims[1] as f32 / (room_max[1] - room_min[1]).max(1.0e-6),
            dims[2] as f32 / (room_max[2] - room_min[2]).max(1.0e-6),
        ];
        let cell = [
            (room_max[0] - room_min[0]).max(1.0e-6) / dims[0] as f32,
            (room_max[1] - room_min[1]).max(1.0e-6) / dims[1] as f32,
            (room_max[2] - room_min[2]).max(1.0e-6) / dims[2] as f32,
        ];
        let cell_diag = (cell_size_sq(room_min, room_max, dims)).sqrt();
        for triangle in observed.triangles.iter() {
            let p0 = [triangle.p0[0], triangle.p0[1], triangle.p0[2]];
            let p1 = [triangle.p1[0], triangle.p1[1], triangle.p1[2]];
            let p2 = [triangle.p2[0], triangle.p2[1], triangle.p2[2]];
            let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
            let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
            let cross = [
                e1[1] * e2[2] - e1[2] * e2[1],
                e1[2] * e2[0] - e1[0] * e2[2],
                e1[0] * e2[1] - e1[1] * e2[0],
            ];
            let double_area =
                (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt();
            let area = 0.5 * double_area;
            if area <= 1.0e-9 {
                continue;
            }
            let normal = [
                cross[0] / double_area,
                cross[1] / double_area,
                cross[2] / double_area,
            ];
            // Rasterize the triangle's surface cells: centroid sampling leaves
            // gaps that a capsule's shell does not have, and the representation
            // must not decide the form's coverage.
            let cell_of = |point: [f32; 3]| -> [i32; 3] {
                [
                    ((point[0] - room_min[0]) * scale[0]).floor() as i32,
                    ((point[1] - room_min[1]) * scale[1]).floor() as i32,
                    ((point[2] - room_min[2]) * scale[2]).floor() as i32,
                ]
            };
            let lo = cell_of([
                p0[0].min(p1[0]).min(p2[0]),
                p0[1].min(p1[1]).min(p2[1]),
                p0[2].min(p1[2]).min(p2[2]),
            ]);
            let hi = cell_of([
                p0[0].max(p1[0]).max(p2[0]),
                p0[1].max(p1[1]).max(p2[1]),
                p0[2].max(p1[2]).max(p2[2]),
            ]);
            let material = materials.and_then(|materials| {
                // `normal.w` is a positive level material index or the
                // negative synthetic-slot encoding `-(slot + 1)`.
                let index = triangle.normal[3];
                let slot = if index < 0.0 {
                    (-index - 2.0) as usize
                } else {
                    index as usize
                };
                materials.get(slot)
            });
            let back = material.filter(|material| material.two_sided);
            let cell_side = |index: usize| -> f32 {
                let x = index % dims[0];
                let y = (index / dims[0]) % dims[1];
                let z = index / (dims[0] * dims[1]);
                let center = [
                    room_min[0] + (x as f32 + 0.5) / dims[0] as f32 * (room_max[0] - room_min[0]),
                    room_min[1] + (y as f32 + 0.5) / dims[1] as f32 * (room_max[1] - room_min[1]),
                    room_min[2] + (z as f32 + 0.5) / dims[2] as f32 * (room_max[2] - room_min[2]),
                ];
                (center[0] - p0[0]) * normal[0]
                    + (center[1] - p0[1]) * normal[1]
                    + (center[2] - p0[2]) * normal[2]
            };
            let mut targets: Vec<(usize, bool)> = Vec::new();
            for z in (lo[2] - 1)..=(hi[2] + 1) {
                for y in (lo[1] - 1)..=(hi[1] + 1) {
                    for x in (lo[0] - 1)..=(hi[0] + 1) {
                        if x < 0 || y < 0 || z < 0 {
                            continue;
                        }
                        let (x, y, z) = (x as usize, y as usize, z as usize);
                        if x >= dims[0] || y >= dims[1] || z >= dims[2] {
                            continue;
                        }
                        let p = [
                            room_min[0] + (x as f32 + 0.5) * cell[0],
                            room_min[1] + (y as f32 + 0.5) * cell[1],
                            room_min[2] + (z as f32 + 0.5) * cell[2],
                        ];
                        let v2 = [p[0] - p0[0], p[1] - p0[1], p[2] - p0[2]];
                        let dot00 = e1[0] * e1[0] + e1[1] * e1[1] + e1[2] * e1[2];
                        let dot01 = e1[0] * e2[0] + e1[1] * e2[1] + e1[2] * e2[2];
                        let dot02 = e1[0] * v2[0] + e1[1] * v2[1] + e1[2] * v2[2];
                        let dot11 = e2[0] * e2[0] + e2[1] * e2[1] + e2[2] * e2[2];
                        let dot12 = e2[0] * v2[0] + e2[1] * v2[1] + e2[2] * v2[2];
                        let denom = dot00 * dot11 - dot01 * dot01;
                        if denom.abs() < 1.0e-12 {
                            continue;
                        }
                        let u = (dot11 * dot02 - dot01 * dot12) / denom;
                        let v = (dot00 * dot12 - dot01 * dot02) / denom;
                        if u < -0.02 || v < -0.02 || u + v > 1.02 {
                            continue;
                        }
                        let plane_distance =
                            (v2[0] * normal[0] + v2[1] * normal[1] + v2[2] * normal[2]).abs();
                        if plane_distance > 0.75 * cell_diag {
                            continue;
                        }
                        if let Some(index) =
                            free_gi_cell(p, normal, None, support, room_min, room_max, dims)
                        {
                            let is_back = back.is_some() && cell_side(index) < 0.0;
                            targets.push((index, is_back));
                        }
                        if back.is_some()
                            && let Some(index) = free_gi_cell(
                                p,
                                normal,
                                Some(-1.0),
                                support,
                                room_min,
                                room_max,
                                dims,
                            )
                        {
                            targets.push((index, true));
                        }
                    }
                }
            }
            targets.sort_unstable_by_key(|(index, _)| *index);
            targets.dedup();
            let weight = area / targets.len().max(1) as f32;
            for (index, is_back) in targets {
                let color = if is_back {
                    back.map(|material| material.back_albedo).unwrap_or([
                        triangle.albedo[0],
                        triangle.albedo[1],
                        triangle.albedo[2],
                    ])
                } else {
                    [triangle.albedo[0], triangle.albedo[1], triangle.albedo[2]]
                };
                let slot = &mut observed_sum[index];
                for axis in 0..3 {
                    slot[axis] += color[axis].clamp(0.0, 1.0) * weight;
                }
                slot[3] += weight;
            }
        }
    }
    // The support/material base: cells with no boundary sample take the
    // scene's area-weighted observed form, not a grey constant. A grey
    // fallback survives only when the scene has no observed geometry.
    let mut mean = [0.0f32; 3];
    let mut mean_weight = 0.0f32;
    for cell in &observed_sum {
        if cell[3] > 0.0 {
            for axis in 0..3 {
                mean[axis] += cell[axis];
            }
            mean_weight += cell[3];
        }
    }
    let base_form = if mean_weight > 0.0 {
        [
            (mean[0] / mean_weight).clamp(0.0, 1.0),
            (mean[1] / mean_weight).clamp(0.0, 1.0),
            (mean[2] / mean_weight).clamp(0.0, 1.0),
        ]
    } else {
        [fallback.clamp(0.0, 1.0); 3]
    };
    let mut bytes = vec![0u8; cells * 4];
    for z in 0..dims[2] {
        for y in 0..dims[1] {
            for x in 0..dims[0] {
                let p = [
                    room_min[0] + (x as f32 + 0.5) / dims[0] as f32 * (room_max[0] - room_min[0]),
                    room_min[1] + (y as f32 + 0.5) / dims[1] as f32 * (room_max[1] - room_min[1]),
                    room_min[2] + (z as f32 + 0.5) / dims[2] as f32 * (room_max[2] - room_min[2]),
                ];
                let mut sum = [0.0f32; 3];
                let mut weight_sum = 0.0f32;
                for &chart_index in selected {
                    let chart = &charts[chart_index];
                    if !chart_contains(chart, p, tolerance) {
                        continue;
                    }
                    let uv = chart_uv(chart, p);
                    let weight = chart_edge_weight(uv);
                    if weight > 0.0 {
                        let base = chart.gi_albedo;
                        for axis in 0..3 {
                            sum[axis] += weight * base[axis];
                        }
                        weight_sum += weight;
                    }
                }
                let index = (z * dims[1] + y) * dims[0] + x;
                let observed = &observed_sum[index];
                // The observed boundary's per-cell albedo outranks a chart's
                // uniform color: a red wall must stay red under a local chart.
                // A free cell carries the boundary mean (the transport proxy),
                // not the chart's solid form: a chart tints surfaces, not air.
                let free_cell = match support {
                    Some(support) => support[index] != 0,
                    None => false,
                };
                let albedo = if observed[3] > 0.0 {
                    [
                        (observed[0] / observed[3]).clamp(0.0, 1.0),
                        (observed[1] / observed[3]).clamp(0.0, 1.0),
                        (observed[2] / observed[3]).clamp(0.0, 1.0),
                    ]
                } else if support.is_some() && free_cell {
                    base_form
                } else if weight_sum > 0.0 {
                    [
                        (sum[0] / weight_sum).clamp(0.0, 1.0),
                        (sum[1] / weight_sum).clamp(0.0, 1.0),
                        (sum[2] / weight_sum).clamp(0.0, 1.0),
                    ]
                } else {
                    base_form
                };
                let base = index * 4;
                for axis in 0..3 {
                    bytes[base + axis] = (albedo[axis] * 255.0).round() as u8;
                }
                bytes[base + 3] = 255;
            }
        }
    }
    bytes
}

/// Splat the frame's implicit capsule section into the GI form volume. A
/// boundary's form must not depend on whether it was tessellated: a capsule
/// and the same shape as a mesh feed the same `A(x)`.
pub fn splat_gi_capsules(
    bytes: &mut [u8],
    capsules: &[Capsule],
    room_min: [f32; 3],
    room_max: [f32; 3],
    dims: [usize; 3],
) {
    if capsules.is_empty() {
        return;
    }
    let cell = [
        (room_max[0] - room_min[0]).max(1.0e-6) / dims[0] as f32,
        (room_max[1] - room_min[1]).max(1.0e-6) / dims[1] as f32,
        (room_max[2] - room_min[2]).max(1.0e-6) / dims[2] as f32,
    ];
    for capsule in capsules {
        let radius = capsule.radius.max(cell[0] * 0.5);
        let lo = [
            capsule.a[0].min(capsule.b[0]) - radius,
            capsule.a[1].min(capsule.b[1]) - radius,
            capsule.a[2].min(capsule.b[2]) - radius,
        ];
        let hi = [
            capsule.a[0].max(capsule.b[0]) + radius,
            capsule.a[1].max(capsule.b[1]) + radius,
            capsule.a[2].max(capsule.b[2]) + radius,
        ];
        let axis = [
            capsule.b[0] - capsule.a[0],
            capsule.b[1] - capsule.a[1],
            capsule.b[2] - capsule.a[2],
        ];
        let length2 = axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2];
        for z in 0..dims[2] {
            let pz = room_min[2] + (z as f32 + 0.5) * cell[2];
            if pz + cell[2] < lo[2] || pz - cell[2] > hi[2] {
                continue;
            }
            for y in 0..dims[1] {
                let py = room_min[1] + (y as f32 + 0.5) * cell[1];
                if py + cell[1] < lo[1] || py - cell[1] > hi[1] {
                    continue;
                }
                for x in 0..dims[0] {
                    let px = room_min[0] + (x as f32 + 0.5) * cell[0];
                    if px + cell[0] < lo[0] || px - cell[0] > hi[0] {
                        continue;
                    }
                    let to_point = [px - capsule.a[0], py - capsule.a[1], pz - capsule.a[2]];
                    let t = if length2 > 1.0e-12 {
                        ((to_point[0] * axis[0] + to_point[1] * axis[1] + to_point[2] * axis[2])
                            / length2)
                            .clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let closest = [
                        capsule.a[0] + axis[0] * t,
                        capsule.a[1] + axis[1] * t,
                        capsule.a[2] + axis[2] * t,
                    ];
                    let distance = ((px - closest[0]).powi(2)
                        + (py - closest[1]).powi(2)
                        + (pz - closest[2]).powi(2))
                    .sqrt();
                    // A(x) is the boundary form, not the volume: splat the
                    // shell around the primitive, as the mesh splat hits its
                    // surface triangles.
                    // One surface-cell shell, the same coverage as the mesh's
                    // rasterized free cells.
                    if distance < radius || (distance - radius).abs() > 0.5 * cell[1] {
                        continue;
                    }
                    let index = ((z * dims[1] + y) * dims[0] + x) * 4;
                    for axis_index in 0..3 {
                        bytes[index + axis_index] =
                            (capsule.material.albedo[axis_index].clamp(0.0, 1.0) * 255.0).round()
                                as u8;
                    }
                    bytes[index + 3] = 255;
                }
            }
        }
    }
}

/// Local chart-GI coverage: zero at the chart edge, one in the interior. This
/// is the same law as the shader's `smoothstep(0, FIELD_EDGE, edge)`.
pub fn chart_gi_weight(edge: f32) -> f32 {
    smoothstep(0.0, CHART_EDGE_MARGIN, edge)
}

/// The §12.4 local correction. At the chart edge the weight is zero, so the
/// output is exactly the global field; there is no double count or seam.
pub fn chart_gi_mix(global: f32, local: f32, edge: f32) -> f32 {
    global + chart_gi_weight(edge) * (local - global)
}

/// Build the one GI support field for the harness: free space `1`, wall `0`,
/// aperture `2`. This is the first slice of `FieldSupport`; the full version
/// derives occupancy from the structural complex instead of the room AABBs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GiBrickStats {
    pub active_bricks: usize,
    pub total_bricks: usize,
    /// Candidate bricks evicted by the 256-brick sparse atlas budget.
    pub dropped_bricks: usize,
    pub active_probes: usize,
    pub dense_probes: usize,
    pub dense_bytes: usize,
    pub sparse_bytes: usize,
}

/// Compact the support field into active GI bricks. The table is the
/// `Brick3Field`-style active set; it is a projection of the one support field,
/// not a per-room partition. `sparse_bytes` models four RGBA8 volumes at the
/// active probes plus the R32 index; the 4-room scene is the measured
/// break-even case.
pub fn build_gi_brick_table(support: &[u8], dims: [usize; 3]) -> (Vec<[u32; 3]>, GiBrickStats) {
    let bricks = [
        dims[0].div_ceil(GI_BRICK_DIMS[0]),
        dims[1].div_ceil(GI_BRICK_DIMS[1]),
        dims[2].div_ceil(GI_BRICK_DIMS[2]),
    ];
    let mut active = Vec::new();
    for bz in 0..bricks[2] {
        for by in 0..bricks[1] {
            for bx in 0..bricks[0] {
                let mut hit = false;
                'brick: for z in 0..GI_BRICK_DIMS[2] {
                    for y in 0..GI_BRICK_DIMS[1] {
                        for x in 0..GI_BRICK_DIMS[0] {
                            let gx = bx * GI_BRICK_DIMS[0] + x;
                            let gy = by * GI_BRICK_DIMS[1] + y;
                            let gz = bz * GI_BRICK_DIMS[2] + z;
                            if gx < dims[0]
                                && gy < dims[1]
                                && gz < dims[2]
                                && support[(gz * dims[1] + gy) * dims[0] + gx] != 0
                            {
                                hit = true;
                                break 'brick;
                            }
                        }
                    }
                }
                if hit {
                    active.push([bx as u32, by as u32, bz as u32]);
                }
            }
        }
    }
    let total_bricks = bricks.iter().product::<usize>();
    let active_bricks = active.len();
    let active_probes = active_bricks * GI_BRICK_DIMS.iter().product::<usize>();
    let dense_probes = dims.iter().product::<usize>();
    let index_bytes = total_bricks * 4;
    let dense_bytes = dense_probes * 4 * 4;
    let sparse_bytes = active_probes * GI_VOLUME_BYTES + index_bytes + active_bricks * 12;
    (
        active,
        GiBrickStats {
            active_bricks,
            total_bricks,
            dropped_bricks: 0,
            active_probes,
            dense_probes,
            dense_bytes,
            sparse_bytes,
        },
    )
}

/// World-space centre of a 4³ GI brick. The page filter uses this point, not a
/// room id.
pub fn gi_brick_center(
    brick: [u32; 3],
    dims: [usize; 3],
    room_min: [f32; 3],
    room_max: [f32; 3],
) -> [f32; 3] {
    [
        room_min[0]
            + (brick[0] as f32 * GI_BRICK_DIMS[0] as f32 + 2.0) / dims[0] as f32
                * (room_max[0] - room_min[0]),
        room_min[1]
            + (brick[1] as f32 * GI_BRICK_DIMS[1] as f32 + 2.0) / dims[1] as f32
                * (room_max[1] - room_min[1]),
        room_min[2]
            + (brick[2] as f32 * GI_BRICK_DIMS[2] as f32 + 2.0) / dims[2] as f32
                * (room_max[2] - room_min[2]),
    ]
}

/// Keep resident and stale page bricks; drop `Unknown` pages. The sparse atlas
/// is a page projection, not a per-room partition.
pub fn filter_gi_bricks_by_pages(
    table: Vec<[u32; 3]>,
    dims: [usize; 3],
    room_min: [f32; 3],
    room_max: [f32; 3],
    snapshot: &PageSnapshot,
) -> Vec<[u32; 3]> {
    table
        .into_iter()
        .filter(|brick| {
            let center = gi_brick_center(*brick, dims, room_min, room_max);
            if snapshot.state_at(center) == PageState::Unknown {
                return false;
            }
            match snapshot.lod_at(center) {
                PageLod::Near => true,
                PageLod::Mid => (brick[0] + brick[2]) % 2 == 0,
                PageLod::Far => false,
            }
        })
        .collect()
}

/// Brick-grid index for the sparse GI atlas. `0` is inactive; `slot + 1` is
/// the atlas slot. The index is the fragment/cascade lookup, not a room map.
pub fn build_gi_brick_index(table: &[[u32; 3]], dims: [usize; 3]) -> ([usize; 3], Vec<u16>) {
    let bricks = [
        dims[0].div_ceil(GI_BRICK_DIMS[0]),
        dims[1].div_ceil(GI_BRICK_DIMS[1]),
        dims[2].div_ceil(GI_BRICK_DIMS[2]),
    ];
    let mut index = vec![0u16; bricks.iter().product::<usize>()];
    for (slot, brick) in table.iter().enumerate() {
        let offset =
            (brick[2] as usize * bricks[1] + brick[1] as usize) * bricks[0] + brick[0] as usize;
        index[offset] = (slot + 1) as u16;
    }
    (bricks, index)
}

/// Compact the dense GI albedo into the active-brick atlas. Inactive cells in a
/// brick are zero; the index never addresses them.
pub fn compact_gi_albedo(dense: &[u8], table: &[[u32; 3]], dims: [usize; 3]) -> Vec<u8> {
    let mut atlas = vec![0u8; GI_ATLAS_DIMS.iter().product::<usize>() * 4];
    for (slot, brick) in table.iter().enumerate() {
        let s = slot;
        let sx = s % GI_ATLAS_SLOTS[0];
        let sy = (s / GI_ATLAS_SLOTS[0]) % GI_ATLAS_SLOTS[1];
        let sz = s / (GI_ATLAS_SLOTS[0] * GI_ATLAS_SLOTS[1]);
        for z in 0..GI_BRICK_DIMS[2] {
            for y in 0..GI_BRICK_DIMS[1] {
                for x in 0..GI_BRICK_DIMS[0] {
                    let gx = brick[0] as usize * GI_BRICK_DIMS[0] + x;
                    let gy = brick[1] as usize * GI_BRICK_DIMS[1] + y;
                    let gz = brick[2] as usize * GI_BRICK_DIMS[2] + z;
                    let source = if gx < dims[0] && gy < dims[1] && gz < dims[2] {
                        (gz * dims[1] + gy) * dims[0] + gx
                    } else {
                        usize::MAX
                    };
                    let ax = sx * GI_BRICK_DIMS[0] + x;
                    let ay = sy * GI_BRICK_DIMS[1] + y;
                    let az = sz * GI_BRICK_DIMS[2] + z;
                    let target = ((az * GI_ATLAS_DIMS[1] + ay) * GI_ATLAS_DIMS[0] + ax) * 4;
                    for axis in 0..4 {
                        atlas[target + axis] = if source == usize::MAX {
                            0
                        } else {
                            dense[source * 4 + axis]
                        };
                    }
                }
            }
        }
    }
    atlas
}

pub struct SupportSpec<'a> {
    pub room_min: [f32; 3],
    pub room_max: [f32; 3],
    pub sectors: &'a [([f32; 3], [f32; 3])],
    pub portals: &'a [Portal],
    pub side_room: Option<([f32; 3], [f32; 3])>,
    pub legacy_portal: Option<([f32; 3], [f32; 3])>,
    pub dims: [usize; 3],
    pub enabled: bool,
    pub aperture: bool,
    pub apertures: &'a [([f32; 3], [f32; 3])],
    pub fractional_apertures: &'a [([f32; 3], [f32; 3], f32)],
}

pub fn build_gi_support(spec: SupportSpec<'_>) -> (Vec<u8>, [usize; 3], Vec<f32>) {
    let SupportSpec {
        room_min,
        room_max,
        sectors,
        portals,
        side_room,
        legacy_portal,
        dims,
        enabled,
        aperture: portal_aperture,
        apertures,
        fractional_apertures,
    } = spec;

    let legacy_sectors;
    let sectors = if sectors.is_empty() {
        if let Some((side_min, side_max)) = side_room {
            legacy_sectors = vec![
                (room_min, [room_max[0], room_max[1], side_min[2]]),
                (side_min, side_max),
            ];
            legacy_sectors.as_slice()
        } else {
            &[]
        }
    } else {
        sectors
    };
    let legacy_portals;
    let portals = if portals.is_empty() {
        if let Some((min, max)) = legacy_portal {
            legacy_portals = vec![Portal {
                min,
                max,
                openness: 1.0,
                axis: PortalAxis::Z,
            }];
            legacy_portals.as_slice()
        } else {
            &[]
        }
    } else {
        portals
    };
    let mut cells = vec![if sectors.is_empty() { 1u8 } else { 0u8 }; dims[0] * dims[1] * dims[2]];
    let mut aperture =
        vec![if sectors.is_empty() { 1.0f32 } else { 0.0f32 }; dims[0] * dims[1] * dims[2]];
    let cell = [
        (room_max[0] - room_min[0]) / dims[0] as f32,
        (room_max[1] - room_min[1]) / dims[1] as f32,
        (room_max[2] - room_min[2]) / dims[2] as f32,
    ];
    let wall_layer = [cell[0] * 0.55, cell[1] * 0.55, cell[2] * 0.55];
    for z in 0..dims[2] {
        for y in 0..dims[1] {
            for x in 0..dims[0] {
                let p = [
                    room_min[0] + (x as f32 + 0.5) / dims[0] as f32 * (room_max[0] - room_min[0]),
                    room_min[1] + (y as f32 + 0.5) / dims[1] as f32 * (room_max[1] - room_min[1]),
                    room_min[2] + (z as f32 + 0.5) / dims[2] as f32 * (room_max[2] - room_min[2]),
                ];
                let index = (z * dims[1] + y) * dims[0] + x;
                if !sectors.is_empty()
                    && !sectors.iter().any(|(min, max)| {
                        (0..3).all(|axis| p[axis] >= min[axis] && p[axis] <= max[axis])
                    })
                {
                    cells[index] = 0;
                    aperture[index] = 0.0;
                    continue;
                }
                cells[index] = 1;
                aperture[index] = 1.0;
            }
        }
    }
    if enabled {
        for z in 0..dims[2] {
            for y in 0..dims[1] {
                for x in 0..dims[0] {
                    let p = [
                        room_min[0]
                            + (x as f32 + 0.5) / dims[0] as f32 * (room_max[0] - room_min[0]),
                        room_min[1]
                            + (y as f32 + 0.5) / dims[1] as f32 * (room_max[1] - room_min[1]),
                        room_min[2]
                            + (z as f32 + 0.5) / dims[2] as f32 * (room_max[2] - room_min[2]),
                    ];
                    let mut on_plane = false;
                    let mut open = false;
                    for portal in portals {
                        let axis = portal.axis as usize;
                        if (p[axis] - portal.min[axis]).abs() > wall_layer[axis] {
                            continue;
                        }
                        on_plane = true;
                        let (tangent_a, tangent_b) = match axis {
                            0 => (2usize, 1usize),
                            1 => (0, 2),
                            _ => (0, 1),
                        };
                        let open_min = portal.min[tangent_a]
                            + (1.0 - portal.openness.clamp(0.0, 1.0))
                                * (portal.max[tangent_a] - portal.min[tangent_a]);
                        if portal_aperture
                            && portal.openness > 0.0
                            && p[tangent_a] >= open_min
                            && p[tangent_a] <= portal.max[tangent_a]
                            && p[tangent_b] >= portal.min[tangent_b]
                            && p[tangent_b] <= portal.max[tangent_b]
                        {
                            open = true;
                            break;
                        }
                    }
                    if on_plane {
                        let index = (z * dims[1] + y) * dims[0] + x;
                        cells[index] = if open { 2 } else { 0 };
                        aperture[index] = if open { 1.0 } else { 0.0 };
                    }
                }
            }
        }
    }
    if !apertures.is_empty() {
        for z in 0..dims[2] {
            for y in 0..dims[1] {
                for x in 0..dims[0] {
                    let p = [
                        room_min[0]
                            + (x as f32 + 0.5) / dims[0] as f32 * (room_max[0] - room_min[0]),
                        room_min[1]
                            + (y as f32 + 0.5) / dims[1] as f32 * (room_max[1] - room_min[1]),
                        room_min[2]
                            + (z as f32 + 0.5) / dims[2] as f32 * (room_max[2] - room_min[2]),
                    ];
                    let mut fraction = 0.0f32;
                    for (min, max) in apertures {
                        if !(0..3).all(|axis| p[axis] >= min[axis] && p[axis] <= max[axis]) {
                            continue;
                        }
                        let extent = [max[0] - min[0], max[1] - min[1], max[2] - min[2]];
                        let normal = (0..3)
                            .min_by(|a, b| extent[*a].total_cmp(&extent[*b]))
                            .unwrap_or(2);
                        let mut area = 1.0f32;
                        for axis in 0..3 {
                            if axis == normal {
                                continue;
                            }
                            let cell_size = (room_max[axis] - room_min[axis]) / dims[axis] as f32;
                            let low = (p[axis] - cell_size * 0.5).max(min[axis]);
                            let high = (p[axis] + cell_size * 0.5).min(max[axis]);
                            area *= (high - low).max(0.0) / cell_size.max(1.0e-6);
                        }
                        fraction = fraction.max(area.clamp(0.0, 1.0));
                    }
                    if fraction > 0.0 {
                        let index = (z * dims[1] + y) * dims[0] + x;
                        cells[index] = 2;
                        aperture[index] = fraction.clamp(0.0, 1.0);
                    }
                }
            }
        }
    }
    for (min, max, fraction) in fractional_apertures {
        let fraction = fraction.clamp(0.0, 1.0);
        for z in 0..dims[2] {
            for y in 0..dims[1] {
                for x in 0..dims[0] {
                    let p = [
                        room_min[0]
                            + (x as f32 + 0.5) / dims[0] as f32 * (room_max[0] - room_min[0]),
                        room_min[1]
                            + (y as f32 + 0.5) / dims[1] as f32 * (room_max[1] - room_min[1]),
                        room_min[2]
                            + (z as f32 + 0.5) / dims[2] as f32 * (room_max[2] - room_min[2]),
                    ];
                    if (0..3).all(|axis| p[axis] >= min[axis] && p[axis] <= max[axis]) {
                        let index = (z * dims[1] + y) * dims[0] + x;
                        cells[index] = 2;
                        aperture[index] = fraction;
                    }
                }
            }
        }
    }
    let mut counts = [0usize; 3];
    for &value in &cells {
        match value {
            0 => counts[2] += 1,
            2 => counts[1] += 1,
            _ => counts[0] += 1,
        }
    }
    (cells, counts, aperture)
}

/// An internal panel is a distinction, not air. A flat panel marks the one
/// cell its thin plane crosses solid, leaving a free cell on each side; a panel
/// on the sector shell is already the sector boundary. This is the support
/// face of the two-sided boundary the albedo field shades.
pub fn mark_panel_distinctions(
    cells: &mut [u8],
    aperture: &mut [f32],
    panels: &[Panel],
    room_min: [f32; 3],
    room_max: [f32; 3],
    dims: [usize; 3],
    sectors: &[([f32; 3], [f32; 3])],
) {
    let total = dims[0] * dims[1] * dims[2];
    if panels.is_empty() || cells.len() != total {
        return;
    }
    let cell = [
        (room_max[0] - room_min[0]) / dims[0] as f32,
        (room_max[1] - room_min[1]) / dims[1] as f32,
        (room_max[2] - room_min[2]) / dims[2] as f32,
    ];
    for panel in panels {
        let size = [
            panel.max[0] - panel.min[0],
            panel.max[1] - panel.min[1],
            panel.max[2] - panel.min[2],
        ];
        let thin = (0..3)
            .min_by(|a, b| size[*a].total_cmp(&size[*b]))
            .unwrap_or(2);
        let flat = size[thin] <= 0.25 * size.iter().copied().fold(0.0, f32::max).max(1.0e-4);
        let plane = (panel.min[thin] + panel.max[thin]) * 0.5;
        if flat
            && sectors.iter().any(|(min, max)| {
                (plane - min[thin]).abs() <= cell[thin] * 0.5
                    || (plane - max[thin]).abs() <= cell[thin] * 0.5
            })
        {
            // The shell is the sector boundary; it is already solid.
            continue;
        }
        let plane_cell = ((plane - room_min[thin]) / cell[thin]).floor() as isize;
        if plane_cell < 0 || plane_cell >= dims[thin] as isize {
            continue;
        }
        for z in 0..dims[2] {
            for y in 0..dims[1] {
                for x in 0..dims[0] {
                    let p = [
                        room_min[0]
                            + (x as f32 + 0.5) / dims[0] as f32 * (room_max[0] - room_min[0]),
                        room_min[1]
                            + (y as f32 + 0.5) / dims[1] as f32 * (room_max[1] - room_min[1]),
                        room_min[2]
                            + (z as f32 + 0.5) / dims[2] as f32 * (room_max[2] - room_min[2]),
                    ];
                    let tangent = (0..3).all(|axis| {
                        axis == thin || (p[axis] >= panel.min[axis] && p[axis] <= panel.max[axis])
                    });
                    let inside = if flat {
                        [x, y, z][thin] as isize == plane_cell && tangent
                    } else {
                        (0..3).all(|axis| p[axis] >= panel.min[axis] && p[axis] <= panel.max[axis])
                    };
                    if inside {
                        let index = (z * dims[1] + y) * dims[0] + x;
                        cells[index] = 0;
                        if index < aperture.len() {
                            aperture[index] = 0.0;
                        }
                    }
                }
            }
        }
    }
}

fn scene_portals(scene: &RoomScene) -> Vec<Portal> {
    let mut portals = scene.portals.clone();
    if portals.is_empty()
        && let Some((min, max)) = scene.portal
    {
        portals.push(Portal {
            min,
            max,
            openness: 1.0,
            axis: PortalAxis::Z,
        });
    }
    portals
}

/// Cache one open fraction per portal from the one support's aperture. The
/// shader keeps the exact plane/bounds crossing and reads this scalar; it does
/// not sample the aperture per light crossing.
pub fn portal_aperture_fractions(
    portals: &[Portal],
    aperture: &[f32],
    support: &[u8],
    room_min: [f32; 3],
    room_max: [f32; 3],
    dims: [usize; 3],
) -> [f32; MAX_PORTALS] {
    let mut fractions = [0.0f32; MAX_PORTALS];
    let total = dims[0] * dims[1] * dims[2];
    if total == 0 || (aperture.len() < total && support.len() < total) {
        return fractions;
    }
    let cell = [
        (room_max[0] - room_min[0]) / dims[0] as f32,
        (room_max[1] - room_min[1]) / dims[1] as f32,
        (room_max[2] - room_min[2]) / dims[2] as f32,
    ];
    for (index, portal) in portals.iter().take(MAX_PORTALS).enumerate() {
        let axis = portal.axis as usize;
        let ta = (axis + 1) % 3;
        let tb = (axis + 2) % 3;
        let plane_cell = ((portal.min[axis] - room_min[axis]) / cell[axis]).floor();
        if plane_cell < 0.0 || plane_cell >= dims[axis] as f32 {
            continue;
        }
        let mut sum = 0.0f32;
        let mut count = 0.0f32;
        for b in 0..dims[tb] {
            for a in 0..dims[ta] {
                let p_ta = room_min[ta]
                    + (a as f32 + 0.5) / dims[ta] as f32 * (room_max[ta] - room_min[ta]);
                let p_tb = room_min[tb]
                    + (b as f32 + 0.5) / dims[tb] as f32 * (room_max[tb] - room_min[tb]);
                if p_ta < portal.min[ta]
                    || p_ta > portal.max[ta]
                    || p_tb < portal.min[tb]
                    || p_tb > portal.max[tb]
                {
                    continue;
                }
                let mut c = [0usize; 3];
                c[axis] = plane_cell as usize;
                c[ta] = a;
                c[tb] = b;
                let i = (c[2] * dims[1] + c[1]) * dims[0] + c[0];
                let value = if i < aperture.len() {
                    aperture[i]
                } else if support[i] != 0 {
                    1.0
                } else {
                    0.0
                };
                sum += value.clamp(0.0, 1.0);
                count += 1.0;
            }
        }
        if count > 0.0 {
            fractions[index] = (sum / count).clamp(0.0, 1.0);
        }
    }
    fractions
}

pub fn gi_support_counts(cells: &[u8]) -> [usize; 3] {
    let mut counts = [0usize; 3];
    for &value in cells {
        match value {
            0 => counts[2] += 1,
            2 => counts[1] += 1,
            _ => counts[0] += 1,
        }
    }
    counts
}

/// Pack the 3³ support relation into one `u32` per cell: bits 0..26 are the
/// active neighbours in `(dz+1)*9 + (dy+1)*3 + (dx+1)` order; bit 27 is the
/// current cell. This is the one-field support graph the cascade reads.
fn hash_mix(hash: &mut u64, value: u64) {
    *hash ^= value;
    *hash = hash.wrapping_mul(1099511628211);
}

fn hash_f32(hash: &mut u64, value: f32) {
    hash_mix(hash, u64::from(value.to_bits()));
}

/// Expand a coarse support/aperture record into the sub-cell aperture grid.
/// Each coarse cell's value is replicated to its sub-cells; the renderer's
/// holon path replaces this with the pack's fine projection.
pub fn expand_aperture_sub(
    support: &[u8],
    aperture: &[f32],
    dims: [usize; 3],
    sub: usize,
) -> Vec<f32> {
    let sub_dims = [dims[0] * sub, dims[1] * sub, dims[2] * sub];
    let mut out = vec![0.0f32; sub_dims[0] * sub_dims[1] * sub_dims[2]];
    for z in 0..dims[2] {
        for y in 0..dims[1] {
            for x in 0..dims[0] {
                let index = (z * dims[1] + y) * dims[0] + x;
                let value = if support.get(index).copied().unwrap_or(0) == 0 {
                    0.0
                } else {
                    aperture.get(index).copied().unwrap_or(1.0).clamp(0.0, 1.0)
                };
                for sz in 0..sub {
                    for sy in 0..sub {
                        for sx in 0..sub {
                            let fx = x * sub + sx;
                            let fy = y * sub + sy;
                            let fz = z * sub + sz;
                            out[(fz * sub_dims[1] + fy) * sub_dims[0] + fx] = value;
                        }
                    }
                }
            }
        }
    }
    out
}

/// Boundary transmission between a coarse cell and its 3x3x3 neighbor from the
/// shared sub-cell aperture grid. Four rays across the coupling patch sample
/// four points between the coarse cell centres through the sub-cell record;
/// each ray's minimum is its path transmission and the four are averaged. The
/// result is the open fraction of the face path, not a cell-scale scalar.
/// Mirrors `boundary_transmission` in `gi_cascade.wgsl`.
pub fn aperture_transmission_between(
    aperture_sub: &[f32],
    dims: [usize; 3],
    sub: usize,
    cell: [usize; 3],
    offset: [i32; 3],
) -> f32 {
    let sub_dims = [dims[0] * sub, dims[1] * sub, dims[2] * sub];
    if sub == 0 || aperture_sub.len() != sub_dims[0] * sub_dims[1] * sub_dims[2] {
        return 1.0;
    }
    for axis in 0..3 {
        let n = cell[axis] as i32 + offset[axis];
        if n < 0 || n >= dims[axis] as i32 {
            return 0.0;
        }
    }
    if offset == [0, 0, 0] {
        let mut coord = [0usize; 3];
        for axis in 0..3 {
            let fine = (cell[axis] as f32 + 0.5) * sub as f32;
            coord[axis] = (fine.floor() as i32).clamp(0, sub_dims[axis] as i32 - 1) as usize;
        }
        return aperture_sub[(coord[2] * sub_dims[1] + coord[1]) * sub_dims[0] + coord[0]];
    }
    // The two patch axes are the zero-offset axes first, then lowest active axis.
    let zeros: Vec<usize> = (0..3).filter(|&axis| offset[axis] == 0).collect();
    let active: Vec<usize> = (0..3).filter(|&axis| offset[axis] != 0).collect();
    let patch = match zeros.len() {
        0 => [0usize, 1usize],
        1 => [zeros[0], active[0]],
        _ => [zeros[0], zeros[1]],
    };
    let mut total = 0.0f32;
    for ray in 0..4 {
        let mut lateral = [0.0f32; 3];
        lateral[patch[0]] = if ray & 1 == 0 { -0.25 } else { 0.25 };
        lateral[patch[1]] = if ray & 2 == 0 { -0.25 } else { 0.25 };
        let mut path = 1.0f32;
        for sample in 0..4 {
            let t = (sample as f32 + 0.5) * 0.25;
            let mut coord = [0usize; 3];
            for axis in 0..3 {
                let fine = (cell[axis] as f32
                    + 0.5
                    + lateral[axis]
                    + offset[axis] as f32 * t)
                    * sub as f32;
                let index = fine.floor() as i32;
                coord[axis] = index.clamp(0, sub_dims[axis] as i32 - 1) as usize;
            }
            let value =
                aperture_sub[(coord[2] * sub_dims[1] + coord[1]) * sub_dims[0] + coord[0]];
            path = path.min(value);
        }
        total += path;
    }
    total * 0.25
}

pub fn build_gi_support_mask(support: &[u8], dims: [usize; 3]) -> Vec<u32> {
    let mut mask = vec![0u32; support.len()];
    for z in 0..dims[2] {
        for y in 0..dims[1] {
            for x in 0..dims[0] {
                let index = (z * dims[1] + y) * dims[0] + x;
                if support[index] == 0 {
                    continue;
                }
                let mut bits = 1u32 << 27;
                for dz in -1i32..=1 {
                    for dy in -1i32..=1 {
                        for dx in -1i32..=1 {
                            let nx = x as i32 + dx;
                            let ny = y as i32 + dy;
                            let nz = z as i32 + dz;
                            if nx < 0
                                || ny < 0
                                || nz < 0
                                || nx >= dims[0] as i32
                                || ny >= dims[1] as i32
                                || nz >= dims[2] as i32
                            {
                                continue;
                            }
                            let neighbor =
                                (nz as usize * dims[1] + ny as usize) * dims[0] + nx as usize;
                            if support[neighbor] != 0 {
                                bits |= 1u32 << ((dz + 1) * 9 + (dy + 1) * 3 + (dx + 1));
                            }
                        }
                    }
                }
                mask[index] = bits;
            }
        }
    }
    mask
}

fn point_triangle_dist_sq(p: [f32; 3], a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> f32 {
    let sub = |x: [f32; 3], y: [f32; 3]| [x[0] - y[0], x[1] - y[1], x[2] - y[2]];
    let dot = |x: [f32; 3], y: [f32; 3]| x[0] * y[0] + x[1] * y[1] + x[2] * y[2];
    let ab = sub(b, a);
    let ac = sub(c, a);
    let ap = sub(p, a);
    let d1 = dot(ab, ap);
    let d2 = dot(ac, ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return dot(ap, ap);
    }
    let bp = sub(p, b);
    let d3 = dot(ab, bp);
    let d4 = dot(ac, bp);
    if d3 >= 0.0 && d4 <= d3 {
        return dot(bp, bp);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        let q = [a[0] + ab[0] * v, a[1] + ab[1] * v, a[2] + ab[2] * v];
        let d = sub(p, q);
        return dot(d, d);
    }
    let cp = sub(p, c);
    let d5 = dot(ab, cp);
    let d6 = dot(ac, cp);
    if d6 >= 0.0 && d5 <= d6 {
        return dot(cp, cp);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        let q = [a[0] + ac[0] * w, a[1] + ac[1] * w, a[2] + ac[2] * w];
        let d = sub(p, q);
        return dot(d, d);
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        let bc = sub(c, b);
        let q = [b[0] + bc[0] * w, b[1] + bc[1] * w, b[2] + bc[2] * w];
        let d = sub(p, q);
        return dot(d, d);
    }
    let denom = 1.0 / (va + vb + vc);
    let v = vb * denom;
    let w = vc * denom;
    let q = [
        a[0] + ab[0] * v + ac[0] * w,
        a[1] + ab[1] * v + ac[1] * w,
        a[2] + ab[2] * v + ac[2] * w,
    ];
    let d = sub(p, q);
    dot(d, d)
}

fn point_segment_dist_sq(p: [f32; 3], a: [f32; 3], b: [f32; 3]) -> f32 {
    let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let ap = [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
    let denom = ab[0] * ab[0] + ab[1] * ab[1] + ab[2] * ab[2];
    if denom <= 1.0e-12 {
        return ap[0] * ap[0] + ap[1] * ap[1] + ap[2] * ap[2];
    }
    let t = ((ap[0] * ab[0] + ap[1] * ab[1] + ap[2] * ab[2]) / denom).clamp(0.0, 1.0);
    let q = [a[0] + ab[0] * t, a[1] + ab[1] * t, a[2] + ab[2] * t];
    let d = [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
    d[0] * d[0] + d[1] * d[1] + d[2] * d[2]
}

/// Stamp opaque, non-emissive dynamic triangles (`DynamicPiece` — doors, oak
/// beams, pilasters, crates, masonry, debris, cloth, actors) and solid capsules
/// into the single `APERTURE_SUB^3` `gi_aperture` sub-grid. Both `gi_cascade`
/// propagation and `ambient_field` cone occlusion read this one volume, so
/// every dynamic object automatically blocks GI flux and casts grounded
/// shadows with zero shadow rays and zero per-object registries.
pub fn stamp_dynamic_aperture_sub(
    aperture_sub: &mut [f32],
    sub_dims: [usize; 3],
    room_min: [f32; 3],
    room_max: [f32; 3],
    pieces: &[crate::field_scene::DynamicPiece],
    capsules: &[Capsule],
) {
    let total = sub_dims[0] * sub_dims[1] * sub_dims[2];
    if total == 0 || aperture_sub.len() != total {
        return;
    }
    let ext = [
        (room_max[0] - room_min[0]).max(1.0e-5),
        (room_max[1] - room_min[1]).max(1.0e-5),
        (room_max[2] - room_min[2]).max(1.0e-5),
    ];
    let step = [
        ext[0] / sub_dims[0] as f32,
        ext[1] / sub_dims[1] as f32,
        ext[2] / sub_dims[2] as f32,
    ];
    let min_step = step[0].min(step[1]).min(step[2]).max(1.0e-4);
    let tri_margin = 0.55 * min_step;
    let tri_margin_sq = tri_margin * tri_margin;
    let cap_margin = 0.35 * min_step;

    let idx_range = |lo: [f32; 3], hi: [f32; 3]| -> Option<([usize; 3], [usize; 3])> {
        let mut a = [0usize; 3];
        let mut b = [0usize; 3];
        for axis in 0..3 {
            let i0 = ((lo[axis] - room_min[axis]) / step[axis]).floor() as i64;
            let i1 = ((hi[axis] - room_min[axis]) / step[axis]).floor() as i64;
            if i1 < 0 || i0 >= sub_dims[axis] as i64 {
                return None;
            }
            a[axis] = i0.max(0) as usize;
            b[axis] = i1.min(sub_dims[axis] as i64 - 1) as usize;
            if a[axis] > b[axis] {
                return None;
            }
        }
        Some((a, b))
    };

    for piece in pieces {
        for tri in &piece.triangles {
            // Skip emissive sources and transmissive glass.
            if tri.albedo[3] > 0.0 || tri.p2[3] <= -1.5 {
                continue;
            }
            let p0 = [tri.p0[0], tri.p0[1], tri.p0[2]];
            let p1 = [tri.p1[0], tri.p1[1], tri.p1[2]];
            let p2 = [tri.p2[0], tri.p2[1], tri.p2[2]];
            let lo = [
                p0[0].min(p1[0]).min(p2[0]) - tri_margin,
                p0[1].min(p1[1]).min(p2[1]) - tri_margin,
                p0[2].min(p1[2]).min(p2[2]) - tri_margin,
            ];
            let hi = [
                p0[0].max(p1[0]).max(p2[0]) + tri_margin,
                p0[1].max(p1[1]).max(p2[1]) + tri_margin,
                p0[2].max(p1[2]).max(p2[2]) + tri_margin,
            ];
            let Some((ia, ib)) = idx_range(lo, hi) else {
                continue;
            };
            // Fast plane-distance reject before closest-point test.
            let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
            let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
            let n = [
                e1[1] * e2[2] - e1[2] * e2[1],
                e1[2] * e2[0] - e1[0] * e2[2],
                e1[0] * e2[1] - e1[1] * e2[0],
            ];
            let n_len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            if n_len <= 1.0e-10 {
                continue;
            }
            let plane_d = (n[0] * p0[0] + n[1] * p0[1] + n[2] * p0[2]) / n_len;
            for iz in ia[2]..=ib[2] {
                let cz = room_min[2] + (iz as f32 + 0.5) * step[2];
                for iy in ia[1]..=ib[1] {
                    let cy = room_min[1] + (iy as f32 + 0.5) * step[1];
                    for ix in ia[0]..=ib[0] {
                        let cx = room_min[0] + (ix as f32 + 0.5) * step[0];
                        let plane_dist = ((n[0] * cx + n[1] * cy + n[2] * cz) / n_len - plane_d).abs();
                        if plane_dist > tri_margin {
                            continue;
                        }
                        let center = [cx, cy, cz];
                        if point_triangle_dist_sq(center, p0, p1, p2) <= tri_margin_sq {
                            let idx = (iz * sub_dims[1] + iy) * sub_dims[0] + ix;
                            aperture_sub[idx] = 0.0;
                        }
                    }
                }
            }
        }
    }

    for cap in capsules {
        if cap.material.emission > 0.0 || cap.radius < 0.035 {
            continue;
        }
        let r = cap.radius + cap_margin;
        let r_sq = r * r;
        let lo = [
            cap.a[0].min(cap.b[0]) - r,
            cap.a[1].min(cap.b[1]) - r,
            cap.a[2].min(cap.b[2]) - r,
        ];
        let hi = [
            cap.a[0].max(cap.b[0]) + r,
            cap.a[1].max(cap.b[1]) + r,
            cap.a[2].max(cap.b[2]) + r,
        ];
        let Some((ia, ib)) = idx_range(lo, hi) else {
            continue;
        };
        let open_floor = if cap.radius >= 0.08 { 0.0 } else { 0.30 };
        for iz in ia[2]..=ib[2] {
            let cz = room_min[2] + (iz as f32 + 0.5) * step[2];
            for iy in ia[1]..=ib[1] {
                let cy = room_min[1] + (iy as f32 + 0.5) * step[1];
                for ix in ia[0]..=ib[0] {
                    let cx = room_min[0] + (ix as f32 + 0.5) * step[0];
                    if point_segment_dist_sq([cx, cy, cz], cap.a, cap.b) <= r_sq {
                        let idx = (iz * sub_dims[1] + iy) * sub_dims[0] + ix;
                        if open_floor < aperture_sub[idx] {
                            aperture_sub[idx] = open_floor;
                        }
                    }
                }
            }
        }
    }
}

/// A chart belongs to the page when its support overlaps a page sector. The
/// room is the first sector; the page is the rest (the terrace, the side room).
/// The sun bit is a source relation, not a membership token. A scene with no
/// page sector has no page restriction.
fn chart_in_page(sectors: &[([f32; 3], [f32; 3])], chart: &FieldChart) -> bool {
    if sectors.len() <= 1 {
        return true;
    }
    sectors.iter().skip(1).any(|(min, max)| {
        (0..3).all(|axis| chart.min[axis] <= max[axis] && chart.max[axis] >= min[axis])
    })
}

/// Select the active chart set by priority. The atlas is a bounded cache; the
/// evicted charts fall back to the global field.
pub fn field_chart_order(charts: &[FieldChart]) -> Vec<usize> {
    let mut residency = Residency::new();
    for (index, chart) in charts.iter().enumerate() {
        residency.push(Resident::new(
            ResidentKind::Chart,
            index as u64,
            chart.priority,
            0,
        ));
    }
    residency
        .select(MAX_FIELD_CHARTS)
        .into_iter()
        .map(|resident| resident.key as usize)
        .collect()
}

/// A chart's active source set by support overlap, not by an authored array
/// index. The light's support overlaps the chart when its centre, expanded by
/// its emitting radius, meets the chart bounds. The authored low mask is the
/// fallback for a chart whose support is a point outside every light radius.
pub fn chart_source_words(chart: &FieldChart, lights: &[RoomLight]) -> [u32; 8] {
    let mut words = [0u32; 8];
    for (index, light) in lights.iter().take(256).enumerate() {
        let overlaps = (0..3).all(|axis| {
            light.position[axis] + light.radius >= chart.min[axis]
                && light.position[axis] - light.radius <= chart.max[axis]
        });
        if overlaps {
            words[index / 32] |= 1u32 << (index % 32);
        }
    }
    if words.iter().all(|word| *word == 0) {
        // Bit 31 is the authoring sun sentinel, not a light slot.
        words[0] = chart.sources & 0x7FFF_FFFF;
    }
    words
}

/// The point support's occupancy, bit-packed over the room box. One bit per
/// cell, `words` in x-fastest order. The shader derives the cell dims from the
/// same rule the baker used (`ceil(extent / cell)`), so the field has one
/// description, and it lives in the visibility buffer's sky slot: no second
/// buffer, no second binding.
#[derive(Clone, Debug, PartialEq)]
pub struct Occupancy {
    pub cell: f32,
    pub words: Vec<u32>,
}

/// Per-frame render quality settings. Kept separate from scene geometry so a
/// diagnostic control can disable one transport path without rebuilding it.
#[derive(Clone, Debug, PartialEq)]
pub struct RoomOptions {
    pub caustics: bool,
    pub structural_shadows: bool,
    /// Shadow strata dispatched per frame (1..4). Scene quality/perf choice;
    /// the selected lights are the strongest shadow casters.
    pub shadow_light_budget: u32,
    pub metal_reflections: bool,
    /// Perturb traced metal reflections by the material relief. Default
    /// on (ledger 8.74): measured cost-neutral at demo scale (bench GPU
    /// p50 13.05 vs 13.03 ms) — the historical p95 concern did not
    /// reproduce; the reference path always carried it for the sheen.
    pub relief_reflections: bool,
    pub volumetric: bool,
    /// Diffuse albedo for the GI energy cascade. `0` leaves the direct field.
    pub gi_albedo: f32,
    /// Additive ambient base on the reflectance path. The observed radiance's
    /// achromatic level, carried as the fill. Observed faces bypass it.
    pub ambient: [f32; 3],
    /// High-frequency grain amplitude carried from the observed radiance.
    pub grain: f32,
    /// Relative energy threshold that terminates the GI cascade.
    pub gi_threshold: f32,
    /// Diagnostic gain for the field contribution. `1` is the full frame; `0`
    /// renders the observed/base layer alone for the provenance A/B.
    pub field_gain: f32,
    /// Presentation filter. Disable for exact per-pixel provenance evidence.
    pub fxaa: bool,
    /// Whether the chart GI channel refines the global probe field.
    pub chart_gi: bool,
    /// Diagnostic provenance lens: write local-GI coverage/correction into the
    /// provenance target's blue/alpha channels. Off for product frames.
    pub provenance_gi: bool,
    /// The sky as one emitter in the active set: its constant hemisphere
    /// measure, visited by the same occlusion operator a lamp's delta uses.
    /// Off by default because a page-carried seed already carries the sky it
    /// saw; a reflectance surface is the case that needs it.
    pub sky_emitter: bool,
    /// The point support's occupancy, baked at seed time. When present the sky
    /// emitter marches it instead of casting rays through the triangle mesh.
    pub occupancy: Option<Occupancy>,
    /// Diagnostic lens: render the sky-visibility operator itself, as radiance.
    pub sky_debug: bool,
    /// Whether the GI cascade uses the support field. Disable for the leak A/B.
    pub gi_support: bool,
    /// Whether portal cells are active in the GI support. Disable to isolate
    /// diffuse aperture transport from the direct portal path.
    pub gi_aperture: bool,
    /// Extend the one field beyond the room into the outdoor terrace. The
    /// certified room scenes leave it off; the waterfall opts in. One page,
    /// not a second renderer.
    pub outdoor_page: bool,
    /// An open pavilion/courtyard: do not emit the closed room shell. The
    /// scene's panels and the sky carry the boundary; an extension must not be
    /// sealed inside a second brick box.
    pub no_shell: bool,
    /// The fitted scene is the base: a depth-first seed renders its panels/
    /// capsules, not the observed mesh/density carrier. Observed appearance is
    /// carried as panel/field samples.
    pub scene_base: bool,
    /// Field-chart cascade depth. `0` uses the global cascade; the waterfall
    /// caps it at 2 for the 16^3 page chart. A scene quality/perf choice.
    pub chart_bounces: u32,
    /// Solve chart GI only for charts whose support is in the page (the
    /// sectors beyond the room). The water and gust views cut the room chart
    /// solve; page charts keep it. The sun bit is only a source.
    pub chart_gi_page_only: bool,
    /// Local GI apertures in world space. A breach is a relation in the one
    /// support; this is its cell-resolution projection for the GI probes. It
    /// is not a sector portal and does not change the observed room.
    pub apertures: Vec<([f32; 3], [f32; 3])>,
    /// Fractional support apertures: bounds and the scalar transmission the
    /// direct shadows and GI both read.
    pub fractional_apertures: Vec<([f32; 3], [f32; 3], f32)>,
    /// Store and apply the grade-1 radiance direction moment (dense path).
    pub gi_moment: bool,
    /// The product's resident Field–Region Complex pack. The scene publishes
    /// the same pack it projected its support from; the renderer keeps the
    /// tables for the plane/AO queries without enabling the direct DDA.
    pub holon_pack: Option<std::sync::Arc<rheo_dzog::holon::HolonPack>>,
    /// Project the terrain height form onto the terrain albedo: dust settles
    /// in the concave cells. Off for the A/B; the form is not a pass.
    pub terrain_dust: bool,
    /// Camera exposure before the one filmic display curve. A presentation
    /// parameter, like fov; the field remains linear.
    pub exposure: f32,
    /// Display gain applied after the filmic curve, in LDR space. A scalar before
    /// the curve changes the contrast ratio because the curve is non-linear; this
    /// one scales the encoded image, so mean and spread move together.
    pub display_gain: f32,
    /// Display glare over exposed radiance. The scene target stays linear;
    /// this is a presentation response, not a light or a transport pass.
    pub bloom: bool,
    pub bloom_threshold: f32,
    pub bloom_strength: f32,
    /// Ordered-dither gain for palette presentation. `1` is the authored
    /// default; `0` gives the hard bands of a software-palette game.
    pub dither: f32,
    /// Still-frame supersampling: jitter the primary ray and accumulate while
    /// the camera and scene hold. A camera move resets the run. Presentation,
    /// not transport.
    pub taa: bool,
    pub taa_samples: u32,
    /// Baseboard trim at the wall/floor support boundary. A presentation
    /// projection, off for observed-only levels that carry their own trim.
    pub baseboard: bool,
    /// Project the surface's own relief relation into the normal and crevice
    /// weight. Off for the A/B; no tessellation pass.
    pub surface_relief: bool,
    /// Relief strength, 0 disables. A presentation gain, not transport.
    pub surface_relief_gain: f32,
    /// Diagnostic: shade the observed glass (refraction/absorption). Off for
    /// the base-shade partition; not a product switch.
    pub observed_glass: bool,
    /// Diagnostic: sample the observed texture/lightmap atlas. Off uses the
    /// material mean colour; not a product switch.
    pub textures: bool,
}

impl Default for RoomOptions {
    fn default() -> Self {
        Self {
            caustics: true,
            structural_shadows: true,
            shadow_light_budget: 4,
            metal_reflections: true,
            relief_reflections: true,
            volumetric: true,
            gi_albedo: 0.6,
            ambient: [0.025, 0.025, 0.03],
            grain: 0.0,
            gi_threshold: 0.002,
            field_gain: 1.0,
            fxaa: true,
            chart_gi: true,
            provenance_gi: false,
            sky_emitter: false,
            occupancy: None,
            sky_debug: false,
            gi_support: true,
            gi_aperture: true,
            outdoor_page: false,
            no_shell: false,
            scene_base: false,
            chart_bounces: 0,
            chart_gi_page_only: false,
            apertures: Vec::new(),
            fractional_apertures: Vec::new(),
            gi_moment: false,
            holon_pack: None,
            terrain_dust: true,
            exposure: 0.75,
            display_gain: 1.0,
            bloom: true,
            bloom_threshold: 1.0,
            bloom_strength: 0.35,
            dither: 1.0,
            // Still-frame supersampling is falsified on the edge gate
            // (2.233 vs FXAA 1.804); opt-in experiment only.
            taa: false,
            taa_samples: 8,
            baseboard: false,
            surface_relief: true,
            surface_relief_gain: 1.0,
            observed_glass: true,
            textures: true,
        }
    }
}

/// A local section of the scatter field. The chart is not tied to a light or
/// an object type: it carries a source mask, a priority, and a local medium.
/// The global chart is the coarse fallback; charts are its local refinements.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldChart {
    pub min: [f32; 3],
    pub max: [f32; 3],
    /// Bitmask of source lights; bit `i` enables `lights[i]`. Bit 31 is the
    /// sky/sun source: it lights media outside the room's light set, with the
    /// same one source relation.
    pub sources: u32,
    /// Overlap order. The highest-priority chart containing a sample wins.
    pub priority: f32,
    /// Excess scattering density at the chart centre.
    pub medium_density: f32,
    /// Radius over which the excess density tapers to zero.
    pub medium_radius: f32,
    /// Local scattering albedo.
    pub medium_albedo: [f32; 3],
    /// Local extinction per metre for the view path. It is a separate channel
    /// from the source density: scattering and absorption are not the same
    /// quantity.
    pub medium_extinction: f32,
    /// Project the medium density form onto the local scatter source. Off for
    /// the A/B; the form is not a pass.
    pub medium_form: bool,
    /// The chart's diffuse reflectance. It is one color relation, not a
    /// second material record; the material in the chart's support supplies it
    /// when the chart is authored.
    pub gi_albedo: [f32; 3],
}

/// Maximum number of analytic volumetric dust puffs a local scatter chart
/// carries; the shader loops over at most this many: O(1) in mote count.
pub const MAX_SCATTER_PUFFS: usize = 4;

/// One analytic volumetric dust puff stamped into the local scatter chart.
/// Density is a radial falloff modulated by 3-D noise; no mote geometry exists.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScatterPuff {
    pub center: [f32; 3],
    pub radius: f32,
    pub density: f32,
    pub albedo: [f32; 3],
}

/// Local high-resolution scatter chart. The medium is the scene's global
/// `ParticipatingMedium`; this narrows the field to a thin-geometry region and
/// optionally stamps up to `MAX_SCATTER_PUFFS` analytic dust plumes into it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LocalScatter {
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub puff_count: u32,
    pub puffs: [ScatterPuff; MAX_SCATTER_PUFFS],
}

/// Sphere geometry with a physical material. Opaque, emissive and
/// transmissive spheres use the same primitive.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sphere {
    pub center: [f32; 3],
    pub radius: f32,
    pub material: PhysicalMaterial,
    pub surface: Option<SurfaceDetail>,
}

impl Sphere {
    pub fn validate(&self) -> Result<(), String> {
        if !self.center.iter().all(|value| value.is_finite())
            || !self.radius.is_finite()
            || self.radius <= 0.0
        {
            return Err("sphere geometry is invalid".into());
        }
        self.material.validate()?;
        if let Some(surface) = &self.surface {
            surface.validate()?;
        }
        Ok(())
    }

    /// Stamp this sphere's transmissive medium into an optical field.
    pub fn stamp_medium(&self, field: &mut OpticalField) -> Result<usize, String> {
        self.validate()?;
        if self.material.transmission <= 0.0 || self.material.density <= 0.0 {
            return Ok(0);
        }
        field.stamp_sphere(
            self.center,
            self.radius,
            self.material.absorption,
            self.material.density,
            self.surface,
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelKind {
    Wood,
    Cloth,
    Plain,
    Brick,
}

impl PanelKind {
    fn pattern(self) -> u32 {
        match self {
            Self::Wood => 0,
            Self::Cloth => 1,
            Self::Plain => 2,
            Self::Brick => 3,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Panel {
    pub min: [f32; 3],
    pub max: [f32; 3],
    /// The one material record; appearance pattern, optics, and emission are
    /// its projections.
    pub material: MaterialSection,
    /// Observed appearance sample: the footage's own pixels for this panel.
    /// `None` keeps appearance as a fitted form; an observed panel may only be
    /// called observed when it carries this.
    pub sample: Option<ObservedSample>,
    /// Render all six box faces rather than a thin two-sided sheet.
    pub solid: bool,
}

/// The observed field on one panel: linear RGBA8, row-major.
#[derive(Clone, Debug, PartialEq)]
pub struct ObservedSample {
    pub width: usize,
    pub height: usize,
    pub rgba: std::sync::Arc<Vec<u8>>,
}

impl Panel {
    /// Authoring helper: the one material record is built here; the panel
    /// stores no second colour or pattern.
    pub fn new(
        min: [f32; 3],
        max: [f32; 3],
        kind: PanelKind,
        base: [f32; 3],
        accent: [f32; 3],
        bullseye: f32,
    ) -> Self {
        Self {
            min,
            max,
            sample: None,
            solid: false,
            material: MaterialSection {
                albedo: base,
                accent,
                pattern: kind.pattern(),
                pattern_scale: bullseye,
                ..Default::default()
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Capsule {
    pub a: [f32; 3],
    pub b: [f32; 3],
    pub radius: f32,
    /// Distal radius at `b`. When equal to `radius` (or `<= 0`), forms a
    /// uniform capsule; otherwise forms a tapered rounded cone.
    pub radius_b: f32,
    /// Field superposition radius in metres. `0` = rigid analytic hit,
    /// `> 0` = smooth-min additive field body, `< 0` = smooth cavity carve.
    pub blend: f32,
    /// 3-D holographic / harmonic surface relief amplitude in metres.
    pub relief: f32,
    /// The one material record; colour, emission, metallic and roughness live here.
    pub material: MaterialSection,
}

impl Capsule {
    /// Authoring helper: colour and emission live on the one material record.
    pub fn new(a: [f32; 3], b: [f32; 3], radius: f32, color: [f32; 3], emission: f32) -> Self {
        Self {
            a,
            b,
            radius,
            radius_b: radius,
            blend: 0.0,
            relief: 0.0,
            material: MaterialSection {
                albedo: color,
                pattern: 2,
                emission,
                ..Default::default()
            },
        }
    }

    /// Authoring helper for a holographic field element: tapered rounded cone,
    /// smooth-min superposition (or negative carving), 3-D harmonic relief, and
    /// PBR metallic/roughness on the one material record.
    #[allow(clippy::too_many_arguments)]
    pub fn field(
        a: [f32; 3],
        b: [f32; 3],
        radius_a: f32,
        radius_b: f32,
        blend: f32,
        relief: f32,
        color: [f32; 3],
        emission: f32,
        metallic: f32,
        roughness: f32,
    ) -> Self {
        Self {
            a,
            b,
            radius: radius_a,
            radius_b: if radius_b > 0.0 { radius_b } else { radius_a },
            blend,
            relief,
            material: MaterialSection {
                albedo: color,
                pattern: 2,
                emission,
                metallic,
                roughness,
                ..Default::default()
            },
        }
    }
}

/// Structural shadow query: the same panels, capsules, spheres, and optical
/// medium that produce the visible scene. No shadow map.
#[derive(Clone, Copy, Debug)]
pub struct RoomOccluders<'a> {
    pub panels: &'a [Panel],
    pub capsules: &'a [Capsule],
    pub spheres: &'a [Sphere],
    pub optics: Option<&'a OpticalField>,
}

impl RoomOccluders<'_> {
    /// RGB transport from `from` to `to`. Opaque geometry is binary; the
    /// optical field is Beer-Lambert colored extinction.
    pub fn transport(&self, from: [f32; 3], to: [f32; 3]) -> [f32; 3] {
        let delta = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
        let length = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
        if length <= 1.0e-6 {
            return [1.0; 3];
        }
        let dir = [delta[0] / length, delta[1] / length, delta[2] / length];
        let origin = [
            from[0] + dir[0] * SURFACE_EPSILON,
            from[1] + dir[1] * SURFACE_EPSILON,
            from[2] + dir[2] * SURFACE_EPSILON,
        ];
        let mut color = self.optics.map_or([1.0f32; 3], |field| {
            field.transmittance(origin, to, GI_OPTICAL_STEPS)
        });
        for panel in self.panels {
            if dir[2].abs() <= 1.0e-9 {
                continue;
            }
            let t = (panel.min[2] - origin[2]) / dir[2];
            if t <= SHADOW_EPSILON || t >= length - SHADOW_EPSILON {
                continue;
            }
            let p = [
                origin[0] + dir[0] * t,
                origin[1] + dir[1] * t,
                origin[2] + dir[2] * t,
            ];
            if !in_panel_rect(p, panel.min, panel.max) {
                continue;
            }
            return [0.0; 3];
        }
        for capsule in self.capsules {
            let (distance, t) = ray_segment_distance(origin, dir, capsule.a, capsule.b);
            if distance < capsule.radius && t > SHADOW_EPSILON && t < length - SHADOW_EPSILON {
                return [0.0; 3];
            }
        }
        for sphere in self.spheres {
            if sphere.material.transmission >= 0.999 || sphere.material.emission > 0.0 {
                continue;
            }
            let bound = sphere.radius
                * (1.0
                    + sphere
                        .surface
                        .map_or(0.0, |surface| surface.amplitude.abs()));
            if let Some(t) = ray_sphere_entry(origin, dir, sphere.center, bound)
                && t > SHADOW_EPSILON
                && t < length - SHADOW_EPSILON
            {
                if sphere.material.transmission <= 0.0 {
                    return [0.0; 3];
                }
                let factor = sphere.material.transmission;
                color = [color[0] * factor, color[1] * factor, color[2] * factor];
            }
        }
        color
    }
}

fn in_panel_rect(p: [f32; 3], min: [f32; 3], max: [f32; 3]) -> bool {
    p[0] >= min[0] && p[0] <= max[0] && p[1] >= min[1] && p[1] <= max[1]
}

fn ray_segment_distance(ro: [f32; 3], rd: [f32; 3], a: [f32; 3], b: [f32; 3]) -> (f32, f32) {
    let ba = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let pa = [ro[0] - a[0], ro[1] - a[1], ro[2] - a[2]];
    let rba = rd[0] * ba[0] + rd[1] * ba[1] + rd[2] * ba[2];
    let paba = pa[0] * ba[0] + pa[1] * ba[1] + pa[2] * ba[2];
    let rdra = rd[0] * rd[0] + rd[1] * rd[1] + rd[2] * rd[2];
    let baba = ba[0] * ba[0] + ba[1] * ba[1] + ba[2] * ba[2];
    let denom = rdra * baba - rba * rba;
    let mut s = 0.0;
    if denom.abs() > 1.0e-6 {
        s = ((rdra * paba - rba * (pa[0] * rd[0] + pa[1] * rd[1] + pa[2] * rd[2])) / denom)
            .clamp(0.0, 1.0);
    }
    let q = [a[0] + ba[0] * s, a[1] + ba[1] * s, a[2] + ba[2] * s];
    let t = ((q[0] - ro[0]) * rd[0] + (q[1] - ro[1]) * rd[1] + (q[2] - ro[2]) * rd[2]).max(0.0);
    let hit = [
        ro[0] + rd[0] * t - q[0],
        ro[1] + rd[1] * t - q[1],
        ro[2] + rd[2] * t - q[2],
    ];
    (
        (hit[0] * hit[0] + hit[1] * hit[1] + hit[2] * hit[2]).sqrt(),
        t,
    )
}

fn ray_sphere_entry(ro: [f32; 3], rd: [f32; 3], center: [f32; 3], radius: f32) -> Option<f32> {
    let oc = [ro[0] - center[0], ro[1] - center[1], ro[2] - center[2]];
    let b = oc[0] * rd[0] + oc[1] * rd[1] + oc[2] * rd[2];
    let c = oc[0] * oc[0] + oc[1] * oc[1] + oc[2] * oc[2] - radius * radius;
    let disc = b * b - c;
    if disc < 0.0 {
        return None;
    }
    let root = disc.sqrt();
    let near = -b - root;
    let far = -b + root;
    if near > 0.0 {
        Some(near)
    } else if far > 0.0 {
        Some(far)
    } else {
        None
    }
}

/// One core pre-space region bound + projected p-set values for the gated
/// radiance transport path in the primary shader.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CorePreSpaceRegion {
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub radiance: f32,
    pub visibility: f32,
    pub material_luma: f32,
    pub saturation: f32,
    pub contact_support: f32,
    pub observed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoomCamera {
    pub position: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub fov_deg: f32,
}

impl RoomCamera {
    pub fn forward(&self) -> [f32; 3] {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        [sy * cp, sp, cy * cp]
    }

    pub fn right(&self) -> [f32; 3] {
        let (sy, cy) = self.yaw.sin_cos();
        [cy, 0.0, -sy]
    }

    pub fn up(&self) -> [f32; 3] {
        let right = self.right();
        let forward = self.forward();
        [
            forward[1] * right[2] - forward[2] * right[1],
            forward[2] * right[0] - forward[0] * right[2],
            forward[0] * right[1] - forward[1] * right[0],
        ]
    }
}

/// One frame of the field excitation on the renderer's one clock. The radius
/// is the canonical `rheo_dzog::pulse::FieldPulse::radius(time)` value, so the
/// shader has no second clock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PulseFrame {
    pub origin: [f32; 3],
    pub radius: f32,
    pub width: f32,
    pub intensity: f32,
    pub color: [f32; 3],
    /// Dimensionless material form; scales the strain projection, never the
    /// arrival or the front.
    pub form: f32,
    /// Volumetric dust/air gain, carried in `pulse_params.w`.
    pub air: f32,
}

/// The plane an axis-aligned aperture lies on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u32)]
pub enum PortalAxis {
    X = 0,
    Y = 1,
    #[default]
    Z = 2,
}

/// An axis-aligned aperture between sectors. The sector graph is data; the light
/// transport uses the aperture relation, not a room id.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Portal {
    pub min: [f32; 3],
    pub max: [f32; 3],
    /// 0 closed, 1 open; intermediate values scale the aperture.
    pub openness: f32,
    pub axis: PortalAxis,
}

/// A directional sky/sun boundary. The sky is not a room or a light placed in
/// a container; it is the outer field condition for a section that opens to
/// the outside.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sky {
    /// Unit vector toward the sun.
    pub sun_direction: [f32; 3],
    pub sun_color: [f32; 3],
    pub sun_intensity: f32,
    pub horizon_color: [f32; 3],
    pub zenith_color: [f32; 3],
    pub ground_color: [f32; 3],
    /// Aerial-perspective density per metre.
    pub haze: f32,
    /// Observed radiance anchor: the sky's mean radiance measured from the
    /// footage relative to this model's own mean. 1.0 keeps the model. Without it
    /// the rendered sky is 0.81-0.96 of the source on the film corpus while the
    /// panels are 1.09-1.14 -- a regional exposure split no global exposure fixes.
    pub radiance_scale: f32,
}

impl Sky {
    /// Derive a daylight boundary from the hour. The time of day is data on the
    /// same sky/sun boundary, not a second lighting path.
    pub fn from_time_of_day(hour: f32) -> Self {
        let day = ((hour.clamp(0.0, 24.0) - 6.0) / 12.0).clamp(0.0, 1.0) * std::f32::consts::PI;
        let elevation = day.sin().max(0.0);
        let azimuth = (hour - 12.0) / 24.0 * std::f32::consts::TAU;
        let horizontal = (1.0 - elevation * elevation).sqrt();
        let dusk = (1.0 - elevation).clamp(0.0, 1.0);
        let mix = |a: [f32; 3], b: [f32; 3], t: f32| {
            [
                a[0] + (b[0] - a[0]) * t,
                a[1] + (b[1] - a[1]) * t,
                a[2] + (b[2] - a[2]) * t,
            ]
        };
        Self {
            sun_direction: [
                horizontal * azimuth.sin(),
                elevation,
                horizontal * azimuth.cos(),
            ],
            sun_color: mix([1.0, 0.86, 0.62], [1.0, 0.55, 0.28], dusk * 0.7),
            sun_intensity: 0.2 + 2.4 * elevation,
            horizon_color: mix([0.72, 0.82, 0.95], [0.95, 0.58, 0.36], dusk * 0.65),
            zenith_color: mix([0.18, 0.38, 0.72], [0.12, 0.16, 0.34], dusk * 0.55),
            ground_color: [0.22, 0.26, 0.20],
            haze: 0.006,
            radiance_scale: 1.0,
        }
    }
}

impl Default for Sky {
    fn default() -> Self {
        Self {
            sun_direction: [0.35, 0.55, 0.76],
            sun_color: [1.0, 0.86, 0.62],
            sun_intensity: 2.4,
            horizon_color: [0.72, 0.82, 0.95],
            zenith_color: [0.18, 0.38, 0.72],
            ground_color: [0.22, 0.26, 0.20],
            haze: 0.004,
            radiance_scale: 1.0,
        }
    }
}

/// One heightfield layer. Heights are absolute y at the sample grid; the
/// layer is sampled at its own resolution, not a private room grid.
#[derive(Clone, Debug, PartialEq)]
pub struct TerrainLayer {
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub dims: [usize; 2],
    pub heights: Vec<f32>,
    pub albedo: [f32; 3],
    pub roughness: f32,
}

/// A terrain support with an optional near clipmap layer. The far layer is the
/// whole section; the near layer refines the same height function around the
/// viewer. Both are sections of one field, not two terrains.
#[derive(Clone, Debug, PartialEq)]
pub struct Terrain {
    pub far: TerrainLayer,
    pub near: Option<TerrainLayer>,
}

/// Decoded page pixel label. `Outside` is the ray-escape case; it is not a
/// residency state of the field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PagePixel {
    Resident,
    Stale,
    Unknown,
    /// Always-resident observed base section (shell/global geometry).
    Base,
    Outside,
}

/// Typed decode of the one provenance target. With the diagnostic lens on,
/// blue/alpha are coverage/correction and page state is absent; with it off,
/// blue is the page pixel label.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProvenanceSample {
    pub field: bool,
    pub stale: bool,
    pub page: Option<PagePixel>,
    pub lens: Option<(u8, u8)>,
}

pub fn decode_provenance(pixel: [u8; 4], lens: bool) -> ProvenanceSample {
    let page = if lens {
        None
    } else {
        Some(match pixel[2] {
            0 => PagePixel::Resident,
            1 => PagePixel::Stale,
            2 => PagePixel::Unknown,
            3 => PagePixel::Outside,
            4 => PagePixel::Base,
            _ => PagePixel::Outside,
        })
    };
    ProvenanceSample {
        field: pixel[0] != 0,
        stale: pixel[1] != 0,
        page,
        lens: lens.then_some((pixel[2], pixel[3])),
    }
}

/// One page label for the renderer's per-pixel provenance and sparse atlas
/// selection. The page key is a frame coordinate; it carries no room id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageState {
    Resident,
    Stale,
    Unknown,
}

impl PageState {
    fn code(self) -> u32 {
        match self {
            Self::Resident => 0,
            Self::Stale => 1,
            Self::Unknown => 2,
        }
    }
}

/// A frame snapshot of the page residency set. The renderer consumes the
/// projection, not the page table itself.
#[derive(Clone, Debug, PartialEq)]
pub struct PageSnapshot {
    pub page_size: f32,
    /// The production frame the page keys are expressed in.
    pub frame: crate::pages::FieldFrame,
    pub pages: Vec<([i32; 3], PageState, PageLod)>,
}

impl Default for PageSnapshot {
    fn default() -> Self {
        Self {
            page_size: 1.0,
            frame: crate::pages::FieldFrame::default(),
            pages: Vec::new(),
        }
    }
}

impl PageSnapshot {
    /// Page key for a world position in this snapshot's frame.
    pub fn key_at(&self, p: [f32; 3]) -> [i32; 3] {
        let local = self.frame.world_to_frame(p);
        [
            (local[0] / self.page_size).floor() as i32,
            (local[1] / self.page_size).floor() as i32,
            (local[2] / self.page_size).floor() as i32,
        ]
    }

    pub fn state_at(&self, p: [f32; 3]) -> PageState {
        if self.pages.is_empty() {
            return PageState::Resident;
        }
        let key = self.key_at(p);
        self.pages
            .iter()
            .find(|(page, _, _)| *page == key)
            .map(|(_, state, _)| *state)
            .unwrap_or(PageState::Unknown)
    }

    pub fn lod_at(&self, p: [f32; 3]) -> PageLod {
        if self.pages.is_empty() {
            return PageLod::Near;
        }
        let key = self.key_at(p);
        self.pages
            .iter()
            .find(|(page, _, _)| *page == key)
            .map(|(_, _, lod)| *lod)
            .unwrap_or(PageLod::Far)
    }
}

/// Compose the resolve-only WGSL module from the one shader source. Every
/// top-level declaration and helper is shared; only `vs` and the deferred
/// fragment are selected. The transport compute entries and diagnostics stay
/// in the full module. The split is a projection of one source, not a copied
/// shading core.
fn shader_source_with(source: &str, entries: &[&str]) -> String {
    const DECL: u8 = 0;
    const HELPER: u8 = 1;
    const ENTRY: u8 = 2;
    struct Block<'a> {
        kind: u8,
        name: String,
        lines: Vec<&'a str>,
    }
    let mut blocks: Vec<Block<'_>> = Vec::new();
    let mut lines: Vec<&str> = Vec::new();
    let mut started = false;
    let mut depth = 0i32;
    let mut seen_brace = false;
    let mut kind = DECL;
    let mut name = String::new();
    for line in source.lines() {
        let trimmed = line.trim();
        if !started {
            if trimmed.is_empty() || trimmed.starts_with("//") {
                continue;
            }
            started = true;
            depth = 0;
            seen_brace = false;
            kind = DECL;
            name.clear();
            if trimmed.starts_with("@fragment")
                || trimmed.starts_with("@vertex")
                || trimmed.starts_with("@compute")
            {
                kind = ENTRY;
            } else if trimmed.starts_with("fn ") {
                kind = HELPER;
            }
        }
        lines.push(line);
        if let Some(rest) = trimmed.strip_prefix("fn ") {
            name = rest.split('(').next().unwrap_or("").trim().to_string();
        }
        if !trimmed.starts_with("//") {
            for ch in line.chars() {
                if ch == '{' {
                    depth += 1;
                    seen_brace = true;
                } else if ch == '}' {
                    depth -= 1;
                }
            }
        }
        let end = if seen_brace {
            depth <= 0
        } else {
            trimmed.ends_with(';')
        };
        if end {
            blocks.push(Block {
                kind,
                name: name.clone(),
                lines: std::mem::take(&mut lines),
            });
            started = false;
        }
    }
    if !lines.is_empty() {
        blocks.push(Block { kind, name, lines });
    }
    // Prune unreachable HELPER blocks by BFS from selected ENTRY blocks so
    // each projected shader module only compiles the call graph it uses.
    let mut helper_idx: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for (i, b) in blocks.iter().enumerate() {
        if b.kind == HELPER && !b.name.is_empty() {
            helper_idx.insert(b.name.as_str(), i);
        }
    }
    let mut keep = vec![false; blocks.len()];
    let mut queue: Vec<usize> = Vec::new();
    for (i, b) in blocks.iter().enumerate() {
        if b.kind == DECL || (b.kind == ENTRY && entries.contains(&b.name.as_str())) {
            keep[i] = true;
            if b.kind == ENTRY {
                queue.push(i);
            }
        }
    }
    while let Some(bi) = queue.pop() {
        for line in &blocks[bi].lines {
            // Identifiers in comments are prose, not call edges: scanning them
            // dragged unrelated helpers (including shade/ambient_field) into
            // the visibility module and broke its shader graph.
            let code = line.split("//").next().unwrap_or("");
            let mut rest = code;
            while let Some(pos) = rest.find(|c: char| c.is_ascii_alphabetic() || c == '_') {
                rest = &rest[pos..];
                let end = rest
                    .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                    .unwrap_or(rest.len());
                let ident = &rest[..end];
                if let Some(&hi) = helper_idx.get(ident) {
                    if !keep[hi] {
                        keep[hi] = true;
                        queue.push(hi);
                    }
                }
                rest = &rest[end..];
            }
        }
    }
    let mut out = String::new();
    for (i, block) in blocks.iter().enumerate() {
        if keep[i] {
            out.push_str(&block.lines.join("\n"));
            out.push('\n');
        }
    }
    out
}

/// The resolve module: the shared declarations/helpers plus the deferred
/// vertex and fragment.
fn resolve_shader_source(source: &str) -> String {
    shader_source_with(source, &["vs", "fs_classical_limit_primary", "fs_secondary_mask"])
}

fn secondary_shader_source(source: &str) -> String {
    // A secondary ray does not refract through the same glass again, and the glass
    // branch is what the NVIDIA compiler cannot finish at this module size. Removing
    // it here keeps the reflection ray that produces metal reflections and caustics
    // while leaving glass to the primary pass, which already handled the entry.
    // The glass branch is not what the driver cannot finish: stripping it still
    // exceeded 169 s of compile. Reverted to the unmodified source, which is what
    // the record below describes.
    shader_source_with(source, &["vs", "fs_deferred_secondary"])
}

/// The transport module: the same shared declarations/helpers plus the compute
/// entry points. The diagnostics, visibility and deferred resolve stay out.
fn transport_shader_source(source: &str) -> String {
    shader_source_with(
        source,
        &[
            "scatter_update",
            "scatter_update_local",
            "field_update",
            "field_gi_direct",
            "field_gi_cascade",
            "gi_update",
            "gi_update_sparse",
            "gi_coarse_update",
            "gi_coarse_cascade",
            "gi_coarse_moment",
        ],
    )
}

/// The visibility module: shared declarations/helpers plus the capsule and
/// sphere depth entry points. The observed gbuffer already lives in
/// `room_observed.wgsl`.
fn visibility_shader_source(source: &str) -> String {
    shader_source_with(
        source,
        &[
            "vs_capsule_gbuffer",
            "fs_capsule_depth",
            "vs_sphere_gbuffer",
            "fs_sphere_depth",
        ],
    )
}

/// The diagnostic module: the merged/base/trace/raster and debug entry points.
/// It is created only when a diagnostic or debug constructor asks for it.
fn diagnostic_shader_source(source: &str) -> String {
    shader_source_with(
        source,
        &[
            "vs",
            "fs",
            "fs_base",
            "fs_trace",
            "vs_observed",
            "fs_probe",
            "fs_gbuffer_debug",
        ],
    )
}

/// Time one pipeline creation when `DZOG_PIPELINE_TIME` is set. The label is
/// the stratum, so a cold run names the expensive part instead of a total.
fn timed_compute(
    device: &wgpu::Device,
    desc: &wgpu::ComputePipelineDescriptor<'_>,
) -> wgpu::ComputePipeline {
    let started = std::time::Instant::now();
    let pipeline = device.create_compute_pipeline(desc);
    if rheo_env::var("DZOG_PIPELINE_TIME").is_ok() {
        eprintln!(
            "  compute {:?}: {:.1} ms",
            desc.label,
            started.elapsed().as_secs_f64() * 1000.0
        );
    }
    pipeline
}

fn timed_render(
    device: &wgpu::Device,
    desc: &wgpu::RenderPipelineDescriptor<'_>,
) -> wgpu::RenderPipeline {
    let started = std::time::Instant::now();
    let pipeline = device.create_render_pipeline(desc);
    if rheo_env::var("DZOG_PIPELINE_TIME").is_ok() {
        eprintln!(
            "  render {:?}: {:.1} ms",
            desc.label,
            started.elapsed().as_secs_f64() * 1000.0
        );
    }
    pipeline
}

#[derive(Clone, Debug, PartialEq)]
pub struct RoomScene {
    pub camera: RoomCamera,
    /// Per-pixel residual legibility: the channel field sampled at the shaded
    /// point. One support, many channels; `None` costs nothing.
    pub residual: Option<ResidualProjection>,
    pub room_min: [f32; 3],
    pub room_max: [f32; 3],
    pub lights: Vec<RoomLight>,
    pub panels: Vec<Panel>,
    pub optics: Option<OpticalField>,
    pub scatter: Option<ParticipatingMedium>,
    pub local_scatter: Option<LocalScatter>,
    pub field_charts: Vec<FieldChart>,
    pub options: RoomOptions,
    pub spheres: Vec<Sphere>,
    pub capsules: Vec<Capsule>,
    /// Optional second room as an AABB. Points inside it are room 1; the
    /// renderer separates direct light, scatter, and GI across the rooms.
    pub side_room: Option<([f32; 3], [f32; 3])>,
    /// Optional aperture in the room boundary. A direct segment that crosses
    /// this AABB at the shared plane carries light between the rooms.
    pub portal: Option<([f32; 3], [f32; 3])>,
    /// Sector AABBs for the one support field. Empty means one open volume.
    pub sectors: Vec<([f32; 3], [f32; 3])>,
    /// Apertures between sectors. The support field and direct transport use
    /// these relations, not a room-id branch.
    pub portals: Vec<Portal>,
    /// Optional outer sky/sun boundary. `None` keeps the closed-room background.
    pub sky: Option<Sky>,
    /// Optional heightfield support outside the room. The terrain is a boundary
    /// section of the same field, not an outdoor room.
    pub terrain: Option<Terrain>,
    /// Optional page residency projection for the sparse GI atlas and per-pixel
    /// page provenance.
    pub page_snapshot: Option<PageSnapshot>,
    /// Optional observed triangle/BVH geometry. When present the primary and
    /// shadow queries use it instead of the synthetic room/panel registry.
    pub observed: Option<ObservedGeometry>,
}

/// A channel field projected for the shader: two residuals (heat, wetness) on
/// one support, plus the appearance laws that turn them into tint and emission.
/// The values are `[0, 1]` per cell and `dims` is the field's own grid, so the
/// shader samples the same field the CPU stepped.
#[derive(Clone, Debug, PartialEq)]
pub struct ResidualProjection {
    pub dims: [usize; 3],
    pub min: [f32; 3],
    pub max: [f32; 3],
    /// `dims.x * dims.y * dims.z` pairs of `(heat, wetness)`.
    pub values: Vec<[f32; 2]>,
    pub heat_emission: [f32; 3],
    pub heat_floor: f32,
    pub heat_tint: [f32; 3],
    pub heat_gain: f32,
    pub wet_emission: [f32; 3],
    pub wet_floor: f32,
    pub wet_tint: [f32; 3],
    pub wet_gain: f32,
}

/// Exact-architecture provenance is encoded in `ObservedTriangle::p2.w`
/// (architecture triangles use their own page sentinel; `normal.w` marks the
/// role). Values are negative and distinct from page/glass sentinels.
pub const ARCH_PROVENANCE_BASE: f32 = -4.0;

pub fn encode_architecture_provenance(origin: rheo_dzog::provenance::Origin) -> f32 {
    let code = match origin {
        rheo_dzog::provenance::Origin::Observed => 0.0,
        rheo_dzog::provenance::Origin::Mirrored => 1.0,
        rheo_dzog::provenance::Origin::Inferred => 2.0,
        rheo_dzog::provenance::Origin::Hypothesized => 3.0,
        rheo_dzog::provenance::Origin::Relit => 4.0,
        rheo_dzog::provenance::Origin::Hybrid => 5.0,
        rheo_dzog::provenance::Origin::Imported => 6.0,
        rheo_dzog::provenance::Origin::NewInstance => 7.0,
        rheo_dzog::provenance::Origin::Unsupported => 8.0,
        rheo_dzog::provenance::Origin::Unknown => 9.0,
    };
    ARCH_PROVENANCE_BASE - code
}

pub fn decode_architecture_provenance(value: f32) -> Option<rheo_dzog::provenance::Origin> {
    if !value.is_finite() || value > ARCH_PROVENANCE_BASE {
        return None;
    }
    let code = (-(value - ARCH_PROVENANCE_BASE)).round() as i32;
    Some(match code {
        0 => rheo_dzog::provenance::Origin::Observed,
        1 => rheo_dzog::provenance::Origin::Mirrored,
        2 => rheo_dzog::provenance::Origin::Inferred,
        3 => rheo_dzog::provenance::Origin::Hypothesized,
        4 => rheo_dzog::provenance::Origin::Relit,
        5 => rheo_dzog::provenance::Origin::Hybrid,
        6 => rheo_dzog::provenance::Origin::Imported,
        7 => rheo_dzog::provenance::Origin::NewInstance,
        8 => rheo_dzog::provenance::Origin::Unsupported,
        9 => rheo_dzog::provenance::Origin::Unknown,
        _ => return None,
    })
}

/// One observed triangle in the GPU layout. Lightmap coordinates are in the
/// page named by `p2.w`; texture coordinates are carried for the appearance
/// adapter but the first path uses the material mean colour.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ObservedTriangle {
    pub p0: [f32; 4],
    pub p1: [f32; 4],
    pub p2: [f32; 4],
    pub normal: [f32; 4],
    pub albedo: [f32; 4],
    pub uv0: [f32; 4],
    pub uv1: [f32; 4],
    pub uv2: [f32; 4],
    /// Per-corner boundary data:
    /// - `[0].w == 0`: exact face normal (default).
    /// - `[0].w == 1`: smoothed per-corner boundary normals in `[i].xyz`.
    /// - `[0].w == 2`: rest-space vertex positions in `[i].xyz` for zero-seam
    ///   rest-anchored procedural shading on unfolded/moving triangles.
    pub corner_normals: [[f32; 4]; 3],
}

/// Bake one boundary normal per corner. Vertices weld by quantized position
/// and material handle; face normals outside a 60-degree cone stay hard.
/// Coplanar sections keep `corner_normals[3] = 0` and render bit-identically.
pub fn smooth_observed_normals(triangles: &mut [ObservedTriangle]) {
    const COS_THRESHOLD: f32 = 0.940; // 20-degree smoothing cone; architecture stays hard
    const QUANTIZE: f32 = 1024.0;
    type Key = [i64; 4];
    let key = |point: [f32; 4], material: u32| -> Key {
        [
            (point[0] * QUANTIZE).round() as i64,
            (point[1] * QUANTIZE).round() as i64,
            (point[2] * QUANTIZE).round() as i64,
            i64::from(material),
        ]
    };
    let face = |triangle: &ObservedTriangle| -> ([f32; 3], f32) {
        let e1 = [
            triangle.p1[0] - triangle.p0[0],
            triangle.p1[1] - triangle.p0[1],
            triangle.p1[2] - triangle.p0[2],
        ];
        let e2 = [
            triangle.p2[0] - triangle.p0[0],
            triangle.p2[1] - triangle.p0[1],
            triangle.p2[2] - triangle.p0[2],
        ];
        let cross = [
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ];
        let area = 0.5 * (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt();
        let authored = [triangle.normal[0], triangle.normal[1], triangle.normal[2]];
        let length =
            (authored[0] * authored[0] + authored[1] * authored[1] + authored[2] * authored[2])
                .sqrt();
        let normal = if length > 1.0e-12 {
            [
                authored[0] / length,
                authored[1] / length,
                authored[2] / length,
            ]
        } else if area > 1.0e-12 {
            [
                cross[0] / (2.0 * area),
                cross[1] / (2.0 * area),
                cross[2] / (2.0 * area),
            ]
        } else {
            [0.0, 0.0, 1.0]
        };
        (normal, area.max(1.0e-6))
    };
    // One welded normal per position and material handle. Every triangle at
    // that position sees the same whole, so adjacent corners cannot disagree.
    let mut welded: std::collections::HashMap<Key, [f32; 3]> = std::collections::HashMap::new();
    let mut faces = Vec::with_capacity(triangles.len());
    for triangle in triangles.iter() {
        let (normal, weight) = face(triangle);
        faces.push(normal);
        let material = triangle.normal[3].to_bits();
        for point in [triangle.p0, triangle.p1, triangle.p2] {
            let sum = welded.entry(key(point, material)).or_insert([0.0; 3]);
            sum[0] += normal[0] * weight;
            sum[1] += normal[1] * weight;
            sum[2] += normal[2] * weight;
        }
    }
    for (triangle, face_normal) in triangles.iter_mut().zip(faces.iter()) {
        let material = triangle.normal[3].to_bits();
        let mut corners = [
            [face_normal[0], face_normal[1], face_normal[2], 0.0],
            [face_normal[0], face_normal[1], face_normal[2], 0.0],
            [face_normal[0], face_normal[1], face_normal[2], 0.0],
        ];
        let mut smooth = false;
        for (corner, point) in [triangle.p0, triangle.p1, triangle.p2].iter().enumerate() {
            let Some(sum) = welded.get(&key(*point, material)) else {
                continue;
            };
            let length = (sum[0] * sum[0] + sum[1] * sum[1] + sum[2] * sum[2]).sqrt();
            if length <= 1.0e-12 {
                continue;
            }
            let normal = [sum[0] / length, sum[1] / length, sum[2] / length];
            let dot = normal[0] * face_normal[0]
                + normal[1] * face_normal[1]
                + normal[2] * face_normal[2];
            // A corner outside the smooth cone keeps the authored face. This
            // is the hard-edge case; it is still a sampling of the same form.
            let corner_normal = if dot >= COS_THRESHOLD {
                smooth = true;
                normal
            } else {
                *face_normal
            };
            corners[corner] = [corner_normal[0], corner_normal[1], corner_normal[2], 0.0];
        }
        if smooth {
            corners[0][3] = 1.0;
        }
        triangle.corner_normals = corners;
    }
}

/// One flat BVH node. `count == 0` means an interior node whose children are
/// `first` and `right`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ObservedNode {
    pub min: [f32; 4],
    pub max: [f32; 4],
    pub first: u32,
    pub right: u32,
    pub count: u32,
    pub pad: u32,
}

/// The adapter's observed geometry, uploaded once and streamed by page at the
/// lightmap level. Geometry is a projection of observed surfaces, not a
/// parallel panel registry.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ObservedGeometry {
    pub triangles: std::sync::Arc<Vec<ObservedTriangle>>,
    /// The section's vertex table: one `[u32; 3]` per triangle, naming the
    /// triangle's three corners in the geometry's shared vertex set. Empty
    /// means the producer published positions only (the older contract);
    /// consumers then fall back to exact corner identity.
    pub vertex_indices: std::sync::Arc<Vec<[u32; 3]>>,
    pub nodes: std::sync::Arc<Vec<ObservedNode>>,
    pub lightmaps: std::sync::Arc<Vec<Vec<u8>>>,
    pub caustic: std::sync::Arc<Vec<crate::caustic::RefractiveChart>>,
    /// Active page roots and triangle bases for the two-level page traversal.
    /// Empty means the single global BVH is used.
    pub page_roots: Vec<u32>,
    pub page_tri_base: Vec<u32>,
    /// Triangle count of each active page, parallel to `page_tri_base`.
    pub page_tri_count: Vec<u32>,
    /// True for a page whose state is Resident; false for a labelled fallback
    /// (stale or pending). Texture residency is stratified by this.
    pub page_resident: Vec<bool>,
    /// True when the first page root is the always-resident base section.
    pub base_page: bool,
    pub generation: u64,
    /// Changes only when the static triangle/node buffers change. Page-root
    /// residency changes must not re-upload geometry.
    pub geometry_generation: u64,
    pub textures: std::sync::Arc<Vec<ObservedTexture>>,
    pub texture_hash: u64,
    /// Material -> texture index into `textures`; -1 means no diffuse texture.
    /// The renderer maps a texture index to a resident atlas tile per frame.
    pub material_textures: std::sync::Arc<Vec<i32>>,
    pub synthetic: std::sync::Arc<Vec<SyntheticMaterial>>,
}

/// One procedural observed material, shared by observation and shading.
pub use crate::level::SyntheticMaterial;

/// One observed crop placed at a measured support. The appearance is the
/// footage's; the support is a labelled inference. Drawn after the display as
/// an unlit, alpha-blended quad, depth-tested against the scene's G-buffer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BillboardSprite {
    pub position: [f32; 3],
    pub up: [f32; 3],
    pub width: f32,
    pub height: f32,
    pub width_px: usize,
    pub height_px: usize,
    /// Row-major RGBA8, `width_px` by `height_px`.
    pub rgba: Vec<u8>,
}

/// One streamed observed texture, resampled to the fixed atlas size so a
/// texture array can hold materials from any page in one binding.
#[derive(Clone, Debug, PartialEq)]
pub struct ObservedTexture {
    pub rgba: Vec<u8>,
}

impl ObservedGeometry {
    pub fn triangle_count(&self) -> usize {
        self.triangles.len()
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }
}

/// A CPU projection of the sparse GI field, for offline reference patches
/// only. It mirrors `gi_probe` in the shader: brick → atlas slot, decode with
/// `GI_SCALE`. The frame loop never reads this back.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GiReadback {
    pub dims: [usize; 3],
    pub room_min: [f32; 3],
    pub room_max: [f32; 3],
    pub scale: f32,
    pub atlas: Vec<u8>,
    pub atlas_dims: [usize; 3],
    pub atlas_stride: usize,
    /// Bytes per texel: 8 for an f16 radiance volume, 4 for an RGBA8 moment.
    pub texel_bytes: usize,
    pub sparse: bool,
    pub brick_dims: [usize; 3],
    pub brick_index: Vec<u16>,
}

impl GiReadback {
    fn texel(&self, index: usize) -> [f32; 3] {
        let scale = if self.scale > 0.0 { self.scale } else { 1.0 };
        if self.texel_bytes == 8 {
            let half = |offset: usize| {
                half::f16::from_bits(u16::from_le_bytes([
                    self.atlas[offset],
                    self.atlas[offset + 1],
                ]))
                .to_f32()
            };
            return [
                half(index) * scale,
                half(index + 2) * scale,
                half(index + 4) * scale,
            ];
        }
        [
            self.atlas[index] as f32 / 255.0 * scale,
            self.atlas[index + 1] as f32 / 255.0 * scale,
            self.atlas[index + 2] as f32 / 255.0 * scale,
        ]
    }

    /// Encoded direct/indirect GI at one cell. `None` means no active brick.
    pub fn probe(&self, cell: [i32; 3]) -> Option<[f32; 3]> {
        if self.atlas.is_empty() {
            return None;
        }
        let mut c = [0usize; 3];
        for axis in 0..3 {
            c[axis] = cell[axis].clamp(0, self.dims[axis] as i32 - 1) as usize;
        }
        let texel = self.texel_bytes;
        if !self.sparse {
            // Dense readback: the copy is the whole cell grid, not an atlas.
            let index = c[2] * self.atlas_stride * self.atlas_dims[1]
                + c[1] * self.atlas_stride
                + c[0] * texel;
            if index + texel > self.atlas.len() {
                return None;
            }
            return Some(self.texel(index));
        }
        let brick = [c[0] / 4, c[1] / 4, c[2] / 4];
        if brick[0] >= self.brick_dims[0]
            || brick[1] >= self.brick_dims[1]
            || brick[2] >= self.brick_dims[2]
        {
            return None;
        }
        let slot = self.brick_index
            [(brick[2] * self.brick_dims[1] + brick[1]) * self.brick_dims[0] + brick[0]]
            as usize;
        if slot == 0 {
            return None;
        }
        let local = [c[0] % 4, c[1] % 4, c[2] % 4];
        let s = slot - 1;
        let coord = [
            (s % 8) * 4 + local[0],
            ((s / 8) % 8) * 4 + local[1],
            (s / 64) * 4 + local[2],
        ];
        if coord[0] >= self.atlas_dims[0]
            || coord[1] >= self.atlas_dims[1]
            || coord[2] >= self.atlas_dims[2]
        {
            return None;
        }
        let index = coord[2] * self.atlas_stride * self.atlas_dims[1]
            + coord[1] * self.atlas_stride
            + coord[0] * texel;
        if index + texel > self.atlas.len() {
            return None;
        }
        Some(self.texel(index))
    }

    /// Trilinear sample in the field's cell grid, matching `gi_global_at`.
    pub fn value_at(&self, p: [f32; 3]) -> Option<[f32; 3]> {
        let mut pos = [0.0f32; 3];
        for axis in 0..3 {
            let extent = (self.room_max[axis] - self.room_min[axis]).max(1.0e-6);
            pos[axis] = (p[axis] - self.room_min[axis]) / extent * self.dims[axis] as f32 - 0.5;
        }
        let base = [
            pos[0].floor() as i32,
            pos[1].floor() as i32,
            pos[2].floor() as i32,
        ];
        let f = [
            pos[0] - base[0] as f32,
            pos[1] - base[1] as f32,
            pos[2] - base[2] as f32,
        ];
        let mut sum = [0.0f32; 3];
        let mut weight = 0.0f32;
        for dz in 0..2 {
            for dy in 0..2 {
                for dx in 0..2 {
                    let cell = [base[0] + dx, base[1] + dy, base[2] + dz];
                    let Some(value) = self.probe(cell) else {
                        continue;
                    };
                    let w = (if dx == 0 { 1.0 - f[0] } else { f[0] })
                        * (if dy == 0 { 1.0 - f[1] } else { f[1] })
                        * (if dz == 0 { 1.0 - f[2] } else { f[2] });
                    sum[0] += value[0] * w;
                    sum[1] += value[1] * w;
                    sum[2] += value[2] * w;
                    weight += w;
                }
            }
        }
        (weight > 0.0).then_some([sum[0] / weight, sum[1] / weight, sum[2] / weight])
    }
}

/// Emitted power below which a glowing boundary is shading-only. A trail bead
/// stays in `shade`; the ball becomes a real source.
pub const EMISSIVE_LIGHT_FLOOR: f32 = 0.10;
pub const ARCH_CEILING_OUTER_COS: f32 = 0.62;
pub const ARCH_CEILING_INNER_COS: f32 = 0.86;
/// Open-sky aperture lights illuminate unroofed regions with a wider downward
/// cone so tall narrow courtyards light their walls without an opaque ceiling
/// slab.
pub const ARCH_SKY_APERTURE_GAIN: f32 = 1.8;
pub const ARCH_SKY_OUTER_COS: f32 = 0.20;
pub const ARCH_SKY_INNER_COS: f32 = 0.65;
pub const ARCH_SCREEN_OUTER_COS: f32 = 0.02;
pub const ARCH_SCREEN_INNER_COS: f32 = 0.55;
pub const ARCH_WALL_LAMP_OUTER_COS: f32 = 0.10;
pub const ARCH_WALL_LAMP_INNER_COS: f32 = 0.62;

/// Seed-derived render calibration shared by architecture emitters, display
/// gains and observed detail carriers. `Default` preserves authored scenes
/// without a seed; `from_lighting` replaces every fixed per-style gain with
/// the seed's measured material/emission closure (G6/G8).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RenderCalibration {
    pub emissive_gain: f32,
    pub ceiling_spot_gain: f32,
    pub screen_spill_gain: f32,
    pub wall_lamp_gain: f32,
    pub observed_detail_gain: f32,
    pub gi_display_gain: f32,
    pub dust_gain: f32,
    pub relief_gain: f32,
    pub ao_blend: f32,
    pub direct_gain: f32,
}

impl Default for RenderCalibration {
    fn default() -> Self {
        Self {
            emissive_gain: 12.0,
            ceiling_spot_gain: 5.0,
            screen_spill_gain: 1.60,
            wall_lamp_gain: 0.55,
            observed_detail_gain: 0.80,
            gi_display_gain: 0.16,
            dust_gain: 0.35,
            relief_gain: 0.5,
            ao_blend: 0.75,
            direct_gain: 1.0,
        }
    }
}

impl RenderCalibration {
    /// Derive the caliberated display/transport gains directly from the core
    /// pre-space observer projection (core-seed bundles), replacing the
    /// legacy seed-lighting closure on that path.
    pub fn from_core_projection(
        projection: &rheo_dzog::holomovement_bridge::CoreRenderProjection,
    ) -> Self {
        let calibration = projection.lighting_calibration();
        let defaults = Self::default();
        let ambient = calibration.ambient_scale as f32;
        let direct = calibration.direct_scale as f32;
        let material = calibration.material_scale as f32;
        Self {
            emissive_gain: defaults.emissive_gain * ambient,
            ceiling_spot_gain: defaults.ceiling_spot_gain * direct,
            screen_spill_gain: defaults.screen_spill_gain * material,
            wall_lamp_gain: defaults.wall_lamp_gain * direct,
            observed_detail_gain: defaults.observed_detail_gain * material,
            gi_display_gain: defaults.gi_display_gain * material,
            dust_gain: defaults.dust_gain * ambient,
            relief_gain: defaults.relief_gain * material,
            ao_blend: defaults.ao_blend,
            direct_gain: defaults.direct_gain * direct,
        }
    }

    pub fn from_lighting(lighting: &rheo_dzog::transport_moment::LightingClosure) -> Self {
        Self {
            emissive_gain: lighting.emissive_gain,
            ceiling_spot_gain: lighting.ceiling_spot_gain,
            screen_spill_gain: lighting.screen_spill_gain,
            wall_lamp_gain: lighting.wall_lamp_gain,
            observed_detail_gain: lighting.observed_detail_gain,
            gi_display_gain: lighting.gi_display_gain,
            dust_gain: lighting.dust_gain,
            relief_gain: lighting.relief_gain,
            ao_blend: lighting.ao_blend,
            direct_gain: lighting.direct_gain,
        }
    }
}

/// One material record and the resident pool that shares its packing.
pub const MATERIAL_SLOT_BYTES: usize = 112;
pub const MATERIAL_SLOTS: usize = 256;
/// Synthetic/observed material capacity (`synth_materials`/bank 0).
pub const SYNTH_MATERIALS: usize = MATERIAL_SLOTS;

/// One material's slot record. The same packing feeds the storage pool for
/// every resident slot.
pub fn material_record_bytes(
    material: &crate::level::SyntheticMaterial,
) -> [u8; MATERIAL_SLOT_BYTES] {
    let mut bytes = [0u8; MATERIAL_SLOT_BYTES];
    for (axis, value) in material.base.iter().enumerate() {
        bytes[axis * 4..axis * 4 + 4].copy_from_slice(&value.to_le_bytes());
    }
    bytes[12..16].copy_from_slice(&(material.kind as f32).to_le_bytes());
    for (axis, value) in material.accent.iter().enumerate() {
        bytes[16 + axis * 4..16 + axis * 4 + 4].copy_from_slice(&value.to_le_bytes());
    }
    bytes[28..32].copy_from_slice(&material.bullseye.to_le_bytes());
    for (axis, value) in [
        material.transmission,
        material.ior,
        material.density,
        material.metallic,
    ]
    .iter()
    .enumerate()
    {
        bytes[32 + axis * 4..32 + axis * 4 + 4].copy_from_slice(&value.to_le_bytes());
    }
    for (axis, value) in material.absorption.iter().enumerate() {
        bytes[48 + axis * 4..48 + axis * 4 + 4].copy_from_slice(&value.to_le_bytes());
    }
    bytes[60..64].copy_from_slice(&material.roughness.to_le_bytes());
    for (axis, value) in material.back_albedo.iter().enumerate() {
        bytes[64 + axis * 4..64 + axis * 4 + 4].copy_from_slice(&value.to_le_bytes());
    }
    bytes[76..80].copy_from_slice(&f32::from(material.two_sided).to_le_bytes());
    for (axis, value) in material.form.iter().enumerate() {
        bytes[80 + axis * 4..80 + axis * 4 + 4].copy_from_slice(&value.to_le_bytes());
    }
    bytes[96..100].copy_from_slice(&material.dispersion.to_le_bytes());
    // `extra.y` and `extra.z` carry the provenance bound on the direct term.
    bytes[100..104].copy_from_slice(&material.evidence_gain.to_le_bytes());
    bytes[104..108].copy_from_slice(&material.evidence_ref.to_le_bytes());
    bytes
}

#[cfg(test)]
#[allow(unused_imports)]
use rheo_dzog::observed_level::{MATERIAL_FORM_DOOR, MATERIAL_FORM_PANEL};
#[cfg(test)]
#[allow(unused_imports)]
use rheo_dzog::unfoldment::{
    ARCH_FORM_ACCENT, ARCH_FORM_CROWN_TRIM, ARCH_FORM_DARK_REVEAL, ARCH_FORM_DECAL,
    ARCH_FORM_DOOR, ARCH_FORM_MACHINE, ARCH_FORM_RIB, ARCH_FORM_SCREEN, ARCH_FORM_VENT,
    ARCH_FORM_WALL_MASONRY, ARCH_FORM_WALL_PANEL, ARCH_FORM_WALL_TIMBER,
};

#[path = "room_surface_form.rs"]
mod room_surface_form;

pub use room_surface_form::{
    SURFACE_FORM_SLOTS, SURFACE_FORM_ARCH_BASE, SYNTH_SURFACE_FORM_SLOTS, SURFACE_FORM_SLOT_BYTES, SURFACE_FACE_REFLECTANCE, SURFACE_FACE_RADIANCE,
    SURFACE_ATLAS_NONE, SURFACE_APPEARANCE_SAMPLE_BEFORE_FORM, SURFACE_APPEARANCE_ATLAS_OWNER_SHIFT, SURFACE_APPEARANCE_ATLAS_OWNER_MASK, SURFACE_APPEARANCE_MIP_OWNER_SHIFT, SurfaceFormGpu,
    compile_material_surface_form, ArchitectureSurfaceInput, SurfaceFormCarrierTriangle, select_room_surface_carrier, RoomSurfaceDispatch, upload_surface_carrier_table,
    upload_process_metadata_table, architecture_surface_form, architecture_surface_form_with_appearance, compile_architecture_surface_form, compile_surface_form, OBSERVED_DETAIL_FOOTPRINT_FULL,
    OBSERVED_DETAIL_FOOTPRINT_ZERO, observed_detail_keep, observed_detail_residual,
};
use room_surface_form::*;

/// Bounded CPU mirror of the shader's surface-form table.
#[derive(Clone, Debug)]
pub struct SurfaceFormTable {
    forms: Vec<SurfaceFormGpu>,
    arch_slots: std::collections::HashMap<ArchitectureFormKey, u32>,
    arch_next: usize,
    pub arch_dropped: usize,
    /// Monotone content revision; the renderer uploads only when it moves.
    revision: u64,
}

impl Default for SurfaceFormTable {
    fn default() -> Self {
        Self::new()
    }
}

impl SurfaceFormTable {
    pub fn new() -> Self {
        Self {
            forms: vec![SurfaceFormGpu::default(); SURFACE_FORM_SLOTS],
            arch_slots: std::collections::HashMap::new(),
            arch_next: SURFACE_FORM_ARCH_BASE + 1,
            arch_dropped: 0,
            revision: 1,
        }
    }

    pub fn reset_arch(&mut self) {
        self.revision = self.revision.wrapping_add(1);
        self.arch_slots.clear();
        self.arch_next = SURFACE_FORM_ARCH_BASE + 1;
        self.arch_dropped = 0;
        for form in &mut self.forms[SURFACE_FORM_ARCH_BASE..] {
            *form = SurfaceFormGpu::default();
        }
    }

    pub fn set_synth(&mut self, slot: usize, form: SurfaceFormGpu) -> Result<(), String> {
        if slot >= SYNTH_SURFACE_FORM_SLOTS {
            return Err("surface form synthetic slot is out of bounds".into());
        }
        form.validate()?;
        if self.forms[slot] != form {
            self.forms[slot] = form;
            self.revision = self.revision.wrapping_add(1);
        }
        Ok(())
    }

    /// Compile one CPU `rheo_dzog::SurfaceForm` row into bank 0 at `slot`.
    /// Measured reflectance/roughness/form/scale/atlas/mip/owner data pass
    /// through `compile_surface_form`; no architecture role prior is derived.
    pub fn set_observed_form(
        &mut self,
        slot: usize,
        form: &rheo_dzog::surface_form::SurfaceForm,
    ) -> Result<u32, String> {
        if slot >= SYNTH_SURFACE_FORM_SLOTS {
            return Err("surface form observed slot is out of bounds".into());
        }
        let gpu = compile_surface_form(form)?;
        if self.forms[slot] != gpu {
            self.forms[slot] = gpu;
            self.revision = self.revision.wrapping_add(1);
        }
        Ok(slot as u32)
    }

    /// Replace the observed/synthetic carrier bank (slots `0..256`) with direct
    /// CPU `rheo_dzog::SurfaceForm` rows. All rows are validated through
    /// `compile_surface_form` before any mutation (atomic refusal); input row
    /// index is the table row index. Observed rows preserve measured form and
    /// ownership data; inferred rows never carry radiance or observed pages.
    pub fn set_observed_forms(
        &mut self,
        forms: &[rheo_dzog::surface_form::SurfaceForm],
    ) -> Result<Vec<u32>, String> {
        if forms.len() > SYNTH_SURFACE_FORM_SLOTS {
            return Err(format!(
                "observed surface form table has {} rows, capacity {}",
                forms.len(),
                SYNTH_SURFACE_FORM_SLOTS
            ));
        }
        let mut compiled = Vec::with_capacity(forms.len());
        for (index, form) in forms.iter().enumerate() {
            let gpu = compile_surface_form(form)
                .map_err(|error| format!("observed surface form row {index}: {error}"))?;
            compiled.push(gpu);
        }
        self.forms[..SYNTH_SURFACE_FORM_SLOTS].fill(SurfaceFormGpu::default());
        for (slot, gpu) in compiled.into_iter().enumerate() {
            self.forms[slot] = gpu;
        }
        self.revision = self.revision.wrapping_add(1);
        Ok((0..forms.len() as u32).collect())
    }

    /// Replace the architecture/object form bank (base `SURFACE_FORM_ARCH_BASE`,
    /// slot 0 is the neutral fallback) with direct CPU `rheo_dzog::SurfaceForm`
    /// rows. Rows are compiled through `compile_surface_form` with no role or
    /// descriptor prior; identical compiled rows share a slot. Returns the row
    /// index for each input. Capacity overflow and validation errors are atomic.
    pub fn set_architecture_surface_forms(
        &mut self,
        forms: &[rheo_dzog::surface_form::SurfaceForm],
    ) -> Result<Vec<u32>, String> {
        let capacity = SURFACE_FORM_SLOTS - SURFACE_FORM_ARCH_BASE - 1;
        let mut compiled = Vec::with_capacity(forms.len());
        for (index, form) in forms.iter().enumerate() {
            let gpu = compile_surface_form(form)
                .map_err(|error| format!("architecture surface form row {index}: {error}"))?;
            compiled.push(gpu);
        }
        let mut unique: Vec<SurfaceFormGpu> = Vec::new();
        let mut rows = Vec::with_capacity(compiled.len());
        for gpu in compiled {
            let position = match unique.iter().position(|existing| *existing == gpu) {
                Some(position) => position,
                None => {
                    unique.push(gpu);
                    unique.len() - 1
                }
            };
            rows.push(position);
        }
        if unique.len() > capacity {
            return Err(format!(
                "architecture surface form table has {} unique rows, capacity {}",
                unique.len(),
                capacity
            ));
        }
        self.reset_arch();
        for (offset, gpu) in unique.iter().copied().enumerate() {
            self.forms[SURFACE_FORM_ARCH_BASE + 1 + offset] = gpu;
        }
        self.arch_next = SURFACE_FORM_ARCH_BASE + 1 + unique.len();
        Ok(rows
            .into_iter()
            .map(|position| (SURFACE_FORM_ARCH_BASE + 1 + position) as u32)
            .collect())
    }

    /// Intern one already-compiled form row into the architecture bank,
    /// deduplicating identical compiled records. Overflow reports the drop and
    /// returns the neutral fallback row.
    fn intern_arch_compiled(&mut self, form: SurfaceFormGpu) -> Result<u32, String> {
        form.validate()?;
        if let Some(index) = (SURFACE_FORM_ARCH_BASE + 1..self.arch_next)
            .find(|&index| self.forms[index] == form)
        {
            return Ok(index as u32);
        }
        if self.arch_next >= SURFACE_FORM_SLOTS {
            self.arch_dropped += 1;
            return Ok(SURFACE_FORM_ARCH_BASE as u32);
        }
        let index = self.arch_next;
        self.arch_next += 1;
        self.forms[index] = form;
        self.revision = self.revision.wrapping_add(1);
        Ok(index as u32)
    }

    pub fn intern_arch(
        &mut self,
        input: &ArchitectureSurfaceInput,
        form: SurfaceFormGpu,
    ) -> Result<u32, String> {
        form.validate()?;
        // The compiled form's provenance must be the same record that the
        // carrier input declares; a table intern cannot relabel a form.
        if form.seed[1] != origin_form_code(input.origin) || form.seed[3] != input.generation {
            return Err(
                "architecture form provenance does not match its carrier input (join law)"
                    .into(),
            );
        }
        let key = architecture_form_key(input);
        if let Some(&index) = self.arch_slots.get(&key) {
            return Ok(index);
        }
        if self.arch_next >= SURFACE_FORM_SLOTS {
            self.arch_dropped += 1;
            return Ok(SURFACE_FORM_ARCH_BASE as u32);
        }
        let index = self.arch_next;
        self.arch_next += 1;
        self.forms[index] = form;
        self.arch_slots.insert(key, index as u32);
        self.revision = self.revision.wrapping_add(1);
        Ok(index as u32)
    }

    pub fn form(&self, index: usize) -> Option<&SurfaceFormGpu> {
        self.forms.get(index)
    }

    pub fn arch_count(&self) -> usize {
        self.arch_next.saturating_sub(SURFACE_FORM_ARCH_BASE + 1)
    }

    pub fn bytes(&self) -> &[u8] {
        bytemuck::cast_slice(&self.forms)
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }
}

/// A bounded material pool with LRU residency. The pool is one active set over
/// material records: geometry keeps a logical index, the frame maps it to a
/// slot, and a record that does not fit is a labelled absence, not a silent
/// wrong colour.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MaterialPool {
    pub capacity: usize,
    /// Slot -> logical material index, -1 free.
    pub slots: Vec<i32>,
    /// Logical material -> slot.
    pub resident: std::collections::BTreeMap<u32, usize>,
    pub stamp: Vec<u64>,
    pub clock: u64,
    pub evicted: u64,
    pub absent: usize,
}

impl MaterialPool {
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            slots: vec![-1; capacity],
            resident: std::collections::BTreeMap::new(),
            stamp: vec![0; capacity],
            clock: 0,
            evicted: 0,
            absent: 0,
        }
    }

    /// Assign slots for the frame's used material set. Used materials keep
    /// their slot; a material only loses it to a less recently used one.
    pub fn assign(&mut self, used: &std::collections::BTreeSet<u32>) {
        self.absent = 0;
        for &logical in used {
            if self.resident.contains_key(&logical) {
                if let Some(slot) = self.resident.get(&logical).copied() {
                    self.stamp[slot] = self.clock;
                    self.clock = self.clock.wrapping_add(1);
                }
                continue;
            }
            let free = self.slots.iter().position(|slot| *slot < 0);
            let victim = match free {
                Some(slot) => Some(slot),
                None => {
                    let mut residency = Residency::new();
                    for slot in 0..self.capacity {
                        let logical = self.slots[slot];
                        if logical < 0 || !used.contains(&(logical as u32)) {
                            residency.push(Resident::new(
                                ResidentKind::Material,
                                slot as u64,
                                0.0,
                                self.stamp[slot],
                            ));
                        }
                    }
                    let victim = residency.lowest().map(|resident| resident.key as usize);
                    if victim.is_some() {
                        self.evicted = self.evicted.wrapping_add(1);
                    }
                    victim
                }
            };
            let Some(slot) = victim else {
                self.absent += 1;
                continue;
            };
            if self.slots[slot] >= 0 {
                self.resident.remove(&(self.slots[slot] as u32));
            }
            self.slots[slot] = logical as i32;
            self.resident.insert(logical, slot);
            self.stamp[slot] = self.clock;
            self.clock = self.clock.wrapping_add(1);
        }
    }

    pub fn slot_of(&self, logical: u32) -> Option<usize> {
        self.resident.get(&logical).copied()
    }
}

/// Derive a light from one emissive boundary above the declared power floor.
/// One owner: a boundary already paired with an authored light is skipped.
fn emitter_light(
    position: [f32; 3],
    radius: f32,
    color: [f32; 3],
    emission: f32,
    length: f32,
    existing: &[RoomLight],
    gain: f32,
) -> Option<RoomLight> {
    if emission <= 0.0 {
        return None;
    }
    let area = std::f32::consts::PI * radius * radius + std::f32::consts::TAU * radius * length;
    let power = emission * area;
    if power < EMISSIVE_LIGHT_FLOOR {
        return None;
    }
    let paired = existing.iter().any(|light| {
        let offset = [
            light.position[0] - position[0],
            light.position[1] - position[1],
            light.position[2] - position[2],
        ];
        (offset[0] * offset[0] + offset[1] * offset[1] + offset[2] * offset[2]).sqrt()
            <= radius + light.radius + 0.25
    });
    if paired {
        return None;
    }
    Some(RoomLight {
        position,
        color,
        intensity: power * gain,
        radius,
        direction: [0.0; 3],
        outer_cos: -1.0,
        inner_cos: -1.0,
        shadows: false,
        caustics: false,
        room: 0,
    })
}

/// Derive the light section from the frame's emissive implicit boundaries.
pub fn derived_emissive_lights_with_gain(
    capsules: &[Capsule],
    existing: &[RoomLight],
    gain: f32,
) -> Vec<RoomLight> {
    let mut lights = Vec::new();
    for capsule in capsules {
        let axis = [
            capsule.b[0] - capsule.a[0],
            capsule.b[1] - capsule.a[1],
            capsule.b[2] - capsule.a[2],
        ];
        let length = (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();
        let position = [
            0.5 * (capsule.a[0] + capsule.b[0]),
            0.5 * (capsule.a[1] + capsule.b[1]),
            0.5 * (capsule.a[2] + capsule.b[2]),
        ];
        if let Some(light) = emitter_light(
            position,
            capsule.radius,
            capsule.material.albedo,
            capsule.material.emission,
            length,
            existing,
            gain,
        ) {
            lights.push(light);
        }
    }
    lights
}

pub fn derived_emissive_lights(capsules: &[Capsule], existing: &[RoomLight]) -> Vec<RoomLight> {
    derived_emissive_lights_with_gain(
        capsules,
        existing,
        RenderCalibration::default().emissive_gain,
    )
}

/// A burning residual becomes a source by the same law an emissive boundary
/// uses: emitted radiance over one cell's area, no shadow stratum and no caustic
/// lens. It is a `RoomLight` like any other, not a new light type.
pub fn burn_lights_with_gain(
    sources: &[rheo_dzog::burn::BurnSource],
    existing: &[RoomLight],
    gain: f32,
) -> Vec<RoomLight> {
    let mut lights = Vec::new();
    for source in sources {
        let power = source.emission * source.area;
        if power < EMISSIVE_LIGHT_FLOOR {
            continue;
        }
        let radius = (source.area / std::f32::consts::PI).sqrt();
        let paired = existing.iter().any(|light| {
            let offset = [
                light.position[0] - source.position[0],
                light.position[1] - source.position[1],
                light.position[2] - source.position[2],
            ];
            (offset[0] * offset[0] + offset[1] * offset[1] + offset[2] * offset[2]).sqrt()
                <= radius + light.radius + 0.25
        });
        if paired {
            continue;
        }
        lights.push(RoomLight {
            position: source.position,
            color: source.color,
            intensity: power * gain,
            radius,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: false,
            caustics: false,
            room: 0,
        });
    }
    lights
}

pub fn burn_lights(
    sources: &[rheo_dzog::burn::BurnSource],
    existing: &[RoomLight],
) -> Vec<RoomLight> {
    burn_lights_with_gain(sources, existing, RenderCalibration::default().emissive_gain)
}

/// Derive lights from authored emissive sections before their geometry is
/// projected. A static lamp and a dynamic capsule follow the same rule.
pub fn derived_scene_lights(
    spheres: &[Sphere],
    capsules: &[Capsule],
    existing: &[RoomLight],
) -> Vec<RoomLight> {
    let gain = RenderCalibration::default().emissive_gain;
    let mut lights = Vec::new();
    for sphere in spheres {
        if let Some(light) = emitter_light(
            sphere.center,
            sphere.radius,
            sphere.material.albedo,
            sphere.material.emission,
            0.0,
            existing,
            gain,
        ) {
            lights.push(light);
        }
    }
    for capsule in capsules {
        let axis = [
            capsule.b[0] - capsule.a[0],
            capsule.b[1] - capsule.a[1],
            capsule.b[2] - capsule.a[2],
        ];
        let length = (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();
        let position = [
            0.5 * (capsule.a[0] + capsule.b[0]),
            0.5 * (capsule.a[1] + capsule.b[1]),
            0.5 * (capsule.a[2] + capsule.b[2]),
        ];
        if let Some(light) = emitter_light(
            position,
            capsule.radius,
            capsule.material.albedo,
            capsule.material.emission,
            length,
            existing,
            gain,
        ) {
            lights.push(light);
        }
    }
    lights
}

/// Present one clear frame so the compositor maps the window before the first
/// pipeline compile. A Wayland surface stays invisible until its first buffer;
/// the cold NVIDIA pipeline build can take a minute, so without this the user
/// sees no window at all.
pub fn present_clear_frame(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    surface: &wgpu::Surface<'_>,
) -> Result<(), String> {
    let frame = match surface.get_current_texture() {
        wgpu::CurrentSurfaceTexture::Success(frame)
        | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
        other => return Err(format!("map frame: {other:?}")),
    };
    {
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("dzog window map clear"),
        });
        {
            let _pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("dzog window map clear pass"),
                multiview_mask: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.02,
                            g: 0.025,
                            b: 0.03,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
        }
        queue.submit(Some(encoder.finish()));
    }
    queue.present(frame);
    Ok(())
}

/// Derive lights from emissive **mesh** sections. Emission is a per-sample
/// boundary field on observed triangles; the light is the material's total
/// emitted power at the area centroid, with the same floor, gain, and owner
/// rule as a capsule or sphere.
pub fn derived_observed_lights_with_gain(
    observed: &ObservedGeometry,
    materials: &[SyntheticMaterial],
    existing: &[RoomLight],
    gain: f32,
) -> Vec<RoomLight> {
    #[derive(Default)]
    struct Accum {
        area: f32,
        center: [f64; 3],
        emission: f32,
        color: [f32; 3],
    }
    struct Sample<'a> {
        triangle: &'a ObservedTriangle,
        /// The section's own vertex ids when the producer published them.
        corners: Option<[u32; 3]>,
        area: f32,
        emission: f32,
        material: u32,
    }
    let indexed = observed.vertex_indices.len() == observed.triangles.len();
    let mut samples = Vec::new();
    for (triangle_index, triangle) in observed.triangles.iter().enumerate() {
        let emission = triangle.albedo[3];
        if emission <= 0.0 {
            continue;
        }
        let encoded = triangle.normal[3];
        if encoded > -2.0 {
            continue;
        }
        let e1 = [
            triangle.p1[0] - triangle.p0[0],
            triangle.p1[1] - triangle.p0[1],
            triangle.p1[2] - triangle.p0[2],
        ];
        let e2 = [
            triangle.p2[0] - triangle.p0[0],
            triangle.p2[1] - triangle.p0[1],
            triangle.p2[2] - triangle.p0[2],
        ];
        let cross = [
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ];
        let area = 0.5 * (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt();
        if area <= 1.0e-9 {
            continue;
        }
        samples.push(Sample {
            triangle,
            corners: indexed.then(|| observed.vertex_indices[triangle_index]),
            area,
            emission,
            material: (-encoded - 2.0) as u32,
        });
    }
    // Weld the samples' corners: a shared boundary vertex joins two samples,
    // so one continuous emitter is one light while two disjoint props that
    // share one material are two. The material alone is not a region.
    fn root(parent: &mut [usize], mut index: usize) -> usize {
        while parent[index] != index {
            parent[index] = parent[parent[index]];
            index = parent[index];
        }
        index
    }
    // Join on the section's own vertex identity: a corner is the same vertex
    // only when the published position is bit-identical (the triangle set has
    // no index buffer, so the shared corner *is* the topology the section
    // published). There is no distance tolerance: an authored seam gap of any
    // size stays two props, and a shared edge written with the same corners
    // always joins.
    let key = |point: [f32; 4]| {
        let bits = |value: f32| if value == 0.0 { 0 } else { value.to_bits() };
        [bits(point[0]), bits(point[1]), bits(point[2])]
    };
    let mut parent: Vec<usize> = (0..samples.len()).collect();
    let mut first_index: std::collections::HashMap<u32, usize> =
        std::collections::HashMap::with_capacity(samples.len() * 3);
    let mut first_corner: std::collections::HashMap<[u32; 3], usize> =
        std::collections::HashMap::with_capacity(samples.len() * 3);
    for (index, sample) in samples.iter().enumerate() {
        if let Some(corners) = sample.corners {
            for corner in corners {
                match first_index.get(&corner).copied() {
                    Some(other) => {
                        let a = root(&mut parent, index);
                        let b = root(&mut parent, other);
                        if a != b {
                            parent[a] = b;
                        }
                    }
                    None => {
                        first_index.insert(corner, index);
                    }
                }
            }
        } else {
            for point in [sample.triangle.p0, sample.triangle.p1, sample.triangle.p2] {
                match first_corner.get(&key(point)).copied() {
                    Some(other) => {
                        let a = root(&mut parent, index);
                        let b = root(&mut parent, other);
                        if a != b {
                            parent[a] = b;
                        }
                    }
                    None => {
                        first_corner.insert(key(point), index);
                    }
                }
            }
        }
    }
    let mut groups: std::collections::BTreeMap<(u32, usize), Accum> =
        std::collections::BTreeMap::new();
    for (index, sample) in samples.iter().enumerate() {
        let region = root(&mut parent, index);
        let entry = groups.entry((sample.material, region)).or_default();
        let (triangle, area) = (sample.triangle, sample.area);
        entry.area += area;
        entry.emission = entry.emission.max(sample.emission);
        entry.center[0] +=
            (triangle.p0[0] + triangle.p1[0] + triangle.p2[0]) as f64 / 3.0 * f64::from(area);
        entry.center[1] +=
            (triangle.p0[1] + triangle.p1[1] + triangle.p2[1]) as f64 / 3.0 * f64::from(area);
        entry.center[2] +=
            (triangle.p0[2] + triangle.p1[2] + triangle.p2[2]) as f64 / 3.0 * f64::from(area);
        entry.color = [triangle.albedo[0], triangle.albedo[1], triangle.albedo[2]];
    }
    let mut lights = Vec::new();
    for ((material, _region), entry) in groups {
        if entry.area <= 0.0 {
            continue;
        }
        let position = [
            (entry.center[0] / f64::from(entry.area)) as f32,
            (entry.center[1] / f64::from(entry.area)) as f32,
            (entry.center[2] / f64::from(entry.area)) as f32,
        ];
        let radius = (entry.area / std::f32::consts::PI).sqrt().max(1.0e-4);
        let color = materials
            .get(material as usize)
            .map(|material| material.base)
            .unwrap_or(entry.color);
        if let Some(light) =
            emitter_light(position, radius, color, entry.emission, 0.0, existing, gain)
        {
            lights.push(light);
        }
    }
    lights
}

pub fn derived_observed_lights(
    observed: &ObservedGeometry,
    materials: &[SyntheticMaterial],
    existing: &[RoomLight],
) -> Vec<RoomLight> {
    derived_observed_lights_with_gain(
        observed,
        materials,
        existing,
        RenderCalibration::default().emissive_gain,
    )
}

/// The two strongest shadow-casting lights, in slot order. A source that does
/// not cast shadows never takes a stratum; the caller's enable flag is the
/// section-table switch, not a second selection.
pub fn select_shadow_lights(lights: &[RoomLight], enabled: bool) -> [Option<u32>; 4] {
    select_shadow_lights_budgeted(lights, enabled, 4)
}

/// Shadow-light selection with a scene quality budget. The strongest casters
/// fill the first `budget` slots; unused slots are disabled, not reordered.
pub fn select_shadow_lights_budgeted(
    lights: &[RoomLight],
    enabled: bool,
    budget: u32,
) -> [Option<u32>; 4] {
    if !enabled {
        return [None; 4];
    }
    let mut residency = Residency::new();
    for (index, light) in lights.iter().enumerate() {
        if light.shadows {
            residency.push(Resident::new(
                ResidentKind::Shadow,
                index as u64,
                light.intensity,
                0,
            ));
        }
    }
    let selected = residency.select(budget.clamp(1, 4) as usize);
    [0, 1, 2, 3].map(|slot| selected.get(slot).map(|resident| resident.key as u32))
}

/// One explicit record of what the renderer actually did. Counts are the
/// projection used for this frame, not the scene's requested arrays.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RenderReport {
    pub width: u32,
    pub height: u32,
    pub field_on: bool,
    pub sparse: bool,
    pub active_bricks: usize,
    pub total_bricks: usize,
    pub gi_bounces: u32,
    pub gi_residual: f32,
    pub lights: usize,
    pub section_templates: usize,
    pub section_instances: usize,
    pub section_dropped: usize,
    /// Number of shadow strata dispatched this frame (0-2).
    pub shadow_lights: usize,
    pub gi_dropped_bricks: usize,
    pub materials_dropped: usize,
    /// Dynamic mesh pieces (one per connected component). Includes the
    /// GPU-cloth pieces, which have no CPU `mesh.pieces` entry.
    pub dynamic_mesh_pieces: usize,
    /// How many of `dynamic_mesh_pieces` are GPU-cloth pieces (rim/free
    /// links). The audit subtracts these to compare against the frame's CPU
    /// section: while the cloth was live the two could never agree, and the
    /// audit reported "report dynamic mesh differs from the frame section"
    /// on every cloth shot.
    pub gpu_cloth_pieces: usize,
    /// How many of `dynamic_mesh_pieces` are GPU fracture-wave debris pieces.
    pub gpu_fracture_pieces: usize,
    /// Resident material records in the pool, and cumulative LRU evictions.
    pub materials_resident: usize,
    pub materials_evicted: u64,
    /// Atlas tiles holding a texture this frame, and cumulative evictions.
    pub textures_active: usize,
    pub textures_evicted: usize,
    pub capsule_uploads: u64,
    pub dynamic_stability: SectionStability,
    pub panels: usize,
    pub spheres: usize,
    pub charts: usize,
    pub portals: usize,
    pub gi_bytes: usize,
    pub coarse_bytes: usize,
    pub terrain_bytes: usize,
    pub page_bytes: usize,
    pub observed_triangles: usize,
    pub observed_nodes: usize,
    pub observed_lightmaps: usize,
    /// True when the last observed upload is retained because this frame had
    /// no observed target. The frame is a labelled fallback, not a failure.
    pub observed_stale: bool,
    /// True when the requested observed geometry exceeded the upload caps and
    /// the previous upload (or the base tier) is shown instead.
    pub observed_overflow: bool,
    /// True when the observed BVH/page roots were structurally invalid and
    /// the previous upload is retained.
    pub observed_bvh_invalid: bool,
    pub gi_updates: u64,
    pub gi_dirty_bricks: usize,
    /// Dynamic mesh section triangles and refits on the fixed page root.
    pub dynamic_mesh_triangles: usize,
    pub dynamic_mesh_refits: u64,
    /// Per-piece validity: rebuilt vs reused pieces on this frame's refit.
    pub dynamic_piece_refits: u64,
    pub dynamic_piece_reused: u64,
    pub dynamic_mesh_generation: u64,
    /// The section's provenance: `Inferred`, never `Observed`.
    pub dynamic_mesh_provenance: SectionProvenance,
}

/// Build the dynamic section's page tree: median splits over the longest axis
/// until the fixed node range is full, with leaves in contiguous triangle
/// order. Returns the reordered triangles and the nodes (root first).
/// The dynamic section's page trees: one median split per connected piece.
/// Each piece gets its own root and triangle range; the topology is reused
/// while every piece's triangle count holds, only bounds are refit.
/// A stable slot for one dynamic piece. The slot's triangle and node ranges do
/// not move when other pieces are added or removed, so a tear in the cloth does
/// not rewrite the static wall.
/// Persistent upload buffers for the GPU-expanded cloth section (v3 P4):
/// recreated only when vertex/index counts outgrow capacity.
struct GpuClothBuffers {
    positions: wgpu::Buffer,
    rest: wgpu::Buffer,
    forms: wgpu::Buffer,
    indices: wgpu::Buffer,
    rim_links: wgpu::Buffer,
    vertex_cap: usize,
    index_cap: usize,
    rim_link_cap: usize,
}

/// Persistent storage buffers for closed-form GPU fracture-wave debris.
struct FractureBuffers {
    waves: wgpu::Buffer,
    shards: wgpu::Buffer,
    laws: wgpu::Buffer,
    poses: wgpu::Buffer,
    node_ranges: wgpu::Buffer,
    wave_cap: usize,
    shard_cap: usize,
    law_cap: usize,
    pose_cap: usize,
    node_cap: usize,
}

#[derive(Clone, Debug)]
struct DynamicSlot {
    tri_base: usize,
    tri_capacity: usize,
    tri_count: usize,
    node_base: usize,
    node_capacity: usize,
    root: u32,
    generation: u64,
}

/// The median-split leaf target and the exact node capacity derived from it.
/// One kd-tree per piece; a stable slot reserves exactly its tree.
const DYNAMIC_LEAF_TARGET: usize = 32;

fn piece_node_capacity(count: usize) -> usize {
    let leaf_max = count.div_ceil(DYNAMIC_LEAF_TARGET).max(1);
    let leaves = count.div_ceil(leaf_max).max(1);
    (2 * leaves - 1).max(1)
}

/// Build one piece's tree inside its stable slot. The leaf triangle indices are
/// relative to the dynamic page; the node roots are absolute.
fn build_piece_tree(
    piece: &crate::field_scene::DynamicPiece,
    tri_base: u32,
    node_base: u32,
) -> (Vec<ObservedTriangle>, Vec<ObservedNode>, u32) {
    let count = piece.triangles.len();
    let mut order: Vec<usize> = (0..count).collect();
    let mut nodes = Vec::new();
    let leaf_max = count.div_ceil(DYNAMIC_LEAF_TARGET).max(1);
    let root = build_dynamic_node(
        &mut nodes,
        &mut order,
        &piece.triangles,
        0,
        count,
        leaf_max,
        piece_node_capacity(count),
        node_base,
        tri_base,
    );
    let ordered = order.iter().map(|index| piece.triangles[*index]).collect();
    (ordered, nodes, root)
}

/// Bounds-only block tree for GPU-expanded pieces (v3 P4): leaves are
/// consecutive blocks of `leaf_max` triangles (the same leaf target the
/// median-split builder derives from `piece_node_capacity`), internal
/// bounds are exact unions of triangle bounds. Triangle order is the
/// caller's index order (records are expanded in place), so no reorder
/// copy is needed; traversal correctness is order-independent.
fn build_block_tree(
    tri_bounds: &[([f32; 3], [f32; 3])],
    leaf_max: usize,
    tri_base: u32,
    node_base: u32,
) -> (Vec<ObservedNode>, u32) {
    fn build_range(
        nodes: &mut Vec<ObservedNode>,
        bounds: &[([f32; 3], [f32; 3])],
        start: usize,
        end: usize,
        leaf_max: usize,
        node_offset: u32,
        tri_offset: u32,
    ) -> u32 {
        let slot = nodes.len();
        nodes.push(ObservedNode {
            min: [0.0; 4],
            max: [0.0; 4],
            first: 0,
            right: 0,
            count: 0,
            pad: 0,
        });
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        for (lo, hi) in &bounds[start..end] {
            for axis in 0..3 {
                min[axis] = min[axis].min(lo[axis]);
                max[axis] = max[axis].max(hi[axis]);
            }
        }
        let count = end - start;
        if count <= leaf_max {
            nodes[slot] = ObservedNode {
                min: [min[0], min[1], min[2], 0.0],
                max: [max[0], max[1], max[2], 0.0],
                first: tri_offset + start as u32,
                right: 0,
                count: count as u32,
                pad: 0,
            };
        } else {
            let leaves = count.div_ceil(leaf_max).max(1);
            let left_blocks = (leaves / 2).max(1);
            let mid = (start + left_blocks * leaf_max).min(end - 1);
            let left = build_range(nodes, bounds, start, mid, leaf_max, node_offset, tri_offset);
            let right = build_range(nodes, bounds, mid, end, leaf_max, node_offset, tri_offset);
            nodes[slot] = ObservedNode {
                min: [min[0], min[1], min[2], 0.0],
                max: [max[0], max[1], max[2], 0.0],
                first: left,
                right,
                count: 0,
                pad: 0,
            };
        }
        DYNAMIC_NODE_BASE as u32 + node_offset + slot as u32
    }
    let mut nodes = Vec::new();
    let root = build_range(
        &mut nodes,
        tri_bounds,
        0,
        tri_bounds.len(),
        leaf_max.max(1),
        node_base,
        tri_base,
    );
    (nodes, root)
}

fn build_dynamic_node(
    nodes: &mut Vec<ObservedNode>,
    order: &mut [usize],
    triangles: &[ObservedTriangle],
    start: usize,
    end: usize,
    leaf_max: usize,
    budget: usize,
    node_offset: u32,
    tri_offset: u32,
) -> u32 {
    let slot = nodes.len();
    nodes.push(ObservedNode {
        min: [0.0; 4],
        max: [0.0; 4],
        first: 0,
        right: 0,
        count: 0,
        pad: 0,
    });
    let count = end - start;
    // The budget is the slots this subtree may use, including its own. A split
    // needs three; without one, the subtree is a leaf. Pass the budget down so
    // a left subtree can never consume the right subtree's slot.
    let can_split = count > leaf_max && budget >= 3;
    if !can_split {
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        for index in &order[start..end] {
            for point in [
                triangles[*index].p0,
                triangles[*index].p1,
                triangles[*index].p2,
            ] {
                for axis in 0..3 {
                    min[axis] = min[axis].min(point[axis]);
                    max[axis] = max[axis].max(point[axis]);
                }
            }
        }
        nodes[slot] = ObservedNode {
            min: [min[0], min[1], min[2], 0.0],
            max: [max[0], max[1], max[2], 0.0],
            first: tri_offset + start as u32,
            right: 0,
            count: count as u32,
            pad: 0,
        };
        return DYNAMIC_NODE_BASE as u32 + node_offset + slot as u32;
    }
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for index in &order[start..end] {
        for point in [
            triangles[*index].p0,
            triangles[*index].p1,
            triangles[*index].p2,
        ] {
            for axis in 0..3 {
                min[axis] = min[axis].min(point[axis]);
                max[axis] = max[axis].max(point[axis]);
            }
        }
    }
    let axis = (0..3)
        .max_by(|left, right| (max[*left] - min[*left]).total_cmp(&(max[*right] - min[*right])))
        .unwrap_or(0);
    let mid = start + count / 2;
    order[start..end].select_nth_unstable_by(mid - start, |left, right| {
        let centroid = |index: usize| {
            let triangle = &triangles[index];
            (triangle.p0[axis] + triangle.p1[axis] + triangle.p2[axis]) / 3.0
        };
        centroid(*left).total_cmp(&centroid(*right))
    });
    let left_budget = (budget - 1) / 2;
    let right_budget = budget - 1 - left_budget;
    let left = build_dynamic_node(
        nodes,
        order,
        triangles,
        start,
        mid,
        leaf_max,
        left_budget,
        node_offset,
        tri_offset,
    );
    let right = build_dynamic_node(
        nodes,
        order,
        triangles,
        mid,
        end,
        leaf_max,
        right_budget,
        node_offset,
        tri_offset,
    );
    nodes[slot] = ObservedNode {
        min: [min[0], min[1], min[2], 0.0],
        max: [max[0], max[1], max[2], 0.0],
        first: left,
        right,
        count: 0,
        pad: 0,
    };
    DYNAMIC_NODE_BASE as u32 + node_offset + slot as u32
}

/// The slot identity of one dynamic piece. A minted body key is the identity:
/// the array ordinal only disambiguates pieces that share a key *and* did not
/// mint one, so a reordering can never move a body's slot.
fn dynamic_piece_identity(piece: &crate::field_scene::DynamicPiece, occurrence: u32) -> (u64, u32) {
    if piece.body != 0 {
        (piece.body, 0)
    } else {
        (piece.key, occurrence)
    }
}

#[cfg(test)]
#[path = "room_tests/dynamic_cap_tests.rs"]
mod dynamic_cap_tests;

/// One audit of the frame's active set and the renderer's report: every
/// selection is in bounds, nothing was silently dropped, and a simulated
/// section is `Inferred`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FrameAudit {
    pub pages: usize,
    pub resident_pages: usize,
    pub stale_pages: usize,
    pub bricks: usize,
    pub charts: usize,
    pub lights: usize,
    pub sections: usize,
    pub materials: usize,
    pub dynamic_mesh: usize,
    pub dynamic_pieces: usize,
    pub dynamic_piece_bounds: Vec<([f32; 3], [f32; 3])>,
    pub strata: usize,
}

/// Audit one prepared frame against the renderer's own report. This reads the
/// one active set; it does not build a second selection.
pub fn audit_frame(
    scene: &RoomScene,
    frame: &PreparedFrame,
    report: &RenderReport,
) -> Result<FrameAudit, Vec<String>> {
    let mut issues = Vec::new();
    let cells = frame.support_counts[0] + frame.support_counts[1] + frame.support_counts[2];
    if cells != frame.support.len() {
        issues.push(format!(
            "support counts {cells} do not cover {} cells",
            frame.support.len()
        ));
    }
    let mut seen_pages: Vec<[i32; 3]> = Vec::new();
    for key in &frame.active.pages {
        if seen_pages.contains(key) {
            issues.push(format!("page {key:?} selected twice"));
        }
        seen_pages.push(*key);
    }
    for key in &frame.active.pages {
        if !frame
            .page_snapshot
            .pages
            .iter()
            .any(|(page, _, _)| page == key)
        {
            issues.push(format!("active page {key:?} is not in the snapshot"));
        }
    }
    let resident_pages = frame
        .page_snapshot
        .pages
        .iter()
        .filter(|(_, state, _)| *state == PageState::Resident)
        .count();
    let stale_pages = frame
        .page_snapshot
        .pages
        .iter()
        .filter(|(_, state, _)| *state == PageState::Stale)
        .count();
    if frame.brick_stats.active_bricks > frame.brick_stats.total_bricks {
        issues.push("active bricks exceed the brick table".into());
    }
    if report.active_bricks != frame.brick_stats.active_bricks
        || report.total_bricks != frame.brick_stats.total_bricks
    {
        issues.push(format!(
            "report bricks {}/{} differ from the frame {}/{}",
            report.active_bricks,
            report.total_bricks,
            frame.brick_stats.active_bricks,
            frame.brick_stats.total_bricks
        ));
    }
    let mut seen_charts: Vec<usize> = Vec::new();
    for chart in &frame.active.charts {
        if *chart >= scene.field_charts.len() {
            issues.push(format!("chart {chart} is outside the authored set"));
        }
        if seen_charts.contains(chart) {
            issues.push(format!("chart {chart} selected twice"));
        }
        seen_charts.push(*chart);
    }
    if report.charts != frame.active.charts.len() {
        issues.push(format!(
            "report charts {} differ from the active set {}",
            report.charts,
            frame.active.charts.len()
        ));
    }
    if frame.lights.len() != frame.light_provenance.len() {
        issues.push("light section and its provenance differ in length".into());
    }
    if frame.lights_active && report.lights != frame.lights.len() {
        issues.push(format!(
            "report lights {} differ from the frame {}",
            report.lights,
            frame.lights.len()
        ));
    }
    let mut seen_lights: Vec<u32> = Vec::new();
    for light in &frame.active.lights {
        if *light as usize >= frame.lights.len() {
            issues.push(format!("light {light} is outside the light section"));
        }
        if seen_lights.contains(light) {
            issues.push(format!("light {light} selected twice"));
        }
        seen_lights.push(*light);
    }
    let mut strata: Vec<crate::field_scene::FieldStratum> = Vec::new();
    for stratum in &frame.active.strata {
        if strata.contains(stratum) {
            issues.push(format!("stratum {stratum:?} selected twice"));
        }
        strata.push(*stratum);
    }
    if strata.is_empty() {
        issues.push("the active set names no stratum".into());
    }
    if frame.materials.len() > 256 {
        issues.push(format!(
            "material table {} exceeds the shader's 256 slots",
            frame.materials.len()
        ));
    }
    let mut seen_materials: Vec<u32> = Vec::new();
    for material in &frame.active.materials {
        if *material as usize >= frame.materials.len() {
            issues.push(format!("material {material} is outside the table"));
        }
        if seen_materials.contains(material) {
            issues.push(format!("material {material} selected twice"));
        }
        seen_materials.push(*material);
    }
    if report.materials_dropped != 0 {
        issues.push(format!("{0} materials dropped", report.materials_dropped));
    }
    if let Some(observed) = &scene.observed
        && observed.material_textures.len() > MAX_MATERIAL_INDICES
    {
        issues.push(format!(
            "material table {} exceeds the shader's tile map of {MAX_MATERIAL_INDICES}",
            observed.material_textures.len()
        ));
    }
    match &frame.probes {
        Some(probes) => {
            if probes.bricks != frame.active.bricks {
                issues.push("probe bricks differ from the active brick set".into());
            }
            if probes.provenance != SectionProvenance::Inferred {
                issues.push("probe section is not Inferred".into());
            }
            if let Some(key) = probes
                .pages
                .iter()
                .find(|key| !frame.active.pages.contains(key))
            {
                issues.push(format!("probe page {key:?} is not active"));
            }
        }
        None => issues.push("the frame carries no probe section".into()),
    }
    if report.section_templates > crate::field_scene::MAX_SECTION_TEMPLATES
        || report.section_instances > crate::field_scene::MAX_SECTION_INSTANCES
    {
        issues.push("section table exceeds its caps".into());
    }
    if report.section_dropped != 0 {
        issues.push(format!("{} sections dropped", report.section_dropped));
    }
    if report.observed_overflow || report.observed_bvh_invalid {
        issues.push("the observed tier fell back".into());
    }
    let dynamic_pieces = frame
        .dynamic_mesh
        .as_ref()
        .map(|mesh| mesh.pieces.len())
        .unwrap_or(0);
    let mut dynamic_piece_bounds = Vec::with_capacity(dynamic_pieces);
    let dynamic_mesh = frame
        .dynamic_mesh
        .as_ref()
        .map(|mesh| mesh.pieces.iter().map(|piece| piece.triangles.len()).sum())
        .unwrap_or(0);
    if let Some(mesh) = &frame.dynamic_mesh {
        if mesh.generation == 0 {
            issues.push("dynamic mesh has no generation".into());
        }
        if mesh.pieces.is_empty() || dynamic_mesh > MAX_DYNAMIC_TRIS {
            issues.push(format!(
                "dynamic mesh triangles {dynamic_mesh} outside 1..={MAX_DYNAMIC_TRIS}"
            ));
        }
        for piece in &mesh.pieces {
            dynamic_piece_bounds.push((piece.bounds_min, piece.bounds_max));
            if piece.triangles.is_empty() {
                issues.push("dynamic piece has no triangles".into());
            }
            for triangle in &piece.triangles {
                let encoded = triangle.normal[3];
                if encoded <= -2.0 {
                    let material = (-encoded - 2.0) as usize;
                    if material >= frame.materials.len() {
                        issues.push(format!(
                            "dynamic triangle material {material} is outside the table {}",
                            frame.materials.len()
                        ));
                        break;
                    }
                }
            }
        }
        if mesh.provenance != SectionProvenance::Inferred {
            issues.push(format!(
                "dynamic mesh provenance {:?} is not Inferred",
                mesh.provenance
            ));
        }
        // The report counts the GPU-cloth triangles (rim/free links) as part
        // of the dynamic section; the frame's CPU pieces do not contain them.
        // Comparing the two raw totals failed on every cloth shot.
        let gpu_cloth_tris = frame
            .gpu_cloth
            .as_ref()
            .map_or(0, |g| (g.held_indices.len() + g.free_indices.len()) / 3);
        let gpu_fracture_tris = frame
            .gpu_fracture
            .as_ref()
            .map_or(0, |g| g.shards.len() * 12);
        let expected_tris = dynamic_mesh + gpu_cloth_tris + gpu_fracture_tris;
        if report.dynamic_mesh_triangles != expected_tris
            || report.dynamic_mesh_generation != mesh.generation
            || report.dynamic_mesh_provenance != mesh.provenance
            || report
                .dynamic_mesh_pieces
                .saturating_sub(report.gpu_cloth_pieces)
                .saturating_sub(report.gpu_fracture_pieces)
                != mesh.pieces.len()
        {
            issues.push(format!(
                "report dynamic mesh differs from the frame section: report tris {} gen {} prov {:?} pieces {}+{} vs frame tris {} gen {} prov {:?} pieces {}",
                report.dynamic_mesh_triangles,
                report.dynamic_mesh_generation,
                report.dynamic_mesh_provenance,
                report.dynamic_mesh_pieces,
                report.gpu_cloth_pieces,
                dynamic_mesh,
                mesh.generation,
                mesh.provenance,
                mesh.pieces.len(),
            ));
        }
    } else if let Some(fr) = frame.gpu_fracture.as_ref() {
        let expected = fr.shards.len() * 12;
        let pieces = usize::from(expected > 0);
        if report.dynamic_mesh_triangles != expected || report.dynamic_mesh_pieces != pieces {
            issues.push(format!(
                "report dynamic fracture tris {} pieces {} differs from frame {} / {}",
                report.dynamic_mesh_triangles,
                report.dynamic_mesh_pieces,
                expected,
                pieces,
            ));
        }
    } else if report.dynamic_mesh_triangles != 0 {
        issues.push("report has a dynamic mesh the frame does not".into());
    }
    if issues.is_empty() {
        Ok(FrameAudit {
            pages: frame.active.pages.len(),
            resident_pages,
            stale_pages,
            bricks: frame.brick_stats.active_bricks,
            charts: frame.active.charts.len(),
            lights: frame.lights.len(),
            sections: report.section_instances,
            materials: frame.materials.len(),
            dynamic_mesh,
            dynamic_pieces,
            dynamic_piece_bounds,
            strata: strata.len(),
        })
    } else {
        Err(issues)
    }
}

impl RoomScene {
    /// Name the first broken scene relation before any GPU upload. The
    /// renderer never silently truncates a requested array.
    pub fn validate(&self) -> Result<(), String> {
        let finite = |values: &[f32]| values.iter().all(|value| value.is_finite());
        if !finite(&self.camera.position)
            || !self.camera.yaw.is_finite()
            || !self.camera.pitch.is_finite()
            || !self.camera.fov_deg.is_finite()
            || !(1.0..179.0).contains(&self.camera.fov_deg)
        {
            return Err("camera is invalid".into());
        }
        if !finite(&self.room_min)
            || !finite(&self.room_max)
            || (0..3).any(|axis| self.room_min[axis] >= self.room_max[axis])
        {
            return Err("room bounds are invalid".into());
        }
        for (index, light) in self.lights.iter().enumerate() {
            if !finite(&light.position)
                || !finite(&light.color)
                || !finite(&light.direction)
                || !light.intensity.is_finite()
                || !light.radius.is_finite()
                || light.intensity < 0.0
                || light.radius < 0.0
                || !light.outer_cos.is_finite()
                || !light.inner_cos.is_finite()
                || light.inner_cos < light.outer_cos - 1.0e-6
            {
                return Err(format!("light {index} is invalid"));
            }
        }
        if self.panels.len() > MAX_PANELS {
            return Err(format!(
                "scene panels {} exceed {}",
                self.panels.len(),
                MAX_PANELS
            ));
        }
        for (index, panel) in self.panels.iter().enumerate() {
            if !finite(&panel.min)
                || !finite(&panel.max)
                || panel.material.validate().is_err()
                || panel.min[0] > panel.max[0]
                || panel.min[1] > panel.max[1]
                || panel.min[2] > panel.max[2]
                || (0..3).any(|axis| {
                    panel.min[axis] < self.room_min[axis] || panel.max[axis] > self.room_max[axis]
                })
            {
                return Err(format!("panel {index} is invalid or outside the room"));
            }
        }
        if self.capsules.len() > MAX_CAPSULES {
            return Err(format!(
                "scene capsules {} exceed {}",
                self.capsules.len(),
                MAX_CAPSULES
            ));
        }
        for (index, capsule) in self.capsules.iter().enumerate() {
            if !finite(&capsule.a)
                || !finite(&capsule.b)
                || capsule.material.validate().is_err()
                || !capsule.radius.is_finite()
                || capsule.radius <= 0.0
            {
                return Err(format!("capsule {index} is invalid"));
            }
        }
        if self.spheres.len() > MAX_SPHERES {
            return Err(format!(
                "scene spheres {} exceed {}",
                self.spheres.len(),
                MAX_SPHERES
            ));
        }
        for (index, sphere) in self.spheres.iter().enumerate() {
            if !finite(&sphere.center)
                || !sphere.radius.is_finite()
                || sphere.radius <= 0.0
                || !finite(&sphere.material.albedo)
                || !sphere.material.emission.is_finite()
                || !sphere.material.transmission.is_finite()
                || !sphere.material.ior.is_finite()
                || sphere.material.ior <= 0.0
                || !sphere.material.metallic.is_finite()
                || !sphere.material.roughness.is_finite()
                || !finite(&sphere.material.absorption)
                || !sphere.material.density.is_finite()
            {
                return Err(format!("sphere {index} is invalid"));
            }
        }
        for (index, chart) in self.field_charts.iter().enumerate() {
            if !finite(&chart.min)
                || !finite(&chart.max)
                || !chart.priority.is_finite()
                || !chart.medium_density.is_finite()
                || !chart.medium_radius.is_finite()
                || !finite(&chart.medium_albedo)
                || !chart.gi_albedo.iter().all(|value| value.is_finite())
                || chart
                    .gi_albedo
                    .iter()
                    .any(|value| !(0.0..=1.0).contains(value))
                || chart.min[0] > chart.max[0]
                || chart.min[1] > chart.max[1]
                || chart.min[2] > chart.max[2]
            {
                return Err(format!("field chart {index} is invalid"));
            }
        }
        if self.portals.len() > MAX_PORTALS {
            return Err(format!(
                "scene portals {} exceed {}",
                self.portals.len(),
                MAX_PORTALS
            ));
        }
        for (index, portal) in self.portals.iter().enumerate() {
            if !finite(&portal.min)
                || !finite(&portal.max)
                || !portal.openness.is_finite()
                || !(0.0..=1.0).contains(&portal.openness)
                || portal.min[0] > portal.max[0]
                || portal.min[1] > portal.max[1]
                || portal.min[2] > portal.max[2]
                || (0..3).any(|axis| {
                    portal.min[axis] < self.room_min[axis] || portal.max[axis] > self.room_max[axis]
                })
            {
                return Err(format!("portal {index} is invalid or outside the room"));
            }
        }
        for (index, sector) in self.sectors.iter().enumerate() {
            if !finite(&sector.0)
                || !finite(&sector.1)
                || (0..3).any(|axis| sector.0[axis] >= sector.1[axis])
                || (!self.options.outdoor_page
                    && (0..3).any(|axis| {
                        sector.0[axis] < self.room_min[axis] || sector.1[axis] > self.room_max[axis]
                    }))
            {
                return Err(format!("sector {index} is invalid or outside the room"));
            }
        }
        if let Some((min, max)) = self.side_room
            && (!finite(&min) || !finite(&max) || (0..3).any(|axis| min[axis] >= max[axis]))
        {
            return Err("side room is invalid".into());
        }
        if let Some((min, max)) = self.portal
            && (!finite(&min) || !finite(&max) || (0..3).any(|axis| min[axis] > max[axis]))
        {
            return Err("legacy portal is invalid".into());
        }
        if let Some(terrain) = &self.terrain {
            let mut layers = vec![&terrain.far];
            if let Some(near) = &terrain.near {
                layers.push(near);
            }
            for (index, layer) in layers.into_iter().enumerate() {
                if !finite(&layer.min)
                    || !finite(&layer.max)
                    || (0..3).any(|axis| layer.min[axis] >= layer.max[axis])
                    || layer.dims != TERRAIN_DIMS
                    || layer.heights.len() != TERRAIN_DIMS[0] * TERRAIN_DIMS[1]
                    || !finite(&layer.heights)
                    || !finite(&layer.albedo)
                    || !layer.roughness.is_finite()
                {
                    return Err(format!("terrain layer {index} is invalid"));
                }
            }
        }
        if let Some(snapshot) = &self.page_snapshot {
            if !snapshot.page_size.is_finite() || snapshot.page_size <= 0.0 {
                return Err("page snapshot size is invalid".into());
            }
            if snapshot.pages.len() > MAX_PAGE_RECORDS {
                return Err(format!(
                    "page snapshot {} exceed {}",
                    snapshot.pages.len(),
                    MAX_PAGE_RECORDS
                ));
            }
        }
        if !self.options.gi_albedo.is_finite()
            || !self.options.gi_threshold.is_finite()
            || !self.options.field_gain.is_finite()
        {
            return Err("render options are invalid".into());
        }

        self.validate_observed()?;
        Ok(())
    }

    /// Cheap per-frame checks: camera, lights, panels, pages. Geometry,
    /// lightmaps, and BVH are validated once per observed generation.
    pub fn validate_without_observed(&self) -> Result<(), String> {
        let clone = RoomScene {
            residual: None,
            observed: None,
            ..self.clone()
        };
        clone.validate()
    }

    /// Validate the observed triangle/node/lightmap upload.
    pub fn validate_observed(&self) -> Result<(), String> {
        let finite = |values: &[f32]| values.iter().all(|value| value.is_finite());
        if let Some(observed) = &self.observed {
            if observed.triangles.len() > MAX_OBSERVED_TRIS {
                return Err(format!(
                    "observed triangles {} exceed {MAX_OBSERVED_TRIS}",
                    observed.triangles.len()
                ));
            }
            if observed.nodes.len() > MAX_OBSERVED_NODES {
                return Err(format!(
                    "observed nodes {} exceed {MAX_OBSERVED_NODES}",
                    observed.nodes.len()
                ));
            }
            if observed.lightmaps.len() > MAX_OBSERVED_LIGHTMAPS {
                return Err(format!(
                    "observed lightmaps {} exceed {MAX_OBSERVED_LIGHTMAPS}",
                    observed.lightmaps.len()
                ));
            }
            if !observed.triangles.is_empty() && observed.nodes.is_empty() {
                return Err("observed BVH has no nodes for its triangles".into());
            }
            if observed
                .page_roots
                .iter()
                .any(|root| *root as usize >= observed.nodes.len())
            {
                return Err("observed page root is outside the BVH".into());
            }
            if observed
                .page_tri_base
                .iter()
                .any(|base| *base as usize >= observed.triangles.len())
            {
                return Err("observed page triangle base is outside the buffer".into());
            }
            if observed.triangles.iter().any(|triangle| {
                !finite(&triangle.p0) || !finite(&triangle.p1) || !finite(&triangle.p2)
            }) {
                return Err("observed triangle is not finite".into());
            }
            if observed.nodes.iter().any(|node| {
                !finite(&node.min)
                    || !finite(&node.max)
                    || node.min[0] > node.max[0]
                    || node.min[1] > node.max[1]
                    || node.min[2] > node.max[2]
            }) {
                return Err("observed BVH node is invalid".into());
            }
        }
        Ok(())
    }
}

/// Classical-limit explicate projection oracle over the shared observed
/// seed/contact state. The core HM5 observer projection and GPU display pass
/// own the p-set correction; this type is the demoted classical-limit path
/// retained for parity/oracle comparison until HM8 deletion.
pub struct ClassicalLimitProjection {
    pipeline: Option<wgpu::RenderPipeline>,
    base_pipeline: Option<wgpu::RenderPipeline>,
    trace_pipeline: Option<wgpu::RenderPipeline>,
    raster_pipeline: Option<wgpu::RenderPipeline>,
    gbuffer_pipeline: wgpu::RenderPipeline,
    capsule_depth_pipeline: wgpu::RenderPipeline,
    sphere_depth_pipeline: wgpu::RenderPipeline,
    classical_limit_primary_pipeline: wgpu::RenderPipeline,
    deferred_secondary_pipeline: Option<wgpu::RenderPipeline>,
    secondary_module: Option<wgpu::ShaderModule>,
    has_secondary_materials: bool,
    mask_pipeline: Option<wgpu::RenderPipeline>,
    resolve_module: wgpu::ShaderModule,
    deferred_layout: wgpu::PipelineLayout,
    gbuffer_debug_pipeline: Option<wgpu::RenderPipeline>,
    gbuffer_layout: wgpu::BindGroupLayout,
    gbuffer_bind: Option<wgpu::BindGroup>,
    debug_gbuffer: bool,
    shadow_mask_debug: bool,
    gbuffer_views: Vec<wgpu::TextureView>,
    /// Per-pixel residual legibility: two channels on the one support.
    residual_tex: wgpu::Texture,
    residual_params: wgpu::Buffer,
    light_params: wgpu::Buffer,
    residual_hash: u64,
    /// The content-addressed pipeline cache this renderer was built with.
    /// Held so the driver's cache object outlives the pipelines it served.
    pipeline_cache: wgpu::PipelineCache,
    gbuffer_depth_view: Option<wgpu::TextureView>,
    /// The observed pass's depth attachment: the rasterizer's per-pixel hit
    /// for the fused surface. Read back so appearance can be sampled at the
    /// same hit the geometry resolved (the dense face's law), instead of at
    /// a 12 cm-quantized vertex colour.
    gbuffer_depth: Option<wgpu::Texture>,
    /// The observed pass's per-pixel triangle id (`R32Uint`). Read back with
    /// the depth so a caller can skip observed appearance on inferred
    /// triangles (DMESH4 provenance) without a second visibility pass.
    gbuffer_visibility: Option<wgpu::Texture>,
    gbuffer_size: (u32, u32),
    base_only: bool,
    trace_only: bool,
    deferred: bool,
    /// The measured depth field is the primary visibility surface (see
    /// `set_observed_depth`). While armed, the fused density carrier does not
    /// composite over the traced image.
    observed_depth: bool,
    bind_group: wgpu::BindGroup,
    extra_bind: wgpu::BindGroup,
    /// Field-native density carrier: march pipeline + grid buffers +
    /// output texture + params/bind for the composite pass. Present
    /// but disabled (dummy 1x1) until set_density_grid is called.
    density_march: Option<crate::topology::DensityMarch>,
    density_cells: Option<(wgpu::Buffer, wgpu::Buffer, u32)>,
    density_meta: Option<([f32; 3], [u32; 3], f32, f32)>,
    density_tex: Option<(wgpu::Texture, wgpu::TextureView, (u32, u32))>,
    density_params: wgpu::Buffer,
    density_bind: wgpu::BindGroup,
    density_layout: wgpu::BindGroupLayout,
    density_comp_pipeline: wgpu::RenderPipeline,
    extra_buffer: wgpu::Buffer,
    shadow_params: wgpu::Buffer,
    shadow_visibility: wgpu::Buffer,
    shadow_pipeline: wgpu::ComputePipeline,
    shadow_bind: wgpu::BindGroup,
    shadow_field_enabled: bool,
    /// The two selected shadow lights and their positions; the render pass
    /// dispatches one field per slot when the relation changes.
    shadow_lights: [u32; 4],
    shadow_positions: [[f32; 3]; 4],
    shadow_params_base: [u8; 80],
    /// Key of the last dispatched shadow visibility relation.
    shadow_hash: u64,
    shadow_dispatched: u64,
    /// The sky slot's content digest: the host writes it once per support.
    sky_field_digest: u64,
    /// The v2 sparse Field–Region Complex, when a caller uploads one.
    holons: HolonTable,
    holons_source: Option<std::sync::Arc<rheo_dzog::holon::HolonPack>>,
    /// The scene's coarse support before the holon projection. A holon upload
    /// reprojects this base; it never accumulates a second support.
    base_support: Vec<u8>,
    /// One open fraction per portal, cached from the one support's aperture.
    portal_state: [f32; MAX_PORTALS],
    base_aperture: Vec<f32>,
    base_aperture_sub: Vec<f32>,
    base_room: ([f32; 3], [f32; 3]),
    /// Pack/holon support projection cache: the projected grid is a pure
    /// function of the immutable pack arc, grid dims and room bounds. The
    /// source arc is held so its allocation address cannot be reused while
    /// the cache is live.
    pack_support_key: Option<([usize; 3], [u32; 3], [u32; 3])>,
    pack_support_source: Option<std::sync::Arc<rheo_dzog::holon::HolonPack>>,
    pack_support_cache: Option<(Vec<u8>, [usize; 3], Vec<f32>, Vec<f32>)>,
    holon_support_cells: usize,
    holon_generation_seen: u64,
    capsules_uploaded_count: usize,
    capsule_uploads: u64,
    camera: wgpu::Buffer,
    lights: wgpu::Buffer,
    panels: wgpu::Buffer,
    capsules: wgpu::Buffer,
    spheres: wgpu::Buffer,
    gi_dims: [usize; 3],
    gi_storage: wgpu::Texture,
    gi_sample: wgpu::Texture,
    gi_direct_sample: wgpu::Texture,
    gi_moment_storage: wgpu::Texture,
    gi_moment_sample: wgpu::Texture,
    gi_albedo_tex: wgpu::Texture,
    gi_sparse: bool,
    gi_copy_dims: [usize; 3],
    gi_brick_index: wgpu::Texture,
    gi_active: wgpu::Buffer,
    gi_brick_dims: [usize; 3],
    gi_active_count: usize,
    gi_coarse_dims: [usize; 3],
    gi_coarse_tex: wgpu::Texture,
    gi_coarse_b: wgpu::Texture,
    gi_coarse_sample: wgpu::Texture,
    gi_coarse_pipeline: wgpu::ComputePipeline,
    gi_coarse_cascade_pipeline: wgpu::ComputePipeline,
    gi_coarse_moment_pipeline: wgpu::ComputePipeline,
    gi_coarse_bind: wgpu::BindGroup,
    gi_coarse_cascade_bind_a: wgpu::BindGroup,
    gi_coarse_cascade_bind_b: wgpu::BindGroup,
    gi_coarse_moment_bind: wgpu::BindGroup,
    gi_sparse_cascade_pipeline: wgpu::ComputePipeline,
    gi_sparse_cascade_bind: wgpu::BindGroup,
    gi_sparse_update_pipeline: wgpu::ComputePipeline,
    terrain_tex: wgpu::Texture,
    page_table: wgpu::Buffer,
    observed_tris: wgpu::Buffer,
    observed_nodes: wgpu::Buffer,
    observed_lightmaps: wgpu::Texture,
    observed_triangles: usize,
    observed_leaf_triangles: usize,
    observed_leaf_nodes: usize,
    architecture_triangles: usize,
    architecture_nodes: usize,
    architecture_root: u32,
    architecture_generation: u64,
    architecture_axis: [f32; 2],
    architecture_center_u: f32,
    architecture_floor_y: f32,
    architecture_ceil_y: f32,
    architecture_light_gain: f32,
    architecture_bounce_gain: f32,
    architecture_sky_visual_gain: f32,
    architecture_haze: [f32; 4],
    architecture_material: [f32; 4],
    render_calibration: RenderCalibration,
    architecture_lights: Vec<RoomLight>,
    architecture_sky_lights: Vec<RoomLight>,
    observed_nodes_len: usize,
    observed_hidden: bool,
    observed_lightmap_count: usize,
    observed_lightmap_hash: u64,
    gi_albedo_hash: u64,
    gi_albedo_cache: Vec<u8>,
    /// The form actually uploaded this frame (RGBA), for representation
    /// invariant fixtures.
    gi_albedo_uploaded: Vec<u8>,
    dynamic_mesh_generation: u64,
    dynamic_mesh_triangles: usize,
    dynamic_gpu_cloth_pieces: usize,
    dynamic_gpu_fracture_pieces: usize,
    dynamic_gpu_fracture_tris: usize,
    dynamic_mesh_roots: Vec<u32>,
    dynamic_fracture_roots: Vec<u32>,
    fracture_pipeline: Option<crate::fracture_wave::FractureWaveGpu>,
    fracture_buffers: Option<FractureBuffers>,
    fracture_slot: Option<DynamicSlot>,
    fracture_generation: u64,
    fracture_clock_bits: u32,
    fracture_max_level: u32,
    dynamic_mesh_pieces: usize,
    observed_emitters: Vec<RoomLight>,
    observed_emitters_generation: u64,
    dynamic_mesh_refits: u64,
    dynamic_slots: std::collections::HashMap<(u64, u32), DynamicSlot>,
    /// Kept for lazy GPU-cloth refit construction on first use.
    device: wgpu::Device,
    cloth_refit: Option<crate::bvh_refit::BvhRefit>,
    gpu_cloth_buffers: Option<GpuClothBuffers>,
    gpu_cloth_generation: u64,
    gpu_cloth_uploaded_generation: u64,
    /// Slots whose identity left the frame. A sustained fire changes piece
    /// identities as bodies tear; without reuse the arena grows until it
    /// overflows after a few shots.
    dynamic_free: Vec<DynamicSlot>,
    dynamic_next_tri: usize,
    dynamic_next_node: usize,
    dynamic_piece_refits: u64,
    dynamic_piece_reused: u64,
    dynamic_mesh_provenance: SectionProvenance,
    observed_generation: u64,
    observed_geometry_generation: u64,
    observed_validated: Option<u64>,
    observed_stale: bool,
    observed_overflow: bool,
    observed_bvh_invalid: bool,
    /// Video-derived radiance is display-referred already: the display pass
    /// must not re-grade it (exposure + filmic curve brightened observed
    /// pixels ~8% and clipped highlights to white).
    display_identity: bool,
    /// One field excitation for this frame; `None` is no pulse (the resting
    /// scene). The field is renderer state, not a scene branch.
    pulse: Option<PulseFrame>,
    observed_tri_cap: usize,
    observed_node_cap: usize,
    observed_page_roots: wgpu::Buffer,
    observed_textures: wgpu::Texture,
    /// Separate per-material de-lit field atlas (F1.2). It owns its mip
    /// chain; observed material atlas tiles never share this storage.
    field_atlas: wgpu::Texture,
    /// Witness-warp view arrays (fixed 32 layers, written in place so the
    /// main bind group never needs rebuilding) + slot params uniform.
    wit_color_tex: wgpu::Texture,
    wit_depth_tex: wgpu::Texture,
    wit_params: wgpu::Buffer,
    material_tiles: wgpu::Buffer,
    synthetic_materials: wgpu::Buffer,
    surface_forms: wgpu::Buffer,
    surface_form_table: SurfaceFormTable,
    surface_form_revision: u64,
    /// Bounded GPU carrier registry (binding 66): one validated row per carrier
    /// kind, uploaded whenever the table changes.
    surface_carriers: wgpu::Buffer,
    surface_carrier_table: SurfaceCarrierGpuTable,
    surface_carrier_hash: u64,
    /// Bounded dynamic process metadata table (binding 67) for capsules,
    /// spheres and panels; absent rows leave the legacy path untouched.
    process_metadata: wgpu::Buffer,
    process_metadata_rows: Vec<ProcessMetadataGpu>,
    process_metadata_hash: u64,
    observed_texture_hash: u64,
    observed_texture_count: usize,
    /// Material -> texture index from the observed scene (rebuilt on change).
    observed_material_textures: Vec<i32>,
    /// Texture index -> resident atlas tile; the frame's residency relation.
    texture_tile: std::collections::BTreeMap<i32, u32>,
    /// Tile -> texture index, -1 when free.
    tile_texture: Vec<i32>,
    tile_stamp: Vec<u64>,
    tile_clock: u64,
    material_tile_map: Vec<u32>,
    /// Tile-only map, before the slot is packed into the high bits.
    material_tile_base: Vec<u32>,
    /// A baked observed material atlas is resident (tiles 0-3).
    field_texture_enabled: bool,
    /// The wall-material albedo splits, in the deconvolved albedo space.
    field_thresholds: [f32; 2],
    /// Seed appearance bands as vec4 sides: metadata + 3 vec4 per band.
    holon_bands: wgpu::Buffer,
    textures_active: usize,
    textures_evicted: usize,
    textures_uploaded: usize,
    caustic_tex: wgpu::Texture,
    caustic_params: wgpu::Buffer,
    caustic_charts: Vec<crate::caustic::RefractiveChart>,
    caustic_hash: u64,
    gi_support_mask: wgpu::Texture,
    gi_aperture: wgpu::Texture,
    dynamic_aperture_gen: u64,
    dynamic_aperture_scratch: Vec<f32>,
    gi_support_counts: [usize; 3],
    active_light_count: usize,
    active_lights: Vec<RoomLight>,
    active_capsule_count: usize,
    section_templates: usize,
    section_instances: usize,
    section_dropped: usize,
    materials_dropped: usize,
    material_pool: MaterialPool,
    material_pool_len: usize,
    /// Cached active material set keyed by observed/dynamic geometry relation.
    used_material_cache: Option<(u64, std::collections::BTreeSet<u32>)>,
    materials_resident: usize,
    materials_evicted: u64,
    dynamic_stability: SectionStability,
    support_mask_hash: u64,
    /// The support/aperture record was rewritten since the last render; the
    /// GI solve must restart on the new relation instead of freezing.
    gi_support_dirty: bool,
    terrain_uploaded: bool,
    gi_brick_table: Vec<[u32; 3]>,
    gi_brick_stats: GiBrickStats,
    gi_pipeline: wgpu::ComputePipeline,
    optics: wgpu::Texture,
    optics_support: wgpu::Texture,
    optics_dims: [usize; 3],
    medium_active: bool,
    medium_bounds: ([f32; 3], [f32; 3], [usize; 3]),
    medium_scatter: Option<ParticipatingMedium>,
    medium_bricks: Vec<crate::field_scene::MediumBrick>,
    medium_was_full: bool,
    optical_scale: f32,
    scatter_dims: [usize; 3],
    scatter_storage: wgpu::Texture,
    scatter_sample: wgpu::Texture,
    scatter_support: wgpu::Texture,
    scatter_pipeline: wgpu::ComputePipeline,
    local_dims: [usize; 3],
    local_storage: wgpu::Texture,
    local_sample: wgpu::Texture,
    local_pipeline: wgpu::ComputePipeline,
    field_charts: wgpu::Buffer,
    field_storage: wgpu::Texture,
    field_sample: wgpu::Texture,
    field_index: wgpu::Texture,
    field_pipeline: wgpu::ComputePipeline,
    field_gi_direct: wgpu::Texture,
    field_gi_direct_sample: wgpu::Texture,
    field_gi_storage: wgpu::Texture,
    field_gi_sample: wgpu::Texture,
    field_gi_moment_storage: wgpu::Texture,
    field_gi_moment_sample: wgpu::Texture,
    field_gi_bind: wgpu::BindGroup,
    field_gi_direct_pipeline: wgpu::ComputePipeline,
    field_gi_cascade_pipeline: wgpu::ComputePipeline,
    gi_params: wgpu::Buffer,
    portals: wgpu::Buffer,
    gi_cascade_pipeline: wgpu::ComputePipeline,
    gi_cascade_bind: wgpu::BindGroup,
    gi_bounces: u32,
    gi_period: u32,
    gi_frame: u64,
    gi_initialized: bool,
    gi_updates: u64,
    gi_dirty_bricks: usize,
    gi_update_cursor: usize,
    gi_update_batch: usize,
    /// Convergence key and run for the *field* alone: camera and dynamic frame
    /// are excluded, because diffuse transport is view-independent.
    field_key: u64,
    field_run: u32,
    /// Frames since the field was last dirtied; settles after a full solve.
    field_settle: u32,
    field_any_dirty: bool,
    gi_last_keys: Vec<[u32; 3]>,
    gi_last_lights: Vec<([f32; 3], f32)>,
    /// A converged static scene does not re-upload or re-solve.
    static_key: u64,
    static_run: u32,
    gi_last_bricks: usize,
    field_chart_count: usize,
    /// Chart-GI solve mask for the selected chart slots. The page scene solves
    /// only its sun/page charts; the room's local chart GI is a refinement the
    /// water view does not need. The scatter source stays on for every chart.
    chart_gi_mask: u32,
    /// Per-chart field-source hash; an unchanged chart skips the scatter-source
    /// pass. The source includes the chart medium and the lights it uses.
    field_source_hashes: Vec<u64>,
    field_source_mask: u32,
    chart_gi_valid: bool,
    chart_gi_key: u64,
    fxaa_pipeline: wgpu::RenderPipeline,
    fxaa_layout: wgpu::BindGroupLayout,
    fxaa_sampler: wgpu::Sampler,
    scene_color: Option<wgpu::Texture>,
    scene_view: Option<wgpu::TextureView>,
    provenance: Option<wgpu::Texture>,
    provenance_view: Option<wgpu::TextureView>,
    fxaa_uniform: wgpu::Buffer,
    fxaa_bind: Option<wgpu::BindGroup>,
    bloom_bright_pipeline: wgpu::RenderPipeline,
    bloom_blur_pipeline: wgpu::RenderPipeline,
    bloom_layout: wgpu::BindGroupLayout,
    bloom_sampler: wgpu::Sampler,
    bloom_bright_uniform: wgpu::Buffer,
    bloom_blur_h_uniform: wgpu::Buffer,
    bloom_blur_v_uniform: wgpu::Buffer,
    bloom_a: Option<wgpu::Texture>,
    bloom_a_view: Option<wgpu::TextureView>,
    bloom_b: Option<wgpu::Texture>,
    bloom_b_view: Option<wgpu::TextureView>,
    bloom_bright_bind: Option<wgpu::BindGroup>,
    bloom_ab_bind: Option<wgpu::BindGroup>,
    bloom_ba_bind: Option<wgpu::BindGroup>,
    taa_pipeline: wgpu::RenderPipeline,
    taa_layout: wgpu::BindGroupLayout,
    taa_sampler: wgpu::Sampler,
    taa_uniform: wgpu::Buffer,
    resolved: Option<wgpu::Texture>,
    resolved_view: Option<wgpu::TextureView>,
    taa_a: Option<wgpu::Texture>,
    taa_a_view: Option<wgpu::TextureView>,
    taa_b: Option<wgpu::Texture>,
    taa_b_view: Option<wgpu::TextureView>,
    taa_binds: [Option<wgpu::BindGroup>; 2],
    ldr_fxaa_pipeline: wgpu::RenderPipeline,
    ldr_fxaa_layout: wgpu::BindGroupLayout,
    ldr_fxaa_uniform: wgpu::Buffer,
    ldr_fxaa_binds: [Option<wgpu::BindGroup>; 2],
    taa_key: u64,
    taa_run: u32,
    taa_index: usize,
    scene_size: [u32; 2],
    /// Dynamic page tree reused while the triangle count holds.
    /// Hash of the static optics/scatter support relation.
    support_upload_hash: u64,
    /// Hash of the chart-index relation.
    field_index_hash: u64,
    format: wgpu::TextureFormat,
    billboards: Vec<PresentationRecord>,
    billboard_pipelines: [Option<wgpu::RenderPipeline>; 4],
    billboard_layout: Option<wgpu::BindGroupLayout>,
    billboard_bind: Option<wgpu::BindGroup>,
    billboard_uniform: Option<wgpu::Buffer>,
    billboard_vertices: Option<wgpu::Buffer>,
    screen_uniform: Option<wgpu::Buffer>,
    billboard_vertex_count: u32,
    billboard_atlas: (u32, u32),
    /// Observer/UI screen layers composited after the scene (shared transport,
    /// isolated from world radiance/GI/depth). Four blend-state pipelines key
    /// by `composition_index`.
    screen_layers: Vec<PresentationRecord>,
    screen_pipelines: [Option<wgpu::RenderPipeline>; 4],
    screen_layout: Option<wgpu::BindGroupLayout>,
    screen_bind: Option<wgpu::BindGroup>,
    screen_vertices: Option<wgpu::Buffer>,
    screen_vertex_count: u32,
    screen_atlas: (u32, u32),
}

/// Compatibility name for the demoted classical-limit projection oracle.
pub type RoomRenderer = ClassicalLimitProjection;

/// Still-frame 2x lattice: the four subpixel positions of a 2x supersample.
/// A finite Halton set is not exactly centred; the lattice is, and it is the
/// same four samples the 2x reference averages.
const STILL_LATTICE: [[f32; 2]; 4] = [[-0.25, -0.25], [0.25, -0.25], [-0.25, 0.25], [0.25, 0.25]];

fn taa_camera_key(scene: &RoomScene, width: u32, height: u32) -> u64 {
    let mut hash = 1469598103934665603u64;
    let mut put = |bits: u64| {
        hash ^= bits;
        hash = hash.wrapping_mul(1099511628211);
    };
    for value in scene.camera.position {
        put(value.to_bits() as u64);
    }
    put(scene.camera.yaw.to_bits() as u64);
    put(scene.camera.pitch.to_bits() as u64);
    put(scene.camera.fov_deg.to_bits() as u64);
    put(scene.options.exposure.to_bits() as u64);
    put(scene.options.bloom as u64);
    put(scene.options.bloom_threshold.to_bits() as u64);
    put(scene.options.bloom_strength.to_bits() as u64);
    put(scene.options.taa as u64);
    put(scene.options.fxaa as u64);
    put(scene.options.taa_samples as u64);
    put(((width as u64) << 32) | height as u64);
    hash
}

/// Resolve the coarse support's authority. A published `HolonPack` wins; an
/// observed frame (no pack) is used exactly as published; neither means the
/// scene's authored support builder. The renderer's base support is always one
/// of these projections, never a second edit path.
fn select_support_authority(
    pack: Option<&rheo_dzog::holon::HolonPack>,
    dims: [usize; 3],
    room_min: [f32; 3],
    room_max: [f32; 3],
    frame: Option<(&[u8], [usize; 3], &[f32])>,
) -> Result<Option<(Vec<u8>, [usize; 3], Vec<f32>, Option<Vec<f32>>)>, String> {
    if let Some(pack) = pack {
        let cells = dims[0] * dims[1] * dims[2];
        let sub_cells = cells * APERTURE_SUB * APERTURE_SUB * APERTURE_SUB;
        let mut support = vec![1u8; cells];
        let mut aperture = vec![1.0f32; cells];
        let mut aperture_sub = vec![0.0f32; sub_cells];
        pack.project_support_sub(
            dims,
            room_min,
            room_max,
            APERTURE_SUB,
            &mut support,
            &mut aperture,
            &mut aperture_sub,
        )?;
        let mut counts = [0usize; 3];
        for value in &support {
            match *value {
                0 => counts[2] += 1,
                2 => counts[1] += 1,
                _ => counts[0] += 1,
            }
        }
        return Ok(Some((support, counts, aperture, Some(aperture_sub))));
    }
    Ok(frame.map(|(support, counts, aperture)| {
        (support.to_vec(), counts, aperture.to_vec(), None)
    }))
}

#[cfg(test)]
#[path = "room_tests/support_authority_tests.rs"]
mod support_authority_tests;

/// CPU box-filter mip chain for the field atlas. Returns `(width, height,
/// rgba)` per level, including level 0. The chain owns its own texture and is
/// independent of the observed material atlas mips.
fn field_atlas_mip_chain(rgba: &[u8], width: u32, height: u32) -> Vec<(u32, u32, Vec<u8>)> {
    if width == 0 || height == 0 || rgba.len() != (width as usize * height as usize * 4) {
        return Vec::new();
    }
    let mut levels = Vec::with_capacity(FIELD_ATLAS_MIPS);
    let mut level_w = width;
    let mut level_h = height;
    let mut current = rgba.to_vec();
    levels.push((level_w, level_h, current.clone()));
    while levels.len() < FIELD_ATLAS_MIPS && (level_w > 1 || level_h > 1) {
        let nw = (level_w / 2).max(1);
        let nh = (level_h / 2).max(1);
        let mut next = vec![0u8; (nw as usize * nh as usize * 4) as usize];
        for y in 0..nh {
            for x in 0..nw {
                for channel in 0..4 {
                    let mut sum = 0u32;
                    for dy in 0..2 {
                        for dx in 0..2 {
                            let sx = (x * 2 + dx).min(level_w - 1);
                            let sy = (y * 2 + dy).min(level_h - 1);
                            let src = ((sy as usize * level_w as usize + sx as usize) * 4
                                + channel as usize)
                                as usize;
                            sum += current[src] as u32;
                        }
                    }
                    let dst = ((y as usize * nw as usize + x as usize) * 4 + channel as usize)
                        as usize;
                    next[dst] = (sum / 4) as u8;
                }
            }
        }
        levels.push((nw, nh, next.clone()));
        current = next;
        level_w = nw;
        level_h = nh;
    }
    levels
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
struct PresentationVertex {
    position: [f32; 4],
    uv: [f32; 2],
    alpha: f32,
    mode: u32,
}

/// Pack RGBA8 presentation textures into one atlas texture rows in input
/// order. Shared by world billboards and observer/UI screen layers.
fn create_presentation_atlas(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    items: &[(u32, u32, &[u8])],
) -> Result<(wgpu::TextureView, u32, u32, Vec<usize>), String> {
    if items.is_empty() {
        return Err("presentation atlas needs at least one texture".into());
    }
    let max_dim = device.limits().max_texture_dimension_2d;
    let max_width = items.iter().map(|(width, _, _)| *width).max().unwrap_or(1);
    if max_width == 0 {
        return Err("presentation atlas width must be non-zero".into());
    }
    let aw = max_width.div_ceil(64) * 64;
    let mut offsets = Vec::with_capacity(items.len());
    let mut total = 0u32;
    for (_, height, _) in items {
        if *height == 0 {
            return Err("presentation atlas height must be non-zero".into());
        }
        offsets.push(total as usize);
        total = total
            .checked_add(*height)
            .ok_or_else(|| "presentation atlas height overflow".to_string())?;
    }
    if aw > max_dim || total > max_dim {
        return Err(format!(
            "presentation atlas {aw}x{total} exceeds device limit {max_dim}"
        ));
    }
    let ah = total.max(1);
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: aw,
            height: ah,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    for ((width, height, rgba), offset) in items.iter().zip(offsets.iter()) {
        let expected = (*width as usize)
            .checked_mul(*height as usize)
            .and_then(|pixels| pixels.checked_mul(4))
            .ok_or_else(|| "presentation texture dimensions overflow".to_string())?;
        if rgba.len() != expected {
            return Err(format!(
                "presentation texture has {} rgba bytes, expected {expected}",
                rgba.len()
            ));
        }
        let mut data = vec![0u8; aw as usize * *height as usize * 4];
        for row in 0..*height as usize {
            let src = row * *width as usize * 4;
            let dst = row * aw as usize * 4;
            let len = *width as usize * 4;
            data[dst..dst + len].copy_from_slice(&rgba[src..src + len]);
        }
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: 0,
                    y: *offset as u32,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            &data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(aw * 4),
                rows_per_image: Some(*height),
            },
            wgpu::Extent3d {
                width: *width,
                height: *height,
                depth_or_array_layers: 1,
            },
        );
    }
    Ok((view, aw, ah, offsets))
}

/// One active-set presentation upload bundle. Missing payloads are left
/// unchanged; supplied payloads go through `RoomRenderer::set_presentation`.
pub struct PresentationUpload<'a> {
    pub billboards: Option<&'a [PresentationRecord]>,
    pub screen_layers: Option<&'a [PresentationRecord]>,
    pub process_metadata: Option<&'a [PresentationRecord]>,
}

impl ClassicalLimitProjection {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        gi_dims: [usize; 3],
        optics_dims: [usize; 3],
        scatter_dims: [usize; 3],
        local_dims: [usize; 3],
    ) -> Result<Self, String> {
        Self::new_with_gi(
            device,
            queue,
            format,
            gi_dims,
            optics_dims,
            scatter_dims,
            local_dims,
            false,
            false,
            true,
        )
    }

    /// The headless reference renderer: dense GI, no debug or diagnostic
    /// pipelines. Diagnostic entries duplicate the heavy resolve call sites and
    /// dominate a shader variant's cold compile; the generator does not use
    /// them.
    pub fn new_reference(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        gi_dims: [usize; 3],
        optics_dims: [usize; 3],
        scatter_dims: [usize; 3],
        local_dims: [usize; 3],
    ) -> Result<Self, String> {
        Self::new_with_gi(
            device,
            queue,
            format,
            gi_dims,
            optics_dims,
            scatter_dims,
            local_dims,
            false,
            false,
            false,
        )
    }

    pub fn new_sparse(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        gi_dims: [usize; 3],
        optics_dims: [usize; 3],
        scatter_dims: [usize; 3],
        local_dims: [usize; 3],
    ) -> Result<Self, String> {
        Self::new_with_gi(
            device,
            queue,
            format,
            gi_dims,
            optics_dims,
            scatter_dims,
            local_dims,
            true,
            false,
            false,
        )
    }

    /// A renderer that also builds the debug G-buffer pipeline. Product
    /// renderers skip it; the pipeline is one more cold shader compile.
    #[allow(clippy::too_many_arguments)]
    pub fn new_sparse_debug(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        gi_dims: [usize; 3],
        optics_dims: [usize; 3],
        scatter_dims: [usize; 3],
        local_dims: [usize; 3],
    ) -> Result<Self, String> {
        Self::new_with_gi(
            device,
            queue,
            format,
            gi_dims,
            optics_dims,
            scatter_dims,
            local_dims,
            true,
            true,
            false,
        )
    }

    /// A renderer with the merged/base/trace/raster diagnostics. The product
    /// deferred path does not build them; `--e1` does.
    #[allow(clippy::too_many_arguments)]
    pub fn new_sparse_full(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        gi_dims: [usize; 3],
        optics_dims: [usize; 3],
        scatter_dims: [usize; 3],
        local_dims: [usize; 3],
    ) -> Result<Self, String> {
        Self::new_with_gi(
            device,
            queue,
            format,
            gi_dims,
            optics_dims,
            scatter_dims,
            local_dims,
            true,
            false,
            true,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn new_with_gi(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        gi_dims: [usize; 3],
        optics_dims: [usize; 3],
        scatter_dims: [usize; 3],
        local_dims: [usize; 3],
        sparse: bool,
        debug_pipelines: bool,
        diagnostic_pipelines: bool,
    ) -> Result<Self, String> {
        if gi_dims.contains(&0) || gi_dims.iter().any(|size| *size > 64) {
            return Err("GI dims must be in 1..=64".into());
        }
        let gi_tex_dims = if sparse { GI_ATLAS_DIMS } else { gi_dims };
        let gi_brick_dims = [
            gi_dims[0].div_ceil(GI_BRICK_DIMS[0]),
            gi_dims[1].div_ceil(GI_BRICK_DIMS[1]),
            gi_dims[2].div_ceil(GI_BRICK_DIMS[2]),
        ];
        let gi_coarse_dims = [
            gi_dims[0].div_ceil(GI_COARSE_DIV),
            gi_dims[1].div_ceil(GI_COARSE_DIV),
            gi_dims[2].div_ceil(GI_COARSE_DIV),
        ];
        if optics_dims.contains(&0) || optics_dims.iter().any(|size| *size > 64) {
            return Err("optical dims must be in 1..=64".into());
        }
        if scatter_dims.contains(&0) || scatter_dims.iter().any(|size| *size > 64) {
            return Err("scatter dims must be in 1..=64".into());
        }
        if local_dims.contains(&0) || local_dims.iter().any(|size| *size > 64) {
            return Err("local scatter dims must be in 1..=64".into());
        }
        let shader = room_shader_text();
        // Pipeline cache, keyed by the shader source itself. Every probe in a
        // fresh process pays the driver's full pipeline compile (measured 15 s
        // for a 9-frame probe, 120 s+ when the driver takes a bad path). The
        // cache is Vulkan-backed and content-addressed: a WGSL edit changes
        // the key, so a stale cache can never mask a shader change. Quality is
        // untouched: the same source compiles to the same pipelines.
        let (pipeline_cache, pipeline_cache_hash) = pipeline_cache_for(&device, shader.as_ref());
        let visibility_source = visibility_shader_source(shader.as_ref());
        if rheo_env::var("DZOG_PIPELINE_TIME").is_ok() {
            eprintln!("visibility shader {} bytes", visibility_source.len());
        }
        let visibility_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("dzog room visibility shader"),
            source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Owned(visibility_source)),
        });
        let diagnostic_module = if diagnostic_pipelines || debug_pipelines {
            let diagnostic_source = diagnostic_shader_source(shader.as_ref());
            if rheo_env::var("DZOG_PIPELINE_TIME").is_ok() {
                eprintln!("diagnostic shader {} bytes", diagnostic_source.len());
            }
            Some(device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("dzog room diagnostic shader"),
                source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Owned(diagnostic_source)),
            }))
        } else {
            None
        };
        let resolve_source = resolve_shader_source(shader.as_ref());
        if rheo_env::var("DZOG_PIPELINE_TIME").is_ok() {
            eprintln!(
                "room shader {} bytes, resolve {} bytes",
                shader.len(),
                resolve_source.len()
            );
        }
        let resolve_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("dzog room resolve shader"),
            source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Owned(resolve_source)),
        });
        let transport_source = transport_shader_source(shader.as_ref());
        if rheo_env::var("DZOG_PIPELINE_TIME").is_ok() {
            eprintln!("transport shader {} bytes", transport_source.len());
        }
        let transport_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("dzog room transport shader"),
            source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Owned(transport_source)),
        });
        let entry = |binding: u32, ty: wgpu::BindingType| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT | wgpu::ShaderStages::COMPUTE,
            ty,
            count: None,
        };
        let entry_vertex = |binding: u32, ty: wgpu::BindingType| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT
                | wgpu::ShaderStages::COMPUTE
                | wgpu::ShaderStages::VERTEX,
            ty,
            count: None,
        };
        let storage = |read_only: bool| wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only },
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("dzog room layout"),
            entries: &[
                entry_vertex(
                    0,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(1, storage(true)),
                entry_vertex(
                    3,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(
                    4,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                ),
                entry(
                    6,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                entry(
                    7,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
                entry(
                    8,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                ),
                entry_vertex(
                    9,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(
                    10,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                ),
                entry(
                    11,
                    wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        view_dimension: wgpu::TextureViewDimension::D3,
                    },
                ),
                entry(
                    12,
                    wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        view_dimension: wgpu::TextureViewDimension::D3,
                    },
                ),
                entry(
                    13,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                ),
                entry(
                    14,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                ),
                entry(
                    15,
                    wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: wgpu::TextureFormat::Rgba16Float,
                        view_dimension: wgpu::TextureViewDimension::D3,
                    },
                ),
                entry(
                    16,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(
                    17,
                    wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        view_dimension: wgpu::TextureViewDimension::D3,
                    },
                ),
                entry(
                    18,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                ),
                entry(
                    19,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Uint,
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                ),
                entry(
                    20,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                ),
                entry(
                    25,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(
                    26,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Uint,
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                ),
                entry(
                    27,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Uint,
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                ),
                entry(
                    28,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Uint,
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                ),
                entry(
                    29,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(
                    30,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(
                    32,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                ),
                entry(34, storage(true)),
                entry_vertex(36, storage(true)),
                entry(37, storage(true)),
                entry(
                    38,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                ),
                entry(
                    39,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                ),
                entry(
                    40,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(41, storage(true)),
                entry(44, storage(true)),
                wgpu::BindGroupLayoutEntry {
                    binding: 45,
                    visibility: wgpu::ShaderStages::FRAGMENT | wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        // The one material pool: a storage relation like the
                        // section table, not a uniform slot.
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                // The direct shadow ray reads the same aperture record as the
                // GI probe; the room render and the GI compute share the module.
                wgpu::BindGroupLayoutEntry {
                    binding: 46,
                    visibility: wgpu::ShaderStages::COMPUTE | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                    count: None,
                },
                // Per-pixel residual legibility: the channel field on the one
                // support, and the appearance law as data.
                wgpu::BindGroupLayoutEntry {
                    binding: 47,
                    visibility: wgpu::ShaderStages::FRAGMENT | wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                    count: None,
                },
                entry(
                    48,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(
                    49,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                // The v2 Field–Region Complex: cells, headers, plane side table,
                // dense cell index, and the support params.
                entry(
                    50,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(
                    51,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(
                    52,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(
                    53,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(
                    54,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(
                    55,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                ),
                entry(
                    57,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                ),
                entry(
                    59,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                ),
                // Witness-warp appearance for the mesh carrier (room.wgsl
                // `witness_color`): colour/depth view arrays + slot params.
                // The colour array is sampled (bilinear) by the observed-depth
                // primary pass, so its sample type is filterable; the depth
                // array stays unfilterable (R32Float, loaded only).
                entry(
                    60,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                ),
                entry(
                    61,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                ),
                entry(
                    62,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(63, storage(true)),
                // Separate per-material field atlas and sampler (F1.2): its
                // own texture + mip chain, never the observed material atlas.
                entry(
                    64,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                entry(
                    65,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
                // Bounded GPU carrier registry (one validated row per carrier
                // kind, indexed by SurfaceCarrier::rank).
                entry(66, storage(true)),
                // Dynamic process metadata channel (capsules/spheres/panels)
                // with provenance, composition and process id.
                entry(67, storage(true)),
            ],
        });
        let extra_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("dzog room section group layout"),
            entries: &[
                // The section table is a dedicated storage block, not a
                // uniform: the uniform slot is freed and the table is bounded
                // by its own bytes, not by the uniform count limit.
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT | wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT | wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let extra_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog room section group"),
            size: crate::field_scene::SECTION_TABLE_BYTES as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let shadow_params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog room shadow params"),
            size: 80,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let shadow_visibility = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog room shadow visibility"),
            size: (SHADOW_DIMS[0] * SHADOW_DIMS[1] * SHADOW_DIMS[2] * 16) as u64,
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::UNIFORM
                | wgpu::BufferUsages::COPY_SRC
                | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let extra_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("dzog room section group bind"),
            layout: &extra_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: extra_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: shadow_visibility.as_entire_binding(),
                },
            ],
        });
        let shadow_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("dzog room shadow field layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: false },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let shadow_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("dzog room shadow field pipeline layout"),
                bind_group_layouts: &[Some(&shadow_layout)],
                immediate_size: 0,
            });
        let shadow_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("dzog room shadow field"),
            source: wgpu::ShaderSource::Wgsl(SHADOW_WGSL.into()),
        });
        let observed_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("dzog room observed visibility"),
            source: wgpu::ShaderSource::Wgsl(shader_text("room_observed.wgsl", include_str!("room_observed.wgsl"))),
        });
        let shadow_pipeline = timed_compute(
            &device,
            &wgpu::ComputePipelineDescriptor {
                label: Some("dzog room shadow field pipeline"),
                layout: Some(&shadow_pipeline_layout),
                module: &shadow_module,
                entry_point: Some("shadow_field"),
                compilation_options: Default::default(),
                cache: Some(&pipeline_cache),
            },
        );
        let field_gi_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("dzog room field gi layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 6,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 7,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 8,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 9,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 16,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 21,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: wgpu::TextureFormat::Rgba16Float,
                        view_dimension: wgpu::TextureViewDimension::D3,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 22,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: wgpu::TextureFormat::Rgba16Float,
                        view_dimension: wgpu::TextureViewDimension::D3,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 14,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 23,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 24,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 25,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 27,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Uint,
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 28,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Uint,
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 30,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 32,
                    visibility: wgpu::ShaderStages::COMPUTE | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 36,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 37,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 38,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 41,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 46,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 50,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 51,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 52,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 53,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 54,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 56,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        view_dimension: wgpu::TextureViewDimension::D3,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 58,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 60,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 61,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 62,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 34,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 44,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 45,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 63,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 64,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 65,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 66,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 67,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        // Density composite group: primary output + march output +
        // params. Own tiny module (density_comp.wgsl) — never the
        // giant room shader (JIT explosion measured, ledger 9.29).
        let density_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("dzog room density composite layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Uint,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let density_dummy_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog room density dummy"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let density_dummy_view = density_dummy_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let density_params_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog room density params"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let density_dummy_uint = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog room density dummy uint"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba32Uint,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let density_dummy_uint_view =
            density_dummy_uint.create_view(&wgpu::TextureViewDescriptor::default());
        let density_bind_init = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("dzog room density bind"),
            layout: &density_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&density_dummy_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&density_dummy_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: density_params_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&density_dummy_uint_view),
                },
            ],
        });
        let density_comp_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("dzog room density composite"),
            source: wgpu::ShaderSource::Wgsl(include_str!("density_comp.wgsl").into()),
        });
        let density_comp_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("dzog room density composite pipeline layout"),
            bind_group_layouts: &[Some(&density_layout)],
            immediate_size: 0,
        });
        let density_comp_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("dzog room density composite"),
            layout: Some(&density_comp_layout),
            vertex: wgpu::VertexState {
                module: &density_comp_module,
                entry_point: Some("vs"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &density_comp_module,
                entry_point: Some("fs"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            multiview_mask: None,
            cache: Some(&pipeline_cache),
        });
        let field_gi_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("dzog room field gi pipeline layout"),
                bind_group_layouts: &[Some(&field_gi_layout), Some(&extra_layout)],
                immediate_size: 0,
            });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("dzog room pipeline layout"),
            bind_group_layouts: &[Some(&layout), Some(&extra_layout)],
            immediate_size: 0,
        });
        let room_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("dzog room room pipeline layout"),
            bind_group_layouts: &[Some(&layout), Some(&extra_layout)],
            immediate_size: 0,
        });
        let gbuffer_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("dzog room gbuffer layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Uint,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let deferred_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("dzog room deferred layout"),
            bind_group_layouts: &[Some(&layout), Some(&extra_layout), Some(&gbuffer_layout)],
            immediate_size: 0,
        });
        let pipeline = if diagnostic_pipelines {
            Some(timed_render(
                &device,
                &wgpu::RenderPipelineDescriptor {
                    label: Some("dzog room pipeline"),
                    layout: Some(&room_pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: diagnostic_module.as_ref().unwrap(),
                        entry_point: Some("vs"),
                        compilation_options: Default::default(),
                        buffers: &[],
                    },
                    primitive: wgpu::PrimitiveState::default(),
                    depth_stencil: None,
                    multisample: wgpu::MultisampleState::default(),
                    fragment: Some(wgpu::FragmentState {
                        module: diagnostic_module.as_ref().unwrap(),
                        entry_point: Some("fs"),
                        compilation_options: Default::default(),
                        targets: &[
                            Some(wgpu::ColorTargetState {
                                format: wgpu::TextureFormat::Rgba16Float,
                                blend: None,
                                write_mask: wgpu::ColorWrites::ALL,
                            }),
                            Some(wgpu::ColorTargetState {
                                format: wgpu::TextureFormat::Rgba32Uint,
                                blend: None,
                                write_mask: wgpu::ColorWrites::ALL,
                            }),
                        ],
                    }),
                    multiview_mask: None,
                    cache: Some(&pipeline_cache),
                },
            ))
        } else {
            None
        };

        let base_pipeline = if diagnostic_pipelines {
            Some(timed_render(
                &device,
                &wgpu::RenderPipelineDescriptor {
                    label: Some("dzog room base pipeline"),
                    layout: Some(&room_pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: diagnostic_module.as_ref().unwrap(),
                        entry_point: Some("vs"),
                        compilation_options: Default::default(),
                        buffers: &[],
                    },
                    primitive: wgpu::PrimitiveState::default(),
                    depth_stencil: None,
                    multisample: wgpu::MultisampleState::default(),
                    fragment: Some(wgpu::FragmentState {
                        module: diagnostic_module.as_ref().unwrap(),
                        entry_point: Some("fs_base"),
                        compilation_options: Default::default(),
                        targets: &[
                            Some(wgpu::ColorTargetState {
                                format: wgpu::TextureFormat::Rgba16Float,
                                blend: None,
                                write_mask: wgpu::ColorWrites::ALL,
                            }),
                            Some(wgpu::ColorTargetState {
                                format: wgpu::TextureFormat::Rgba32Uint,
                                blend: None,
                                write_mask: wgpu::ColorWrites::ALL,
                            }),
                        ],
                    }),
                    multiview_mask: None,
                    cache: Some(&pipeline_cache),
                },
            ))
        } else {
            None
        };

        let trace_pipeline = if diagnostic_pipelines {
            Some(timed_render(
                &device,
                &wgpu::RenderPipelineDescriptor {
                    label: Some("dzog room trace pipeline"),
                    layout: Some(&room_pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: diagnostic_module.as_ref().unwrap(),
                        entry_point: Some("vs"),
                        compilation_options: Default::default(),
                        buffers: &[],
                    },
                    primitive: wgpu::PrimitiveState::default(),
                    depth_stencil: None,
                    multisample: wgpu::MultisampleState::default(),
                    fragment: Some(wgpu::FragmentState {
                        module: diagnostic_module.as_ref().unwrap(),
                        entry_point: Some("fs_trace"),
                        compilation_options: Default::default(),
                        targets: &[
                            Some(wgpu::ColorTargetState {
                                format: wgpu::TextureFormat::Rgba16Float,
                                blend: None,
                                write_mask: wgpu::ColorWrites::ALL,
                            }),
                            Some(wgpu::ColorTargetState {
                                format: wgpu::TextureFormat::Rgba32Uint,
                                blend: None,
                                write_mask: wgpu::ColorWrites::ALL,
                            }),
                        ],
                    }),
                    multiview_mask: None,
                    cache: Some(&pipeline_cache),
                },
            ))
        } else {
            None
        };

        let raster_pipeline = if diagnostic_pipelines {
            Some(timed_render(
                &device,
                &wgpu::RenderPipelineDescriptor {
                    label: Some("dzog room raster probe pipeline"),
                    layout: Some(&room_pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: diagnostic_module.as_ref().unwrap(),
                        entry_point: Some("vs_observed"),
                        compilation_options: Default::default(),
                        buffers: &[],
                    },
                    primitive: wgpu::PrimitiveState::default(),
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: wgpu::TextureFormat::Depth32Float,
                        depth_write_enabled: Some(true),
                        depth_compare: Some(wgpu::CompareFunction::Less),
                        stencil: wgpu::StencilState::default(),
                        bias: wgpu::DepthBiasState::default(),
                    }),
                    multisample: wgpu::MultisampleState::default(),
                    fragment: Some(wgpu::FragmentState {
                        module: diagnostic_module.as_ref().unwrap(),
                        entry_point: Some("fs_probe"),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: wgpu::TextureFormat::Rgba8UnormSrgb,
                            blend: None,
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    multiview_mask: None,
                    cache: Some(&pipeline_cache),
                },
            ))
        } else {
            None
        };

        let gbuffer_pipeline = timed_render(
            &device,
            &wgpu::RenderPipelineDescriptor {
                label: Some("dzog room gbuffer pipeline"),
                layout: Some(&room_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &observed_module,
                    entry_point: Some("vs_observed_gbuffer"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Less),
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &observed_module,
                    entry_point: Some("fs_gbuffer"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: wgpu::TextureFormat::R32Uint,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: Some(&pipeline_cache),
            },
        );

        let depth_state = wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        };
        let capsule_depth_pipeline = timed_render(
            &device,
            &wgpu::RenderPipelineDescriptor {
                label: Some("dzog room capsule visibility pipeline"),
                layout: Some(&room_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &visibility_module,
                    entry_point: Some("vs_capsule_gbuffer"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: Some(depth_state.clone()),
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &visibility_module,
                    entry_point: Some("fs_capsule_depth"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: wgpu::TextureFormat::R32Uint,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: Some(&pipeline_cache),
            },
        );
        let sphere_depth_pipeline = timed_render(
            &device,
            &wgpu::RenderPipelineDescriptor {
                label: Some("dzog room sphere visibility pipeline"),
                layout: Some(&room_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &visibility_module,
                    entry_point: Some("vs_sphere_gbuffer"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: Some(depth_state),
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &visibility_module,
                    entry_point: Some("fs_sphere_depth"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: wgpu::TextureFormat::R32Uint,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: Some(&pipeline_cache),
            },
        );

        let gbuffer_debug_pipeline = if !debug_pipelines {
            None
        } else {
            Some(timed_render(
                &device,
                &wgpu::RenderPipelineDescriptor {
                    label: Some("dzog room gbuffer debug pipeline"),
                    layout: Some(&deferred_layout),
                    vertex: wgpu::VertexState {
                        module: diagnostic_module.as_ref().unwrap(),
                        entry_point: Some("vs"),
                        compilation_options: Default::default(),
                        buffers: &[],
                    },
                    primitive: wgpu::PrimitiveState::default(),
                    depth_stencil: None,
                    multisample: wgpu::MultisampleState::default(),
                    fragment: Some(wgpu::FragmentState {
                        module: diagnostic_module.as_ref().unwrap(),
                        entry_point: Some("fs_gbuffer_debug"),
                        compilation_options: Default::default(),
                        targets: &[
                            Some(wgpu::ColorTargetState {
                                format: wgpu::TextureFormat::Rgba16Float,
                                blend: None,
                                write_mask: wgpu::ColorWrites::ALL,
                            }),
                            Some(wgpu::ColorTargetState {
                                format: wgpu::TextureFormat::Rgba32Uint,
                                blend: None,
                                write_mask: wgpu::ColorWrites::ALL,
                            }),
                        ],
                    }),
                    multiview_mask: None,
                    cache: Some(&pipeline_cache),
                },
            ))
        };

        let classical_limit_primary_pipeline = timed_render(
            &device,
            &wgpu::RenderPipelineDescriptor {
                label: Some("dzog room deferred pipeline"),
                layout: Some(&deferred_layout),
                vertex: wgpu::VertexState {
                    module: &resolve_module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(wgpu::CompareFunction::Less),
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &resolve_module,
                    entry_point: Some("fs_classical_limit_primary"),
                    compilation_options: Default::default(),
                    targets: &[
                        Some(wgpu::ColorTargetState {
                            format: wgpu::TextureFormat::Rgba16Float,
                            blend: None,
                            write_mask: wgpu::ColorWrites::ALL,
                        }),
                        Some(wgpu::ColorTargetState {
                            format: wgpu::TextureFormat::Rgba32Uint,
                            blend: None,
                            write_mask: wgpu::ColorWrites::ALL,
                        }),
                    ],
                }),
                multiview_mask: None,
                cache: Some(&pipeline_cache),
            },
        );

        let scatter_pipeline = timed_compute(
            &device,
            &wgpu::ComputePipelineDescriptor {
                label: Some("dzog room scatter pipeline"),
                layout: Some(&pipeline_layout),
                module: &transport_module,
                entry_point: Some("scatter_update"),
                compilation_options: Default::default(),
                cache: Some(&pipeline_cache),
            },
        );
        let local_pipeline = timed_compute(
            &device,
            &wgpu::ComputePipelineDescriptor {
                label: Some("dzog room local scatter pipeline"),
                layout: Some(&pipeline_layout),
                module: &transport_module,
                entry_point: Some("scatter_update_local"),
                compilation_options: Default::default(),
                cache: Some(&pipeline_cache),
            },
        );
        let field_pipeline = timed_compute(
            &device,
            &wgpu::ComputePipelineDescriptor {
                label: Some("dzog room field scatter pipeline"),
                layout: Some(&pipeline_layout),
                module: &transport_module,
                entry_point: Some("field_update"),
                compilation_options: Default::default(),
                cache: Some(&pipeline_cache),
            },
        );
        let field_gi_direct_pipeline = timed_compute(
            &device,
            &wgpu::ComputePipelineDescriptor {
                label: Some("dzog room field gi direct pipeline"),
                layout: Some(&field_gi_pipeline_layout),
                module: &transport_module,
                entry_point: Some("field_gi_direct"),
                compilation_options: Default::default(),
                cache: Some(&pipeline_cache),
            },
        );
        let field_gi_cascade_pipeline = timed_compute(
            &device,
            &wgpu::ComputePipelineDescriptor {
                label: Some("dzog room field gi cascade pipeline"),
                layout: Some(&field_gi_pipeline_layout),
                module: &transport_module,
                entry_point: Some("field_gi_cascade"),
                compilation_options: Default::default(),
                cache: Some(&pipeline_cache),
            },
        );
        // One GI update entry point per renderer mode; the unused dense/sparse
        // variant is the same pipeline handle, not a second cold compile.
        let gi_pipeline = timed_compute(
            &device,
            &wgpu::ComputePipelineDescriptor {
                label: Some(if sparse {
                    "dzog room sparse gi pipeline"
                } else {
                    "dzog room gi pipeline"
                }),
                layout: Some(&pipeline_layout),
                module: &transport_module,
                entry_point: Some(if sparse {
                    "gi_update_sparse"
                } else {
                    "gi_update"
                }),
                compilation_options: Default::default(),
                cache: Some(&pipeline_cache),
            },
        );
        let gi_sparse_update_pipeline = gi_pipeline.clone();
        let gi_cascade_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("dzog room gi cascade layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: wgpu::TextureFormat::Rgba16Float,
                        view_dimension: wgpu::TextureViewDimension::D3,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Uint,
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 8,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 9,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        view_dimension: wgpu::TextureViewDimension::D3,
                    },
                    count: None,
                },
            ],
        });
        let gi_cascade_raw = shader_text("gi_cascade.wgsl", GI_CASCADE_SHADER);
        let gi_cascade_owned = if gi_cascade_raw.contains("const APERTURE_SUB") {
            gi_cascade_raw.into_owned()
        } else {
            format!("const APERTURE_SUB: u32 = {APERTURE_SUB}u;\n{gi_cascade_raw}")
        };
        let gi_cascade_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("dzog room gi cascade shader"),
            source: wgpu::ShaderSource::Wgsl(gi_cascade_owned.into()),
        });
        let gi_cascade_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("dzog room gi cascade pipeline layout"),
                bind_group_layouts: &[Some(&gi_cascade_layout)],
                immediate_size: 0,
            });
        let gi_sparse_cascade_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("dzog room sparse gi cascade layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: false },
                            view_dimension: wgpu::TextureViewDimension::D3,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: false },
                            view_dimension: wgpu::TextureViewDimension::D3,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::StorageTexture {
                            access: wgpu::StorageTextureAccess::WriteOnly,
                            format: wgpu::TextureFormat::Rgba16Float,
                            view_dimension: wgpu::TextureViewDimension::D3,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 3,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 4,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: false },
                            view_dimension: wgpu::TextureViewDimension::D3,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 5,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Uint,
                            view_dimension: wgpu::TextureViewDimension::D3,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 6,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Uint,
                            view_dimension: wgpu::TextureViewDimension::D3,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 7,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 8,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: false },
                            view_dimension: wgpu::TextureViewDimension::D3,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 9,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::StorageTexture {
                            access: wgpu::StorageTextureAccess::WriteOnly,
                            format: wgpu::TextureFormat::Rgba8Unorm,
                            view_dimension: wgpu::TextureViewDimension::D3,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 32,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: false },
                            view_dimension: wgpu::TextureViewDimension::D3,
                            multisampled: false,
                        },
                        count: None,
                    },
                ],
            });
        let gi_sparse_cascade_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("dzog room sparse gi cascade pipeline layout"),
                bind_group_layouts: &[Some(&gi_sparse_cascade_layout)],
                immediate_size: 0,
            });
        // One cascade entry point per renderer mode, created after both
        // layouts exist; the other field is the same handle.
        let gi_cascade_pipeline = timed_compute(
            &device,
            &wgpu::ComputePipelineDescriptor {
                label: Some(if sparse {
                    "dzog room sparse gi cascade pipeline"
                } else {
                    "dzog room gi cascade pipeline"
                }),
                layout: Some(if sparse {
                    &gi_sparse_cascade_pipeline_layout
                } else {
                    &gi_cascade_pipeline_layout
                }),
                module: &gi_cascade_module,
                entry_point: Some(if sparse {
                    "gi_cascade_sparse"
                } else {
                    "gi_cascade"
                }),
                compilation_options: Default::default(),
                cache: Some(&pipeline_cache),
            },
        );
        let gi_sparse_cascade_pipeline = gi_cascade_pipeline.clone();

        let fxaa_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("dzog room fxaa layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let fxaa_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("dzog room fxaa shader"),
            source: wgpu::ShaderSource::Wgsl(shader_text("fxaa.wgsl", FXAA_SHADER)),
        });
        let fxaa_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("dzog room fxaa pipeline layout"),
            bind_group_layouts: &[Some(&fxaa_layout)],
            immediate_size: 0,
        });
        let fxaa_pipeline = timed_render(
            &device,
            &wgpu::RenderPipelineDescriptor {
                label: Some("dzog room fxaa pipeline"),
                layout: Some(&fxaa_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &fxaa_module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &fxaa_module,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: Some(&pipeline_cache),
            },
        );
        let fxaa_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("dzog room fxaa sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        let fxaa_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog room fxaa uniform"),
            size: 32,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bloom_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("dzog room bloom layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let bloom_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("dzog room bloom shader"),
            source: wgpu::ShaderSource::Wgsl(shader_text("bloom.wgsl", BLOOM_SHADER)),
        });
        let bloom_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("dzog room bloom pipeline layout"),
                bind_group_layouts: &[Some(&bloom_layout)],
                immediate_size: 0,
            });
        let bloom_bright_pipeline = timed_render(
            &device,
            &wgpu::RenderPipelineDescriptor {
                label: Some("dzog room bloom bright pipeline"),
                layout: Some(&bloom_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &bloom_module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &bloom_module,
                    entry_point: Some("fs_bright"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: wgpu::TextureFormat::Rgba16Float,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: Some(&pipeline_cache),
            },
        );
        let bloom_blur_pipeline = timed_render(
            &device,
            &wgpu::RenderPipelineDescriptor {
                label: Some("dzog room bloom blur pipeline"),
                layout: Some(&bloom_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &bloom_module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &bloom_module,
                    entry_point: Some("fs_blur"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: wgpu::TextureFormat::Rgba16Float,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: Some(&pipeline_cache),
            },
        );
        let bloom_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("dzog room bloom sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        let bloom_bright_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog room bloom bright uniform"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bloom_blur_h_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog room bloom horizontal uniform"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bloom_blur_v_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog room bloom vertical uniform"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let taa_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("dzog room taa layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let taa_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("dzog room taa shader"),
            source: wgpu::ShaderSource::Wgsl(shader_text("taa.wgsl", TAA_SHADER)),
        });
        let taa_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("dzog room taa pipeline layout"),
            bind_group_layouts: &[Some(&taa_layout)],
            immediate_size: 0,
        });
        let taa_pipeline = timed_render(
            &device,
            &wgpu::RenderPipelineDescriptor {
                label: Some("dzog room taa pipeline"),
                layout: Some(&taa_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &taa_module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &taa_module,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: wgpu::TextureFormat::Rgba16Float,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: Some(&pipeline_cache),
            },
        );
        let taa_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("dzog room taa sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        let taa_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog room taa uniform"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let ldr_fxaa_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("dzog room ldr fxaa layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let ldr_fxaa_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("dzog room ldr fxaa shader"),
            source: wgpu::ShaderSource::Wgsl(shader_text("fxaa_ldr.wgsl", FXAA_LDR_SHADER)),
        });
        let ldr_fxaa_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("dzog room ldr fxaa pipeline layout"),
                bind_group_layouts: &[Some(&ldr_fxaa_layout)],
                immediate_size: 0,
            });
        let ldr_fxaa_pipeline = timed_render(
            &device,
            &wgpu::RenderPipelineDescriptor {
                label: Some("dzog room ldr fxaa pipeline"),
                layout: Some(&ldr_fxaa_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &ldr_fxaa_module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &ldr_fxaa_module,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: Some(&pipeline_cache),
            },
        );
        let ldr_fxaa_uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog room ldr fxaa uniform"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let portals = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog room portals"),
            size: (MAX_PORTALS * 32) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let camera = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog room camera"),
            size: CAMERA_BYTES as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let lights = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog room lights"),
            size: (MAX_LIGHTS * 64) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let panels = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog room panels"),
            size: (MAX_PANELS * 64) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let capsules = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog room capsules"),
            size: (MAX_CAPSULES * 64) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let spheres = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog room spheres"),
            size: (MAX_SPHERES * 96) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let gi_storage = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog room gi storage"),
            size: wgpu::Extent3d {
                width: gi_tex_dims[0] as u32,
                height: gi_tex_dims[1] as u32,
                depth_or_array_layers: gi_tex_dims[2] as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let gi_sample = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog room gi sample"),
            size: wgpu::Extent3d {
                width: gi_tex_dims[0] as u32,
                height: gi_tex_dims[1] as u32,
                depth_or_array_layers: gi_tex_dims[2] as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let gi_moment_storage = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog room gi moment storage"),
            size: wgpu::Extent3d {
                width: gi_tex_dims[0] as u32,
                height: gi_tex_dims[1] as u32,
                depth_or_array_layers: gi_tex_dims[2] as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let gi_moment_sample = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog room gi moment sample"),
            size: wgpu::Extent3d {
                width: gi_tex_dims[0] as u32,
                height: gi_tex_dims[1] as u32,
                depth_or_array_layers: gi_tex_dims[2] as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let gi_params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog room gi params"),
            size: 64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let gi_direct_sample = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog room gi direct sample"),
            size: wgpu::Extent3d {
                width: gi_tex_dims[0] as u32,
                height: gi_tex_dims[1] as u32,
                depth_or_array_layers: gi_tex_dims[2] as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let gi_albedo_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog room gi albedo"),
            size: wgpu::Extent3d {
                width: gi_tex_dims[0] as u32,
                height: gi_tex_dims[1] as u32,
                depth_or_array_layers: gi_tex_dims[2] as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let terrain_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog room terrain"),
            size: wgpu::Extent3d {
                width: TERRAIN_DIMS[0] as u32,
                height: TERRAIN_DIMS[1] as u32,
                depth_or_array_layers: 2,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let terrain_view = terrain_tex.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..wgpu::TextureViewDescriptor::default()
        });
        let page_table = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog room page table"),
            size: PAGE_TABLE_BYTES as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let observed_tris = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog room observed triangles"),
            size: (MAX_OBSERVED_TRIS * std::mem::size_of::<ObservedTriangle>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let observed_nodes = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog room observed bvh"),
            size: (MAX_OBSERVED_NODES * std::mem::size_of::<ObservedNode>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let observed_lightmaps = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog room observed lightmaps"),
            size: wgpu::Extent3d {
                width: OBSERVED_LIGHTMAP_DIMS as u32,
                height: OBSERVED_LIGHTMAP_DIMS as u32,
                depth_or_array_layers: MAX_OBSERVED_LIGHTMAPS as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let observed_lightmap_view = observed_lightmaps.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..wgpu::TextureViewDescriptor::default()
        });
        let observed_textures = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog room observed texture atlas"),
            size: wgpu::Extent3d {
                width: OBSERVED_ATLAS_SIZE as u32,
                height: OBSERVED_ATLAS_SIZE as u32,
                depth_or_array_layers: 1,
            },
            mip_level_count: 8,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            // Raw Q2 texels: the lightmap and the diffuse sample are both
            // gamma-encoded, matching the observed mean-colour path.
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let observed_texture_view =
            observed_textures.create_view(&wgpu::TextureViewDescriptor::default());
        let field_atlas = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog room field atlas"),
            size: wgpu::Extent3d {
                width: FIELD_ATLAS_SIZE as u32,
                height: FIELD_ATLAS_SIZE as u32,
                depth_or_array_layers: 1,
            },
            mip_level_count: FIELD_ATLAS_MIPS as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let field_atlas_view =
            field_atlas.create_view(&wgpu::TextureViewDescriptor::default());
        let material_tiles = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog room material tile map"),
            size: (MAX_MATERIAL_INDICES * std::mem::size_of::<u32>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let synthetic_materials = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog room synthetic materials"),
            size: (MATERIAL_SLOTS * MATERIAL_SLOT_BYTES) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let surface_forms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog room surface forms"),
            size: (SURFACE_FORM_SLOTS * SURFACE_FORM_SLOT_BYTES) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let surface_carriers = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog room surface carrier registry"),
            size: (SURFACE_CARRIER_KIND_COUNT * SURFACE_CARRIER_GPU_ROW_BYTES) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let process_metadata = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog room process metadata"),
            size: (PROCESS_METADATA_SLOTS * PROCESS_METADATA_ROW_BYTES) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let observed_page_roots = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog room observed page roots"),
            size: 528,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let caustic_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog room caustic chart"),
            size: wgpu::Extent3d {
                width: crate::caustic::CAUSTIC_DIMS[0] as u32,
                height: crate::caustic::CAUSTIC_DIMS[1] as u32,
                depth_or_array_layers: crate::caustic::MAX_CAUSTIC_CHARTS as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let caustic_params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog room caustic params"),
            size: (96 * crate::caustic::MAX_CAUSTIC_CHARTS) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let gi_coarse_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog room gi coarse"),
            size: wgpu::Extent3d {
                width: gi_coarse_dims[0] as u32,
                height: gi_coarse_dims[1] as u32,
                depth_or_array_layers: gi_coarse_dims[2] as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::STORAGE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let gi_coarse_view = gi_coarse_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let gi_coarse_b = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog room gi coarse b"),
            size: wgpu::Extent3d {
                width: gi_coarse_dims[0] as u32,
                height: gi_coarse_dims[1] as u32,
                depth_or_array_layers: gi_coarse_dims[2] as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::STORAGE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let gi_coarse_b_view = gi_coarse_b.create_view(&wgpu::TextureViewDescriptor::default());
        let gi_coarse_sample = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog room gi coarse sample"),
            size: wgpu::Extent3d {
                width: gi_coarse_dims[0] as u32,
                height: gi_coarse_dims[1] as u32,
                depth_or_array_layers: gi_coarse_dims[2] as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let gi_coarse_sample_view =
            gi_coarse_sample.create_view(&wgpu::TextureViewDescriptor::default());
        let gi_coarse_moment = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog room gi coarse moment"),
            size: wgpu::Extent3d {
                width: gi_coarse_dims[0] as u32,
                height: gi_coarse_dims[1] as u32,
                depth_or_array_layers: gi_coarse_dims[2] as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::STORAGE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let gi_coarse_moment_view =
            gi_coarse_moment.create_view(&wgpu::TextureViewDescriptor::default());
        let gi_support_mask = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog room gi support mask"),
            size: wgpu::Extent3d {
                width: gi_dims[0] as u32,
                height: gi_dims[1] as u32,
                depth_or_array_layers: gi_dims[2] as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::R32Uint,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        // The aperture fraction is its own channel: 0 wall, 1 free, (0,1) a
        // partial breach. Physics and every renderer stratum read this record.
        let gi_aperture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog room gi aperture"),
            size: wgpu::Extent3d {
                width: (gi_dims[0] * APERTURE_SUB) as u32,
                height: (gi_dims[1] * APERTURE_SUB) as u32,
                depth_or_array_layers: (gi_dims[2] * APERTURE_SUB) as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::R32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let optics = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog room optics"),
            size: wgpu::Extent3d {
                width: optics_dims[0] as u32,
                height: optics_dims[1] as u32,
                depth_or_array_layers: optics_dims[2] as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let gi_brick_index = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog room gi brick index"),
            size: wgpu::Extent3d {
                width: if sparse { gi_brick_dims[0] as u32 } else { 1 },
                height: if sparse { gi_brick_dims[1] as u32 } else { 1 },
                depth_or_array_layers: if sparse { gi_brick_dims[2] as u32 } else { 1 },
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::R16Uint,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let gi_active = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog room gi active bricks"),
            size: (MAX_GI_BRICKS * 16) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let optics_support = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog room optics support"),
            size: wgpu::Extent3d {
                width: optics_dims[0] as u32,
                height: optics_dims[1] as u32,
                depth_or_array_layers: optics_dims[2] as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::R8Uint,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let scatter_storage = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog room scatter storage"),
            size: wgpu::Extent3d {
                width: scatter_dims[0] as u32,
                height: scatter_dims[1] as u32,
                depth_or_array_layers: scatter_dims[2] as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let scatter_sample = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog room scatter sample"),
            size: wgpu::Extent3d {
                width: scatter_dims[0] as u32,
                height: scatter_dims[1] as u32,
                depth_or_array_layers: scatter_dims[2] as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let scatter_support = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog room scatter support"),
            size: wgpu::Extent3d {
                width: scatter_dims[0] as u32,
                height: scatter_dims[1] as u32,
                depth_or_array_layers: scatter_dims[2] as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::R8Uint,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let local_storage = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog room local scatter storage"),
            size: wgpu::Extent3d {
                width: local_dims[0] as u32,
                height: local_dims[1] as u32,
                depth_or_array_layers: local_dims[2] as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let local_sample = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog room local scatter sample"),
            size: wgpu::Extent3d {
                width: local_dims[0] as u32,
                height: local_dims[1] as u32,
                depth_or_array_layers: local_dims[2] as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let field_storage = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog room field scatter storage"),
            size: wgpu::Extent3d {
                width: FIELD_ATLAS_DIMS[0] as u32,
                height: FIELD_ATLAS_DIMS[1] as u32,
                depth_or_array_layers: FIELD_ATLAS_DIMS[2] as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let field_sample = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog room field scatter sample"),
            size: wgpu::Extent3d {
                width: FIELD_ATLAS_DIMS[0] as u32,
                height: FIELD_ATLAS_DIMS[1] as u32,
                depth_or_array_layers: FIELD_ATLAS_DIMS[2] as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let field_index = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog room field index"),
            size: wgpu::Extent3d {
                width: FIELD_INDEX_DIMS[0] as u32,
                height: FIELD_INDEX_DIMS[1] as u32,
                depth_or_array_layers: FIELD_INDEX_DIMS[2] as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rg8Uint,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let field_gi_direct = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog room field gi direct"),
            size: wgpu::Extent3d {
                width: FIELD_ATLAS_DIMS[0] as u32,
                height: FIELD_ATLAS_DIMS[1] as u32,
                depth_or_array_layers: FIELD_ATLAS_DIMS[2] as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let field_gi_direct_sample = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog room field gi direct sample"),
            size: wgpu::Extent3d {
                width: FIELD_ATLAS_DIMS[0] as u32,
                height: FIELD_ATLAS_DIMS[1] as u32,
                depth_or_array_layers: FIELD_ATLAS_DIMS[2] as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let field_gi_storage = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog room field gi storage"),
            size: wgpu::Extent3d {
                width: FIELD_ATLAS_DIMS[0] as u32,
                height: FIELD_ATLAS_DIMS[1] as u32,
                depth_or_array_layers: FIELD_ATLAS_DIMS[2] as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let field_gi_sample = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog room field gi sample"),
            size: wgpu::Extent3d {
                width: FIELD_ATLAS_DIMS[0] as u32,
                height: FIELD_ATLAS_DIMS[1] as u32,
                depth_or_array_layers: FIELD_ATLAS_DIMS[2] as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let field_gi_moment_storage = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog room field gi moment storage"),
            size: wgpu::Extent3d {
                width: FIELD_ATLAS_DIMS[0] as u32,
                height: FIELD_ATLAS_DIMS[1] as u32,
                depth_or_array_layers: FIELD_ATLAS_DIMS[2] as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let field_gi_moment_sample = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog room field gi moment sample"),
            size: wgpu::Extent3d {
                width: FIELD_ATLAS_DIMS[0] as u32,
                height: FIELD_ATLAS_DIMS[1] as u32,
                depth_or_array_layers: FIELD_ATLAS_DIMS[2] as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let field_charts = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog room field charts"),
            size: (MAX_FIELD_CHARTS * 128) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let gi_view = gi_sample.create_view(&wgpu::TextureViewDescriptor::default());
        let gi_storage_view = gi_storage.create_view(&wgpu::TextureViewDescriptor::default());
        let gi_direct_view = gi_direct_sample.create_view(&wgpu::TextureViewDescriptor::default());
        let gi_moment_view = gi_moment_sample.create_view(&wgpu::TextureViewDescriptor::default());
        let gi_moment_storage_view =
            gi_moment_storage.create_view(&wgpu::TextureViewDescriptor::default());
        let gi_albedo_view = gi_albedo_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let gi_support_view = gi_support_mask.create_view(&wgpu::TextureViewDescriptor::default());
        let gi_aperture_view = gi_aperture.create_view(&wgpu::TextureViewDescriptor::default());
        let gi_brick_index_view =
            gi_brick_index.create_view(&wgpu::TextureViewDescriptor::default());
        let optics_view = optics.create_view(&wgpu::TextureViewDescriptor::default());
        let optics_support_view =
            optics_support.create_view(&wgpu::TextureViewDescriptor::default());
        let scatter_view = scatter_sample.create_view(&wgpu::TextureViewDescriptor::default());
        let scatter_support_view =
            scatter_support.create_view(&wgpu::TextureViewDescriptor::default());
        let scatter_storage_view =
            scatter_storage.create_view(&wgpu::TextureViewDescriptor::default());
        let local_view = local_sample.create_view(&wgpu::TextureViewDescriptor::default());
        let local_storage_view = local_storage.create_view(&wgpu::TextureViewDescriptor::default());
        let field_view = field_sample.create_view(&wgpu::TextureViewDescriptor::default());
        let field_storage_view = field_storage.create_view(&wgpu::TextureViewDescriptor::default());
        let field_index_view = field_index.create_view(&wgpu::TextureViewDescriptor::default());
        let field_gi_direct_view =
            field_gi_direct.create_view(&wgpu::TextureViewDescriptor::default());
        let field_gi_direct_sample_view =
            field_gi_direct_sample.create_view(&wgpu::TextureViewDescriptor::default());
        let field_gi_storage_view =
            field_gi_storage.create_view(&wgpu::TextureViewDescriptor::default());
        let field_gi_view = field_gi_sample.create_view(&wgpu::TextureViewDescriptor::default());
        let field_gi_moment_view =
            field_gi_moment_sample.create_view(&wgpu::TextureViewDescriptor::default());
        let field_gi_moment_storage_view =
            field_gi_moment_storage.create_view(&wgpu::TextureViewDescriptor::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("dzog room sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let field_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("dzog room field atlas sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let residual_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog room residual channels"),
            size: wgpu::Extent3d {
                width: gi_dims[0] as u32,
                height: gi_dims[1] as u32,
                depth_or_array_layers: gi_dims[2] as u32,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            // Two channels on the one support: heat in r, wetness in g.
            format: wgpu::TextureFormat::Rg8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let residual_view = residual_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let residual_params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog room residual params"),
            size: 112,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let light_params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog room light params"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let holons = HolonTable::new(&device, &queue);
        // Witness-warp arrays: fixed layers, uploaded in place by
        // `upload_witness_views` (no bind-group rebuild ever).
        let wit_color_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog witness colour"),
            size: wgpu::Extent3d { width: WITNESS_COLOR_W, height: WITNESS_COLOR_H, depth_or_array_layers: WITNESS_LAYERS },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            // Raw footage texels, display-referred like `observed_textures`:
            // sRGB decoding here darkened witness-warp pixels by a second
            // transfer curve (mid-pose field mean 6.8 vs 50 for the CPU
            // projector). Display identity expects the gamma-encoded bytes.
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let wit_depth_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog witness depth"),
            size: wgpu::Extent3d { width: WITNESS_DEPTH_W, height: WITNESS_DEPTH_H, depth_or_array_layers: WITNESS_LAYERS },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let wit_params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog witness params"),
            size: 672,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let holon_bands = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog holon appearance bands"),
            size: 16384,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("dzog room bind"),
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 47,
                    resource: wgpu::BindingResource::TextureView(&residual_view),
                },
                wgpu::BindGroupEntry {
                    binding: 48,
                    resource: residual_params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 49,
                    resource: light_params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 50,
                    resource: holons.cells.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 51,
                    resource: holons.headers.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 52,
                    resource: holons.planes.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 53,
                    resource: holons.index.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 54,
                    resource: holons.params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 63,
                    resource: holon_bands.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 55,
                    resource: wgpu::BindingResource::TextureView(&gi_moment_view),
                },
                wgpu::BindGroupEntry {
                    binding: 57,
                    resource: wgpu::BindingResource::TextureView(&field_gi_moment_view),
                },
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: camera.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: lights.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: capsules.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&gi_view),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::TextureView(&observed_texture_view),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 8,
                    resource: wgpu::BindingResource::TextureView(&optics_view),
                },
                wgpu::BindGroupEntry {
                    binding: 9,
                    resource: spheres.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 10,
                    resource: wgpu::BindingResource::TextureView(&scatter_view),
                },
                wgpu::BindGroupEntry {
                    binding: 11,
                    resource: wgpu::BindingResource::TextureView(&scatter_storage_view),
                },
                wgpu::BindGroupEntry {
                    binding: 12,
                    resource: wgpu::BindingResource::TextureView(&local_storage_view),
                },
                wgpu::BindGroupEntry {
                    binding: 13,
                    resource: wgpu::BindingResource::TextureView(&local_view),
                },
                wgpu::BindGroupEntry {
                    binding: 14,
                    resource: wgpu::BindingResource::TextureView(&terrain_view),
                },
                wgpu::BindGroupEntry {
                    binding: 15,
                    resource: wgpu::BindingResource::TextureView(&gi_storage_view),
                },
                wgpu::BindGroupEntry {
                    binding: 16,
                    resource: field_charts.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 17,
                    resource: wgpu::BindingResource::TextureView(&field_storage_view),
                },
                wgpu::BindGroupEntry {
                    binding: 18,
                    resource: wgpu::BindingResource::TextureView(&field_view),
                },
                wgpu::BindGroupEntry {
                    binding: 19,
                    resource: wgpu::BindingResource::TextureView(&field_index_view),
                },
                wgpu::BindGroupEntry {
                    binding: 20,
                    resource: wgpu::BindingResource::TextureView(&field_gi_view),
                },
                wgpu::BindGroupEntry {
                    binding: 25,
                    resource: portals.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 26,
                    resource: wgpu::BindingResource::TextureView(&scatter_support_view),
                },
                wgpu::BindGroupEntry {
                    binding: 27,
                    resource: wgpu::BindingResource::TextureView(&optics_support_view),
                },
                wgpu::BindGroupEntry {
                    binding: 28,
                    resource: wgpu::BindingResource::TextureView(&gi_brick_index_view),
                },
                wgpu::BindGroupEntry {
                    binding: 29,
                    resource: gi_active.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 30,
                    resource: page_table.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 32,
                    resource: wgpu::BindingResource::TextureView(&gi_coarse_sample_view),
                },
                wgpu::BindGroupEntry {
                    binding: 59,
                    resource: wgpu::BindingResource::TextureView(&gi_coarse_moment_view),
                },
                wgpu::BindGroupEntry {
                    binding: 60,
                    resource: wgpu::BindingResource::TextureView(&wit_color_tex.create_view(
                        &wgpu::TextureViewDescriptor {
                            dimension: Some(wgpu::TextureViewDimension::D2Array),
                            ..wgpu::TextureViewDescriptor::default()
                        },
                    )),
                },
                wgpu::BindGroupEntry {
                    binding: 61,
                    resource: wgpu::BindingResource::TextureView(&wit_depth_tex.create_view(
                        &wgpu::TextureViewDescriptor {
                            dimension: Some(wgpu::TextureViewDimension::D2Array),
                            ..wgpu::TextureViewDescriptor::default()
                        },
                    )),
                },
                wgpu::BindGroupEntry {
                    binding: 62,
                    resource: wit_params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 36,
                    resource: observed_tris.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 37,
                    resource: observed_nodes.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 38,
                    resource: wgpu::BindingResource::TextureView(&observed_lightmap_view),
                },
                wgpu::BindGroupEntry {
                    binding: 39,
                    resource: wgpu::BindingResource::TextureView(&caustic_tex.create_view(
                        &wgpu::TextureViewDescriptor {
                            dimension: Some(wgpu::TextureViewDimension::D2Array),
                            ..wgpu::TextureViewDescriptor::default()
                        },
                    )),
                },
                wgpu::BindGroupEntry {
                    binding: 40,
                    resource: caustic_params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 41,
                    resource: observed_page_roots.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 34,
                    resource: material_tiles.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 45,
                    resource: synthetic_materials.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 44,
                    resource: surface_forms.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 46,
                    resource: wgpu::BindingResource::TextureView(&gi_aperture_view),
                },
                wgpu::BindGroupEntry {
                    binding: 64,
                    resource: wgpu::BindingResource::TextureView(&field_atlas_view),
                },
                wgpu::BindGroupEntry {
                    binding: 65,
                    resource: wgpu::BindingResource::Sampler(&field_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 66,
                    resource: surface_carriers.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 67,
                    resource: process_metadata.as_entire_binding(),
                },
            ],
        });
        let gi_coarse_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("dzog room gi coarse layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 33,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        view_dimension: wgpu::TextureViewDimension::D3,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 36,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 37,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 38,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 41,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 46,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 50,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 51,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 52,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 53,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 54,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 28,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Uint,
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let gi_coarse_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("dzog room gi coarse pipeline layout"),
                bind_group_layouts: &[Some(&gi_coarse_layout)],
                immediate_size: 0,
            });
        let gi_coarse_pipeline = timed_compute(
            &device,
            &wgpu::ComputePipelineDescriptor {
                label: Some("dzog room gi coarse pipeline"),
                layout: Some(&gi_coarse_pipeline_layout),
                module: &transport_module,
                entry_point: Some("gi_coarse_update"),
                compilation_options: Default::default(),
                cache: Some(&pipeline_cache),
            },
        );
        let gi_coarse_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("dzog room gi coarse bind"),
            layout: &gi_coarse_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 50,
                    resource: holons.cells.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 51,
                    resource: holons.headers.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 52,
                    resource: holons.planes.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 53,
                    resource: holons.index.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 54,
                    resource: holons.params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: camera.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: lights.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&gi_view),
                },
                wgpu::BindGroupEntry {
                    binding: 28,
                    resource: wgpu::BindingResource::TextureView(&gi_brick_index_view),
                },
                wgpu::BindGroupEntry {
                    binding: 33,
                    resource: wgpu::BindingResource::TextureView(&gi_coarse_view),
                },
                wgpu::BindGroupEntry {
                    binding: 36,
                    resource: observed_tris.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 37,
                    resource: observed_nodes.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 38,
                    resource: wgpu::BindingResource::TextureView(&observed_lightmap_view),
                },
                wgpu::BindGroupEntry {
                    binding: 41,
                    resource: observed_page_roots.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 46,
                    resource: wgpu::BindingResource::TextureView(&gi_aperture_view),
                },
            ],
        });
        let gi_coarse_cascade_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("dzog room gi coarse cascade layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 34,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D3,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 35,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::StorageTexture {
                            access: wgpu::StorageTextureAccess::WriteOnly,
                            format: wgpu::TextureFormat::Rgba8Unorm,
                            view_dimension: wgpu::TextureViewDimension::D3,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 46,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: false },
                            view_dimension: wgpu::TextureViewDimension::D3,
                            multisampled: false,
                        },
                        count: None,
                    },
                ],
            });
        let gi_coarse_cascade_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("dzog room gi coarse cascade pipeline layout"),
                bind_group_layouts: &[Some(&gi_coarse_cascade_layout)],
                immediate_size: 0,
            });
        let gi_coarse_cascade_pipeline = timed_compute(
            &device,
            &wgpu::ComputePipelineDescriptor {
                label: Some("dzog room gi coarse cascade pipeline"),
                layout: Some(&gi_coarse_cascade_pipeline_layout),
                module: &transport_module,
                entry_point: Some("gi_coarse_cascade"),
                compilation_options: Default::default(),
                cache: Some(&pipeline_cache),
            },
        );
        let gi_coarse_cascade_bind_a = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("dzog room gi coarse cascade a"),
            layout: &gi_coarse_cascade_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: camera.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 34,
                    resource: wgpu::BindingResource::TextureView(&gi_coarse_view),
                },
                wgpu::BindGroupEntry {
                    binding: 35,
                    resource: wgpu::BindingResource::TextureView(&gi_coarse_b_view),
                },
                wgpu::BindGroupEntry {
                    binding: 46,
                    resource: wgpu::BindingResource::TextureView(&gi_aperture_view),
                },
            ],
        });
        let gi_coarse_cascade_bind_b = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("dzog room gi coarse cascade b"),
            layout: &gi_coarse_cascade_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: camera.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 34,
                    resource: wgpu::BindingResource::TextureView(&gi_coarse_b_view),
                },
                wgpu::BindGroupEntry {
                    binding: 35,
                    resource: wgpu::BindingResource::TextureView(&gi_coarse_view),
                },
                wgpu::BindGroupEntry {
                    binding: 46,
                    resource: wgpu::BindingResource::TextureView(&gi_aperture_view),
                },
            ],
        });
        let gi_coarse_moment_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("dzog room gi coarse moment layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 34,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: false },
                            view_dimension: wgpu::TextureViewDimension::D3,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 47,
                        visibility: wgpu::ShaderStages::COMPUTE,
                        ty: wgpu::BindingType::StorageTexture {
                            access: wgpu::StorageTextureAccess::WriteOnly,
                            format: wgpu::TextureFormat::Rgba8Unorm,
                            view_dimension: wgpu::TextureViewDimension::D3,
                        },
                        count: None,
                    },
                ],
            });
        let gi_coarse_moment_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("dzog room gi coarse moment pipeline layout"),
                bind_group_layouts: &[Some(&gi_coarse_moment_layout)],
                immediate_size: 0,
            });
        let gi_coarse_moment_pipeline = timed_compute(
            &device,
            &wgpu::ComputePipelineDescriptor {
                label: Some("dzog room gi coarse moment pipeline"),
                layout: Some(&gi_coarse_moment_pipeline_layout),
                module: &transport_module,
                entry_point: Some("gi_coarse_moment"),
                compilation_options: Default::default(),
                cache: Some(&pipeline_cache),
            },
        );
        let gi_coarse_moment_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("dzog room gi coarse moment bind"),
            layout: &gi_coarse_moment_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: camera.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 34,
                    resource: wgpu::BindingResource::TextureView(&gi_coarse_sample_view),
                },
                wgpu::BindGroupEntry {
                    binding: 47,
                    resource: wgpu::BindingResource::TextureView(&gi_coarse_moment_view),
                },
            ],
        });
        let field_gi_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("dzog room field gi bind"),
            layout: &field_gi_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 50,
                    resource: holons.cells.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 51,
                    resource: holons.headers.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 52,
                    resource: holons.planes.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 53,
                    resource: holons.index.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 54,
                    resource: holons.params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: camera.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: lights.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: panels.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: capsules.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&gi_view),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::TextureView(&observed_texture_view),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 8,
                    resource: wgpu::BindingResource::TextureView(&optics_view),
                },
                wgpu::BindGroupEntry {
                    binding: 9,
                    resource: spheres.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 14,
                    resource: wgpu::BindingResource::TextureView(&terrain_view),
                },
                wgpu::BindGroupEntry {
                    binding: 16,
                    resource: field_charts.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 21,
                    resource: wgpu::BindingResource::TextureView(&field_gi_direct_view),
                },
                wgpu::BindGroupEntry {
                    binding: 22,
                    resource: wgpu::BindingResource::TextureView(&field_gi_storage_view),
                },
                wgpu::BindGroupEntry {
                    binding: 56,
                    resource: wgpu::BindingResource::TextureView(&field_gi_moment_storage_view),
                },
                wgpu::BindGroupEntry {
                    binding: 23,
                    resource: wgpu::BindingResource::TextureView(&field_gi_direct_sample_view),
                },
                wgpu::BindGroupEntry {
                    binding: 24,
                    resource: wgpu::BindingResource::TextureView(&field_gi_view),
                },
                wgpu::BindGroupEntry {
                    binding: 25,
                    resource: portals.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 27,
                    resource: wgpu::BindingResource::TextureView(&optics_support_view),
                },
                wgpu::BindGroupEntry {
                    binding: 28,
                    resource: wgpu::BindingResource::TextureView(&gi_brick_index_view),
                },
                wgpu::BindGroupEntry {
                    binding: 30,
                    resource: page_table.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 32,
                    resource: wgpu::BindingResource::TextureView(&gi_coarse_sample_view),
                },
                wgpu::BindGroupEntry {
                    binding: 36,
                    resource: observed_tris.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 37,
                    resource: observed_nodes.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 38,
                    resource: wgpu::BindingResource::TextureView(&observed_lightmap_view),
                },
                wgpu::BindGroupEntry {
                    binding: 41,
                    resource: observed_page_roots.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 46,
                    resource: wgpu::BindingResource::TextureView(&gi_aperture_view),
                },
                wgpu::BindGroupEntry {
                    binding: 58,
                    resource: wgpu::BindingResource::TextureView(&gi_albedo_view),
                },
                wgpu::BindGroupEntry {
                    binding: 60,
                    resource: wgpu::BindingResource::TextureView(&wit_color_tex.create_view(
                        &wgpu::TextureViewDescriptor {
                            dimension: Some(wgpu::TextureViewDimension::D2Array),
                            ..wgpu::TextureViewDescriptor::default()
                        },
                    )),
                },
                wgpu::BindGroupEntry {
                    binding: 61,
                    resource: wgpu::BindingResource::TextureView(&wit_depth_tex.create_view(
                        &wgpu::TextureViewDescriptor {
                            dimension: Some(wgpu::TextureViewDimension::D2Array),
                            ..wgpu::TextureViewDescriptor::default()
                        },
                    )),
                },
                wgpu::BindGroupEntry {
                    binding: 62,
                    resource: wit_params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 34,
                    resource: material_tiles.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 44,
                    resource: surface_forms.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 45,
                    resource: synthetic_materials.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 63,
                    resource: holon_bands.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 64,
                    resource: wgpu::BindingResource::TextureView(&field_atlas_view),
                },
                wgpu::BindGroupEntry {
                    binding: 65,
                    resource: wgpu::BindingResource::Sampler(&field_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 66,
                    resource: surface_carriers.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 67,
                    resource: process_metadata.as_entire_binding(),
                },
            ],
        });
        let gi_cascade_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("dzog room gi cascade bind"),
            layout: &gi_cascade_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&gi_direct_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&gi_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&gi_storage_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: gi_params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&gi_albedo_view),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(&gi_support_view),
                },
                wgpu::BindGroupEntry {
                    binding: 8,
                    resource: wgpu::BindingResource::TextureView(&gi_aperture_view),
                },
                wgpu::BindGroupEntry {
                    binding: 9,
                    resource: wgpu::BindingResource::TextureView(&gi_moment_storage_view),
                },
            ],
        });
        let gi_sparse_cascade_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("dzog room sparse gi cascade bind"),
            layout: &gi_sparse_cascade_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&gi_direct_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&gi_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&gi_storage_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: gi_params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&gi_albedo_view),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: wgpu::BindingResource::TextureView(&gi_support_view),
                },
                wgpu::BindGroupEntry {
                    binding: 8,
                    resource: wgpu::BindingResource::TextureView(&gi_aperture_view),
                },
                wgpu::BindGroupEntry {
                    binding: 9,
                    resource: wgpu::BindingResource::TextureView(&gi_moment_storage_view),
                },
                wgpu::BindGroupEntry {
                    binding: 6,
                    resource: wgpu::BindingResource::TextureView(&gi_brick_index_view),
                },
                wgpu::BindGroupEntry {
                    binding: 7,
                    resource: gi_active.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 32,
                    resource: wgpu::BindingResource::TextureView(&gi_coarse_sample_view),
                },
            ],
        });
        let shadow_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("dzog room shadow field bind"),
            layout: &shadow_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: shadow_params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: capsules.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: extra_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: shadow_visibility.as_entire_binding(),
                },
            ],
        });
        save_pipeline_cache(&pipeline_cache, pipeline_cache_hash);
        let mut renderer = Self {
            pipeline_cache,
            pipeline,
            base_pipeline,
            trace_pipeline,
            raster_pipeline,
            gbuffer_pipeline,
            capsule_depth_pipeline,
            sphere_depth_pipeline,
            classical_limit_primary_pipeline,
            deferred_secondary_pipeline: None,
            secondary_module: None,
            has_secondary_materials: false,
            mask_pipeline: None,
            resolve_module: resolve_module.clone(),
            deferred_layout: deferred_layout.clone(),
            gbuffer_debug_pipeline,
            gbuffer_layout,
            gbuffer_bind: None,
            debug_gbuffer: false,
            shadow_mask_debug: false,
            gbuffer_views: Vec::new(),
            residual_tex,
            residual_params,
            light_params,
            residual_hash: 0,
            gbuffer_depth_view: None,
            gbuffer_depth: None,
            gbuffer_visibility: None,
            gbuffer_size: (0, 0),
            base_only: false,
            trace_only: false,
            // The product path: a visibility prepass plus G-buffer cells carried
            // by four colour attachments and admitted by the hardware Equal test.
            deferred: true,
            observed_depth: false,
            bind_group,
            extra_bind,
            density_march: None,
            density_cells: None,
            density_meta: None,
            density_tex: None,
            density_params: density_params_buf,
            density_bind: density_bind_init,
            density_layout,
            density_comp_pipeline,
            extra_buffer,
            shadow_params,
            shadow_visibility,
            shadow_pipeline,
            shadow_bind,
            shadow_field_enabled: true,
            shadow_lights: [0xFFFF_FFFF; 4],
            shadow_positions: [[0.0; 3]; 4],
            shadow_params_base: [0u8; 80],
            shadow_hash: 0,
            shadow_dispatched: 0,
            sky_field_digest: 0,
            holons,
            holons_source: None,
            base_support: Vec::new(),
            portal_state: [0.0; MAX_PORTALS],
            base_aperture: Vec::new(),
            base_aperture_sub: Vec::new(),
            base_room: ([0.0; 3], [0.0; 3]),
            pack_support_key: None,
            pack_support_source: None,
            pack_support_cache: None,
            holon_support_cells: 0,
            holon_generation_seen: 0,
            capsules_uploaded_count: 0,
            capsule_uploads: 0,
            camera,
            lights,
            panels,
            capsules,
            spheres,
            gi_dims,
            gi_storage,
            gi_sample,
            gi_direct_sample,
            gi_moment_storage,
            gi_moment_sample,
            gi_albedo_tex,
            gi_sparse: sparse,
            gi_copy_dims: gi_tex_dims,
            gi_brick_index,
            gi_active,
            gi_brick_dims,
            gi_active_count: 0,
            gi_coarse_dims,
            gi_coarse_tex,
            gi_coarse_b,
            gi_coarse_sample,
            gi_coarse_pipeline,
            gi_coarse_cascade_pipeline,
            gi_coarse_moment_pipeline,
            gi_coarse_bind,
            gi_coarse_cascade_bind_a,
            gi_coarse_cascade_bind_b,
            gi_coarse_moment_bind,
            gi_sparse_cascade_pipeline,
            gi_sparse_cascade_bind,
            gi_sparse_update_pipeline,
            terrain_tex,
            page_table,
            observed_tris,
            observed_nodes,
            observed_lightmaps,
            observed_triangles: 0,
            observed_leaf_triangles: 0,
            observed_leaf_nodes: 0,
            architecture_triangles: 0,
            architecture_nodes: 0,
            architecture_root: 0,
            architecture_generation: 0,
            architecture_axis: [0.0, 0.0],
            architecture_center_u: 0.0,
            architecture_floor_y: 0.0,
            architecture_ceil_y: 0.0,
            architecture_light_gain: 1.0,
            architecture_bounce_gain: 1.0,
            architecture_sky_visual_gain: 1.0,
            architecture_haze: [1.8, 0.070, 0.62, 0.42],
            architecture_material: [0.12, 0.88, 1.0, 0.38],
            render_calibration: RenderCalibration::default(),
            architecture_lights: Vec::new(),
            architecture_sky_lights: Vec::new(),
            observed_nodes_len: 0,
            observed_hidden: false,
            observed_lightmap_count: 0,
            dynamic_mesh_generation: 0,
            dynamic_mesh_triangles: 0,
            dynamic_gpu_cloth_pieces: 0,
            dynamic_gpu_fracture_pieces: 0,
            dynamic_gpu_fracture_tris: 0,
            dynamic_mesh_roots: Vec::new(),
            dynamic_fracture_roots: Vec::new(),
            fracture_pipeline: None,
            fracture_buffers: None,
            fracture_slot: None,
            fracture_generation: 0,
            fracture_clock_bits: 0,
            fracture_max_level: 0,
            dynamic_mesh_pieces: 0,
            observed_emitters: Vec::new(),
            observed_emitters_generation: 0,
            dynamic_mesh_refits: 0,
            dynamic_slots: std::collections::HashMap::new(),
            device: device.clone(),
            cloth_refit: None,
            gpu_cloth_buffers: None,
            gpu_cloth_generation: 0,
            gpu_cloth_uploaded_generation: 0,
            dynamic_free: Vec::new(),
            dynamic_next_tri: 0,
            dynamic_next_node: 0,
            dynamic_piece_refits: 0,
            dynamic_piece_reused: 0,
            dynamic_mesh_provenance: SectionProvenance::Stale,
            observed_generation: 0,
            observed_geometry_generation: 0,
            observed_validated: None,
            observed_stale: false,
            observed_overflow: false,
            observed_bvh_invalid: false,
            display_identity: false,
            pulse: None,
            observed_tri_cap: MAX_OBSERVED_TRIS,
            observed_node_cap: MAX_OBSERVED_NODES,
            observed_page_roots,
            observed_textures,
            field_atlas,
            wit_color_tex,
            wit_depth_tex,
            wit_params,
            material_tiles,
            synthetic_materials,
            surface_forms,
            surface_form_table: SurfaceFormTable::new(),
            surface_form_revision: 0,
            surface_carriers,
            surface_carrier_table: default_renderer_carrier_table(),
            surface_carrier_hash: 0,
            process_metadata,
            process_metadata_rows: crate::presentation_transport::default_process_metadata_rows(),
            process_metadata_hash: 0,
            observed_texture_hash: 0,
            billboards: Vec::new(),
            billboard_pipelines: [None, None, None, None],
            billboard_layout: None,
            billboard_bind: None,
            billboard_uniform: None,
            billboard_vertices: None,
            screen_uniform: None,
            billboard_vertex_count: 0,
            billboard_atlas: (1, 1),
            screen_layers: Vec::new(),
            screen_pipelines: [None, None, None, None],
            screen_layout: None,
            screen_bind: None,
            screen_vertices: None,
            screen_vertex_count: 0,
            screen_atlas: (1, 1),
            observed_lightmap_hash: 0,
            gi_albedo_hash: 0,
            gi_albedo_cache: Vec::new(),
            gi_albedo_uploaded: Vec::new(),
            observed_texture_count: 0,
            observed_material_textures: Vec::new(),
            texture_tile: std::collections::BTreeMap::new(),
            tile_texture: Vec::new(),
            tile_stamp: Vec::new(),
            tile_clock: 0,
            material_tile_map: Vec::new(),
            material_tile_base: Vec::new(),
            field_texture_enabled: false,
            field_thresholds: [0.08, 0.16],
            holon_bands,
            textures_active: 0,
            textures_evicted: 0,
            textures_uploaded: 0,
            caustic_tex,
            caustic_params,
            caustic_charts: Vec::new(),
            caustic_hash: 0,
            gi_support_mask,
            gi_aperture,
            dynamic_aperture_gen: 0,
            dynamic_aperture_scratch: Vec::new(),
            gi_support_counts: [0; 3],
            active_light_count: 0,
            active_lights: Vec::new(),
            active_capsule_count: 0,
            section_templates: 0,
            section_instances: 0,
            section_dropped: 0,
            materials_dropped: 0,
            material_pool: MaterialPool::new(256),
            material_pool_len: 0,
            used_material_cache: None,
            materials_resident: 0,
            materials_evicted: 0,
            dynamic_stability: SectionStability::Stable,
            support_mask_hash: 0,
            gi_support_dirty: false,
            terrain_uploaded: false,
            gi_brick_table: Vec::new(),
            gi_brick_stats: GiBrickStats::default(),
            gi_pipeline,
            gi_params,
            portals,
            gi_cascade_pipeline,
            gi_cascade_bind,
            gi_bounces: 0,
            gi_period: 1,
            gi_frame: 0,
            gi_initialized: false,
            gi_updates: 0,
            gi_dirty_bricks: 0,
            gi_update_cursor: 0,
            gi_update_batch: 0,
            field_key: 0,
            field_run: 0,
            field_settle: 0,
            field_any_dirty: false,
            gi_last_keys: Vec::new(),
            gi_last_lights: Vec::new(),
            static_key: 0,
            static_run: 0,
            gi_last_bricks: 0,
            field_chart_count: 0,
            chart_gi_mask: 0,
            field_source_hashes: vec![0u64; MAX_FIELD_CHARTS],
            field_source_mask: 0,
            chart_gi_valid: false,
            chart_gi_key: 0,
            optics,
            optics_support,
            optics_dims,
            medium_active: false,
            medium_bounds: ([0.0; 3], [0.0; 3], [0; 3]),
            medium_scatter: None,
            medium_bricks: Vec::new(),
            medium_was_full: false,
            optical_scale: OPTICAL_SCALE,
            scatter_dims,
            scatter_storage,
            scatter_sample,
            scatter_support,
            scatter_pipeline,
            local_dims,
            local_storage,
            local_sample,
            local_pipeline,
            field_charts,
            field_storage,
            field_sample,
            field_index,
            field_pipeline,
            field_gi_direct,
            field_gi_direct_sample,
            field_gi_storage,
            field_gi_sample,
            field_gi_moment_storage,
            field_gi_moment_sample,
            field_gi_bind,
            field_gi_direct_pipeline,
            field_gi_cascade_pipeline,
            fxaa_pipeline,
            fxaa_layout,
            fxaa_sampler,
            scene_color: None,
            scene_view: None,
            provenance: None,
            provenance_view: None,
            fxaa_uniform,
            fxaa_bind: None,
            bloom_bright_pipeline,
            bloom_blur_pipeline,
            bloom_layout,
            bloom_sampler,
            bloom_bright_uniform,
            bloom_blur_h_uniform,
            bloom_blur_v_uniform,
            bloom_a: None,
            bloom_a_view: None,
            bloom_b: None,
            bloom_b_view: None,
            bloom_bright_bind: None,
            bloom_ab_bind: None,
            bloom_ba_bind: None,
            taa_pipeline,
            taa_layout,
            taa_sampler,
            taa_uniform,
            resolved: None,
            resolved_view: None,
            taa_a: None,
            taa_a_view: None,
            taa_b: None,
            taa_b_view: None,
            taa_binds: [None, None],
            ldr_fxaa_pipeline,
            ldr_fxaa_layout,
            ldr_fxaa_uniform,
            ldr_fxaa_binds: [None, None],
            taa_key: u64::MAX,
            taa_run: 0,
            taa_index: 0,
            scene_size: [0, 0],
            support_upload_hash: 0,
            field_index_hash: 0,
            format,
        };
        let default_scene = RoomScene {
            residual: None,
            observed: None,
            camera: RoomCamera {
                position: [0.0, 1.7, 2.0],
                yaw: 0.0,
                pitch: 0.0,
                fov_deg: 70.0,
            },
            room_min: [-8.0, 0.0, -2.0],
            room_max: [8.0, 5.0, 20.0],
            lights: Vec::new(),
            panels: Vec::new(),
            optics: None,
            scatter: None,
            local_scatter: None,
            field_charts: Vec::new(),
            options: RoomOptions::default(),
            spheres: Vec::new(),
            capsules: Vec::new(),
            side_room: None,
            portal: None,
            sectors: Vec::new(),
            portals: Vec::new(),
            sky: None,
            terrain: None,
            page_snapshot: None,
        };
        renderer.update(queue, &default_scene)?;
        Ok(renderer)
    }

    /// Lower the observed upload caps for an overflow fallback fixture. The
    /// product caps are the module constants.
    pub fn set_observed_caps(&mut self, triangles: usize, nodes: usize) {
        self.observed_tri_cap = triangles.max(1);
        self.observed_node_cap = nodes.max(1);
    }

    /// Recompute global GI every `period` frames. The field texture persists
    /// between updates; this is temporal field reuse, not a second pipeline.
    pub fn set_gi_period(&mut self, period: u32) {
        self.gi_period = period.max(1);
    }

    /// Camera shadow-field toggle for A/B against the structural ray path.
    pub fn set_shadow_field(&mut self, enabled: bool) {
        self.shadow_field_enabled = enabled;
        self.gi_initialized = false;
    }

    pub fn gi_period(&self) -> u32 {
        self.gi_period
    }

    /// Derived cascade passes for the last frame (diagnostic).
    pub fn gi_bounces(&self) -> u32 {
        self.gi_bounces
    }

    /// The maximum RGB albedo actually uploaded to the GI field.
    pub fn gi_albedo_max(&self) -> f32 {
        self.gi_albedo_uploaded
            .chunks_exact(4)
            .map(|cell| cell[0].max(cell[1]).max(cell[2]) as f32 / 255.0)
            .fold(0.0f32, f32::max)
    }

    /// Number of GI dispatches since construction (diagnostic).
    pub fn gi_updates(&self) -> u64 {
        self.gi_updates
    }

    /// Bricks marked dirty in the last frame (diagnostic).
    pub fn gi_dirty_bricks(&self) -> usize {
        self.gi_dirty_bricks
    }

    pub fn format(&self) -> wgpu::TextureFormat {
        self.format
    }

    /// Per-pixel provenance target: `r` field bit, `g` stale bit, `b` local-GI
    /// coverage, `a` local-GI correction (diagnostic lens).
    pub fn provenance_texture(&self) -> Option<&wgpu::Texture> {
        self.provenance.as_ref()
    }

    /// Support counts as `[free, aperture, wall]` for the current scene.
    /// True when the last update selected a medium section (frame or scene).
    pub fn medium_active(&self) -> bool {
        self.medium_active
    }

    /// Templates and frame instances in the one section table.
    pub fn section_counts(&self) -> (usize, usize) {
        (self.section_templates, self.section_instances)
    }

    /// Section records dropped by the residency pool this frame.
    pub fn section_dropped(&self) -> usize {
        self.section_dropped
    }

    /// Synthetic material slots evicted by the material residency pool.
    /// The per-cell GI form uploaded this frame, in the dense grid.
    pub fn gi_albedo_probe(&self, cell: [usize; 3]) -> Option<[f32; 3]> {
        let dims = self.gi_copy_dims;
        if cell[0] >= dims[0] || cell[1] >= dims[1] || cell[2] >= dims[2] {
            return None;
        }
        let index = ((cell[2] * dims[1] + cell[1]) * dims[0] + cell[0]) * 4;
        let bytes = self.gi_albedo_uploaded.get(index..index + 3)?;
        Some([
            bytes[0] as f32 / 255.0,
            bytes[1] as f32 / 255.0,
            bytes[2] as f32 / 255.0,
        ])
    }

    /// Atlas tiles resident this frame.
    pub fn textures_active(&self) -> usize {
        self.textures_active
    }

    /// Cumulative tile evictions since the observed texture set changed.
    pub fn textures_evicted(&self) -> usize {
        self.textures_evicted
    }

    /// Cumulative tile uploads since the observed texture set changed.
    pub fn textures_uploaded(&self) -> usize {
        self.textures_uploaded
    }

    /// Resident material records in the pool this frame.
    pub fn materials_resident(&self) -> usize {
        self.materials_resident
    }

    /// Cumulative material LRU evictions.
    pub fn materials_evicted(&self) -> u64 {
        self.materials_evicted
    }

    pub fn materials_dropped(&self) -> usize {
        self.materials_dropped
    }

    /// Active lights in the frame's streaming pool.
    pub fn light_count(&self) -> usize {
        self.active_light_count
    }

    /// Capsule-buffer uploads performed; a frozen section avoids these.
    pub fn capsule_uploads(&self) -> u64 {
        self.capsule_uploads
    }

    /// Whether the dynamic section is updating or frozen at its last pose.
    pub fn dynamic_stability(&self) -> SectionStability {
        self.dynamic_stability
    }

    pub fn gi_support_counts(&self) -> [usize; 3] {
        self.gi_support_counts
    }

    /// Active GI brick table and its memory model.
    pub fn gi_brick_stats(&self) -> GiBrickStats {
        self.gi_brick_stats
    }

    /// Compacted active GI brick coordinates.
    pub fn gi_brick_table(&self) -> &[[u32; 3]] {
        &self.gi_brick_table
    }

    /// Approximate GI path memory, excluding the shared support/scatter/optics.
    /// Offline reference readback of the sparse GI atlas. Diagnostic only.
    pub fn read_gi(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        room_min: [f32; 3],
        room_max: [f32; 3],
    ) -> Result<GiReadback, String> {
        self.read_field(device, queue, room_min, room_max, &self.gi_storage, "gi", 8)
    }

    /// Read back the stored grade-1 moment sample (same dense/atlas mapping).
    pub fn read_moment(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        room_min: [f32; 3],
        room_max: [f32; 3],
    ) -> Result<GiReadback, String> {
        self.read_field(
            device,
            queue,
            room_min,
            room_max,
            &self.gi_moment_sample,
            "moment",
            4,
        )
    }

    fn read_field(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        room_min: [f32; 3],
        room_max: [f32; 3],
        texture: &wgpu::Texture,
        label: &str,
        texel_bytes: usize,
    ) -> Result<GiReadback, String> {
        let dims = self.gi_copy_dims;
        let stride = (dims[0] * texel_bytes).div_ceil(256) * 256;
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog room field readback"),
            size: (stride * dims[1] * dims[2]) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("dzog room field readback copy"),
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stride as u32),
                    rows_per_image: Some(dims[1] as u32),
                },
            },
            wgpu::Extent3d {
                width: dims[0] as u32,
                height: dims[1] as u32,
                depth_or_array_layers: dims[2] as u32,
            },
        );
        queue.submit(Some(encoder.finish()));
        let slice = buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("{label} poll failed: {error}"))?;
        let mapped = slice
            .get_mapped_range()
            .map_err(|error| format!("{label} map failed: {error}"))?;
        let atlas = mapped.to_vec();
        drop(mapped);
        buffer.unmap();
        let (brick_dims, brick_index) = build_gi_brick_index(&self.gi_brick_table, self.gi_dims);
        Ok(GiReadback {
            dims: self.gi_dims,
            room_min,
            room_max,
            scale: GI_SCALE,
            atlas,
            atlas_dims: dims,
            atlas_stride: stride,
            texel_bytes,
            sparse: self.gi_sparse,
            brick_dims,
            brick_index,
        })
    }

    /// Read back the 32x16x32 dynamic shadow field for parity tests.
    pub fn read_shadow_field(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Result<Vec<u32>, String> {
        let count = SHADOW_DIMS[0] * SHADOW_DIMS[1] * SHADOW_DIMS[2];
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog room shadow readback"),
            size: u64::from(count * 4),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("dzog room shadow readback"),
        });
        encoder.copy_buffer_to_buffer(
            &self.shadow_visibility,
            0,
            &readback,
            0,
            u64::from(count * 4),
        );
        queue.submit(Some(encoder.finish()));
        let slice = readback.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("GPU poll failed: {error}"))?;
        let mapped = slice
            .get_mapped_range()
            .map_err(|error| format!("GPU map failed: {error}"))?;
        let values = mapped
            .chunks_exact(4)
            .map(|chunk| u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]))
            .collect();
        Ok(values)
    }

    pub fn gi_memory_bytes(&self) -> usize {
        let support = self.gi_dims.iter().product::<usize>() * 4;
        if self.gi_sparse {
            GI_ATLAS_DIMS.iter().product::<usize>() * GI_VOLUME_BYTES
                + self.gi_brick_dims.iter().product::<usize>() * 2
                + MAX_GI_BRICKS * 16
                + support
        } else {
            self.gi_dims.iter().product::<usize>() * GI_VOLUME_BYTES + support
        }
    }

    pub fn is_sparse(&self) -> bool {
        self.gi_sparse
    }

    /// Fixed two-layer terrain clipmap memory.
    pub fn terrain_memory_bytes(&self) -> usize {
        TERRAIN_DIMS[0] * TERRAIN_DIMS[1] * 16 * 2
    }

    pub fn update(&mut self, queue: &wgpu::Queue, scene: &RoomScene) -> Result<(), String> {
        self.update_inner(queue, scene, None)
    }

    /// Upload the baked per-plane material atlas (384x128: floor, wall, ceiling)
    /// into atlas tiles 0-2 and enable the surface-local sample. The generated
    /// level has no observed geometry; this is its carried appearance.
    /// Upload a field-native density grid (DDENS cells: interleaved
    /// linearized rgb + coverage mu, x-fastest). Splits along z across
    /// two buffers when the grid would exceed the 2 GiB binding limit.
    /// gain < 0 = surface-cast at occ > -gain; otherwise volumetric.
    pub fn density_active(&self) -> bool {
        self.density_cells.is_some()
    }

    /// The density march's output view (Rgba16Float; alpha = hit distance in
    /// surface mode). The window's observed-radiance pass samples it.
    pub fn density_texture_view(&self) -> Option<&wgpu::TextureView> {
        self.density_tex.as_ref().map(|(_, view, _)| view)
    }

    /// The density march's per-pixel surface crossing: alpha is the hit
    /// distance in metres in surface mode (65504 = miss). The player textures
    /// this surface with the observed views, so the geometry stays the field
    /// and the radiance stays the footage — no point is splatted.
    pub fn density_hits(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Option<(u32, u32, Vec<f32>)> {
        let (texture, _, (width, height)) = self.density_tex.as_ref()?;
        let bytes_per_row = (width * 8).div_ceil(256) * 256;
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("density hits readback"),
            size: (bytes_per_row as u64) * (*height as u64),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("density hits copy"),
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(bytes_per_row),
                    rows_per_image: Some(*height),
                },
            },
            wgpu::Extent3d {
                width: *width,
                height: *height,
                depth_or_array_layers: 1,
            },
        );
        queue.submit(Some(encoder.finish()));
        let slice = buffer.slice(..);
        let (sender, receiver) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = sender.send(result);
        });
        device.poll(wgpu::PollType::wait_indefinitely()).ok()?;
        receiver.recv().ok()?.ok()?;
        let mapped = slice.get_mapped_range().ok()?;
        let mut hits = Vec::with_capacity((*width as usize) * (*height as usize));
        for row in 0..*height as usize {
            for column in 0..*width as usize {
                let offset = row * bytes_per_row as usize + column * 8 + 6;
                let bits = u16::from_le_bytes([mapped[offset], mapped[offset + 1]]);
                hits.push(half_to_f32(bits));
            }
        }
        if rheo_env::var("RHEO_DENSITY_HITS_DEBUG").is_ok() {
            let sample = |index: usize| {
                let offset = (index / *width as usize) * bytes_per_row as usize
                    + (index % *width as usize) * 8;
                let mut channel = [0f32; 4];
                for c in 0..4 {
                    let bits = u16::from_le_bytes([mapped[offset + 2 * c], mapped[offset + 2 * c + 1]]);
                    channel[c] = half_to_f32(bits);
                }
                channel
            };
            let mid = (*height as usize / 2) * *width as usize + *width as usize / 2;
            eprintln!(
                "density hits debug: {}x{} first {:?} mid {:?} last {:?}",
                width,
                height,
                sample(0),
                sample(mid),
                sample((*width as usize) * (*height as usize) - 1)
            );
        }
        Some((*width, *height, hits))
    }

    /// Upload witness views into the fixed arrays (layer = index, max
    /// WITNESS_LAYERS). Colour is resampled host-side to
    /// WITNESS_COLOR_W×H, depth to WITNESS_DEPTH_W×H (metres).
    pub fn upload_witness_views(&mut self, queue: &wgpu::Queue, views: &[WitnessUpload]) {
        let color_bytes = (WITNESS_COLOR_W * WITNESS_COLOR_H * 4) as usize;
        let depth_floats = (WITNESS_DEPTH_W * WITNESS_DEPTH_H) as usize;
        for (i, v) in views.iter().take(WITNESS_LAYERS as usize).enumerate() {
            if v.color_rgba.len() >= color_bytes {
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &self.wit_color_tex,
                        mip_level: 0,
                        origin: wgpu::Origin3d { x: 0, y: 0, z: i as u32 },
                        aspect: wgpu::TextureAspect::All,
                    },
                    &v.color_rgba[..color_bytes],
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(WITNESS_COLOR_W * 4),
                        rows_per_image: Some(WITNESS_COLOR_H),
                    },
                    wgpu::Extent3d {
                        width: WITNESS_COLOR_W,
                        height: WITNESS_COLOR_H,
                        depth_or_array_layers: 1,
                    },
                );
            }
            if v.depth.len() >= depth_floats {
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &self.wit_depth_tex,
                        mip_level: 0,
                        origin: wgpu::Origin3d { x: 0, y: 0, z: i as u32 },
                        aspect: wgpu::TextureAspect::All,
                    },
                    bytemuck::cast_slice(&v.depth[..depth_floats]),
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(WITNESS_DEPTH_W * 4),
                        rows_per_image: Some(WITNESS_DEPTH_H),
                    },
                    wgpu::Extent3d {
                        width: WITNESS_DEPTH_W,
                        height: WITNESS_DEPTH_H,
                        depth_or_array_layers: 1,
                    },
                );
            }
        }
    }

    /// Per-frame witness slots (nearest first, ≤3) + depth gauge
    /// (world units per evidence metre). Empty slice disables the warp
    /// colour; `radiance` still declares the carrier's hits as observed
    /// radiance so the field never re-lights the footage.
    ///
    /// `surface_slack` is the fused surface's own quantisation (metres): the
    /// observed depth-field crossing replaces a mesh hit within it. `depth`
    /// arms the per-pixel depth-field visibility pass in `trace_product`.
    pub fn set_witness_slots(
        &self,
        queue: &wgpu::Queue,
        slots: &[WitnessSlot],
        gauge: f32,
        radiance: bool,
        surface_slack: f32,
        depth: bool,
    ) {
        let mut words = [0.0f32; 168];
        for (s, slot) in slots.iter().take(MAX_WITNESS_SLOTS).enumerate() {
            let b = s * 20;
            words[b] = slot.position[0];
            words[b + 1] = slot.position[1];
            words[b + 2] = slot.position[2];
            words[b + 3] = slot.layer as f32;
            words[b + 4] = slot.right[0];
            words[b + 5] = slot.right[1];
            words[b + 6] = slot.right[2];
            words[b + 7] = slot.focal;
            words[b + 8] = slot.up[0];
            words[b + 9] = slot.up[1];
            words[b + 10] = slot.up[2];
            words[b + 11] = slot.cx;
            words[b + 12] = slot.fwd[0];
            words[b + 13] = slot.fwd[1];
            words[b + 14] = slot.fwd[2];
            words[b + 15] = slot.cy;
            words[b + 16] = slot.src_size[0];
            words[b + 17] = slot.src_size[1];
            words[b + 18] = WITNESS_DEPTH_W as f32;
            words[b + 19] = WITNESS_DEPTH_H as f32;
        }
        let base = MAX_WITNESS_SLOTS * 20;
        words[base] = slots.len().min(MAX_WITNESS_SLOTS) as f32;
        words[base + 1] = gauge;
        words[base + 2] = if radiance { 1.0 } else { 0.0 };
        words[base + 3] = if rheo_env::var_os("RHEO_PROVENANCE_VIEW").is_some() { 1.0 } else { 0.0 };
        // Intervention: observed radiance is the base, introduced lights are
        // the field term (see room.wgsl `shade`).
        words[base + 4] = if rheo_env::var_os("RHEO_INTERVENE").is_some() { 1.0 } else { 0.0 };
        words[base + 5] = surface_slack.max(0.0);
        // The observed-depth pass is a renderer law, armed by the caller:
        // w = 1 disables it (A/B against the CPU projector).
        words[base + 7] = if depth { 0.0 } else { 1.0 };
        queue.write_buffer(&self.wit_params, 0, bytemuck::cast_slice(&words));
    }

    /// The observed pass's per-pixel hit distance (world units along the
    /// view ray), read back from the rasterizer's depth attachment. 65504 is
    /// the miss marker, the same convention as `density_hits`. This is the
    /// near face's answer to "where did the ray stop"; appearance samples
    /// the dense face at that point.
    pub fn observed_hits(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Option<(u32, u32, Vec<f32>)> {
        self.observed_hits_with_ids(device, queue)
            .map(|(width, height, hits, _)| (width, height, hits))
    }

    /// Depth plus the per-pixel observed triangle id. The id is `tri_index+1`
    /// (0 = no observed surface); a caller maps it to its own triangle table
    /// to skip observed appearance on inferred triangles.
    pub fn observed_hits_with_ids(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Option<(u32, u32, Vec<f32>, Vec<u32>)> {
        let depth = self.gbuffer_depth.as_ref()?;
        let visibility = self.gbuffer_visibility.as_ref()?;
        let (width, height) = self.gbuffer_size;
        if width == 0 || height == 0 {
            return None;
        }
        let unpadded = width * 4;
        let padded = unpadded.div_ceil(256) * 256;
        let staging = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog observed depth readback"),
            size: u64::from(padded * height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let staging_ids = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog observed id readback"),
            size: u64::from(padded * height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("dzog observed depth/id copy"),
        });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: depth,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::DepthOnly,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &staging,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        );
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: visibility,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &staging_ids,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        );
        queue.submit(Some(encoder.finish()));
        let slice = staging.slice(..);
        let slice_ids = staging_ids.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        let (tx_ids, rx_ids) = std::sync::mpsc::channel();
        slice_ids.map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx_ids.send(r);
        });
        device.poll(wgpu::PollType::wait_indefinitely()).ok()?;
        rx.recv().ok()?.ok()?;
        rx_ids.recv().ok()?.ok()?;
        let mapped = slice.get_mapped_range().ok()?;
        let mapped_ids = slice_ids.get_mapped_range().ok()?;
        // Depth32Float from the pass's own projection: near 0.05, far 100.
        let (near, far) = (0.05f32, 100.0f32);
        let mut hits = Vec::with_capacity((width * height) as usize);
        for row in 0..height as usize {
            let base = row * padded as usize;
            for col in 0..width as usize {
                let d = f32::from_le_bytes([
                    mapped[base + col * 4],
                    mapped[base + col * 4 + 1],
                    mapped[base + col * 4 + 2],
                    mapped[base + col * 4 + 3],
                ]);
                // depth == 0 (or >= 1) is a cleared pixel: no surface.
                let view_z = if d > 0.0 && d < 1.0 {
                    2.0 * near * far / ((far + near) - d * (far - near))
                } else {
                    f32::INFINITY
                };
                hits.push(view_z);
            }
        }
        let mut ids = Vec::with_capacity((width * height) as usize);
        for row in 0..height as usize {
            let base = row * padded as usize;
            for col in 0..width as usize {
                let at = base + col * 4;
                ids.push(u32::from_le_bytes([
                    mapped_ids[at],
                    mapped_ids[at + 1],
                    mapped_ids[at + 2],
                    mapped_ids[at + 3],
                ]));
            }
        }
        drop(mapped);
        drop(mapped_ids);
        staging.unmap();
        staging_ids.unmap();
        Some((width, height, hits, ids))
    }

    /// Present observed radiance as-is: skip exposure, glare and the filmic
    /// curve for this frame (the footage is already display-referred).
    pub fn set_display_identity(&mut self, identity: bool) {
        self.display_identity = identity;
    }

    /// Set the frame's one excitation. `None` rests the field.
    pub fn set_pulse(&mut self, pulse: Option<PulseFrame>) {
        self.pulse = pulse;
    }

    pub fn set_density_grid(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        cells: Vec<f32>,
        lo: [f32; 3],
        dims: [u32; 3],
        voxel: f32,
        gain: f32,
    ) {
        let layer = (dims[0] * dims[1]) as usize;
        let split_z = if (dims[0] as u64 * dims[1] as u64 * dims[2] as u64) * 16 > 1_900_000_000 {
            dims[2] / 2
        } else {
            dims[2]
        };
        let cut = split_z as usize * layer * 4;
        let buf0 = crate::topology::upload_density_grid(device, &cells[..cut.min(cells.len())]);
        let buf1 = crate::topology::upload_density_grid(
            device,
            if cut < cells.len() {
                &cells[cut..]
            } else {
                &[0.0f32; 4]
            },
        );
        if self.density_march.is_none() {
            self.density_march = Some(crate::topology::DensityMarch::new(device));
        }
        self.density_cells = Some((buf0, buf1, split_z));
        self.density_meta = Some((lo, dims, voxel, gain));
        let surface = if gain < 0.0 { 1.0f32 } else { 0.0f32 };
        let debug_tex = if rheo_env::var_os("RHEO_DENSITY_DEBUG_TEX").is_some() {
            1.0f32
        } else {
            0.0f32
        };
        let debug_depth = if rheo_env::var_os("RHEO_DENSITY_DEBUG_DEPTH").is_some() {
            1.0f32
        } else {
            0.0f32
        };
        queue.write_buffer(
            &self.density_params,
            0,
            bytemuck::cast_slice(&[
                1.0f32,
                surface,
                debug_tex,
                debug_depth,
                0.42,
                0.46,
                0.48,
                0.0,
            ]),
        );
    }

    fn upload_surface_forms(&mut self, queue: &wgpu::Queue) {
        let revision = self.surface_form_table.revision();
        if revision == self.surface_form_revision {
            return;
        }
        queue.write_buffer(&self.surface_forms, 0, self.surface_form_table.bytes());
        self.surface_form_revision = revision;
    }

    fn upload_surface_carriers(&mut self, queue: &wgpu::Queue) {
        let bytes = self.surface_carrier_table.bytes();
        let mut hash = 1469598103934665603u64;
        for &byte in bytes {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(1099511628211);
        }
        if hash != self.surface_carrier_hash {
            upload_surface_carrier_table(queue, &self.surface_carriers, &self.surface_carrier_table)
                .expect("validated carrier table upload");
            self.surface_carrier_hash = hash;
        }
    }

    fn upload_process_metadata(&mut self, queue: &wgpu::Queue) {
        let bytes = crate::presentation_transport::process_metadata_bytes(&self.process_metadata_rows);
        let mut hash = 1469598103934665603u64;
        for &byte in bytes {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(1099511628211);
        }
        if hash != self.process_metadata_hash {
            upload_process_metadata_table(queue, &self.process_metadata, &self.process_metadata_rows)
                .expect("validated process metadata upload");
            self.process_metadata_hash = hash;
        }
    }

    /// The bounded GPU carrier registry currently uploaded by this renderer.
    pub fn surface_carrier_table(&self) -> &SurfaceCarrierGpuTable {
        &self.surface_carrier_table
    }

    /// The bounded process metadata rows currently uploaded by this renderer.
    pub fn process_metadata_table(&self) -> &[ProcessMetadataGpu] {
        &self.process_metadata_rows
    }

    /// Replace the GPU carrier registry atomically and upload it.
    pub fn set_surface_carrier_table(
        &mut self,
        queue: &wgpu::Queue,
        table: &SurfaceCarrierGpuTable,
    ) -> Result<(), String> {
        table.validate()?;
        self.surface_carrier_table = table.clone();
        self.upload_surface_carriers(queue);
        Ok(())
    }

    /// Enable or disable one carrier kind in the GPU registry. Disabled paths
    /// are skipped by the shader's eligibility checks.
    pub fn set_surface_carrier_enabled(
        &mut self,
        queue: &wgpu::Queue,
        carrier: SurfaceCarrier,
        enabled: bool,
    ) -> Result<(), String> {
        let mut table = self.surface_carrier_table.clone();
        table.set_enabled(carrier, enabled);
        table.validate()?;
        self.surface_carrier_table = table;
        self.upload_surface_carriers(queue);
        Ok(())
    }

    /// Register one validated carrier record into the GPU table row for its
    /// kind (re-validated through the `SurfaceCarrierRecord` join law).
    pub fn register_surface_carrier_record(
        &mut self,
        queue: &wgpu::Queue,
        record: &SurfaceCarrierRecord,
    ) -> Result<(), String> {
        let row = SurfaceCarrierGpu::from_record(record, true)?;
        let mut table = self.surface_carrier_table.clone();
        table.set_row(row)?;
        table.validate()?;
        self.surface_carrier_table = table;
        self.upload_surface_carriers(queue);
        Ok(())
    }

    /// Update any subset of carrier kinds from validated records atomically,
    /// preserving existing enabled flags and unmentioned kinds, then upload.
    /// Rejected batches leave the previous GPU table intact.
    pub fn update_surface_carriers_atomic(
        &mut self,
        queue: &wgpu::Queue,
        records: &[SurfaceCarrierRecord],
    ) -> Result<(), String> {
        let mut table = self.surface_carrier_table.clone();
        table.update_records_atomic(records)?;
        table.validate()?;
        self.surface_carrier_table = table;
        self.upload_surface_carriers(queue);
        Ok(())
    }

    /// Update prebuilt GPU carrier rows atomically (full digest/parity/
    /// confidence/material/form/provenance/tile control), then upload.
    pub fn update_surface_carrier_rows_atomic(
        &mut self,
        queue: &wgpu::Queue,
        rows: &[SurfaceCarrierGpu],
    ) -> Result<(), String> {
        let mut table = self.surface_carrier_table.clone();
        table.update_rows_atomic(rows)?;
        table.validate()?;
        self.surface_carrier_table = table;
        self.upload_surface_carriers(queue);
        Ok(())
    }

    /// Upload every carrier record held by a `RoomSurfaceDispatch` into the
    /// GPU table atomically (unmentioned kinds and enabled flags preserved).
    pub fn upload_surface_carrier_dispatch(
        &mut self,
        queue: &wgpu::Queue,
        dispatch: &RoomSurfaceDispatch,
    ) -> Result<(), String> {
        self.update_surface_carriers_atomic(queue, dispatch.entries())
    }

    /// Apply any presentation payloads (billboards, observer/UI screen
    /// layers, dynamic process metadata) through the one active-set upload
    /// entrypoint. Each supplied payload is validated and applied atomically;
    /// an invalid batch leaves that payload unchanged.
    pub fn set_presentation(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        upload: PresentationUpload<'_>,
    ) -> Result<(), String> {
        if let Some(billboards) = upload.billboards {
            self.apply_presented_billboards(device, queue, billboards)?;
        }
        if let Some(layers) = upload.screen_layers {
            self.apply_screen_layers(device, queue, layers)?;
        }
        if let Some(records) = upload.process_metadata {
            self.apply_process_metadata(queue, records)?;
        }
        Ok(())
    }

    fn apply_process_metadata(
        &mut self,
        queue: &wgpu::Queue,
        records: &[PresentationRecord],
    ) -> Result<(), String> {
        let rows = crate::presentation_transport::process_metadata_rows(records)?;
        crate::presentation_transport::validate_process_metadata_rows(&rows)?;
        self.process_metadata_rows = rows;
        self.upload_process_metadata(queue);
        Ok(())
    }

    /// Clear the process metadata table (legacy capsule/sphere/panel path).
    pub fn clear_process_metadata(&mut self, queue: &wgpu::Queue) {
        self.process_metadata_rows =
            crate::presentation_transport::default_process_metadata_rows();
        self.upload_process_metadata(queue);
    }

    /// Upload the de-lit field atlas into its own texture and mip chain.
    /// `width`/`height` are the active atlas dimensions in pixels: production
    /// per-material atlases are `FIELD_ATLAS_SIZE` square (16x16 tiles of
    /// 128px), while legacy bundles upload their 640x128 five-tile swatch row
    /// at origin (0, 0), which occupies field tiles 0..5 of row 0.
    pub fn set_field_texture(
        &mut self,
        queue: &wgpu::Queue,
        rgba: &[u8],
        width: u32,
        height: u32,
        thresholds: [f32; 2],
    ) {
        let max_dim = FIELD_ATLAS_SIZE as u32;
        if width == 0
            || height == 0
            || width > max_dim
            || height > max_dim
            || width % FIELD_TILE_SIZE as u32 != 0
            || height % FIELD_TILE_SIZE as u32 != 0
            || rgba.len() != (width as usize * height as usize * 4)
        {
            return;
        }
        // Normalize both layouts onto the shader's fixed 16-column atlas grid:
        // production is already 16x16; legacy 640x128 five-swatch rows fill
        // row 0 columns 0..5 and leave the rest transparent.
        let canonical = if width == max_dim && height == max_dim {
            rgba.to_vec()
        } else {
            let mut atlas = vec![0u8; max_dim as usize * max_dim as usize * 4];
            let src_tiles_x = (width / FIELD_TILE_SIZE as u32) as usize;
            let src_tiles_y = (height / FIELD_TILE_SIZE as u32) as usize;
            let tile_bytes = FIELD_TILE_SIZE * 4;
            for tile_y in 0..src_tiles_y.min(FIELD_ATLAS_ROWS) {
                for tile_x in 0..src_tiles_x.min(FIELD_ATLAS_COLUMNS) {
                    for row in 0..FIELD_TILE_SIZE {
                        let src = ((tile_y * FIELD_TILE_SIZE + row) * width as usize
                            + tile_x * FIELD_TILE_SIZE)
                            * 4;
                        let dst = ((tile_y * FIELD_TILE_SIZE + row) * max_dim as usize
                            + tile_x * FIELD_TILE_SIZE)
                            * 4;
                        atlas[dst..dst + tile_bytes]
                            .copy_from_slice(&rgba[src..src + tile_bytes]);
                    }
                }
            }
            atlas
        };
        for (level, (level_w, level_h, next)) in field_atlas_mip_chain(
            &canonical,
            max_dim,
            max_dim,
        )
        .into_iter()
        .enumerate()
        {
            let row_bytes = level_w * 4;
            let padded = row_bytes.div_ceil(256) * 256;
            let mut upload = vec![0u8; (padded * level_h) as usize];
            for y in 0..level_h as usize {
                let src = y * row_bytes as usize;
                let dst = y * padded as usize;
                upload[dst..dst + row_bytes as usize]
                    .copy_from_slice(&next[src..src + row_bytes as usize]);
            }
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.field_atlas,
                    mip_level: level as u32,
                    origin: wgpu::Origin3d { x: 0, y: 0, z: 0 },
                    aspect: wgpu::TextureAspect::All,
                },
                &upload,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: Some(level_h),
                },
                wgpu::Extent3d {
                    width: level_w,
                    height: level_h,
                    depth_or_array_layers: 1,
                },
            );
        }
        self.field_texture_enabled = true;
        self.field_thresholds = thresholds;
    }

    /// Upload the seed's continuous appearance bands for per-pixel evaluation
    /// on inferred Holon surfaces. Layout: `[count,0,0,0]` then per band
    /// `[frequency.xyz, material]`, `[phase.xyz, 0]`, `[coefficient.xyz, 0]`.
    pub fn set_holon_bands(
        &mut self,
        queue: &wgpu::Queue,
        bands: &[rheo_dzog::implicate::SeedAppearanceBand],
    ) {
        const MAX_BANDS: usize = 340;
        let mut data = vec![0.0f32; (1 + MAX_BANDS * 3) * 4];
        let count = bands.len().min(MAX_BANDS);
        data[0] = count as f32;
        for (index, band) in bands.iter().take(count).enumerate() {
            let base = (1 + index * 3) * 4;
            data[base..base + 4].copy_from_slice(&[
                band.frequency[0],
                band.frequency[1],
                band.frequency[2],
                band.material as f32,
            ]);
            data[base + 4..base + 8].copy_from_slice(&[band.phase[0], band.phase[1], band.phase[2], 0.0]);
            data[base + 8..base + 12]
                .copy_from_slice(&[band.coefficient[0], band.coefficient[1], band.coefficient[2], 0.0]);
        }
        queue.write_buffer(&self.holon_bands, 0, bytemuck::cast_slice(&data));
    }

    /// Consume the one active set prepared by `FieldScene`; the renderer does
    /// not rebuild a second support, brick table, or chart selection.
    /// Resolve material -> atlas tile for this frame.
    ///
    /// A textured material keeps its tile while its texture stays in the
    /// active set, so steady frames upload nothing. When the active set names
    /// more textures than the atlas holds, the least recently used texture
    /// that is no longer active loses its tile. Eviction rewrites the frame's
    /// map only; no page geometry is re-encoded. A material whose texture has
    /// no resident tile falls back to mean colour in the shader.
    fn assign_texture_tiles(&mut self, queue: &wgpu::Queue, observed: &ObservedGeometry) {
        let capacity = OBSERVED_ATLAS_TILES * OBSERVED_ATLAS_TILES;
        if observed.texture_hash != self.observed_texture_hash {
            self.observed_texture_hash = observed.texture_hash;
            self.observed_texture_count = observed.textures.len();
            self.texture_tile.clear();
            self.tile_texture = vec![-1; capacity];
            self.tile_stamp = vec![0; capacity];
            self.tile_clock = 0;
            self.textures_evicted = 0;
            self.textures_uploaded = 0;
            self.material_tile_map.clear();
            self.material_tile_base.clear();
            self.observed_material_textures.clear();
        }
        let materials = observed.material_textures.as_slice();
        if self.observed_material_textures.as_slice() != materials {
            self.observed_material_textures = materials.to_vec();
            self.material_tile_base.clear();
        }
        let texture_count = observed.textures.len();
        // Higher priority wins a tile: 2 = named by a resident page, 1 = only
        // by a labelled fallback (stale/pending), 0 = not in the frame. The
        // page path keeps every page's triangles in one static buffer, so scan
        // just the ranges named by the active page roots.
        let mut priority = vec![0u8; texture_count];
        if texture_count > capacity {
            let ranges: Vec<(usize, usize, u8)> = if observed.page_tri_base.is_empty() {
                vec![(0, observed.triangles.len(), 2)]
            } else {
                observed
                    .page_tri_base
                    .iter()
                    .zip(observed.page_tri_count.iter())
                    .enumerate()
                    .map(|(index, (base, count))| {
                        let start = *base as usize;
                        let end = (start + *count as usize).min(observed.triangles.len());
                        let priority = if observed.page_resident.get(index).copied().unwrap_or(true)
                        {
                            2
                        } else {
                            1
                        };
                        (start, end, priority)
                    })
                    .collect()
            };
            for (start, end, value) in ranges {
                for triangle in &observed.triangles[start..end] {
                    let material = triangle.normal[3];
                    if material < 0.0 {
                        continue;
                    }
                    if let Some(texture) = materials.get(material as usize)
                        && *texture >= 0
                        && (*texture as usize) < texture_count
                    {
                        let slot = &mut priority[*texture as usize];
                        *slot = (*slot).max(value);
                    }
                }
            }
        } else {
            priority.fill(2);
        }
        let size = OBSERVED_TEXTURE_SIZE as u32;
        let tiles = OBSERVED_ATLAS_TILES as u32;
        let mut dirty: Vec<(u32, usize)> = Vec::new();
        for level in [2u8, 1u8] {
            for (texture, value) in priority.iter().copied().enumerate() {
                if value != level {
                    continue;
                }
                if let Some(tile) = self.texture_tile.get(&(texture as i32)).copied() {
                    self.tile_stamp[tile as usize] = self.tile_clock;
                    self.tile_clock += 1;
                    continue;
                }
                let mut residency = Residency::new();
                for tile in material_tile_candidates() {
                    let resident = self.tile_texture[tile];
                    if resident < 0 || priority[resident as usize] < level {
                        let resident_priority = if resident >= 0 {
                            priority[resident as usize] as f32
                        } else {
                            -1.0
                        };
                        residency.push(Resident::new(
                            ResidentKind::Texture,
                            tile as u64,
                            resident_priority,
                            self.tile_stamp[tile],
                        ));
                    }
                }
                let victim = residency.lowest().map(|resident| resident.key as usize);
                let Some(tile) = victim else {
                    // Every tile is held by a texture at least as important;
                    // any further textures fall back to mean colour.
                    break;
                };
                if self.tile_texture[tile] >= 0 {
                    self.texture_tile.remove(&self.tile_texture[tile]);
                    self.textures_evicted += 1;
                }
                self.tile_texture[tile] = texture as i32;
                self.tile_stamp[tile] = self.tile_clock;
                self.tile_clock += 1;
                self.texture_tile.insert(texture as i32, tile as u32);
                dirty.push((tile as u32, texture));
            }
        }
        for (tile, texture) in dirty {
            let mut level_w = size as usize;
            let mut current = observed.textures[texture].rgba.clone();
            for level in 0..8u32 {
                let lw = level_w.max(1) as u32;
                let lh = lw;
                let row_bytes = (lw * 4) as usize;
                let padded = row_bytes.div_ceil(256) * 256;
                let mut upload = vec![0u8; padded * lh as usize];
                for y in 0..lh as usize {
                    let src = y * row_bytes;
                    let dst = y * padded;
                    upload[dst..dst + row_bytes]
                        .copy_from_slice(&current[src..src + row_bytes]);
                }
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &self.observed_textures,
                        mip_level: level,
                        origin: wgpu::Origin3d {
                            x: (tile % tiles) * lw,
                            y: (tile / tiles) * lh,
                            z: 0,
                        },
                        aspect: wgpu::TextureAspect::All,
                    },
                    &upload,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(padded as u32),
                        rows_per_image: Some(lh),
                    },
                    wgpu::Extent3d {
                        width: lw,
                        height: lh,
                        depth_or_array_layers: 1,
                    },
                );
                if lw == 1 {
                    break;
                }
                current = Self::downsample_rgba(&current, level_w, level_w);
                level_w /= 2;
            }
            self.textures_uploaded += 1;
        }
        self.textures_active = self
            .tile_texture
            .iter()
            .filter(|texture| **texture >= 0)
            .count();
        let limit = materials.len().min(MAX_MATERIAL_INDICES);
        let mut map = vec![0xFFFF_FFFFu32; limit];
        for (material, texture) in materials.iter().take(limit).enumerate() {
            if let Some(tile) = self.texture_tile.get(texture).copied() {
                map[material] = tile;
            }
        }
        // The packed map is written once after slots are assigned; this keeps
        // the tile relation for the packer.
        self.material_tile_base = map;
    }

/// Box-downsample one RGBA8 level. The material atlas stores each tile's mip
/// chain so minification reads a filtered level, not level 0.
fn downsample_rgba(src: &[u8], width: usize, height: usize) -> Vec<u8> {
    let nw = (width / 2).max(1);
    let nh = (height / 2).max(1);
    let mut next = vec![0u8; nw * nh * 4];
    for y in 0..nh {
        for x in 0..nw {
            for channel in 0..4 {
                let mut sum = 0u32;
                for dy in 0..2 {
                    for dx in 0..2 {
                        let sx = (x * 2 + dx).min(width - 1);
                        let sy = (y * 2 + dy).min(height - 1);
                        sum += src[(sy * width + sx) * 4 + channel] as u32;
                    }
                }
                next[(y * nw + x) * 4 + channel] = (sum / 4) as u8;
            }
        }
    }
    next
}

    /// Upload the GI support mask and aperture as one relation. The scene's
    /// coarse support and the holon projection share this one path; a cut is a
    /// single rewrite of the same two textures, never a per-object sync.
    fn upload_gi_support(
        &mut self,
        queue: &wgpu::Queue,
        support_bytes: &[u8],
        support_aperture: &[f32],
        support_aperture_sub: &[f32],
    ) {
        let mut support_hash = 1469598103934665603u64;
        for value in support_bytes {
            support_hash ^= u64::from(*value);
            support_hash = support_hash.wrapping_mul(1099511628211);
        }
        let aperture_owned: Vec<f32>;
        let aperture: &[f32] = if support_aperture.len() == support_bytes.len() {
            support_aperture
        } else {
            aperture_owned = support_bytes
                .iter()
                .map(|value| if *value == 0 { 0.0 } else { 1.0 })
                .collect();
            &aperture_owned
        };
        for value in aperture {
            hash_f32(&mut support_hash, *value);
        }
        let sub_dims = [
            self.gi_dims[0] * APERTURE_SUB,
            self.gi_dims[1] * APERTURE_SUB,
            self.gi_dims[2] * APERTURE_SUB,
        ];
        let expected_sub = sub_dims[0] * sub_dims[1] * sub_dims[2];
        let aperture_sub_owned: Vec<f32>;
        let aperture_sub: &[f32] = if support_aperture_sub.len() == expected_sub {
            support_aperture_sub
        } else {
            aperture_sub_owned =
                expand_aperture_sub(support_bytes, aperture, self.gi_dims, APERTURE_SUB);
            &aperture_sub_owned
        };
        for value in aperture_sub {
            hash_f32(&mut support_hash, *value);
        }
        for value in self.gi_dims {
            support_hash ^= value as u64;
            support_hash = support_hash.wrapping_mul(1099511628211);
        }
        if support_hash == self.support_mask_hash {
            return;
        }
        let support_mask = build_gi_support_mask(support_bytes, self.gi_dims);
        let mask_bytes: Vec<u8> = support_mask
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect();
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.gi_support_mask,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &mask_bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(self.gi_dims[0] as u32 * 4),
                rows_per_image: Some(self.gi_dims[1] as u32),
            },
            wgpu::Extent3d {
                width: self.gi_dims[0] as u32,
                height: self.gi_dims[1] as u32,
                depth_or_array_layers: self.gi_dims[2] as u32,
            },
        );
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.gi_aperture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            bytemuck::cast_slice(aperture_sub),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(sub_dims[0] as u32 * 4),
                rows_per_image: Some(sub_dims[1] as u32),
            },
            wgpu::Extent3d {
                width: sub_dims[0] as u32,
                height: sub_dims[1] as u32,
                depth_or_array_layers: sub_dims[2] as u32,
            },
        );
        self.support_mask_hash = support_hash;
        // A new support/aperture relation is a new solve: restart the field
        // and mark the cascade dirty so an alternating authority does not
        // freeze on the previous relation.
        self.gi_initialized = false;
        self.field_settle = 0;
        self.field_key = 0;
        self.field_run = 0;
        self.gi_support_dirty = true;
    }

    /// Upload the GPU cloth section's buffers when its generation changed
    /// (positions/rest/forms every change; indices ride along — topology
    /// changes are part of the same generation hash from the caller).
    fn gpu_cloth_upload(
        &mut self,
        queue: &wgpu::Queue,
        gpu: &crate::field_scene::GpuClothSection,
    ) {
        if self.gpu_cloth_uploaded_generation == gpu.generation
            && self.gpu_cloth_buffers.is_some()
        {
            return;
        }
        let vertex_count = gpu.positions.len();
        let index_count = gpu.held_indices.len() + gpu.free_indices.len();
        // The free rim slice starts at a 2-link (32 B) boundary: sliced
        // storage bindings must respect the device offset alignment.
        let rim_free_base = gpu.rim_held_links.len().div_ceil(2) * 2;
        let rim_link_count = rim_free_base + gpu.rim_free_links.len();
        let need_new = match &self.gpu_cloth_buffers {
            Some(b) => {
                vertex_count > b.vertex_cap
                    || index_count > b.index_cap
                    || rim_link_count > b.rim_link_cap
            }
            None => true,
        };
        if need_new {
            let make = |label: &str, size: u64| {
                self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(label),
                    size: size.max(16),
                    usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            };
            self.gpu_cloth_buffers = Some(GpuClothBuffers {
                positions: make("gpu cloth positions", (vertex_count * 16) as u64),
                rest: make("gpu cloth rest", (vertex_count * 16) as u64),
                forms: make("gpu cloth forms", (vertex_count * 16) as u64),
                indices: make("gpu cloth indices", (index_count * 4) as u64),
                rim_links: make("gpu cloth rim links", (rim_link_count * 16) as u64),
                vertex_cap: vertex_count,
                index_cap: index_count,
                rim_link_cap: rim_link_count,
            });
        }
        let pack = |samples: &[[f32; 3]]| -> Vec<f32> {
            let mut flat = Vec::with_capacity(samples.len() * 4);
            for p in samples {
                flat.extend_from_slice(&[p[0], p[1], p[2], 0.0]);
            }
            flat
        };
        let buffers = self.gpu_cloth_buffers.as_ref().expect("buffers ensured");
        queue.write_buffer(
            &buffers.positions,
            0,
            bytemuck::cast_slice(&pack(&gpu.positions)),
        );
        queue.write_buffer(&buffers.rest, 0, bytemuck::cast_slice(&pack(&gpu.rest)));
        queue.write_buffer(&buffers.forms, 0, bytemuck::cast_slice(&pack(&gpu.forms)));
        queue.write_buffer(
            &buffers.indices,
            0,
            bytemuck::cast_slice(&gpu.held_indices),
        );
        queue.write_buffer(
            &buffers.indices,
            (gpu.held_indices.len() * 4) as u64,
            bytemuck::cast_slice(&gpu.free_indices),
        );
        let pack_links = |links: &[[u32; 2]]| -> Vec<u32> {
            let mut flat = Vec::with_capacity(links.len() * 4);
            for [a, b] in links {
                flat.extend_from_slice(&[*a, *b, 0, 0]);
            }
            flat
        };
        if !gpu.rim_held_links.is_empty() {
            queue.write_buffer(
                &buffers.rim_links,
                0,
                bytemuck::cast_slice(&pack_links(&gpu.rim_held_links)),
            );
        }
        if !gpu.rim_free_links.is_empty() {
            queue.write_buffer(
                &buffers.rim_links,
                (rim_free_base * 16) as u64,
                bytemuck::cast_slice(&pack_links(&gpu.rim_free_links)),
            );
        }
        self.gpu_cloth_uploaded_generation = gpu.generation;
    }

    pub fn update_with_frame(
        &mut self,
        queue: &wgpu::Queue,
        scene: &RoomScene,
        frame: &PreparedFrame,
    ) -> Result<(), String> {
        self.update_inner(queue, scene, Some(frame))
    }

    /// Closed-form GPU fracture-wave debris: upload static wave/shard arrays on
    /// generation change, dispatch closed-form shard expansion + BVH node
    /// refit every active frame, and register one dynamic page root.
    fn update_gpu_fracture(
        &mut self,
        queue: &wgpu::Queue,
        section: Option<&crate::field_scene::GpuFractureSection>,
    ) -> Result<(), String> {
        let Some(section) = section.filter(|s| !s.shards.is_empty() && !s.waves.is_empty()) else {
            if let Some(slot) = self.fracture_slot.take() {
                self.dynamic_free.push(slot);
            }
            self.dynamic_fracture_roots.clear();
            self.dynamic_gpu_fracture_tris = 0;
            self.dynamic_gpu_fracture_pieces = 0;
            self.fracture_generation = 0;
            self.fracture_clock_bits = 0;
            self.fracture_max_level = 0;
            return Ok(());
        };
        let shard_count = section.shards.len();
        let tri_count = shard_count * 12;
        if tri_count > MAX_DYNAMIC_TRIS {
            return Err(format!(
                "fracture shard triangles {tri_count} exceed {MAX_DYNAMIC_TRIS}"
            ));
        }
        let leaf_count = shard_count
            .div_ceil(crate::fracture_wave::FRACTURE_LEAF_SHARDS)
            .max(1);
        let node_count = 2 * leaf_count - 1;
        if node_count > MAX_DYNAMIC_NODES {
            return Err(format!(
                "fracture nodes {node_count} exceed {MAX_DYNAMIC_NODES}"
            ));
        }
        let need_slot = self.fracture_slot.as_ref().is_none_or(|slot| {
            slot.tri_capacity < tri_count || slot.node_capacity < node_count
        });
        if need_slot {
            if let Some(old) = self.fracture_slot.take() {
                self.dynamic_free.push(old);
            }
            let reusable = self.dynamic_free.iter().position(|slot| {
                slot.tri_capacity >= tri_count && slot.node_capacity >= node_count
            });
            let slot = if let Some(index) = reusable {
                let mut slot = self.dynamic_free.swap_remove(index);
                slot.generation = u64::MAX;
                slot
            } else {
                if self.dynamic_next_tri + tri_count > MAX_DYNAMIC_TRIS {
                    return Err(format!(
                        "fracture slots exceed {MAX_DYNAMIC_TRIS} dynamic triangles"
                    ));
                }
                if self.dynamic_next_node + node_count > MAX_DYNAMIC_NODES {
                    return Err(format!(
                        "fracture slots exceed {MAX_DYNAMIC_NODES} dynamic nodes"
                    ));
                }
                let slot = DynamicSlot {
                    tri_base: self.dynamic_next_tri,
                    tri_capacity: tri_count,
                    tri_count: 0,
                    node_base: self.dynamic_next_node,
                    node_capacity: node_count,
                    root: 0,
                    generation: u64::MAX,
                };
                self.dynamic_next_tri += tri_count;
                self.dynamic_next_node += node_count;
                slot
            };
            self.fracture_slot = Some(slot);
        }
        let (tri_base, node_base) = {
            let slot = self.fracture_slot.as_ref().expect("fracture slot");
            (slot.tri_base, slot.node_base)
        };
        let node_base_abs = DYNAMIC_NODE_BASE as u32 + node_base as u32;
        let laws_slice: &[crate::field_scene::FractureLawGpu] = if section.laws.is_empty() {
            std::slice::from_ref(&crate::field_scene::FRACTURE_LAW_BRICK)
        } else {
            &section.laws
        };
        let law_count = laws_slice.len();
        let has_poses = !section.poses.is_empty();
        let pose_req = section.poses.len().max(1);
        let buffers_changed = self.fracture_generation != section.generation
            || self.fracture_buffers.as_ref().is_none_or(|b| {
                b.wave_cap < section.waves.len()
                    || b.shard_cap < shard_count
                    || b.law_cap < law_count
                    || b.pose_cap < pose_req
                    || b.node_cap < node_count
            });
        if buffers_changed {
            let need_buffers = self.fracture_buffers.as_ref().is_none_or(|b| {
                b.wave_cap < section.waves.len()
                    || b.shard_cap < shard_count
                    || b.law_cap < law_count
                    || b.pose_cap < pose_req
                    || b.node_cap < node_count
            });
            if need_buffers {
                let make = |label: &str, size: usize| {
                    self.device.create_buffer(&wgpu::BufferDescriptor {
                        label: Some(label),
                        size: (size as u64).max(16),
                        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    })
                };
                self.fracture_buffers = Some(FractureBuffers {
                    waves: make("fracture waves", section.waves.len() * 64),
                    shards: make("fracture shards", shard_count * 64),
                    laws: make("fracture laws", law_count * 64),
                    poses: make("fracture poses", pose_req * 32),
                    node_ranges: make("fracture node ranges", node_count * 16),
                    wave_cap: section.waves.len(),
                    shard_cap: shard_count,
                    law_cap: law_count,
                    pose_cap: pose_req,
                    node_cap: node_count,
                });
            }
            let buffers = self.fracture_buffers.as_ref().expect("fracture buffers");
            queue.write_buffer(&buffers.waves, 0, bytemuck::cast_slice(&section.waves));
            queue.write_buffer(&buffers.shards, 0, bytemuck::cast_slice(&section.shards));
            queue.write_buffer(&buffers.laws, 0, bytemuck::cast_slice(laws_slice));
            if has_poses {
                queue.write_buffer(&buffers.poses, 0, bytemuck::cast_slice(&section.poses));
            }
            let (nodes, ranges, root) = crate::fracture_wave::build_fracture_topology(
                shard_count,
                tri_base as u32,
                node_base_abs,
            );
            self.fracture_max_level = ranges.iter().map(|r| r[2]).max().unwrap_or(0);
            queue.write_buffer(&buffers.node_ranges, 0, bytemuck::cast_slice(&ranges));
            queue.write_buffer(
                &self.observed_nodes,
                ((DYNAMIC_NODE_BASE + node_base) * std::mem::size_of::<ObservedNode>()) as u64,
                bytemuck::cast_slice(&nodes),
            );
            if let Some(slot) = self.fracture_slot.as_mut() {
                slot.root = root;
            }
            self.fracture_generation = section.generation;
        }
        let clock_bits = section.clock_t.to_bits();
        let slot_stale = self
            .fracture_slot
            .as_ref()
            .is_none_or(|slot| slot.generation != section.generation);
        if section.active || slot_stale || buffers_changed || self.fracture_clock_bits != clock_bits {
            let device = self.device.clone();
            let pipeline = self
                .fracture_pipeline
                .get_or_insert_with(|| crate::fracture_wave::FractureWaveGpu::new(&device));
            let buffers = self.fracture_buffers.as_ref().expect("fracture buffers");
            if has_poses && !buffers_changed {
                queue.write_buffer(&buffers.poses, 0, bytemuck::cast_slice(&section.poses));
            }
            pipeline.dispatch(
                &device,
                queue,
                &buffers.waves,
                &buffers.shards,
                &buffers.laws,
                &buffers.poses,
                &buffers.node_ranges,
                &self.observed_tris,
                &self.observed_nodes,
                shard_count as u32,
                node_count as u32,
                (DYNAMIC_TRI_BASE + tri_base) as u32,
                node_base_abs,
                self.fracture_max_level,
                section.clock_t,
                has_poses,
            );
            if let Some(slot) = self.fracture_slot.as_mut() {
                slot.generation = section.generation;
                slot.tri_count = tri_count;
            }
            self.fracture_clock_bits = clock_bits;
        }
        let root = self.fracture_slot.as_ref().expect("fracture slot").root;
        self.dynamic_fracture_roots.clear();
        self.dynamic_fracture_roots.push(root);
        self.dynamic_gpu_fracture_tris = tri_count;
        self.dynamic_gpu_fracture_pieces = 1;
        Ok(())
    }

    fn scene_static_key(scene: &RoomScene, frame: Option<&PreparedFrame>) -> u64 {
        Self::scene_key(scene, frame, true)
    }

    /// `with_camera = false` gives the field key: diffuse transport does not
    /// depend on where the observer stands, so walking must not restart it.
    fn scene_key(scene: &RoomScene, frame: Option<&PreparedFrame>, with_camera: bool) -> u64 {
        let mut hash = 1469598103934665603u64;
        let mut mix = |value: u64| {
            hash ^= value;
            hash = hash.wrapping_mul(1099511628211);
        };
        if with_camera {
            for value in [
                scene.camera.position[0],
                scene.camera.position[1],
                scene.camera.position[2],
                scene.camera.yaw,
                scene.camera.pitch,
                scene.camera.fov_deg,
            ] {
                mix(u64::from(value.to_bits()));
            }
        }
        for value in [
            scene.room_min[0],
            scene.room_min[1],
            scene.room_min[2],
            scene.room_max[0],
            scene.room_max[1],
            scene.room_max[2],
            scene.options.gi_albedo,
            scene.options.gi_threshold,
            scene.options.field_gain,
            scene.options.exposure,
        ] {
            mix(u64::from(value.to_bits()));
        }
        mix(scene.options.gi_moment as u64);
        mix(scene.options.gi_support as u64);
        mix(scene.options.structural_shadows as u64);
        mix(scene.options.volumetric as u64);
        mix(scene.options.caustics as u64);
        mix(scene.options.metal_reflections as u64);
        mix(scene.options.textures as u64);
        mix(scene.options.surface_relief as u64);
        mix(scene.options.observed_glass as u64);
        mix(scene.options.outdoor_page as u64);
        mix(scene.panels.len() as u64);
        mix(scene.spheres.len() as u64);
        mix(scene.capsules.len() as u64);
        mix(scene.field_charts.len() as u64);
        for chart in &scene.field_charts {
            for value in chart.gi_albedo {
                mix(u64::from(value.to_bits()));
            }
        }
        if let Some(observed) = &scene.observed {
            mix(observed.texture_hash);
            // Page residency follows the camera, so it is not field work: new
            // bricks are announced by the dirty set, and counting residency here
            // would restart the solve on every step (measured: 900/900 frames).
            if with_camera {
                mix(observed.generation);
                mix(observed.geometry_generation);
                mix(observed.page_roots.len() as u64);
                for root in &observed.page_roots {
                    mix(u64::from(*root));
                }
            }
        }
        // The support and aperture relation is transport, not camera state:
        // alternating frame support or pack authority must change the key.
        if let Some(frame) = frame {
            mix(frame.support.len() as u64);
            for value in &frame.support {
                mix(u64::from(*value));
            }
            mix(frame.aperture.len() as u64);
            for value in &frame.aperture {
                mix(u64::from(value.to_bits()));
            }
        }
        if let Some(pack) = scene.options.holon_pack.as_ref() {
            // Pack identity is its published Arc plus bounds/counts: the
            // immutable pack bytes are a large table (up to tens of MB) and
            // hashing them every frame would dominate the update. A new pack
            // is a new Arc; the table metadata catches any in-place wrapper
            // difference without touching the payload.
            mix(1);
            mix(std::sync::Arc::as_ptr(pack) as usize as u64);
            mix(pack.region_count as u64);
            mix(pack.plane_count as u64);
            for value in pack.dims {
                mix(value as u64);
            }
            for value in pack.support_origin {
                mix(u64::from(value.to_bits()));
            }
            mix(u64::from(pack.support_cell.to_bits()));
            mix(pack.cells.len() as u64);
            mix(pack.headers.len() as u64);
            mix(pack.planes.len() as u64);
        } else {
            mix(0);
        }
        let lights: &[RoomLight] = match frame {
            Some(frame) if frame.lights_active => &frame.lights,
            _ => &scene.lights,
        };
        mix(lights.len() as u64);
        for light in lights {
            for value in light.position.iter().chain(light.color.iter()) {
                mix(u64::from(value.to_bits()));
            }
            mix(u64::from(light.intensity.to_bits()));
            mix(u64::from(light.radius.to_bits()));
            mix(light.shadows as u64);
            mix(light.caustics as u64);
            mix(light.room as u64);
            mix(u64::from(light.outer_cos.to_bits()));
            mix(u64::from(light.inner_cos.to_bits()));
        }
        if with_camera {
            if let Some(dynamic) = frame.and_then(|frame| frame.dynamic.as_ref()) {
                mix(u64::from(dynamic.frame));
            }
        }
        // Geometry is never frozen by a camera-only key: a cloth whose piece
        // count changes between steps must reach the refit. Without this the
        // static guard early-returned and the renderer kept an older dynamic
        // section than the frame carried (audit: 5418 tris reported against a
        // 1564-tri frame, same generation) - the glitch seen when the fabric
        // target is shot.
        if let Some(mesh) = frame.and_then(|frame| frame.dynamic_mesh.as_ref()) {
            mix(mesh.generation);
            mix(mesh.pieces.len() as u64);
            mix(mesh.pieces.iter().map(|piece| piece.triangles.len() as u64).sum::<u64>());
        }
        if let Some(cloth) = frame.and_then(|frame| frame.gpu_cloth.as_ref()) {
            mix(cloth.generation);
            mix(cloth.held_indices.len() as u64);
            mix(cloth.free_indices.len() as u64);
        }
        if let Some(fr) = frame.and_then(|frame| frame.gpu_fracture.as_ref()) {
            mix(fr.generation);
            mix(fr.shards.len() as u64);
            mix(fr.waves.len() as u64);
            // Clock changes only drive recompute while waves are active; once
            // every shard has landed the section freezes at its final pose.
            if fr.active {
                mix(u64::from(fr.clock_t.to_bits()));
            }
        }
        hash
    }

    fn update_inner(
        &mut self,
        queue: &wgpu::Queue,
        scene: &RoomScene,
        frame: Option<&PreparedFrame>,
    ) -> Result<(), String> {
        // Upload-span sub-timings (DEMO3D_UPLOAD_TIMING=1, every 60th call):
        // the water page cost ~180 ms here (ledger 8.62); marks attribute it.
        let upload_timing = rheo_env::var_os("DEMO3D_UPLOAD_TIMING").is_some();
        let up_t0 = std::time::Instant::now();
        let up_t1;
        // A chart is authored against the scene's light order. Project its
        // source bits through the frame's active source order once, so the
        // rest of the frame reads one chart table.
        let remapped_scene;
        let scene = match frame {
            Some(frame) if !frame.source_order.is_empty() => {
                let mut cloned = scene.clone();
                for chart in &mut cloned.field_charts {
                    frame.remap_chart_sources(chart);
                }
                remapped_scene = cloned;
                &remapped_scene
            }
            _ => scene,
        };
        // A static, converged scene keeps the one field; it does not re-upload
        // or re-solve. The key covers camera, lights, geometry, and the options
        // that change the passes; 256 frames is more than the 13-bounce solve.
        let static_key = Self::scene_static_key(scene, frame);
        if static_key == self.static_key {
            self.static_run = self.static_run.saturating_add(1);
            // Sparse receives one pass per 16 frames; wait for the full
            // Neumann depth before freezing.
            let solve_frames = if self.gi_sparse {
                (self.gi_bounces.max(13)).saturating_mul(16).max(256)
            } else {
                256
            };
            if self.static_run > solve_frames {
                return Ok(());
            }
        } else {
            self.static_key = static_key;
            self.static_run = 0;
        }
        if let Some(pack) = scene.options.holon_pack.as_ref() {
            let changed = match self.holons_source.as_ref() {
                Some(previous) => !std::sync::Arc::ptr_eq(previous, pack),
                None => true,
            };
            if changed {
                self.holons.upload_tables_only(queue, pack)?;
                self.holons_source = Some(std::sync::Arc::clone(pack));
            }
        }
        // gi.w carries the observed-leaf visibility flag for the direct trace.
        queue.write_buffer(
            &self.holons.params,
            44,
            &u32::from(self.observed_hidden).to_le_bytes(),
        );
        // arch.x tells the Holon DDA that exact continuous architecture
        // triangles are the boundary carrier for this pack.
        queue.write_buffer(
            &self.holons.params,
            48,
            &u32::from(self.architecture_triangles > 0).to_le_bytes(),
        );
        let overflow = scene.observed.as_ref().is_some_and(|observed| {
            observed.triangles.len() > self.observed_tri_cap
                || observed.nodes.len() > self.observed_node_cap
                || observed.lightmaps.len() > MAX_OBSERVED_LIGHTMAPS
        });
        let bvh_invalid = scene.observed.as_ref().is_some_and(|observed| {
            if observed.triangles.is_empty() {
                return false;
            }
            observed.nodes.is_empty()
                || observed
                    .page_roots
                    .iter()
                    .any(|root| *root as usize >= observed.nodes.len())
                || observed
                    .page_tri_base
                    .iter()
                    .any(|base| *base as usize >= observed.triangles.len())
        });
        self.observed_overflow = overflow;
        self.observed_bvh_invalid = bvh_invalid;
        // A dynamic section refits the fixed page root at the top of the
        // observed buffers. Only the changed range uploads; the static
        // geometry generation is never touched.
        let dynamic_mesh = frame.and_then(|frame| frame.dynamic_mesh.as_ref());
        let gpu_cloth = frame.and_then(|frame| frame.gpu_cloth.as_ref());
        let gpu_fracture = frame.and_then(|frame| frame.gpu_fracture.as_ref());
        let gpu_fracture_tris = gpu_fracture.map_or(0, |g| g.shards.len() * 12);
        let gpu_fracture_pieces = usize::from(gpu_fracture_tris > 0);
        let gpu_tris = gpu_cloth.map_or(0, |g| (g.held_indices.len() + g.free_indices.len()) / 3);
        let gpu_changed = gpu_cloth.map_or(false, |g| g.generation != self.gpu_cloth_generation);
        if let Some(mesh) = dynamic_mesh {
            let total: usize =
                mesh.pieces.iter().map(|piece| piece.triangles.len()).sum::<usize>() + gpu_tris + gpu_fracture_tris;
            // The report describes *this* frame's section. These counts used
            // to be assigned only inside the generation guard below, so a
            // cloth whose vertex count changed between steps kept a stale
            // total (audit: report 5418 tris vs frame 1564, same generation)
            // - the same inconsistency the eye reads as a glitch when the
            // fabric target is shot.
            let cpu_pieces = mesh.pieces.len();
            let gpu_pieces = gpu_cloth.map_or(0, |g| {
                (g.held_indices.len() > 0) as usize
                    + (g.free_indices.len() > 0) as usize
                    + (g.rim_held_links.len() > 0) as usize
                    + (g.rim_free_links.len() > 0) as usize
            });
            self.dynamic_mesh_triangles = total;
            self.dynamic_gpu_cloth_pieces = gpu_pieces;
            self.dynamic_gpu_fracture_pieces = gpu_fracture_pieces;
            self.dynamic_mesh_pieces = cpu_pieces + gpu_pieces + gpu_fracture_pieces;
            if rheo_env::var_os("DZOG_DYN_DEBUG").is_some() {
                eprintln!(
                    "dyn update: total {total} cpu {cpu_pieces} gpu {gpu_pieces} gen {} static_run {}",
                    mesh.generation, self.static_run
                );
            }
            if total > MAX_DYNAMIC_TRIS {
                return Err(format!(
                    "dynamic mesh triangles {total} exceed {MAX_DYNAMIC_TRIS}"
                ));
            }
            if let Some(observed) = &scene.observed {
                if observed.triangles.len() > DYNAMIC_TRI_BASE
                    || observed.nodes.len() > DYNAMIC_NODE_BASE
                {
                    return Err("static observed geometry overlaps the dynamic page range".into());
                }
            }
            if mesh.generation != self.dynamic_mesh_generation || gpu_changed {
                let total: usize =
                    mesh.pieces.iter().map(|piece| piece.triangles.len()).sum::<usize>() + gpu_tris + gpu_fracture_tris;
                if total > 0 {
                    let mut roots = Vec::with_capacity(mesh.pieces.len());
                    // A piece key is stable provenance, not a unique index: two
                    // bodies of one material (the fall and the pool) can share
                    // their component keys. The occurrence keeps one slot per
                    // body, so neither can overwrite the other's root.
                    let mut occurrences: std::collections::HashMap<u64, u32> =
                        std::collections::HashMap::new();
                    let mut piece_refits = 0u64;
                    let mut piece_reused = 0u64;
                    for piece in &mesh.pieces {
                        if piece.triangles.is_empty() {
                            continue;
                        }
                        let ordinal = occurrences.entry(piece.key).or_insert(0);
                        let identity = dynamic_piece_identity(piece, *ordinal);
                        *ordinal += 1;
                        let existing = self.dynamic_slots.get(&identity).cloned();
                        if let Some(slot) = &existing {
                            if slot.generation == piece.generation
                                && piece.triangles.len() <= slot.tri_capacity
                            {
                                roots.push(slot.root);
                                piece_reused += 1;
                                continue;
                            }
                        }
                        // A stable slot keeps its triangle range across other
                        // pieces' tears; only the piece is rebuilt and written.
                        let mut slot = match existing {
                            Some(slot) if piece.triangles.len() <= slot.tri_capacity => slot,
                            other => {
                                if let Some(old_slot) = other {
                                    self.dynamic_free.push(old_slot);
                                }
                                let capacity = piece.triangles.len().max(1);
                                let node_capacity = piece_node_capacity(capacity);
                                if let Some(index) = self.dynamic_free.iter().position(|slot| {
                                    slot.tri_capacity >= capacity
                                        && slot.node_capacity >= node_capacity
                                }) {
                                    let mut slot = self.dynamic_free.swap_remove(index);
                                    slot.generation = u64::MAX;
                                    slot
                                } else {
                                    if self.dynamic_next_tri + capacity > MAX_DYNAMIC_TRIS {
                                        return Err(format!(
                                            "dynamic slots exceed {MAX_DYNAMIC_TRIS} triangles (next {next} capacity {capacity} slots {slots} free {free})",
                                            next = self.dynamic_next_tri,
                                            slots = self.dynamic_slots.len(),
                                            free = self.dynamic_free.len(),
                                        ));
                                    }
                                    if self.dynamic_next_node + node_capacity > MAX_DYNAMIC_NODES {
                                        return Err(format!(
                                            "dynamic slots exceed {MAX_DYNAMIC_NODES} nodes"
                                        ));
                                    }
                                    let slot = DynamicSlot {
                                        tri_base: self.dynamic_next_tri,
                                        tri_capacity: capacity,
                                        tri_count: 0,
                                        node_base: self.dynamic_next_node,
                                        node_capacity,
                                        root: 0,
                                        generation: u64::MAX,
                                    };
                                    self.dynamic_next_tri += capacity;
                                    self.dynamic_next_node += node_capacity;
                                    slot
                                }
                            }
                        };
                        let (ordered, nodes, mut root) =
                            build_piece_tree(piece, slot.tri_base as u32, slot.node_base as u32);
                        if nodes.len() > slot.node_capacity {
                            let node_capacity = nodes.len().div_ceil(64) * 64;
                            if self.dynamic_next_node + node_capacity > MAX_DYNAMIC_NODES {
                                return Err(format!(
                                    "dynamic slots exceed {MAX_DYNAMIC_NODES} nodes"
                                ));
                            }
                            slot.node_base = self.dynamic_next_node;
                            slot.node_capacity = node_capacity;
                            self.dynamic_next_node += node_capacity;
                            let rebuilt = build_piece_tree(
                                piece,
                                slot.tri_base as u32,
                                slot.node_base as u32,
                            );
                            if rebuilt.1.len() > slot.node_capacity {
                                return Err("a dynamic piece exceeded its node slot".into());
                            }
                            root = rebuilt.2;
                            queue.write_buffer(
                                &self.observed_tris,
                                ((DYNAMIC_TRI_BASE + slot.tri_base)
                                    * std::mem::size_of::<ObservedTriangle>())
                                    as u64,
                                bytemuck::cast_slice(&rebuilt.0),
                            );
                            queue.write_buffer(
                                &self.observed_nodes,
                                ((DYNAMIC_NODE_BASE + slot.node_base)
                                    * std::mem::size_of::<ObservedNode>())
                                    as u64,
                                bytemuck::cast_slice(&rebuilt.1),
                            );
                        } else {
                            queue.write_buffer(
                                &self.observed_tris,
                                ((DYNAMIC_TRI_BASE + slot.tri_base)
                                    * std::mem::size_of::<ObservedTriangle>())
                                    as u64,
                                bytemuck::cast_slice(&ordered),
                            );
                            queue.write_buffer(
                                &self.observed_nodes,
                                ((DYNAMIC_NODE_BASE + slot.node_base)
                                    * std::mem::size_of::<ObservedNode>())
                                    as u64,
                                bytemuck::cast_slice(&nodes),
                            );
                        }
                        slot.generation = piece.generation;
                        slot.tri_count = piece.triangles.len();
                        slot.root = root;
                        self.dynamic_slots.insert(identity, slot);
                        roots.push(root);
                        piece_refits += 1;
                    }
                    // GPU-expanded cloth pieces (v3 P4): records are expanded
                    // on-GPU into each slot's triangle range; nodes are built
                    // from exact CPU bounds over a static block topology.
                    // Rim triangles of the same cloth arrive as ordinary CPU
                    // pieces above.
                    if let Some(gpu) = gpu_cloth {
                        self.gpu_cloth_upload(queue, gpu);
                        let device = self.device.clone();
                        let refit = self
                            .cloth_refit
                            .get_or_insert_with(|| crate::bvh_refit::BvhRefit::new(&device));
                        let held_tris = gpu.held_indices.len() / 3;
                        for (indices, body, index_base) in [
                            (&gpu.held_indices, gpu.held_body, 0usize),
                            (&gpu.free_indices, gpu.free_body, held_tris),
                        ] {
                            let tri_count = indices.len() / 3;
                            if tri_count == 0 {
                                continue;
                            }
                            let identity = (body, 0);
                            let existing = self.dynamic_slots.get(&identity).cloned();
                            if let Some(slot) = &existing {
                                if slot.generation == gpu.generation
                                    && tri_count <= slot.tri_capacity
                                {
                                    roots.push(slot.root);
                                    piece_reused += 1;
                                    continue;
                                }
                            }
                            let mut slot = match existing {
                                Some(slot) if tri_count <= slot.tri_capacity => slot,
                                other => {
                                    if let Some(old_slot) = other {
                                        self.dynamic_free.push(old_slot);
                                    }
                                    let capacity = tri_count;
                                    let node_capacity = piece_node_capacity(capacity);
                                    if let Some(index) = self.dynamic_free.iter().position(|slot| {
                                        slot.tri_capacity >= capacity
                                            && slot.node_capacity >= node_capacity
                                    }) {
                                        let mut slot = self.dynamic_free.swap_remove(index);
                                        slot.generation = u64::MAX;
                                        slot
                                    } else {
                                        if self.dynamic_next_tri + capacity > MAX_DYNAMIC_TRIS {
                                            return Err(format!(
                                                "dynamic slots exceed {MAX_DYNAMIC_TRIS} triangles"
                                            ));
                                        }
                                        if self.dynamic_next_node + node_capacity > MAX_DYNAMIC_NODES {
                                            return Err(format!(
                                                "dynamic slots exceed {MAX_DYNAMIC_NODES} nodes"
                                            ));
                                        }
                                        let slot = DynamicSlot {
                                            tri_base: self.dynamic_next_tri,
                                            tri_capacity: capacity,
                                            tri_count: 0,
                                            node_base: self.dynamic_next_node,
                                            node_capacity,
                                            root: 0,
                                            generation: u64::MAX,
                                        };
                                        self.dynamic_next_tri += capacity;
                                        self.dynamic_next_node += node_capacity;
                                        slot
                                    }
                                }
                            };
                            let bounds: Vec<([f32; 3], [f32; 3])> = indices
                                .chunks_exact(3)
                                .map(|ix| {
                                    let (mut lo, mut hi) =
                                        ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
                                    for &vi in ix {
                                        let p = gpu.positions[vi as usize];
                                        for axis in 0..3 {
                                            lo[axis] = lo[axis].min(p[axis]);
                                            hi[axis] = hi[axis].max(p[axis]);
                                        }
                                    }
                                    (lo, hi)
                                })
                                .collect();
                            let leaf_max = tri_count.div_ceil(DYNAMIC_LEAF_TARGET).max(1);
                            let (mut nodes, mut root) = build_block_tree(
                                &bounds,
                                leaf_max,
                                slot.tri_base as u32,
                                slot.node_base as u32,
                            );
                            if nodes.len() > slot.node_capacity {
                                let node_capacity = nodes.len().div_ceil(64) * 64;
                                if self.dynamic_next_node + node_capacity > MAX_DYNAMIC_NODES {
                                    return Err(format!(
                                        "dynamic slots exceed {MAX_DYNAMIC_NODES} nodes"
                                    ));
                                }
                                slot.node_base = self.dynamic_next_node;
                                slot.node_capacity = node_capacity;
                                self.dynamic_next_node += node_capacity;
                                (nodes, root) = build_block_tree(
                                    &bounds,
                                    leaf_max,
                                    slot.tri_base as u32,
                                    slot.node_base as u32,
                                );
                                if nodes.len() > slot.node_capacity {
                                    return Err("a dynamic piece exceeded its node slot".into());
                                }
                            }
                            queue.write_buffer(
                                &self.observed_nodes,
                                ((DYNAMIC_NODE_BASE + slot.node_base)
                                    * std::mem::size_of::<ObservedNode>()) as u64,
                                bytemuck::cast_slice(&nodes),
                            );
                            let buffers =
                                self.gpu_cloth_buffers.as_ref().expect("uploaded above");
                            refit.dispatch_expand(
                                &device,
                                queue,
                                &buffers.positions,
                                &buffers.rest,
                                &buffers.forms,
                                &buffers.indices,
                                &self.observed_tris,
                                tri_count as u32,
                                (DYNAMIC_TRI_BASE + slot.tri_base) as u32,
                                index_base as u32,
                                gpu.material_index,
                                gpu.cloth_min,
                                gpu.cloth_extent,
                                gpu.albedo,
                            );
                            slot.generation = gpu.generation;
                            slot.tri_count = tri_count;
                            slot.root = root;
                            self.dynamic_slots.insert(identity, slot);
                            roots.push(root);
                            piece_refits += 1;
                        }
                        // GPU-expanded cut rims (v3 P4): records expanded
                        // on-GPU into each rim slot's triangle range from
                        // the severed-link pairs; bounds arrive with the
                        // section (per-tri, from the same endpoints).
                        for (links, bounds, body, link_base) in [
                            (
                                &gpu.rim_held_links,
                                &gpu.rim_held_bounds,
                                gpu.rim_held_body,
                                0u32,
                            ),
                            (
                                &gpu.rim_free_links,
                                &gpu.rim_free_bounds,
                                gpu.rim_free_body,
                                (gpu.rim_held_links.len().div_ceil(2) * 2) as u32,
                            ),
                        ] {
                            let tri_count = links.len() * 2;
                            if tri_count == 0 {
                                continue;
                            }
                            let identity = (body, 0);
                            let existing = self.dynamic_slots.get(&identity).cloned();
                            if let Some(slot) = &existing {
                                if slot.generation == gpu.generation
                                    && tri_count <= slot.tri_capacity
                                {
                                    roots.push(slot.root);
                                    piece_reused += 1;
                                    continue;
                                }
                            }
                            let mut slot = match existing {
                                Some(slot) if tri_count <= slot.tri_capacity => slot,
                                other => {
                                    if let Some(old_slot) = other {
                                        self.dynamic_free.push(old_slot);
                                    }
                                    let capacity = tri_count;
                                    let node_capacity = piece_node_capacity(capacity);
                                    if let Some(index) = self.dynamic_free.iter().position(|slot| {
                                        slot.tri_capacity >= capacity
                                            && slot.node_capacity >= node_capacity
                                    }) {
                                        let mut slot = self.dynamic_free.swap_remove(index);
                                        slot.generation = u64::MAX;
                                        slot
                                    } else {
                                        if self.dynamic_next_tri + capacity > MAX_DYNAMIC_TRIS {
                                            return Err(format!(
                                                "dynamic slots exceed {MAX_DYNAMIC_TRIS} triangles"
                                            ));
                                        }
                                        if self.dynamic_next_node + node_capacity > MAX_DYNAMIC_NODES {
                                            return Err(format!(
                                                "dynamic slots exceed {MAX_DYNAMIC_NODES} nodes"
                                            ));
                                        }
                                        let slot = DynamicSlot {
                                            tri_base: self.dynamic_next_tri,
                                            tri_capacity: capacity,
                                            tri_count: 0,
                                            node_base: self.dynamic_next_node,
                                            node_capacity,
                                            root: 0,
                                            generation: u64::MAX,
                                        };
                                        self.dynamic_next_tri += capacity;
                                        self.dynamic_next_node += node_capacity;
                                        slot
                                    }
                                }
                            };
                            let leaf_max = tri_count.div_ceil(DYNAMIC_LEAF_TARGET).max(1);
                            let (mut nodes, mut root) = build_block_tree(
                                bounds,
                                leaf_max,
                                slot.tri_base as u32,
                                slot.node_base as u32,
                            );
                            if nodes.len() > slot.node_capacity {
                                let node_capacity = nodes.len().div_ceil(64) * 64;
                                if self.dynamic_next_node + node_capacity > MAX_DYNAMIC_NODES {
                                    return Err(format!(
                                        "dynamic slots exceed {MAX_DYNAMIC_NODES} nodes"
                                    ));
                                }
                                slot.node_base = self.dynamic_next_node;
                                slot.node_capacity = node_capacity;
                                self.dynamic_next_node += node_capacity;
                                (nodes, root) = build_block_tree(
                                    bounds,
                                    leaf_max,
                                    slot.tri_base as u32,
                                    slot.node_base as u32,
                                );
                                if nodes.len() > slot.node_capacity {
                                    return Err("a dynamic piece exceeded its node slot".into());
                                }
                            }
                            queue.write_buffer(
                                &self.observed_nodes,
                                ((DYNAMIC_NODE_BASE + slot.node_base)
                                    * std::mem::size_of::<ObservedNode>()) as u64,
                                bytemuck::cast_slice(&nodes),
                            );
                            let buffers =
                                self.gpu_cloth_buffers.as_ref().expect("uploaded above");
                            refit.dispatch_expand_rims(
                                &device,
                                queue,
                                &buffers.positions,
                                &buffers.forms,
                                &buffers.rim_links,
                                &self.observed_tris,
                                links.len() as u32,
                                link_base,
                                (DYNAMIC_TRI_BASE + slot.tri_base) as u32,
                                gpu.material_index,
                                gpu.cloth_min,
                                gpu.cloth_extent,
                                gpu.albedo,
                                gpu.rim_normal,
                                gpu.rim_thickness,
                            );
                            slot.generation = gpu.generation;
                            slot.tri_count = tri_count;
                            slot.root = root;
                            self.dynamic_slots.insert(identity, slot);
                            roots.push(root);
                            piece_refits += 1;
                        }
                    }
                    // Reclaim slots whose identity is no longer present. A
                    // sustained fire retires bodies as they tear, and those
                    // ranges return to the arena instead of leaking.
                    let live = self.dynamic_slots.len();
                    if live > roots.len() {
                        let used: std::collections::HashSet<(u64, u32)> =
                            self.dynamic_slots.keys().copied().collect();
                        let _ = used;
                        let mut present: std::collections::HashMap<(u64, u32), ()> =
                            std::collections::HashMap::new();
                        let mut occurrences_live: std::collections::HashMap<u64, u32> =
                            std::collections::HashMap::new();
                        for piece in &mesh.pieces {
                            if piece.triangles.is_empty() {
                                continue;
                            }
                            let ordinal = occurrences_live.entry(piece.key).or_insert(0);
                            present.insert((piece.key, *ordinal), ());
                            *ordinal += 1;
                        }
                        if let Some(gpu) = gpu_cloth {
                            if !gpu.held_indices.is_empty() {
                                present.insert((gpu.held_body, 0), ());
                            }
                            if !gpu.free_indices.is_empty() {
                                present.insert((gpu.free_body, 0), ());
                            }
                            if !gpu.rim_held_links.is_empty() {
                                present.insert((gpu.rim_held_body, 0), ());
                            }
                            if !gpu.rim_free_links.is_empty() {
                                present.insert((gpu.rim_free_body, 0), ());
                            }
                        }
                        let retired: Vec<(u64, u32)> = self
                            .dynamic_slots
                            .keys()
                            .filter(|key| !present.contains_key(key))
                            .copied()
                            .collect();
                        for key in retired {
                            if let Some(slot) = self.dynamic_slots.remove(&key) {
                                self.dynamic_free.push(slot);
                            }
                        }
                    }
                    self.dynamic_piece_refits += piece_refits;
                    self.dynamic_piece_reused += piece_reused;
                    self.dynamic_mesh_roots = roots;
                } else {
                    self.dynamic_mesh_triangles = 0;
                    self.dynamic_mesh_roots.clear();
                    self.dynamic_mesh_pieces = 0;
                }
                self.dynamic_mesh_generation = mesh.generation;
                self.gpu_cloth_generation = gpu_cloth.map_or(0, |g| g.generation);
                self.dynamic_mesh_provenance = mesh.provenance;
                self.dynamic_mesh_refits = self.dynamic_mesh_refits.wrapping_add(1);
            }
        } else {
            self.dynamic_mesh_triangles = gpu_fracture_tris;
            self.dynamic_mesh_roots.clear();
            self.dynamic_mesh_pieces = gpu_fracture_pieces;
            self.dynamic_gpu_cloth_pieces = 0;
            self.dynamic_gpu_fracture_pieces = gpu_fracture_pieces;
            self.dynamic_mesh_generation = gpu_fracture.map_or(0, |g| g.generation);
            self.gpu_cloth_generation = 0;
            self.dynamic_mesh_provenance = if gpu_fracture.is_some() {
                SectionProvenance::Inferred
            } else {
                SectionProvenance::Stale
            };
        }
        self.update_gpu_fracture(queue, gpu_fracture)?;
        up_t1 = std::time::Instant::now();
        // Per-pixel residual legibility: upload the channel field once per
        // change, and the appearance law as uniforms.
        let mut params = [0.0f32; 28];
        if let Some(projection) = &scene.residual {
            let same_dims = projection.dims == [self.gi_dims[0], self.gi_dims[1], self.gi_dims[2]]
                && projection.values.len()
                    == projection.dims[0] * projection.dims[1] * projection.dims[2];
            if same_dims {
                let hash = {
                    use std::hash::{Hash, Hasher};
                    let mut hasher = std::collections::hash_map::DefaultHasher::new();
                    projection.values.len().hash(&mut hasher);
                    for [heat, wet] in &projection.values {
                        heat.to_bits().hash(&mut hasher);
                        wet.to_bits().hash(&mut hasher);
                    }
                    projection.heat_gain.to_bits().hash(&mut hasher);
                    projection.wet_gain.to_bits().hash(&mut hasher);
                    hasher.finish()
                };
                if hash != self.residual_hash {
                    let mut bytes = Vec::with_capacity(projection.values.len() * 2);
                    for [heat, wet] in &projection.values {
                        bytes.push((heat.clamp(0.0, 1.0) * 255.0).round() as u8);
                        bytes.push((wet.clamp(0.0, 1.0) * 255.0).round() as u8);
                    }
                    queue.write_texture(
                        wgpu::TexelCopyTextureInfo {
                            texture: &self.residual_tex,
                            mip_level: 0,
                            origin: wgpu::Origin3d::ZERO,
                            aspect: wgpu::TextureAspect::All,
                        },
                        &bytes,
                        wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(projection.dims[0] as u32 * 2),
                            rows_per_image: Some(projection.dims[1] as u32),
                        },
                        wgpu::Extent3d {
                            width: projection.dims[0] as u32,
                            height: projection.dims[1] as u32,
                            depth_or_array_layers: projection.dims[2] as u32,
                        },
                    );
                    self.residual_hash = hash;
                }
                params[0..4].copy_from_slice(&[
                    projection.min[0],
                    projection.min[1],
                    projection.min[2],
                    0.0,
                ]);
                params[4..8].copy_from_slice(&[
                    projection.max[0],
                    projection.max[1],
                    projection.max[2],
                    0.0,
                ]);
                params[8..12].copy_from_slice(&[
                    projection.dims[0] as f32,
                    projection.dims[1] as f32,
                    projection.dims[2] as f32,
                    1.0,
                ]);
                params[12..16].copy_from_slice(&[
                    projection.heat_emission[0],
                    projection.heat_emission[1],
                    projection.heat_emission[2],
                    projection.heat_floor,
                ]);
                params[16..20].copy_from_slice(&[
                    projection.heat_tint[0],
                    projection.heat_tint[1],
                    projection.heat_tint[2],
                    projection.heat_gain,
                ]);
                params[20..24].copy_from_slice(&[
                    projection.wet_emission[0],
                    projection.wet_emission[1],
                    projection.wet_emission[2],
                    projection.wet_floor,
                ]);
                params[24..28].copy_from_slice(&[
                    projection.wet_tint[0],
                    projection.wet_tint[1],
                    projection.wet_tint[2],
                    projection.wet_gain,
                ]);
            }
        }
        queue.write_buffer(&self.residual_params, 0, bytemuck::cast_slice(&params));
        let mut active_lights: Vec<RoomLight> = match frame {
            Some(frame) if frame.lights_active => frame.lights.clone(),
            _ => scene.lights[..scene.lights.len().min(MAX_LIGHTS)].to_vec(),
        };
        if let Some(dynamic) = frame.and_then(|frame| frame.dynamic.as_ref()) {
            // Derived emitters pair against the authored set only; two derived
            // lights on the same body (ball + newest trail segment) must not
            // suppress the stronger one. Nearest derived pairs keep the
            // strongest.
            let authored = active_lights.clone();
            let mut derived = derived_emissive_lights_with_gain(
                &dynamic.capsules,
                &authored,
                self.render_calibration.emissive_gain,
            );
            derived.sort_by(|left, right| right.intensity.total_cmp(&left.intensity));
            let mut kept: Vec<RoomLight> = Vec::new();
            for light in derived {
                let paired = kept.iter().any(|other| {
                    let d = [
                        other.position[0] - light.position[0],
                        other.position[1] - light.position[1],
                        other.position[2] - light.position[2],
                    ];
                    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
                        <= light.radius + other.radius + 0.25
                });
                if !paired {
                    kept.push(light);
                }
            }
            active_lights.extend(kept);
            active_lights.truncate(MAX_LIGHTS);
        }
        if let Some(observed) = &scene.observed {
            // Emissive mesh sections are static geometry: derive their lights
            // on a geometry generation, not per frame.
            if observed.geometry_generation != self.observed_emitters_generation {
                let materials: &[SyntheticMaterial] = frame
                    .filter(|frame| frame.materials_active)
                    .map(|frame| frame.materials.as_slice())
                    .unwrap_or(observed.synthetic.as_slice());
                self.observed_emitters = derived_observed_lights_with_gain(
                    observed,
                    materials,
                    &active_lights,
                    self.render_calibration.emissive_gain,
                );
                self.observed_emitters_generation = observed.geometry_generation;
            }
            active_lights.extend(self.observed_emitters.iter().copied());
            active_lights.truncate(MAX_LIGHTS);
        }
        // Exact architecture emission enters the same active set. Pick the
        // nearest sources to the camera so the per-pixel key-light bound sees
        // the corridor luminaires that actually light the frame; every active
        // ceiling spot takes the exact arch-BVH shadow path.
        if !self.architecture_lights.is_empty() {
            let cam = scene.camera.position;
            let mut nearby: Vec<(f32, f32, RoomLight)> = self
                .architecture_lights
                .iter()
                .map(|light| {
                    let dx = light.position[0] - cam[0];
                    let dy = light.position[1] - cam[1];
                    let dz = light.position[2] - cam[2];
                    let d2 = dx * dx + dy * dy + dz * dz;
                    // Distance alone lets clusters of tiny indicator emitters
                    // crowd out the ceiling key spots. Weight by emitted flux
                    // so the active set keeps the room's key lights while
                    // still favouring nearby fixtures.
                    let score = light.intensity / (6.0 + d2 * 0.25);
                    (d2, score, *light)
                })
                .filter(|(d2, _, _)| *d2 < 45.0 * 45.0)
                .collect();
            nearby.sort_by(|a, b| b.1.total_cmp(&a.1));
            let budget = MAX_LIGHTS.saturating_sub(active_lights.len());
            let near_n = nearby.len();
            active_lights.extend(nearby.into_iter().take(budget).map(|(_, _, light)| light));
            active_lights.truncate(MAX_LIGHTS);
            if rheo_env::var_os("RHEO_DEBUG_LIGHTS").is_some() {
                eprintln!("  active {} ({near_n} nearby, budget {budget})", active_lights.len());
            }
        }
        // The caustic stratum's two strongest sources depend only on the active
        // set: resolve them once, not sixteen times per pixel.
        let mut caustic_first = 0.0f32;
        let mut caustic_second = 0.0f32;
        for light in &active_lights {
            if light.caustics {
                let weight = light.intensity;
                if weight > caustic_first {
                    caustic_second = caustic_first;
                    caustic_first = weight;
                } else if weight > caustic_second {
                    caustic_second = weight;
                }
            }
        }
        queue.write_buffer(
            &self.light_params,
            0,
            bytemuck::cast_slice(&[caustic_first, caustic_second, 0.0f32, 0.0f32]),
        );
        self.active_light_count = active_lights.len();
        self.active_lights = active_lights.clone();
        // The frame's medium section wins; `scene.optics` is the compatibility
        // path for callers that do not yet publish a frame section.
        let medium_section = frame.and_then(|frame| frame.medium.as_ref());
        let medium = medium_section.map(|section| section.grid.as_ref());
        let optics = medium.or(scene.optics.as_ref());
        self.medium_active = optics.is_some();
        self.medium_bounds = optics
            .map(|optics| (optics.min, optics.max, optics.dims))
            .unwrap_or(([0.0; 3], [0.0; 3], [0; 3]));
        self.medium_scatter = medium_section
            .and_then(|section| section.scatter)
            .or(scene.scatter);
        // `RoomScene.capsules` is authoring input for the static complex; the
        // render path only reads the frame's dynamic section.
        if frame.is_none() && !scene.capsules.is_empty() {
            return Err(
                "scene capsules are authoring-only; project them into a complex and set the frame's dynamic section"
                    .into(),
            );
        }
        let active_capsules: &[Capsule] = frame
            .and_then(|frame| frame.dynamic.as_ref())
            .map(|section| section.capsules.as_slice())
            .unwrap_or(&[]);
        self.active_capsule_count = active_capsules.len();
        if active_capsules.len() > MAX_CAPSULES {
            return Err(format!(
                "dynamic capsules {} exceed {}",
                active_capsules.len(),
                MAX_CAPSULES
            ));
        }
        for capsule in active_capsules {
            if !capsule
                .a
                .iter()
                .chain(&capsule.b)
                .chain(std::iter::once(&capsule.radius))
                .all(|value| value.is_finite())
                || capsule.radius <= 0.0
            {
                return Err("dynamic capsule is invalid".into());
            }
        }
        let observed_generation = scene
            .observed
            .as_ref()
            .map(|observed| observed.geometry_generation);
        if overflow || bvh_invalid {
            scene.validate_without_observed()?;
        } else if self.observed_validated == observed_generation {
            scene.validate_without_observed()?;
        } else {
            scene.validate()?;
            self.observed_validated = observed_generation;
        }
        if let Some(optics) = optics
            && optics.dims != self.optics_dims
        {
            return Err("scene optical dims disagree with the renderer".into());
        }
        if let Some(scatter) = &scene.scatter {
            scatter.validate()?;
        }
        if let Some(snapshot) = &scene.page_snapshot
            && (!snapshot.page_size.is_finite() || snapshot.page_size <= 0.0)
        {
            return Err("page snapshot size must be positive".into());
        }
        if let Some(local) = &scene.local_scatter {
            if !local
                .min
                .iter()
                .chain(local.max.iter())
                .all(|value| value.is_finite())
                || (0..3).any(|axis| local.min[axis] >= local.max[axis])
            {
                return Err("local scatter bounds are invalid".into());
            }
            if local.puff_count as usize > MAX_SCATTER_PUFFS {
                return Err("local scatter puff count is invalid".into());
            }
            for puff in &local.puffs[..local.puff_count as usize] {
                if !puff
                    .center
                    .iter()
                    .chain(puff.albedo.iter())
                    .chain(std::iter::once(&puff.radius))
                    .chain(std::iter::once(&puff.density))
                    .all(|value| value.is_finite())
                    || puff.radius <= 0.0
                    || puff.density < 0.0
                {
                    return Err("local scatter puff is invalid".into());
                }
            }
        }
        // Bit 31 is the sky/sun source, valid for outdoor media.
        let source_limit = (if scene.lights.len() >= 32 {
            u32::MAX
        } else {
            (1u32 << scene.lights.len()) - 1
        }) | 0x8000_0000;
        for chart in &scene.field_charts {
            if !chart
                .min
                .iter()
                .chain(chart.max.iter())
                .all(|value| value.is_finite())
                || (0..3).any(|axis| chart.min[axis] > chart.max[axis])
                || chart.sources & !source_limit != 0
                || !chart.priority.is_finite()
                || !chart.medium_density.is_finite()
                || chart.medium_density < 0.0
                || !chart.medium_radius.is_finite()
                || chart.medium_radius <= 0.0
                || !chart.medium_albedo.iter().all(|value| value.is_finite())
                || !chart.gi_albedo.iter().all(|value| value.is_finite())
                || chart
                    .gi_albedo
                    .iter()
                    .any(|value| !(0.0..=1.0).contains(value))
            {
                return Err("field chart is invalid".into());
            }
        }
        let selected = frame
            .map(|frame| frame.active.charts.clone())
            .unwrap_or_else(|| field_chart_order(&scene.field_charts));
        self.field_chart_count = selected.len();
        let mut chart_gi_mask = 0u32;
        for (slot, &index) in selected.iter().enumerate() {
            if slot >= 32 {
                break;
            }
            let chart = &scene.field_charts[index];
            if !scene.options.chart_gi_page_only || chart_in_page(&scene.sectors, chart) {
                chart_gi_mask |= 1u32 << slot;
            }
        }
        self.chart_gi_mask = chart_gi_mask;
        let mut field_source_mask = 0u32;
        for (slot, &index) in selected.iter().enumerate() {
            if slot >= MAX_FIELD_CHARTS {
                break;
            }
            let chart = &scene.field_charts[index];
            // The page scenes solve the charts whose support is in the page;
            // the room keeps every source. The sun bit stays a source.
            if scene.options.chart_gi_page_only && !chart_in_page(&scene.sectors, chart) {
                continue;
            }
            let mut h = 1469598103934665603u64;
            for value in chart.min.iter().chain(chart.max.iter()) {
                hash_f32(&mut h, *value);
            }
            let sources = chart_source_words(chart, &active_lights);
            for word in sources {
                hash_mix(&mut h, u64::from(word));
            }
            hash_f32(&mut h, chart.medium_density);
            hash_f32(&mut h, chart.medium_radius);
            for value in chart.medium_albedo {
                hash_f32(&mut h, value);
            }
            hash_mix(&mut h, u64::from(chart.medium_form));
            for (light_index, light) in active_lights.iter().enumerate() {
                if light_index >= 256
                    || sources[light_index / 32] & (1u32 << (light_index % 32)) == 0
                {
                    continue;
                }
                for value in light.position.iter().chain(light.color.iter()) {
                    hash_f32(&mut h, *value);
                }
                hash_f32(&mut h, light.intensity);
                hash_f32(&mut h, light.radius);
                for value in light.direction.iter() {
                    hash_f32(&mut h, *value);
                }
                hash_f32(&mut h, light.outer_cos);
                hash_f32(&mut h, light.inner_cos);
            }
            if chart.sources & 0x8000_0000 != 0 {
                if let Some(sky) = scene.sky {
                    for value in sky.sun_direction.iter().chain(sky.sun_color.iter()) {
                        hash_f32(&mut h, *value);
                    }
                    hash_f32(&mut h, sky.sun_intensity);
                    for value in sky
                        .horizon_color
                        .iter()
                        .chain(sky.zenith_color.iter())
                        .chain(sky.ground_color.iter())
                    {
                        hash_f32(&mut h, *value);
                    }
                    hash_f32(&mut h, sky.haze);
                }
            }
            if let Some(scatter) = scene.scatter {
                hash_f32(&mut h, scatter.density);
                for value in scatter.albedo {
                    hash_f32(&mut h, value);
                }
            }
            if h != self.field_source_hashes[slot] {
                field_source_mask |= 1u32 << slot;
                self.field_source_hashes[slot] = h;
            }
        }
        // The source also depends on the camera/portal/optics context, which the
        // page charts do not cross (static camera). Outside the page scenes the
        // expensive context hash is avoided by refreshing every chart.
        let mut chart_gi_key = 1469598103934665603u64;
        // The local chart solve has its own depth and energy; a change in the
        // global threshold/bounce count must not invalidate it. Coupling them
        // made a global one-pass control re-solve every chart.
        hash_mix(&mut chart_gi_key, u64::from(scene.options.chart_bounces));
        hash_mix(&mut chart_gi_key, u64::from(scene.options.chart_gi));
        hash_f32(&mut chart_gi_key, scene.options.gi_albedo);
        hash_mix(
            &mut chart_gi_key,
            scene
                .observed
                .as_ref()
                .map_or(0, |observed| observed.geometry_generation),
        );
        hash_mix(
            &mut chart_gi_key,
            frame
                .and_then(|frame| frame.dynamic_mesh.as_ref())
                .map_or(0, |mesh| mesh.generation),
        );
        if chart_gi_key != self.chart_gi_key {
            self.chart_gi_key = chart_gi_key;
            self.chart_gi_valid = false;
        }
        if field_source_mask != 0 {
            self.chart_gi_valid = false;
        }
        self.field_source_mask = if scene.options.chart_gi_page_only {
            field_source_mask
        } else {
            u32::MAX
        };
        let up_t2 = std::time::Instant::now();
        let page_snapshot = frame
            .map(|frame| &frame.page_snapshot)
            .or(scene.page_snapshot.as_ref());
        // The dense chart albedo is static observed data: it changes with the
        // chart set and the room, not with the camera. Rebuild only on change.
        let gi_albedo_value = scene.options.gi_albedo.clamp(0.0, 0.999);
        let mut gi_albedo_hash = 1469598103934665603u64;
        for value in scene.room_min.iter().chain(scene.room_max.iter()) {
            hash_f32(&mut gi_albedo_hash, *value);
        }
        for value in self.gi_dims {
            hash_mix(&mut gi_albedo_hash, value as u64);
        }
        hash_f32(&mut gi_albedo_hash, gi_albedo_value);
        if let Some(observed) = &scene.observed {
            hash_mix(&mut gi_albedo_hash, observed.geometry_generation);
            hash_mix(&mut gi_albedo_hash, observed.generation);
        }
        for index in &selected {
            if let Some(chart) = scene.field_charts.get(*index) {
                hash_mix(&mut gi_albedo_hash, *index as u64);
                for value in chart.min.iter().chain(chart.max.iter()) {
                    hash_f32(&mut gi_albedo_hash, *value);
                }
                for value in chart.gi_albedo {
                    hash_f32(&mut gi_albedo_hash, value);
                }
            }
        }
        if gi_albedo_hash != self.gi_albedo_hash
            || self.gi_albedo_cache.len() != self.gi_dims.iter().product::<usize>() * 4
        {
            self.gi_albedo_cache = build_gi_albedo(
                &scene.field_charts,
                &selected,
                scene.observed.as_ref(),
                scene
                    .observed
                    .as_ref()
                    .map(|observed| observed.synthetic.as_slice()),
                frame.map(|frame| frame.support.as_slice()),
                scene.room_min,
                scene.room_max,
                self.gi_dims,
                gi_albedo_value,
            );
            self.gi_albedo_hash = gi_albedo_hash;
        }
        let mut gi_albedo_dense = self.gi_albedo_cache.clone();
        if let Some(dynamic) = frame.and_then(|frame| frame.dynamic.as_ref()) {
            splat_gi_capsules(
                &mut gi_albedo_dense,
                &dynamic.capsules,
                scene.room_min,
                scene.room_max,
                self.gi_dims,
            );
        }
        // P0.1: the region/contact complex is the support authority. If the
        // scene publishes a HolonPack, the support is its projection on an
        // all-free grid; an observed frame (no pack) is used exactly; the
        // authored builder is the final fallback. `--prespace` is the gate.
        let pack_key = scene.options.holon_pack.as_ref().map(|_| {
            (
                self.gi_dims,
                scene.room_min.map(f32::to_bits),
                scene.room_max.map(f32::to_bits),
            )
        });
        let pack_source_matches = match (
            scene.options.holon_pack.as_ref(),
            self.pack_support_source.as_ref(),
        ) {
            (Some(current), Some(previous)) => std::sync::Arc::ptr_eq(current, previous),
            _ => false,
        };
        let pack_cache_hit = pack_source_matches
            && self.pack_support_key == pack_key
            && self.holons.support_projected
            && self.support_mask_hash != 0
            && self.pack_support_cache.is_some();
        let (mut support_bytes, support_counts, mut support_aperture, mut support_aperture_sub) =
            if pack_cache_hit {
                // The support relation is unchanged: reuse the projected grid
                // without cloning the 4 MB fine aperture or re-uploading it.
                let (support, counts, aperture, _sub) =
                    self.pack_support_cache.as_ref().expect("cached support");
                (support.clone(), *counts, aperture.clone(), Vec::new())
            } else {
                let selected = select_support_authority(
                    scene.options.holon_pack.as_deref(),
                    self.gi_dims,
                    scene.room_min,
                    scene.room_max,
                    frame.map(|frame| {
                        (
                            frame.support.as_slice(),
                            frame.support_counts,
                            frame.aperture.as_slice(),
                        )
                    }),
                )?;
                let (mut sb, sc, mut sa, selected_aperture_sub) = if let Some(selected) = selected {
                    selected
                } else {
                    let (cells, counts, aperture) = build_gi_support(SupportSpec {
                        room_min: scene.room_min,
                        room_max: scene.room_max,
                        sectors: &scene.sectors,
                        portals: &scene.portals,
                        side_room: scene.side_room,
                        legacy_portal: scene.portal,
                        dims: self.gi_dims,
                        enabled: scene.options.gi_support,
                        aperture: scene.options.gi_aperture,
                        apertures: &scene.options.apertures,
                        fractional_apertures: &scene.options.fractional_apertures,
                    });
                    (cells, counts, aperture, None)
                };
                // An observed frame carries no aperture plane; its binary support is
                // the whole record. Normalize once so the projection has both faces.
                if sa.len() != sb.len() {
                    sa = sb
                        .iter()
                        .map(|value| if *value == 0 { 0.0 } else { 1.0 })
                        .collect();
                }
                let mut sas = selected_aperture_sub.unwrap_or_else(|| {
                    expand_aperture_sub(&sb, &sa, self.gi_dims, APERTURE_SUB)
                });
                // The coarse support is a projection of the one complex. Keep the
                // scene's base so an upload can reproject without rebuilding it.
                self.base_support = sb.clone();
                self.base_aperture = sa.clone();
                self.base_aperture_sub = sas.clone();
                self.base_room = (scene.room_min, scene.room_max);
                if !self.holons.support_projected {
                    if let Some(pack) = self.holons.pack.as_ref() {
                        let mut projected_support = sb.clone();
                        let mut projected_aperture = sa.clone();
                        let mut projected_sub = sas.clone();
                        self.holon_support_cells = pack.project_support_sub(
                            self.gi_dims,
                            scene.room_min,
                            scene.room_max,
                            APERTURE_SUB,
                            &mut projected_support,
                            &mut projected_aperture,
                            &mut projected_sub,
                        )?;
                        sb = projected_support;
                        sa = projected_aperture;
                        sas = projected_sub;
                    }
                }
                if let (Some(key), Some(pack)) =
                    (pack_key.clone(), scene.options.holon_pack.as_ref())
                {
                    self.pack_support_key = Some(key);
                    self.pack_support_source = Some(std::sync::Arc::clone(pack));
                    self.pack_support_cache =
                        Some((sb.clone(), sc, sa.clone(), sas.clone()));
                }
                (sb, sc, sa, sas)
            };
        self.gi_support_counts = support_counts;
        let portals = scene_portals(scene);
        self.portal_state = portal_aperture_fractions(
            &portals,
            &support_aperture,
            &support_bytes,
            scene.room_min,
            scene.room_max,
            self.gi_dims,
        );
        // When the scene publishes a HolonPack, the support is its projection;
        // derive the active GI bricks from that projected support, not from a
        // previously prepared frame's active set (which can lag the pack).
        let (brick_table, brick_stats) = if let Some(frame) = frame
            && scene.options.holon_pack.is_none()
        {
            (frame.active.bricks.clone(), frame.brick_stats)
        } else {
            build_gi_brick_table(&support_bytes, self.gi_dims)
        };
        // The page set is the residency projection. Unknown pages are not
        // evidence; their bricks are excluded from the sparse atlas. Resident
        // and Stale pages remain addressable; Stale is labelled per pixel.
        let (brick_table, brick_stats) = if frame.is_none() {
            if let Some(snapshot) = page_snapshot {
                let table = filter_gi_bricks_by_pages(
                    brick_table,
                    self.gi_dims,
                    scene.room_min,
                    scene.room_max,
                    snapshot,
                );
                let mut stats = brick_stats;
                stats.active_bricks = table.len();
                stats.active_probes = table.len() * GI_BRICK_DIMS.iter().product::<usize>();
                stats.sparse_bytes = stats.active_probes * GI_VOLUME_BYTES
                    + stats.total_bricks * 4
                    + stats.active_bricks * 12;
                (table, stats)
            } else {
                (brick_table, brick_stats)
            }
        } else {
            (brick_table, brick_stats)
        };
        // The atlas is a bounded page: only resident active bricks are
        // addressed. A level that overflows the page budget is reported by
        // `gi_brick_stats`; its nonresident bricks read as zero until T3.22
        // residency selects and streams pages.
        let (mut brick_table, mut brick_stats) = (brick_table, brick_stats);
        if brick_table.len() > GI_BRICK_BUDGET {
            // Choose the overflow by the room's own layout, never by the camera.
            // Sorting by camera distance re-selects the support every step, which
            // marks the whole field dirty and restarts the solve: the field then
            // never leaves its first passes and every surface drifts (measured
            // 900 updates in 900 frames, table length oscillating 240..255).
            brick_table.sort_by_key(|brick| (brick[2], brick[1], brick[0]));
            brick_stats.dropped_bricks += brick_table.len() - GI_BRICK_BUDGET;
            brick_table.truncate(GI_BRICK_BUDGET);
            brick_stats.active_bricks = brick_table.len();
            brick_stats.active_probes = brick_table.len() * GI_BRICK_DIMS.iter().product::<usize>();
            brick_stats.sparse_bytes = brick_stats.active_probes * GI_VOLUME_BYTES
                + brick_stats.total_bricks * 4
                + brick_stats.active_bricks * 12;
        }
        let resident = brick_table.len().min(MAX_GI_BRICKS);
        self.gi_brick_table = brick_table[..resident].to_vec();
        self.gi_brick_stats = brick_stats;
        let (brick_dims, brick_index) = build_gi_brick_index(&self.gi_brick_table, self.gi_dims);
        self.gi_brick_dims = brick_dims;
        self.gi_active_count = resident;
        self.gi_albedo_uploaded = gi_albedo_dense.clone();
        let albedo_bytes = if self.gi_sparse {
            compact_gi_albedo(&gi_albedo_dense, &self.gi_brick_table, self.gi_dims)
        } else {
            gi_albedo_dense
        };
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.gi_albedo_tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &albedo_bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(self.gi_copy_dims[0] as u32 * 4),
                rows_per_image: Some(self.gi_copy_dims[1] as u32),
            },
            wgpu::Extent3d {
                width: self.gi_copy_dims[0] as u32,
                height: self.gi_copy_dims[1] as u32,
                depth_or_array_layers: self.gi_copy_dims[2] as u32,
            },
        );
        if self.gi_sparse {
            let index_bytes: Vec<u8> = brick_index.iter().flat_map(|v| v.to_le_bytes()).collect();
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.gi_brick_index,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &index_bytes,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.gi_brick_dims[0] as u32 * 2),
                    rows_per_image: Some(self.gi_brick_dims[1] as u32),
                },
                wgpu::Extent3d {
                    width: self.gi_brick_dims[0] as u32,
                    height: self.gi_brick_dims[1] as u32,
                    depth_or_array_layers: self.gi_brick_dims[2] as u32,
                },
            );
            let mut active: Vec<u8> = Vec::with_capacity(MAX_GI_BRICKS * 16);
            for brick in &self.gi_brick_table {
                for value in [brick[0], brick[1], brick[2], 0] {
                    active.extend_from_slice(&value.to_le_bytes());
                }
            }
            active.resize(MAX_GI_BRICKS * 16, 0);
            queue.write_buffer(&self.gi_active, 0, &active);
        }
        if !pack_cache_hit {
            self.upload_gi_support(
                queue,
                &support_bytes,
                &support_aperture,
                &support_aperture_sub,
            );
        }
        // When the unified grade-1 directional field is active (`gi_moment`),
        // stamp all opaque non-emissive dynamic triangles and capsules into
        // the one `gi_aperture` sub-grid so doors, props, beams, pedestals,
        // masonry, and actors cast grounded one-field shadows automatically.
        if scene.options.gi_moment {
            let mut dyn_gen = 1469598103934665603u64;
            if let Some(frame) = frame
                && let Some(mesh) = &frame.dynamic_mesh
            {
                for piece in &mesh.pieces {
                    dyn_gen ^= piece.generation;
                    dyn_gen = dyn_gen.wrapping_mul(1099511628211);
                    dyn_gen ^= piece.triangles.len() as u64;
                    dyn_gen = dyn_gen.wrapping_mul(1099511628211);
                }
            }
            for cap in &scene.capsules {
                if cap.material.emission > 0.0 || cap.radius < 0.035 {
                    continue;
                }
                for value in cap.a.iter().chain(cap.b.iter()).chain([cap.radius].iter()) {
                    hash_f32(&mut dyn_gen, *value);
                }
            }
            if !pack_cache_hit || dyn_gen != self.dynamic_aperture_gen {
                let sub_dims = [
                    self.gi_dims[0] * APERTURE_SUB,
                    self.gi_dims[1] * APERTURE_SUB,
                    self.gi_dims[2] * APERTURE_SUB,
                ];
                let expected = sub_dims[0] * sub_dims[1] * sub_dims[2];
                let base_sub: &[f32] = if support_aperture_sub.len() == expected {
                    &support_aperture_sub
                } else {
                    &self.base_aperture_sub
                };
                if base_sub.len() == expected {
                    self.dynamic_aperture_scratch.clear();
                    self.dynamic_aperture_scratch.extend_from_slice(base_sub);
                    let pieces: &[crate::field_scene::DynamicPiece] = frame
                        .and_then(|f| f.dynamic_mesh.as_ref())
                        .map_or(&[], |m| m.pieces.as_slice());
                    stamp_dynamic_aperture_sub(
                        &mut self.dynamic_aperture_scratch,
                        sub_dims,
                        scene.room_min,
                        scene.room_max,
                        pieces,
                        &scene.capsules,
                    );
                    queue.write_texture(
                        wgpu::TexelCopyTextureInfo {
                            texture: &self.gi_aperture,
                            mip_level: 0,
                            origin: wgpu::Origin3d::ZERO,
                            aspect: wgpu::TextureAspect::All,
                        },
                        bytemuck::cast_slice(&self.dynamic_aperture_scratch),
                        wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(sub_dims[0] as u32 * 4),
                            rows_per_image: Some(sub_dims[1] as u32),
                        },
                        wgpu::Extent3d {
                            width: sub_dims[0] as u32,
                            height: sub_dims[1] as u32,
                            depth_or_array_layers: sub_dims[2] as u32,
                        },
                    );
                    self.dynamic_aperture_gen = dyn_gen;
                    self.gi_support_dirty = true;
                }
            }
        }
        let up_t3 = std::time::Instant::now();
        // The support texture is a static relation of the room and the portal
        // state; rebuild and upload only when that relation changes.
        let mut support_upload_hash = 1469598103934665603u64;
        for value in scene.room_min.iter().chain(scene.room_max.iter()) {
            hash_f32(&mut support_upload_hash, *value);
        }
        for (min, max) in &scene.sectors {
            for value in min.iter().chain(max.iter()) {
                hash_f32(&mut support_upload_hash, *value);
            }
        }
        for portal in &scene.portals {
            for value in portal.min.iter().chain(portal.max.iter()) {
                hash_f32(&mut support_upload_hash, *value);
            }
            hash_f32(&mut support_upload_hash, portal.openness);
            hash_mix(&mut support_upload_hash, portal.axis as u32 as u64);
        }
        for bounds in [scene.side_room, scene.portal].into_iter().flatten() {
            for value in bounds.0.iter().chain(bounds.1.iter()) {
                hash_f32(&mut support_upload_hash, *value);
            }
        }
        for value in self.optics_dims.iter().chain(self.scatter_dims.iter()) {
            hash_mix(&mut support_upload_hash, *value as u64);
        }
        hash_mix(
            &mut support_upload_hash,
            u64::from(scene.options.gi_support),
        );
        hash_mix(
            &mut support_upload_hash,
            u64::from(scene.options.gi_aperture),
        );
        hash_mix(
            &mut support_upload_hash,
            u64::from(
                frame
                    .and_then(|frame| frame.support_section.as_ref())
                    .is_some(),
            ),
        );
        if support_upload_hash != self.support_upload_hash {
            let one_support = frame.and_then(|frame| frame.support_section.as_deref());
            let (scatter_support_bytes, _, _) = if let Some(one) = one_support {
                let (cells, counts) =
                    one.project_to(scene.room_min, scene.room_max, self.scatter_dims);
                (cells, counts, Vec::new())
            } else {
                build_gi_support(SupportSpec {
                    room_min: scene.room_min,
                    room_max: scene.room_max,
                    sectors: &scene.sectors,
                    portals: &scene.portals,
                    side_room: scene.side_room,
                    legacy_portal: scene.portal,
                    dims: self.scatter_dims,
                    enabled: scene.options.gi_support,
                    aperture: scene.options.gi_aperture,
                    apertures: &scene.options.apertures,
                    fractional_apertures: &scene.options.fractional_apertures,
                })
            };
            let (optics_support_bytes, _, _) = if let Some(one) = one_support {
                let (cells, counts) =
                    one.project_to(scene.room_min, scene.room_max, self.optics_dims);
                (cells, counts, Vec::new())
            } else {
                build_gi_support(SupportSpec {
                    room_min: scene.room_min,
                    room_max: scene.room_max,
                    sectors: &scene.sectors,
                    portals: &scene.portals,
                    side_room: scene.side_room,
                    legacy_portal: scene.portal,
                    dims: self.optics_dims,
                    enabled: scene.options.gi_support,
                    aperture: scene.options.gi_aperture,
                    apertures: &scene.options.apertures,
                    fractional_apertures: &scene.options.fractional_apertures,
                })
            };
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.optics_support,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &optics_support_bytes,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.optics_dims[0] as u32),
                    rows_per_image: Some(self.optics_dims[1] as u32),
                },
                wgpu::Extent3d {
                    width: self.optics_dims[0] as u32,
                    height: self.optics_dims[1] as u32,
                    depth_or_array_layers: self.optics_dims[2] as u32,
                },
            );
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.scatter_support,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &scatter_support_bytes,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.scatter_dims[0] as u32),
                    rows_per_image: Some(self.scatter_dims[1] as u32),
                },
                wgpu::Extent3d {
                    width: self.scatter_dims[0] as u32,
                    height: self.scatter_dims[1] as u32,
                    depth_or_array_layers: self.scatter_dims[2] as u32,
                },
            );
            self.support_upload_hash = support_upload_hash;
        }
        for sphere in &scene.spheres {
            sphere.validate()?;
        }
        for light in &scene.lights {
            if !light.radius.is_finite() || light.radius < 0.0 {
                return Err("light radius is invalid".into());
            }
        }
        if scene.panels.len() > MAX_PANELS
            || active_capsules.len() > MAX_CAPSULES
            || scene.spheres.len() > MAX_SPHERES
        {
            return Err("scene exceeds renderer array limits".into());
        }
        if active_lights.len() > MAX_LIGHTS {
            return Err(format!(
                "active lights {} exceed the streaming pool {MAX_LIGHTS}",
                active_lights.len()
            ));
        }
        let mut light_bytes = vec![0u8; MAX_LIGHTS * 64];
        for (index, light) in active_lights.iter().enumerate() {
            let offset = index * 64;
            write_vec4(
                &mut light_bytes[offset..offset + 16],
                [
                    light.position[0],
                    light.position[1],
                    light.position[2],
                    light.radius,
                ],
            );
            write_vec4(
                &mut light_bytes[offset + 16..offset + 32],
                [
                    light.color[0],
                    light.color[1],
                    light.color[2],
                    light.intensity,
                ],
            );
            write_vec4(
                &mut light_bytes[offset + 32..offset + 48],
                [
                    light.direction[0],
                    light.direction[1],
                    light.direction[2],
                    light.outer_cos,
                ],
            );
            write_vec4(
                &mut light_bytes[offset + 48..offset + 64],
                [
                    light.inner_cos,
                    if light.shadows { 1.0 } else { 0.0 },
                    if light.caustics { 1.0 } else { 0.0 },
                    light.room as f32,
                ],
            );
        }
        let up_t3b = std::time::Instant::now();
        queue.write_buffer(&self.lights, 0, &light_bytes);

        let mut panel_bytes = vec![0u8; MAX_PANELS * 64];
        for (index, panel) in scene.panels.iter().enumerate() {
            let offset = index * 64;
            write_vec4(
                &mut panel_bytes[offset..offset + 16],
                [
                    panel.min[0],
                    panel.min[1],
                    panel.min[2],
                    panel.material.pattern as f32,
                ],
            );
            write_vec4(
                &mut panel_bytes[offset + 16..offset + 32],
                [
                    panel.max[0],
                    panel.max[1],
                    panel.max[2],
                    panel.material.pattern_scale,
                ],
            );
            write_vec4(
                &mut panel_bytes[offset + 32..offset + 48],
                [
                    panel.material.albedo[0],
                    panel.material.albedo[1],
                    panel.material.albedo[2],
                    0.0,
                ],
            );
            write_vec4(
                &mut panel_bytes[offset + 48..offset + 64],
                [
                    panel.material.accent[0],
                    panel.material.accent[1],
                    panel.material.accent[2],
                    0.0,
                ],
            );
        }
        queue.write_buffer(&self.panels, 0, &panel_bytes);

        // A frozen dynamic section keeps its implicit representation in the
        // capsule buffer. Skip the write while the same active set is frozen;
        // a wake or a changed count uploads again.
        let frozen = frame
            .and_then(|frame| frame.dynamic.as_ref())
            .is_some_and(|section| section.stability == SectionStability::Stable);
        if !frozen || self.capsules_uploaded_count != active_capsules.len() {
            let mut capsule_bytes = vec![0u8; MAX_CAPSULES * 64];
            for (index, capsule) in active_capsules.iter().enumerate() {
                let offset = index * 64;
                let r_b = if capsule.radius_b > 0.0 {
                    capsule.radius_b
                } else {
                    capsule.radius
                };
                write_vec4(
                    &mut capsule_bytes[offset..offset + 16],
                    [capsule.a[0], capsule.a[1], capsule.a[2], capsule.radius],
                );
                write_vec4(
                    &mut capsule_bytes[offset + 16..offset + 32],
                    [capsule.b[0], capsule.b[1], capsule.b[2], r_b],
                );
                write_vec4(
                    &mut capsule_bytes[offset + 32..offset + 48],
                    [
                        capsule.material.albedo[0],
                        capsule.material.albedo[1],
                        capsule.material.albedo[2],
                        capsule.material.emission,
                    ],
                );
                write_vec4(
                    &mut capsule_bytes[offset + 48..offset + 64],
                    [
                        capsule.blend,
                        capsule.relief,
                        capsule.material.metallic,
                        capsule.material.roughness,
                    ],
                );
            }
            queue.write_buffer(&self.capsules, 0, &capsule_bytes);
            self.capsules_uploaded_count = active_capsules.len();
            self.capsule_uploads = self.capsule_uploads.wrapping_add(1);
        }

        let mut sphere_bytes = vec![0u8; MAX_SPHERES * 96];
        for (index, sphere) in scene.spheres.iter().enumerate() {
            let offset = index * 96;
            sphere_bytes[offset..offset + 96].copy_from_slice(&sphere_record(sphere));
        }
        queue.write_buffer(&self.spheres, 0, &sphere_bytes);

        let mut field_bytes = vec![0u8; MAX_FIELD_CHARTS * 128];
        for (index, &chart_index) in selected.iter().enumerate() {
            let chart = &scene.field_charts[chart_index];
            let offset = index * 128;
            write_vec4(
                &mut field_bytes[offset..offset + 16],
                [chart.min[0], chart.min[1], chart.min[2], 0.0],
            );
            write_vec4(
                &mut field_bytes[offset + 16..offset + 32],
                [chart.max[0], chart.max[1], chart.max[2], 0.0],
            );
            let sources = chart_source_words(chart, &active_lights);
            for word in 0..8 {
                field_bytes[offset + 32 + word * 4..offset + 36 + word * 4]
                    .copy_from_slice(&sources[word].to_le_bytes());
            }
            field_bytes[offset + 64..offset + 68].copy_from_slice(&chart.priority.to_le_bytes());
            let chart_base = chart.gi_albedo;
            field_bytes[offset + 68..offset + 72].copy_from_slice(&chart_base[0].to_le_bytes());
            field_bytes[offset + 72..offset + 76].copy_from_slice(&chart_base[1].to_le_bytes());
            field_bytes[offset + 76..offset + 80]
                .copy_from_slice(&chart.medium_extinction.to_le_bytes());
            write_vec4(
                &mut field_bytes[offset + 80..offset + 96],
                [
                    chart.medium_density,
                    chart.medium_radius,
                    chart.medium_albedo[0],
                    chart.medium_albedo[1],
                ],
            );
            let sun = if chart.sources & 0x8000_0000 != 0 {
                1.0
            } else {
                0.0
            };
            write_vec4(
                &mut field_bytes[offset + 96..offset + 112],
                [
                    chart.medium_albedo[2],
                    chart_base[2],
                    FIELD_SCATTER_SCALE,
                    sun,
                ],
            );
            write_vec4(
                &mut field_bytes[offset + 112..offset + 128],
                [if chart.medium_form { 1.0 } else { 0.0 }, 0.0, 0.0, 0.0],
            );
        }
        queue.write_buffer(&self.field_charts, 0, &field_bytes);

        // The chart index is a relation of the chart bounds and the selected
        // set; it changes when the active chart set or the room does, not
        // every frame.
        let mut field_index_hash = 1469598103934665603u64;
        for value in scene.room_min.iter().chain(scene.room_max.iter()) {
            hash_f32(&mut field_index_hash, *value);
        }
        for chart in &scene.field_charts {
            for value in chart.min.iter().chain(chart.max.iter()) {
                hash_f32(&mut field_index_hash, *value);
            }
        }
        for index in &selected {
            hash_mix(&mut field_index_hash, *index as u64);
        }
        hash_f32(
            &mut field_index_hash,
            if scene.options.outdoor_page {
                OUTDOOR_PAGE_DEPTH
            } else {
                0.0
            },
        );
        if field_index_hash != self.field_index_hash {
            let page_max = [
                scene.room_max[0],
                scene.room_max[1],
                scene.room_max[2]
                    + if scene.options.outdoor_page {
                        OUTDOOR_PAGE_DEPTH
                    } else {
                        0.0
                    },
            ];
            let field_index_bytes =
                build_field_index(&scene.field_charts, &selected, scene.room_min, page_max);
            let index_dims = FIELD_INDEX_DIMS;
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.field_index,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &field_index_bytes,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(index_dims[0] as u32 * 2),
                    rows_per_image: Some(index_dims[1] as u32),
                },
                wgpu::Extent3d {
                    width: index_dims[0] as u32,
                    height: index_dims[1] as u32,
                    depth_or_array_layers: index_dims[2] as u32,
                },
            );
            self.field_index_hash = field_index_hash;
        }

        let write_brick =
            |texture: &wgpu::Texture, start: [usize; 3], end: [usize; 3], bytes: &[u8]| {
                let extent = [end[0] - start[0], end[1] - start[1], end[2] - start[2]];
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture,
                        mip_level: 0,
                        origin: wgpu::Origin3d {
                            x: start[0] as u32,
                            y: start[1] as u32,
                            z: start[2] as u32,
                        },
                        aspect: wgpu::TextureAspect::All,
                    },
                    bytes,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some((extent[0] * 4) as u32),
                        rows_per_image: Some(extent[1] as u32),
                    },
                    wgpu::Extent3d {
                        width: extent[0] as u32,
                        height: extent[1] as u32,
                        depth_or_array_layers: extent[2] as u32,
                    },
                );
            };
        let zero_brick = |start: [usize; 3], end: [usize; 3]| {
            vec![0u8; (end[0] - start[0]) * (end[1] - start[1]) * (end[2] - start[2]) * 4]
        };
        if let Some(section) = medium_section {
            let scale = section
                .grid
                .sigma
                .iter()
                .flat_map(|value| value.iter())
                .fold(OPTICAL_SCALE, |scale, value| scale.max(*value));
            self.optical_scale = scale;
            // A full legacy upload may have left cells outside the new bricks.
            if self.medium_was_full {
                let zeros = vec![0u8; self.optics_dims.iter().product::<usize>() * 4];
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &self.optics,
                        mip_level: 0,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    &zeros,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some((self.optics_dims[0] * 4) as u32),
                        rows_per_image: Some(self.optics_dims[1] as u32),
                    },
                    wgpu::Extent3d {
                        width: self.optics_dims[0] as u32,
                        height: self.optics_dims[1] as u32,
                        depth_or_array_layers: self.optics_dims[2] as u32,
                    },
                );
                self.medium_was_full = false;
            }
            for brick in self.medium_bricks.iter() {
                let changed = section
                    .bricks
                    .iter()
                    .find(|next| next.key == brick.key)
                    .is_none_or(|next| next.start != brick.start || next.end != brick.end);
                if changed {
                    let zeros = zero_brick(brick.start, brick.end);
                    write_brick(&self.optics, brick.start, brick.end, &zeros);
                }
            }
            for brick in &section.bricks {
                let bytes = section.grid.brick_bytes(scale, brick.start, brick.end)?;
                write_brick(&self.optics, brick.start, brick.end, &bytes);
            }
            self.medium_bricks = section.bricks.clone();
        } else if let Some(optics) = optics {
            for brick in &self.medium_bricks {
                let zeros = zero_brick(brick.start, brick.end);
                write_brick(&self.optics, brick.start, brick.end, &zeros);
            }
            self.medium_bricks.clear();
            self.medium_was_full = true;
            let scale = optics
                .sigma
                .iter()
                .flat_map(|value| value.iter())
                .fold(OPTICAL_SCALE, |scale, value| scale.max(*value));
            self.optical_scale = scale;
            let bytes = optics.bytes(scale)?;
            let expected = self.optics_dims[0] * self.optics_dims[1] * self.optics_dims[2] * 4;
            if bytes.len() != expected {
                return Err("optical field byte length is invalid".into());
            }
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.optics,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                &bytes,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some((self.optics_dims[0] * 4) as u32),
                    rows_per_image: Some(self.optics_dims[1] as u32),
                },
                wgpu::Extent3d {
                    width: self.optics_dims[0] as u32,
                    height: self.optics_dims[1] as u32,
                    depth_or_array_layers: self.optics_dims[2] as u32,
                },
            );
        }
        if scene.terrain.is_some() || !self.terrain_uploaded {
            let layer_floats = TERRAIN_DIMS[0] * TERRAIN_DIMS[1] * 4;
            let mut terrain_data = vec![0f32; layer_floats * 2];
            if let Some(terrain) = &scene.terrain {
                for (layer, data) in [Some(&terrain.far), terrain.near.as_ref()]
                    .into_iter()
                    .enumerate()
                    .filter_map(|(index, layer)| layer.map(|layer| (index, layer)))
                {
                    if data.dims != TERRAIN_DIMS {
                        return Err("terrain dims disagree with the renderer".into());
                    }
                    if data.heights.len() != TERRAIN_DIMS[0] * TERRAIN_DIMS[1] {
                        return Err("terrain height count is invalid".into());
                    }
                    let base = layer * layer_floats;
                    for (index, height) in data.heights.iter().enumerate() {
                        terrain_data[base + index * 4] = *height;
                    }
                }
            }
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.terrain_tex,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                bytemuck::cast_slice(&terrain_data),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(TERRAIN_DIMS[0] as u32 * 16),
                    rows_per_image: Some(TERRAIN_DIMS[1] as u32),
                },
                wgpu::Extent3d {
                    width: TERRAIN_DIMS[0] as u32,
                    height: TERRAIN_DIMS[1] as u32,
                    depth_or_array_layers: 2,
                },
            );
            self.terrain_uploaded = true;
        }
        let mut page_bytes = vec![0u8; PAGE_TABLE_BYTES];
        let page_frame = frame
            .map(|frame| frame.frame)
            .unwrap_or_else(crate::pages::FieldFrame::default);
        for (axis, value) in page_frame.origin.iter().enumerate() {
            page_bytes[16 + axis * 4..16 + axis * 4 + 4].copy_from_slice(&value.to_le_bytes());
        }
        page_bytes[28..32].copy_from_slice(&page_frame.scale.to_le_bytes());
        if let Some(snapshot) = page_snapshot {
            let count = snapshot.pages.len().min(MAX_PAGE_RECORDS);
            page_bytes[0..4].copy_from_slice(&snapshot.page_size.to_le_bytes());
            page_bytes[4..8].copy_from_slice(&(count as u32).to_le_bytes());
            for (index, (key, state, _)) in snapshot.pages.iter().take(count).enumerate() {
                let offset = 32 + index * 32;
                for (axis, value) in key.iter().enumerate() {
                    page_bytes[offset + axis * 4..offset + axis * 4 + 4]
                        .copy_from_slice(&value.to_le_bytes());
                }
                page_bytes[offset + 16..offset + 20].copy_from_slice(&state.code().to_le_bytes());
            }
        }
        // Two shadow strata: the two strongest shadow-casting lights. Every
        // other light keeps the observed ray.
        // Slot 3 carries the sky field when the seed publishes one; the light
        // budget yields it rather than growing a second lattice.
        let light_budget = if scene.options.occupancy.is_some() {
            scene.options.shadow_light_budget.min(3)
        } else {
            scene.options.shadow_light_budget
        };
        let shadow_selection = select_shadow_lights_budgeted(
            &active_lights,
            self.shadow_field_enabled,
            light_budget,
        );
        let frame_key = frame
            .map(|frame| frame.active.frame_epoch.min(u64::from(u32::MAX)) as u32)
            .unwrap_or(0);
        let dynamic = frame.and_then(|frame| frame.dynamic.as_ref());
        let dynamic_activity = dynamic.map(|section| section.activity).unwrap_or_default();
        self.dynamic_stability = dynamic
            .map(|section| section.stability)
            .unwrap_or(SectionStability::Stable);
        let dynamic_frame = dynamic.map(|section| section.frame).unwrap_or(frame_key);
        let dynamic_provenance = match dynamic.map(|section| section.provenance) {
            Some(DynamicProvenance::Predicted) => SectionProvenance::Predicted,
            Some(DynamicProvenance::Dynamic) => SectionProvenance::Dynamic,
            None => SectionProvenance::Inferred,
        };
        let mut capsule_min = [f32::INFINITY; 3];
        let mut capsule_max = [f32::NEG_INFINITY; 3];
        for capsule in active_capsules {
            for point in [capsule.a, capsule.b] {
                for axis in 0..3 {
                    capsule_min[axis] = capsule_min[axis].min(point[axis] - capsule.radius);
                    capsule_max[axis] = capsule_max[axis].max(point[axis] + capsule.radius);
                }
            }
        }
        if !capsule_min[0].is_finite() {
            capsule_min = scene.room_min;
            capsule_max = scene.room_max;
        }
        let static_activity = SectionActivity::default();
        let template = |kind, normal, min, max, provenance| SectionTemplate {
            kind,
            flags: normal,
            material: u32::MAX,
            provenance,
            min,
            max,
            motion: [0.0; 4],
        };
        let mut sections = SectionTable::default();
        if scene.observed.is_some() {
            sections.push(
                template(
                    SectionKind::Mesh,
                    SECTION_NORMAL_WELDED,
                    scene.room_min,
                    scene.room_max,
                    SectionProvenance::Observed,
                ),
                0,
                1,
                frame_key,
                static_activity,
            );
        }
        if self.active_capsule_count > 0 {
            sections.push(
                template(
                    SectionKind::Implicit,
                    SECTION_NORMAL_GRADIENT | SECTION_PRIMITIVE_CAPSULE,
                    capsule_min,
                    capsule_max,
                    dynamic_provenance,
                ),
                0,
                self.active_capsule_count as u32,
                dynamic_frame,
                dynamic_activity,
            );
        }
        // An authored sphere is an implicit section, not a second registry.
        // Transmissive spheres stay the material/glass projection inside the
        // same traversal, so the primitive includes them and the shader skips
        // them for the opaque boundary.
        if !scene.spheres.is_empty() {
            let mut sphere_min = [f32::INFINITY; 3];
            let mut sphere_max = [f32::NEG_INFINITY; 3];
            for sphere in &scene.spheres {
                let wave = sphere
                    .surface
                    .as_ref()
                    .map(|surface| surface.amplitude.abs())
                    .unwrap_or(0.0);
                let reach = sphere.radius * (1.0 + wave);
                for axis in 0..3 {
                    sphere_min[axis] = sphere_min[axis].min(sphere.center[axis] - reach);
                    sphere_max[axis] = sphere_max[axis].max(sphere.center[axis] + reach);
                }
            }
            sections.push(
                template(
                    SectionKind::Implicit,
                    SECTION_NORMAL_GRADIENT | SECTION_PRIMITIVE_SPHERE,
                    sphere_min,
                    sphere_max,
                    SectionProvenance::Observed,
                ),
                0,
                scene.spheres.len() as u32,
                frame_key,
                static_activity,
            );
        }
        if let Some(terrain) = &scene.terrain {
            sections.push(
                template(
                    SectionKind::Terrain,
                    SECTION_NORMAL_DERIVATIVE,
                    terrain.far.min,
                    terrain.far.max,
                    SectionProvenance::Observed,
                ),
                0,
                1,
                frame_key,
                static_activity,
            );
        }
        // Each dynamic mesh piece is a section instance of the same mesh
        // template kind: its own triangle range, frame key, and bounds. This
        // is the group-1 record, not only a page root.
        if let Some(mesh) = frame.and_then(|frame| frame.dynamic_mesh.as_ref()) {
            let mut base = 0u32;
            for piece in &mesh.pieces {
                let count = piece.triangles.len() as u32;
                sections.push(
                    SectionTemplate {
                        kind: SectionKind::Mesh,
                        flags: SECTION_NORMAL_WELDED,
                        material: u32::MAX,
                        provenance: SectionProvenance::Inferred,
                        min: piece.bounds_min,
                        max: piece.bounds_max,
                        motion: [0.0; 4],
                    },
                    DYNAMIC_TRI_BASE as u32 + base,
                    count,
                    piece.generation as u32,
                    SectionActivity {
                        geometry: 1.0,
                        ..SectionActivity::default()
                    },
                );
                base = base.saturating_add(count);
            }
            // GPU-expanded cloth pieces: same template record, cumulative
            // range continuing after the CPU pieces (mirrors CPU pieces'
            // section-table semantics).
            if let Some(gpu) = frame.and_then(|frame| frame.gpu_cloth.as_ref()) {
                for (indices, bounds) in [
                    (&gpu.held_indices, gpu.held_bounds),
                    (&gpu.free_indices, gpu.free_bounds),
                ] {
                    let count = (indices.len() / 3) as u32;
                    if count == 0 {
                        continue;
                    }
                    sections.push(
                        SectionTemplate {
                            kind: SectionKind::Mesh,
                            flags: SECTION_NORMAL_WELDED,
                            material: u32::MAX,
                            provenance: SectionProvenance::Inferred,
                            min: bounds.0,
                            max: bounds.1,
                            motion: [0.0; 4],
                        },
                        DYNAMIC_TRI_BASE as u32 + base,
                        count,
                        gpu.generation as u32,
                        SectionActivity {
                            geometry: 1.0,
                            ..SectionActivity::default()
                        },
                    );
                    base = base.saturating_add(count);
                }
            }
        }
        self.section_templates = sections.templates.len();
        self.section_instances = sections.instances.len();
        self.section_dropped = sections.dropped;
        let mut shadow_ids = [0xFFFF_FFFFu32; 4];
        for (slot, light) in shadow_selection.iter().enumerate() {
            shadow_ids[slot] = light.unwrap_or(0xFFFF_FFFF);
        }
        let section_bytes = sections.encode(&shadow_ids, SHADOW_DIMS);
        queue.write_buffer(&self.extra_buffer, 0, &section_bytes);
        let mut shadow_bytes = [0u8; 80];
        write_vec4(
            &mut shadow_bytes[0..16],
            [scene.room_min[0], scene.room_min[1], scene.room_min[2], 0.0],
        );
        write_vec4(
            &mut shadow_bytes[16..32],
            [scene.room_max[0], scene.room_max[1], scene.room_max[2], 0.0],
        );
        self.shadow_lights = shadow_ids;
        if rheo_env::var_os("RHEO_DEBUG_LIGHTS").is_some() {
            eprintln!(
                "  shadow selection {:?} (enabled {} structural {})",
                shadow_selection, self.shadow_field_enabled, scene.options.structural_shadows
            );
        }
        for (slot, light) in shadow_selection.iter().enumerate() {
            self.shadow_positions[slot] = light
                .map(|index| active_lights[index as usize].position)
                .unwrap_or([0.0; 3]);
        }
        let light = shadow_selection[0]
            .map(|index| active_lights[index as usize].position)
            .unwrap_or([0.0; 3]);
        write_vec4(
            &mut shadow_bytes[32..48],
            [
                light[0],
                light[1],
                light[2],
                f32::from(shadow_selection[0].is_some()),
            ],
        );
        write_vec4(&mut shadow_bytes[48..64], [0.0; 4]);
        for (axis, value) in SHADOW_DIMS.iter().enumerate() {
            shadow_bytes[64 + axis * 4..64 + axis * 4 + 4].copy_from_slice(&value.to_le_bytes());
        }
        self.shadow_params_base = shadow_bytes;
        queue.write_buffer(&self.shadow_params, 0, &shadow_bytes);
        if let Some(occupancy) = &scene.options.occupancy {
            let mut digest = 1469598103934665603u64;
            for word in &occupancy.words {
                digest = (digest ^ u64::from(*word)).wrapping_mul(1099511628211);
            }
            if digest != self.sky_field_digest {
                self.sky_field_digest = digest;
                let slot_words = 4096usize;
                let mut slot = vec![0u32; slot_words];
                for (index, word) in occupancy.words.iter().take(slot_words).enumerate() {
                    slot[index] = *word;
                }
                queue.write_buffer(&self.shadow_visibility, 3 * 4096 * 4, bytemuck::cast_slice(&slot));
            }
        }
        // The visibility field depends on exactly what the kernel reads: the
        // implicit sections, the capsules that pass its radius/emission
        // filter, and every selected light's identity and position. Mesh
        // sections and thin arrows cannot dirty it.
        let cell = (scene.room_max[0] - scene.room_min[0]) / (SHADOW_DIMS[0].max(1) as f32);
        let caster_min_radius = cell * 1.5;
        let mut shadow_hash = 1469598103934665603u64;
        for value in [
            scene.room_min[0],
            scene.room_min[1],
            scene.room_min[2],
            scene.room_max[0],
            scene.room_max[1],
            scene.room_max[2],
        ] {
            hash_f32(&mut shadow_hash, value);
        }
        for dim in SHADOW_DIMS {
            hash_mix(&mut shadow_hash, u64::from(dim));
        }
        for template in &sections.templates {
            if template.kind as u32 != 1 {
                continue;
            }
            hash_mix(&mut shadow_hash, template.kind as u32 as u64);
            hash_mix(&mut shadow_hash, u64::from(template.flags));
        }
        for instance in &sections.instances {
            let implicit = sections
                .templates
                .get(instance.template as usize)
                .map(|template| template.kind as u32 == 1)
                .unwrap_or(false);
            if !implicit {
                continue;
            }
            hash_mix(&mut shadow_hash, u64::from(instance.template));
            hash_mix(&mut shadow_hash, u64::from(instance.base));
            hash_mix(&mut shadow_hash, u64::from(instance.count));
        }
        for capsule in active_capsules {
            // The kernel skips emissive and sub-cell capsules; a moving thin
            // arrow is not a field occluder.
            if capsule.material.emission > 0.0 || capsule.radius < caster_min_radius {
                continue;
            }
            for point in [capsule.a, capsule.b] {
                for axis in 0..3 {
                    hash_f32(&mut shadow_hash, point[axis]);
                }
            }
            hash_f32(&mut shadow_hash, capsule.radius);
        }
        for slot in 0..4 {
            hash_mix(&mut shadow_hash, u64::from(shadow_ids[slot]));
            for axis in 0..3 {
                hash_f32(&mut shadow_hash, self.shadow_positions[slot][axis]);
            }
        }
        self.shadow_hash = shadow_hash;
        let up_t3c = std::time::Instant::now();
        queue.write_buffer(&self.page_table, 0, &page_bytes);
        if let Some(observed) = &scene.observed
            && !self.observed_overflow
            && !self.observed_bvh_invalid
        {
            let geometry_unchanged = observed.geometry_generation != 0
                && observed.geometry_generation == self.observed_geometry_generation;
            self.observed_generation = observed.generation;
            self.observed_geometry_generation = observed.geometry_generation;
            self.observed_stale = false;
            if observed.triangles.len() > MAX_OBSERVED_TRIS
                || observed.nodes.len() > MAX_OBSERVED_NODES
                || observed.lightmaps.len() > MAX_OBSERVED_LIGHTMAPS
            {
                return Err("observed geometry exceeds the renderer caps".into());
            }
            if !geometry_unchanged && !observed.triangles.is_empty() {
                queue.write_buffer(
                    &self.observed_tris,
                    0,
                    bytemuck::cast_slice(observed.triangles.as_slice()),
                );
                self.observed_leaf_triangles = observed.triangles.len();
                self.observed_triangles =
                    observed.triangles.len() + self.architecture_triangles;
            } else if geometry_unchanged {
                self.observed_leaf_triangles = observed.triangles.len();
                self.observed_triangles =
                    observed.triangles.len() + self.architecture_triangles;
            }
            if !geometry_unchanged && !observed.nodes.is_empty() {
                queue.write_buffer(
                    &self.observed_nodes,
                    0,
                    bytemuck::cast_slice(observed.nodes.as_slice()),
                );
                self.observed_leaf_nodes = observed.nodes.len();
                self.observed_nodes_len =
                    self.observed_leaf_nodes + self.architecture_nodes;
            } else if geometry_unchanged {
                self.observed_leaf_nodes = observed.nodes.len();
                self.observed_nodes_len =
                    self.observed_leaf_nodes + self.architecture_nodes;
            }
            // The lightmap atlas is static observed data: a page's lightmap
            // does not change when residency does. Hash it and upload only on
            // change; a moving camera then costs no atlas traffic.
            let mut lightmap_hash = 1469598103934665603u64;
            for page in observed.lightmaps.iter() {
                if page.len() != OBSERVED_LIGHTMAP_DIMS * OBSERVED_LIGHTMAP_DIMS * 4 {
                    return Err("observed lightmap page has the wrong size".into());
                }
                for value in page.iter().step_by(16) {
                    hash_mix(&mut lightmap_hash, u64::from(*value));
                }
            }
            hash_mix(&mut lightmap_hash, observed.lightmaps.len() as u64);
            if lightmap_hash != self.observed_lightmap_hash {
                for (layer, page) in observed.lightmaps.iter().enumerate() {
                    queue.write_texture(
                        wgpu::TexelCopyTextureInfo {
                            texture: &self.observed_lightmaps,
                            mip_level: 0,
                            origin: wgpu::Origin3d {
                                x: 0,
                                y: 0,
                                z: layer as u32,
                            },
                            aspect: wgpu::TextureAspect::All,
                        },
                        page,
                        wgpu::TexelCopyBufferLayout {
                            offset: 0,
                            bytes_per_row: Some(OBSERVED_LIGHTMAP_DIMS as u32 * 4),
                            rows_per_image: Some(OBSERVED_LIGHTMAP_DIMS as u32),
                        },
                        wgpu::Extent3d {
                            width: OBSERVED_LIGHTMAP_DIMS as u32,
                            height: OBSERVED_LIGHTMAP_DIMS as u32,
                            depth_or_array_layers: 1,
                        },
                    );
                }
                self.observed_lightmap_hash = lightmap_hash;
            }
            self.observed_lightmap_count = observed.lightmaps.len();
            self.assign_texture_tiles(queue, observed);
            let synthetic = frame
                .filter(|frame| frame.materials_active)
                .map(|frame| frame.materials.as_slice())
                .unwrap_or(observed.synthetic.as_slice());
            if synthetic.len() != self.material_pool_len {
                self.material_pool = MaterialPool::new(256);
                self.material_pool_len = synthetic.len();
            }
            // Used synthetic indices from the active page ranges: the pool is
            // an active set, not "the first 256 records". The scan depends
            // only on the geometry/page relation; cache it per key.
            let mut used_key = 1469598103934665603u64;
            hash_mix(&mut used_key, observed.geometry_generation);
            hash_mix(&mut used_key, observed.triangles.len() as u64);
            hash_mix(&mut used_key, observed.page_tri_base.len() as u64);
            for value in &observed.page_tri_base {
                hash_mix(&mut used_key, u64::from(*value));
            }
            for value in &observed.page_tri_count {
                hash_mix(&mut used_key, u64::from(*value));
            }
            if let Some(mesh) = frame.and_then(|frame| frame.dynamic_mesh.as_ref()) {
                hash_mix(&mut used_key, mesh.generation);
                hash_mix(&mut used_key, mesh.pieces.len() as u64);
                hash_mix(
                    &mut used_key,
                    mesh.pieces
                        .iter()
                        .map(|piece| piece.triangles.len() as u64)
                        .sum::<u64>(),
                );
            }
            if let Some(gpu) = frame.and_then(|frame| frame.gpu_cloth.as_ref()) {
                hash_mix(&mut used_key, gpu.generation);
                hash_mix(&mut used_key, gpu.material_index as u64);
                hash_mix(&mut used_key, gpu.held_indices.len() as u64);
                hash_mix(&mut used_key, gpu.free_indices.len() as u64);
            }
            if let Some(fr) = frame.and_then(|frame| frame.gpu_fracture.as_ref()) {
                hash_mix(&mut used_key, fr.generation);
                hash_mix(&mut used_key, fr.shards.len() as u64);
                hash_mix(&mut used_key, fr.laws.len() as u64);
            }
            let used = if let Some((key, cached)) = self.used_material_cache.as_ref()
                && *key == used_key
            {
                cached.clone()
            } else {
            let mut used = std::collections::BTreeSet::new();
            let ranges: Vec<(usize, usize)> = if observed.page_tri_base.is_empty() {
                vec![(0, observed.triangles.len())]
            } else {
                observed
                    .page_tri_base
                    .iter()
                    .zip(observed.page_tri_count.iter())
                    .map(|(base, count)| {
                        let start = *base as usize;
                        (
                            start,
                            (start + *count as usize).min(observed.triangles.len()),
                        )
                    })
                    .collect()
            };
            for (start, end) in ranges {
                for triangle in &observed.triangles[start..end] {
                    let encoded = triangle.normal[3];
                    if encoded <= -2.0 {
                        used.insert((-encoded - 2.0) as u32);
                    } else if encoded >= 0.0
                        && self
                            .material_tile_base
                            .get(encoded as usize)
                            .is_some_and(|&tile| tile != 0xFFFF_FFFF)
                    {
                        used.insert(encoded as u32);
                    }
                }
            }
            // Dynamic section materials are part of the same active set: the
            // cloth, its debris, and the wood are dynamic-range pages, not
            // static page ranges, so the page scan above does not see them.
            if let Some(mesh) = frame.and_then(|frame| frame.dynamic_mesh.as_ref()) {
                for piece in &mesh.pieces {
                    for triangle in &piece.triangles {
                        let encoded = triangle.normal[3];
                        if encoded <= -2.0 {
                            used.insert((-encoded - 2.0) as u32);
                        }
                    }
                }
            }
            // GPU-expanded cloth has no CPU triangles to scan: its material
            // is used by construction. (It previously stayed resident only
            // because the CPU rim pieces carried the same index.)
            if let Some(gpu) = frame.and_then(|frame| frame.gpu_cloth.as_ref()) {
                if !gpu.held_indices.is_empty() || !gpu.free_indices.is_empty() {
                    used.insert(gpu.material_index as u32);
                }
            }
            // Closed-form GPU fracture shards carry their synthetic material
            // index in the shard template; keep every referenced material
            // resident so plain/glass/metal shard slots never evict.
            if let Some(fr) = frame.and_then(|frame| frame.gpu_fracture.as_ref()) {
                for shard in &fr.shards {
                    let encoded = shard.params[0];
                    if encoded <= -2.0 {
                        used.insert((-encoded - 2.0) as u32);
                    }
                }
            }
            self.used_material_cache = Some((used_key, used.clone()));
            used
            };
            self.material_pool.assign(&used);
            let mut material_bytes = [0u8; MATERIAL_SLOTS * MATERIAL_SLOT_BYTES];
            let mut has_secondary = false;
            for (slot, logical) in self.material_pool.slots.iter().enumerate() {
                if *logical < 0 {
                    continue;
                }
                if let Some(material) = synthetic.get(*logical as usize) {
                    if material.transmission > 0.0 || material.metallic > 0.0 {
                        has_secondary = true;
                    }
                    if rheo_env::var("RHEO_BOUND_DEBUG").is_ok() && material.evidence_gain < 0.999 {
                        eprintln!(
                            "upload: logical {} -> slot {} gain {:.3}",
                            logical, slot, material.evidence_gain
                        );
                    }
                    let record = material_record_bytes(material);
                    let base = slot * MATERIAL_SLOT_BYTES;
                    material_bytes[base..base + MATERIAL_SLOT_BYTES].copy_from_slice(&record);
                    let mut form = compile_material_surface_form(slot, material)
                        .unwrap_or_else(|_| SurfaceFormGpu::default());
                    // A material carrying an authored/observed atlas tile
                    // publishes its own evidence page; preserve Observed
                    // provenance so `hit_is_observed_support` samples it
                    // instead of flattening the panel to base albedo.
                    if self
                        .material_tile_base
                        .get(*logical as usize)
                        .is_some_and(|&tile| tile != 0xFFFF_FFFF)
                    {
                        form.seed[1] = origin_form_code(
                            rheo_dzog::provenance::Origin::Observed,
                        );
                        form.seed[2] = u32::from(
                            rheo_dzog::provenance::ProducerRelation::ObservedEvidence.code(),
                        );
                    }
                    let _ = self.surface_form_table.set_synth(slot, form);
                }
            }
            self.has_secondary_materials = has_secondary;
            queue.write_buffer(&self.synthetic_materials, 0, &material_bytes);
            self.upload_surface_forms(queue);
            self.materials_dropped = self.material_pool.absent;
            self.materials_resident = self.material_pool.resident.len();
            self.materials_evicted = self.material_pool.evicted;
            // One material map carries residency and appearance: slot in the
            // high 16 bits, atlas tile in the low 16.
            let map_len = MAX_MATERIAL_INDICES;
            let mut packed = vec![0xFFFF_FFFFu32; map_len];
            for (logical, entry) in packed.iter_mut().enumerate() {
                let tile = self
                    .material_tile_base
                    .get(logical)
                    .copied()
                    .unwrap_or(0xFFFF_FFFF);
                let slot = self
                    .material_pool
                    .slot_of(logical as u32)
                    .map(|slot| slot as u32)
                    .unwrap_or(0xFFFF);
                *entry = (slot << 16) | (tile & 0xFFFF);
            }
            if packed != self.material_tile_map {
                queue.write_buffer(&self.material_tiles, 0, bytemuck::cast_slice(&packed));
                self.material_tile_map = packed;
            }
            // Storage layout: count/base (16 B), roots (256 B), tri_base (256 B).
            // The dynamic mesh is one more root over the fixed top range.
            let mut roots = observed.page_roots.clone();
            let mut bases = observed.page_tri_base.clone();
            for root in &self.dynamic_mesh_roots {
                roots.push(*root);
                bases.push(DYNAMIC_TRI_BASE as u32);
            }
            for root in &self.dynamic_fracture_roots {
                roots.push(*root);
                bases.push(DYNAMIC_TRI_BASE as u32);
            }
            let mut page_bytes = [0u8; 528];
            let page_count = roots.len().min(64);
            page_bytes[0..4].copy_from_slice(&(page_count as u32).to_le_bytes());
            page_bytes[4..8].copy_from_slice(&(u32::from(observed.base_page)).to_le_bytes());
            for index in 0..page_count {
                let root = 16 + index * 4;
                let base = 272 + index * 4;
                page_bytes[root..root + 4].copy_from_slice(&roots[index].to_le_bytes());
                page_bytes[base..base + 4].copy_from_slice(&bases[index].to_le_bytes());
            }
            queue.write_buffer(&self.observed_page_roots, 0, &page_bytes);
        } else if self.observed_triangles > 0 {
            // Missing or oversized target: keep the last observed upload and
            // label it stale. It is a fallback tier, never an error or a black
            // frame.
            self.observed_stale = true;
        } else if !self.dynamic_mesh_roots.is_empty() || !self.dynamic_fracture_roots.is_empty() {
            let dynamic_roots: Vec<u32> = self
                .dynamic_mesh_roots
                .iter()
                .chain(self.dynamic_fracture_roots.iter())
                .copied()
                .collect();
            let mut page_bytes = [0u8; 528];
            let count = dynamic_roots.len().min(64);
            page_bytes[0..4].copy_from_slice(&(count as u32).to_le_bytes());
            for index in 0..count {
                let root = 16 + index * 4;
                let base = 272 + index * 4;
                page_bytes[root..root + 4]
                    .copy_from_slice(&dynamic_roots[index].to_le_bytes());
                page_bytes[base..base + 4]
                    .copy_from_slice(&(DYNAMIC_TRI_BASE as u32).to_le_bytes());
            }
            queue.write_buffer(&self.observed_page_roots, 0, &page_bytes);
        } else {
            self.observed_stale = false;
            queue.write_buffer(&self.observed_page_roots, 0, &[0u8; 528]);
        }
        // The caustic section: one RGB chart per connected water surface, with
        // the frame's caustic lights baked in. Rebuild only when either the
        // chart set or the light section changes.
        let observed_charts = scene
            .observed
            .as_ref()
            .map(|observed| observed.caustic.as_ref())
            .cloned()
            .unwrap_or_default();
        let caustic_lights: Vec<RoomLight> = scene
            .lights
            .iter()
            .filter(|light| light.caustics)
            .copied()
            .collect();
        let mut caustic_hash = 1469598103934665603u64;
        caustic_hash ^= observed_charts.len() as u64;
        for chart in &observed_charts {
            for axis in 0..3 {
                caustic_hash ^= chart.min[axis].to_bits() as u64;
                caustic_hash = caustic_hash.wrapping_mul(1099511628211);
                caustic_hash ^= chart.max[axis].to_bits() as u64;
                caustic_hash = caustic_hash.wrapping_mul(1099511628211);
            }
            caustic_hash ^= chart.sun_color[0].to_bits() as u64;
            caustic_hash = caustic_hash.wrapping_mul(1099511628211);
            caustic_hash ^= chart.phase.to_bits() as u64;
            caustic_hash = caustic_hash.wrapping_mul(1099511628211);
            caustic_hash ^= chart.wave_frequency.to_bits() as u64;
            caustic_hash = caustic_hash.wrapping_mul(1099511628211);
            caustic_hash ^= u64::from(chart.form_focus);
            caustic_hash ^= u64::from(chart.normal_form);
        }
        for light in &caustic_lights {
            for value in light
                .position
                .iter()
                .chain(light.color.iter())
                .chain([light.intensity, light.radius].iter())
            {
                caustic_hash ^= value.to_bits() as u64;
                caustic_hash = caustic_hash.wrapping_mul(1099511628211);
            }
        }
        if caustic_hash != self.caustic_hash {
            self.caustic_hash = caustic_hash;
            let same_charts = self.caustic_charts.len() == observed_charts.len()
                && !self.caustic_charts.is_empty()
                && self.caustic_charts.iter().zip(&observed_charts).all(|(a, b)| {
                    a.min == b.min
                        && a.max == b.max
                        && a.boundary == b.boundary
                        && a.sun_color == b.sun_color
                        && a.form_focus == b.form_focus
                        && a.normal_form == b.normal_form
                        && a.plane_y == b.plane_y
                        && a.receiver_y == b.receiver_y
                        && a.phase == b.phase
                        && a.wave_amplitude == b.wave_amplitude
                        && a.wave_frequency == b.wave_frequency
                });
            if !same_charts {
                self.caustic_charts = observed_charts;
            }
            for chart in &mut self.caustic_charts {
                chart.set_lights(caustic_lights.clone());
            }
            // The chart texture and params change only with the chart section;
            // a static frame uploads neither.
            let dims = crate::caustic::CAUSTIC_DIMS;
            let layers = crate::caustic::MAX_CAUSTIC_CHARTS;
            let mut radiance = vec![half::f16::ZERO; dims[0] * dims[1] * 4 * layers];
            let mut caustic_bytes = [0u8; 96 * crate::caustic::MAX_CAUSTIC_CHARTS];
            for (layer, chart) in self.caustic_charts.iter().take(layers).enumerate() {
                let base_layer = layer * dims[0] * dims[1] * 4;
                for (index, value) in chart.caustic.iter().enumerate() {
                    let base = base_layer + index * 4;
                    radiance[base] = half::f16::from_f32(value[0]);
                    radiance[base + 1] = half::f16::from_f32(value[1]);
                    radiance[base + 2] = half::f16::from_f32(value[2]);
                    radiance[base + 3] = half::f16::from_f32(1.0);
                }
                let base = layer * 96;
                write_vec4(
                    &mut caustic_bytes[base..base + 16],
                    [chart.min[0], chart.min[1], chart.min[2], 1.0],
                );
                write_vec4(
                    &mut caustic_bytes[base + 16..base + 32],
                    [chart.max[0], chart.max[1], chart.max[2], 0.0],
                );
                write_vec4(
                    &mut caustic_bytes[base + 32..base + 48],
                    [
                        chart.plane_y,
                        chart.material.ior,
                        chart.emitter_radius,
                        chart.wave_amplitude,
                    ],
                );
                // Radiance is baked. Layer 0's `sun.w` carries the chart count so
                // a frame with no water skips the loop instead of testing eight
                // disabled charts per shaded pixel.
                let count = if layer == 0 {
                    self.caustic_charts.len().min(layers) as f32
                } else {
                    0.0
                };
                write_vec4(
                    &mut caustic_bytes[base + 48..base + 64],
                    [0.0, 0.0, 0.0, count],
                );
                write_vec4(
                    &mut caustic_bytes[base + 64..base + 80],
                    [
                        chart.material.absorption[0],
                        chart.material.absorption[1],
                        chart.material.absorption[2],
                        chart.receiver_y,
                    ],
                );
                write_vec4(
                    &mut caustic_bytes[base + 80..base + 96],
                    [
                        if chart.form_focus { 1.0 } else { 0.0 },
                        chart.wave_frequency,
                        chart.phase,
                        if chart.normal_form { 1.0 } else { 0.0 },
                    ],
                );
            }
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.caustic_tex,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                bytemuck::cast_slice(&radiance.iter().map(|v| v.to_bits()).collect::<Vec<u16>>()),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(dims[0] as u32 * 8),
                    rows_per_image: Some(dims[1] as u32),
                },
                wgpu::Extent3d {
                    width: dims[0] as u32,
                    height: dims[1] as u32,
                    depth_or_array_layers: layers as u32,
                },
            );
            queue.write_buffer(&self.caustic_params, 0, &caustic_bytes);
        }
        if upload_timing {
            use std::sync::atomic::{AtomicU64, Ordering};
            static UPLOAD_CALLS: AtomicU64 = AtomicU64::new(0);
            if UPLOAD_CALLS.fetch_add(1, Ordering::Relaxed) % 60 == 0 {
                let ms = |a: std::time::Instant, b: std::time::Instant| {
                    b.duration_since(a).as_secs_f64() * 1000.0
                };
                let up_t4 = std::time::Instant::now();
                eprintln!(
                    "upload span: dynamic {:.2} ms, select+keys {:.2} ms, gi-solve+support {:.2} ms, support-tex {:.2} ms, buffers+pages {:.2} ms, rest {:.2} ms (chart_gi_valid {})",
                    ms(up_t0, up_t1),
                    ms(up_t1, up_t2),
                    ms(up_t2, up_t3),
                    ms(up_t3, up_t3b),
                    ms(up_t3b, up_t3c),
                    ms(up_t3c, up_t4),
                    self.chart_gi_valid
                );
            }
        }
        Ok(())
    }

    /// Diagnostic E1 path: use the base/visibility fragment entry, which
    /// traces the observed section and shades the base appearance without the
    /// field resolve. The product path remains `fs`.
    pub fn set_base_only(&mut self, base_only: bool) {
        self.base_only = base_only;
    }

    /// Diagnostic E1 path: trace the observed primary only. It isolates the
    /// visibility cost from base shading, glass, and shadows.
    pub fn set_trace_only(&mut self, trace_only: bool) {
        self.trace_only = trace_only;
    }

    /// Arm the measured depth field as the primary visibility surface. The
    /// renderer's density composite yields to it; the fused mesh/field stays
    /// the fallback where no view's depth crosses the ray.
    pub fn set_observed_depth(&mut self, enabled: bool) {
        self.observed_depth = enabled;
    }

    /// Use the G-buffer raster + deferred `shade_hit` path. The product path
    /// stays merged until the deferred image and p95 are verified.
    ///
    /// Turning deferred off selects the merged pipeline, which only a
    /// diagnostic/full renderer builds; refusing here beats panicking at
    /// draw time on a product renderer that never built it.
    pub fn set_deferred(&mut self, deferred: bool) -> Result<(), String> {
        if !deferred
            && self.pipeline.is_none()
            && !(self.base_only && self.base_pipeline.is_some())
            && !(self.trace_only && self.trace_pipeline.is_some())
        {
            return Err(
                "merged pipeline not built by this renderer (construct a diagnostic/full renderer)"
                    .into(),
            );
        }
        self.deferred = deferred;
        Ok(())
    }

    /// Upload the v2 Field–Region Complex as three read-only storage buffers.
    /// The deferred resolve consumption is the next step; this is the renderer's
    /// owning handle and residency accounting.
    /// Project the one complex into the coarse GI support. This is one of the
    /// complex's lawful projections; it does not enable the direct DDA.
    fn project_holon_support(&mut self, queue: &wgpu::Queue) -> Result<(), String> {
        self.holons.support_projected = false;
        if self.base_support.is_empty() {
            return Ok(());
        }
        let Some(pack) = self.holons.pack.clone() else {
            return Ok(());
        };
        let mut support = self.base_support.clone();
        let mut aperture = self.base_aperture.clone();
        if aperture.len() != support.len() {
            aperture = support
                .iter()
                .map(|value| if *value == 0 { 0.0 } else { 1.0 })
                .collect();
        }
        let mut aperture_sub = self.base_aperture_sub.clone();
        let sub_cells = self.gi_dims[0] * self.gi_dims[1] * self.gi_dims[2]
            * APERTURE_SUB * APERTURE_SUB * APERTURE_SUB;
        if aperture_sub.len() != sub_cells {
            aperture_sub = expand_aperture_sub(&support, &aperture, self.gi_dims, APERTURE_SUB);
        }
        let (min, max) = self.base_room;
        self.holon_support_cells = pack.project_support_sub(
            self.gi_dims,
            min,
            max,
            APERTURE_SUB,
            &mut support,
            &mut aperture,
            &mut aperture_sub,
        )?;
        self.upload_gi_support(queue, &support, &aperture, &aperture_sub);
        Ok(())
    }

    /// Hide the observed leaf carrier for a frame (the unfolded inferred
    /// Holon world is the carrier once the walker leaves the captured view).
    pub fn set_observed_hidden(&mut self, hidden: bool) {
        self.observed_hidden = hidden;
    }

    /// Set the observed-leaf visibility and publish the flag immediately so a
    /// second render within the same frame (the transition reference pass)
    /// sees it without another scene update.
    pub fn set_observed_hidden_now(&mut self, queue: &wgpu::Queue, hidden: bool) {
        self.observed_hidden = hidden;
        queue.write_buffer(
            &self.holons.params,
            44,
            &u32::from(hidden).to_le_bytes(),
        );
    }

    /// Publish the seed metric frame (floor/ceiling/width/bay phase) used by
    /// analytic contact AO and lighting on exact architecture surfaces.
    /// Publish the fitted flux gain applied to architecture luminaire records.
    /// Select the architecture surface material family from the seed's
    /// dominant observed material form: `true` = stone/timber smooth floor
    /// and plain ceiling; `false` = panel/industrial tiled floor and coffers.
    pub fn set_architecture_surface_family(&mut self, queue: &wgpu::Queue, stone_family: bool) {
        queue.write_buffer(
            &self.holons.params,
            108,
            &(if stone_family { 1.0f32 } else { 0.0f32 }).to_le_bytes(),
        );
    }

    pub fn set_architecture_light_gain(&mut self, gain: f32) {
        self.architecture_light_gain = if gain.is_finite() { gain.max(0.0) } else { 1.0 };
    }

    /// Publish the fitted one-bounce diffuse fill gain.
    pub fn set_architecture_bounce_gain(&mut self, gain: f32) {
        self.architecture_bounce_gain = if gain.is_finite() { gain.max(0.0) } else { 1.0 };
    }

    /// Publish the displayed sky backdrop gain for the exact architecture.
    pub fn set_architecture_sky_visual_gain(&mut self, gain: f32) {
        self.architecture_sky_visual_gain = if gain.is_finite() { gain.max(0.0) } else { 1.0 };
    }

    /// Publish the seed-measured aerial-haze closure: start, extinction,
    /// maximum scatter, gain.
    pub fn set_architecture_haze(&mut self, haze: [f32; 4]) {
        let fallback = [1.8, 0.070, 0.62, 0.42];
        let mut out = [0.0; 4];
        for index in 0..4 {
            out[index] = if haze[index].is_finite() && haze[index] >= 0.0 {
                haze[index]
            } else {
                fallback[index]
            };
        }
        self.architecture_haze = out;
    }

    /// Publish the seed-derived luminaire/trim closure: lamp white mix,
    /// lamp radiance, crown trim level, crown neutral tint mix.
    /// Replace the open-sky aperture lights derived from ceilingless plan
    /// nodes and merge them into the same active architecture light set.
    pub fn set_architecture_sky_lights(&mut self, lights: Vec<RoomLight>) {
        self.architecture_lights.retain(|l| {
            l.room != 4096 + 8
                || l.outer_cos != ARCH_SKY_OUTER_COS
                || l.inner_cos != ARCH_SKY_INNER_COS
        });
        self.architecture_sky_lights = lights;
        self.architecture_lights
            .extend(self.architecture_sky_lights.iter().copied());
        self.architecture_lights
            .sort_by(|a, b| b.intensity.total_cmp(&a.intensity));
    }

    /// Publish up to 16 core pre-space region p-sets for the primary shader's
    /// gated radiance transport path. An empty slice disables the path.
    pub fn set_core_pre_space_regions(
        &mut self,
        queue: &wgpu::Queue,
        regions: &[CorePreSpaceRegion],
        luma_mean: f32,
        region_contrast: f32,
    ) {
        let mut bytes = [0u8; 784];
        let count = regions.len().min(16);
        bytes[0..4].copy_from_slice(&(count as f32).to_le_bytes());
        bytes[4..8].copy_from_slice(&(if count > 0 { 1.0f32 } else { 0.0f32 }).to_le_bytes());
        bytes[8..12].copy_from_slice(&luma_mean.max(0.0).to_le_bytes());
        bytes[12..16].copy_from_slice(&region_contrast.max(0.0).to_le_bytes());
        for (index, region) in regions.iter().take(16).enumerate() {
            let min_base = 16 + index * 16;
            write_vec4(
                &mut bytes[min_base..min_base + 16],
                [
                    region.min[0],
                    region.min[1],
                    region.min[2],
                    region.radiance,
                ],
            );
            let max_base = 16 + 256 + index * 16;
            write_vec4(
                &mut bytes[max_base..max_base + 16],
                [
                    region.max[0],
                    region.max[1],
                    region.max[2],
                    region.visibility,
                ],
            );
            let vals_base = 16 + 512 + index * 16;
            write_vec4(
                &mut bytes[vals_base..vals_base + 16],
                [
                    region.material_luma,
                    region.saturation,
                    region.contact_support,
                    if region.observed { 1.0 } else { 0.0 },
                ],
            );
        }
        queue.write_buffer(&self.holons.params, 176, &bytes);
    }

    pub fn set_architecture_material(&mut self, material: [f32; 4]) {
        let fallback = [0.12, 0.88, 1.0, 0.38];
        let mut out = [0.0; 4];
        for index in 0..4 {
            out[index] = if material[index].is_finite() && material[index] >= 0.0 {
                material[index]
            } else {
                fallback[index]
            };
        }
        self.architecture_material = out;
    }

    /// Publish the seed-derived emitter lobe gains used when architecture
    /// triangles are clustered into lights.
    pub fn set_architecture_emitter_calibration(
        &mut self,
        emissive_gain: f32,
        ceiling_spot_gain: f32,
        screen_spill_gain: f32,
        wall_lamp_gain: f32,
    ) {
        let clean = |value: f32, fallback: f32| {
            if value.is_finite() && value >= 0.0 { value } else { fallback }
        };
        let defaults = RenderCalibration::default();
        self.render_calibration.emissive_gain =
            clean(emissive_gain, defaults.emissive_gain);
        self.render_calibration.ceiling_spot_gain =
            clean(ceiling_spot_gain, defaults.ceiling_spot_gain);
        self.render_calibration.screen_spill_gain =
            clean(screen_spill_gain, defaults.screen_spill_gain);
        self.render_calibration.wall_lamp_gain =
            clean(wall_lamp_gain, defaults.wall_lamp_gain);
    }

    /// Publish the seed-derived display/GI calibration block (arch7/arch8).
    pub fn set_render_calibration(
        &mut self,
        queue: &wgpu::Queue,
        calibration: RenderCalibration,
    ) {
        let d = RenderCalibration::default();
        let clean = |value: f32, fallback: f32| {
            if value.is_finite() && value >= 0.0 { value } else { fallback }
        };
        let c = RenderCalibration {
            emissive_gain: clean(calibration.emissive_gain, d.emissive_gain),
            ceiling_spot_gain: clean(calibration.ceiling_spot_gain, d.ceiling_spot_gain),
            screen_spill_gain: clean(calibration.screen_spill_gain, d.screen_spill_gain),
            wall_lamp_gain: clean(calibration.wall_lamp_gain, d.wall_lamp_gain),
            observed_detail_gain: clean(
                calibration.observed_detail_gain,
                d.observed_detail_gain,
            ),
            gi_display_gain: clean(calibration.gi_display_gain, d.gi_display_gain),
            dust_gain: clean(calibration.dust_gain, d.dust_gain),
            relief_gain: clean(calibration.relief_gain, d.relief_gain),
            ao_blend: clean(calibration.ao_blend, d.ao_blend),
            direct_gain: clean(calibration.direct_gain, d.direct_gain),
        };
        self.render_calibration = c;
        queue.write_buffer(
            &self.holons.params,
            144,
            bytemuck::cast_slice(&[
                c.gi_display_gain,
                c.dust_gain,
                c.relief_gain,
                c.ao_blend,
            ]),
        );
        queue.write_buffer(
            &self.holons.params,
            160,
            bytemuck::cast_slice(&[
                c.direct_gain,
                c.observed_detail_gain,
                0.0f32,
                0.0f32,
            ]),
        );
    }

    pub fn set_architecture_metrics(&mut self, queue: &wgpu::Queue, metrics: [f32; 8]) {
        self.architecture_center_u = metrics[4];
        self.architecture_floor_y = metrics[0];
        self.architecture_ceil_y = metrics[1];
        for (index, value) in metrics.iter().enumerate() {
            queue.write_buffer(
                &self.holons.params,
                64 + index as u64 * 4,
                &value.to_le_bytes(),
            );
        }
    }

    /// Publish the progression axis (world x/z) for floor-tile alignment.
    pub fn set_architecture_axis(&mut self, queue: &wgpu::Queue, axis: [f32; 2]) {
        self.architecture_axis = axis;
        queue.write_buffer(&self.holons.params, 52, &axis[0].to_bits().to_le_bytes());
        queue.write_buffer(&self.holons.params, 56, &axis[1].to_bits().to_le_bytes());
    }

/// Build a deterministic median-split BVH for exact architecture triangles.
/// Returns triangles reordered to leaf order, nodes appended to the tail of
/// `observed_nodes` at `node_base`, and the absolute root node index. Leaf
/// `first` values are local to the ordered architecture triangle array.
fn build_architecture_bvh(
    triangles: &[ObservedTriangle],
    node_base: u32,
) -> (Vec<ObservedTriangle>, Vec<ObservedNode>, u32) {
    fn bounds(tri: &ObservedTriangle) -> ([f32; 3], [f32; 3]) {
        let mut lo = [f32::INFINITY; 3];
        let mut hi = [f32::NEG_INFINITY; 3];
        for p in [tri.p0, tri.p1, tri.p2] {
            for axis in 0..3 {
                lo[axis] = lo[axis].min(p[axis]);
                hi[axis] = hi[axis].max(p[axis]);
            }
        }
        (lo, hi)
    }
    fn build(
        order: &mut [usize],
        triangles: &[ObservedTriangle],
        nodes: &mut Vec<ObservedNode>,
        node_base: u32,
        depth: u32,
    ) -> u32 {
        let slot = nodes.len() as u32;
        nodes.push(ObservedNode::default());
        let mut lo = [f32::INFINITY; 3];
        let mut hi = [f32::NEG_INFINITY; 3];
        let mut clo = [f32::INFINITY; 3];
        let mut chi = [f32::NEG_INFINITY; 3];
        for &index in order.iter() {
            let (a, b) = bounds(&triangles[index]);
            for axis in 0..3 {
                lo[axis] = lo[axis].min(a[axis]);
                hi[axis] = hi[axis].max(b[axis]);
                let c = 0.5 * (a[axis] + b[axis]);
                clo[axis] = clo[axis].min(c);
                chi[axis] = chi[axis].max(c);
            }
        }
        nodes[slot as usize].min = [lo[0], lo[1], lo[2], 0.0];
        nodes[slot as usize].max = [hi[0], hi[1], hi[2], 0.0];
        if order.len() <= 8 || depth >= 24 {
            nodes[slot as usize].count = order.len() as u32;
            return node_base + slot;
        }
        let axis = (0..3)
            .max_by(|&a, &b| (chi[a] - clo[a]).total_cmp(&(chi[b] - clo[b])))
            .unwrap_or(0);
        let centroid = |index: usize| -> f32 {
            let (a, b) = bounds(&triangles[index]);
            0.5 * (a[axis] + b[axis])
        };
        order.sort_by(|&a, &b| {
            centroid(a)
                .total_cmp(&centroid(b))
                .then_with(|| a.cmp(&b))
        });
        let mid = order.len() / 2;
        let (left_order, right_order) = order.split_at_mut(mid);
        let left = build(left_order, triangles, nodes, node_base, depth + 1);
        let right = build(right_order, triangles, nodes, node_base, depth + 1);
        nodes[slot as usize].first = left;
        nodes[slot as usize].right = right;
        nodes[slot as usize].count = 0;
        node_base + slot
    }
    fn patch(nodes: &mut [ObservedNode], root: u32, node_base: u32, offset: &mut u32) {
        let index = (root - node_base) as usize;
        if nodes[index].count > 0 {
            nodes[index].first = *offset;
            *offset += nodes[index].count;
            return;
        }
        let (left, right) = (nodes[index].first, nodes[index].right);
        patch(nodes, left, node_base, offset);
        patch(nodes, right, node_base, offset);
    }
    if triangles.is_empty() {
        return (Vec::new(), Vec::new(), 0);
    }
    let mut order: Vec<usize> = (0..triangles.len()).collect();
    let mut nodes = Vec::new();
    let root = build(&mut order, triangles, &mut nodes, node_base, 0);
    let ordered: Vec<ObservedTriangle> = order
        .iter()
        .map(|&index| triangles[index].clone())
        .collect();
    let mut offset = 0u32;
    patch(&mut nodes, root, node_base, &mut offset);
    (ordered, nodes, root)
}

    /// Upload the exact continuous architecture triangles as the inferred
    /// tail of the observed carrier buffer. They use the same 176-byte layout
    /// and hardware raster visibility path; role material handles and the
    /// page sentinel keep them on inferred provenance (never observed pages).
    pub fn set_architecture_triangles(
        &mut self,
        queue: &wgpu::Queue,
        triangles: &[ObservedTriangle],
    ) {
        self.set_architecture_triangles_with_field_tiles(queue, triangles, &[]);
    }

    /// Upload direct CPU `rheo_dzog::SurfaceForm` rows for observed surfaces,
    /// objects and actors into the observed/synthetic carrier bank (slots
    /// `0..256`). Rows are validated through `compile_surface_form`; measured
    /// reflectance/roughness/form/scale/atlas/mip/sample-before-form/owner data
    /// pass through, and inferred rows never carry radiance or observed pages.
    pub fn set_observed_surface_forms(
        &mut self,
        queue: &wgpu::Queue,
        forms: &[rheo_dzog::surface_form::SurfaceForm],
    ) -> Result<Vec<u32>, String> {
        let rows = self.surface_form_table.set_observed_forms(forms)?;
        self.upload_surface_forms(queue);
        Ok(rows)
    }

    /// Same upload, with the optional per-triangle field atlas tile for
    /// observed architecture carriers (`SURFACE_ATLAS_NONE` = no field tile).
    /// Inferred carriers never receive a field tile regardless of the input.
    /// This compatibility path compiles through the same protocol join law as
    /// the direct `SurfaceForm` upload; an invalid carrier is refused atomically.
    pub fn set_architecture_triangles_with_field_tiles(
        &mut self,
        queue: &wgpu::Queue,
        triangles: &[ObservedTriangle],
        field_tiles: &[u32],
    ) {
        if let Err(error) =
            self.try_set_architecture_triangles_with_field_tiles(queue, triangles, field_tiles)
        {
            eprintln!("architecture carriers refused: {error}");
        }
    }

    /// Fallible form of [`Self::set_architecture_triangles_with_field_tiles`].
    /// The legacy/direct path cannot bypass the unified carrier join law or the
    /// GPU registry row update; any invalid carrier rejects before mutation.
    pub fn try_set_architecture_triangles_with_field_tiles(
        &mut self,
        queue: &wgpu::Queue,
        triangles: &[ObservedTriangle],
        field_tiles: &[u32],
    ) -> Result<usize, String> {
        let closure = self.architecture_material;
        let field_enabled = self.field_texture_enabled;
        let (prepared, _) =
            prepare_legacy_architecture_carriers(triangles, field_tiles, closure, field_enabled)?;
        let records: Vec<SurfaceCarrierRecord> =
            prepared.iter().map(|carrier| carrier.record.clone()).collect();
        let enabled = self
            .surface_carrier_table
            .enabled(SurfaceCarrier::ExactArchitectureObject);
        let carrier_row = carrier_row_from_records(
            SurfaceCarrier::ExactArchitectureObject,
            &records,
            enabled,
        )?;
        self.surface_form_table.reset_arch();
        let mut gpu_triangles = Vec::with_capacity(prepared.len());
        for carrier in prepared {
            let had_role = carrier.triangle.normal[3] <= -4100.0;
            let row = self
                .surface_form_table
                .intern_arch_compiled(carrier.gpu)
                .unwrap_or(SURFACE_FORM_ARCH_BASE as u32);
            let mut gpu = carrier.triangle;
            gpu.normal[3] = -(4100.0 + row as f32);
            if had_role {
                // The compiled form albedo is the carrier colour; the emission
                // scalar stays in albedo.w.
                gpu.albedo[0] = carrier.gpu.albedo[0];
                gpu.albedo[1] = carrier.gpu.albedo[1];
                gpu.albedo[2] = carrier.gpu.albedo[2];
            }
            gpu_triangles.push(gpu);
        }
        let uploaded = gpu_triangles.len();
        if let Some(row) = carrier_row {
            self.surface_carrier_table.set_row(row)?;
        }
        self.upload_architecture_prepared(queue, triangles, gpu_triangles);
        self.upload_surface_carriers(queue);
        Ok(uploaded)
    }

    /// Upload exact architecture/object carrier triangles from direct CPU
    /// `rheo_dzog::SurfaceForm` rows. Each carrier names its row index into
    /// `forms`, its provenance, and an optional observed field atlas tile. Rows
    /// are validated through `compile_surface_form` directly; no architecture
    /// role or descriptor prior is re-derived. The unified provenance join
    /// rejects an inferred carrier claiming an observed form/page. All inputs
    /// are validated before table or GPU mutation (atomic refusal). Returns the
    /// number of carrier triangles uploaded.
    pub fn set_architecture_triangles_with_surface_forms(
        &mut self,
        queue: &wgpu::Queue,
        forms: &[rheo_dzog::surface_form::SurfaceForm],
        carriers: &[SurfaceFormCarrierTriangle],
    ) -> Result<usize, String> {
        let (prepared, _) = prepare_surface_form_carriers(forms, carriers)?;
        let records: Vec<SurfaceCarrierRecord> =
            prepared.iter().map(|carrier| carrier.record.clone()).collect();
        let enabled = self
            .surface_carrier_table
            .enabled(SurfaceCarrier::ExactArchitectureObject);
        let carrier_row = carrier_row_from_records(
            SurfaceCarrier::ExactArchitectureObject,
            &records,
            enabled,
        )?;
        self.surface_form_table.reset_arch();
        let (light_triangles, gpu_triangles) = encode_architecture_carrier_triangles(
            &mut self.surface_form_table,
            prepared,
        )?;
        let uploaded = gpu_triangles.len();
        if let Some(row) = carrier_row {
            self.surface_carrier_table.set_row(row)?;
        }
        self.upload_architecture_prepared(queue, &light_triangles, gpu_triangles);
        self.upload_surface_carriers(queue);
        Ok(uploaded)
    }

    /// Shared architecture upload after the carrier triangle has been pointed
    /// at its compiled form row. `light_triangles` supplies emissive geometry
    /// records; `gpu_triangles` are uploaded and indexed by the exact-arch BVH.
    fn upload_architecture_prepared(
        &mut self,
        queue: &wgpu::Queue,
        light_triangles: &[ObservedTriangle],
        gpu_triangles: Vec<ObservedTriangle>,
    ) {
        // Exact architecture is emitted in both windings; every emissive
        // luminaire quad appears twice. Cluster emissive area (half-counted
        // for the duplicate winding) into one physical source per luminaire
        // record, so Holon emission is a real light in the same transport.
        use std::collections::HashMap;
        #[derive(Clone, Copy)]
        struct Sample {
            center: [f32; 3],
            normal: [f32; 3],
            role: u32,
            area: f32,
            emission: f32,
            color: [f32; 3],
        }
        let mut samples: Vec<Sample> = Vec::new();
        for tri in light_triangles {
            let emission = tri.albedo[3];
            if emission <= 0.0 {
                continue;
            }
            let e1 = [
                tri.p1[0] - tri.p0[0],
                tri.p1[1] - tri.p0[1],
                tri.p1[2] - tri.p0[2],
            ];
            let e2 = [
                tri.p2[0] - tri.p0[0],
                tri.p2[1] - tri.p0[1],
                tri.p2[2] - tri.p0[2],
            ];
            let cross = [
                e1[1] * e2[2] - e1[2] * e2[1],
                e1[2] * e2[0] - e1[0] * e2[2],
                e1[0] * e2[1] - e1[1] * e2[0],
            ];
            // Exact architecture is emitted in both windings; half-count the
            // duplicate so emitted area equals the geometric surface once.
            let area = 0.5
                * (cross[0] * cross[0] + cross[1] * cross[1] + cross[2] * cross[2]).sqrt()
                * 0.5;
            if area <= 1.0e-9 {
                continue;
            }
            let role = architecture_triangle_role(tri);
            samples.push(Sample {
                center: [
                    (tri.p0[0] + tri.p1[0] + tri.p2[0]) / 3.0,
                    (tri.p0[1] + tri.p1[1] + tri.p2[1]) / 3.0,
                    (tri.p0[2] + tri.p1[2] + tri.p2[2]) / 3.0,
                ],
                normal: [tri.normal[0], tri.normal[1], tri.normal[2]],
                role,
                area,
                emission,
                color: [tri.albedo[0], tri.albedo[1], tri.albedo[2]],
            });
        }
        // Single-linkage clusters within one fixture: the two triangle
        // centroids of one quad are <=~0.5 m apart, while separate fixtures
        // are metres apart. One fixture becomes one physical source.
        fn find(parent: &mut [usize], mut index: usize) -> usize {
            while parent[index] != index {
                parent[index] = parent[parent[index]];
                index = parent[index];
            }
            index
        }
        let cell = 0.25f32;
        let key_of = |c: [f32; 3]| -> [i32; 3] {
            [
                (c[0] / cell).floor() as i32,
                (c[1] / cell).floor() as i32,
                (c[2] / cell).floor() as i32,
            ]
        };
        let mut parent: Vec<usize> = (0..samples.len()).collect();
        let mut grid: HashMap<[i32; 3], Vec<usize>> = HashMap::new();
        for index in 0..samples.len() {
            let center = samples[index].center;
            let key = key_of(center);
            for dx in -1..=1 {
                for dy in -1..=1 {
                    for dz in -1..=1 {
                        if let Some(neighbors) = grid.get(&[key[0] + dx, key[1] + dy, key[2] + dz]) {
                            for &other in neighbors {
                                let oc = samples[other].center;
                                let d2 = (center[0] - oc[0]).powi(2)
                                    + (center[1] - oc[1]).powi(2)
                                    + (center[2] - oc[2]).powi(2);
                                if d2 <= 0.60 * 0.60 {
                                    let a = find(&mut parent, index);
                                    let b = find(&mut parent, other);
                                    if a != b {
                                        parent[a] = b;
                                    }
                                }
                            }
                        }
                    }
                }
            }
            grid.entry(key).or_default().push(index);
        }
        #[derive(Default)]
        struct Acc {
            area: f32,
            center: [f64; 3],
            normal: [f64; 3],
            color: [f64; 3],
            emission: f32,
            role: u32,
            weight: f64,
        }
        let mut groups: HashMap<usize, Acc> = HashMap::new();
        for (index, sample) in samples.iter().enumerate() {
            let root = find(&mut parent, index);
            let entry = groups.entry(root).or_default();
            let w = f64::from(sample.area);
            entry.area += sample.area;
            entry.emission = entry.emission.max(sample.emission);
            entry.role = entry.role.max(sample.role);
            entry.weight += w;
            for axis in 0..3 {
                entry.center[axis] += f64::from(sample.center[axis]) * w;
                entry.normal[axis] += f64::from(sample.normal[axis]) * w;
                entry.color[axis] += f64::from(sample.color[axis]) * w;
            }
        }
        let suppress_screen_spill = rheo_env::var_os("RHEO_NO_SCREEN_SPILL").is_some();
        let screen_spill_override: Option<f32> = rheo_env::var("RHEO_ARCH_SCREEN_SPILL_GAIN")
            .ok()
            .and_then(|value| value.parse::<f32>().ok())
            .filter(|value: &f32| value.is_finite() && *value >= 0.0);
        let source_gain: f32 = rheo_env::var("RHEO_ARCH_LIGHT_GAIN")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
            .filter(|v| v.is_finite())
            .unwrap_or(self.architecture_light_gain);
        let mut lights: Vec<RoomLight> = groups
            .into_values()
            .filter_map(|entry| {
                let power = entry.area * entry.emission;
                if power < EMISSIVE_LIGHT_FLOOR || entry.weight <= 0.0 {
                    return None;
                }
                let inv = 1.0 / entry.weight;
                let mut px = (entry.center[0] * inv) as f32;
                let mut py = (entry.center[1] * inv) as f32;
                let mut pz = (entry.center[2] * inv) as f32;
                let normal_sum = [
                    (entry.normal[0] * inv) as f32,
                    (entry.normal[1] * inv) as f32,
                    (entry.normal[2] * inv) as f32,
                ];
                let normal_len = (normal_sum[0] * normal_sum[0]
                    + normal_sum[1] * normal_sum[1]
                    + normal_sum[2] * normal_sum[2])
                    .sqrt();
                let normal = if normal_len > 1.0e-5 {
                    [
                        normal_sum[0] / normal_len,
                        normal_sum[1] / normal_len,
                        normal_sum[2] / normal_len,
                    ]
                } else {
                    [0.0; 3]
                };
                // Emitters are coplanar with their fixture. Move the source a
                // short distance off the surface along its own normal into the
                // room so it lights the front hemisphere rather than the wall
                // plane it sits in.
                if normal_len > 1.0e-5 {
                    px += normal[0] * 0.14;
                    py += normal[1] * 0.14;
                    pz += normal[2] * 0.14;
                } else {
                    let ax = self.architecture_axis[0];
                    let az = self.architecture_axis[1];
                    if ax * ax + az * az > 0.5 {
                        let ux = az;
                        let uz = -ax;
                        let u = px * ux + pz * uz - self.architecture_center_u;
                        let inward = if u >= 0.0 { -1.0 } else { 1.0 };
                        px += inward * ux * 0.22;
                        pz += inward * uz * 0.22;
                    }
                }
                let height = (self.architecture_ceil_y - self.architecture_floor_y).max(0.5);
                // A ceiling spot is a downward-facing luminaire above the
                // fixture band, independent of the seed-frame maximum height:
                // multi-height chambers hang pendants below the tallest frame
                // ceiling and were misclassified as narrow wall lamps.
                let ceiling_lamp = self.architecture_ceil_y > self.architecture_floor_y + 0.2
                    && py > self.architecture_floor_y + 0.25 * height
                    && (normal_len <= 1.0e-5 || normal[1] < -0.5);
                // Horizontal wall emitters are classified by measured emitting
                // area, not by a semantic role: compact fixtures hold a narrow
                // wall-lamp lobe; large panels spill like a display panel.
                let horizontal_emitter = !ceiling_lamp && normal_len > 1.0e-5;
                let area_t = ((entry.area - 0.20) / 0.30).clamp(0.0, 1.0);
                let panel_weight = area_t * area_t * (3.0 - 2.0 * area_t);
                if horizontal_emitter && suppress_screen_spill && panel_weight >= 0.5 {
                    return None;
                }
                let (direction, outer_cos, inner_cos, spot_gain) = if ceiling_lamp {
                    (
                        [0.0, -1.0, 0.0],
                        ARCH_CEILING_OUTER_COS,
                        ARCH_CEILING_INNER_COS,
                        self.render_calibration.ceiling_spot_gain,
                    )
                } else if horizontal_emitter {
                    let wall_outer = ARCH_WALL_LAMP_OUTER_COS;
                    let screen_outer = ARCH_SCREEN_OUTER_COS;
                    let wall_inner = ARCH_WALL_LAMP_INNER_COS;
                    let screen_inner = ARCH_SCREEN_INNER_COS;
                    let wall_gain = self.render_calibration.wall_lamp_gain;
                    let screen_gain = screen_spill_override
                        .unwrap_or(self.render_calibration.screen_spill_gain);
                    (
                        normal,
                        wall_outer + (screen_outer - wall_outer) * panel_weight,
                        wall_inner + (screen_inner - wall_inner) * panel_weight,
                        wall_gain + (screen_gain - wall_gain) * panel_weight,
                    )
                } else {
                    ([0.0, 0.0, 0.0], -1.0, -1.0, 1.0)
                };
                Some(RoomLight {
                    position: [px, py, pz],
                    color: [
                        (entry.color[0] * inv) as f32,
                        (entry.color[1] * inv) as f32,
                        (entry.color[2] * inv) as f32,
                    ],
                    intensity: power
                        * self.render_calibration.emissive_gain
                        * source_gain
                        * spot_gain,
                    radius: (entry.area / std::f32::consts::PI).sqrt().max(1.0e-4),
                    direction,
                    outer_cos,
                    inner_cos,
                    // Architecture luminaires are real emitters in the active
                    // set: they must participate in the structural shadow
                    // stratum so ceiling light is blocked by walls/doorways
                    // and does not read as flat ambient fill.
                    shadows: true,
                    caustics: false,
                    // Architecture source sentinel + explicit closure role;
                    // the shader uses it to route shadowed ceiling spots
                    // through the exact arch BVH instead of the capsule-only
                    // coarse shadow field.
                    room: 4096 + entry.role,
                })
            })
            .collect();
        lights.extend(self.architecture_sky_lights.iter().copied());
        lights.sort_by(|a, b| b.intensity.total_cmp(&a.intensity));
        queue.write_buffer(
            &self.holons.params,
            96,
            &self.architecture_bounce_gain.to_le_bytes(),
        );
        queue.write_buffer(
            &self.holons.params,
            100,
            &self.architecture_sky_visual_gain.to_le_bytes(),
        );
        queue.write_buffer(
            &self.holons.params,
            112,
            bytemuck::cast_slice(&self.architecture_haze),
        );
        queue.write_buffer(
            &self.holons.params,
            128,
            bytemuck::cast_slice(&self.architecture_material),
        );
        if rheo_env::var_os("RHEO_DEBUG_LIGHTS").is_some() {
            eprintln!("architecture lights: {} from {} tris", lights.len(), light_triangles.len());
            if let Some(l) = lights.first() { eprintln!("  first: pos {:?} int {} col {:?}", l.position, l.intensity, l.color); }
        }
        self.architecture_lights = lights;
        self.upload_surface_forms(queue);
        let (ordered, arch_nodes, arch_root) =
            Self::build_architecture_bvh(&gpu_triangles, self.observed_leaf_nodes as u32);
        let size = std::mem::size_of::<ObservedTriangle>() as u64;
        let offset = self.observed_leaf_triangles as u64 * size;
        if !ordered.is_empty() {
            queue.write_buffer(
                &self.observed_tris,
                offset,
                bytemuck::cast_slice(&ordered),
            );
        }
        if !arch_nodes.is_empty() {
            queue.write_buffer(
                &self.observed_nodes,
                (self.observed_leaf_nodes * std::mem::size_of::<ObservedNode>()) as u64,
                bytemuck::cast_slice(&arch_nodes),
            );
        }
        self.architecture_triangles = ordered.len();
        self.architecture_nodes = arch_nodes.len();
        self.architecture_root = if arch_nodes.is_empty() { 0 } else { arch_root };
        self.architecture_generation = self.architecture_generation.wrapping_add(1);
        self.observed_triangles = self.observed_leaf_triangles + self.architecture_triangles;
        self.observed_nodes_len = self.observed_leaf_nodes + self.architecture_nodes;
        queue.write_buffer(
            &self.holons.params,
            48,
            &u32::from(!light_triangles.is_empty()).to_le_bytes(),
        );
        queue.write_buffer(
            &self.holons.params,
            52,
            &self.architecture_axis[0].to_bits().to_le_bytes(),
        );
        queue.write_buffer(
            &self.holons.params,
            56,
            &self.architecture_axis[1].to_bits().to_le_bytes(),
        );

    }

    pub fn upload_holons(
        &mut self,
        queue: &wgpu::Queue,
        pack: &rheo_dzog::holon::HolonPack,
    ) -> Result<(u32, u32), String> {
        self.holons.upload(queue, pack)?;
        // The coarse GI support is a projection of the same complex. Applying
        // it here means the next submitted frame already reads the cut; there
        // is no separate support/shadow/aperture sync.
        self.project_holon_support(queue)?;
        Ok(self.holons.counts())
    }

    /// Publish the tables for the plane-wedge contact AO but leave the direct
    /// DDA count at 0. The observed BVH remains the direct authority.
    pub fn upload_holons_ao_only(
        &mut self,
        queue: &wgpu::Queue,
        pack: &rheo_dzog::holon::HolonPack,
        gi_visibility: bool,
    ) -> Result<(u32, u32), String> {
        self.holons.upload(queue, pack)?;
        // The params' w is the direct DDA region count; the AO and the GI
        // visibility read the index/planes and do not require it.
        queue.write_buffer(&self.holons.params, 28, &0u32.to_le_bytes());
        queue.write_buffer(
            &self.holons.params,
            32,
            &u32::from(gi_visibility).to_le_bytes(),
        );
        self.project_holon_support(queue)?;
        Ok((0, self.holons.plane_count))
    }

    /// Publish only the support projection of the complex. The observed-BVH
    /// reference then reads the same coarse support as the holon stratum while
    /// its direct shadow remains the observed leaf authority (DDA count 0).
    pub fn upload_holons_support_only(
        &mut self,
        queue: &wgpu::Queue,
        pack: &rheo_dzog::holon::HolonPack,
    ) -> Result<(), String> {
        self.holons.pack = Some(pack.clone());
        self.holons.generation = self.holons.generation.wrapping_add(1);
        self.project_holon_support(queue)
    }

    pub fn holon_counts(&self) -> (u32, u32) {
        self.holons.counts()
    }

    pub fn holon_bytes(&self) -> u64 {
        self.holons.bytes()
    }

    /// Coarse GI support cells written by the last holon projection.
    pub fn holon_support_cells(&self) -> usize {
        self.holon_support_cells
    }

    pub fn holon_generation(&self) -> u64 {
        self.holons.generation
    }

    pub fn set_debug_gbuffer(&mut self, debug: bool) {
        self.debug_gbuffer = debug;
    }

    /// Render the architecture shadow-mask evidence view: the primary
    /// carrier is white where the strongest active ceiling key reaches the
    /// exact arch surface and black where a column/portal/partition occludes
    /// it. Background stays blue; non-architecture hits are excluded.
    pub fn set_shadow_mask(&mut self, debug: bool) {
        self.shadow_mask_debug = debug;
    }

    fn ensure_gbuffer(
        &mut self,
        device: &wgpu::Device,
        width: u32,
        height: u32,
    ) -> Result<(), String> {
        if self.gbuffer_size == (width, height) && self.gbuffer_bind.is_some() {
            return Ok(());
        }
        let depth = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog room gbuffer depth"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let depth_view = depth.create_view(&wgpu::TextureViewDescriptor::default());
        let visibility = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog room visibility ids"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            // One triangle id per pixel, not a 64-byte packed cell.
            format: wgpu::TextureFormat::R32Uint,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = visibility.create_view(&wgpu::TextureViewDescriptor::default());
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("dzog room gbuffer bind"),
            layout: &self.gbuffer_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            }],
        });
        self.gbuffer_views = vec![view];
        self.gbuffer_depth_view = Some(depth_view);
        self.gbuffer_depth = Some(depth);
        self.gbuffer_visibility = Some(visibility);
        self.gbuffer_bind = Some(bind);
        self.gbuffer_size = (width, height);
        Ok(())
    }

    pub fn raster_probe(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        width: u32,
        height: u32,
    ) -> Result<f64, String> {
        let color = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog room raster probe color"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let depth = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dzog room raster probe depth"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let color_view = color.create_view(&wgpu::TextureViewDescriptor::default());
        let depth_view = depth.create_view(&wgpu::TextureViewDescriptor::default());
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog room raster probe readback"),
            size: 256,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut samples = Vec::with_capacity(30);
        for _ in 0..30 {
            let started = std::time::Instant::now();
            let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("dzog room raster probe"),
            });
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("dzog room raster probe pass"),
                    multiview_mask: None,
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &color_view,
                        resolve_target: None,
                        depth_slice: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &depth_view,
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Clear(1.0),
                            store: wgpu::StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                pass.set_pipeline(
                    self.raster_pipeline
                        .as_ref()
                        .expect("raster pipeline not built by this renderer"),
                );
                pass.set_bind_group(0, &self.bind_group, &[]);
                pass.set_bind_group(1, &self.extra_bind, &[]);
                pass.draw(0..(self.observed_triangles as u32 * 3), 0..1);
            }
            encoder.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo {
                    texture: &color,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyBufferInfo {
                    buffer: &readback,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(256),
                        rows_per_image: Some(1),
                    },
                },
                wgpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
            );
            queue.submit(Some(encoder.finish()));
            let slice = readback.slice(..4);
            slice.map_async(wgpu::MapMode::Read, |_| {});
            device
                .poll(wgpu::PollType::wait_indefinitely())
                .map_err(|error| format!("raster probe poll: {error}"))?;
            {
                let _ = slice
                    .get_mapped_range()
                    .map_err(|error| format!("raster probe map: {error}"))?;
            }
            readback.unmap();
            samples.push(started.elapsed().as_secs_f64() * 1000.0);
        }
        samples.sort_by(f64::total_cmp);
        Ok(samples[((samples.len() - 1) as f64 * 0.95).round() as usize])
    }

    /// Place world presented billboards at their supports through the shared
    /// presentation transport. Every billboard carries alpha, composition,
    /// provenance and a `SurfaceForm`; validation and atlas upload are atomic,
    /// so a rejected batch leaves the previous billboards intact.
    fn apply_presented_billboards(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        billboards: &[PresentationRecord],
    ) -> Result<(), String> {
        if billboards.len() > MAX_PRESENTED_BILLBOARDS {
            return Err(format!(
                "presented billboard count {} exceeds {MAX_PRESENTED_BILLBOARDS}",
                billboards.len()
            ));
        }
        for (index, billboard) in billboards.iter().enumerate() {
            billboard
                .validate()
                .map_err(|error| format!("presented billboard {index}: {error}"))?;
        }
        if rheo_env::var("DZOG_BILLBOARD_DEBUG").is_ok() {
            eprintln!("billboards: {} sprites", billboards.len());
            for billboard in billboards {
                let sprite = &billboard.sprite;
                eprintln!(
                    "  at {:?} w {:.3} h {:.3} px {}x{} rgba {} alpha {:.3}",
                    sprite.position,
                    sprite.width,
                    sprite.height,
                    sprite.width_px,
                    sprite.height_px,
                    sprite.rgba.len(),
                    billboard.alpha
                );
            }
        }
        if billboards.is_empty() {
            self.billboards.clear();
            self.billboard_bind = None;
            self.billboard_vertex_count = 0;
            return Ok(());
        }
        let items: Vec<(u32, u32, &[u8])> = billboards
            .iter()
            .map(|billboard| {
                (
                    billboard.sprite.width_px as u32,
                    billboard.sprite.height_px as u32,
                    billboard.sprite.rgba.as_slice(),
                )
            })
            .collect();
        let (view, aw, ah, offsets) =
            create_presentation_atlas(device, queue, "dzog billboard crops", &items)?;
        self.billboards = billboards.to_vec();
        self.billboard_bind = None;
        self.billboard_vertex_count = 0;
        let uniform = self.billboard_uniform.get_or_insert_with(|| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("dzog billboard camera"),
                size: 64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        let _ = uniform;
        let billboard_vertices = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog billboard vertices"),
            size: (billboards.len() * 6 * 24).max(24) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("dzog billboard sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        if self.billboard_layout.is_none() {
            let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("dzog billboard layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::VERTEX,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("dzog presentation shader"),
                source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Owned(
                    presentation_shader_source(),
                )),
            });
            let pipeline_layout =
                device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("dzog presentation pipeline layout"),
                    bind_group_layouts: &[Some(&layout)],
                    immediate_size: 0,
                });
            let make_pipeline = |label: &'static str, blend: wgpu::BlendState| {
                timed_render(
                    device,
                    &wgpu::RenderPipelineDescriptor {
                        label: Some(label),
                        layout: Some(&pipeline_layout),
                        vertex: wgpu::VertexState {
                            module: &module,
                            entry_point: Some("vs_presentation"),
                            compilation_options: Default::default(),
                            buffers: &[Some(wgpu::VertexBufferLayout {
                                array_stride: std::mem::size_of::<PresentationVertex>() as u64,
                                step_mode: wgpu::VertexStepMode::Vertex,
                                attributes: &[
                                    wgpu::VertexAttribute {
                                        format: wgpu::VertexFormat::Float32x4,
                                        offset: 0,
                                        shader_location: 0,
                                    },
                                    wgpu::VertexAttribute {
                                        format: wgpu::VertexFormat::Float32x2,
                                        offset: 16,
                                        shader_location: 1,
                                    },
                                    wgpu::VertexAttribute {
                                        format: wgpu::VertexFormat::Float32,
                                        offset: 24,
                                        shader_location: 2,
                                    },
                                    wgpu::VertexAttribute {
                                        format: wgpu::VertexFormat::Uint32,
                                        offset: 28,
                                        shader_location: 3,
                                    },
                                ],
                            })],
                        },
                        primitive: wgpu::PrimitiveState::default(),
                        depth_stencil: Some(wgpu::DepthStencilState {
                            format: wgpu::TextureFormat::Depth32Float,
                            depth_write_enabled: Some(false),
                            depth_compare: Some(wgpu::CompareFunction::Less),
                            stencil: wgpu::StencilState::default(),
                            bias: wgpu::DepthBiasState::default(),
                        }),
                        multisample: wgpu::MultisampleState::default(),
                        fragment: Some(wgpu::FragmentState {
                            module: &module,
                            entry_point: Some("fs_presentation"),
                            compilation_options: Default::default(),
                            targets: &[Some(wgpu::ColorTargetState {
                                format: self.format,
                                blend: Some(blend),
                                write_mask: wgpu::ColorWrites::ALL,
                            })],
                        }),
                        multiview_mask: None,
                        cache: Some(&self.pipeline_cache),
                    },
                )
            };
            self.billboard_pipelines = [
                Some(make_pipeline("dzog billboard opaque", wgpu::BlendState::REPLACE)),
                Some(make_pipeline("dzog billboard cutout", wgpu::BlendState::ALPHA_BLENDING)),
                Some(make_pipeline("dzog billboard blend", wgpu::BlendState::ALPHA_BLENDING)),
                Some(make_pipeline("dzog billboard additive", wgpu::BlendState::ADDITIVE)),
            ];
            self.billboard_layout = Some(layout);
        }
        let layout = self.billboard_layout.as_ref().expect("billboard layout");
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("dzog billboard bind"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self
                        .billboard_uniform
                        .as_ref()
                        .expect("billboard camera")
                        .as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let _ = offsets;
        self.billboard_bind = Some(bind);
        self.billboard_vertices = Some(billboard_vertices);
        self.billboard_vertex_count = (billboards.len() * 6) as u32;
        self.billboard_atlas = (aw, ah);
        Ok(())
    }

    /// Replace observer/UI screen layers through the shared presentation
    /// transport. Layers carry normalized rect, RGBA texture, alpha,
    /// composition, provenance and `SurfaceForm`; validation/upload are atomic.
    fn apply_screen_layers(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layers: &[PresentationRecord],
    ) -> Result<(), String> {
        if layers.len() > MAX_SCREEN_LAYERS {
            return Err(format!(
                "screen layer count {} exceeds {MAX_SCREEN_LAYERS}",
                layers.len()
            ));
        }
        for (index, layer) in layers.iter().enumerate() {
            layer
                .validate()
                .map_err(|error| format!("screen layer {index}: {error}"))?;
        }
        if layers.is_empty() {
            self.screen_layers.clear();
            self.screen_bind = None;
            self.screen_vertex_count = 0;
            return Ok(());
        }
        let items: Vec<(u32, u32, &[u8])> = layers
            .iter()
            .map(|layer| (layer.width, layer.height, layer.rgba.as_slice()))
            .collect();
        let (view, aw, ah, offsets) =
            create_presentation_atlas(device, queue, "dzog screen layers", &items)?;
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("dzog screen sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        if self.screen_layout.is_none() {
            let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("dzog presentation layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::VERTEX,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("dzog presentation shader"),
                source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Owned(
                    presentation_shader_source(),
                )),
            });
            let pipeline_layout =
                device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("dzog presentation pipeline layout"),
                    bind_group_layouts: &[Some(&layout)],
                    immediate_size: 0,
                });
            let mut pipelines: [Option<wgpu::RenderPipeline>; 4] = [None, None, None, None];
            let blends = [
                ("dzog screen opaque", wgpu::BlendState::REPLACE),
                ("dzog screen cutout", wgpu::BlendState::ALPHA_BLENDING),
                ("dzog screen blend", wgpu::BlendState::ALPHA_BLENDING),
                ("dzog screen additive", wgpu::BlendState::ADDITIVE),
            ];
            for (index, (label, blend)) in blends.into_iter().enumerate() {
                pipelines[index] = Some(timed_render(
                    device,
                    &wgpu::RenderPipelineDescriptor {
                        label: Some(label),
                        layout: Some(&pipeline_layout),
                        vertex: wgpu::VertexState {
                            module: &module,
                            entry_point: Some("vs_presentation"),
                            compilation_options: Default::default(),
                            buffers: &[Some(wgpu::VertexBufferLayout {
                                array_stride: std::mem::size_of::<PresentationVertex>() as u64,
                                step_mode: wgpu::VertexStepMode::Vertex,
                                attributes: &[
                                    wgpu::VertexAttribute {
                                        format: wgpu::VertexFormat::Float32x4,
                                        offset: 0,
                                        shader_location: 0,
                                    },
                                    wgpu::VertexAttribute {
                                        format: wgpu::VertexFormat::Float32x2,
                                        offset: 16,
                                        shader_location: 1,
                                    },
                                    wgpu::VertexAttribute {
                                        format: wgpu::VertexFormat::Float32,
                                        offset: 24,
                                        shader_location: 2,
                                    },
                                    wgpu::VertexAttribute {
                                        format: wgpu::VertexFormat::Uint32,
                                        offset: 28,
                                        shader_location: 3,
                                    },
                                ],
                            })],
                        },
                        primitive: wgpu::PrimitiveState::default(),
                        depth_stencil: None,
                        multisample: wgpu::MultisampleState::default(),
                        fragment: Some(wgpu::FragmentState {
                            module: &module,
                            entry_point: Some("fs_presentation"),
                            compilation_options: Default::default(),
                            targets: &[Some(wgpu::ColorTargetState {
                                format: self.format,
                                blend: Some(blend),
                                write_mask: wgpu::ColorWrites::ALL,
                            })],
                        }),
                        multiview_mask: None,
                        cache: Some(&self.pipeline_cache),
                    },
                ));
            }
            self.screen_pipelines = pipelines;
            self.screen_layout = Some(layout);
        }
        let uniform = self.screen_uniform.get_or_insert_with(|| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("dzog presentation screen camera"),
                size: 64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        let identity = [
            1.0f32, 0.0, 0.0, 0.0,
            0.0, 1.0, 0.0, 0.0,
            0.0, 0.0, 1.0, 0.0,
            0.0, 0.0, 0.0, 1.0,
        ];
        queue.write_buffer(uniform, 0, bytemuck::cast_slice(&identity));
        let mut vertices: Vec<PresentationVertex> = Vec::with_capacity(layers.len() * 6);
        for (layer, offset) in layers.iter().zip(offsets.iter()) {
            let x0 = layer.rect[0] * 2.0 - 1.0;
            let x1 = layer.rect[2] * 2.0 - 1.0;
            let y_top = 1.0 - layer.rect[1] * 2.0;
            let y_bottom = 1.0 - layer.rect[3] * 2.0;
            let u0 = 0.0f32;
            let u1 = layer.width as f32 / aw as f32;
            let v0 = *offset as f32 / ah as f32;
            let v1 = (*offset + layer.height as usize) as f32 / ah as f32;
            let alpha = layer.alpha;
            let mode = crate::presentation_transport::composition_code(layer.composition);
            for (x, y, u, v) in [
                (x0, y_top, u0, v0),
                (x1, y_top, u1, v0),
                (x1, y_bottom, u1, v1),
                (x0, y_top, u0, v0),
                (x1, y_bottom, u1, v1),
                (x0, y_bottom, u0, v1),
            ] {
                vertices.push(PresentationVertex {
                    position: [x, y, 0.0, 1.0],
                    uv: [u, v],
                    alpha,
                    mode,
                });
            }
        }
        let vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("dzog screen vertices"),
            size: (vertices.len() * std::mem::size_of::<PresentationVertex>()).max(32) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(&vertex_buffer, 0, bytemuck::cast_slice(&vertices));
        let layout = self.screen_layout.as_ref().expect("screen layout");
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("dzog screen bind"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self
                        .screen_uniform
                        .as_ref()
                        .expect("screen camera")
                        .as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        self.screen_layers = layers.to_vec();
        self.screen_bind = Some(bind);
        self.screen_vertices = Some(vertex_buffer);
        self.screen_vertex_count = (layers.len() * 6) as u32;
        self.screen_atlas = (aw, ah);
        Ok(())
    }

    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        view: &wgpu::TextureView,
        width: u32,
        height: u32,
        scene: &RoomScene,
    ) -> Result<RenderReport, String> {
        let active_lights = self.active_lights.clone();
        let camera = &scene.camera;
        let forward = camera.forward();
        let right = camera.right();
        let up = camera.up();
        let tan = (camera.fov_deg.to_radians() * 0.5).tan();
        let aspect = width as f32 / height as f32;
        let taa_enabled = scene.options.taa;
        let taa_key = taa_camera_key(scene, width, height) ^ self.static_key;
        if taa_enabled {
            if self.taa_key == taa_key {
                self.taa_run = self.taa_run.saturating_add(1);
            } else {
                self.taa_key = taa_key;
                self.taa_run = 0;
            }
        } else {
            self.taa_run = 0;
        }
        let taa_samples = scene.options.taa_samples.max(1);
        let jitter = if taa_enabled && self.taa_run > 0 {
            STILL_LATTICE[self.taa_run as usize % STILL_LATTICE.len()]
        } else {
            [0.0, 0.0]
        };
        let mut bytes = [0u8; CAMERA_BYTES];
        write_camera_vec4(&mut bytes, CameraField::PositionTime,
            [
                camera.position[0],
                camera.position[1],
                camera.position[2],
                jitter[0],
            ],
        );
        write_camera_vec4(&mut bytes, CameraField::ForwardTan,
            [forward[0], forward[1], forward[2], tan],
        );
        write_camera_vec4(&mut bytes, CameraField::RightAspect, [right[0], right[1], right[2], aspect]);
        write_camera_vec4(&mut bytes, CameraField::UpPad,
            [up[0], up[1], up[2], scene.options.exposure.max(1.0e-4)],
        );
        if rheo_env::var("DZOG_OPT_DEBUG").is_ok() {
            eprintln!("options: exposure {:.4} ambient {:?} bloom {}",
                scene.options.exposure, scene.options.ambient, scene.options.bloom);
        }
        write_camera_vec4(&mut bytes, CameraField::RoomMin,
            [
                scene.room_min[0],
                scene.room_min[1],
                scene.room_min[2],
                scene.panels.len() as f32,
            ],
        );
        write_camera_vec4(&mut bytes, CameraField::RoomMax,
            [
                scene.room_max[0],
                scene.room_max[1],
                scene.room_max[2],
                self.active_capsule_count as f32,
            ],
        );
        let max_chart_extinction = scene
            .field_charts
            .iter()
            .map(|chart| chart.medium_extinction)
            .fold(0.0f32, f32::max);
        write_camera_vec4(&mut bytes, CameraField::Resolution,
            [
                width as f32,
                height as f32,
                active_lights.len() as f32,
                max_chart_extinction,
            ],
        );
        write_camera_vec4(&mut bytes, CameraField::Misc,
            [
                GI_SCALE,
                self.optical_scale,
                if self.medium_active || scene.optics.is_some() {
                    1.0
                } else {
                    0.0
                },
                scene.spheres.len() as f32,
            ],
        );
        let (optics_min, optics_max, optics_dims) = if self.medium_active {
            self.medium_bounds
        } else {
            match &scene.optics {
                Some(optics) => (optics.min, optics.max, optics.dims),
                None => ([0.0; 3], [0.0; 3], [0; 3]),
            }
        };
        write_camera_vec4(&mut bytes, CameraField::OpticsMin,
            [optics_min[0], optics_min[1], optics_min[2], jitter[1]],
        );
        write_camera_vec4(&mut bytes, CameraField::OpticsMax,
            [optics_max[0], optics_max[1], optics_max[2], 0.0],
        );
        write_camera_vec4(&mut bytes, CameraField::OpticsDims,
            [
                optics_dims[0] as f32,
                optics_dims[1] as f32,
                optics_dims[2] as f32,
                if scene.options.baseboard { 1.0 } else { 0.0 },
            ],
        );
        write_camera_vec4(&mut bytes, CameraField::Options,
            [
                if scene.options.caustics { 1.0 } else { 0.0 },
                if scene.options.structural_shadows {
                    1.0
                } else {
                    0.0
                },
                if scene.options.metal_reflections {
                    1.0
                } else {
                    0.0
                },
                if scene.options.volumetric { 1.0 } else { 0.0 },
            ],
        );
        let page_depth = if scene.options.outdoor_page {
            OUTDOOR_PAGE_DEPTH
        } else {
            0.0
        };
        let page_max = [
            scene.room_max[0],
            scene.room_max[1],
            scene.room_max[2] + page_depth,
        ];
        // One medium: the base section is the global scatter; without a base,
        // the chart media are the medium's support. Presence, bounds and the
        // march step are read from those sections, never from a scene flag.
        // The one medium section's scatter wins; the scene is the
        // compatibility path for callers that do not publish a frame section.
        let scatter = self.medium_scatter.or(scene.scatter);
        let has_global = scatter.is_some();
        let (scatter_min, scatter_max, scatter_density, scatter_albedo) = match scatter {
            Some(scatter) => (
                scene.room_min,
                page_max,
                scatter.density,
                [scatter.albedo[0], scatter.albedo[1], scatter.albedo[2], 0.0],
            ),
            None => ([0.0; 3], [0.0; 3], 0.0, [0.0; 4]),
        };
        let mut medium_min = scatter_min;
        let mut medium_max = scatter_max;
        let mut medium_cell = 0.0f32;
        let mut has_medium = has_global;
        if has_global {
            for axis in 0..3 {
                let cell =
                    (scatter_max[axis] - scatter_min[axis]) / self.scatter_dims[axis].max(1) as f32;
                medium_cell = medium_cell.max(cell);
            }
        } else {
            let mut lo = [f32::INFINITY; 3];
            let mut hi = [f32::NEG_INFINITY; 3];
            let mut cell = 0.0f32;
            for chart in &scene.field_charts {
                if chart.medium_density <= 0.0 {
                    continue;
                }
                for axis in 0..3 {
                    lo[axis] = lo[axis].min(chart.min[axis]);
                    hi[axis] = hi[axis].max(chart.max[axis]);
                    cell = cell.max(
                        (chart.max[axis] - chart.min[axis]).abs() / FIELD_CHART_DIMS[axis] as f32,
                    );
                }
            }
            if lo[0].is_finite() {
                medium_min = lo;
                medium_max = hi;
                medium_cell = cell.max(1.0e-3);
                has_medium = true;
            }
        }
        let scatter_params = [
            scatter_density,
            SCATTER_SCALE,
            if has_global { 1.0 } else { 0.0 },
            if has_medium { 1.0 } else { 0.0 },
        ];
        write_camera_vec4(&mut bytes, CameraField::ScatterMin,
            [scatter_min[0], scatter_min[1], scatter_min[2], 0.0],
        );
        write_camera_vec4(&mut bytes, CameraField::ScatterMax,
            [scatter_max[0], scatter_max[1], scatter_max[2], 0.0],
        );
        write_camera_vec4(&mut bytes, CameraField::ScatterParams, scatter_params);
        write_camera_vec4(&mut bytes, CameraField::ScatterDims,
            [
                self.scatter_dims[0] as f32,
                self.scatter_dims[1] as f32,
                self.scatter_dims[2] as f32,
                0.0,
            ],
        );
        write_camera_vec4(&mut bytes, CameraField::ScatterAlbedo, scatter_albedo);
        write_camera_vec4(&mut bytes, CameraField::MediumMin,
            [medium_min[0], medium_min[1], medium_min[2], medium_cell],
        );
        write_camera_vec4(&mut bytes, CameraField::MediumMax,
            [
                medium_max[0],
                medium_max[1],
                medium_max[2],
                if has_medium { 1.0 } else { 0.0 },
            ],
        );
        // One field resolve reads every source in the one buffer; no
        // reduced per-pixel key-light subset exists.
        write_camera_vec4(&mut bytes, CameraField::LightSplit,
            [
                self.active_light_count as f32,
                self.active_light_count as f32,
                0.0,
                0.0,
            ],
        );
        write_camera_vec4(&mut bytes, CameraField::MomentParams,
            [
                if scene.options.gi_moment { 1.0 } else { 0.0 },
                0.0,
                if scene.options.relief_reflections {
                    1.0
                } else {
                    0.0
                },
                0.0,
            ],
        );
        write_camera_vec4(&mut bytes, CameraField::SkyParams,
            [
                if scene.options.sky_emitter { 1.0 } else { 0.0 },
                if scene.options.sky_debug { 1.0 } else { 0.0 },
                if scene.options.occupancy.is_some() { 1.0 } else { 0.0 },
                scene.options.occupancy.as_ref().map_or(0.0, |o| o.cell),
            ],
        );
        write_camera_vec4(&mut bytes, CameraField::Ambient,
            [
                scene.options.ambient[0],
                scene.options.ambient[1],
                scene.options.ambient[2],
                scene.options.grain,
            ],
        );
        write_camera_vec4(&mut bytes, CameraField::FieldTex,
            [
                if self.field_texture_enabled { 1.0 } else { 0.0 },
                1.0,
                self.field_thresholds[0],
                self.field_thresholds[1],
            ],
        );
        // V3 P5: the camera orientation motor, uploaded live. Blades in
        // Pga3 order (16 = four vec4); motor_params.x selects motor-derived
        // primary rays (1, default) vs the baked basis (0, A/B fallback).
        let motor = rheo_dzog::FieldFrame::look_motor(camera.yaw, camera.pitch)
            .unwrap_or_else(rheo_dzog::Pga3::identity);
        for chunk in 0..4 {
            let field = CameraField::from_index(CameraField::Motor0.index() + chunk)
                .expect("motor field");
            write_camera_vec4(
                &mut bytes,
                field,
                [
                    motor.blades[chunk * 4],
                    motor.blades[chunk * 4 + 1],
                    motor.blades[chunk * 4 + 2],
                    motor.blades[chunk * 4 + 3],
                ],
            );
        }
        write_camera_vec4(&mut bytes, CameraField::MotorParams,
            [
                if rheo_env::var_os("RHEO_CAMERA_MOTOR").is_some_and(|v| v == "0") {
                    0.0
                } else {
                    1.0
                },
                // y: density carrier active — shade_hit publishes hit.t*1000
                // in provenance.w for the depth-ordered composite.
                if self.density_cells.is_some() { 1.0 } else { 0.0 },
                0.0,
                0.0,
            ],
        );
        match self.pulse {
            Some(pulse) => {
                write_camera_vec4(&mut bytes, CameraField::Pulse,
                    [pulse.origin[0], pulse.origin[1], pulse.origin[2], pulse.radius],
                );
                write_camera_vec4(&mut bytes, CameraField::PulseParams,
                    [pulse.width, pulse.intensity, 1.0, pulse.air],
                );
                write_camera_vec4(&mut bytes, CameraField::PulseColor,
                    [pulse.color[0], pulse.color[1], pulse.color[2], pulse.form],
                );
            }
            None => {
                write_camera_vec4(&mut bytes, CameraField::Pulse, [0.0, 0.0, 0.0, 0.0]);
                write_camera_vec4(&mut bytes, CameraField::PulseParams, [1.0, 0.0, 0.0, 0.0]);
                write_camera_vec4(&mut bytes, CameraField::PulseColor, [0.0, 0.0, 0.0, 1.0]);
            }
        }
        let (local_min, local_max, local_dims) = match &scene.local_scatter {
            Some(local) => (
                local.min,
                local.max,
                [
                    self.local_dims[0] as f32,
                    self.local_dims[1] as f32,
                    self.local_dims[2] as f32,
                    1.0,
                ],
            ),
            None => ([0.0; 3], [0.0; 3], [0.0; 4]),
        };
        write_camera_vec4(&mut bytes, CameraField::LocalMin,
            [local_min[0], local_min[1], local_min[2], 0.0],
        );
        write_camera_vec4(&mut bytes, CameraField::LocalMax,
            [local_max[0], local_max[1], local_max[2], 0.0],
        );
        write_camera_vec4(&mut bytes, CameraField::LocalDims, local_dims);
        let (dust_count, dust_puffs) = match &scene.local_scatter {
            Some(local) => (
                local.puff_count.min(MAX_SCATTER_PUFFS as u32),
                local.puffs,
            ),
            None => (0, [ScatterPuff::default(); MAX_SCATTER_PUFFS]),
        };
        write_camera_vec4(
            &mut bytes,
            CameraField::DustParams,
            [dust_count as f32, 0.0, 0.0, 0.0],
        );
        for i in 0..MAX_SCATTER_PUFFS {
            let puff = dust_puffs[i];
            let a = [puff.center[0], puff.center[1], puff.center[2], puff.radius];
            let b = [puff.albedo[0], puff.albedo[1], puff.albedo[2], puff.density];
            let (field_a, field_b) = match i {
                0 => (CameraField::Dust0A, CameraField::Dust0B),
                1 => (CameraField::Dust1A, CameraField::Dust1B),
                2 => (CameraField::Dust2A, CameraField::Dust2B),
                _ => (CameraField::Dust3A, CameraField::Dust3B),
            };
            write_camera_vec4(&mut bytes, field_a, a);
            write_camera_vec4(&mut bytes, field_b, b);
        }
        write_camera_vec4(&mut bytes, CameraField::GiDims,
            [
                self.gi_dims[0] as f32,
                self.gi_dims[1] as f32,
                self.gi_dims[2] as f32,
                self.field_chart_count as f32,
            ],
        );
        let (side_min, side_max) = scene.side_room.unwrap_or(([0.0; 3], [0.0; 3]));
        write_camera_vec4(&mut bytes, CameraField::SideMin,
            [side_min[0], side_min[1], side_min[2], 0.0],
        );
        write_camera_vec4(&mut bytes, CameraField::SideMax,
            [side_max[0], side_max[1], side_max[2], 0.0],
        );
        let (portal_min, portal_max) = scene.portal.unwrap_or(([0.0; 3], [0.0; 3]));
        write_camera_vec4(&mut bytes, CameraField::PortalMin,
            [portal_min[0], portal_min[1], portal_min[2], 0.0],
        );
        write_camera_vec4(&mut bytes, CameraField::PortalMax,
            [portal_max[0], portal_max[1], portal_max[2], 0.0],
        );
        let portals = scene_portals(scene);
        let portal_count = if portals.is_empty() && scene.side_room.is_none() {
            0.0
        } else {
            (portals.len() + 1) as f32
        };
        write_camera_vec4(&mut bytes, CameraField::FieldParams,
            [
                scene.options.field_gain.clamp(0.0, 1.0),
                if scene.options.chart_gi { 1.0 } else { 0.0 },
                if scene.options.provenance_gi {
                    1.0
                } else {
                    0.0
                },
                portal_count,
            ],
        );
        write_camera_vec4(&mut bytes, CameraField::GiFlags,
            [
                if self.gi_sparse { 1.0 } else { 0.0 },
                self.gi_active_count as f32,
                self.chart_gi_mask as f32,
                self.field_source_mask as f32,
            ],
        );
        let sky = scene.sky.unwrap_or(Sky {
            sun_direction: [0.0; 3],
            sun_color: [0.0; 3],
            sun_intensity: 0.0,
            horizon_color: [0.0; 3],
            zenith_color: [0.0; 3],
            ground_color: [0.0; 3],
            haze: 0.0,
            radiance_scale: 1.0,
        });
        write_camera_vec4(&mut bytes, CameraField::SkySun,
            [
                sky.sun_direction[0],
                sky.sun_direction[1],
                sky.sun_direction[2],
                if scene.sky.is_some() { 1.0 } else { 0.0 },
            ],
        );
        write_camera_vec4(&mut bytes, CameraField::SkySunColor,
            [
                sky.sun_color[0],
                sky.sun_color[1],
                sky.sun_color[2],
                sky.sun_intensity,
            ],
        );
        write_camera_vec4(&mut bytes, CameraField::SkyHorizon,
            [
                sky.horizon_color[0],
                sky.horizon_color[1],
                sky.horizon_color[2],
                sky.haze,
            ],
        );
        write_camera_vec4(&mut bytes, CameraField::SkyZenith,
            [
                sky.zenith_color[0],
                sky.zenith_color[1],
                sky.zenith_color[2],
                if scene.options.textures { 1.0 } else { 0.0 },
            ],
        );
        write_camera_vec4(&mut bytes, CameraField::SkyGround,
            [
                sky.ground_color[0],
                sky.ground_color[1],
                sky.ground_color[2],
                sky.radiance_scale,
            ],
        );
        if let Some(terrain) = &scene.terrain {
            let far = &terrain.far;
            write_camera_vec4(&mut bytes, CameraField::TerrainMin,
                [far.min[0], far.min[1], far.min[2], 0.0],
            );
            write_camera_vec4(&mut bytes, CameraField::TerrainMax,
                [far.max[0], far.max[1], far.max[2], 0.0],
            );
            write_camera_vec4(&mut bytes, CameraField::TerrainParams,
                [far.dims[0] as f32, far.dims[1] as f32, 1.0, far.roughness],
            );
            write_camera_vec4(&mut bytes, CameraField::TerrainAlbedo,
                [
                    far.albedo[0],
                    far.albedo[1],
                    far.albedo[2],
                    if scene.options.terrain_dust { 1.0 } else { 0.0 },
                ],
            );
            if let Some(near) = &terrain.near {
                write_camera_vec4(&mut bytes, CameraField::TerrainNearMin,
                    [near.min[0], near.min[1], near.min[2], 0.0],
                );
                write_camera_vec4(&mut bytes, CameraField::TerrainNearMax,
                    [near.max[0], near.max[1], near.max[2], 0.0],
                );
                write_camera_vec4(&mut bytes, CameraField::TerrainNearParams,
                    [near.dims[0] as f32, near.dims[1] as f32, 1.0, TERRAIN_BLEND],
                );
                write_camera_vec4(&mut bytes, CameraField::TerrainNearAlbedo,
                    [
                        near.albedo[0],
                        near.albedo[1],
                        near.albedo[2],
                        if scene.options.surface_relief {
                            scene.options.surface_relief_gain
                        } else {
                            0.0
                        },
                    ],
                );
            } else {
                write_camera_vec4(&mut bytes, CameraField::TerrainNearMin, [0.0; 4]);
                write_camera_vec4(&mut bytes, CameraField::TerrainNearMax, [0.0; 4]);
                write_camera_vec4(&mut bytes, CameraField::TerrainNearParams, [0.0; 4]);
                write_camera_vec4(&mut bytes, CameraField::TerrainNearAlbedo,
                    [
                        0.0,
                        0.0,
                        0.0,
                        if scene.options.surface_relief {
                            scene.options.surface_relief_gain
                        } else {
                            0.0
                        },
                    ],
                );
            }
        } else {
            for field in [
                CameraField::TerrainMin,
                CameraField::TerrainMax,
                CameraField::TerrainParams,
                CameraField::TerrainAlbedo,
                CameraField::TerrainNearMin,
                CameraField::TerrainNearMax,
                CameraField::TerrainNearParams,
            ] {
                write_camera_vec4(&mut bytes, field, [0.0; 4]);
            }
            // The relief gain is a material option, not a terrain field. It
            // must reach the shader even when no terrain layer exists.
            write_camera_vec4(&mut bytes, CameraField::TerrainNearAlbedo,
                [
                    0.0,
                    0.0,
                    0.0,
                    if scene.options.surface_relief {
                        scene.options.surface_relief_gain
                    } else {
                        0.0
                    },
                ],
            );
        }
        write_camera_vec4(&mut bytes, CameraField::GiCoarse,
            [
                self.gi_coarse_dims[0] as f32,
                self.gi_coarse_dims[1] as f32,
                self.gi_coarse_dims[2] as f32,
                if self.gi_sparse { 1.0 } else { 0.0 },
            ],
        );
        write_camera_vec4(&mut bytes, CameraField::CoarseParams,
            [
                scene.options.gi_albedo.clamp(0.0, 0.999),
                scene.options.gi_threshold.clamp(0.0, 1.0),
                self.gi_bounces.min(8) as f32,
                if scene.options.observed_glass {
                    1.0
                } else {
                    0.0
                },
            ],
        );
        // A hidden observed leaf is fit evidence, not a world surface: the
        // shader skips its leaf page roots when `holon_params.gi.w` is set.
        // Exact architecture has its own BVH root (`camera.arch_bvh`) and is
        // traversed for primary secondary and shadow rays either way, so its
        // thick walls/arches/columns cast real structural shadows instead of
        // relying on the coarse Holon cell march.
        let triangle_limit = if self.dynamic_mesh_triangles > 0 {
            DYNAMIC_TRI_BASE as f32 + self.dynamic_next_tri as f32
        } else {
            self.observed_triangles as f32
        };
        let node_limit = if self.dynamic_mesh_triangles > 0 {
            DYNAMIC_NODE_BASE as f32 + 1.0
        } else {
            self.observed_nodes_len as f32
        };
        let architecture_bvh_active =
            self.architecture_nodes > 0 && self.architecture_triangles > 0;
        let arch = CameraField::ArchBvh.offset();
        bytes[arch..arch + 4].copy_from_slice(&self.architecture_root.to_le_bytes());
        bytes[arch + 4..arch + 8]
            .copy_from_slice(&(self.observed_leaf_triangles as u32).to_le_bytes());
        bytes[arch + 8..arch + 12]
            .copy_from_slice(&u32::from(self.shadow_mask_debug).to_le_bytes());
        bytes[arch + 12..arch + 16]
            .copy_from_slice(&u32::from(architecture_bvh_active).to_le_bytes());
        write_camera_vec4(&mut bytes, CameraField::FieldPage,
            [
                page_depth,
                0.0,
                0.0,
                if scene.options.outdoor_page { 1.0 } else { 0.0 },
            ],
        );
        write_camera_vec4(&mut bytes, CameraField::LevelParams,
            [
                if self.observed_triangles + self.dynamic_mesh_triangles > 0 {
                    1.0
                } else {
                    0.0
                },
                triangle_limit,
                node_limit,
                self.observed_lightmap_count as f32,
            ],
        );
        queue.write_buffer(&self.camera, 0, &bytes);
        self.upload_surface_carriers(queue);
        self.upload_process_metadata(queue);
        let mut portal_bytes = [0u8; MAX_PORTALS * 32];
        for (index, portal) in portals.iter().take(MAX_PORTALS).enumerate() {
            let offset = index * 32;
            write_vec4(
                &mut portal_bytes[offset..offset + 16],
                [
                    portal.min[0],
                    portal.min[1],
                    portal.min[2],
                    self.portal_state[index],
                ],
            );
            write_vec4(
                &mut portal_bytes[offset + 16..offset + 32],
                [
                    portal.max[0],
                    portal.max[1],
                    portal.max[2],
                    portal.axis as u32 as f32,
                ],
            );
        }
        queue.write_buffer(&self.portals, 0, &portal_bytes);
        let albedo = scene.options.gi_albedo.clamp(0.0, 0.999);
        let threshold = scene.options.gi_threshold.clamp(0.0, 1.0);
        let max_chart_albedo = field_chart_order(&scene.field_charts)
            .iter()
            .flat_map(|&index| scene.field_charts[index].gi_albedo)
            .fold(albedo, f32::max);
        // The bound is the field's own maximum albedo, not the option's
        // nominal value: a white boundary reflects more than 0.6, so the
        // nominal count leaves the last pass visible. Cap at 0.9 so a
        // normalized white cell cannot demand an unbounded series.
        let cell_albedo = self
            .gi_albedo_uploaded
            .chunks_exact(4)
            .map(|cell| cell[0].max(cell[1]).max(cell[2]) as f32 / 255.0)
            .fold(0.0f32, f32::max)
            .min(0.9);
        // Solve to a tenth of the display threshold: the nominal residual is
        // visible at the 8-bit field, so the N/N-1 convergence A/B needs the
        // last pass below one LSB.
        let solve_threshold = (threshold * 0.1).max(1.0e-5);
        // Solve depth is a property of the *scene's* materials, not of the
        // currently resident subset. Deriving it from the uploaded atlas made it
        // oscillate 53<->16<->64 as pages streamed, so the cascade ran a
        // different number of passes from one frame to the next and the
        // converged field stepped visibly.
        let scene_albedo = scene
            .panels
            .iter()
            .map(|panel| {
                panel
                    .material
                    .albedo
                    .iter()
                    .copied()
                    .fold(0.0f32, f32::max)
            })
            .fold(scene.options.gi_albedo.clamp(0.0, 0.9), f32::max);
        self.gi_bounces = gi_bounce_count(
            max_chart_albedo.max(cell_albedo).min(scene_albedo.max(0.05)),
            solve_threshold,
        );
        let mut gi_bytes = [0u8; 64];
        write_vec4(
            &mut gi_bytes[0..16],
            [albedo, GI_SCALE, threshold, self.gi_bounces as f32],
        );
        write_vec4(
            &mut gi_bytes[16..32],
            [scene.room_min[0], scene.room_min[1], scene.room_min[2], 0.0],
        );
        write_vec4(
            &mut gi_bytes[32..48],
            [scene.room_max[0], scene.room_max[1], scene.room_max[2], 0.0],
        );
        write_vec4(
            &mut gi_bytes[48..64],
            [
                self.gi_dims[0] as f32,
                self.gi_dims[1] as f32,
                self.gi_dims[2] as f32,
                0.0,
            ],
        );
        queue.write_buffer(&self.gi_params, 0, &gi_bytes);
        if self.scene_size != [width, height] {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("dzog room scene color"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba16Float,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            // Glare is a quarter-resolution pyramid: the bright pass and the
            // two blur axes cost four screen pixels per texel.
            let bloom_size = wgpu::Extent3d {
                width: width.div_ceil(4).max(1),
                height: height.div_ceil(4).max(1),
                depth_or_array_layers: 1,
            };
            let bloom_texture = |label: &str| {
                device.create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: bloom_size,
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba16Float,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
            };
            let bloom_a = bloom_texture("dzog room glare a");
            let bloom_a_view = bloom_a.create_view(&wgpu::TextureViewDescriptor::default());
            let bloom_b = bloom_texture("dzog room glare b");
            let bloom_b_view = bloom_b.create_view(&wgpu::TextureViewDescriptor::default());
            let bloom_bind = |label: &str, source: &wgpu::TextureView, uniform: &wgpu::Buffer| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some(label),
                    layout: &self.bloom_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(source),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Sampler(&self.bloom_sampler),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: uniform.as_entire_binding(),
                        },
                    ],
                })
            };
            let bloom_bright_bind = bloom_bind(
                "dzog room glare bright bind",
                &view,
                &self.bloom_bright_uniform,
            );
            let bloom_ab_bind = bloom_bind(
                "dzog room glare horizontal bind",
                &bloom_a_view,
                &self.bloom_blur_h_uniform,
            );
            let bloom_ba_bind = bloom_bind(
                "dzog room glare vertical bind",
                &bloom_b_view,
                &self.bloom_blur_v_uniform,
            );
            let resolved = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("dzog room resolved"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let resolved_view = resolved.create_view(&wgpu::TextureViewDescriptor::default());
            let taa_texture = |label: &str| {
                device.create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba16Float,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                })
            };
            let taa_a = taa_texture("dzog room taa a");
            let taa_a_view = taa_a.create_view(&wgpu::TextureViewDescriptor::default());
            let taa_b = taa_texture("dzog room taa b");
            let taa_b_view = taa_b.create_view(&wgpu::TextureViewDescriptor::default());
            let taa_bind = |label: &str, history: &wgpu::TextureView| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some(label),
                    layout: &self.taa_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&resolved_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(history),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::Sampler(&self.taa_sampler),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: self.taa_uniform.as_entire_binding(),
                        },
                    ],
                })
            };
            let taa_binds = [
                Some(taa_bind("dzog room taa bind a", &taa_a_view)),
                Some(taa_bind("dzog room taa bind b", &taa_b_view)),
            ];
            let ldr_bind = |label: &str, source: &wgpu::TextureView| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some(label),
                    layout: &self.ldr_fxaa_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(source),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Sampler(&self.taa_sampler),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: self.ldr_fxaa_uniform.as_entire_binding(),
                        },
                    ],
                })
            };
            let ldr_binds = [
                Some(ldr_bind("dzog room ldr fxaa bind a", &taa_a_view)),
                Some(ldr_bind("dzog room ldr fxaa bind b", &taa_b_view)),
            ];
            queue.write_buffer(
                &self.ldr_fxaa_uniform,
                0,
                &[
                    (width as f32).to_le_bytes(),
                    (height as f32).to_le_bytes(),
                    0.0f32.to_le_bytes(),
                    0.0f32.to_le_bytes(),
                ]
                .concat(),
            );
            let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("dzog room fxaa bind"),
                layout: &self.fxaa_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.fxaa_sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: self.fxaa_uniform.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(&bloom_a_view),
                    },
                ],
            });
            queue.write_buffer(
                &self.fxaa_uniform,
                0,
                &[
                    (width as f32).to_le_bytes(),
                    (height as f32).to_le_bytes(),
                    1.0f32.to_le_bytes(),
                    0.0f32.to_le_bytes(),
                    scene.options.display_gain.max(0.0).to_le_bytes(),
                    if self.display_identity { 1.0f32 } else { 0.0f32 }.to_le_bytes(),
                    0.0f32.to_le_bytes(),
                    0.0f32.to_le_bytes(),
                ]
                .concat(),
            );
            let provenance = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("dzog room provenance"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba32Uint,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::COPY_SRC
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let provenance_view = provenance.create_view(&wgpu::TextureViewDescriptor::default());
            self.scene_color = Some(texture);
            self.scene_view = Some(view);
            self.provenance = Some(provenance);
            self.provenance_view = Some(provenance_view);
            self.fxaa_bind = Some(bind);
            self.bloom_a = Some(bloom_a);
            self.bloom_a_view = Some(bloom_a_view);
            self.bloom_b = Some(bloom_b);
            self.bloom_b_view = Some(bloom_b_view);
            self.bloom_bright_bind = Some(bloom_bright_bind);
            self.bloom_ab_bind = Some(bloom_ab_bind);
            self.bloom_ba_bind = Some(bloom_ba_bind);
            self.resolved = Some(resolved);
            self.resolved_view = Some(resolved_view);
            self.taa_a = Some(taa_a);
            self.taa_a_view = Some(taa_a_view);
            self.taa_b = Some(taa_b);
            self.taa_b_view = Some(taa_b_view);
            self.taa_binds = taa_binds;
            self.ldr_fxaa_binds = ldr_binds;
            self.taa_index = 0;
            self.scene_size = [width, height];
        }
        if self.deferred {
            self.ensure_gbuffer(device, width, height)?;
        }
        let scene_view = self
            .scene_view
            .as_ref()
            .ok_or_else(|| "scene target not initialized".to_string());
        let scene_view = match scene_view {
            Ok(view) => view,
            Err(error) => return Err(error),
        };
        let provenance_view = match self.provenance_view.as_ref() {
            Some(view) => view,
            None => return Err("provenance target not initialized".into()),
        };
        let max_chart_albedo = field_chart_order(&scene.field_charts)
            .iter()
            .flat_map(|&index| scene.field_charts[index].gi_albedo)
            .fold(scene.options.gi_albedo.clamp(0.0, 0.999), f32::max);
        let mut report = RenderReport {
            width,
            height,
            field_on: scene.options.field_gain > 0.0,
            sparse: self.gi_sparse,
            active_bricks: if self.gi_sparse {
                self.gi_brick_table.len()
            } else {
                self.gi_brick_stats.active_bricks
            },
            total_bricks: self.gi_brick_stats.total_bricks,
            gi_bounces: self.gi_bounces,
            gi_residual: max_chart_albedo.powi(self.gi_bounces as i32),
            lights: self.active_light_count,
            section_templates: self.section_templates,
            section_instances: self.section_instances,
            section_dropped: self.section_dropped,
            shadow_lights: self
                .shadow_lights
                .iter()
                .filter(|light| **light != 0xFFFF_FFFF)
                .count(),
            gi_dropped_bricks: self.gi_brick_stats.dropped_bricks,
            materials_dropped: self.materials_dropped,
            dynamic_mesh_pieces: self.dynamic_mesh_pieces,
            gpu_cloth_pieces: self.dynamic_gpu_cloth_pieces,
            gpu_fracture_pieces: self.dynamic_gpu_fracture_pieces,
            materials_resident: self.materials_resident,
            materials_evicted: self.materials_evicted,
            textures_active: self.textures_active,
            textures_evicted: self.textures_evicted,
            capsule_uploads: self.capsule_uploads,
            dynamic_stability: self.dynamic_stability,
            panels: scene.panels.len().min(MAX_PANELS),
            spheres: scene.spheres.len().min(MAX_SPHERES),
            charts: self.field_chart_count,
            portals: scene.portals.len().min(MAX_PORTALS),
            gi_bytes: self.gi_memory_bytes(),
            coarse_bytes: self.gi_coarse_dims.iter().product::<usize>() * 4 * 4,
            terrain_bytes: self.terrain_memory_bytes(),
            page_bytes: PAGE_TABLE_BYTES,
            observed_triangles: self.observed_triangles,
            observed_nodes: self.observed_nodes_len,
            observed_lightmaps: self.observed_lightmap_count,
            observed_stale: self.observed_stale,
            observed_overflow: self.observed_overflow,
            observed_bvh_invalid: self.observed_bvh_invalid,
            gi_updates: self.gi_updates,
            gi_dirty_bricks: self.gi_dirty_bricks,
            dynamic_mesh_triangles: self.dynamic_mesh_triangles,
            dynamic_mesh_refits: self.dynamic_mesh_refits,
            dynamic_piece_refits: self.dynamic_piece_refits,
            dynamic_piece_reused: self.dynamic_piece_reused,
            dynamic_mesh_generation: self.dynamic_mesh_generation,
            dynamic_mesh_provenance: self.dynamic_mesh_provenance,
        };
        if self.shadow_field_enabled && self.shadow_hash != self.shadow_dispatched {
            self.shadow_dispatched = self.shadow_hash;
            for slot in 0u32..4 {
                if self.shadow_lights[slot as usize] == 0xFFFF_FFFF {
                    continue;
                }
                let light = self.shadow_positions[slot as usize];
                let mut bytes = self.shadow_params_base;
                write_vec4(&mut bytes[32..48], [light[0], light[1], light[2], 1.0]);
                bytes[76..80].copy_from_slice(&slot.to_le_bytes());
                queue.write_buffer(&self.shadow_params, 0, &bytes);
                let mut shadow_encoder =
                    device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                        label: Some("dzog room shadow field encode"),
                    });
                {
                    let mut pass =
                        shadow_encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                            label: Some("dzog room shadow field"),
                            timestamp_writes: None,
                        });
                    pass.set_pipeline(&self.shadow_pipeline);
                    pass.set_bind_group(0, &self.shadow_bind, &[]);
                    pass.dispatch_workgroups(
                        SHADOW_DIMS[0].div_ceil(4),
                        SHADOW_DIMS[1].div_ceil(4),
                        SHADOW_DIMS[2].div_ceil(4),
                    );
                }
                queue.submit(Some(shadow_encoder.finish()));
            }
        }
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("dzog room render"),
        });
        // Density march (field-native carrier): compute the grid into
        // the density texture before the primary passes; the composite
        // pass below blends it over the finished image. Image-up is
        // -up() (reconstruction worlds are Y-down; density grids only
        // exist there). Roll applies post-hoc in the player.
        if self.density_cells.is_some() && !self.observed_depth {
            let (lo, dims, voxel, gain) = self.density_meta.expect("density meta with cells");
            let need_size = (width, height);
            let sized = matches!(&self.density_tex, Some((_, _, sz)) if *sz == need_size);
            if !sized {
                let tex = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("dzog room density out"),
                    size: wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba16Float,
                    usage: wgpu::TextureUsages::STORAGE_BINDING
                        | wgpu::TextureUsages::TEXTURE_BINDING
                        | wgpu::TextureUsages::COPY_SRC,
                    view_formats: &[],
                });
                let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
                self.density_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("dzog room density bind"),
                    layout: &self.density_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(scene_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(&view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: self.density_params.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: wgpu::BindingResource::TextureView(
                                self.provenance_view.as_ref().expect("provenance view"),
                            ),
                        },
                    ],
                });
                self.density_tex = Some((tex, view, need_size));
            }
            let (buf0, buf1, split_z) = self.density_cells.as_ref().expect("density cells");
            let view = &self.density_tex.as_ref().expect("density tex").1;
            let up_img = [-up[0], -up[1], -up[2]];
            self.density_march.as_ref().expect("density march").dispatch(
                device,
                queue,
                buf0,
                buf1,
                *split_z,
                view,
                camera.position,
                right,
                up_img,
                forward,
                lo,
                dims,
                voxel,
                gain,
                tan,
                aspect,
                [0.42, 0.46, 0.48],
                width,
                height,
            );
        }
        let gi_dims = self.gi_copy_dims;
        let table_len = self.gi_brick_table.len();
        // A moving emitter is scoped to its influence radius below. Only a
        // changed light count is a structural GI change that dirties all bricks.
        let light_count_changed = self.gi_last_lights.len() != active_lights.len();
        // A holon upload reprojects the coarse support; every brick reads the
        // one relation, so this is a single dirty generation, not a second
        // shadow/GI/aperture sync.
        let holon_changed = self.holons.generation != self.holon_generation_seen;
        if holon_changed {
            self.holon_generation_seen = self.holons.generation;
        }
        let support_changed = self.gi_support_dirty;
        let mut dirty = vec![0u32; MAX_GI_BRICKS];
        if self.gi_sparse {
            if !self.gi_initialized || holon_changed || support_changed {
                for value in dirty.iter_mut().take(table_len) {
                    *value = 1;
                }
            } else if table_len != self.gi_last_bricks {
                // The support extended or contracted with the observed pages.
                // Only bricks that were not already solved are new work; marking
                // the whole table restarts the multi-bounce sweep on every step.
                let previous: std::collections::HashSet<[u32; 3]> =
                    self.gi_last_keys.iter().copied().collect();
                for (index, brick) in self.gi_brick_table.iter().enumerate() {
                    if !previous.contains(brick) {
                        dirty[index] = 1;
                    }
                }
            } else if light_count_changed {
                // A source entering or leaving the active set is a *local*
                // change: mark only the bricks it can reach, in both the current
                // and the previous set. Dirtying the whole table restarted the
                // cascade and stepped the shading whenever the camera turned.
                let floor = 0.05;
                let sources: Vec<([f32; 3], f32)> = active_lights
                    .iter()
                    .map(|light| (light.position, light.intensity))
                    .chain(self.gi_last_lights.iter().copied())
                    .collect();
                for (position, intensity) in sources {
                    let radius = (intensity.max(0.0) / floor - 0.6).max(0.0).sqrt();
                    if radius <= 0.0 {
                        continue;
                    }
                    for (index, brick) in self.gi_brick_table.iter().enumerate() {
                        let center =
                            gi_brick_center(*brick, self.gi_dims, scene.room_min, scene.room_max);
                        if ((center[0] - position[0]).powi(2)
                            + (center[1] - position[1]).powi(2)
                            + (center[2] - position[2]).powi(2))
                        .sqrt()
                            <= radius
                        {
                            dirty[index] = 1;
                        }
                    }
                }
            } else {
                // Only bricks whose reachable direct energy changed can move
                // the field. Match emitters as a multiset by position and
                // intensity: a camera-ranked light order change is the same
                // static set, not movement. Unmatched entries on either side
                // are genuinely added/moved/removed sources.
                let floor = 0.05;
                let mut matched = vec![false; self.gi_last_lights.len()];
                let mut changed_sources: Vec<([f32; 3], f32)> = Vec::new();
                for light in &active_lights {
                    let previous_index = self.gi_last_lights.iter().enumerate().find_map(
                        |(index, (position, intensity))| {
                            (!matched[index]
                                && *intensity == light.intensity
                                && (0..3).all(|axis| {
                                    (position[axis] - light.position[axis]).abs() <= 1.0e-3
                                }))
                            .then_some(index)
                        },
                    );
                    if let Some(index) = previous_index {
                        matched[index] = true;
                    } else {
                        changed_sources.push((light.position, light.intensity));
                    }
                }
                for (index, (position, intensity)) in self.gi_last_lights.iter().enumerate() {
                    if !matched[index] {
                        changed_sources.push((*position, *intensity));
                    }
                }
                for (position, intensity) in changed_sources {
                    let radius = (intensity.max(0.0) / floor - 0.6).max(0.0).sqrt();
                    if radius <= 0.0 {
                        continue;
                    }
                    for (index, brick) in self.gi_brick_table.iter().enumerate() {
                        let center =
                            gi_brick_center(*brick, self.gi_dims, scene.room_min, scene.room_max);
                        let reached = ((center[0] - position[0]).powi(2)
                            + (center[1] - position[1]).powi(2)
                            + (center[2] - position[2]).powi(2))
                        .sqrt()
                            <= radius;
                        if reached {
                            dirty[index] = 1;
                        }
                    }
                }
                // The cascade reads neighbor bricks; one ring keeps the
                // boundary consistent.
                let marked: Vec<usize> = dirty
                    .iter()
                    .take(table_len)
                    .enumerate()
                    .filter_map(|(index, value)| (*value > 0).then_some(index))
                    .collect();
                for index in marked {
                    let key = self.gi_brick_table[index];
                    for (other, brick) in self.gi_brick_table.iter().enumerate() {
                        if (brick[0] as i32 - key[0] as i32).abs() <= 1
                            && (brick[1] as i32 - key[1] as i32).abs() <= 1
                            && (brick[2] as i32 - key[2] as i32).abs() <= 1
                        {
                            dirty[other] = 1;
                        }
                    }
                }
            }
        }
        let any_dirty = dirty.iter().any(|value| *value > 0);

        // The active-brick uniform's `w` is free; it carries the dirty flag so
        // no extra storage binding is needed on 4-storage-buffer devices.
        // Sparse GI refreshes an eighth of the active bricks per frame. The
        // active entry's `w` carries the atlas slot (index + 1), so the atlas
        // layout does not move when the batch window slides.
        let batch_start = if self.gi_sparse && self.gi_initialized {
            self.gi_update_cursor.min(table_len.saturating_sub(1))
        } else {
            0
        };
        // Every brick every frame. A 1/16 rotation updates each brick on a
        // different frame, so neighbouring cells flicker out of phase — a beat
        // pattern with no single period, which reads as surface shimmer.
        // All bricks in phase. `gi_period` sets how often the whole field is
        // refreshed: a uniform step keeps every cell the same age, so the field
        // never beats cell-against-cell the way the old 1/16 rotation did.
        let period_now =
            self.gi_period == 1 || self.gi_frame % u64::from(self.gi_period.max(1)) == 0;
        let batch_size = if !self.gi_initialized || period_now {
            table_len
        } else {
            0
        };
        let batch_end = if self.gi_sparse && self.gi_initialized {
            (batch_start + batch_size).min(table_len)
        } else {
            table_len
        };
        let mut active: Vec<u8> = vec![0u8; MAX_GI_BRICKS * 16];
        let mut compact = 0usize;
        for (index, brick) in self.gi_brick_table.iter().enumerate() {
            if index < batch_start || index >= batch_end {
                continue;
            }
            let flag = if self.gi_sparse {
                (index + 1) as u32
            } else {
                dirty.get(index).copied().unwrap_or(0)
            };
            // The shader reads active[wg.x] from zero; the batch is compact,
            // while `w` carries the table's atlas slot (index + 1).
            let offset = compact * 16;
            compact += 1;
            for (axis, value) in [brick[0], brick[1], brick[2], flag].into_iter().enumerate() {
                active[offset + axis * 4..offset + axis * 4 + 4]
                    .copy_from_slice(&value.to_le_bytes());
            }
        }
        queue.write_buffer(&self.gi_active, 0, &active);
        let period_due = self.gi_period == 1 || self.gi_frame % u64::from(self.gi_period) == 0;
        self.gi_dirty_bricks = if self.gi_sparse {
            batch_end.saturating_sub(batch_start)
        } else {
            self.gi_active_count
        };
        self.gi_update_batch = batch_end.saturating_sub(batch_start);
        // The field converges on its own clock. Without this the rotating
        // 1/16-per-frame refresh never completes while the camera moves, and
        // every surface drifts every frame — the shimmer.
        // The field key never consults the dynamic frame, so `None` is exact.
        let field_key = Self::scene_key(scene, None, false);
        if field_key == self.field_key {
            self.field_run = self.field_run.saturating_add(1);
        } else {
            self.field_key = field_key;
            self.field_run = 0;
        }
        // Settle on work, not on wall-clock: a dirty brick restarts the count,
        // and a static field stops updating entirely once it has had a full
        // multi-bounce sweep. This is what stops the perpetual 1/16 refresh that
        // made every surface drift while the camera moved.
        // One pass per frame over *all* bricks means convergence takes
        // `bounces` frames, not `bounces * 16`: the old factor existed only to
        // cover the 1/16 rotation that has been removed.
        let solve_frames = self.gi_bounces.max(1);
        if any_dirty {
            self.field_settle = 0;
        } else {
            self.field_settle = self.field_settle.saturating_add(1);
        }
        self.field_any_dirty = any_dirty;
        if rheo_env::var("RHEO_GI_DEBUG").is_ok() && (self.gi_frame % 60 == 0 || (45..70).contains(&self.gi_frame)) {
            eprintln!(
                "gi: frame {} sparse {} bounces {} period {} table_len {} last {} lights_changed {} holon {} any_dirty {} settle {}",
                self.gi_frame,
                self.gi_sparse,
                self.gi_bounces,
                self.gi_period,
                table_len,
                self.gi_last_bricks,
                light_count_changed,
                holon_changed,
                any_dirty,
                self.field_settle
            );
        }
        let field_settled = self.gi_sparse && self.field_settle > solve_frames;
        let update_gi = if field_settled {
            false
        } else if self.gi_sparse {
            self.gi_update_batch > 0
        } else {
            !self.gi_initialized
                || support_changed
                || (period_due && (any_dirty || !self.gi_sparse))
        };
        if update_gi {
            self.gi_updates = self.gi_updates.wrapping_add(1);
        }
        self.gi_update_cursor = if self.gi_sparse && batch_end >= table_len {
            0
        } else {
            batch_end
        };
        self.gi_frame = self.gi_frame.wrapping_add(1);
        self.gi_initialized = true;
        self.gi_support_dirty = false;
        self.gi_last_bricks = table_len;
        self.gi_last_keys = self.gi_brick_table.clone();
        self.gi_last_lights = active_lights
            .iter()
            .map(|light| (light.position, light.intensity))
            .collect();
        if update_gi {
            if self.gi_sparse && any_dirty {
                let dims = self.gi_copy_dims;
                let texels = dims[0] * dims[1] * dims[2];
                let zeros = vec![0u8; texels * 8];
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &self.gi_sample,
                        mip_level: 0,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    &zeros,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some((dims[0] * 8) as u32),
                        rows_per_image: Some(dims[1] as u32),
                    },
                    wgpu::Extent3d {
                        width: dims[0] as u32,
                        height: dims[1] as u32,
                        depth_or_array_layers: dims[2] as u32,
                    },
                );
            }
            if self.gi_sparse {
                let coarse_groups = [
                    (self.gi_coarse_dims[0] as u32).div_ceil(4),
                    (self.gi_coarse_dims[1] as u32).div_ceil(4),
                    (self.gi_coarse_dims[2] as u32).div_ceil(4),
                ];
                let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("dzog room gi coarse"),
                    timestamp_writes: None,
                });
                pass.set_pipeline(&self.gi_coarse_pipeline);
                pass.set_bind_group(0, &self.gi_coarse_bind, &[]);
                pass.dispatch_workgroups(coarse_groups[0], coarse_groups[1], coarse_groups[2]);
                drop(pass);
                let coarse_bounces = if any_dirty {
                    self.gi_bounces
                } else {
                    self.gi_bounces.min(1)
                };
                for pass_index in 0..coarse_bounces {
                    let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                        label: Some("dzog room gi coarse cascade"),
                        timestamp_writes: None,
                    });
                    pass.set_pipeline(&self.gi_coarse_cascade_pipeline);
                    pass.set_bind_group(
                        0,
                        if pass_index % 2 == 0 {
                            &self.gi_coarse_cascade_bind_a
                        } else {
                            &self.gi_coarse_cascade_bind_b
                        },
                        &[],
                    );
                    pass.dispatch_workgroups(coarse_groups[0], coarse_groups[1], coarse_groups[2]);
                    drop(pass);
                }
                let final_coarse = if coarse_bounces > 0 && coarse_bounces % 2 == 1 {
                    &self.gi_coarse_b
                } else {
                    &self.gi_coarse_tex
                };
                copy_texture_3d(
                    &mut encoder,
                    final_coarse,
                    &self.gi_coarse_sample,
                    self.gi_coarse_dims,
                );
                {
                    let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                        label: Some("dzog room gi coarse moment"),
                        timestamp_writes: None,
                    });
                    pass.set_pipeline(&self.gi_coarse_moment_pipeline);
                    pass.set_bind_group(0, &self.gi_coarse_moment_bind, &[]);
                    pass.dispatch_workgroups(coarse_groups[0], coarse_groups[1], coarse_groups[2]);
                }
            }
            let gi_groups = if self.gi_sparse {
                [self.gi_update_batch as u32, 1, 1]
            } else {
                [
                    (self.gi_dims[0] as u32).div_ceil(4),
                    (self.gi_dims[1] as u32).div_ceil(4),
                    (self.gi_dims[2] as u32).div_ceil(4),
                ]
            };
            {
                let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("dzog room gi"),
                    timestamp_writes: None,
                });
                pass.set_pipeline(if self.gi_sparse {
                    &self.gi_sparse_update_pipeline
                } else {
                    &self.gi_pipeline
                });
                pass.set_bind_group(0, &self.bind_group, &[]);
                pass.set_bind_group(1, &self.extra_bind, &[]);
                pass.dispatch_workgroups(gi_groups[0], gi_groups[1], gi_groups[2]);
            }
            copy_texture_3d(
                &mut encoder,
                &self.gi_storage,
                &self.gi_direct_sample,
                gi_dims,
            );
            if !self.gi_sparse {
                copy_texture_3d(
                    &mut encoder,
                    &self.gi_direct_sample,
                    &self.gi_sample,
                    gi_dims,
                );
            }
            // Sparse GI amortizes the Neumann series: one cascade pass per
            // frame instead of all passes inside one update. Dense keeps the
            // one-shot cascade.
            let cascade_passes = if self.gi_sparse {
                if any_dirty { self.gi_bounces } else { 1 }
            } else {
                self.gi_bounces
            };
            for _ in 0..cascade_passes {
                let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("dzog room gi cascade"),
                    timestamp_writes: None,
                });
                if self.gi_sparse {
                    pass.set_pipeline(&self.gi_sparse_cascade_pipeline);
                    pass.set_bind_group(0, &self.gi_sparse_cascade_bind, &[]);
                } else {
                    pass.set_pipeline(&self.gi_cascade_pipeline);
                    pass.set_bind_group(0, &self.gi_cascade_bind, &[]);
                }
                pass.dispatch_workgroups(gi_groups[0], gi_groups[1], gi_groups[2]);
                drop(pass);
                copy_texture_3d(&mut encoder, &self.gi_storage, &self.gi_sample, gi_dims);
                copy_texture_3d(
                    &mut encoder,
                    &self.gi_moment_storage,
                    &self.gi_moment_sample,
                    gi_dims,
                );
            }
            if self.field_chart_count > 0 && scene.options.chart_gi && !self.chart_gi_valid {
                let field_groups = [
                    (FIELD_ATLAS_DIMS[0] as u32).div_ceil(4),
                    (FIELD_ATLAS_DIMS[1] as u32).div_ceil(4),
                    (FIELD_ATLAS_DIMS[2] as u32).div_ceil(4),
                ];
                {
                    let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                        label: Some("dzog room field gi direct"),
                        timestamp_writes: None,
                    });
                    pass.set_pipeline(&self.field_gi_direct_pipeline);
                    pass.set_bind_group(0, &self.field_gi_bind, &[]);
                    pass.set_bind_group(1, &self.extra_bind, &[]);
                    pass.dispatch_workgroups(field_groups[0], field_groups[1], field_groups[2]);
                }
                copy_texture_3d(
                    &mut encoder,
                    &self.field_gi_direct,
                    &self.field_gi_direct_sample,
                    FIELD_ATLAS_DIMS,
                );
                copy_texture_3d(
                    &mut encoder,
                    &self.field_gi_storage,
                    &self.field_gi_sample,
                    FIELD_ATLAS_DIMS,
                );
                let chart_bounces = if scene.options.chart_bounces == 0 {
                    self.gi_bounces
                } else {
                    scene.options.chart_bounces.min(self.gi_bounces)
                };
                for _ in 0..chart_bounces {
                    let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                        label: Some("dzog room field gi cascade"),
                        timestamp_writes: None,
                    });
                    pass.set_pipeline(&self.field_gi_cascade_pipeline);
                    pass.set_bind_group(0, &self.field_gi_bind, &[]);
                    pass.set_bind_group(1, &self.extra_bind, &[]);
                    pass.dispatch_workgroups(field_groups[0], field_groups[1], field_groups[2]);
                    drop(pass);
                    copy_texture_3d(
                        &mut encoder,
                        &self.field_gi_storage,
                        &self.field_gi_sample,
                        FIELD_ATLAS_DIMS,
                    );
                }
                // The moment is written by the cascade; copy it after the
                // solve, not before it, or the sampled channel is stale.
                copy_texture_3d(
                    &mut encoder,
                    &self.field_gi_moment_storage,
                    &self.field_gi_moment_sample,
                    FIELD_ATLAS_DIMS,
                );
                self.chart_gi_valid = true;
                let refresh_field = self.field_source_mask != 0;
                if refresh_field {
                    let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                        label: Some("dzog room field scatter"),
                        timestamp_writes: None,
                    });
                    pass.set_pipeline(&self.field_pipeline);
                    pass.set_bind_group(0, &self.bind_group, &[]);
                    pass.set_bind_group(1, &self.extra_bind, &[]);
                    pass.dispatch_workgroups(field_groups[0], field_groups[1], field_groups[2]);
                }
                if refresh_field {
                    encoder.copy_texture_to_texture(
                        wgpu::TexelCopyTextureInfo {
                            texture: &self.field_storage,
                            mip_level: 0,
                            origin: wgpu::Origin3d::ZERO,
                            aspect: wgpu::TextureAspect::All,
                        },
                        wgpu::TexelCopyTextureInfo {
                            texture: &self.field_sample,
                            mip_level: 0,
                            origin: wgpu::Origin3d::ZERO,
                            aspect: wgpu::TextureAspect::All,
                        },
                        wgpu::Extent3d {
                            width: FIELD_ATLAS_DIMS[0] as u32,
                            height: FIELD_ATLAS_DIMS[1] as u32,
                            depth_or_array_layers: FIELD_ATLAS_DIMS[2] as u32,
                        },
                    );
                    self.field_source_mask = 0;
                }
            }
        }
        if scene.scatter.is_some() && scene.options.volumetric {
            let groups = [
                (self.scatter_dims[0] as u32).div_ceil(4),
                (self.scatter_dims[1] as u32).div_ceil(4),
                (self.scatter_dims[2] as u32).div_ceil(4),
            ];
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("dzog room scatter"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&self.scatter_pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_bind_group(1, &self.extra_bind, &[]);
            pass.dispatch_workgroups(groups[0], groups[1], groups[2]);
            drop(pass);
            encoder.copy_texture_to_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.scatter_storage,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyTextureInfo {
                    texture: &self.scatter_sample,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::Extent3d {
                    width: self.scatter_dims[0] as u32,
                    height: self.scatter_dims[1] as u32,
                    depth_or_array_layers: self.scatter_dims[2] as u32,
                },
            );
            if scene.local_scatter.is_some() {
                let local_groups = [
                    (self.local_dims[0] as u32).div_ceil(4),
                    (self.local_dims[1] as u32).div_ceil(4),
                    (self.local_dims[2] as u32).div_ceil(4),
                ];
                let mut local_pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("dzog room local scatter"),
                    timestamp_writes: None,
                });
                local_pass.set_pipeline(&self.local_pipeline);
                local_pass.set_bind_group(0, &self.bind_group, &[]);
                local_pass.set_bind_group(1, &self.extra_bind, &[]);
                local_pass.dispatch_workgroups(local_groups[0], local_groups[1], local_groups[2]);
                drop(local_pass);
                encoder.copy_texture_to_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &self.local_storage,
                        mip_level: 0,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    wgpu::TexelCopyTextureInfo {
                        texture: &self.local_sample,
                        mip_level: 0,
                        origin: wgpu::Origin3d::ZERO,
                        aspect: wgpu::TextureAspect::All,
                    },
                    wgpu::Extent3d {
                        width: self.local_dims[0] as u32,
                        height: self.local_dims[1] as u32,
                        depth_or_array_layers: self.local_dims[2] as u32,
                    },
                );
            }
        }
        if self.deferred {
            let depth = self
                .gbuffer_depth_view
                .as_ref()
                .ok_or_else(|| "gbuffer depth missing".to_string())?;
            let _bind = self
                .gbuffer_bind
                .as_ref()
                .ok_or_else(|| "gbuffer bind missing".to_string())?;
            let capsule_count = self.active_capsule_count as u32;
            let sphere_count = scene.spheres.len() as u32;
            // One visibility support: a single Less pass writes the winning
            // triangle id and its depth. A strictly closer implicit section
            // writes 0, so the deferred shade takes the trace for it. Less (not
            // Equal) keeps the first coplanar triangle, matching the trace's
            // ascending-id tie-break.
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("dzog room visibility pass"),
                    multiview_mask: None,
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &self.gbuffer_views[0],
                        resolve_target: None,
                        depth_slice: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: depth,
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Clear(1.0),
                            store: wgpu::StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                pass.set_bind_group(0, &self.bind_group, &[]);
                pass.set_bind_group(1, &self.extra_bind, &[]);
                if self.observed_leaf_triangles > 0 || self.architecture_triangles > 0 {
                    pass.set_pipeline(&self.gbuffer_pipeline);
                    let arch_first = (self.observed_leaf_triangles * 3) as u32;
                    let arch_end = ((self.observed_leaf_triangles
                        + self.architecture_triangles)
                        * 3) as u32;
                    if self.observed_hidden {
                        // Pure inferred exact architecture carrier.
                        if arch_end > arch_first {
                            pass.draw(arch_first..arch_end, 0..1);
                        }
                    } else {
                        // Observed leaf plus inferred architecture behind it:
                        // the leaf wins where it has a valid front face; the
                        // architecture fills free-look/miss gaps instead of a
                        // void.
                        let leaf_end = arch_first;
                        if leaf_end > 0 {
                            pass.draw(0..leaf_end, 0..1);
                        }
                        if arch_end > arch_first {
                            pass.draw(arch_first..arch_end, 0..1);
                        }
                    }
                }
                if self.dynamic_mesh_triangles > 0 {
                    pass.set_pipeline(&self.gbuffer_pipeline);
                    for slot in self.dynamic_slots.values() {
                        if slot.tri_count > 0 {
                            let base = (DYNAMIC_TRI_BASE + slot.tri_base) as u32;
                            let end = base + slot.tri_count as u32;
                            pass.draw((base * 3)..(end * 3), 0..1);
                        }
                    }
                }
                // The closed-form GPU fracture slot is its own dynamic page
                // root, not part of `dynamic_slots`; rasterize it in the same
                // visibility pass so bound wall bricks occlude background
                // geometry instead of losing the depth id.
                if let Some(slot) = &self.fracture_slot
                    && slot.tri_count > 0
                {
                    pass.set_pipeline(&self.gbuffer_pipeline);
                    let base = (DYNAMIC_TRI_BASE + slot.tri_base) as u32;
                    let end = base + slot.tri_count as u32;
                    pass.draw((base * 3)..(end * 3), 0..1);
                }
                if capsule_count > 0 {
                    pass.set_pipeline(&self.capsule_depth_pipeline);
                    pass.draw(0..(capsule_count * 6), 0..1);
                }
                if sphere_count > 0 {
                    pass.set_pipeline(&self.sphere_depth_pipeline);
                    pass.draw(0..(sphere_count * 6), 0..1);
                }
            }
        }
        let bloom_strength = if scene.options.bloom {
            scene.options.bloom_strength.max(0.0)
        } else {
            0.0
        };
        {
            let fxaa_flag: f32 = if taa_enabled {
                0.0
            } else if scene.options.fxaa {
                1.0
            } else {
                0.0
            };
            queue.write_buffer(
                &self.fxaa_uniform,
                0,
                &[
                    (width as f32).to_le_bytes(),
                    (height as f32).to_le_bytes(),
                    fxaa_flag.to_le_bytes(),
                    bloom_strength.to_le_bytes(),
                    scene.options.display_gain.max(0.0).to_le_bytes(),
                    if self.display_identity { 1.0f32 } else { 0.0f32 }.to_le_bytes(),
                    0.0f32.to_le_bytes(),
                    0.0f32.to_le_bytes(),
                ]
                .concat(),
            );
            if self.deferred && !self.debug_gbuffer {
                // `DZOG_NO_SECONDARY=1` skips the secondary pass entirely. It
                // is the probe-iteration switch: the secondary entry over the
                // 198 KB shader is the compile hotspot (measured 160 ms for the
                // deferred pipeline against 300 s+ for a variant that adds live
                // code to the secondary), and most probes do not read metal
                // reflections. Quality caveat: a probe run with this set does
                // not see secondary reflections; the product never sets it.
                let need_secondary = rheo_env::var_os("DZOG_NO_SECONDARY").is_none()
                    && (self.has_secondary_materials
                        || (scene.options.observed_glass
                            && scene.spheres.iter().any(|s| s.material.transmission > 0.0))
                        || (scene.options.metal_reflections
                            && scene.spheres.iter().any(|s| s.material.metallic > 0.0)));
                if need_secondary && self.mask_pipeline.is_none() {
                    self.mask_pipeline = Some(timed_render(
                        &device,
                        &wgpu::RenderPipelineDescriptor {
                            label: Some("dzog room secondary mask"),
                            layout: Some(&self.deferred_layout),
                            vertex: wgpu::VertexState {
                                module: &self.resolve_module,
                                entry_point: Some("vs"),
                                compilation_options: Default::default(),
                                buffers: &[],
                            },
                            primitive: wgpu::PrimitiveState::default(),
                            depth_stencil: Some(wgpu::DepthStencilState {
                                format: wgpu::TextureFormat::Depth32Float,
                                depth_write_enabled: Some(true),
                                depth_compare: Some(wgpu::CompareFunction::Always),
                                stencil: wgpu::StencilState::default(),
                                bias: wgpu::DepthBiasState::default(),
                            }),
                            multisample: wgpu::MultisampleState::default(),
                            fragment: Some(wgpu::FragmentState {
                                module: &self.resolve_module,
                                entry_point: Some("fs_secondary_mask"),
                                compilation_options: Default::default(),
                                targets: &[],
                            }),
                            multiview_mask: None,
                            cache: Some(&self.pipeline_cache),
                        },
                    ));
                }
                if need_secondary && self.deferred_secondary_pipeline.is_none() {
                    // The secondary pass has two forms: the full law draws
                    // reflected metal and caustics, but the NVIDIA compiler can
                    // take minutes to never on a fresh shader hash; the
                    // primary-hit path compiles in ~170 ms and keeps the primary
                    // shading (no secondary reflection). Default to the fast path
                    // so a cold-cache scene cannot stall; DZOG_DEFERRED_SECONDARY=1
                    // opts into the full secondary entry, DZOG_FULL_SECONDARY=1
                    // into the full deferred law for measurement.
                    let full = rheo_env::var("DZOG_FULL_SECONDARY").is_ok();
                    let fast = !full && rheo_env::var_os("DZOG_DEFERRED_SECONDARY").is_none();
                    let entry: &str = if full {
                        "fs_deferred"
                    } else if fast {
                        "fs_classical_limit_primary"
                    } else {
                        "fs_deferred_secondary"
                    };
                    let module: &wgpu::ShaderModule = if fast {
                        &self.resolve_module
                    } else {
                        self.secondary_module.get_or_insert_with(|| {
                            let shader = room_shader_text();
                            let source = secondary_shader_source(shader.as_ref());
                            if rheo_env::var("DZOG_PIPELINE_TIME").is_ok() {
                                eprintln!("secondary shader {} bytes", source.len());
                            }
                            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                                label: Some("dzog room secondary shader"),
                                source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Owned(source)),
                            })
                        })
                    };
                    self.deferred_secondary_pipeline = Some(timed_render(
                        &device,
                        &wgpu::RenderPipelineDescriptor {
                            label: Some("dzog room deferred secondary pipeline"),
                            layout: Some(&self.deferred_layout),
                            vertex: wgpu::VertexState {
                                module,
                                entry_point: Some("vs"),
                                compilation_options: Default::default(),
                                buffers: &[],
                            },
                            primitive: wgpu::PrimitiveState::default(),
                            depth_stencil: Some(wgpu::DepthStencilState {
                                format: wgpu::TextureFormat::Depth32Float,
                                depth_write_enabled: Some(false),
                                depth_compare: Some(wgpu::CompareFunction::Greater),
                                stencil: wgpu::StencilState::default(),
                                bias: wgpu::DepthBiasState::default(),
                            }),
                            multisample: wgpu::MultisampleState::default(),
                            fragment: Some(wgpu::FragmentState {
                                module,
                                entry_point: Some(entry),
                                compilation_options: Default::default(),
                                targets: &[
                                    Some(wgpu::ColorTargetState {
                                        format: wgpu::TextureFormat::Rgba16Float,
                                        blend: None,
                                        write_mask: wgpu::ColorWrites::ALL,
                                    }),
                                    Some(wgpu::ColorTargetState {
                                        format: wgpu::TextureFormat::Rgba32Uint,
                                        blend: None,
                                        write_mask: wgpu::ColorWrites::ALL,
                                    }),
                                ],
                            }),
                            multiview_mask: None,
                            cache: Some(&self.pipeline_cache),
                        },
                    ));
                }
                let depth = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("dzog room secondary mask depth"),
                    size: wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Depth32Float,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                    view_formats: &[],
                });
                let depth_view = depth.create_view(&wgpu::TextureViewDescriptor::default());
                let bind = self
                    .gbuffer_bind
                    .as_ref()
                    .ok_or_else(|| "gbuffer bind missing".to_string())?;
                if need_secondary {
                    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("dzog room secondary mask pass"),
                        multiview_mask: None,
                        color_attachments: &[],
                        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                            view: &depth_view,
                            depth_ops: Some(wgpu::Operations {
                                load: wgpu::LoadOp::Clear(1.0),
                                store: wgpu::StoreOp::Store,
                            }),
                            stencil_ops: None,
                        }),
                        timestamp_writes: None,
                        occlusion_query_set: None,
                    });
                    pass.set_pipeline(self.mask_pipeline.as_ref().expect("mask pipeline"));
                    pass.set_bind_group(0, &self.bind_group, &[]);
                    pass.set_bind_group(1, &self.extra_bind, &[]);
                    pass.set_bind_group(2, bind, &[]);
                    pass.draw(0..3, 0..1);
                }
                {
                    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("dzog room deferred primary"),
                        multiview_mask: None,
                        color_attachments: &[
                            Some(wgpu::RenderPassColorAttachment {
                                view: scene_view,
                                resolve_target: None,
                                depth_slice: None,
                                ops: wgpu::Operations {
                                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                                    store: wgpu::StoreOp::Store,
                                },
                            }),
                            Some(wgpu::RenderPassColorAttachment {
                                view: provenance_view,
                                resolve_target: None,
                                depth_slice: None,
                                ops: wgpu::Operations {
                                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                                    store: wgpu::StoreOp::Store,
                                },
                            }),
                        ],
                        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                            view: &depth_view,
                            depth_ops: Some(wgpu::Operations {
                                load: if need_secondary {
                                    wgpu::LoadOp::Load
                                } else {
                                    wgpu::LoadOp::Clear(1.0)
                                },
                                store: wgpu::StoreOp::Store,
                            }),
                            stencil_ops: None,
                        }),
                        timestamp_writes: None,
                        occlusion_query_set: None,
                    });
                    pass.set_pipeline(&self.classical_limit_primary_pipeline);
                    pass.set_bind_group(0, &self.bind_group, &[]);
                    pass.set_bind_group(1, &self.extra_bind, &[]);
                    pass.set_bind_group(2, bind, &[]);
                    pass.draw(0..3, 0..1);
                }
                if need_secondary {
                    if let Some(secondary) = &self.deferred_secondary_pipeline {
                        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                            label: Some("dzog room deferred secondary"),
                            multiview_mask: None,
                            color_attachments: &[
                                Some(wgpu::RenderPassColorAttachment {
                                    view: scene_view,
                                    resolve_target: None,
                                    depth_slice: None,
                                    ops: wgpu::Operations {
                                        load: wgpu::LoadOp::Load,
                                        store: wgpu::StoreOp::Store,
                                    },
                                }),
                                Some(wgpu::RenderPassColorAttachment {
                                    view: provenance_view,
                                    resolve_target: None,
                                    depth_slice: None,
                                    ops: wgpu::Operations {
                                        load: wgpu::LoadOp::Load,
                                        store: wgpu::StoreOp::Store,
                                    },
                                }),
                            ],
                            depth_stencil_attachment: Some(
                                wgpu::RenderPassDepthStencilAttachment {
                                    view: &depth_view,
                                    depth_ops: Some(wgpu::Operations {
                                        load: wgpu::LoadOp::Load,
                                        store: wgpu::StoreOp::Store,
                                    }),
                                    stencil_ops: None,
                                },
                            ),
                            timestamp_writes: None,
                            occlusion_query_set: None,
                        });
                        pass.set_pipeline(secondary);
                        pass.set_bind_group(0, &self.bind_group, &[]);
                        pass.set_bind_group(1, &self.extra_bind, &[]);
                        pass.set_bind_group(2, bind, &[]);
                        pass.draw(0..3, 0..1);
                    }
                }
            } else {

                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("dzog room pass"),
                    multiview_mask: None,
                    color_attachments: &[
                        Some(wgpu::RenderPassColorAttachment {
                            view: scene_view,
                            resolve_target: None,
                            depth_slice: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                                store: wgpu::StoreOp::Store,
                            },
                        }),
                        Some(wgpu::RenderPassColorAttachment {
                            view: provenance_view,
                            resolve_target: None,
                            depth_slice: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                                store: wgpu::StoreOp::Store,
                            },
                        }),
                    ],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                pass.set_pipeline(if self.debug_gbuffer {
                    self.gbuffer_debug_pipeline
                        .as_ref()
                        .expect("debug renderer built without the debug pipeline")
                } else if self.trace_only {
                    self.trace_pipeline
                        .as_ref()
                        .expect("trace pipeline not built by this renderer")
                } else if self.base_only {
                    self.base_pipeline
                        .as_ref()
                        .expect("base pipeline not built by this renderer")
                } else {
                    self.pipeline
                        .as_ref()
                        .expect("merged pipeline not built by this renderer")
                });
                pass.set_bind_group(0, &self.bind_group, &[]);
                pass.set_bind_group(1, &self.extra_bind, &[]);
                if self.deferred {
                    let bind = self
                        .gbuffer_bind
                        .as_ref()
                        .ok_or_else(|| "gbuffer bind missing".to_string())?;
                    pass.set_bind_group(2, bind, &[]);
                }
                pass.draw(0..3, 0..1);
            }
        }
        if rheo_env::var("RHEO_GLARE_DEBUG").is_ok() {
            eprintln!(
                "glare: strength {bloom_strength:.3} threshold {:.3} binds bright {} ab {} ba {} views {} {}",
                scene.options.bloom_threshold,
                self.bloom_bright_bind.is_some(),
                self.bloom_ab_bind.is_some(),
                self.bloom_ba_bind.is_some(),
                self.bloom_a_view.is_some(),
                self.bloom_b_view.is_some(),
            );
        }
        if bloom_strength > 0.0 {
            if let (Some(bright_bind), Some(ab_bind), Some(ba_bind), Some(a_view), Some(b_view)) = (
                self.bloom_bright_bind.as_ref(),
                self.bloom_ab_bind.as_ref(),
                self.bloom_ba_bind.as_ref(),
                self.bloom_a_view.as_ref(),
                self.bloom_b_view.as_ref(),
            ) {
                let bw = width.div_ceil(4).max(1) as f32;
                let bh = height.div_ceil(4).max(1) as f32;
                queue.write_buffer(
                    &self.bloom_bright_uniform,
                    0,
                    &[
                        (1.0f32 / width as f32).to_le_bytes(),
                        (1.0f32 / height as f32).to_le_bytes(),
                        scene.options.bloom_threshold.max(0.0).to_le_bytes(),
                        (width as f32 / bw).to_le_bytes(),
                    ]
                    .concat(),
                );
                queue.write_buffer(
                    &self.bloom_blur_h_uniform,
                    0,
                    &[
                        (1.0f32 / bw).to_le_bytes(),
                        (1.0f32 / bh).to_le_bytes(),
                        1.0f32.to_le_bytes(),
                        0.0f32.to_le_bytes(),
                    ]
                    .concat(),
                );
                queue.write_buffer(
                    &self.bloom_blur_v_uniform,
                    0,
                    &[
                        (1.0f32 / bw).to_le_bytes(),
                        (1.0f32 / bh).to_le_bytes(),
                        0.0f32.to_le_bytes(),
                        1.0f32.to_le_bytes(),
                    ]
                    .concat(),
                );
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("dzog room glare bright pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: a_view,
                        resolve_target: None,
                        depth_slice: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                pass.set_pipeline(&self.bloom_bright_pipeline);
                pass.set_bind_group(0, bright_bind, &[]);
                pass.draw(0..3, 0..1);
                drop(pass);
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("dzog room glare horizontal pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: b_view,
                        resolve_target: None,
                        depth_slice: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                pass.set_pipeline(&self.bloom_blur_pipeline);
                pass.set_bind_group(0, ab_bind, &[]);
                pass.draw(0..3, 0..1);
                drop(pass);
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("dzog room glare vertical pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: a_view,
                        resolve_target: None,
                        depth_slice: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                pass.set_pipeline(&self.bloom_blur_pipeline);
                pass.set_bind_group(0, ba_bind, &[]);
                pass.draw(0..3, 0..1);
            }
        }

        let display_view = if taa_enabled {
            self.resolved_view
                .as_ref()
                .ok_or_else(|| "resolved target not initialized".to_string())?
        } else {
            view
        };
        {
            let bind = self.fxaa_bind.as_ref();
            if rheo_env::var("DZOG_DISPLAY_DEBUG").is_ok() {
                eprintln!("display: fxaa pass runs: {}", bind.is_some());
            }
            if let Some(bind) = bind {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("dzog room fxaa pass"),
                    multiview_mask: None,
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: display_view,
                        resolve_target: None,
                        depth_slice: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                pass.set_pipeline(&self.fxaa_pipeline);
                pass.set_bind_group(0, bind, &[]);
                pass.draw(0..3, 0..1);
            }
        }
        if taa_enabled {
            let weight = if self.taa_run == 0 {
                1.0
            } else {
                1.0 / ((self.taa_run.min(taa_samples) + 1) as f32)
            };
            queue.write_buffer(
                &self.taa_uniform,
                0,
                &[
                    weight.to_le_bytes(),
                    (self.taa_run as f32).to_le_bytes(),
                    0.0f32.to_le_bytes(),
                    0.0f32.to_le_bytes(),
                ]
                .concat(),
            );
            let read = self.taa_index;
            let write = 1 - read;
            let target = if write == 0 {
                self.taa_a_view.as_ref()
            } else {
                self.taa_b_view.as_ref()
            };
            if let (Some(bind), Some(target)) = (self.taa_binds[read].as_ref(), target) {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("dzog room taa pass"),
                    multiview_mask: None,
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: target,
                        resolve_target: None,
                        depth_slice: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                pass.set_pipeline(&self.taa_pipeline);
                pass.set_bind_group(0, bind, &[]);
                pass.draw(0..3, 0..1);
                self.taa_index = write;
            }
            // Edge reconstruction belongs after the accumulation: FXAA on the
            // supersampled result, not on each sample.
            let ldr_fxaa_flag: f32 = if scene.options.fxaa { 1.0 } else { 0.0 };
            queue.write_buffer(
                &self.ldr_fxaa_uniform,
                0,
                &[
                    (width as f32).to_le_bytes(),
                    (height as f32).to_le_bytes(),
                    ldr_fxaa_flag.to_le_bytes(),
                    scene.options.display_gain.max(0.0).to_le_bytes(),
                ]
                .concat(),
            );
            if rheo_env::var("DZOG_DISPLAY_DEBUG").is_ok() {
                eprintln!("display: ldr pass runs: {}", self.ldr_fxaa_binds[write].is_some());
            }
            if let Some(bind) = self.ldr_fxaa_binds[write].as_ref() {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("dzog room ldr fxaa pass"),
                    multiview_mask: None,
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view,
                        resolve_target: None,
                        depth_slice: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                pass.set_pipeline(&self.ldr_fxaa_pipeline);
                pass.set_bind_group(0, bind, &[]);
                pass.draw(0..3, 0..1);
            }
        }
        if !self.billboards.is_empty() {
            if let (Some(bind), Some(depth), Some(uniform), Some(vertices)) = (
                self.billboard_bind.as_ref(),
                self.gbuffer_depth_view.as_ref(),
                self.billboard_uniform.as_ref(),
                self.billboard_vertices.as_ref(),
            ) {
                let near = 0.05f32;
                let far = 100.0f32;
                let a = (far + near) / (far - near);
                let b = -2.0 * far * near / (far - near);
                let jx = -2.0 * jitter[0] / width as f32;
                let jy = 2.0 * jitter[1] / height as f32;
                let aspect = width as f32 / height as f32;
                let position = camera.position;
                let dot3 = |u: [f32; 3], v: [f32; 3]| {
                    u[0] * v[0] + u[1] * v[1] + u[2] * v[2]
                };
                let row0 = [
                    right[0] / (tan * aspect),
                    right[1] / (tan * aspect),
                    right[2] / (tan * aspect),
                    -dot3(position, right) / (tan * aspect) + jx,
                ];
                let row1 = [
                    up[0] / tan,
                    up[1] / tan,
                    up[2] / tan,
                    -dot3(position, up) / tan + jy,
                ];
                let row2 = [
                    a * forward[0],
                    a * forward[1],
                    a * forward[2],
                    b - a * dot3(position, forward),
                ];
                let row3 = [forward[0], forward[1], forward[2], -dot3(position, forward)];
                let mut matrix = [0f32; 16];
                for column in 0..4 {
                    matrix[column * 4] = row0[column];
                    matrix[column * 4 + 1] = row1[column];
                    matrix[column * 4 + 2] = row2[column];
                    matrix[column * 4 + 3] = row3[column];
                }
                queue.write_buffer(uniform, 0, bytemuck::cast_slice(&matrix));
                let (aw, ah) = self.billboard_atlas;
                let aw = aw.max(1) as f32;
                let ah = ah.max(1) as f32;
                let normalize = |v: [f32; 3]| {
                    let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-9);
                    [v[0] / n, v[1] / n, v[2] / n]
                };
                let cross = |u: [f32; 3], v: [f32; 3]| {
                    [
                        u[1] * v[2] - u[2] * v[1],
                        u[2] * v[0] - u[0] * v[2],
                        u[0] * v[1] - u[1] * v[0],
                    ]
                };
                let mut data: Vec<PresentationVertex> =
                    Vec::with_capacity(self.billboards.len() * 6);
                let mut v_offset = 0usize;
                for billboard in &self.billboards {
                    let sprite = &billboard.sprite;
                    let up_b = normalize(sprite.up);
                    let mut right_b = cross(up_b, forward);
                    if dot3(right_b, right_b) < 1.0e-8 {
                        right_b = right;
                    }
                    let right_b = normalize(right_b);
                    let half_w = 0.5 * sprite.width;
                    let half_h = 0.5 * sprite.height;
                    let center = [
                        sprite.position[0] + half_h * up_b[0],
                        sprite.position[1] + half_h * up_b[1],
                        sprite.position[2] + half_h * up_b[2],
                    ];
                    let tl = [
                        center[0] - right_b[0] * half_w + up_b[0] * half_h,
                        center[1] - right_b[1] * half_w + up_b[1] * half_h,
                        center[2] - right_b[2] * half_w + up_b[2] * half_h,
                    ];
                    let tr = [
                        center[0] + right_b[0] * half_w + up_b[0] * half_h,
                        center[1] + right_b[1] * half_w + up_b[1] * half_h,
                        center[2] + right_b[2] * half_w + up_b[2] * half_h,
                    ];
                    let bl = [
                        center[0] - right_b[0] * half_w - up_b[0] * half_h,
                        center[1] - right_b[1] * half_w - up_b[1] * half_h,
                        center[2] - right_b[2] * half_w - up_b[2] * half_h,
                    ];
                    let br = [
                        center[0] + right_b[0] * half_w - up_b[0] * half_h,
                        center[1] + right_b[1] * half_w - up_b[1] * half_h,
                        center[2] + right_b[2] * half_w - up_b[2] * half_h,
                    ];
                    let u0 = 0.0f32;
                    let u1 = sprite.width_px as f32 / aw;
                    let v0 = v_offset as f32 / ah;
                    let v1 = (v_offset + sprite.height_px.max(1)) as f32 / ah;
                    v_offset += sprite.height_px.max(1);
                    let alpha = billboard.alpha;
                    let mode = crate::presentation_transport::composition_code(billboard.composition);
                    for (p, u, v) in [
                        (tl, u0, v0),
                        (bl, u0, v1),
                        (br, u1, v1),
                        (tl, u0, v0),
                        (br, u1, v1),
                        (tr, u1, v0),
                    ] {
                        data.push(PresentationVertex {
                            position: [p[0], p[1], p[2], 1.0],
                            uv: [u, v],
                            alpha,
                            mode,
                        });
                    }
                }
                queue.write_buffer(vertices, 0, bytemuck::cast_slice(&data));
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("dzog billboard pass"),
                    multiview_mask: None,
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view,
                        resolve_target: None,
                        depth_slice: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: depth,
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Discard,
                        }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                pass.set_bind_group(0, bind, &[]);
                pass.set_vertex_buffer(0, vertices.slice(..));
                if rheo_env::var("DZOG_BILLBOARD_DEBUG").is_ok() {
                    eprintln!("billboard pass: draw {} vertices", self.billboard_vertex_count);
                }
                for (index, billboard) in self.billboards.iter().enumerate() {
                    let Some(pipeline) = self.billboard_pipelines
                        [composition_index(billboard.composition)]
                    .as_ref()
                    else {
                        continue;
                    };
                    pass.set_pipeline(pipeline);
                    let start = (index * 6) as u32;
                    pass.draw(start..start + 6, 0..1);
                }
            }
        }
        // Density composite: blend the march texture over the finished
        // primary render into the caller's view (last writer wins, so
        // carrier pixels are not re-filtered by post passes). When the
        // measured depth field is the primary surface, the coarse carrier
        // may not paint over it: a measured projection outranks a fused one.
        if self.density_cells.is_some() && !self.observed_depth {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("dzog room density composite"),
                multiview_mask: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.density_comp_pipeline);
            pass.set_bind_group(0, &self.density_bind, &[]);
            pass.draw(0..3, 0..1);
        }
        // Observer/UI screen layers: shared presentation transport, last in
        // the frame, no depth/GI/observed-page bindings. Observer radiance
        // never enters the world paths.
        if !self.screen_layers.is_empty() {
            if let (Some(bind), Some(vertices)) =
                (self.screen_bind.as_ref(), self.screen_vertices.as_ref())
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("dzog screen layer pass"),
                    multiview_mask: None,
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view,
                        resolve_target: None,
                        depth_slice: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                pass.set_bind_group(0, bind, &[]);
                pass.set_vertex_buffer(0, vertices.slice(..));
                for (index, layer) in self.screen_layers.iter().enumerate() {
                    let Some(pipeline) = self.screen_pipelines[composition_index(layer.composition)]
                        .as_ref()
                    else {
                        continue;
                    };
                    pass.set_pipeline(pipeline);
                    let start = (index * 6) as u32;
                    pass.draw(start..start + 6, 0..1);
                }
            }
        }
        queue.submit(Some(encoder.finish()));
        report.gi_updates = self.gi_updates;
        report.gi_dirty_bricks = self.gi_dirty_bricks;
        Ok(report)
    }
}

fn copy_texture_3d(
    encoder: &mut wgpu::CommandEncoder,
    source: &wgpu::Texture,
    target: &wgpu::Texture,
    dims: [usize; 3],
) {
    encoder.copy_texture_to_texture(
        wgpu::TexelCopyTextureInfo {
            texture: source,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyTextureInfo {
            texture: target,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::Extent3d {
            width: dims[0] as u32,
            height: dims[1] as u32,
            depth_or_array_layers: dims[2] as u32,
        },
    );
}

fn write_vec4(target: &mut [u8], values: [f32; 4]) {
    for (index, value) in values.iter().enumerate() {
        target[index * 4..index * 4 + 4].copy_from_slice(&value.to_le_bytes());
    }
}

/// Write one `Camera` uniform field at its generated Rust offset.
fn write_camera_vec4(bytes: &mut [u8], field: CameraField, values: [f32; 4]) {
    debug_assert!(bytes.len() >= CAMERA_BYTES);
    let at = field.offset();
    write_vec4(&mut bytes[at..at + 16], values);
}

/// The one 96-byte sphere record: six `vec4<f32>` fields, in WGSL order.
fn sphere_record(sphere: &Sphere) -> [u8; 96] {
    let mut bytes = [0u8; 96];
    write_vec4(
        &mut bytes[0..16],
        [
            sphere.center[0],
            sphere.center[1],
            sphere.center[2],
            sphere.radius,
        ],
    );
    write_vec4(
        &mut bytes[16..32],
        [
            sphere.material.albedo[0],
            sphere.material.albedo[1],
            sphere.material.albedo[2],
            sphere.material.emission,
        ],
    );
    write_vec4(
        &mut bytes[32..48],
        [
            sphere.material.transmission,
            sphere.material.ior,
            sphere.material.density,
            sphere.material.metallic,
        ],
    );
    write_vec4(
        &mut bytes[48..64],
        [
            sphere.material.absorption[0],
            sphere.material.absorption[1],
            sphere.material.absorption[2],
            sphere.material.roughness,
        ],
    );
    let (detail, axis, enabled) = match sphere.surface {
        Some(detail) => (
            [detail.amplitude, detail.frequency, detail.phase],
            detail.axis,
            1.0,
        ),
        None => ([0.0; 3], [0.0; 3], 0.0),
    };
    write_vec4(
        &mut bytes[64..80],
        [detail[0], detail[1], detail[2], enabled],
    );
    write_vec4(
        &mut bytes[80..96],
        [axis[0], axis[1], axis[2], sphere.material.dispersion],
    );
    bytes
}

#[cfg(test)]
#[path = "room_tests/tests.rs"]
mod tests;

#[cfg(test)]
#[path = "room_tests/occluder_tests.rs"]
mod occluder_tests;

#[cfg(test)]
#[path = "room_tests/gi_tests.rs"]
mod gi_tests;

#[cfg(test)]
#[path = "room_tests/section_primitive_tests.rs"]
mod section_primitive_tests;

#[cfg(test)]
#[path = "room_tests/gi_readback_tests.rs"]
mod gi_readback_tests;

#[cfg(test)]
#[path = "room_tests/shadow_slot_tests.rs"]
mod shadow_slot_tests;

/// IEEE 754 binary16 -> f32 (the density texture is Rgba16Float).
fn half_to_f32(bits: u16) -> f32 {
    let sign = (bits >> 15) & 1;
    let exponent = (bits >> 10) & 0x1f;
    let mantissa = bits & 0x3ff;
    let value = if exponent == 0 {
        (mantissa as f32) * 2f32.powi(-24)
    } else if exponent == 31 {
        if mantissa == 0 { f32::INFINITY } else { f32::NAN }
    } else {
        (1.0 + mantissa as f32 / 1024.0) * 2f32.powi(exponent as i32 - 15)
    };
    if sign == 1 { -value } else { value }
}

#[cfg(test)]
#[path = "room_tests/provenance_sentinel_tests.rs"]
mod provenance_sentinel_tests;

#[cfg(test)]
#[path = "room_tests/architecture_closure_tests.rs"]
mod architecture_closure_tests;

#[cfg(test)]
#[path = "room_tests/surface_form_tests.rs"]
mod surface_form_tests;

#[cfg(test)]
#[path = "room_tests/carrier_registry_tests.rs"]
mod carrier_registry_tests;

#[cfg(test)]
#[path = "room_tests/presentation_transport_tests.rs"]
mod presentation_transport_tests;


#[cfg(test)]
#[path = "room_tests/gi_light_order_tests.rs"]
mod gi_light_order_tests;
