//! One shared bundle/scene runtime for headless `play.rs` and interactive
//! `play_window.rs`. The decoders and loaders here are pure and deterministic:
//! geometry, depth, density, support, route inputs and the frame clock have one
//! authority on both paths.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use rheo_bundle::read_section;
use rheo_dzog::implicate::ImplicateSeed;
use rheo_dzog::observed_world::{OBSERVED_WORLD_SECTION, ObservedWorld};
use rheo_dzog::process::ProcessClock;
use rheo_dzog::unfoldment::{RouteReport, RouteWalkWaypoint, UnfoldOptions as WindowOptions};
use rheo_dzog_render::room::{
    ObservedGeometry, ObservedNode, ObservedTriangle, RoomRenderer, RoomScene,
};
use serde_json::Value;

use crate::config::{CarrierConfig, DensityConfig, RenderConfig, ResolvedConfig, RunConfig};
use crate::nav::FieldSupport;
use crate::play::{FieldTextureUpload, ObservedField, ObservedView};

pub const GI_DIMS: [usize; 3] = [24, 18, 36];
pub const OPTICS_DIMS: [usize; 3] = [4, 4, 4];
pub const SCATTER_DIMS: [usize; 3] = [32, 24, 32];
pub const LOCAL_DIMS: [usize; 3] = [4, 4, 4];
pub const DEFAULT_WALK_CELL: f32 = 0.8;
pub const DEFAULT_FPS: f32 = 30.0;
pub const DEFAULT_WALK_SPEED: f32 = 2.0;
pub const SCENE_WALK_SPEED_SCALE: f32 = 1.4;
pub const DEFAULT_STREAM_STEP: f32 = 6.0;
pub const WINDOW_STREAM_STEP: f32 = 8.0;

/// Distance from the first certified view where the observed leaf gives way
/// to the labelled inferred continuation. The depth carrier supplies the
/// continuous handoff; no alpha double exposure is applied.
pub const OBSERVED_HANDOFF_END_M: f32 = 0.50;
/// Distance before the observed envelope over which the aligned observed and
/// inferred carriers cross-dissolve, avoiding a hard pop at the boundary.
pub const OBSERVED_HANDOFF_TRANSITION_M: f32 = 0.30;
/// Frames over which a fast walk that skipped the distance transition still
/// fades the last observed frame into the inferred carrier.
pub const OBSERVED_HANDOFF_AFTERGLOW_FRAMES: u8 = 4;
/// A strongly planar sheet capture (robust depth spread <= 5% of median depth)
/// switches carrier from an exact planar observation to the inferred world; a
/// longer bounded fade keeps the planar handoff smooth on a shared clock.
pub const OBSERVED_HANDOFF_PLANAR_AFTERGLOW_FRAMES: u8 = 12;
/// Maximum `(p95 - p05) / p50` depth spread for an observed planar chart.
/// Measured monocular depth on 2D pixel-art captures carries up to ~9%
/// mid-quantile bias (SMB3 0.092, Pac-Man 0.029) while 3D observed rooms are
/// far above 1.0 (Q2 12.57, Doom 1.37). Below this bound the observed surface
/// is an intrinsic 2D chart, not a 3D room shell.
pub const PLANAR_SHEET_DEPTH_SPREAD_MAX: f32 = 0.12;

/// Afterglow length for a handoff on the shared clock.
pub fn observed_handoff_afterglow_frames(planar_sheet: bool) -> u8 {
    if planar_sheet {
        OBSERVED_HANDOFF_PLANAR_AFTERGLOW_FRAMES
    } else {
        OBSERVED_HANDOFF_AFTERGLOW_FRAMES
    }
}

/// Weight of the last observed frame during a sub-frame handoff crossing.
/// `remaining` counts down from `total`; weights step linearly from
/// `(total - 1) / total` to 0 over `total` shared-clock frames.
pub fn observed_handoff_afterglow_weight(remaining: u8, total: u8) -> f32 {
    if remaining <= 1 || total <= 1 {
        0.0
    } else {
        (remaining as f32 - 1.0) / total as f32
    }
}



/// Shared observed→inferred handoff state for headless and window adapters.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ObservedHandoff {
    pub moved_distance: f32,
    pub hidden: bool,
    pub transition: f32,
    pub playback: bool,
}

/// Measured observed envelope: the farthest certified view from the first
/// view. A static capture has zero baseline and falls back to the near-view
/// pocket; a multi-view capture keeps observed evidence across its measured
/// view baseline before handing off to the inferred continuation.
pub fn observed_view_radius(views: &[ObservedView]) -> f32 {
    let Some(first) = views.first() else {
        return 0.0;
    };
    views
        .iter()
        .map(|view| {
            let dx = view.position[0] - first.position[0];
            let dy = view.position[1] - first.position[1];
            let dz = view.position[2] - first.position[2];
            (dx * dx + dy * dy + dz * dz).sqrt()
        })
        .fold(0.0f32, f32::max)
}

/// One handoff law: observed evidence is withheld once the camera leaves the
/// certified observed envelope, unless the run is explicit observed playback or
/// the flat-depth capture has no 3-D continuation. `transition` stays zero:
/// double exposure is forbidden, the depth carrier is the continuous handoff.
pub fn observed_handoff(
    moved_distance: f32,
    observed_inferred_world: bool,
    observed_playback: bool,
    inferred_start: bool,
    flat_depth: bool,
    observed_envelope_m: f32,
) -> ObservedHandoff {
    let envelope = observed_envelope_m.max(OBSERVED_HANDOFF_END_M);
    let hidden = !observed_playback
        && observed_inferred_world
        && (moved_distance >= envelope
            || inferred_start
            || (flat_depth && moved_distance > 0.001));
    let transition_start = (envelope - OBSERVED_HANDOFF_TRANSITION_M).max(0.0);
    let transition = if !observed_playback
        && observed_inferred_world
        && !hidden
        && !flat_depth
        && !inferred_start
        && moved_distance > transition_start
        && envelope > transition_start
    {
        ((moved_distance - transition_start) / (envelope - transition_start))
            .clamp(0.0, 1.0)
    } else {
        0.0
    };
    ObservedHandoff {
        moved_distance,
        hidden,
        transition,
        playback: observed_playback,
    }
}
/// Measured observed-vs-inferred reporting for a run: frame share derived
/// from the shared handoff state and surface share from carrier provenance.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ObservedShare {
    pub views: usize,
    pub source_frames: usize,
    pub observed_span_m: f32,
    pub observed_frames: usize,
    pub inferred_frames: usize,
    pub observed_frame_share: f32,
    pub observed_surfaces: usize,
    pub inferred_surfaces: usize,
    pub observed_surface_share: f32,
}

/// Build one observed-vs-inferred share summary; zero denominators report 0.
pub fn observed_share_summary(
    views: usize,
    source_frames: usize,
    observed_span_m: f32,
    observed_frames: usize,
    inferred_frames: usize,
    observed_surfaces: usize,
    inferred_surfaces: usize,
) -> ObservedShare {
    let frame_total = observed_frames + inferred_frames;
    let observed_frame_share = if frame_total > 0 {
        observed_frames as f32 / frame_total as f32
    } else {
        0.0
    };
    let surface_total = observed_surfaces + inferred_surfaces;
    let observed_surface_share = if surface_total > 0 {
        observed_surfaces as f32 / surface_total as f32
    } else {
        0.0
    };
    ObservedShare {
        views,
        source_frames,
        observed_span_m: if observed_span_m.is_finite() {
            observed_span_m.max(0.0)
        } else {
            0.0
        },
        observed_frames,
        inferred_frames,
        observed_frame_share,
        observed_surfaces,
        inferred_surfaces,
        observed_surface_share,
    }
}

pub const FIELD_COMPLEX_RADIUS: f32 = 16.0;
pub const FIELD_COMPLEX_BOUNCES: usize = 24;

/// The single frame clock. Source playback, walk cadence, streaming advance
/// and window input all advance by one fixed step per frame, so a fixed seed
/// and frame count produce bit-identical poses on headless and window paths.
#[derive(Clone, Debug)]
pub struct FrameClock {
    step: f32,
    frame: u64,
}

impl FrameClock {
    pub fn new(fps: f32) -> Self {
        let fps = if fps.is_finite() && fps > 0.0 { fps } else { DEFAULT_FPS };
        Self { step: 1.0 / fps, frame: 0 }
    }

    pub fn with_step(step: f32) -> Self {
        let step = if step.is_finite() && step > 0.0 { step } else { 1.0 / DEFAULT_FPS };
        Self { step, frame: 0 }
    }

    pub fn dt(&self) -> f32 {
        self.step
    }

    pub fn fps(&self) -> f32 {
        1.0 / self.step
    }

    pub fn frame(&self) -> u64 {
        self.frame
    }

    pub fn time(&self) -> f32 {
        self.frame as f32 * self.step
    }

    /// Advance one frame and return its deterministic `dt`.
    pub fn advance(&mut self) -> f32 {
        self.frame += 1;
        self.step
    }
}

/// Typed render grid dimensions with the shared default constants. Legacy
/// `RHEO_DIMS_<name>` parsing lives only in the config compatibility layer.
pub fn render_dims_for(
    render: &RenderConfig,
) -> ([usize; 3], [usize; 3], [usize; 3], [usize; 3]) {
    (
        render.gi_dims.unwrap_or(GI_DIMS),
        render.optics_dims.unwrap_or(OPTICS_DIMS),
        render.scatter_dims.unwrap_or(SCATTER_DIMS),
        render.local_dims.unwrap_or(LOCAL_DIMS),
    )
}

/// Default grid dimensions without consulting the environment. Callers with a
/// resolved config use `render_dims_for`.
pub fn render_dims() -> ([usize; 3], [usize; 3], [usize; 3], [usize; 3]) {
    (GI_DIMS, OPTICS_DIMS, SCATTER_DIMS, LOCAL_DIMS)
}

/// DDENS1/DDENS2 decoded once for the renderer, walk support and collision.
#[derive(Clone, Debug, PartialEq)]
pub struct DensityGrid {
    pub dims: [usize; 3],
    /// Interleaved RGBA per cell (linear RGB radiance + occupancy).
    pub data: Vec<f32>,
    pub lo: [f32; 3],
    pub voxel: f32,
    /// `None` for DDENS1 (volumetric default); explicit for DDENS2 (negative =
    /// surface mode).
    pub stored_gain: Option<f32>,
}

impl DensityGrid {
    pub fn cell_count(&self) -> usize {
        self.dims[0] * self.dims[1] * self.dims[2]
    }

    pub fn grid_dims(&self) -> [u32; 3] {
        [self.dims[0] as u32, self.dims[1] as u32, self.dims[2] as u32]
    }

    /// The stored carrier gain: DDENS1 defaults volumetric (1.2); DDENS2
    /// carries its own signed surface/volumetric value.
    pub fn gain(&self) -> f32 {
        self.stored_gain.unwrap_or(1.2)
    }

    pub fn gain_with(&self, override_gain: Option<f32>) -> f32 {
        override_gain.or(self.stored_gain).unwrap_or(1.2)
    }

    pub fn gain_from(&self, config: &DensityConfig) -> f32 {
        self.gain_with(config.gain)
    }

    /// Occupancy channel only (one f32 per cell), for camera collision.
    pub fn occupancy(&self) -> Vec<f32> {
        self.data.chunks_exact(4).map(|cell| cell[3]).collect()
    }

    pub fn occupied_at(&self, pos: [f32; 3]) -> bool {
        let idx = [
            ((pos[0] - self.lo[0]) / self.voxel).floor() as i64,
            ((pos[1] - self.lo[1]) / self.voxel).floor() as i64,
            ((pos[2] - self.lo[2]) / self.voxel).floor() as i64,
        ];
        if idx
            .iter()
            .zip(self.dims.iter())
            .any(|(i, d)| *i < 0 || *i >= *d as i64)
        {
            return false;
        }
        let k = idx[0] as usize
            + self.dims[0] * (idx[1] as usize + self.dims[1] * idx[2] as usize);
        self.data[k * 4 + 3] > 8.0
    }

    pub fn upload(
        &self,
        renderer: &mut RoomRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        label: &str,
        config: &DensityConfig,
    ) {
        let gain = self.gain_from(config);
        self.upload_with_gain(renderer, device, queue, label, gain);
    }

    pub fn upload_with_gain(
        &self,
        renderer: &mut RoomRenderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        label: &str,
        gain: f32,
    ) {
        renderer.set_density_grid(
            device,
            queue,
            self.data.clone(),
            self.lo,
            self.grid_dims(),
            self.voxel,
            gain,
        );
        eprintln!(
            "{label}: density grid set ({:?}, voxel {:.3}, gain {:.2})",
            self.grid_dims(),
            self.voxel,
            gain
        );
    }
}

/// Decode a `DDENS1` or `DDENS2` density section. Rejects truncated or corrupt
/// payloads: zero/overflowing dimensions, non-positive voxel, non-finite header
/// values, and short cell blocks are all errors.
pub fn decode_density(raw: &[u8]) -> Result<DensityGrid, String> {
    if raw.len() < 34 {
        return Err(format!("density: truncated header ({} bytes)", raw.len()));
    }
    let version = match &raw[..6] {
        b"DDENS1" => 1,
        b"DDENS2" => 2,
        _ => return Err("density: bad magic".into()),
    };
    let u32at = |o: usize| u32::from_le_bytes([raw[o], raw[o + 1], raw[o + 2], raw[o + 3]]);
    let f32at = |o: usize| f32::from_le_bytes([raw[o], raw[o + 1], raw[o + 2], raw[o + 3]]);
    let dims32 = [u32at(6), u32at(10), u32at(14)];
    if dims32.contains(&0) {
        return Err(format!("density: zero dimension {dims32:?}"));
    }
    let dims = [dims32[0] as usize, dims32[1] as usize, dims32[2] as usize];
    let n = dims32
        .iter()
        .try_fold(1usize, |acc, dim| acc.checked_mul(*dim as usize))
        .ok_or_else(|| format!("density: dimension overflow {dims32:?}"))?;
    let lo = [f32at(18), f32at(22), f32at(26)];
    let voxel = f32at(30);
    if !lo.iter().all(|value| value.is_finite()) || !voxel.is_finite() || voxel <= 0.0 {
        return Err(format!("density: invalid header lo {lo:?} voxel {voxel}"));
    }
    let (offset, stored_gain) = if version == 2 {
        if raw.len() < 38 {
            return Err("density: truncated DDENS2 gain".into());
        }
        let gain = f32at(34);
        if !gain.is_finite() {
            return Err(format!("density: non-finite gain {gain}"));
        }
        (38usize, Some(gain))
    } else {
        (34usize, None)
    };
    let cells_bytes = n
        .checked_mul(16)
        .ok_or_else(|| format!("density: cell block overflow {dims:?}"))?;
    let end = offset
        .checked_add(cells_bytes)
        .ok_or_else(|| format!("density: cell block overflow {dims:?}"))?;
    if raw.len() < end {
        return Err(format!(
            "density: truncated cells ({} needed, {} present)",
            end,
            raw.len()
        ));
    }
    let data: Vec<f32> = raw[offset..end]
        .chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect();
    if data.iter().any(|value| !value.is_finite()) {
        return Err("density: non-finite cell value".into());
    }
    Ok(DensityGrid {
        dims,
        data,
        lo,
        voxel,
        stored_gain,
    })
}

pub fn load_bundle_density(bundle: &Path) -> Option<DensityGrid> {
    let bytes = std::fs::read(bundle).ok()?;
    let raw = read_section(&bytes, "evidence/density").ok()?;
    match decode_density(&raw) {
        Ok(grid) => Some(grid),
        Err(error) => {
            eprintln!("density section: {error}");
            None
        }
    }
}

/// Whether a carrier table is present, or why the legacy format cannot supply
/// it. Kept beside the decoded geometry so empty tables are explicit records,
/// never silent omissions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TableState {
    Present,
    Unsupported(&'static str),
    Refused(&'static str),
}

impl TableState {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Present => "present",
            Self::Unsupported(reason) | Self::Refused(reason) => reason,
        }
    }
}

/// Decoded mesh carrier plus explicit compatibility labels for the tables the
/// legacy wire format does or does not carry.
#[derive(Clone, Debug, PartialEq)]
pub struct MeshCarrier {
    pub format: &'static str,
    pub geometry: ObservedGeometry,
    pub lightmaps: TableState,
    pub textures: TableState,
    pub material_textures: TableState,
    pub synthetic: TableState,
    /// DMESH4 per-triangle provenance bytes decoded into (observed, inferred).
    pub inferred_triangles: usize,
}

impl MeshCarrier {
    pub fn geometry_digest(&self) -> String {
        mesh_digest(&self.geometry)
    }
}

fn no_textures(format: &str) -> &'static str {
    match format {
        "DMESH1" | "DMESH2" => "DMESH1/2 carry one albedo/atlas, no texture table",
        "DMESH3" => "DMESH3 carries per-vertex colour, no texture table",
        _ => "DMESH4 carries per-vertex colour, no texture table",
    }
}

fn no_material_maps(format: &str) -> &'static str {
    match format {
        "DMESH1" | "DMESH2" => "DMESH1/2 carry one albedo/atlas, no material map",
        "DMESH3" => "DMESH3 carries per-vertex colour, no material map",
        _ => "DMESH4 carries per-vertex colour, no material map",
    }
}

fn no_synthetic(format: &str) -> &'static str {
    match format {
        "DMESH1" | "DMESH2" => "DMESH1/2 carry no synthetic material records",
        "DMESH3" => "DMESH3 carries no synthetic material records",
        _ => "DMESH4 carries provenance/vertex colour, no synthetic material records",
    }
}

fn decode_dmesh1(raw: &[u8]) -> Result<MeshCarrier, String> {
    if raw.len() < 10 {
        return Err(format!("DMESH1: truncated header ({} bytes)", raw.len()));
    }
    let count = u32::from_le_bytes([raw[6], raw[7], raw[8], raw[9]]) as usize;
    let bytes = count
        .checked_mul(48)
        .ok_or_else(|| format!("DMESH1: triangle count overflow {count}"))?;
    let plain_len = 10usize
        .checked_add(bytes)
        .ok_or_else(|| format!("DMESH1: length overflow {count}"))?;
    let atlas_len = plain_len
        .checked_add(128 * 128 * 4)
        .ok_or_else(|| format!("DMESH1: atlas length overflow {count}"))?;
    let (atlas, base) = if raw.len() == atlas_len {
        (Some(raw[10..10 + 128 * 128 * 4].to_vec()), 10 + 128 * 128 * 4)
    } else if raw.len() == plain_len {
        (None, 10)
    } else {
        return Err(format!(
            "DMESH1: length {} matches neither plain {plain_len} nor atlas {atlas_len}",
            raw.len()
        ));
    };
    let mut tris: Vec<ObservedTriangle> = Vec::with_capacity(count);
    for i in 0..count {
        let o = base + i * 48;
        let f = |k: usize| {
            f32::from_le_bytes([
                raw[o + 4 * k],
                raw[o + 4 * k + 1],
                raw[o + 4 * k + 2],
                raw[o + 4 * k + 3],
            ])
        };
        let (p0, p1, p2) = ([f(0), f(1), f(2)], [f(3), f(4), f(5)], [f(6), f(7), f(8)]);
        if [p0, p1, p2].iter().flatten().any(|value| !value.is_finite()) {
            return Err(format!("DMESH1: non-finite triangle {i}"));
        }
        let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
        let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
        let n = [
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ];
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1.0e-12);
        tris.push(ObservedTriangle {
            p0: [p0[0], p0[1], p0[2], 0.0],
            p1: [p1[0], p1[1], p1[2], 0.0],
            p2: [p2[0], p2[1], p2[2], -1.0],
            normal: [n[0] / len, n[1] / len, n[2] / len, -1.0],
            albedo: [f(9), f(10), f(11), 0.0],
            uv0: {
                let az = (n[2] / len).atan2(n[0] / len) / (2.0 * std::f32::consts::PI) + 0.5;
                let el = (n[1] / len).clamp(-1.0, 1.0).asin() / std::f32::consts::PI + 0.5;
                [az, el, 0.0, 0.0]
            },
            uv1: [0.0; 4],
            uv2: [0.0; 4],
            corner_normals: [[0.0; 4]; 3],
        });
    }
    rheo_dzog_render::room::smooth_observed_normals(&mut tris);
    let (ordered, nodes) = build_bvh(&tris, None);
    let lightmaps = match atlas {
        Some(atlas) => {
            // Decoded and carried; triangles keep page -1 so the measured
            // page-0 wiring control stays unchanged (ledger 9.02).
            vec![atlas]
        }
        None => Vec::new(),
    };
    let lightmaps_state = if lightmaps.is_empty() {
        TableState::Unsupported("DMESH1 plain carries no lightmap atlas")
    } else {
        TableState::Present
    };
    Ok(MeshCarrier {
        format: "DMESH1",
        geometry: ObservedGeometry {
            triangles: Arc::new(ordered),
            vertex_indices: Arc::new(Vec::new()),
            nodes: Arc::new(nodes),
            lightmaps: Arc::new(lightmaps),
            caustic: Arc::new(Vec::new()),
            page_roots: Vec::new(),
            page_tri_base: Vec::new(),
            page_tri_count: Vec::new(),
            page_resident: Vec::new(),
            base_page: false,
            generation: 0,
            geometry_generation: 1,
            textures: Arc::new(Vec::new()),
            texture_hash: 0,
            material_textures: Arc::new(Vec::new()),
            synthetic: Arc::new(Vec::new()),
        },
        lightmaps: lightmaps_state,
        textures: TableState::Unsupported(no_textures("DMESH1")),
        material_textures: TableState::Unsupported(no_material_maps("DMESH1")),
        synthetic: TableState::Unsupported(no_synthetic("DMESH1")),
        inferred_triangles: 0,
    })
}

fn decode_dmesh2(raw: &[u8]) -> Result<MeshCarrier, String> {
    const HEADER: usize = 14 + 24 + 128 * 128 * 4;
    if raw.len() < HEADER {
        return Err(format!(
            "DMESH2: truncated header/atlas ({} bytes, need {HEADER})",
            raw.len()
        ));
    }
    let vcount = u32::from_le_bytes([raw[6], raw[7], raw[8], raw[9]]) as usize;
    let tcount = u32::from_le_bytes([raw[10], raw[11], raw[12], raw[13]]) as usize;
    for chunk in raw[14..38].chunks_exact(4) {
        let value = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        if !value.is_finite() {
            return Err("DMESH2: non-finite bounds".into());
        }
    }
    let vbytes = vcount
        .checked_mul(20)
        .ok_or_else(|| format!("DMESH2: vertex count overflow {vcount}"))?;
    let ibytes = tcount
        .checked_mul(12)
        .ok_or_else(|| format!("DMESH2: triangle count overflow {tcount}"))?;
    let need = HEADER
        .checked_add(vbytes)
        .and_then(|v| v.checked_add(ibytes))
        .ok_or_else(|| format!("DMESH2: size overflow {vcount}x{tcount}"))?;
    if raw.len() < need {
        return Err(format!(
            "DMESH2: truncated ({need} bytes needed, {} present)",
            raw.len()
        ));
    }
    let vbase = HEADER;
    let ibase = vbase + vbytes;
    let fv = |o: usize, k: usize| {
        f32::from_le_bytes([
            raw[o + 4 * k],
            raw[o + 4 * k + 1],
            raw[o + 4 * k + 2],
            raw[o + 4 * k + 3],
        ])
    };
    let fu = |o: usize, k: usize| {
        u32::from_le_bytes([
            raw[o + 4 * k],
            raw[o + 4 * k + 1],
            raw[o + 4 * k + 2],
            raw[o + 4 * k + 3],
        ]) as usize
    };
    let atlas = raw[14 + 24..HEADER].to_vec();
    let mut verts: Vec<([f32; 3], [f32; 2])> = Vec::with_capacity(vcount);
    for i in 0..vcount {
        let o = vbase + i * 20;
        let p = [fv(o, 0), fv(o, 1), fv(o, 2)];
        if !p.iter().all(|value| value.is_finite()) {
            return Err(format!("DMESH2: non-finite vertex {i}"));
        }
        verts.push((p, [fv(o, 3), fv(o, 4)]));
    }
    let mut tris: Vec<ObservedTriangle> = Vec::with_capacity(tcount);
    for i in 0..tcount {
        let o = ibase + i * 12;
        let (ia, ib, ic) = (fu(o, 0), fu(o, 1), fu(o, 2));
        if ia >= vcount || ib >= vcount || ic >= vcount {
            return Err(format!(
                "DMESH2: triangle {i} index ({ia},{ib},{ic}) out of range {vcount}"
            ));
        }
        let (p0, uv0) = verts[ia];
        let (p1, uv1) = verts[ib];
        let (p2, uv2) = verts[ic];
        let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
        let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
        let n = [
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ];
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1.0e-12);
        tris.push(ObservedTriangle {
            p0: [p0[0], p0[1], p0[2], 0.0],
            p1: [p1[0], p1[1], p1[2], 0.0],
            p2: [p2[0], p2[1], p2[2], -1.0],
            normal: [n[0] / len, n[1] / len, n[2] / len, -1.0],
            albedo: [1.0, 1.0, 1.0, 0.0],
            uv0: [uv0[0], uv0[1], 0.0, 0.0],
            uv1: [uv1[0], uv1[1], 0.0, 0.0],
            uv2: [uv2[0], uv2[1], 0.0, 0.0],
            corner_normals: [[0.0; 4]; 3],
        });
    }
    rheo_dzog_render::room::smooth_observed_normals(&mut tris);
    let (ordered, nodes) = build_bvh(&tris, None);
    Ok(MeshCarrier {
        format: "DMESH2",
        geometry: ObservedGeometry {
            triangles: Arc::new(ordered),
            vertex_indices: Arc::new(Vec::new()),
            nodes: Arc::new(nodes),
            // The baked atlas is decoded and carried; triangles keep page -1
            // (page-0 binding measured worse, ledger 9.03).
            lightmaps: Arc::new(vec![atlas]),
            caustic: Arc::new(Vec::new()),
            page_roots: Vec::new(),
            page_tri_base: Vec::new(),
            page_tri_count: Vec::new(),
            page_resident: Vec::new(),
            base_page: false,
            generation: 0,
            geometry_generation: 1,
            textures: Arc::new(Vec::new()),
            texture_hash: 0,
            material_textures: Arc::new(Vec::new()),
            synthetic: Arc::new(Vec::new()),
        },
        lightmaps: TableState::Present,
        textures: TableState::Unsupported(no_textures("DMESH2")),
        material_textures: TableState::Unsupported(no_material_maps("DMESH2")),
        synthetic: TableState::Unsupported(no_synthetic("DMESH2")),
        inferred_triangles: 0,
    })
}

fn decode_dmesh34(raw: &[u8]) -> Result<MeshCarrier, String> {
    let format = if &raw[..6] == b"DMESH4" { "DMESH4" } else { "DMESH3" };
    if raw.len() < 14 {
        return Err(format!("{format}: truncated header ({} bytes)", raw.len()));
    }
    let vcount = u32::from_le_bytes([raw[6], raw[7], raw[8], raw[9]]) as usize;
    let tcount = u32::from_le_bytes([raw[10], raw[11], raw[12], raw[13]]) as usize;
    let vbytes = vcount
        .checked_mul(36)
        .ok_or_else(|| format!("{format}: vertex count overflow {vcount}"))?;
    let ibytes = tcount
        .checked_mul(12)
        .ok_or_else(|| format!("{format}: triangle count overflow {tcount}"))?;
    let flag_bytes = if format == "DMESH4" { tcount } else { 0 };
    let need = 14usize
        .checked_add(vbytes)
        .and_then(|v| v.checked_add(ibytes))
        .and_then(|v| v.checked_add(flag_bytes))
        .ok_or_else(|| format!("{format}: size overflow {vcount}x{tcount}"))?;
    if raw.len() < need {
        return Err(format!(
            "{format}: truncated ({need} bytes needed, {} present)",
            raw.len()
        ));
    }
    let fv = |o: usize, k: usize| {
        f32::from_le_bytes([
            raw[o + 4 * k],
            raw[o + 4 * k + 1],
            raw[o + 4 * k + 2],
            raw[o + 4 * k + 3],
        ])
    };
    let fu = |o: usize, k: usize| {
        u32::from_le_bytes([
            raw[o + 4 * k],
            raw[o + 4 * k + 1],
            raw[o + 4 * k + 2],
            raw[o + 4 * k + 3],
        ]) as usize
    };
    let mut verts: Vec<([f32; 3], [f32; 3], [f32; 3])> = Vec::with_capacity(vcount);
    for i in 0..vcount {
        let o = 14 + i * 36;
        let v = (
            [fv(o, 0), fv(o, 1), fv(o, 2)],
            [fv(o, 3), fv(o, 4), fv(o, 5)],
            [fv(o, 6), fv(o, 7), fv(o, 8)],
        );
        if !v.0.iter().all(|value| value.is_finite()) {
            return Err(format!("{format}: non-finite vertex {i}"));
        }
        verts.push(v);
    }
    let ibase = 14 + vbytes;
    let flag_base = ibase + ibytes;
    let inferred = |i: usize| -> bool {
        flag_bytes > 0 && raw[flag_base + i] != 0
    };
    let mut tris: Vec<ObservedTriangle> = Vec::with_capacity(tcount);
    let mut inferred_count = 0usize;
    for i in 0..tcount {
        let o = ibase + i * 12;
        let (ia, ib, ic) = (fu(o, 0), fu(o, 1), fu(o, 2));
        if ia >= vcount || ib >= vcount || ic >= vcount {
            return Err(format!(
                "{format}: triangle {i} index ({ia},{ib},{ic}) out of range {vcount}"
            ));
        }
        let (p0, c0, n0) = verts[ia];
        let (p1, c1, n1) = verts[ib];
        let (p2, c2, n2) = verts[ic];
        let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
        let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
        let n = [
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ];
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1.0e-12);
        let is_inferred = inferred(i);
        if is_inferred {
            inferred_count += 1;
        }
        tris.push(ObservedTriangle {
            p0: [p0[0], p0[1], p0[2], 0.0],
            p1: [p1[0], p1[1], p1[2], 0.0],
            p2: [p2[0], p2[1], p2[2], if is_inferred { -3.0 } else { -1.0 }],
            normal: [
                n[0] / len,
                n[1] / len,
                n[2] / len,
                if is_inferred { -4100.0 } else { -1.0 },
            ],
            albedo: [
                (c0[0] + c1[0] + c2[0]) / 3.0,
                (c0[1] + c1[1] + c2[1]) / 3.0,
                (c0[2] + c1[2] + c2[2]) / 3.0,
                0.0,
            ],
            uv0: {
                let az = (n[2] / len).atan2(n[0] / len) / (2.0 * std::f32::consts::PI) + 0.5;
                let el = (n[1] / len).clamp(-1.0, 1.0).asin() / std::f32::consts::PI + 0.5;
                [az, el, 0.0, 0.0]
            },
            uv1: [0.0; 4],
            uv2: [0.0; 4],
            corner_normals: [
                [n0[0], n0[1], n0[2], 1.0],
                [n1[0], n1[1], n1[2], 1.0],
                [n2[0], n2[1], n2[2], 1.0],
            ],
        });
    }
    let cents: Vec<[f32; 3]> = tris
        .iter()
        .map(|t| {
            [
                (t.p0[0] + t.p1[0] + t.p2[0]) / 3.0,
                (t.p0[1] + t.p1[1] + t.p2[1]) / 3.0,
                (t.p0[2] + t.p1[2] + t.p2[2]) / 3.0,
            ]
        })
        .collect();
    let (ordered, nodes) = build_bvh(&tris, Some(&cents));
    Ok(MeshCarrier {
        format,
        geometry: ObservedGeometry {
            triangles: Arc::new(ordered),
            vertex_indices: Arc::new(Vec::new()),
            nodes: Arc::new(nodes),
            lightmaps: Arc::new(Vec::new()),
            caustic: Arc::new(Vec::new()),
            page_roots: Vec::new(),
            page_tri_base: Vec::new(),
            page_tri_count: Vec::new(),
            page_resident: Vec::new(),
            base_page: false,
            generation: 0,
            geometry_generation: 1,
            textures: Arc::new(Vec::new()),
            texture_hash: 0,
            material_textures: Arc::new(Vec::new()),
            synthetic: Arc::new(Vec::new()),
        },
        lightmaps: TableState::Unsupported("DMESH3/4 carry vertex colour, no lightmap atlas"),
        textures: TableState::Unsupported(no_textures(format)),
        material_textures: TableState::Unsupported(no_material_maps(format)),
        synthetic: TableState::Unsupported(no_synthetic(format)),
        inferred_triangles: inferred_count,
    })
}

fn build_bvh(
    tris: &[ObservedTriangle],
    cents: Option<&[[f32; 3]]>,
) -> (Vec<ObservedTriangle>, Vec<ObservedNode>) {
    if tris.is_empty() {
        return (Vec::new(), Vec::new());
    }
    fn bounds(t: &ObservedTriangle) -> ([f32; 3], [f32; 3]) {
        let mut lo = [f32::INFINITY; 3];
        let mut hi = [f32::NEG_INFINITY; 3];
        for p in [t.p0, t.p1, t.p2] {
            for a in 0..3 {
                lo[a] = lo[a].min(p[a]);
                hi[a] = hi[a].max(p[a]);
            }
        }
        (lo, hi)
    }
    let centroid = |i: usize| -> [f32; 3] {
        match cents {
            Some(c) => c[i],
            None => {
                let (a, b) = bounds(&tris[i]);
                [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5, (a[2] + b[2]) * 0.5]
            }
        }
    };
    let mut order: Vec<u32> = (0..tris.len() as u32).collect();
    let mut nodes: Vec<ObservedNode> = Vec::new();
    fn build(
        tris: &[ObservedTriangle],
        centroid: &dyn Fn(usize) -> [f32; 3],
        order: &mut [u32],
        nodes: &mut Vec<ObservedNode>,
        depth: u32,
    ) -> u32 {
        let index = nodes.len() as u32;
        nodes.push(ObservedNode {
            min: [0.0; 4],
            max: [0.0; 4],
            first: 0,
            right: 0,
            count: 0,
            pad: 0,
        });
        let mut lo = [f32::INFINITY; 3];
        let mut hi = [f32::NEG_INFINITY; 3];
        let mut clo = [f32::INFINITY; 3];
        let mut chi = [f32::NEG_INFINITY; 3];
        for &ti in order.iter() {
            let (a, b) = bounds(&tris[ti as usize]);
            let c = centroid(ti as usize);
            for ax in 0..3 {
                lo[ax] = lo[ax].min(a[ax]);
                hi[ax] = hi[ax].max(b[ax]);
                clo[ax] = clo[ax].min(c[ax]);
                chi[ax] = chi[ax].max(c[ax]);
            }
        }
        nodes[index as usize].min = [lo[0], lo[1], lo[2], 0.0];
        nodes[index as usize].max = [hi[0], hi[1], hi[2], 0.0];
        if order.len() <= 8 || depth >= 24 {
            nodes[index as usize].count = order.len() as u32;
            return index;
        }
        let axis = (0..3)
            .max_by(|&a, &b| (chi[a] - clo[a]).total_cmp(&(chi[b] - clo[b])))
            .unwrap_or(0);
        let mid = order.len() / 2;
        order.select_nth_unstable_by(mid, |&x, &y| {
            centroid(x as usize)[axis].total_cmp(&centroid(y as usize)[axis])
        });
        let (left, right) = order.split_at_mut(mid);
        let l = build(tris, centroid, left, nodes, depth + 1);
        let r = build(tris, centroid, right, nodes, depth + 1);
        nodes[index as usize].first = l;
        nodes[index as usize].right = r;
        index
    }
    let root = build(tris, &centroid, &mut order, &mut nodes, 0);
    let ordered: Vec<ObservedTriangle> = order.iter().map(|&i| tris[i as usize]).collect();
    fn patch(nodes: &mut [ObservedNode], index: u32, offset: &mut u32) {
        if nodes[index as usize].count > 0 {
            nodes[index as usize].first = *offset;
            *offset += nodes[index as usize].count;
            return;
        }
        let (l, r) = (nodes[index as usize].first, nodes[index as usize].right);
        patch(nodes, l, offset);
        patch(nodes, r, offset);
    }
    let mut off = 0u32;
    patch(&mut nodes, root, &mut off);
    (ordered, nodes)
}

/// Decode one `evidence/mesh` payload: legacy `DMESH1`-`DMESH4`.
pub fn decode_mesh_section(raw: &[u8]) -> Result<MeshCarrier, String> {
    if raw.len() < 6 {
        return Err("mesh: truncated magic".into());
    }
    match &raw[..6] {
        b"DMESH1" => decode_dmesh1(raw),
        b"DMESH2" => decode_dmesh2(raw),
        b"DMESH3" | b"DMESH4" => decode_dmesh34(raw),
        _ => Err(format!(
            "mesh: unsupported magic {:?}",
            String::from_utf8_lossy(&raw[..6])
        )),
    }
}

pub fn load_mesh_carrier(bundle: &Path) -> Option<MeshCarrier> {
    let bytes = std::fs::read(bundle).ok()?;
    load_mesh_carrier_from_bytes(&bytes, &CarrierConfig::default())
}

pub fn load_mesh_carrier_from_bytes(
    bytes: &[u8],
    carrier_config: &CarrierConfig,
) -> Option<MeshCarrier> {
    let raw = match carrier_config.mesh_override.as_ref() {
        Some(path) => std::fs::read(path).ok()?,
        None => read_section(bytes, "evidence/mesh").ok()?,
    };
    match decode_mesh_section(&raw) {
        Ok(carrier) => {
            eprintln!(
                "mesh carrier {}: {} tris, {} nodes; lightmaps {}; textures {}; material maps {}; synthetic {}; inferred {}",
                carrier.format,
                carrier.geometry.triangles.len(),
                carrier.geometry.nodes.len(),
                carrier.lightmaps.label(),
                carrier.textures.label(),
                carrier.material_textures.label(),
                carrier.synthetic.label(),
                carrier.inferred_triangles,
            );
            Some(carrier)
        }
        Err(error) => {
            eprintln!("mesh section: {error}");
            None
        }
    }
}

/// Observed-depth/witness capabilities derived once from the observed field.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ObservedCarrier {
    pub has_depth_views: bool,
    pub flat_depth: bool,
    pub planar_sheet: bool,
    pub witness_warp: bool,
    pub observed_depth_pass: bool,
}

pub fn observed_carrier(observed: &ObservedField, config: &CarrierConfig) -> ObservedCarrier {
    let has_depth_views = observed.views.iter().any(|v| {
        v.depth_width > 0 && v.depth.len() == v.depth_width * v.depth_height
    });
    let flat_depth = has_depth_views
        && !observed.views.iter().any(|v| {
            if v.depth_width == 0 || v.depth.len() != v.depth_width * v.depth_height {
                return false;
            }
            let mut lo = f32::INFINITY;
            let mut hi = f32::NEG_INFINITY;
            for &d in v.depth.iter().step_by(17) {
                if d.is_finite() && d > 0.05 {
                    lo = lo.min(d);
                    hi = hi.max(d);
                }
            }
            lo.is_finite() && hi > 0.0 && (hi - lo) / hi > 0.08
        });
    let planar_sheet = has_depth_views
        && observed.views.iter().all(|v| {
            if v.depth_width == 0 || v.depth.len() != v.depth_width * v.depth_height {
                return false;
            }
            let mut samples: Vec<f32> = v
                .depth
                .iter()
                .step_by(17)
                .copied()
                .filter(|d| d.is_finite() && *d > 0.05)
                .collect();
            if samples.len() < 4 {
                return false;
            }
            samples.sort_by(f32::total_cmp);
            let at = |q: f32| -> f32 {
                let index = ((samples.len() - 1) as f32 * q).round() as usize;
                samples[index.min(samples.len() - 1)]
            };
            let p50 = at(0.50);
            p50 > 1.0e-6 && (at(0.95) - at(0.05)) / p50 <= PLANAR_SHEET_DEPTH_SPREAD_MAX
        });
    let witness_warp = has_depth_views
        && !flat_depth
        && config.witness_warp.unwrap_or(true);
    let observed_depth_pass =
        witness_warp && has_depth_views && config.observed_depth.unwrap_or(true);
    ObservedCarrier {
        has_depth_views,
        flat_depth,
        planar_sheet,
        witness_warp,
        observed_depth_pass,
    }
}

/// Apply the typed observed-field override uniformly for headless and window.
pub fn effective_observed_carrier(
    carrier: ObservedCarrier,
    config: &CarrierConfig,
) -> ObservedCarrier {
    if config.observed_field == Some(false) {
        ObservedCarrier::default()
    } else {
        carrier
    }
}

/// Shared presentation setup applied by both headless and window renderer
/// creation: observed-depth carrier flag, witness view upload and field atlas.
pub fn apply_common_presentation(
    renderer: &mut RoomRenderer,
    queue: &wgpu::Queue,
    carrier: ObservedCarrier,
    observed: &ObservedField,
    field_texture: Option<&FieldTextureUpload>,
    config: &CarrierConfig,
) -> ObservedCarrier {
    let carrier = effective_observed_carrier(carrier, config);
    renderer.set_observed_depth(carrier.observed_depth_pass);
    if carrier.witness_warp {
        crate::play::upload_witness_views(renderer, queue, &observed.views);
    }
    if let Some(field) = field_texture {
        let tiles = field.material_tiles.iter().filter(|tile| tile.is_some()).count();
        eprintln!(
            "field texture loaded: {}x{} rgba {} bytes, {} material tiles, legacy {}",
            field.width,
            field.height,
            field.rgba.len(),
            tiles,
            field.legacy
        );
        renderer.set_field_texture(
            queue,
            &field.rgba,
            field.width,
            field.height,
            field.thresholds,
        );
    }
    carrier
}

/// Shared density carrier upload. Both paths call this same law when their
/// carrier selection enables the density grid.
pub fn upload_runtime_density(
    renderer: &mut RoomRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    density: &DensityGrid,
    label: &str,
    config: &DensityConfig,
) {
    density.upload(renderer, device, queue, label, config);
}

pub fn upload_runtime_density_with_gain(
    renderer: &mut RoomRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    density: &DensityGrid,
    label: &str,
    gain: f32,
) {
    density.upload_with_gain(renderer, device, queue, label, gain);
}

/// Shared support state: one `FieldSupport` and the measured eye height.
#[derive(Clone, Debug)]
pub struct SupportRuntime {
    pub support: FieldSupport,
    pub eye: f32,
    pub source: &'static str,
}

/// Walk support from the authored scene itself (diagnostic `RHEO_SCENE_SUPPORT`).
pub fn scene_support(scene: &RoomScene, cell: f32, body: f32) -> FieldSupport {
    let (min_x, max_x) = (scene.room_min[0], scene.room_max[0]);
    let (min_z, max_z) = (scene.room_min[2], scene.room_max[2]);
    let spawn_x = 0.5 * (min_x + max_x);
    let spawn_z = max_z - 1.0;
    let floor_y = crate::play::scene_floor_at(scene, spawn_x, spawn_z);
    let width = (((max_x - min_x) / cell).ceil() as usize + 1).max(2);
    let height = (((max_z - min_z) / cell).ceil() as usize + 1).max(2);
    let mut support = FieldSupport {
        min_x,
        min_z,
        cell,
        width,
        height,
        ground: vec![None; width * height],
        walkable: vec![false; width * height],
        blocked: vec![false; width * height],
        floor_y,
        down_y: -1.0,
        spawn: [spawn_x, floor_y, spawn_z],
        spawn_yaw: std::f32::consts::PI,
        capture: Vec::new(),
    };
    let mut best_overlap = vec![0.0f32; width * height];
    for panel in &scene.panels {
        if panel.max[1] - panel.min[1] > 0.12 {
            continue;
        }
        if panel.material.pattern == 5 {
            continue;
        }
        let (x0, x1) = (panel.min[0], panel.max[0]);
        let (z0, z1) = (panel.min[2], panel.max[2]);
        if x1 <= x0 || z1 <= z0 || !panel.max[1].is_finite() {
            continue;
        }
        let top = panel.max[1];
        let reach = (top - floor_y).abs();
        let ix0 = ((x0 - min_x) / cell).floor().max(0.0) as usize;
        let ix1 = (((x1 - min_x) / cell).ceil() as usize).min(width - 1);
        let iz0 = ((z0 - min_z) / cell).floor().max(0.0) as usize;
        let iz1 = (((z1 - min_z) / cell).ceil() as usize).min(height - 1);
        for iz in iz0..=iz1 {
            let cz0 = min_z + iz as f32 * cell;
            let cz1 = cz0 + cell;
            let dz = (z1.min(cz1) - z0.max(cz0)).max(0.0);
            for ix in ix0..=ix1 {
                let cx0 = min_x + ix as f32 * cell;
                let cx1 = cx0 + cell;
                let dx = (x1.min(cx1) - x0.max(cx0)).max(0.0);
                let overlap = dx * dz;
                if overlap <= 0.0 {
                    continue;
                }
                let index = iz * width + ix;
                let incumbent = support.ground[index];
                let replace = overlap > best_overlap[index] + 1.0e-6
                    || ((overlap - best_overlap[index]).abs() <= 1.0e-6
                        && incumbent.is_none_or(|ground| {
                            let ground_reach = (ground - floor_y).abs();
                            reach < ground_reach - 1.0e-6
                                || ((reach - ground_reach).abs() <= 1.0e-6 && top < ground)
                        }));
                if replace {
                    support.ground[index] = Some(top);
                    best_overlap[index] = overlap;
                }
            }
        }
    }
    let block = |support: &mut FieldSupport, x0: f32, x1: f32, z0: f32, z1: f32| {
        let ix0 = (((x0 - support.min_x) / cell).floor() as i64).max(0);
        let ix1 = ((((x1 - support.min_x) / cell).ceil() as i64) - 1)
            .min(support.width as i64 - 1);
        let iz0 = (((z0 - support.min_z) / cell).floor() as i64).max(0);
        let iz1 = ((((z1 - support.min_z) / cell).ceil() as i64) - 1)
            .min(support.height as i64 - 1);
        for iz in iz0..=iz1 {
            for ix in ix0..=ix1 {
                let index = iz as usize * support.width + ix as usize;
                support.ground[index] = None;
                support.blocked[index] = true;
            }
        }
    };
    for panel in &scene.panels {
        if panel.max[1] - panel.min[1] <= 0.5 {
            continue;
        }
        block(
            &mut support,
            panel.min[0] - body,
            panel.max[0] + body,
            panel.min[2] - body,
            panel.max[2] + body,
        );
    }
    for capsule in &scene.capsules {
        let radius = capsule.radius.max(capsule.radius_b) + body;
        block(
            &mut support,
            capsule.a[0].min(capsule.b[0]) - radius,
            capsule.a[0].max(capsule.b[0]) + radius,
            capsule.a[2].min(capsule.b[2]) - radius,
            capsule.a[2].max(capsule.b[2]) + radius,
        );
    }
    for sphere in &scene.spheres {
        let r = sphere.radius + body;
        block(
            &mut support,
            sphere.center[0] - r,
            sphere.center[0] + r,
            sphere.center[2] - r,
            sphere.center[2] + r,
        );
    }
    support.recompute_walkable();
    let spawn_ground = support.ground_at(spawn_x, spawn_z).unwrap_or(floor_y);
    support.spawn = [spawn_x, spawn_ground, spawn_z];
    support
}

/// Measured floor datum from the first observed view carrying dense depth.
/// This is the same shared authority `play.rs` reports; the depth mask and
/// flat-field refusal live there so headless and window support cannot diverge.
fn measured_floor_from_views(
    views: &[ObservedView],
    debug: bool,
) -> Option<(f32, f32, f32)> {
    crate::play::measured_walk_floor_with_debug(views, debug)
}

/// Lowest mesh vertex height: the floor datum when depth is flat.
fn mesh_floor_y(geometry: &ObservedGeometry) -> Option<f32> {
    let mut min_y = f32::INFINITY;
    for triangle in geometry.triangles.iter() {
        for point in [triangle.p0, triangle.p1, triangle.p2] {
            if point[1].is_finite() {
                min_y = min_y.min(point[1]);
            }
        }
    }
    min_y.is_finite().then_some(min_y)
}

/// Decode the bundle inputs needed for support and build it at an explicit cell
/// using the explicit compatibility env/config layer.
pub fn load_support_for_bundle(bundle: &Path, cell: f32) -> Option<SupportRuntime> {
    let config = crate::config::resolve_run_config(
        bundle,
        None,
        &RunConfig::default(),
    )
    .ok()?;
    load_support_for_bundle_with_config(bundle, cell, &config.config)
}

/// Decode the bundle inputs needed for support and build it at an explicit cell
/// from resolved typed config.
pub fn load_support_for_bundle_with_config(
    bundle: &Path,
    cell: f32,
    config: &RunConfig,
) -> Option<SupportRuntime> {
    let bytes = std::fs::read(bundle).ok()?;
    let (_, scene, _, _) = crate::play::scene_from_bundle_bytes_with_config(&bytes, config).ok()?;
    let scene = scene?;
    let observed = crate::play::load_observed_field_bytes_with_config(&bytes, config);
    let density = if config.density.disable == Some(true) {
        None
    } else {
        read_section(&bytes, "evidence/density")
            .ok()
            .and_then(|raw| decode_density(&raw).ok())
    };
    build_support_with_config(&scene, density.as_ref(), &observed, cell, None, config)
}

/// Build the one walk support from the decoded runtime inputs with default
/// typed config (no environment). Callers with a resolved config use
/// `build_support_with_config`.
pub fn build_support(
    scene: &RoomScene,
    density: Option<&DensityGrid>,
    observed: &ObservedField,
    cell: f32,
) -> Option<SupportRuntime> {
    build_support_with_config(scene, density, observed, cell, None, &RunConfig::default())
}

/// Build the one walk support from decoded runtime inputs and resolved typed
/// config. This is the same support law for headless and window adapters:
/// density field + observed envelope + scene floor + Holon pack obstacle
/// authority + first-view entry.
pub fn build_support_with_config(
    scene: &RoomScene,
    density: Option<&DensityGrid>,
    observed: &ObservedField,
    cell: f32,
    fallback_floor: Option<(f32, f32)>,
    config: &RunConfig,
) -> Option<SupportRuntime> {
    let walk = &config.walk;
    if walk.scene_support == Some(true) {
        let support = scene_support(scene, cell, 0.35);
        eprintln!(
            "support: scene floor {:.2}, {} x {} cells, spawn {:?}",
            support.floor_y, support.width, support.height, support.spawn
        );
        return Some(SupportRuntime {
            support,
            eye: 1.6,
            source: "scene",
        });
    }
    let grid = density?;
    let views = &observed.views;
    let envelope: Vec<[f32; 3]> = views.iter().map(|v| v.position).collect();
    let floor = match walk.floor.map(|floor| (floor[0], floor[1])) {
        Some(floor) => floor,
        None => match measured_floor_from_views(views, walk.debug == Some(true)) {
            Some((fy, down, _)) => (fy, down),
            None => fallback_floor?,
        },
    };
    let mut ys: Vec<f32> = envelope.iter().map(|v| v[1]).collect();
    let observer = if ys.is_empty() {
        floor.0
    } else {
        ys.sort_by(f32::total_cmp);
        ys[ys.len() / 2]
    };
    let eye = walk
        .eye
        .unwrap_or_else(|| ((observer - floor.0) * floor.1).abs().clamp(0.3, 2.6));
    let gain = grid.gain_from(&config.density);
    let mut support = crate::nav::field_support(
        &grid.data,
        grid.grid_dims(),
        grid.lo,
        grid.voxel,
        gain,
        observer,
        cell,
        Some(floor),
    );
    support.expand_to(scene.room_min[0], scene.room_max[0], scene.room_min[2], scene.room_max[2]);
    support.fill_floor(floor.0, &envelope, 5.0);
    support.restrict_to_path(&envelope, 5.0);
    // Preserve the measured observed support before the synthetic scene floor
    // rectangle is added; the Holon merge grants observed authority only where
    // this measured field has walkable ground/headroom.
    let measured_observed = support.clone();
    if walk.no_scene_support != Some(true) {
        support.add_floor_rect(
            scene.room_min[0],
            scene.room_max[0],
            scene.room_min[2],
            scene.room_max[2],
            floor.0,
        );
    }
    let first_yaw = views.first().map_or(0.0, |v| v.yaw);
    if let Some(first) = envelope.first() {
        support.spawn = *first;
        support.spawn_yaw = first_yaw;
    }
    support.capture = views
        .iter()
        .map(|v| (v.position, v.yaw, v.pitch))
        .collect();
    // Spawn at the recorded view that already stands on walkable ground.
    {
        let mut best: Option<(f32, usize)> = None;
        for (vi, v) in envelope.iter().enumerate() {
            let mut bd = f32::INFINITY;
            for iz in 0..support.height {
                for ix in 0..support.width {
                    if !support.walkable[iz * support.width + ix] {
                        continue;
                    }
                    let x = support.min_x + (ix as f32 + 0.5) * support.cell;
                    let z = support.min_z + (iz as f32 + 0.5) * support.cell;
                    let d = (x - v[0]).hypot(z - v[2]);
                    if d < bd {
                        bd = d;
                    }
                }
            }
            if best.is_none_or(|(b, _)| bd < b) {
                best = Some((bd, vi));
            }
        }
        if let Some((bd, vi)) = best
            && bd < support.cell * 2.0
        {
            support.spawn = envelope[vi];
            support.spawn_yaw = views.get(vi).map_or(first_yaw, |v| v.yaw);
            eprintln!("support spawn: view {vi} dist {bd:.2} m");
        }
    }
    let planar_sheet = observed_carrier(observed, &config.carrier).planar_sheet;
    if let Some(pack) = scene.options.holon_pack.as_deref()
        && crate::play::apply_holon_support_with_observed(
            pack,
            &mut support,
            floor.0,
            &measured_observed,
            planar_sheet,
        )
        .is_ok()
    {
        eprintln!(
            "support: holon pack {} regions, {} x {} cells",
            pack.region_count, support.width, support.height
        );
    }
    if let Some(first) = views.first()
        && let Some((x, z)) = support.nearest_walkable(first.position[0], first.position[2])
    {
        let ground = support.ground_at(x, z).unwrap_or(support.floor_y);
        support.spawn = [x, ground, z];
    }
    Some(SupportRuntime {
        support,
        eye,
        source: "bundle",
    })
}

/// Route inputs derived once from the decoded seed and options. Headless and
/// window adapters share the same route report/path authority.
#[derive(Clone)]
pub struct RouteInput {
    pub seed: ImplicateSeed,
    pub options: WindowOptions,
    pub origin: [f32; 3],
    pub high: [f32; 3],
}

impl RouteInput {
    pub fn report(&self, observer: Option<&rheo_dzog::observer::ObserverRecord>) -> RouteReport {
        rheo_dzog::unfoldment::route_report(
            &self.seed,
            self.options,
            self.origin,
            self.high,
            observer,
        )
    }

    pub fn walk_path(&self) -> Vec<RouteWalkWaypoint> {
        rheo_dzog::unfoldment::route_walk_path(
            &self.seed,
            self.options,
            self.origin,
            self.high,
        )
    }
}

/// One shared runtime state loaded from a bundle for headless `record` and the
/// interactive window. The adapter constructors are the only entry points used
/// by those paths; tests compare their component digests at the same bundle.
pub struct SceneRuntime {
    pub bundle: PathBuf,
    pub scene: RoomScene,
    pub observed: ObservedField,
    pub mesh: Option<MeshCarrier>,
    pub density: Option<DensityGrid>,
    pub support: Option<SupportRuntime>,
    pub field_texture: Option<FieldTextureUpload>,
    pub seed: Option<ImplicateSeed>,
    pub frame_scale: Option<f32>,
    pub carrier: ObservedCarrier,
    pub config: ResolvedConfig,
    pub walk_cell: f32,
    /// Authoritative scene floor datum: explicit bundle datum when authored,
    /// otherwise the shared measured/support floor (never a room bound margin).
    pub scene_floor: f32,
    pub scene_floor_source: &'static str,
    /// The one runtime process channel (world + observer-attached/free
    /// processes) on the shared clock.
    pub processes: crate::process_runtime::ProcessTimeline,
}

impl SceneRuntime {
    /// Compatibility loader: resolves bundle config + legacy env + CLI default
    /// before loading any runtime component. Both headless and window use
    /// `load_with_config` / `load_with_scene_config` so support, density,
    /// carrier and field atlas read the same resolved config.
    pub fn load(bundle: &Path) -> Result<Self, String> {
        let resolved = crate::config::resolve_run_config(bundle, None, &RunConfig::default())
            .map_err(|error| error.to_string())?;
        Self::load_with_config(bundle, &resolved)
    }

    /// Load a bundle from its resolved typed config. The scene is parsed with
    /// the same config (`no_holon`, render options); support, density, carrier
    /// and field-atlas gates read the typed fields before any load.
    pub fn load_with_config(bundle: &Path, config: &ResolvedConfig) -> Result<Self, String> {
        let bytes =
            std::fs::read(bundle).map_err(|error| format!("{}: {error}", bundle.display()))?;
        let (_, scene, _, _) =
            crate::play::scene_from_bundle_bytes_with_config(&bytes, &config.config)?;
        let Some(scene) = scene else {
            return Err("bundle has no scene or ground relation".into());
        };
        Self::load_with_bytes(bundle, &bytes, scene, config)
    }

    /// Bundle config with default CLI and no environment layer. Deterministic
    /// for adapters/tests that do not pass a resolved run config.
    pub fn load_with_default_config(bundle: &Path) -> Result<Self, String> {
        let bytes =
            std::fs::read(bundle).map_err(|error| format!("{}: {error}", bundle.display()))?;
        let config = crate::config::resolve_bundle_bytes_config(
            &bytes,
            None,
            Some(RunConfig::default()),
            None,
            None,
        )
        .map_err(|error| error.to_string())?;
        let (_, scene, _, _) =
            crate::play::scene_from_bundle_bytes_with_config(&bytes, &config.config)?;
        let Some(scene) = scene else {
            return Err("bundle has no scene or ground relation".into());
        };
        Self::load_with_bytes(bundle, &bytes, scene, &config)
    }

    pub fn load_with_scene(bundle: &Path, scene: RoomScene) -> Result<Self, String> {
        let resolved = crate::config::resolve_run_config(bundle, None, &RunConfig::default())
            .map_err(|error| error.to_string())?;
        Self::load_with_scene_config(bundle, scene, &resolved)
    }

    pub fn load_with_scene_config(
        bundle: &Path,
        scene: RoomScene,
        config: &ResolvedConfig,
    ) -> Result<Self, String> {
        let bytes =
            std::fs::read(bundle).map_err(|error| format!("{}: {error}", bundle.display()))?;
        Self::load_with_bytes(bundle, &bytes, scene, config)
    }

    fn load_with_bytes(
        bundle: &Path,
        bytes: &[u8],
        scene: RoomScene,
        config: &ResolvedConfig,
    ) -> Result<Self, String> {
        let typed = &config.config;
        let frame_scale = read_section(bytes, "scene")
            .ok()
            .and_then(|section| serde_json::from_slice::<Value>(&section).ok())
            .and_then(|value| value.get("frame_scale").and_then(|v| v.as_f64()))
            .map(|v| v as f32)
            .filter(|v| *v > 0.0);
        let seed = read_section(bytes, "implicate")
            .ok()
            .and_then(|raw| ImplicateSeed::decode(&raw).ok());
        let observed_world = read_section(bytes, OBSERVED_WORLD_SECTION)
            .ok()
            .and_then(|raw| match ObservedWorld::decode(&raw) {
                Ok(world) => Some(world),
                Err(error) => {
                    eprintln!("observed/world section: {error}");
                    None
                }
            });
        let processes = crate::process_runtime::ProcessTimeline::from_runtime(
            observed_world.as_ref(),
            seed.as_ref(),
            ProcessClock::at_zero(30.0)?,
        )?;
        let observed = crate::play::load_observed_field_bytes_with_config(bytes, typed);
        let mesh = load_mesh_carrier_from_bytes(bytes, &typed.carrier);
        let density = if typed.density.disable == Some(true) {
            None
        } else {
            read_section(bytes, "evidence/density").ok().and_then(|raw| {
                match decode_density(&raw) {
                    Ok(grid) => Some(grid),
                    Err(error) => {
                        eprintln!("density section: {error}");
                        None
                    }
                }
            })
        };
        let walk_cell = typed.walk.cell.unwrap_or(DEFAULT_WALK_CELL);
        let fallback_floor = mesh.as_ref().and_then(|carrier| {
            let y = mesh_floor_y(&carrier.geometry)?;
            let eye = (y - scene.camera.position[1]).abs();
            if !(0.6..=3.0).contains(&eye) {
                return None;
            }
            Some((y, if y >= scene.camera.position[1] { 1.0 } else { -1.0 }))
        });
        let support = build_support_with_config(
            &scene,
            density.as_ref(),
            &observed,
            walk_cell,
            fallback_floor,
            typed,
        );
        let field_texture = if typed.carrier.field_texture.unwrap_or(true) {
            crate::play::load_field_texture_bytes(bytes)
        } else {
            None
        };
        let carrier = observed_carrier(&observed, &typed.carrier);
        let explicit_floor = read_section(bytes, "scene")
            .ok()
            .and_then(|section| serde_json::from_slice::<Value>(&section).ok())
            .and_then(|value| value.get("floor").and_then(|v| v.as_f64()))
            .map(|v| v as f32)
            .filter(|v| v.is_finite());
        let (scene_floor, scene_floor_source) = match explicit_floor {
            Some(floor) => (floor, "bundle"),
            None => match support.as_ref() {
                Some(runtime) => (runtime.support.floor_y, "support"),
                None => (scene.room_min[1], "room_min"),
            },
        };
        Ok(Self {
            bundle: bundle.to_path_buf(),
            scene,
            observed,
            mesh,
            density,
            support,
            field_texture,
            seed,
            frame_scale,
            carrier,
            config: config.clone(),
            walk_cell,
            scene_floor,
            scene_floor_source,
            processes,
        })
    }

    pub fn scene_digest(&self) -> String {
        scene_digest(&self.scene)
    }

    pub fn support_digest(&self) -> Option<String> {
        self.support
            .as_ref()
            .map(|runtime| support_digest(&runtime.support, runtime.eye))
    }

    pub fn density_digest(&self) -> Option<String> {
        self.density.as_ref().map(density_digest)
    }

    pub fn mesh_digest(&self) -> Option<String> {
        self.mesh.as_ref().map(|carrier| {
            let mut hasher = sha2::Sha256::new();
            hash_str(&mut hasher, carrier.format);
            hash_str(&mut hasher, carrier.lightmaps.label());
            hash_str(&mut hasher, carrier.textures.label());
            hash_str(&mut hasher, carrier.material_textures.label());
            hash_str(&mut hasher, carrier.synthetic.label());
            hash_u64(&mut hasher, carrier.inferred_triangles as u64);
            hash_str(&mut hasher, &mesh_digest(&carrier.geometry));
            hex(hasher.finalize().as_slice())
        })
    }

    pub fn observed_digest(&self) -> String {
        observed_digest(&self.observed)
    }

    /// Field atlas digest: decoded bytes, layout, thresholds and tile map.
    pub fn field_texture_digest(&self) -> Option<String> {
        let field = self.field_texture.as_ref()?;
        let mut hasher = sha2::Sha256::new();
        hash_str(&mut hasher, "rheo-field-atlas/1");
        hash_u64(&mut hasher, field.width as u64);
        hash_u64(&mut hasher, field.height as u64);
        hash_f32(&mut hasher, field.thresholds[0]);
        hash_f32(&mut hasher, field.thresholds[1]);
        hash_u64(&mut hasher, field.legacy as u64);
        hash_u64(&mut hasher, field.material_tiles.len() as u64);
        for tile in &field.material_tiles {
            match tile {
                Some(value) => {
                    hasher.update([1u8]);
                    hash_u64(&mut hasher, u64::from(*value));
                }
                None => hasher.update([0u8]),
            }
        }
        hash_bytes(&mut hasher, &field.rgba);
        Some(hex(hasher.finalize().as_slice()))
    }

    pub fn effective_carrier(&self) -> ObservedCarrier {
        effective_observed_carrier(self.carrier, &self.config.config.carrier)
    }

    /// Shared exact architecture/object `SurfaceForm` rows + carrier triangles
    /// computed from the runtime seed and resident Holon window. Headless and
    /// window both use this law so the exact carrier registry row is compiled
    /// from the same surface forms rather than a bootstrap placeholder.
    pub fn architecture_surface_form_carriers(
        &self,
    ) -> Result<
        (
            Vec<rheo_dzog::surface_form::SurfaceForm>,
            Vec<rheo_dzog_render::room::SurfaceFormCarrierTriangle>,
        ),
        String,
    > {
        let (forms, carriers, _metrics) = self.architecture_surface_form_carriers_with_metrics()?;
        Ok((forms, carriers))
    }

    /// As [`Self::architecture_surface_form_carriers`], also returning the
    /// seed-derived architecture metrics so the window can publish the same
    /// axis/frame data the headless exact carrier upload uses.
    pub fn architecture_surface_form_carriers_with_metrics(
        &self,
    ) -> Result<
        (
            Vec<rheo_dzog::surface_form::SurfaceForm>,
            Vec<rheo_dzog_render::room::SurfaceFormCarrierTriangle>,
            rheo_dzog::unfoldment::ArchMetrics,
        ),
        String,
    > {
        let Some(seed) = self.seed.as_ref() else {
            return Ok((Vec::new(), Vec::new(), Default::default()));
        };
        if seed.atoms.is_empty() {
            return Ok((Vec::new(), Vec::new(), Default::default()));
        }
        let mut options = WindowOptions::default();
        if let Some(pack) = self.scene.options.holon_pack.as_deref() {
            options.dims = [
                pack.dims[0] as usize,
                pack.dims[1] as usize,
                pack.dims[2] as usize,
            ];
            options.cell = pack.support_cell;
            options.origin = Some(pack.support_origin);
        }
        options.observed_projection =
            self.config.config.legacy.grammar_baseline != Some(true);
        options.toroidal_period_m = self.config.config.stream.toroidal_period_m;
        options.periodic_tiling = self.config.config.legacy.periodic == Some(true);
        options.observed_only = self.config.config.generator.observed_only == Some(true);
        options.progression_axis = self
            .observed
            .views
            .first()
            .map(|view| [view.yaw.sin(), 0.0, view.yaw.cos()]);
        options.progression_origin = self
            .observed
            .views
            .first()
            .map(|view| [view.position[0], view.position[2]]);
        let (triangles, metrics) =
            rheo_dzog::unfoldment::planar_architecture_triangles(seed, options);
        let carrier = self.effective_carrier();
        let triangles = if self.config.config.carrier.support_splat_carrier == Some(true)
            && !carrier.planar_sheet
            && !carrier.flat_depth
        {
            let brick = rheo_dzog::unfoldment::unfold_brick(
                seed,
                rheo_dzog::unfoldment::BrickKey::new(0, 0, 0),
                options,
            )?;
            rheo_dzog::unfoldment::support_form_triangles(seed, &brick.forms)
        } else {
            triangles
        };
        if triangles.is_empty() {
            return Ok((Vec::new(), Vec::new(), metrics));
        }
        let (forms, carriers) = crate::play::architecture_triangles_to_surface_form_carriers(
            &triangles,
            Some(seed),
            self.field_texture.as_ref(),
            &self.config.config.appearance,
            None,
        )?;
        Ok((forms, carriers, metrics))
    }

    /// Shared route/closure diagnostics for a runtime, derived from the decoded
    /// seed and the resident Holon window when present. Window and headless
    /// consume this one computation instead of each inventing an option set.
    pub fn route_closure_diagnostics(&self) -> Option<Value> {
        let seed = self.seed.as_ref()?;
        let mut options = WindowOptions::default();
        if let Some(pack) = self.scene.options.holon_pack.as_deref() {
            options.dims = [
                pack.dims[0] as usize,
                pack.dims[1] as usize,
                pack.dims[2] as usize,
            ];
            options.cell = pack.support_cell;
            options.origin = Some(pack.support_origin);
        }
        let origin = options.origin.unwrap_or(seed.bounds.min);
        let high = [
            origin[0] + options.dims[0] as f32 * options.cell,
            origin[1] + options.dims[1] as f32 * options.cell,
            origin[2] + options.dims[2] as f32 * options.cell,
        ];
        let route = RouteInput {
            seed: seed.clone(),
            options,
            origin,
            high,
        }
        .report(None);
        let closure = rheo_dzog::unfoldment::closure_report(seed, options, origin, high);
        Some(serde_json::json!({
            "schema": "rheo-runtime-diagnostics/1",
            "route": {
                "digest": route.digest,
                "stops": route.stops.len(),
                "path_steps": route.path.len(),
                "edges": route.edges.len(),
                "branches": route.branches,
                "loops": route.loops,
                "levels": route.levels,
                "components": route.components,
                "distinct_regions": route.distinct_regions,
                "biome_regions": route.biome_regions,
                "coverage": route.route_theme_coverage,
                "portals": route.portal_count,
                "observed_luminaires": route.observed_luminaires,
                "features": route.feature_count,
                "walk_speed_mps": route.walk_speed_mps,
                "source_frames": route.source_frames,
            },
            "closure": {
                "digest": closure.digest,
                "chambers": closure.chambers.len(),
                "edges": closure.edges.len(),
                "branches": closure.branches,
                "loops": closure.loops,
                "components": closure.components,
                "levels": closure.levels,
                "distinct_signatures": closure.distinct_signatures,
                "repeated_ratio": closure.repeated_ratio,
            },
        }))
    }

    /// Route input adapter for the shared runtime seed and scene.
    pub fn route_input(&self, options: WindowOptions) -> Option<RouteInput> {
        let seed = self.seed.clone()?;
        let origin = options.origin.unwrap_or(seed.bounds.min);
        let high = [
            origin[0] + options.dims[0] as f32 * options.cell,
            origin[1] + options.dims[1] as f32 * options.cell,
            origin[2] + options.dims[2] as f32 * options.cell,
        ];
        Some(RouteInput {
            seed,
            options,
            origin,
            high,
        })
    }
}

/// Headless `record` adapter. The resolved config is passed before support,
/// density, carrier and field-atlas loading.
pub fn headless_scene_runtime(
    bundle: &Path,
    authored: Option<RoomScene>,
    config: &ResolvedConfig,
) -> Result<SceneRuntime, String> {
    match authored {
        Some(scene) => SceneRuntime::load_with_scene_config(bundle, scene, config),
        None => SceneRuntime::load_with_config(bundle, config),
    }
}

/// Interactive `play_window` adapter.
pub fn window_scene_runtime(
    bundle: &Path,
    authored: Option<RoomScene>,
    config: &ResolvedConfig,
) -> Result<SceneRuntime, String> {
    match authored {
        Some(scene) => SceneRuntime::load_with_scene_config(bundle, scene, config),
        None => SceneRuntime::load_with_config(bundle, config),
    }
}

/// Compatibility adapters resolve bundle config with no env layer so tests and
/// direct probes are deterministic; the main play paths pass their resolved
/// config explicitly through `*_with_config`.
pub fn load_headless_runtime(bundle: &Path) -> Result<SceneRuntime, String> {
    SceneRuntime::load_with_default_config(bundle)
}

pub fn load_window_runtime(bundle: &Path) -> Result<SceneRuntime, String> {
    SceneRuntime::load_with_default_config(bundle)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

use sha2::Digest as _;

fn hash_bytes(hasher: &mut sha2::Sha256, bytes: &[u8]) {
    hash_u64(hasher, bytes.len() as u64);
    hasher.update(bytes);
}

fn hash_u64(hasher: &mut sha2::Sha256, value: u64) {
    hasher.update(value.to_le_bytes());
}

fn hash_f32(hasher: &mut sha2::Sha256, value: f32) {
    hasher.update(value.to_bits().to_le_bytes());
}

fn hash_str(hasher: &mut sha2::Sha256, value: &str) {
    hash_bytes(hasher, value.as_bytes());
}

fn hash_f32s(hasher: &mut sha2::Sha256, values: &[f32]) {
    hash_u64(hasher, values.len() as u64);
    for value in values {
        hash_f32(hasher, *value);
    }
}

fn hash_vec3(hasher: &mut sha2::Sha256, value: [f32; 3]) {
    for component in value {
        hash_f32(hasher, component);
    }
}

pub fn scene_digest(scene: &RoomScene) -> String {
    let mut hasher = sha2::Sha256::new();
    hash_f32s(
        &mut hasher,
        &[
            scene.camera.position[0],
            scene.camera.position[1],
            scene.camera.position[2],
            scene.camera.yaw,
            scene.camera.pitch,
            scene.camera.fov_deg,
        ],
    );
    hash_f32s(&mut hasher, &[
        scene.room_min[0], scene.room_min[1], scene.room_min[2],
        scene.room_max[0], scene.room_max[1], scene.room_max[2],
    ]);
    hash_f32s(&mut hasher, &[
        scene.options.exposure,
        scene.options.display_gain,
        scene.options.field_gain,
        scene.options.gi_albedo,
        scene.options.bloom_strength,
        scene.options.dither,
        scene.options.ambient[0],
        scene.options.ambient[1],
        scene.options.ambient[2],
    ]);
    hash_u64(&mut hasher, scene.panels.len() as u64);
    for panel in &scene.panels {
        hash_f32s(&mut hasher, &[
            panel.min[0], panel.min[1], panel.min[2],
            panel.max[0], panel.max[1], panel.max[2],
        ]);
        hash_f32s(&mut hasher, &[
            panel.material.albedo[0],
            panel.material.albedo[1],
            panel.material.albedo[2],
            panel.material.accent[0],
            panel.material.accent[1],
            panel.material.accent[2],
            panel.material.pattern_scale,
            panel.material.emission,
            panel.material.transmission,
            panel.material.metallic,
            panel.material.roughness,
        ]);
        hash_u64(&mut hasher, panel.material.pattern as u64);
        hash_u64(&mut hasher, u64::from(panel.sample.is_some()));
    }
    hash_u64(&mut hasher, scene.lights.len() as u64);
    for light in &scene.lights {
        hash_vec3(&mut hasher, light.position);
        hash_vec3(&mut hasher, light.color);
        hash_f32s(&mut hasher, &[light.intensity, light.radius]);
    }
    hash_u64(&mut hasher, scene.capsules.len() as u64);
    for capsule in &scene.capsules {
        hash_vec3(&mut hasher, capsule.a);
        hash_vec3(&mut hasher, capsule.b);
        hash_f32s(&mut hasher, &[
            capsule.radius,
            capsule.radius_b,
            capsule.blend,
            capsule.relief,
            capsule.material.albedo[0],
            capsule.material.albedo[1],
            capsule.material.albedo[2],
            capsule.material.emission,
        ]);
    }
    hash_u64(&mut hasher, scene.spheres.len() as u64);
    for sphere in &scene.spheres {
        hash_vec3(&mut hasher, sphere.center);
        hash_f32s(&mut hasher, &[sphere.radius, sphere.material.albedo[0], sphere.material.albedo[1], sphere.material.albedo[2]]);
    }
    hash_u64(&mut hasher, u64::from(scene.options.holon_pack.is_some()));
    if let Some(pack) = scene.options.holon_pack.as_deref() {
        hash_u64(&mut hasher, pack.region_count as u64);
        hash_u64(&mut hasher, pack.plane_count as u64);
    }
    hex(hasher.finalize().as_slice())
}

pub fn support_digest(support: &FieldSupport, eye: f32) -> String {
    let mut hasher = sha2::Sha256::new();
    hash_f32s(&mut hasher, &[
        support.min_x,
        support.min_z,
        support.cell,
        support.floor_y,
        support.down_y,
        support.spawn[0],
        support.spawn[1],
        support.spawn[2],
        support.spawn_yaw,
        eye,
    ]);
    hash_u64(&mut hasher, support.width as u64);
    hash_u64(&mut hasher, support.height as u64);
    hash_u64(&mut hasher, support.ground.len() as u64);
    for ground in &support.ground {
        hash_u64(&mut hasher, u64::from(ground.is_some()));
        if let Some(y) = ground {
            hash_f32(&mut hasher, *y);
        }
    }
    hash_bytes(&mut hasher, &support.walkable.iter().map(|v| u8::from(*v)).collect::<Vec<_>>());
    hash_bytes(&mut hasher, &support.blocked.iter().map(|v| u8::from(*v)).collect::<Vec<_>>());
    hash_u64(&mut hasher, support.capture.len() as u64);
    for (position, yaw, pitch) in &support.capture {
        hash_vec3(&mut hasher, *position);
        hash_f32s(&mut hasher, &[*yaw, *pitch]);
    }
    hex(hasher.finalize().as_slice())
}

pub fn density_digest(grid: &DensityGrid) -> String {
    let mut hasher = sha2::Sha256::new();
    hash_u64(&mut hasher, grid.dims[0] as u64);
    hash_u64(&mut hasher, grid.dims[1] as u64);
    hash_u64(&mut hasher, grid.dims[2] as u64);
    hash_f32s(&mut hasher, &grid.lo);
    hash_f32(&mut hasher, grid.voxel);
    hash_u64(&mut hasher, u64::from(grid.stored_gain.is_some()));
    if let Some(gain) = grid.stored_gain {
        hash_f32(&mut hasher, gain);
    }
    hash_f32s(&mut hasher, &grid.data);
    hex(hasher.finalize().as_slice())
}

pub fn mesh_digest(geometry: &ObservedGeometry) -> String {
    let mut hasher = sha2::Sha256::new();
    hash_u64(&mut hasher, geometry.triangles.len() as u64);
    for triangle in geometry.triangles.iter() {
        for block in [
            triangle.p0,
            triangle.p1,
            triangle.p2,
            triangle.normal,
            triangle.albedo,
            triangle.uv0,
            triangle.uv1,
            triangle.uv2,
            triangle.corner_normals[0],
            triangle.corner_normals[1],
            triangle.corner_normals[2],
        ] {
            hash_f32s(&mut hasher, &block);
        }
    }
    hash_u64(&mut hasher, geometry.nodes.len() as u64);
    for node in geometry.nodes.iter() {
        hash_f32s(&mut hasher, &node.min);
        hash_f32s(&mut hasher, &node.max);
        hash_u64(&mut hasher, node.first as u64);
        hash_u64(&mut hasher, node.right as u64);
        hash_u64(&mut hasher, node.count as u64);
    }
    hash_u64(&mut hasher, geometry.lightmaps.len() as u64);
    for page in geometry.lightmaps.iter() {
        hash_bytes(&mut hasher, page);
    }
    hash_u64(&mut hasher, geometry.textures.len() as u64);
    for texture in geometry.textures.iter() {
        hash_bytes(&mut hasher, &texture.rgba);
    }
    hash_u64(&mut hasher, geometry.material_textures.len() as u64);
    for texture in geometry.material_textures.iter() {
        hash_u64(&mut hasher, *texture as i64 as u64);
    }
    hash_u64(&mut hasher, geometry.synthetic.len() as u64);
    for material in geometry.synthetic.iter() {
        hash_f32s(&mut hasher, &[
            material.base[0], material.base[1], material.base[2],
            material.accent[0], material.accent[1], material.accent[2],
            material.bullseye, material.transmission, material.ior, material.density,
            material.metallic, material.roughness, material.evidence_gain, material.evidence_ref,
        ]);
        hash_u64(&mut hasher, material.kind as u64);
    }
    hex(hasher.finalize().as_slice())
}

pub fn observed_digest(observed: &ObservedField) -> String {
    let mut hasher = sha2::Sha256::new();
    hash_f32(&mut hasher, observed.cell);
    hash_u64(&mut hasher, observed.views.len() as u64);
    for view in &observed.views {
        hash_str(&mut hasher, &view.name);
        hash_f32s(&mut hasher, &[
            view.position[0], view.position[1], view.position[2],
            view.yaw, view.pitch, view.fov_deg, view.roll,
        ]);
        hash_u64(&mut hasher, view.width as u64);
        hash_u64(&mut hasher, view.height as u64);
        hash_bytes(&mut hasher, &view.rgba);
        hash_u64(&mut hasher, view.depth_width as u64);
        hash_u64(&mut hasher, view.depth_height as u64);
        hash_f32s(&mut hasher, &view.depth);
        hash_u64(&mut hasher, view.excitation_width as u64);
        hash_u64(&mut hasher, view.excitation_height as u64);
        hash_bytes(&mut hasher, &view.excitation);
    }
    hash_u64(&mut hasher, observed.panels.len() as u64);
    for (min, max) in &observed.panels {
        hash_vec3(&mut hasher, *min);
        hash_vec3(&mut hasher, *max);
    }
    hash_u64(&mut hasher, observed.surfels.len() as u64);
    for surfel in &observed.surfels {
        hash_vec3(&mut hasher, surfel.position);
        hash_vec3(&mut hasher, surfel.normal);
        hash_u64(&mut hasher, surfel.count as u64);
        hash_u64(&mut hasher, surfel.agreement as u64);
    }
    hex(hasher.finalize().as_slice())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use rheo_bundle::BundleSection;
    use rheo_dzog::implicate::{
        SeedAtom, SeedBounds, SeedHeat, SeedMaterial, SeedPlane,
    };
    use rheo_dzog::provenance::Origin;
    use std::io::Cursor;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

    fn png_rgba(width: u32, height: u32, pixel: [u8; 4]) -> Vec<u8> {
        let image = image::RgbaImage::from_pixel(width, height, image::Rgba(pixel));
        let mut cursor = Cursor::new(Vec::new());
        image
            .write_to(&mut cursor, image::ImageFormat::Png)
            .expect("encode png");
        cursor.into_inner()
    }

    fn obsv_view(
        name: &str,
        position: [f32; 3],
        yaw: f32,
        pitch: f32,
        fov_deg: f32,
        roll: f32,
        width: u32,
        height: u32,
        png: &[u8],
    ) -> Vec<u8> {
        let mut out = Vec::new();
        for value in position {
            out.extend_from_slice(&value.to_le_bytes());
        }
        for value in [yaw, pitch, fov_deg, roll] {
            out.extend_from_slice(&value.to_le_bytes());
        }
        out.extend_from_slice(&(name.len() as u32).to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(&width.to_le_bytes());
        out.extend_from_slice(&height.to_le_bytes());
        out.extend_from_slice(&(png.len() as u32).to_le_bytes());
        out.extend_from_slice(png);
        out
    }

    fn obsv(entries: &[Vec<u8>]) -> Vec<u8> {
        let mut out = b"OBSV".to_vec();
        out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
        for entry in entries {
            out.extend_from_slice(entry);
        }
        out
    }

    fn dnsv(entries: &[(&str, u32, u32, &[f32])]) -> Vec<u8> {
        let mut out = b"DNSV".to_vec();
        out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
        for (name, width, height, depth) in entries {
            out.extend_from_slice(&(name.len() as u32).to_le_bytes());
            out.extend_from_slice(name.as_bytes());
            out.extend_from_slice(&width.to_le_bytes());
            out.extend_from_slice(&height.to_le_bytes());
            assert_eq!(depth.len(), (*width * *height) as usize);
            for value in *depth {
                out.extend_from_slice(&value.to_le_bytes());
            }
        }
        out
    }

    fn triangle_record(p0: [f32; 3], p1: [f32; 3], p2: [f32; 3], rgb: [f32; 3]) -> Vec<u8> {
        let mut out = Vec::new();
        for value in [p0, p1, p2].into_iter().flatten().chain(rgb) {
            out.extend_from_slice(&value.to_le_bytes());
        }
        out
    }

    fn dmesh1(atlas: bool) -> Vec<u8> {
        let tris = vec![
            triangle_record([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.2, 0.3, 0.4]),
            triangle_record([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.5, 0.5, 0.5]),
        ];
        let mut out = b"DMESH1".to_vec();
        out.extend_from_slice(&(tris.len() as u32).to_le_bytes());
        if atlas {
            out.extend(std::iter::repeat_n(173u8, 128 * 128 * 4));
        }
        for tri in tris {
            out.extend_from_slice(&tri);
        }
        out
    }

    fn dmesh2() -> Vec<u8> {
        let mut out = b"DMESH2".to_vec();
        out.extend_from_slice(&3u32.to_le_bytes());
        out.extend_from_slice(&1u32.to_le_bytes());
        for value in [-1.0f32, -1.0, -1.0, 1.0, 1.0, 1.0] {
            out.extend_from_slice(&value.to_le_bytes());
        }
        out.extend(std::iter::repeat_n(99u8, 128 * 128 * 4));
        let verts = [
            [0.0f32, 0.0, 0.0, 0.1, 0.2],
            [1.0, 0.0, 0.0, 0.3, 0.4],
            [0.0, 1.0, 0.0, 0.5, 0.6],
        ];
        for vert in verts {
            for value in vert {
                out.extend_from_slice(&value.to_le_bytes());
            }
        }
        for index in [0u32, 1, 2] {
            out.extend_from_slice(&index.to_le_bytes());
        }
        out
    }

    fn dmesh34(format: &[u8; 6], inferred: &[u8]) -> Vec<u8> {
        let mut out = format.to_vec();
        let vcount = 4usize;
        let tcount = 2usize;
        out.extend_from_slice(&(vcount as u32).to_le_bytes());
        out.extend_from_slice(&(tcount as u32).to_le_bytes());
        let verts = [
            [0.0f32, 0.0, 0.0, 0.2, 0.3, 0.4, 0.0, 1.0, 0.0],
            [1.0, 0.0, 0.0, 0.5, 0.5, 0.5, 0.0, 1.0, 0.0],
            [0.0, 1.0, 0.0, 0.7, 0.2, 0.1, 0.0, 1.0, 0.0],
            [1.0, 1.0, 0.0, 0.1, 0.2, 0.7, 0.0, 1.0, 0.0],
        ];
        for vert in verts {
            for value in vert {
                out.extend_from_slice(&value.to_le_bytes());
            }
        }
        for index in [0u32, 1, 2, 1, 3, 2] {
            out.extend_from_slice(&index.to_le_bytes());
        }
        if format == b"DMESH4" {
            out.extend_from_slice(inferred);
        }
        out
    }

    fn ddens(version: u8, dims: [u32; 3], lo: [f32; 3], voxel: f32, gain: Option<f32>, cells: &[[f32; 4]]) -> Vec<u8> {
        let mut out = if version == 1 {
            b"DDENS1".to_vec()
        } else {
            b"DDENS2".to_vec()
        };
        for dim in dims {
            out.extend_from_slice(&dim.to_le_bytes());
        }
        for value in lo {
            out.extend_from_slice(&value.to_le_bytes());
        }
        out.extend_from_slice(&voxel.to_le_bytes());
        if version == 2 {
            out.extend_from_slice(&gain.unwrap_or(1.0).to_le_bytes());
        }
        for cell in cells {
            for value in *cell {
                out.extend_from_slice(&value.to_le_bytes());
            }
        }
        out
    }

    fn density_cells(dims: [usize; 3], floor_iy: usize) -> Vec<[f32; 4]> {
        let mut cells = vec![[0.0f32, 0.0, 0.0, 0.0]; dims[0] * dims[1] * dims[2]];
        for iz in 0..dims[2] {
            for ix in 0..dims[0] {
                let index = (iz * dims[1] + floor_iy) * dims[0] + ix;
                cells[index] = [0.5, 0.45, 0.4, 1.0];
            }
        }
        cells
    }

    pub(crate) fn test_bundle() -> Vec<u8> {
        let scene = serde_json::json!({
            "room": {"min": [-1.5, -1.0, -1.5], "max": [1.5, 2.0, 1.5]},
            "camera": {"position": [0.0, -0.5, 0.0], "yaw": 0.0, "pitch": 0.0, "fov_deg": 60.0},
            "panels": [
                {"min": [-1.5, -0.1, -1.5], "max": [1.5, -0.05, 1.5], "albedo": [0.5, 0.48, 0.45]}
            ]
        });
        let scene_bytes = serde_json::to_vec(&scene).unwrap();
        let png = png_rgba(4, 4, [120, 140, 160, 255]);
        let name = "view000";
        let entry = obsv_view(
            name,
            [0.0, -0.5, 0.0],
            0.0,
            0.0,
            60.0,
            0.0,
            4,
            4,
            &png,
        );
        let appearance = obsv(&[entry]);
        // Non-flat dense depth: top half far wall, lower rows slope toward the
        // floor so the shared measured-floor authority finds a valid datum.
        let mut depth = Vec::with_capacity(64);
        for y in 0..8 {
            for x in 0..8 {
                depth.push(if y < 4 {
                    4.0
                } else if (x + y) % 2 == 0 {
                    4.0
                } else {
                    2.5
                });
            }
        }
        let dense = dnsv(&[(name, 8, 8, &depth)]);
        let dims = [8usize, 8, 8];
        let cells = density_cells(dims, 4);
        let density = ddens(
            2,
            [8, 8, 8],
            [-2.0, -2.0, -2.0],
            0.5,
            Some(-0.35),
            &cells,
        );
        let mesh = dmesh34(b"DMESH4", &[0, 1]);
        let mut seed = ImplicateSeed::new(
            0.5,
            SeedBounds::new([-2.0, -2.0, -2.0], [2.0, 2.0, 2.0]).unwrap(),
            2,
            [3u8; 32],
        )
        .unwrap();
        let material = seed
            .push_material(SeedMaterial {
                albedo: [0.5, 0.48, 0.45],
                roughness: 0.8,
                form: 0,
                weight: 1.0,
            })
            .unwrap();
        seed.push_atom(SeedAtom {
            position: [0.0, -0.2, 0.0],
            plane: SeedPlane::new([0.0, 1.0, 0.0], 0.0, 1.0, 1.0).unwrap(),
            distinction: [1.0, 1.0, 0.0, 1.0],
            heat: SeedHeat::new(0.2, 0.4, 0.1, 0.3).unwrap(),
            scale: 0,
            material,
            provenance: Origin::Observed,
            observations: 1,
            residual: 0.01,
        })
        .unwrap();
        let seed = seed.encode().unwrap();
        let field_png = png_rgba(4, 4, [90, 110, 130, 255]);
        let sections = [
            BundleSection { name: "relations", role: "seed", bytes: b"{}" },
            BundleSection { name: "family", role: "seed", bytes: b"{}" },
            BundleSection { name: "constraints", role: "seed", bytes: b"{}" },
            BundleSection { name: "provenance", role: "seed", bytes: b"{}" },
            BundleSection { name: "scene", role: "seed", bytes: &scene_bytes },
            BundleSection { name: "evidence/appearance", role: "evidence", bytes: &appearance },
            BundleSection { name: "evidence/dense", role: "evidence", bytes: &dense },
            BundleSection { name: "evidence/density", role: "evidence", bytes: &density },
            BundleSection { name: "evidence/mesh", role: "evidence", bytes: &mesh },
            BundleSection { name: "field_texture", role: "evidence", bytes: &field_png },
            BundleSection { name: "implicate", role: "seed", bytes: &seed },
        ];
        rheo_bundle::write_seed_bundle(
            serde_json::json!({"fidelity": "inspired"}),
            &sections,
        )
        .unwrap()
    }

    pub(crate) fn temp_bundle(bytes: &[u8]) -> PathBuf {
        let serial = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "dzog-runtime-test-{}-{serial}.rheob",
            std::process::id()
        ));
        std::fs::write(&path, bytes).unwrap();
        path
    }

    #[test]
    fn legacy_dmesh_decoders_accept_valid_and_reject_corrupt_payloads() {
        let plain = decode_mesh_section(&dmesh1(false)).unwrap();
        assert_eq!(plain.format, "DMESH1");
        assert_eq!(plain.geometry.triangles.len(), 2);
        assert_eq!(plain.lightmaps, TableState::Unsupported("DMESH1 plain carries no lightmap atlas"));
        assert!(plain.geometry.lightmaps.is_empty());
        assert!(matches!(plain.textures, TableState::Unsupported(_)));
        assert!(matches!(plain.material_textures, TableState::Unsupported(_)));
        assert!(matches!(plain.synthetic, TableState::Unsupported(_)));

        let atlas = decode_mesh_section(&dmesh1(true)).unwrap();
        assert_eq!(atlas.lightmaps, TableState::Present);
        assert_eq!(atlas.geometry.lightmaps.len(), 1);
        assert_eq!(atlas.geometry.lightmaps[0].len(), 128 * 128 * 4);
        assert!(atlas.geometry.lightmaps[0].iter().all(|byte| *byte == 173));

        let v2 = decode_mesh_section(&dmesh2()).unwrap();
        assert_eq!(v2.format, "DMESH2");
        assert_eq!(v2.geometry.triangles.len(), 1);
        assert_eq!(v2.lightmaps, TableState::Present);
        assert_eq!(v2.geometry.lightmaps[0].len(), 128 * 128 * 4);
        assert!(matches!(v2.textures, TableState::Unsupported(_)));
        assert!(matches!(v2.synthetic, TableState::Unsupported(_)));

        let v3 = decode_mesh_section(&dmesh34(b"DMESH3", &[])).unwrap();
        assert_eq!(v3.format, "DMESH3");
        assert_eq!(v3.geometry.triangles.len(), 2);
        assert_eq!(v3.inferred_triangles, 0);
        assert!(matches!(v3.lightmaps, TableState::Unsupported(_)));
        assert!(matches!(v3.synthetic, TableState::Unsupported(_)));

        let v4 = decode_mesh_section(&dmesh34(b"DMESH4", &[0, 1])).unwrap();
        assert_eq!(v4.format, "DMESH4");
        assert_eq!(v4.geometry.triangles.len(), 2);
        assert_eq!(v4.inferred_triangles, 1);
        assert!(matches!(v4.textures, TableState::Unsupported(_)));
        assert!(matches!(v4.material_textures, TableState::Unsupported(_)));
        assert!(matches!(v4.synthetic, TableState::Unsupported(_)));

        assert!(decode_mesh_section(b"BADMAGIC").is_err());
        assert!(decode_mesh_section(b"DMESH").is_err());
        for mut payload in [dmesh1(false), dmesh1(true), dmesh2(), dmesh34(b"DMESH3", &[]), dmesh34(b"DMESH4", &[0, 1])] {
            payload.pop();
            assert!(decode_mesh_section(&payload).is_err(), "truncated payload accepted");
        }
        let mut huge = b"DMESH1".to_vec();
        huge.extend_from_slice(&u32::MAX.to_le_bytes());
        assert!(decode_mesh_section(&huge).is_err());

        let mut bad_index = dmesh34(b"DMESH4", &[0, 1]);
        let vcount = u32::from_le_bytes(bad_index[6..10].try_into().unwrap()) as usize;
        let ibase = 14 + vcount * 36;
        bad_index[ibase..ibase + 4].copy_from_slice(&99u32.to_le_bytes());
        assert!(decode_mesh_section(&bad_index).is_err());

        let mut bad_v2 = dmesh2();
        let vcount = u32::from_le_bytes(bad_v2[6..10].try_into().unwrap()) as usize;
        let ibase = 14 + 24 + 128 * 128 * 4 + vcount * 20;
        bad_v2[ibase + 4..ibase + 8].copy_from_slice(&7u32.to_le_bytes());
        assert!(decode_mesh_section(&bad_v2).is_err());

        let mut bad_flags = dmesh34(b"DMESH4", &[0, 1]);
        bad_flags.pop();
        assert!(decode_mesh_section(&bad_flags).is_err());

        // DMESH1 must match plain or atlas length exactly: a truncated atlas
        // must not be reinterpreted as a plain section.
        let mut truncated_atlas = dmesh1(true);
        truncated_atlas.pop();
        assert!(decode_mesh_section(&truncated_atlas).is_err());

        // Empty legacy payloads are valid and produce empty geometry/BVH.
        let mut empty1 = b"DMESH1".to_vec();
        empty1.extend_from_slice(&0u32.to_le_bytes());
        let empty1 = decode_mesh_section(&empty1).unwrap();
        assert!(empty1.geometry.triangles.is_empty());
        assert!(empty1.geometry.nodes.is_empty());
        let mut empty3 = b"DMESH3".to_vec();
        empty3.extend_from_slice(&0u32.to_le_bytes());
        empty3.extend_from_slice(&0u32.to_le_bytes());
        let empty3 = decode_mesh_section(&empty3).unwrap();
        assert!(empty3.geometry.triangles.is_empty());
        assert!(empty3.geometry.nodes.is_empty());
    }

    #[test]
    fn legacy_ddens_decoders_accept_valid_and_reject_corrupt_payloads() {
        let dims = [2u32, 2, 2];
        let cells: Vec<[f32; 4]> = (0..8).map(|i| [i as f32, 0.5, 0.25, if i == 3 { 9.0 } else { 0.0 }]).collect();
        let d1 = decode_density(&ddens(1, dims, [-1.0, -2.0, -3.0], 0.25, None, &cells)).unwrap();
        assert_eq!(d1.dims, [2, 2, 2]);
        assert_eq!(d1.lo, [-1.0, -2.0, -3.0]);
        assert_eq!(d1.voxel, 0.25);
        assert_eq!(d1.stored_gain, None);
        assert_eq!(d1.gain_with(None), 1.2);
        assert_eq!(d1.gain_with(Some(0.4)), 0.4);
        assert_eq!(d1.data.len(), 32);
        assert_eq!(d1.occupancy().len(), 8);

        let d2 = decode_density(&ddens(2, dims, [0.0; 3], 1.0, Some(-0.35), &cells)).unwrap();
        assert_eq!(d2.stored_gain, Some(-0.35));
        assert_eq!(d2.gain_with(None), -0.35);
        assert_eq!(d2.occupancy().len(), 8);
        assert_eq!(d2.occupancy()[3], 9.0);
        assert!(d2.occupied_at([1.5, 1.5, 0.5]));
        assert!(!d2.occupied_at([100.0, 0.0, 0.0]));

        let valid1 = ddens(1, dims, [0.0; 3], 1.0, None, &cells);
        let valid2 = ddens(2, dims, [0.0; 3], 1.0, Some(-0.35), &cells);
        assert!(decode_density(b"BAD").is_err());
        assert!(decode_density(b"DDENS1").is_err());
        let mut bad_magic = valid1.clone();
        bad_magic[0] = b'X';
        assert!(decode_density(&bad_magic).is_err());
        let mut zero_dim = valid1.clone();
        zero_dim[6..10].copy_from_slice(&0u32.to_le_bytes());
        assert!(decode_density(&zero_dim).is_err());
        let mut bad_voxel = valid1.clone();
        bad_voxel[30..34].copy_from_slice(&0.0f32.to_le_bytes());
        assert!(decode_density(&bad_voxel).is_err());
        let mut nan_voxel = valid1.clone();
        nan_voxel[30..34].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(decode_density(&nan_voxel).is_err());
        let mut overflow = valid1.clone();
        overflow[6..10].copy_from_slice(&u32::MAX.to_le_bytes());
        overflow[10..14].copy_from_slice(&u32::MAX.to_le_bytes());
        overflow[14..18].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(decode_density(&overflow).is_err());
        let mut truncated = valid1.clone();
        truncated.pop();
        assert!(decode_density(&truncated).is_err());
        let mut truncated_gain = valid2.clone();
        truncated_gain.truncate(36);
        assert!(decode_density(&truncated_gain).is_err());
        let mut nan_gain = valid2.clone();
        nan_gain[34..38].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(decode_density(&nan_gain).is_err());
        let mut truncated2 = valid2.clone();
        truncated2.pop();
        assert!(decode_density(&truncated2).is_err());
        let mut nan_cell = valid1.clone();
        nan_cell[34..38].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(decode_density(&nan_cell).is_err());
    }

    #[test]
    fn headless_and_window_adapters_produce_identical_runtime_digests() {
        let bytes = test_bundle();
        let path = temp_bundle(&bytes);
        let headless = load_headless_runtime(&path).unwrap();
        let window = load_window_runtime(&path).unwrap();
        assert_eq!(headless.scene_digest(), window.scene_digest());
        assert!(headless.support_digest().is_some());
        assert_eq!(headless.support_digest(), window.support_digest());
        assert!(headless.density_digest().is_some());
        assert_eq!(headless.density_digest(), window.density_digest());
        assert!(headless.mesh_digest().is_some());
        assert_eq!(headless.mesh_digest(), window.mesh_digest());
        assert_eq!(headless.observed_digest(), window.observed_digest());
        assert!(headless.field_texture_digest().is_some());
        assert_eq!(headless.field_texture_digest(), window.field_texture_digest());
        assert_eq!(headless.carrier, window.carrier);
        assert_eq!(headless.effective_carrier(), window.effective_carrier());
        assert_eq!(headless.scene_floor, window.scene_floor);
        assert_eq!(headless.scene_floor_source, window.scene_floor_source);
        assert_eq!(headless.processes, window.processes);
        // Route/closure diagnostics consumed by the window are the same shared
        // computation over the decoded seed and residency.
        assert_eq!(
            headless.route_closure_diagnostics(),
            window.route_closure_diagnostics()
        );
        assert_eq!(
            headless.processes.manifest_json(),
            window.processes.manifest_json()
        );
        assert_eq!(headless.processes.source, window.processes.source);
        assert!(headless.carrier.has_depth_views);
        assert!(!headless.carrier.flat_depth);
        assert!(headless.carrier.witness_warp);
        assert_eq!(
            headless.mesh.as_ref().unwrap().inferred_triangles,
            1
        );
        assert!(headless
            .mesh
            .as_ref()
            .unwrap()
            .geometry
            .triangles
            .len()
            == 2);
        assert_eq!(headless.observed.views.len(), 1);
        assert_eq!(headless.observed.views[0].depth_width, 8);
        let support = &headless.support.as_ref().unwrap().support;
        assert!(support.walkable.iter().any(|walkable| *walkable));
        assert_eq!(support.floor_y, window.support.as_ref().unwrap().support.floor_y);

        // Preloaded-scene adapters (the path used by play::record and
        // play_window::new) must carry the same state.
        let (_, scene, _, _) = crate::play::load_scene(&path).unwrap();
        let scene = scene.unwrap();
        let config = crate::config::resolve_layers(crate::config::ConfigLayers {
            bundle: crate::config::load_bundle_config(&path).unwrap(),
            cli: Some(RunConfig::default()),
            ..Default::default()
        })
        .unwrap();
        let headless_pre =
            headless_scene_runtime(&path, Some(scene.clone()), &config).unwrap();
        let window_pre = window_scene_runtime(&path, Some(scene), &config).unwrap();
        assert_eq!(headless_pre.scene_digest(), window_pre.scene_digest());
        assert_eq!(headless_pre.support_digest(), window_pre.support_digest());
        assert_eq!(headless_pre.density_digest(), window_pre.density_digest());
        assert_eq!(headless_pre.mesh_digest(), window_pre.mesh_digest());
        assert_eq!(headless_pre.observed_digest(), window_pre.observed_digest());
        assert_eq!(headless_pre.field_texture_digest(), window_pre.field_texture_digest());
        assert_eq!(headless_pre.carrier, window_pre.carrier);
        assert_eq!(headless_pre.scene_digest(), headless.scene_digest());
        assert_eq!(headless_pre.support_digest(), headless.support_digest());
        assert_eq!(headless_pre.processes, window_pre.processes);
        assert_eq!(headless_pre.scene_floor, headless.scene_floor);
        assert_eq!(headless_pre.scene_floor, headless_pre.support.as_ref().unwrap().support.floor_y);
        assert_eq!(headless_pre.scene_floor_source, "support");

        // Route inputs share the decoded seed and derive equal reports.
        let options = WindowOptions::default();
        let route_headless = headless.route_input(options).unwrap();
        let route_window = window.route_input(options).unwrap();
        assert_eq!(
            route_headless.report(None),
            route_window.report(None)
        );
        assert_eq!(route_headless.walk_path(), route_window.walk_path());

        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn headless_and_window_runtime_layer_presentation_parity() {
        let bytes = test_bundle();
        let path = temp_bundle(&bytes);
        let headless = load_headless_runtime(&path).unwrap();
        let window = load_window_runtime(&path).unwrap();
        let style = crate::play::load_style(&path).unwrap();
        let actor = crate::play::SessionActor {
            position: [0.25, 0.0, -0.25],
            yaw: 0.5,
            radius: 0.3,
            distance: 0.0,
            speed: 0.0,
        };
        let items = vec![crate::play::Interactable {
            position: [0.5, 0.0, -0.5],
            radius: 1.2,
            action: crate::play::ActionKind::Pickup,
            state: 0,
            span: 0.0,
        }];
        let mut timeline_h = headless.processes.clone();
        let mut timeline_w = window.processes.clone();
        let ids_h = crate::presentation::RuntimeLayerIds::ingest(
            &mut timeline_h,
            crate::presentation::RuntimeLayerInputs {
                style: Some(&style),
                actor: Some(&actor),
                interactables: &items,
                overlay: None,
                width: 320,
                height: 180,
            },
        )
        .unwrap();
        let ids_w = crate::presentation::RuntimeLayerIds::ingest(
            &mut timeline_w,
            crate::presentation::RuntimeLayerInputs {
                style: Some(&style),
                actor: Some(&actor),
                interactables: &items,
                overlay: None,
                width: 320,
                height: 180,
            },
        )
        .unwrap();
        assert_eq!(ids_h, ids_w);
        let frame_h = crate::presentation::PresentationFrame::compose(&timeline_h);
        let frame_w = crate::presentation::PresentationFrame::compose(&timeline_w);
        assert_eq!(frame_h, frame_w);
        assert_eq!(frame_h.world_digest(), frame_w.world_digest());
        assert_eq!(frame_h.recorded_json(), frame_w.recorded_json());
        assert_eq!(
            timeline_h.manifest_json()["world_digest"],
            timeline_w.manifest_json()["world_digest"]
        );
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn headless_and_window_walk_parity_at_fixed_clock_step() {
        let bytes = test_bundle();
        let path = temp_bundle(&bytes);
        let headless = load_headless_runtime(&path).unwrap();
        let window = load_window_runtime(&path).unwrap();
        let support_h = headless.support.as_ref().unwrap().support.clone();
        let support_w = window.support.as_ref().unwrap().support.clone();
        let eye_h = headless.support.as_ref().unwrap().eye;
        let eye_w = window.support.as_ref().unwrap().eye;
        let scene_h = headless.scene.clone();
        let scene_w = window.scene.clone();
        let mut actor_h = crate::play::SessionActor::spawn_on_support(
            &scene_h,
            &support_h,
            scene_h.camera.yaw,
        );
        let mut actor_w = crate::play::SessionActor::spawn_on_support(
            &scene_w,
            &support_w,
            scene_w.camera.yaw,
        );
        let mut clock_h = FrameClock::new(30.0);
        let mut clock_w = FrameClock::new(30.0);
        let control = crate::play::Control {
            forward: 1.0,
            strafe: 0.25,
            turn: 0.15,
        };
        let mut positions_h = Vec::new();
        let mut positions_w = Vec::new();
        let walk = RunConfig::default().walk;
        for _ in 0..60 {
            let dt_h = clock_h.advance();
            let dt_w = clock_w.advance();
            assert_eq!(dt_h.to_bits(), dt_w.to_bits());
            actor_h.step_control_on_support_config(&support_h, control, dt_h, &walk);
            actor_w.step_control_on_support_config(&support_w, control, dt_w, &walk);
            let camera_h = actor_h.first_person_camera_on_support(&scene_h, &support_h, eye_h);
            let camera_w = actor_w.first_person_camera_on_support(&scene_w, &support_w, eye_w);
            positions_h.push((
                actor_h.position.map(f32::to_bits),
                camera_h.position.map(f32::to_bits),
                camera_h.yaw.to_bits(),
                camera_h.pitch.to_bits(),
            ));
            positions_w.push((
                actor_w.position.map(f32::to_bits),
                camera_w.position.map(f32::to_bits),
                camera_w.yaw.to_bits(),
                camera_w.pitch.to_bits(),
            ));
        }
        assert_eq!(positions_h, positions_w);
        assert_eq!(actor_h.distance.to_bits(), actor_w.distance.to_bits());
        // The process channel stays on the same shared frame clock.
        let mut timeline_h = headless.processes.clone();
        let mut timeline_w = window.processes.clone();
        timeline_h.sync_frame_clock(&clock_h).unwrap();
        timeline_w.sync_frame_clock(&clock_w).unwrap();
        assert_eq!(timeline_h, timeline_w);
        assert_eq!(timeline_h.set.clock.frame_hz.to_bits(), timeline_w.set.clock.frame_hz.to_bits());
        assert_eq!(timeline_h.set.clock.time_s.to_bits(), timeline_w.set.clock.time_s.to_bits());
        assert!(actor_h.distance > 0.0, "walk made no progress");
        let goal = [
            support_h.spawn[0] + 0.5,
            support_h.spawn[1],
            support_h.spawn[2] - 0.5,
        ];
        let walk_h = crate::nav::field_walk(&support_h, support_h.spawn, goal);
        let walk_w = crate::nav::field_walk(&support_w, support_w.spawn, goal);
        assert!(walk_h.is_some());
        assert_eq!(walk_h.as_ref().map(|w| w.path.len()), walk_w.as_ref().map(|w| w.path.len()));
        if let (Some(a), Some(b)) = (walk_h, walk_w) {
            assert_eq!(a.length_m.to_bits(), b.length_m.to_bits());
            assert_eq!(a.reached, b.reached);
            for (p, q) in a.path.iter().zip(&b.path) {
                assert_eq!(p.map(f32::to_bits), q.map(f32::to_bits));
            }
        }
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn slide_rebase_and_return_are_bit_exact_on_the_shared_clock() {
        let bytes = test_bundle();
        let path = temp_bundle(&bytes);
        let runtime = load_window_runtime(&path).unwrap();
        let support = runtime.support.as_ref().unwrap().support.clone();
        let eye = runtime.support.as_ref().unwrap().eye;
        let scene = runtime.scene.clone();
        let mut actor = crate::play::SessionActor::spawn_on_support(
            &scene,
            &support,
            scene.camera.yaw,
        );
        let control = crate::play::Control {
            forward: 1.0,
            strafe: 0.0,
            turn: 0.1,
        };
        let mut clock = FrameClock::new(30.0);
        let mut timeline = runtime.processes.clone();
        let id = timeline.next_id();
        timeline
            .ingest(crate::process_runtime::actor_process(id, &actor, 0, 0))
            .unwrap();
        let walk = RunConfig::default().walk;
        for _ in 0..10 {
            let dt = clock.advance();
            timeline.sync_frame_clock(&clock).unwrap();
            actor.step_control_on_support_config(&support, control, dt, &walk);
        }
        let actor_bits = (
            actor.position.map(f32::to_bits),
            actor.yaw.to_bits(),
            actor.distance.to_bits(),
        );
        let branch = timeline.branch().unwrap();
        let branch_states = timeline.sample();
        // Slide the support and advance the clock; rebase marks the
        // discontinuity epoch and derived states re-derive from time alone.
        let mut slid = support.clone();
        slid.shift([0.0, 0.0, -0.5]);
        for _ in 0..5 {
            let dt = clock.advance();
            timeline.sync_frame_clock(&clock).unwrap();
            slid.shift([0.0, 0.0, -0.5]);
            let _ = dt;
        }
        timeline.rebase_frame_clock(&clock).unwrap();
        assert!(timeline.set.clock.epoch > branch.clock.epoch);
        // Return to the branched time on the same clock: states are bit-exact.
        let returned = timeline.replay_at(branch.clock.time_s).unwrap();
        assert_eq!(returned, branch_states);
        for (a, b) in returned.iter().zip(&branch_states) {
            assert_eq!(a.1.phase.to_bits(), b.1.phase.to_bits());
            assert_eq!(a.1.alpha.to_bits(), b.1.alpha.to_bits());
        }
        // Branch/restore returns the whole runtime state (actor, support,
        // process clock/epoch) bit-exact and replays identically after restore.
        timeline.restore(&branch).unwrap();
        assert_eq!(timeline.set.clock, branch.clock);
        assert_eq!(timeline.sample(), branch_states);
        let mut restored_support = support.clone();
        let mut restored_actor = crate::play::SessionActor {
            position: [
                f32::from_bits(actor_bits.0[0]),
                f32::from_bits(actor_bits.0[1]),
                f32::from_bits(actor_bits.0[2]),
            ],
            yaw: f32::from_bits(actor_bits.1),
            radius: actor.radius,
            distance: f32::from_bits(actor_bits.2),
            speed: actor.speed,
        };
        let mut clock_a = FrameClock::new(30.0);
        for _ in 0..10 {
            clock_a.advance();
        }
        let mut clock_b = FrameClock::new(30.0);
        for _ in 0..10 {
            let dt = clock_b.advance();
            let _ = dt;
        }
        assert_eq!(clock_a.time().to_bits(), clock_b.time().to_bits());
        let mut reference_actor = restored_actor.clone();
        let mut reference_support = restored_support.clone();
        for _ in 0..5 {
            let dt = 1.0 / 30.0;
            restored_actor.step_control_on_support_config(
                &restored_support,
                control,
                dt,
                &walk,
            );
            reference_actor.step_control_on_support_config(
                &reference_support,
                control,
                dt,
                &walk,
            );
            restored_support.shift([0.0, 0.0, -0.5]);
            reference_support.shift([0.0, 0.0, -0.5]);
        }
        assert_eq!(
            restored_actor.position.map(f32::to_bits),
            reference_actor.position.map(f32::to_bits)
        );
        assert_eq!(restored_actor.yaw.to_bits(), reference_actor.yaw.to_bits());
        assert_eq!(
            restored_actor.distance.to_bits(),
            reference_actor.distance.to_bits()
        );
        assert_eq!(
            restored_support.min_z.to_bits(),
            reference_support.min_z.to_bits()
        );
        let camera = restored_actor.first_person_camera_on_support(
            &scene,
            &restored_support,
            eye,
        );
        assert!(camera.position.iter().all(|v| v.is_finite()));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn witness_warp_disabled_disables_observed_depth_pass() {
        let bytes = test_bundle();
        let path = temp_bundle(&bytes);
        let runtime = load_headless_runtime(&path).unwrap();
        let config = CarrierConfig {
            witness_warp: Some(false),
            ..Default::default()
        };
        let carrier = observed_carrier(&runtime.observed, &config);
        assert!(carrier.has_depth_views && !carrier.flat_depth);
        assert!(!carrier.witness_warp);
        assert!(!carrier.observed_depth_pass);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn scene_runtime_uses_resolved_config_without_direct_env_reads() {
        let bytes = test_bundle();
        let path = temp_bundle(&bytes);
        let (_, scene, _, _) = crate::play::load_scene(&path).unwrap();
        let scene = scene.unwrap();
        let base = crate::config::resolve_layers(crate::config::ConfigLayers {
            bundle: crate::config::load_bundle_config(&path).unwrap(),
            cli: Some(RunConfig::default()),
            ..Default::default()
        })
        .unwrap();
        let baseline = SceneRuntime::load_with_scene_config(&path, scene.clone(), &base).unwrap();
        assert_eq!(baseline.config, base);
        assert_eq!(baseline.config.digest(), base.digest());

        let vars = [
            ("RHEO_WALK_FLOOR", "99.0,-99.0"),
            ("RHEO_WALK_CELL", "9.0"),
            ("RHEO_WALK_EYE", "9.0"),
            ("RHEO_DENSITY_GAIN", "77.0"),
            ("RHEO_NO_DENSITY", "1"),
            ("RHEO_NO_OBSERVED_FIELD", "1"),
            ("RHEO_NO_WITNESS_WARP", "1"),
            ("RHEO_NO_OBSERVED_DEPTH", "1"),
            ("RHEO_NO_FIELD_TEXTURE", "1"),
            ("RHEO_MESH_OVERRIDE", "/nonexistent/mesh"),
        ];
        let guard = crate::config::env_compat_lock();
        let saved: Vec<(String, Option<std::ffi::OsString>)> = vars
            .iter()
            .map(|(name, value)| {
                let old = rheo_env::var_os(name);
                // SAFETY: serialized by env_compat_lock against compat reads.
                unsafe { std::env::set_var(name, value) };
                ((*name).to_string(), old)
            })
            .collect();
        let same =
            SceneRuntime::load_with_scene_config(&path, scene.clone(), &base).unwrap();
        let mut changed = base.clone();
        changed.config.walk.cell = Some(0.4);
        changed.config.walk.floor = Some([-0.75, -1.0]);
        changed.config.walk.eye = Some(1.25);
        changed.config.carrier.witness_warp = Some(false);
        changed.config.carrier.observed_depth = Some(false);
        changed.config.carrier.field_texture = Some(false);
        let typed = SceneRuntime::load_with_scene_config(&path, scene.clone(), &changed).unwrap();
        let mut no_density = base.clone();
        no_density.config.density.disable = Some(true);
        let disabled =
            SceneRuntime::load_with_scene_config(&path, scene, &no_density).unwrap();
        for (name, old) in saved {
            // SAFETY: serialized by env_compat_lock against compat reads.
            unsafe {
                match old {
                    Some(value) => std::env::set_var(&name, value),
                    None => std::env::remove_var(&name),
                }
            }
        }
        drop(guard);

        // Direct environment switches had no effect on SceneRuntime; only the
        // explicitly passed typed config did.
        assert_eq!(same.support_digest(), baseline.support_digest());
        assert_eq!(same.density_digest(), baseline.density_digest());
        assert_eq!(same.field_texture_digest(), baseline.field_texture_digest());
        assert_eq!(same.carrier, baseline.carrier);
        assert!(same.effective_carrier().witness_warp);
        assert_eq!(same.walk_cell, DEFAULT_WALK_CELL);
        assert!(same.field_texture.is_some());

        assert_eq!(typed.walk_cell, 0.4);
        assert!(typed.field_texture.is_none());
        assert!(!typed.carrier.witness_warp);
        assert!(!typed.carrier.observed_depth_pass);
        let support = typed.support.as_ref().expect("typed support");
        assert!((support.support.cell - 0.4).abs() < 1.0e-6);
        assert!((support.support.floor_y + 0.75).abs() < 1.0e-6);
        assert!((support.eye - 1.25).abs() < 1.0e-6);
        assert!(disabled.density.is_none());
        assert!(disabled.support.is_none());
        let _ = std::fs::remove_file(path);
    }
    #[test]
    fn observed_share_summary_reports_fractions_and_zero_denominators() {
        let share = observed_share_summary(20, 300, 12.5, 1, 5, 10, 90);
        assert_eq!(share.views, 20);
        assert_eq!(share.source_frames, 300);
        assert!((share.observed_span_m - 12.5).abs() < 1.0e-6);
        assert_eq!(share.observed_frames, 1);
        assert_eq!(share.inferred_frames, 5);
        assert!((share.observed_frame_share - 1.0 / 6.0).abs() < 1.0e-5);
        assert_eq!(share.observed_surfaces, 10);
        assert_eq!(share.inferred_surfaces, 90);
        assert!((share.observed_surface_share - 0.1).abs() < 1.0e-5);
        let empty = observed_share_summary(0, 0, f32::NAN, 0, 0, 0, 0);
        assert_eq!(empty.observed_frame_share, 0.0);
        assert_eq!(empty.observed_surface_share, 0.0);
        assert_eq!(empty.observed_span_m, 0.0);
    }

    #[test]
    fn observed_handoff_boundary_is_shared_with_bounded_transition() {
        let start = observed_handoff(0.0, true, false, false, false, 0.5);
        assert!(!start.hidden);
        assert_eq!(start.transition, 0.0);
        assert!(!observed_handoff(0.49, true, false, false, false, 0.5).hidden);
        assert!(observed_handoff(0.50, true, false, false, false, 0.5).hidden);
        // A measured multi-view envelope holds observed evidence across its
        // baseline (clamped to at least the near-view pocket), with a bounded
        // transition before the boundary.
        assert!(!observed_handoff(1.6, true, false, false, false, 2.07).hidden);
        assert_eq!(observed_handoff(1.6, true, false, false, false, 2.07).transition, 0.0);
        assert!(!observed_handoff(2.0, true, false, false, false, 2.07).hidden);
        let mid = observed_handoff(2.0, true, false, false, false, 2.07);
        assert!(mid.transition > 0.7 && mid.transition < 1.0, "transition {}", mid.transition);
        assert!(observed_handoff(2.07, true, false, false, false, 2.07).hidden);
        let playback = observed_handoff(10.0, true, true, false, false, 0.5);
        assert!(!playback.hidden);
        assert!(playback.playback);
        assert!(observed_handoff(0.0, true, false, true, false, 0.5).hidden);
        assert!(observed_handoff(0.01, true, false, false, true, 0.5).hidden);
        assert_eq!(observed_handoff(0.01, true, false, false, true, 0.5).transition, 0.0);
    }

    #[test]
    fn observed_handoff_afterglow_is_bounded_and_monotone() {
        for planar in [false, true] {
            let total = observed_handoff_afterglow_frames(planar);
            let weights: Vec<f32> = (1..=total)
                .rev()
                .map(|remaining| observed_handoff_afterglow_weight(remaining, total))
                .collect();
            assert_eq!(
                weights,
                (1..=total)
                    .rev()
                    .map(|remaining| (remaining - 1) as f32 / total as f32)
                    .collect::<Vec<_>>()
            );
            assert!(weights.windows(2).all(|pair| pair[0] > pair[1]));
            assert_eq!(observed_handoff_afterglow_weight(0, total), 0.0);
            assert_eq!(observed_handoff_afterglow_weight(1, total), 0.0);
        }
        assert_eq!(observed_handoff_afterglow_frames(false), 4);
        assert_eq!(observed_handoff_afterglow_frames(true), 12);
    }

    #[test]
    fn planar_sheet_requires_tight_robust_depth_spread() {
        let field = |depth: Vec<f32>| ObservedField {
            views: vec![ObservedView {
                name: "v".into(),
                position: [0.0; 3],
                yaw: 0.0,
                pitch: 0.0,
                fov_deg: 60.0,
                roll: 0.0,
                width: 1,
                height: 1,
                rgba: vec![0; 4],
                depth_width: 32,
                depth_height: 32,
                depth,
                excitation: Vec::new(),
                excitation_width: 0,
                excitation_height: 0,
            }],
            panels: Vec::new(),
            surfels: Vec::new(),
            cell: 0.0,
        };
        let config = CarrierConfig::default();
        let sheet = observed_carrier(&field(vec![2.0; 32 * 32]), &config);
        assert!(sheet.has_depth_views && sheet.flat_depth && sheet.planar_sheet);
        let mut varying = vec![1.9f32; 32 * 32];
        for (index, value) in varying.iter_mut().enumerate() {
            if index % 10 == 0 {
                *value = 1.68;
            } else if index % 10 == 5 {
                *value = 2.12;
            }
        }
        let raycaster = observed_carrier(&field(varying), &config);
        assert!(!raycaster.flat_depth, "range leaves the flat-depth bound");
        assert!(
            !raycaster.planar_sheet,
            "robust spread above 12% is a curved/3D carrier, not a planar chart"
        );
        // A 9% depth-model bias on a genuine 2D screen remains a planar chart.
        let biased = field(
            (0..32 * 32)
                .map(|index| if index % 10 == 0 { 1.04 } else { 1.14 })
                .collect(),
        );
        assert!(observed_carrier(&biased, &config).planar_sheet);
    }

    #[test]
    fn observed_view_radius_measures_farthest_certified_view() {
        let view = |name: &str, position: [f32; 3]| ObservedView {
            name: name.into(),
            position,
            yaw: 0.0,
            pitch: 0.0,
            fov_deg: 60.0,
            roll: 0.0,
            width: 0,
            height: 0,
            rgba: Vec::new(),
            depth_width: 0,
            depth_height: 0,
            depth: Vec::new(),
            excitation: Vec::new(),
            excitation_width: 0,
            excitation_height: 0,
        };
        assert_eq!(observed_view_radius(&[]), 0.0);
        assert_eq!(observed_view_radius(&[view("a", [1.0, 2.0, 3.0])]), 0.0);
        let views = [
            view("a", [0.0, 0.0, 0.0]),
            view("b", [3.0, 0.0, 4.0]),
            view("c", [1.0, 0.0, 0.0]),
        ];
        assert!((observed_view_radius(&views) - 5.0).abs() < 1.0e-5);
    }

}

