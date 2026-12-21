//! Observed room set of a source level.
//!
//! A video of a level exposes a set of rooms, not one room. This module reads
//! sampled frames from the whole source video and derives the ordered observed
//! room motifs (spatial material p-sets for wall, accent/trim, floor and
//! ceiling). The inference closure (`unfoldment::architecture_plan`) repeats
//! this whole observed room set as the level period instead of stamping one
//! room forever.
//!
//! The observation is generic and video-only: no game name and no palette role
//! heuristic. The screen border/overlay band comes from the frame edges; a
//! frame whose world window is flat/card/wash is a UI/menu card and is not a
//! world observation. Surviving frames are assigned to whole-video spatial
//! places by the observer camera pose track (nearest spatial place, never
//! colour); planar captures without poses keep the appearance fallback. Each
//! place yields an observed room:
//! its modal wall p-set (excluding the global ceiling/floor support p-sets),
//! a secondary accent p-set, and the floor/ceiling p-sets of its support
//! bands. Lit colour is normalised to reflectance with the same law the
//! enfolder uses for seed materials; observed radiance never becomes albedo
//! directly.

use sha2::{Digest, Sha256};

use crate::implicate::{
    ImplicateSeed, MAX_SEED_MATERIALS, SeedBiome, SeedFeature, SeedMaterial, SeedRoom,
    feature_provenance_code, feature_provenance_from,
};
use crate::observed_world::{
    APPEARANCE_ORDER_CLASS_EDGE, APPEARANCE_ORDER_CLASS_FACE,
    APPEARANCE_ORDER_CLASS_MORTAR, APPEARANCE_ORDER_GRID_SIDE,
    FeatureSilhouette, MeasuredRadiance, AppearanceOrder,
    AppearanceRecord, ContactRelation, MaterialAppearance, MaterialMergePolicy,
    MAX_TRACK_SAMPLES, OBSERVED_WORLD_SCHEMA, ObjectAttachment, ObjectDetail, ObservedContact,
    ObservedFeature, ObservedMaterial, ObservedRegion, ObservedWorld, PortalGeometry,
    ProcessTrack, RegionSupport, SpatialFormStats, SupportSpace, SurfacePatch, TemporalMode,
    TrackEvent, TrackEventKind, TrackSample, TrackTrajectory, TransitionMotor,
    appearance_order_grid_cell, observed_evidence_provenance,
};
use crate::provenance::{Origin, ProvenanceRecord};
use crate::tuning::AppearanceConfig;
use crate::residual_refine::{
    MaterialTarget, ObjectTarget, ResidualConfig, refine_observed_world_with_objects_and_holdout,
};
use crate::implicate::SeedBiomeMethods as _;

/// Magic of a bundle `observed/rooms` section.
pub const ROOM_SECTION_MAGIC: [u8; 4] = *b"ROOM";
/// Binary format version.
pub const ROOM_SECTION_VERSION: u32 = 2;
/// Geometry-derived sky/unbounded depth gate (metres); shared with HV2 bridges.
pub(crate) const SKY_UNBOUNDED_DEPTH_M: f32 = 40.0;
/// Hard bound on observed room records.
pub const MAX_OBSERVED_ROOMS: usize = 64;

const QUANT_BINS: usize = 512;
/// Structural place merge tolerance for planar/film frames without observer
/// poses. The descriptor is a palette/brightness-free spatial layout: per-cell
/// mean-subtracted luminance, edge-magnitude and relative edge-density grids
/// on an 8x8 grid (no separate horizontal/vertical normalisation).
const PLACE_STRUCTURE_TOLERANCE: f32 = 0.01;
const PLACE_GRID: usize = 8;
/// Balance weights keeping the luminance layout, edge magnitude and edge
/// density grids commensurate in the structural descriptor.
const PLACE_LUMA_SCALE: f32 = 0.1;
const PLACE_EDGE_MAG_SCALE: f32 = 0.25;
const PLACE_EDGE_DENSITY_SCALE: f32 = 2.0;
/// An edge pixel is structurally dense when its luma gradient exceeds this
/// multiple of the frame's mean gradient.
const PLACE_EDGE_DENSITY_FACTOR: f64 = 2.0;
const PLACE_EDGE_GRADIENT_FLOOR: f64 = 1.0e-5;
/// Fixed refinement iterations for deterministic bounded place clustering.
const PLACE_KMEANS_ITERS: usize = 12;
/// Temporal persistence fraction of the median nearest-neighbour descriptor
/// distance: the previous place wins ties unless another centroid is closer
/// by more than this fraction. Reset across refused/unknown frames.
const PLACE_TEMPORAL_HYSTERESIS: f32 = 0.2;
/// Screen border/background distance (max channel diff, 0..255).
const BORDER_DISTANCE: u8 = 14;
const MIN_MEAN: f32 = 2.0;
const MIN_STD: f32 = 5.0;
/// A screen card/title/intermission frame has one coarse background color
/// covering nearly half the world window (measured on a 16-level RGB cube).
/// A 3D view's ceiling, walls and floor split that mass; a card keeps one
/// background color with glyphs/art on top and either shares it across the
/// top/bottom bands or carries sparse low-edge lettering.
const CARD_MODAL_SHARE: f32 = 0.48;
const CARD_EDGE_FRACTION: f32 = 0.20;
const CARD_BAND_MODAL_SHARE: f32 = 0.30;
/// A dark scene with black ceiling/floor shares one dark modal bin; only a
/// genuinely lit flat background is a screen card by the band-share rule
/// (dark cards with glyphs/edge detail are still caught by edge density).
const CARD_MODAL_MIN_LUMA: f32 = 20.0;
/// A full-screen color wash (damage flash / fade overlay) is one channel
/// dominating the whole world window without the same-chroma persistence of a
/// real coloured room in the adjacent sampled frames.
const OVERLAY_CHANNEL_MARGIN: i32 = 30;
const OVERLAY_MONO_FRACTION: f32 = 0.72;
const OVERLAY_NEIGHBOR_LIMIT: f32 = 0.35;
/// Colours this close to the global floor/ceiling support p-set are support
/// (not wall) materials when selecting a room's wall p-set.
const SUPPORT_COLOUR_DISTANCE: f32 = 28.0;
/// A secondary wall p-set needs this share of wall pixels to be the accent.
const ACCENT_MIN_SHARE: f32 = 0.02;
/// Minimum chromaticity-direction separation between the modal wall colour and
/// a distinct accent p-set (normalized RGB L2 distance).
const ACCENT_CHROMA_DISTANCE: f32 = 0.20;
/// Observed feature emission is a normalized cue, capped so an isolated
/// bright pixel cluster from one room cannot dominate the global light rig
/// (the closure applies `OBSERVED_LUMINAIRE_EMISSION_GAIN` to lamp cues).
const FEATURE_EMISSION_MAX: f32 = 0.30;
/// Two measured support bands with the same de-lit reflectance still keep
/// separate material p-sets when their world-space radiance means/std differ
/// beyond these tolerances (e.g. a lit ceiling grid vs a mid-grey wall).
const RADIANCE_LUMA_MERGE_TOLERANCE: f32 = 0.06;
const RADIANCE_STD_MERGE_TOLERANCE: f32 = 0.10;
const WALL_COVERAGE_DISTANCE: f32 = 55.0;
/// A support pixel enters the residual mask when its lifted colour differs
/// from the support's surface p-set by more than this measured distance.
/// This is a residual-magnitude gate, never a hue/range threshold.
const FEATURE_RESIDUAL_DISTANCE: f32 = WALL_COVERAGE_DISTANCE;
const FEATURE_BRIGHT_LUMA: f32 = 0.85;
/// A localized feature track occupies a bounded share of the observed window.
const FEATURE_MIN_SHARE: f32 = 0.004;
const FEATURE_MAX_SHARE: f32 = 0.08;
/// Structured bright residuals (ceiling light grids, wall strips/windows, 2D
/// glow cards) may span a larger share of the support band than ordinary
/// texture residuals; promotion requires measured brightness over the support
/// band and non-wash structure, with a hard structural budget.
const FEATURE_STRUCTURED_MAX_SHARE: f32 = 0.35;
/// Tracked object/feature cap per support. Feature materials are interned
/// via `intern_observed_material`, so richer object lists stay deduplicated.
const FEATURE_MAX_PER_SUPPORT: usize = 12;
/// Residual feature anchors within this normalized screen distance in the same
/// region/support p-set describe the same measured component; keep the
/// strongest track and merge the duplicate instead of emitting two p-sets.
const FEATURE_ANCHOR_DEDUP_RADIUS: f32 = 0.08;
const FEATURE_COMPONENT_MIN_PIXELS: usize = 6;
const FEATURE_TRACK_CANDIDATES_PER_FRAME: usize = 8;
const FEATURE_TRACK_MAX_GAP: usize = 2;
const FEATURE_TRACK_IOU_MIN: f32 = 0.10;
const FEATURE_TRACK_MATCH_DISTANCE: f32 = 0.14;
const FEATURE_MOTION_THRESHOLD: f32 = 0.02;
const FEATURE_ANIMATION_AREA_THRESHOLD: f32 = 0.15;
const MASK_COMPONENT_MIN_PIXELS: usize = 8;
const MASK_TRACK_CANDIDATES_PER_FRAME: usize = 4;
const MASK_MAX_TRACKS: usize = 24;
/// Horizontal-to-vertical luminance-gradient ratio above which the wall is
/// observed to be vertical timber panelling (strong vertical seams) rather
/// than block masonry. This is a measured texture orientation, not a colour.
const WALL_PLANK_ANISOTROPY: f64 = 2.5;
/// Normalised wall-band luma gradient (mean |dx|+|dy| divided by the floored
/// wall-band standard deviation) below which the observed wall is smooth
/// panelling rather than rough masonry. Measured texture detail, not colour:
/// after fine room p-set clustering (512 bins, TV radius 0.40), Q2 RTX smooth
/// coated metal panels measure 0.10-0.16 while Wolf3D masonry/brick rooms
/// measure 0.20-0.70 after the 8-bit luma floor.
const WALL_PANEL_DETAIL_RATIO: f64 = 0.18;
/// 8-bit luma floor for the wall-detail normalisation so a genuinely flat
/// wall is not mistaken for masonry merely because its contrast is tiny.
const WALL_DETAIL_LUMA_FLOOR: f64 = 32.0;
/// Canonical analysis grid for measured wall texture (band-limited spatial
/// form is evaluated on this resolution-independent grid, not capture pixels).
const WALL_ANALYSIS_W: usize = 320;
const WALL_ANALYSIS_H: usize = 180;
/// Central world window box (left, top, right, bottom) as shares of frame size.
const WORLD_WINDOW_BOX: [f64; 4] = [0.10, 0.08, 0.90, 0.70];
/// Seed material form id for observed flat industrial wall panelling. The
/// renderer's analytic form registry reserves kind 9 for techbase panels.
pub const MATERIAL_FORM_PANEL: u32 = 9;
/// Measured form id for a vertically elongated inset/feature on a wall (door
/// leaf / hatch silhouette), inferred from support geometry, never hue.
pub const MATERIAL_FORM_DOOR: u32 = 10;

/// One decoded video frame (RGB24) supplied to the room observer.
#[derive(Clone, Debug)]
pub struct RoomFrame {
    pub width: usize,
    pub height: usize,
    pub rgb: Vec<[u8; 3]>,
}

impl RoomFrame {
    fn at(&self, x: usize, y: usize) -> [u8; 3] {
        self.rgb[y * self.width + x]
    }
}

/// Extract a fit-view local tile feature grid for motif-mode chart closure.
/// Returns `(shape, row-major cell features)`; every feature is a finite
/// observed appearance statistic in `[0, 1]` or edge energy normalized by
/// pixel scale. No source image is stored or returned.
pub fn tile_feature_grid(
    frame: &RoomFrame,
    tile: usize,
) -> Result<([usize; 3], Vec<Vec<f64>>), String> {
    if tile < 2 {
        return Err("tile feature grid needs tile >= 2".into());
    }
    if frame.width < tile || frame.height < tile || frame.rgb.len() != frame.width * frame.height {
        return Err("frame dimensions do not support tile feature grid".into());
    }
    let gw = frame.width / tile;
    let gh = frame.height / tile;
    if gw == 0 || gh == 0 {
        return Err("tile feature grid is empty".into());
    }
    let pixel = |x: usize, y: usize| -> [f64; 3] {
        let p = frame.rgb[y * frame.width + x];
        [p[0] as f64 / 255.0, p[1] as f64 / 255.0, p[2] as f64 / 255.0]
    };
    let luma = |p: [f64; 3]| -> f64 { 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2] };
    let half = tile / 2;
    let mut out = Vec::with_capacity(gw * gh);
    for ty in 0..gh {
        for tx in 0..gw {
            let x0 = tx * tile;
            let y0 = ty * tile;
            let mut sum = [0.0f64; 3];
            let mut luma_sum = 0.0f64;
            let mut luma_sq = 0.0f64;
            let mut sat_sum = 0.0f64;
            let mut edge_x = 0.0f64;
            let mut edge_y = 0.0f64;
            let mut quad = [0.0f64; 4];
            let mut quad_count = [0usize; 4];
            for dy in 0..tile {
                for dx in 0..tile {
                    let p = pixel(x0 + dx, y0 + dy);
                    for c in 0..3 {
                        sum[c] += p[c];
                    }
                    let l = luma(p);
                    luma_sum += l;
                    luma_sq += l * l;
                    let high = p[0].max(p[1]).max(p[2]);
                    let low = p[0].min(p[1]).min(p[2]);
                    sat_sum += if high > 1.0e-6 { (high - low) / high } else { 0.0 };
                    if dx + 1 < tile {
                        edge_x += (l - luma(pixel(x0 + dx + 1, y0 + dy))).abs();
                    }
                    if dy + 1 < tile {
                        edge_y += (l - luma(pixel(x0 + dx, y0 + dy + 1))).abs();
                    }
                    let quadrant = (if dy >= half { 2 } else { 0 }) + usize::from(dx >= half);
                    quad[quadrant] += l;
                    quad_count[quadrant] += 1;
                }
            }
            let count = (tile * tile) as f64;
            let mean_luma = luma_sum / count;
            let variance = (luma_sq / count - mean_luma * mean_luma).max(0.0);
            let edge_pairs = ((tile - 1) * tile) as f64;
            out.push(vec![
                sum[0] / count,
                sum[1] / count,
                sum[2] / count,
                mean_luma,
                variance.sqrt(),
                sat_sum / count,
                edge_x / edge_pairs,
                edge_y / edge_pairs,
                quad[0] / quad_count[0].max(1) as f64,
                quad[1] / quad_count[1].max(1) as f64,
                quad[2] / quad_count[2].max(1) as f64,
                quad[3] / quad_count[3].max(1) as f64,
            ]);
        }
    }
    Ok(([gw, gh, 1], out))
}

/// Extract a finer 8x8 RGB appearance-order p-set per observed tile (192
/// finite components per cell). This is a compact local motif order prototype
/// input for the renderer, not an observed source page.
pub fn tile_appearance_grid(
    frame: &RoomFrame,
    tile: usize,
) -> Result<([usize; 3], Vec<Vec<f64>>), String> {
    if tile < 2 {
        return Err("tile appearance grid needs tile >= 2".into());
    }
    if frame.width < tile || frame.height < tile || frame.rgb.len() != frame.width * frame.height {
        return Err("frame dimensions do not support tile appearance grid".into());
    }
    let gw = frame.width / tile;
    let gh = frame.height / tile;
    if gw == 0 || gh == 0 {
        return Err("tile appearance grid is empty".into());
    }
    let mut out = Vec::with_capacity(gw * gh);
    for ty in 0..gh {
        for tx in 0..gw {
            let x0 = tx * tile;
            let y0 = ty * tile;
            let mut cell = Vec::with_capacity(8 * 8 * 3);
            for sy in 0..8 {
                let ya = y0 + sy * tile / 8;
                let yb = (y0 + (sy + 1) * tile / 8).max(ya + 1).min(y0 + tile);
                for sx in 0..8 {
                    let xa = x0 + sx * tile / 8;
                    let xb = (x0 + (sx + 1) * tile / 8).max(xa + 1).min(x0 + tile);
                    let mut sum = [0.0f64; 3];
                    let mut count = 0usize;
                    for y in ya..yb {
                        for x in xa..xb {
                            let p = frame.rgb[y * frame.width + x];
                            for c in 0..3 {
                                sum[c] += p[c] as f64 / 255.0;
                            }
                            count += 1;
                        }
                    }
                    let inv = 1.0 / count.max(1) as f64;
                    for c in 0..3 {
                        cell.push(sum[c] * inv);
                    }
                }
            }
            out.push(cell);
        }
    }
    Ok(([gw, gh, 1], out))
}

/// Ordered observed room set plus the material records it references.
#[derive(Clone, Debug, PartialEq)]
pub struct ObservedRoomSet {
    pub materials: Vec<SeedMaterial>,
    pub rooms: Vec<SeedRoom>,
    pub features: Vec<SeedFeature>,
}

#[derive(Clone, Copy)]
struct BinStat {
    count: u64,
    sum: [f64; 3],
    /// Mean of the un-lifted source pixels in this bin. `sum` keeps the
    /// gamma-lifted colours used for palette-invariant matching; material
    /// reflectance preserves the source chromatic ratio from `raw_sum`.
    raw_sum: [f64; 3],
}

impl BinStat {
    fn new() -> Self {
        Self {
            count: 0,
            sum: [0.0; 3],
            raw_sum: [0.0; 3],
        }
    }

    fn add(&mut self, lifted: [u8; 3], raw: [u8; 3]) {
        self.count += 1;
        self.sum[0] += lifted[0] as f64;
        self.sum[1] += lifted[1] as f64;
        self.sum[2] += lifted[2] as f64;
        self.raw_sum[0] += raw[0] as f64;
        self.raw_sum[1] += raw[1] as f64;
        self.raw_sum[2] += raw[2] as f64;
    }

    fn mean(&self) -> [f32; 3] {
        if self.count == 0 {
            return [0.0; 3];
        }
        let inv = 1.0 / self.count as f64;
        [
            (self.sum[0] * inv) as f32,
            (self.sum[1] * inv) as f32,
            (self.sum[2] * inv) as f32,
        ]
    }

    fn raw_mean(&self) -> [f32; 3] {
        if self.count == 0 {
            return [0.0; 3];
        }
        let inv = 1.0 / self.count as f64;
        [
            (self.raw_sum[0] * inv) as f32,
            (self.raw_sum[1] * inv) as f32,
            (self.raw_sum[2] * inv) as f32,
        ]
    }
}

struct ValidFrame {
    index: usize,
    x0: usize,
    x1: usize,
    y0: usize,
    y1: usize,
}

fn quant512(rgb: [u8; 3]) -> usize {
    let r = (rgb[0] >> 5) as usize;
    let g = (rgb[1] >> 5) as usize;
    let b = (rgb[2] >> 5) as usize;
    r * 64 + g * 8 + b
}


fn median(values: &mut [u8]) -> u8 {
    values.sort_unstable();
    values[values.len() / 2]
}

fn border_color(frame: &RoomFrame) -> [u8; 3] {
    let ring = (frame.width.min(frame.height) / 32).max(1);
    let mut channels: [Vec<u8>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    for y in 0..frame.height {
        for x in 0..frame.width {
            if y < ring || y + ring >= frame.height || x < ring || x + ring >= frame.width {
                let rgb = frame.at(x, y);
                for c in 0..3 {
                    channels[c].push(rgb[c]);
                }
            }
        }
    }
    [
        median(&mut channels[0]),
        median(&mut channels[1]),
        median(&mut channels[2]),
    ]
}

fn world_bounds(frame: &RoomFrame) -> Option<(usize, usize, usize, usize)> {
    if frame.width < 16 || frame.height < 16 || frame.rgb.len() != frame.width * frame.height {
        return None;
    }
    // Generic central-world prior: the screen border and the bottom
    // observer/UI band are not world evidence (same prior as source_probe).
    let x0 = (frame.width as f32 * 0.10).floor() as usize;
    let x1 = (frame.width as f32 * 0.90).ceil() as usize;
    let y0 = (frame.height as f32 * 0.08).floor() as usize;
    let y1 = (frame.height as f32 * 0.70).ceil() as usize;
    if x1 <= x0 + 8 || y1 <= y0 + 8 {
        return None;
    }
    Some((x0, x1.min(frame.width), y0, y1.min(frame.height)))
}

fn frame_luma(rgb: [u8; 3]) -> f32 {
    0.2126 * rgb[0] as f32 + 0.7152 * rgb[1] as f32 + 0.0722 * rgb[2] as f32
}

/// Sample the central world window on the canonical analysis grid by bilinear
/// resampling of the frame RGB. Returns per-channel RGB samples so texture
/// detail is measured in the channel that actually carries the pattern, not
/// only in Rec.709 luma (a blue brick wall's contrast lives in blue).
fn analysis_wall_channels(frame: &RoomFrame) -> Vec<[f64; 3]> {
    if frame.width < 2 || frame.height < 2 || frame.rgb.len() != frame.width * frame.height {
        return Vec::new();
    }
    let w = frame.width as f64;
    let h = frame.height as f64;
    let left = w * WORLD_WINDOW_BOX[0];
    let top = h * WORLD_WINDOW_BOX[1];
    let right = w * WORLD_WINDOW_BOX[2];
    let bottom = h * WORLD_WINDOW_BOX[3];
    let dx = (right - left) / WALL_ANALYSIS_W as f64;
    let dy = (bottom - top) / WALL_ANALYSIS_H as f64;
    let max_x = frame.width - 1;
    let max_y = frame.height - 1;
    let mut out = vec![[0.0f64; 3]; WALL_ANALYSIS_W * WALL_ANALYSIS_H];
    for oy in 0..WALL_ANALYSIS_H {
        let sy = (top + (oy as f64 + 0.5) * dy - 0.5).clamp(0.0, max_y as f64);
        let y0 = sy.floor() as usize;
        let y1 = (y0 + 1).min(max_y);
        let fy = sy - y0 as f64;
        for ox in 0..WALL_ANALYSIS_W {
            let sx = (left + (ox as f64 + 0.5) * dx - 0.5).clamp(0.0, max_x as f64);
            let x0 = sx.floor() as usize;
            let x1 = (x0 + 1).min(max_x);
            let fx = sx - x0 as f64;
            let p00 = frame.at(x0, y0);
            let p01 = frame.at(x1, y0);
            let p10 = frame.at(x0, y1);
            let p11 = frame.at(x1, y1);
            let mut rgb = [0.0f64; 3];
            for channel in 0..3 {
                let top_v = p00[channel] as f64 * (1.0 - fx) + p01[channel] as f64 * fx;
                let bot_v = p10[channel] as f64 * (1.0 - fx) + p11[channel] as f64 * fx;
                rgb[channel] = top_v * (1.0 - fy) + bot_v * fy;
            }
            out[oy * WALL_ANALYSIS_W + ox] = rgb;
        }
    }
    out
}

/// Measured (detail, anisotropy) of the wall band on the canonical analysis
/// grid. Each channel is normalised by its own floored std and the most
/// textured channel decides, so saturated blue brick keeps its pattern while
/// a genuinely smooth wall reads as panel.
#[cfg_attr(not(test), allow(dead_code))]
fn analysis_wall_texture(frame: &RoomFrame) -> Option<(f64, f64)> {
    analysis_wall_texture_band(frame, [0.30, 0.70])
}

fn analysis_wall_texture_band(
    frame: &RoomFrame,
    wall_band: [f32; 2],
) -> Option<(f64, f64)> {
    let channels = analysis_wall_channels(frame);
    if channels.is_empty() {
        return None;
    }
    let y0 = (WALL_ANALYSIS_H as f32 * wall_band[0]).round() as usize;
    let y1 = ((WALL_ANALYSIS_H as f32 * wall_band[1]).round() as usize).min(WALL_ANALYSIS_H);
    let rows = y1.saturating_sub(y0);
    if rows < 2 {
        return None;
    }
    let count = (rows * WALL_ANALYSIS_W) as f64;
    let samples = ((WALL_ANALYSIS_W - 1) * (rows - 1)).max(1) as f64;
    let mut best: Option<(f64, f64)> = None;
    for channel in 0..3 {
        let mut sum = 0.0f64;
        let mut sum2 = 0.0f64;
        for y in y0..y1 {
            for x in 0..WALL_ANALYSIS_W {
                let value = channels[y * WALL_ANALYSIS_W + x][channel];
                sum += value;
                sum2 += value * value;
            }
        }
        let mean = sum / count;
        let std = (sum2 / count - mean * mean)
            .max(0.0)
            .sqrt()
            .max(WALL_DETAIL_LUMA_FLOOR);
        let mut dx_sum = 0.0f64;
        let mut dy_sum = 0.0f64;
        for y in y0..y1 {
            for x in 0..(WALL_ANALYSIS_W - 1) {
                dx_sum += (channels[y * WALL_ANALYSIS_W + x + 1][channel]
                    - channels[y * WALL_ANALYSIS_W + x][channel])
                    .abs();
            }
        }
        for y in y0..(y1 - 1) {
            for x in 0..WALL_ANALYSIS_W {
                dy_sum += (channels[(y + 1) * WALL_ANALYSIS_W + x][channel]
                    - channels[y * WALL_ANALYSIS_W + x][channel])
                    .abs();
            }
        }
        let detail = (dx_sum + dy_sum) / samples / std;
        let anisotropy = dx_sum / dy_sum.max(1.0e-3);
        if best.is_none_or(|(current, _)| detail > current) {
            best = Some((detail, anisotropy));
        }
    }
    best
}

fn frame_stats(frame: &RoomFrame, x0: usize, x1: usize, y0: usize, y1: usize) -> (f32, f32, f32) {
    let count = ((x1 - x0) * (y1 - y0)) as f64;
    let mut sum = 0.0f64;
    let mut sum2 = 0.0f64;
    for y in y0..y1 {
        for x in x0..x1 {
            let v = frame_luma(frame.at(x, y)) as f64;
            sum += v;
            sum2 += v * v;
        }
    }
    let mean = sum / count.max(1.0);
    let variance = (sum2 / count.max(1.0) - mean * mean).max(0.0);
    (mean as f32, variance.sqrt() as f32, count as f32)
}

/// Per-frame screen-world metrics used to reject UI/menu/damage overlay frames
/// before room motif clustering. All quantities are generic image statistics
/// over the central world window, not game or palette branches.
#[derive(Clone, Copy, Debug)]
struct WorldFrameMetrics {
    modal_share: f32,
    modal_luma: f32,
    modal_top_share: f32,
    modal_bottom_share: f32,
    edge_fraction: f32,
    mono_channel: usize,
    mono_fraction: f32,
}

fn world_frame_metrics(
    frame: &RoomFrame,
    x0: usize,
    x1: usize,
    y0: usize,
    y1: usize,
) -> WorldFrameMetrics {
    let mut bins = [0u64; 4096];
    let mut mono = [0u64; 3];
    let mut total = 0u64;
    for y in y0..y1 {
        for x in x0..x1 {
            let rgb = frame.at(x, y);
            let code = ((rgb[0] >> 4) as usize) * 256
                + ((rgb[1] >> 4) as usize) * 16
                + (rgb[2] >> 4) as usize;
            bins[code] += 1;
            let r = rgb[0] as i32;
            let g = rgb[1] as i32;
            let b = rgb[2] as i32;
            let margin = OVERLAY_CHANNEL_MARGIN;
            if r > g + margin && r > b + margin {
                mono[0] += 1;
            } else if g > r + margin && g > b + margin {
                mono[1] += 1;
            } else if b > r + margin && b > g + margin {
                mono[2] += 1;
            }
            total += 1;
        }
    }
    let modal_bin = bins
        .iter()
        .enumerate()
        .max_by_key(|(_, count)| **count)
        .map(|(index, _)| index)
        .unwrap_or(0);
    let modal = bins[modal_bin] as f32 / total.max(1) as f32;
    let modal_rgb = [
        (((modal_bin >> 8) & 0xf) as f32 * 16.0 + 8.0),
        (((modal_bin >> 4) & 0xf) as f32 * 16.0 + 8.0),
        ((modal_bin & 0xf) as f32 * 16.0 + 8.0),
    ];
    let modal_luma = 0.2126 * modal_rgb[0] + 0.7152 * modal_rgb[1] + 0.0722 * modal_rgb[2];
    let mut mono_channel = 0usize;
    for c in 1..3 {
        if mono[c] > mono[mono_channel] {
            mono_channel = c;
        }
    }
    let mono_fraction = mono[mono_channel] as f32 / total.max(1) as f32;
    // 3x3 local luma standard deviation over interior pixels: glyph strokes
    // and UI icons produce dense high-contrast transitions.
    let mut edges = 0u64;
    let mut interior = 0u64;
    if x1 >= x0 + 3 && y1 >= y0 + 3 {
        for y in y0 + 1..y1 - 1 {
            for x in x0 + 1..x1 - 1 {
                let mut sum = 0.0f32;
                let mut sum2 = 0.0f32;
                for dy in -1i32..=1 {
                    for dx in -1i32..=1 {
                        let l = frame_luma(
                            frame.at((x as i32 + dx) as usize, (y as i32 + dy) as usize),
                        );
                        sum += l;
                        sum2 += l * l;
                    }
                }
                let m = sum / 9.0;
                let var = (sum2 / 9.0 - m * m).max(0.0);
                if var.sqrt() > 12.0 {
                    edges += 1;
                }
                interior += 1;
            }
        }
    }
    let edge_fraction = edges as f32 / interior.max(1) as f32;
    let band = ((y1 - y0) / 6).max(1);
    let band_share = |by0: usize, by1: usize| -> f32 {
        let mut matching = 0u64;
        let mut count = 0u64;
        for y in by0..by1 {
            for x in x0..x1 {
                let rgb = frame.at(x, y);
                let code = ((rgb[0] >> 4) as usize) * 256
                    + ((rgb[1] >> 4) as usize) * 16
                    + (rgb[2] >> 4) as usize;
                if code == modal_bin {
                    matching += 1;
                }
                count += 1;
            }
        }
        matching as f32 / count.max(1) as f32
    };
    WorldFrameMetrics {
        modal_share: modal,
        modal_luma,
        modal_top_share: band_share(y0, (y0 + band).min(y1)),
        modal_bottom_share: band_share(y1.saturating_sub(band).max(y0), y1),
        edge_fraction,
        mono_channel,
        mono_fraction,
    }
}

fn border_fraction(
    frame: &RoomFrame,
    border: [u8; 3],
    x0: usize,
    x1: usize,
    y0: usize,
    y1: usize,
) -> f32 {
    let mut near = 0usize;
    let mut total = 0usize;
    for y in y0..y1 {
        for x in x0..x1 {
            let rgb = frame.at(x, y);
            let diff = (0..3)
                .map(|c| rgb[c].abs_diff(border[c]))
                .max()
                .unwrap_or(0);
            if diff <= BORDER_DISTANCE {
                near += 1;
            }
            total += 1;
        }
    }
    near as f32 / total.max(1) as f32
}

/// Display lift for observed p-set extraction: brighten dark gameplay
/// symmetrically in luma while preserving hue (square root of encoded RGB).
fn lift_rgb(rgb: [u8; 3]) -> [u8; 3] {
    let lift = |v: u8| -> u8 {
        (255.0 * (v as f32 / 255.0).sqrt())
            .round()
            .clamp(0.0, 255.0) as u8
    };
    [lift(rgb[0]), lift(rgb[1]), lift(rgb[2])]
}

fn pixel_excluded(mask: Option<&[bool]>, width: usize, x: usize, y: usize) -> bool {
    mask.is_some_and(|mask| mask.get(y * width + x).copied().unwrap_or(false))
}

/// Palette/brightness-invariant spatial layout descriptor for planar/film
/// frames with no observer pose: 8x8 mean-subtracted luminance layout, 8x8
/// edge-magnitude layout and 8x8 relative edge-density grid. Gradients are
/// measured in luma, never hue; edge magnitude is not separately renormalised
/// per orientation, so edge density and strength stay in the descriptor.
fn structural_feature(
    frame: &RoomFrame,
    x0: usize,
    x1: usize,
    y0: usize,
    y1: usize,
    mask: Option<&[bool]>,
) -> Vec<f32> {
    let w = (x1 - x0).max(1);
    let h = (y1 - y0).max(1);
    let cells = PLACE_GRID * PLACE_GRID;
    let mut counts = vec![0u32; cells];
    let mut luma_sum = vec![0.0f64; cells];
    let mut mag_sum = vec![0.0f64; cells];
    let mut luma = vec![0.0f32; w * h];
    let mut visible = vec![false; w * h];
    for y in y0..y1 {
        for x in x0..x1 {
            if pixel_excluded(mask, frame.width, x, y) {
                continue;
            }
            let i = (y - y0) * w + (x - x0);
            let l = (pixel_luma(frame.at(x, y)) / 255.0) as f32;
            luma[i] = l;
            visible[i] = true;
            let gx = ((x - x0) * PLACE_GRID / w).min(PLACE_GRID - 1);
            let gy = ((y - y0) * PLACE_GRID / h).min(PLACE_GRID - 1);
            let cell = gy * PLACE_GRID + gx;
            counts[cell] += 1;
            luma_sum[cell] += l as f64;
        }
    }
    let total_visible: u64 = counts.iter().map(|count| *count as u64).sum();
    if total_visible == 0 {
        return vec![0.0f32; cells * 3];
    }
    let mut mag = vec![0.0f32; w * h];
    let mut total_mag = 0.0f64;
    for y in y0..y1 {
        for x in x0..x1 {
            let i = (y - y0) * w + (x - x0);
            if !visible[i] {
                continue;
            }
            let dx = if x > x0 && visible[i - 1] {
                (luma[i] - luma[i - 1]).abs() as f64
            } else {
                0.0
            };
            let dy = if y > y0 && visible[i - w] {
                (luma[i] - luma[i - w]).abs() as f64
            } else {
                0.0
            };
            let m = dx + dy;
            mag[i] = m as f32;
            total_mag += m;
            let gx = ((x - x0) * PLACE_GRID / w).min(PLACE_GRID - 1);
            let gy = ((y - y0) * PLACE_GRID / h).min(PLACE_GRID - 1);
            mag_sum[gy * PLACE_GRID + gx] += m;
        }
    }
    let mean_mag = total_mag / total_visible as f64;
    let threshold = (mean_mag * PLACE_EDGE_DENSITY_FACTOR).max(PLACE_EDGE_GRADIENT_FLOOR);
    let mut dense_counts = vec![0u32; cells];
    for y in y0..y1 {
        for x in x0..x1 {
            let i = (y - y0) * w + (x - x0);
            if !visible[i] || (mag[i] as f64) <= threshold {
                continue;
            }
            let gx = ((x - x0) * PLACE_GRID / w).min(PLACE_GRID - 1);
            let gy = ((y - y0) * PLACE_GRID / h).min(PLACE_GRID - 1);
            dense_counts[gy * PLACE_GRID + gx] += 1;
        }
    }
    let mut luma_cells = vec![0.0f64; cells];
    let mut edge_cells = vec![0.0f64; cells];
    let mut density_cells = vec![0.0f64; cells];
    for cell in 0..cells {
        if counts[cell] == 0 {
            continue;
        }
        let inv = 1.0 / counts[cell] as f64;
        luma_cells[cell] = luma_sum[cell] * inv;
        edge_cells[cell] = mag_sum[cell] * inv;
        density_cells[cell] = dense_counts[cell] as f64 * inv;
    }
    let luma_mean = luma_cells.iter().sum::<f64>() / cells as f64;
    let mut out = Vec::with_capacity(cells * 3);
    for cell in 0..cells {
        out.push(((luma_cells[cell] - luma_mean) * PLACE_LUMA_SCALE as f64) as f32);
    }
    for cell in 0..cells {
        out.push((edge_cells[cell] * PLACE_EDGE_MAG_SCALE as f64) as f32);
    }
    for cell in 0..cells {
        out.push((density_cells[cell] * PLACE_EDGE_DENSITY_SCALE as f64) as f32);
    }
    out
}

fn structural_distance(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    a.iter()
        .zip(b)
        .map(|(x, y)| (x - y).abs())
        .sum::<f32>()
        / a.len() as f32
}

fn structural_place_features(
    valid: &[ValidFrame],
    frames: &[RoomFrame],
    frame_masks: &[Option<Vec<bool>>],
) -> Vec<Vec<f32>> {
    valid
        .iter()
        .map(|item| {
            let frame = &frames[item.index];
            let mask = frame_masks.get(item.index).and_then(|mask| mask.as_deref());
            structural_feature(frame, item.x0, item.x1, item.y0, item.y1, mask)
        })
        .collect()
}

fn place_feature_centroid(features: &[Vec<f32>], slots: &[usize]) -> Vec<f32> {
    let dim = features.first().map(Vec::len).unwrap_or(0);
    if slots.is_empty() {
        return vec![0.0f32; dim];
    }
    let mut sum = vec![0.0f64; dim];
    let mut count = 0usize;
    for &slot in slots {
        let Some(feature) = features.get(slot) else {
            continue;
        };
        for (value, v) in sum.iter_mut().zip(feature) {
            *value += *v as f64;
        }
        count += 1;
    }
    if count == 0 {
        return vec![0.0f32; dim];
    }
    let inv = 1.0 / count as f64;
    sum.iter().map(|value| (*value * inv) as f32).collect()
}

fn nearest_place_center(feature: &[f32], centers: &[Vec<f32>]) -> usize {
    let mut best = 0usize;
    let mut best_d = f32::INFINITY;
    for (index, center) in centers.iter().enumerate() {
        let d = structural_distance(feature, center);
        if d < best_d {
            best_d = d;
            best = index;
        }
    }
    best
}

fn assign_place_labels(features: &[Vec<f32>], centers: &[Vec<f32>]) -> Vec<usize> {
    features
        .iter()
        .map(|feature| nearest_place_center(feature, centers))
        .collect()
}

fn merge_undersized_places(
    features: &[Vec<f32>],
    centers: &mut Vec<Vec<f32>>,
    labels: &mut Vec<usize>,
    support_floor: usize,
) {
    loop {
        if centers.len() <= 1 {
            break;
        }
        let mut sizes = vec![0usize; centers.len()];
        for &label in labels.iter() {
            if label < sizes.len() {
                sizes[label] += 1;
            }
        }
        let mut victim = None;
        let mut victim_size = usize::MAX;
        for (index, &size) in sizes.iter().enumerate() {
            if size < support_floor && size < victim_size {
                victim_size = size;
                victim = Some(index);
            }
        }
        let Some(victim) = victim else {
            break;
        };
        let mut kept: Vec<Vec<f32>> = centers
            .iter()
            .enumerate()
            .filter(|(index, _)| *index != victim)
            .map(|(_, center)| center.clone())
            .collect();
        let mut next_labels = assign_place_labels(features, &kept);
        rheo_holomovement::observe::compact_cluster_centers(features, &mut kept, &mut next_labels);
        *centers = kept;
        *labels = next_labels;
    }
}

fn median_nearest_neighbor_distance(features: &[Vec<f32>]) -> f32 {
    if features.len() < 2 {
        return 0.0;
    }
    let mut nearest = Vec::with_capacity(features.len());
    for i in 0..features.len() {
        let mut best = f32::INFINITY;
        for j in 0..features.len() {
            if i == j {
                continue;
            }
            let d = structural_distance(&features[i], &features[j]);
            if d < best {
                best = d;
            }
        }
        if best.is_finite() {
            nearest.push(best);
        }
    }
    if nearest.is_empty() {
        return 0.0;
    }
    nearest.sort_by(|a, b| a.total_cmp(b));
    let mid = nearest.len() / 2;
    if nearest.len() % 2 == 0 {
        0.5 * (nearest[mid - 1] + nearest[mid])
    } else {
        nearest[mid]
    }
}

/// Deterministically fold groups beyond `max_rooms` into their nearest kept
/// centroid instead of truncating (which would orphan valid frames). Returns
/// the old-group -> kept-group mapping.
fn fold_overflow_groups(
    groups: &mut Vec<Vec<usize>>,
    features: &[Vec<f32>],
    max_rooms: usize,
) -> Vec<usize> {
    let old_len = groups.len();
    if old_len <= max_rooms {
        return (0..old_len).collect();
    }
    let old_groups = std::mem::take(groups);
    let mut kept: Vec<Vec<usize>> = old_groups[..max_rooms].to_vec();
    let mut centroids: Vec<Vec<f32>> = kept
        .iter()
        .map(|group| place_feature_centroid(features, group))
        .collect();
    let mut mapping = vec![0usize; old_len];
    for (index, slot) in mapping.iter_mut().enumerate().take(max_rooms) {
        *slot = index;
    }
    for (old_index, slots) in old_groups.into_iter().enumerate().skip(max_rooms) {
        if slots.is_empty() {
            mapping[old_index] = 0;
            continue;
        }
        let centroid = place_feature_centroid(features, &slots);
        let mut target = 0usize;
        let mut best = f32::INFINITY;
        for (index, kept_centroid) in centroids.iter().enumerate() {
            let d = structural_distance(&centroid, kept_centroid);
            if d < best {
                best = d;
                target = index;
            }
        }
        kept[target].extend(slots);
        centroids[target] = place_feature_centroid(features, &kept[target]);
        mapping[old_index] = target;
    }
    *groups = kept;
    mapping
}

/// Planar/film spatial place segmentation: deterministic bounded structural
/// clustering without colour, palette or observer pose. Farthest-first seeding
/// fills at most `frames / ceil(sqrt(frames))` places; fixed-iteration centroid
/// updates, close-centroid merges, a sqrt-derived support floor, overflow fold
/// into nearest kept centroids and temporal hysteresis produce balanced,
/// chronologically ordered places with every valid frame assigned.
fn structural_place_groups(
    valid: &[ValidFrame],
    frames: &[RoomFrame],
    frame_masks: &[Option<Vec<bool>>],
) -> Vec<Vec<usize>> {
    let n = valid.len();
    if n == 0 {
        return Vec::new();
    }
    let features = structural_place_features(valid, frames, frame_masks);
    let dim = features.first().map(Vec::len).unwrap_or(0);
    let support_floor = ((n as f64).sqrt().ceil() as usize).max(2);
    let max_clusters = (n / support_floor).max(1);
    let mut mean = vec![0.0f64; dim];
    for feature in &features {
        for (sum, value) in mean.iter_mut().zip(feature) {
            *sum += *value as f64;
        }
    }
    let inv_n = 1.0 / n as f64;
    let mean: Vec<f32> = mean
        .iter()
        .map(|value| (*value * inv_n) as f32)
        .collect();
    let mut first = 0usize;
    let mut first_d = structural_distance(&features[0], &mean);
    for index in 1..n {
        let d = structural_distance(&features[index], &mean);
        if d < first_d {
            first_d = d;
            first = index;
        }
    }
    let mut centers = vec![features[first].clone()];
    let mut min_dist: Vec<f32> = features
        .iter()
        .map(|feature| structural_distance(feature, &centers[0]))
        .collect();
    while centers.len() < max_clusters {
        let mut best = 0usize;
        for index in 1..n {
            if min_dist[index] > min_dist[best] {
                best = index;
            }
        }
        if min_dist[best] <= 1.0e-7 {
            break;
        }
        let center = features[best].clone();
        for index in 0..n {
            let d = structural_distance(&features[index], &center);
            if d < min_dist[index] {
                min_dist[index] = d;
            }
        }
        centers.push(center);
    }
    let mut labels = vec![0usize; n];
    for _ in 0..PLACE_KMEANS_ITERS {
        for index in 0..n {
            labels[index] = nearest_place_center(&features[index], &centers);
        }
        let mut sums = vec![vec![0.0f64; dim]; centers.len()];
        let mut counts = vec![0usize; centers.len()];
        for (index, &label) in labels.iter().enumerate() {
            counts[label] += 1;
            let feature = &features[index];
            for (sum, value) in sums[label].iter_mut().zip(feature) {
                *sum += *value as f64;
            }
        }
        let mut next_centers = centers.clone();
        let mut changed = false;
        for index in 0..centers.len() {
            let count = counts[index];
            if count == 0 {
                continue;
            }
            let inv = 1.0 / count as f64;
            for axis in 0..dim {
                let value = (sums[index][axis] * inv) as f32;
                if value != next_centers[index][axis] {
                    next_centers[index][axis] = value;
                    changed = true;
                }
            }
        }
        centers = next_centers;
        if !changed {
            break;
        }
    }
    labels = assign_place_labels(&features, &centers);
    rheo_holomovement::observe::compact_cluster_centers(&features, &mut centers, &mut labels);
    loop {
        if centers.len() <= 1 {
            break;
        }
        let mut pair = None;
        let mut best = f32::INFINITY;
        for i in 0..centers.len() {
            for j in (i + 1)..centers.len() {
                let d = structural_distance(&centers[i], &centers[j]);
                if d < best {
                    best = d;
                    pair = Some((i, j));
                }
            }
        }
        let Some((keep, fold)) = pair else {
            break;
        };
        if best > PLACE_STRUCTURE_TOLERANCE {
            break;
        }
        let mut next_labels = labels.clone();
        for label in &mut next_labels {
            if *label == fold {
                *label = keep;
            }
        }
        let mut next_centers = centers.clone();
        rheo_holomovement::observe::compact_cluster_centers(&features, &mut next_centers, &mut next_labels);
        centers = next_centers;
        labels = next_labels;
    }
    merge_undersized_places(&features, &mut centers, &mut labels, support_floor);
    let penalty = PLACE_TEMPORAL_HYSTERESIS * median_nearest_neighbor_distance(&features);
    let mut assigned = vec![0usize; n];
    let mut previous = None;
    for slot in 0..n {
        if slot > 0 && valid[slot].index != valid[slot - 1].index + 1 {
            previous = None;
        }
        let mut best_index = 0usize;
        let mut best_score = f32::INFINITY;
        for (index, center) in centers.iter().enumerate() {
            let d = structural_distance(&features[slot], center);
            let score = if previous == Some(index) {
                d - penalty
            } else {
                d
            };
            if score < best_score {
                best_score = score;
                best_index = index;
            }
        }
        assigned[slot] = best_index;
        previous = Some(best_index);
    }
    labels = assigned;
    rheo_holomovement::observe::compact_cluster_centers(&features, &mut centers, &mut labels);
    merge_undersized_places(&features, &mut centers, &mut labels, support_floor);
    let mut order: Vec<usize> = Vec::new();
    let mut seen = vec![false; centers.len()];
    for &label in labels.iter() {
        if label < seen.len() && !seen[label] {
            seen[label] = true;
            order.push(label);
        }
    }
    for index in 0..centers.len() {
        if !seen[index] {
            order.push(index);
        }
    }
    let mut remap = vec![usize::MAX; centers.len()];
    for (new_index, &old_index) in order.iter().enumerate() {
        remap[old_index] = new_index;
    }
    let mut groups = vec![Vec::new(); order.len()];
    for (slot, &label) in labels.iter().enumerate() {
        let index = remap
            .get(label)
            .copied()
            .filter(|index| *index != usize::MAX)
            .unwrap_or(0);
        groups[index].push(slot);
    }
    if groups.len() > MAX_OBSERVED_ROOMS {
        fold_overflow_groups(&mut groups, &features, MAX_OBSERVED_ROOMS);
    }
    groups
}

/// Whole-video structural place assignment plus observer-view attachment.
/// Scan frames define the places; each observer view attaches to the region of
/// the valid scan frame with the closest structural feature. Used when the
/// observer pose track covers only a short window of a long source video, so a
/// sparse fit snippet cannot collapse the whole-video biome to one place.
fn structural_place_assignment(
    valid: &[ValidFrame],
    frames: &[RoomFrame],
    frame_masks: &[Option<Vec<bool>>],
    views: &[ObserverView],
) -> (Vec<Vec<usize>>, Vec<usize>) {
    let groups = structural_place_groups(valid, frames, frame_masks);
    if views.is_empty() || groups.is_empty() {
        return (groups, vec![0; views.len()]);
    }
    let mut slot_region = vec![0usize; valid.len()];
    for (region_index, group) in groups.iter().enumerate() {
        for &slot in group {
            if slot < slot_region.len() {
                slot_region[slot] = region_index;
            }
        }
    }
    let features = structural_place_features(valid, frames, frame_masks);
    let assignment = views
        .iter()
        .map(|view| {
            let Some((x0, x1, y0, y1)) = world_bounds(&view.frame) else {
                return 0;
            };
            let feature =
                structural_feature(&view.frame, x0, x1, y0, y1, view.mask.as_deref());
            let mut best = 0usize;
            let mut best_d = f32::INFINITY;
            for (slot, candidate) in features.iter().enumerate() {
                let d = structural_distance(&feature, candidate);
                if d < best_d {
                    best_d = d;
                    best = slot;
                }
            }
            slot_region.get(best).copied().unwrap_or(0)
        })
        .collect();
    (groups, assignment)
}

/// Whole-video spatial place assignment from observer camera poses. Valid scan
/// frames map onto the chronological pose track and inherit the place of the
/// nearest posed view; views themselves are assigned to places by spatial
/// proximity of their observer centers (never colour).
fn spatial_place_assignment(
    valid: &[ValidFrame],
    views: &[ObserverView],
) -> Option<(Vec<Vec<usize>>, Vec<usize>)> {
    if valid.is_empty() || views.is_empty() {
        return None;
    }
    let mut positions: Vec<Option<[f32; 3]>> = vec![None; views.len()];
    let mut posed = 0usize;
    let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    for (index, view) in views.iter().enumerate() {
        let Some(pose) = view.pose.as_ref() else {
            continue;
        };
        let center = pose.center;
        if center.iter().all(|v| v.is_finite()) {
            positions[index] = Some(center);
            posed += 1;
            for axis in 0..3 {
                lo[axis] = lo[axis].min(center[axis]);
                hi[axis] = hi[axis].max(center[axis]);
            }
        }
    }
    if posed == 0 {
        return None;
    }
    let diag = ((hi[0] - lo[0]).powi(2) + (hi[1] - lo[1]).powi(2) + (hi[2] - lo[2]).powi(2))
        .sqrt();
    let radius = (diag * 0.12).clamp(0.85, 4.0);
    let mut centers: Vec<[f32; 3]> = Vec::new();
    let mut view_place = vec![usize::MAX; views.len()];
    for (index, position) in positions.iter().enumerate() {
        let Some(position) = position else {
            continue;
        };
        let mut best = None;
        let mut best_d2 = f32::INFINITY;
        for (ci, center) in centers.iter().enumerate() {
            let d2 = (0..3)
                .map(|a| (position[a] - center[a]).powi(2))
                .sum::<f32>();
            if d2 < best_d2 {
                best_d2 = d2;
                best = Some(ci);
            }
        }
        if let Some(ci) = best
            && best_d2.sqrt() <= radius
        {
            view_place[index] = ci;
        } else {
            view_place[index] = centers.len();
            centers.push(*position);
        }
    }
    if centers.is_empty() {
        return None;
    }
    for index in 0..views.len() {
        if view_place[index] != usize::MAX {
            continue;
        }
        let mut best = None;
        for delta in 1..views.len() {
            for candidate in [index.checked_sub(delta), Some(index + delta)].into_iter().flatten() {
                if candidate < views.len() && view_place[candidate] != usize::MAX {
                    best = Some(view_place[candidate]);
                    break;
                }
            }
            if best.is_some() {
                break;
            }
        }
        view_place[index] = best.unwrap_or(0);
    }
    let mut groups: Vec<Vec<usize>> = vec![Vec::new(); centers.len()];
    let last = valid.len().saturating_sub(1);
    for slot in 0..valid.len() {
        let view_index = if last == 0 || views.len() <= 1 {
            0
        } else {
            ((slot * (views.len() - 1) + last / 2) / last).min(views.len() - 1)
        };
        let place = view_place[view_index];
        if place < groups.len() {
            groups[place].push(slot);
        }
    }
    let mut remap = vec![usize::MAX; centers.len()];
    let mut kept = Vec::new();
    for (old, group) in groups.into_iter().enumerate() {
        if group.is_empty() {
            continue;
        }
        remap[old] = kept.len();
        kept.push(group);
    }
    if kept.is_empty() {
        return None;
    }
    for place in &mut view_place {
        *place = remap.get(*place).copied().filter(|p| *p != usize::MAX).unwrap_or(0);
    }
    Some((kept, view_place))
}

fn add_band(
    frame: &RoomFrame,
    x0: usize,
    x1: usize,
    y0: usize,
    y1: usize,
    bins: &mut [BinStat; QUANT_BINS],
    mask: Option<&[bool]>,
) {
    for y in y0..y1 {
        for x in x0..x1 {
            if pixel_excluded(mask, frame.width, x, y) {
                continue;
            }
            let raw = frame.at(x, y);
            let lifted = lift_rgb(raw);
            bins[quant512(lifted)].add(lifted, raw);
        }
    }
}

fn colour_close(a: [f32; 3], b: [f32; 3]) -> bool {
    (0..3).map(|c| (a[c] - b[c]).abs()).fold(0.0f32, f32::max) <= SUPPORT_COLOUR_DISTANCE
}

/// Unit-sum chromaticity direction of a measured colour; equal-energy
/// neutral for a zero-sum colour.
fn chroma_direction(colour: [f32; 3]) -> [f32; 3] {
    let sum = colour.iter().map(|v| v.max(0.0)).sum::<f32>();
    if sum <= 1.0e-4 {
        [1.0 / 3.0; 3]
    } else {
        [
            colour[0].max(0.0) / sum,
            colour[1].max(0.0) / sum,
            colour[2].max(0.0) / sum,
        ]
    }
}

fn sorted_bins(bins: &[BinStat; QUANT_BINS]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..QUANT_BINS).filter(|i| bins[*i].count > 0).collect();
    order.sort_by(|a, b| bins[*b].count.cmp(&bins[*a].count).then_with(|| a.cmp(b)));
    order
}

/// Measured multi-statistic wall-form refinement: a fine low-edge wall with
/// strong high-frequency band energy (regular panel seams/ribs) is paneling
/// even when perspective texture detail exceeds the single detail-ratio
/// masonry prior (e.g. grooved metal corridors). Wood and existing panel
/// classifications are preserved.
fn refined_wall_form(initial: u32, stats: &SpatialFormStats) -> u32 {
    if initial == 0
        && stats.edge_density < 0.045
        && stats.contrast < 0.18
        && stats.band_energy[3] >= 0.35
    {
        MATERIAL_FORM_PANEL
    } else {
        initial
    }
}

fn material_from_radiance(color: [f32; 3], weight: f32) -> SeedMaterial {
    // Same reflectance law as `dzog-seed::enfold`: the OBSV page is lit
    // radiance, so normalise to mid reflectance while preserving chromatic
    // ratio.
    let c = [
        (color[0] / 255.0).clamp(0.0, 1.0),
        (color[1] / 255.0).clamp(0.0, 1.0),
        (color[2] / 255.0).clamp(0.0, 1.0),
    ];
    let luminance = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let scale = 0.42 / luminance.max(0.05);
    let mean = (c[0] + c[1] + c[2]) / 3.0;
    let albedo = [
        ((mean + (c[0] - mean) * 2.2) * scale).clamp(0.03, 0.85),
        ((mean + (c[1] - mean) * 2.2) * scale).clamp(0.03, 0.85),
        ((mean + (c[2] - mean) * 2.2) * scale).clamp(0.03, 0.85),
    ];
    SeedMaterial {
        albedo,
        // The spatial-form measurement pass overwrites roughness/form with
        // measured values; zero is the explicit unmeasured sentinel here
        // (never a fixed 0.75/form-0 fallback that survives into carriers).
        roughness: 0.0,
        form: 0,
        weight: weight.max(0.0),
    }
}

fn pixel_luma(rgb: [u8; 3]) -> f64 {
    0.2126 * rgb[0] as f64 + 0.7152 * rgb[1] as f64 + 0.0722 * rgb[2] as f64
}

/// Per-support-band spatial statistics measured directly from source pixels.
/// This is a form measurement (edge energy, orientation, scale bands,
/// roughness/relief), not a hue or brightness category. The RGB histogram and
/// 4x4 cell sums preserve measured appearance order (palette + field) as a
/// compact invariant, never a source page.
#[derive(Clone, Copy)]
struct BandStat {
    pixels: u64,
    rgb_sum: [f64; 3],
    luma_sum: f64,
    luma_sum2: f64,
    dx_sum: f64,
    dx_n: f64,
    dy_sum: f64,
    dy_n: f64,
    lap_sum: f64,
    lap_n: f64,
    grad_sum: f64,
    grad_n: f64,
    scale_sum: [f64; 4],
    scale_n: [f64; 4],
    field_rgb: [[f64; 3]; 16],
    field_weight: [f64; 16],
}

impl Default for BandStat {
    fn default() -> Self {
        Self {
            pixels: 0,
            rgb_sum: [0.0; 3],
            luma_sum: 0.0,
            luma_sum2: 0.0,
            dx_sum: 0.0,
            dx_n: 0.0,
            dy_sum: 0.0,
            dy_n: 0.0,
            lap_sum: 0.0,
            lap_n: 0.0,
            grad_sum: 0.0,
            grad_n: 0.0,
            scale_sum: [0.0; 4],
            scale_n: [0.0; 4],
            field_rgb: [[0.0; 3]; 16],
            field_weight: [0.0; 16],
        }
    }
}

/// Colour-family gate for appearance-order pixel selection: bounded RGB
/// distance plus a chroma-direction check when the target material is
/// saturated. A saturated blue wall therefore cannot absorb neutral gray
/// highlights that merely sit inside the broad RGB tolerance box.
fn order_colour_close(rgb: [u8; 3], target: [f32; 3], tolerance: f32) -> bool {
    let tmax = target[0].max(target[1]).max(target[2]);
    let tmin = target[0].min(target[1]).min(target[2]);
    if tmax < 1.0e-3 {
        return false;
    }
    let rmax = rgb[0].max(rgb[1]).max(rgb[2]) as f32;
    let rmin = rgb[0].min(rgb[1]).min(rgb[2]) as f32;
    if rmax < 1.0 {
        return false;
    }
    // Brightness family spans dark mortar through highlighted faces; the
    // colour-family term rejects foreign hues/neutrals without cutting the
    // dark joint pixels away from the measured mortar population.
    let tsat = (tmax - tmin) / tmax;
    let lo = (tmax - tolerance * 2.4).max(tmax * 0.04);
    // Saturated materials keep bright highlights; neutral materials use a
    // tight upper brightness family so a gray floor cannot absorb a brighter
    // neutral wall shown in the same support band.
    let hi = if tsat > 0.25 {
        tmax + tolerance * 2.0
    } else {
        tmax + tolerance * 0.55
    };
    if rmax < lo || rmax > hi {
        return false;
    }
    let rsat = (rmax - rmin) / rmax;
    if tsat > 0.25 {
        let tmean = (target[0] + target[1] + target[2]) / 3.0;
        let rmean = (rgb[0] as f32 + rgb[1] as f32 + rgb[2] as f32) / 3.0;
        let tvec = [
            target[0] - tmean,
            target[1] - tmean,
            target[2] - tmean,
        ];
        let rvec = [
            rgb[0] as f32 - rmean,
            rgb[1] as f32 - rmean,
            rgb[2] as f32 - rmean,
        ];
        let tnorm = (tvec[0] * tvec[0] + tvec[1] * tvec[1] + tvec[2] * tvec[2]).sqrt();
        let rnorm = (rvec[0] * rvec[0] + rvec[1] * rvec[1] + rvec[2] * rvec[2]).sqrt();
        if tnorm < 1.0e-3 || rnorm < (0.12 * tnorm).max(1.5) {
            return false;
        }
        let dot = tvec[0] * rvec[0] + tvec[1] * rvec[1] + tvec[2] * rvec[2];
        dot / (tnorm * rnorm + 1.0e-6) >= 0.80
    } else {
        rsat <= 0.34
    }
}

impl BandStat {
    fn add_rect(
        &mut self,
        frame: &RoomFrame,
        x0: usize,
        x1: usize,
        y0: usize,
        y1: usize,
        mask: Option<&[bool]>,
    ) {
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        const LAGS: [usize; 4] = [1, 2, 4, 8];
        for y in y0..y1 {
            for x in x0..x1 {
                if pixel_excluded(mask, frame.width, x, y) {
                    continue;
                }
                let rgb = frame.at(x, y);
                let l = pixel_luma(rgb);
                self.pixels += 1;
                self.rgb_sum[0] += rgb[0] as f64;
                self.rgb_sum[1] += rgb[1] as f64;
                self.rgb_sum[2] += rgb[2] as f64;
                let cell_x = ((x - x0) * 4 / (x1 - x0).max(1)).min(3);
                let cell_y = ((y - y0) * 4 / (y1 - y0).max(1)).min(3);
                let cell = cell_y * 4 + cell_x;
                for channel in 0..3 {
                    self.field_rgb[cell][channel] += rgb[channel] as f64;
                }
                self.field_weight[cell] += 1.0;
                self.luma_sum += l;
                self.luma_sum2 += l * l;
                let right_ok = x + 1 < x1 && !pixel_excluded(mask, frame.width, x + 1, y);
                let down_ok = y + 1 < y1 && !pixel_excluded(mask, frame.width, x, y + 1);
                if right_ok {
                    let d = (pixel_luma(frame.at(x + 1, y)) - l).abs();
                    self.dx_sum += d;
                    self.dx_n += 1.0;
                }
                if down_ok {
                    let d = (pixel_luma(frame.at(x, y + 1)) - l).abs();
                    self.dy_sum += d;
                    self.dy_n += 1.0;
                }
                if x > x0
                    && right_ok
                    && y > y0
                    && down_ok
                    && !pixel_excluded(mask, frame.width, x - 1, y)
                    && !pixel_excluded(mask, frame.width, x, y - 1)
                {
                    let lap = (pixel_luma(frame.at(x - 1, y))
                        + pixel_luma(frame.at(x + 1, y))
                        + pixel_luma(frame.at(x, y - 1))
                        + pixel_luma(frame.at(x, y + 1))
                        - 4.0 * l)
                        .abs();
                    self.lap_sum += lap;
                    self.lap_n += 1.0;
                }
                if right_ok && down_ok {
                    let gx = (pixel_luma(frame.at(x + 1, y)) - l).abs();
                    let gy = (pixel_luma(frame.at(x, y + 1)) - l).abs();
                    self.grad_sum += gx + gy;
                    self.grad_n += 1.0;
                }
                for (band, lag) in LAGS.iter().copied().enumerate() {
                    if x + lag < x1 && !pixel_excluded(mask, frame.width, x + lag, y) {
                        let d = (pixel_luma(frame.at(x + lag, y)) - l).abs();
                        self.scale_sum[band] += d;
                        self.scale_n[band] += 1.0;
                    }
                    if y + lag < y1 && !pixel_excluded(mask, frame.width, x, y + lag) {
                        let d = (pixel_luma(frame.at(x, y + lag)) - l).abs();
                        self.scale_sum[band] += d;
                        self.scale_n[band] += 1.0;
                    }
                }
            }
        }
    }

    /// Display-referred support-band radiance (mean RGB/luma/std) measured over
    /// the same masked pixels as the spatial-form statistics.
    fn measured_radiance(&self) -> Option<MeasuredRadiance> {
        if self.pixels == 0 {
            return None;
        }
        let n = self.pixels as f64;
        let mean_channel = |sum: f64| (sum / n / 255.0).clamp(0.0, 1.0) as f32;
        let luma_mean = (self.luma_sum / n).clamp(0.0, 255.0);
        let luma_var = (self.luma_sum2 / n - luma_mean * luma_mean).max(0.0);
        Some(MeasuredRadiance {
            mean_rgb: [
                mean_channel(self.rgb_sum[0]),
                mean_channel(self.rgb_sum[1]),
                mean_channel(self.rgb_sum[2]),
            ],
            luma_mean: (luma_mean / 255.0).clamp(0.0, 1.0) as f32,
            luma_std: (luma_var.sqrt() / 255.0).clamp(0.0, 1.0) as f32,
            samples: self.pixels.min(u32::MAX as u64) as u32,
        })
    }


    /// Accumulate appearance order only for pixels close to one measured
    /// material's modal reflectance colour, so a wall p-set does not absorb a
    /// cyan door or gray floor from the same screen band.
    fn add_rect_order(
        &mut self,
        frame: &RoomFrame,
        x0: usize,
        x1: usize,
        y0: usize,
        y1: usize,
        mask: Option<&[bool]>,
        target: [f32; 3],
        tolerance: f32,
        floor_band: bool,
    ) {
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        for y in y0..y1 {
            for x in x0..x1 {
                if pixel_excluded(mask, frame.width, x, y)
                    || (floor_band && !floor_order_sample_x(frame.width, x))
                {
                    continue;
                }
                let rgb = frame.at(x, y);
                if !order_colour_close(rgb, target, tolerance) {
                    continue;
                }
                self.pixels += 1;
                for channel in 0..3 {
                    self.rgb_sum[channel] += rgb[channel] as f64;
                }
                let cell_x = ((x - x0) * 4 / (x1 - x0).max(1)).min(3);
                let cell_y = ((y - y0) * 4 / (y1 - y0).max(1)).min(3);
                let cell = cell_y * 4 + cell_x;
                for channel in 0..3 {
                    self.field_rgb[cell][channel] += rgb[channel] as f64;
                }
                self.field_weight[cell] += 1.0;
            }
        }
    }

    fn to_spatial_form(self) -> SpatialFormStats {
        if self.pixels == 0 {
            return SpatialFormStats::default();
        }
        let n = self.pixels as f64;
        let mean = self.luma_sum / n;
        let variance = (self.luma_sum2 / n - mean * mean).max(0.0);
        let std = variance.sqrt();
        let dx = if self.dx_n > 0.0 {
            self.dx_sum / self.dx_n
        } else {
            0.0
        };
        let dy = if self.dy_n > 0.0 {
            self.dy_sum / self.dy_n
        } else {
            0.0
        };
        let edge_density = (0.5 * (dx + dy) / 255.0).clamp(0.0, 1.0);
        let contrast = (std / 255.0).clamp(0.0, 1.0);
        let orientation_anisotropy = ((dx + 0.5) / (dy + 0.5)).ln().clamp(-4.0, 4.0) as f32;
        let lap_mean = if self.lap_n > 0.0 {
            self.lap_sum / self.lap_n
        } else {
            0.0
        };
        let grad_mean = if self.grad_n > 0.0 {
            self.grad_sum / self.grad_n
        } else {
            0.0
        };
        let rough_ratio = (lap_mean / (grad_mean + 1.0)).clamp(0.0, 4.0);
        let roughness = (0.22 + 0.22 * rough_ratio).clamp(0.05, 0.95) as f32;
        let mut scale = [0.0f64; 4];
        let mut scale_total = 0.0;
        let mut dominant = 0usize;
        for band in 0..4 {
            if self.scale_n[band] > 0.0 {
                scale[band] = self.scale_sum[band] / self.scale_n[band];
            }
            scale_total += scale[band];
            if scale[band] > scale[dominant] {
                dominant = band;
            }
        }
        let mut band_energy = [0.0f32; 4];
        if scale_total > 1.0e-6 {
            for band in 0..4 {
                band_energy[band] = (scale[band] / scale_total).clamp(0.0, 1.0) as f32;
            }
        }
        let periodicity_scale = if scale_total > 1.0e-6 {
            [1usize, 2, 4, 8][dominant] as f32 / 320.0
        } else {
            0.0
        };
        let relief = (0.45 * edge_density + 0.55 * roughness as f64).clamp(0.0, 1.0) as f32;
        SpatialFormStats {
            band_energy,
            orientation_anisotropy,
            edge_density: edge_density as f32,
            contrast: contrast as f32,
            periodicity_scale,
            component_size_mean: 0.0,
            relief,
            roughness,
        }
    }
}

/// Mean connected-component area (normalized by band area) of above-mean
/// edge/feature pixels in one support band. Deterministic 4-neighbour flood
/// fill; captures texture-element scale without colour semantics.
fn component_size_mean(
    frame: &RoomFrame,
    x0: usize,
    x1: usize,
    y0: usize,
    y1: usize,
    mask: Option<&[bool]>,
) -> f32 {
    if x1 <= x0 + 1 || y1 <= y0 + 1 {
        return 0.0;
    }
    let w = x1 - x0;
    let h = y1 - y0;
    let mut luma = vec![0.0f64; w * h];
    let mut visible = vec![false; w * h];
    let mut total_luma = 0.0f64;
    let mut total = 0u64;
    for y in y0..y1 {
        for x in x0..x1 {
            let i = (y - y0) * w + (x - x0);
            if pixel_excluded(mask, frame.width, x, y) {
                continue;
            }
            let l = pixel_luma(frame.at(x, y));
            luma[i] = l;
            visible[i] = true;
            total_luma += l;
            total += 1;
        }
    }
    if total < 8 {
        return 0.0;
    }
    let mean_luma = total_luma / total as f64;
    let mut grad = vec![0.0f64; w * h];
    let mut grad_sum = 0.0f64;
    let mut grad_n = 0u64;
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if !visible[i] {
                continue;
            }
            let mut gx = 0.0;
            if x + 1 < w && visible[i + 1] {
                gx = (luma[i + 1] - luma[i]).abs();
            }
            let mut gy = 0.0;
            if y + 1 < h && visible[i + w] {
                gy = (luma[i + w] - luma[i]).abs();
            }
            grad[i] = (gx + gy) * 0.5;
            grad_sum += grad[i];
            grad_n += 1;
        }
    }
    let mean_grad = if grad_n > 0 {
        grad_sum / grad_n as f64
    } else {
        0.0
    };
    let threshold = (mean_grad * 1.2).max(2.0);
    let active =
        |i: usize| visible[i] && (grad[i] > threshold || (luma[i] - mean_luma).abs() > 48.0);
    let mut seen = vec![false; w * h];
    let mut component_total = 0u64;
    let mut components = 0u64;
    for start in 0..w * h {
        if seen[start] || !active(start) {
            continue;
        }
        let mut stack = vec![start];
        seen[start] = true;
        let mut area = 0u64;
        while let Some(i) = stack.pop() {
            area += 1;
            let x = i % w;
            let y = i / w;
            let neighbors = [
                if x > 0 { Some(i - 1) } else { None },
                if x + 1 < w { Some(i + 1) } else { None },
                if y > 0 { Some(i - w) } else { None },
                if y + 1 < h { Some(i + w) } else { None },
            ];
            for next in neighbors.into_iter().flatten() {
                if !seen[next] && active(next) {
                    seen[next] = true;
                    stack.push(next);
                }
            }
        }
        component_total += area;
        components += 1;
    }
    if components == 0 {
        0.0
    } else {
        (component_total as f64 / components as f64 / (w * h) as f64) as f32
    }
}

/// Rasterize a component's pixel set into an 8x8 bbox occupancy mask.
fn component_silhouette_mask(
    pixels: &[(usize, usize)],
    min_x: usize,
    min_y: usize,
    bbox_w: usize,
    bbox_h: usize,
) -> [u8; 8] {
    let mut mask = [0u8; 8];
    let bw = bbox_w.max(1);
    let bh = bbox_h.max(1);
    for &(x, y) in pixels {
        let col = ((x - min_x) * FeatureSilhouette::SIDE / bw).min(FeatureSilhouette::SIDE - 1);
        let row = ((y - min_y) * FeatureSilhouette::SIDE / bh).min(FeatureSilhouette::SIDE - 1);
        mask[row] |= 1u8 << (FeatureSilhouette::SIDE - 1 - col);
    }
    mask
}

fn feature_silhouette_from_mask(
    mask: [u8; 8],
    aspect: f32,
    orientation: f32,
    relief: f32,
) -> FeatureSilhouette {
    let depth = (0.004 + 0.04 * relief.clamp(0.0, 1.0)).clamp(0.002, 0.06);
    let outline = FeatureSilhouette::outline_of(&mask);
    FeatureSilhouette {
        mask,
        occupancy: FeatureSilhouette::occupancy_of(&mask),
        aspect: aspect.clamp(0.25, 4.0),
        orientation,
        attachment_depth: depth,
        bevel: (depth * (1.2 + 0.6 * outline)).clamp(depth, 0.06),
        outline,
    }
}

/// One localized residual/observer-mask component observed in one frame.
#[derive(Clone, Copy, Debug)]
struct ComponentObs {
    region: usize,
    frame_index: usize,
    frame_order: usize,
    support: u16,
    bbox_norm: [f32; 4],
    center_norm: [f32; 2],
    center_window: [f32; 2],
    half_window: [f32; 2],
    anchor: [f32; 2],
    half_extent: [f32; 2],
    orientation_angle: f64,
    centroid_px: (f64, f64),
    area_px: usize,
    area_share: f32,
    mean_lifted: [f32; 3],
    /// Un-lifted mean source colour (chroma-preserving material reflectance).
    mean_raw: [f32; 3],
    mean_luma: f32,
    residual_contrast: f32,
    spatial_form: SpatialFormStats,
    /// Component pixel fill inside its bounding box.
    silhouette_fill: f32,
    /// Vertically elongated wall-band inset silhouette (door-like geometry).
    door_like: bool,
    /// 8x8 binary occupancy mask of the component inside its bbox.
    mask: [u8; 8],
    /// Bbox width/height aspect clamped to [0.25, 4].
    aspect: f32,
}

#[derive(Clone, Debug)]
struct ComponentTrack {
    obs: Vec<ComponentObs>,
    last_bbox_norm: [f32; 4],
    last_center_norm: [f32; 2],
    last_area_share: f32,
    iou_sum: f64,
    iou_count: f64,
}

/// One object/feature p-set draft before materialization into the world.
#[derive(Clone, Debug)]
struct FeatureDraft {
    region_index: usize,
    support: u16,
    /// Un-lifted mean source colour used for material reflectance so feature
    /// p-sets preserve chromatic ratio (lifted colours stay on the transport
    /// aggregate for residual contrast/variance matching).
    colour_raw: [f32; 3],
    anchor: [f32; 2],
    half_extent: [f32; 2],
    emission: f32,
    weight: f32,
    pixel_count: u32,
    confidence: f32,
    provenance: ProvenanceRecord,
    object: ObjectDetail,
    spatial_form: SpatialFormStats,
    form: u32,
    /// Measured track evidence for observer/free processes (`None` for
    /// world-surface objects, which stay unchanged).
    track: Option<ProcessTrack>,
    /// Window-normalized bbox for metric depth lifting (`None` for mask
    /// processes, which are observer/actor layers rather than world surfaces).
    lift_bbox: Option<([f32; 2], [f32; 2])>,
}

#[derive(Clone, Copy, Debug)]
struct TrackAggregate {
    region: usize,
    support: u16,
    total_pixels: u32,
    coverage: f32,
    mean_center_track: [f32; 2],
    mean_center_window: [f32; 2],
    mean_half_window: [f32; 2],
    mean_anchor: [f32; 2],
    mean_half_extent: [f32; 2],
    mean_lifted: [f32; 3],
    mean_raw: [f32; 3],
    mean_luma: f32,
    residual_contrast: f32,
    spatial_form: SpatialFormStats,
    mean_angle: f64,
    mean_mask: [u8; 8],
    mean_aspect: f32,
    orientation_var: f32,
    endpoint_disp: f32,
    path_len: f32,
    area_variation: f32,
    weight: f32,
    first_frame: usize,
    last_frame: usize,
    iou_mean: f32,
    obs_len: usize,
    door_like: bool,
}

fn bbox_iou(a: [f32; 4], b: [f32; 4]) -> f32 {
    let x0 = a[0].max(b[0]);
    let y0 = a[1].max(b[1]);
    let x1 = a[2].min(b[2]);
    let y1 = a[3].min(b[3]);
    let inter = (x1 - x0).max(0.0) * (y1 - y0).max(0.0);
    let area_a = (a[2] - a[0]).max(0.0) * (a[3] - a[1]).max(0.0);
    let area_b = (b[2] - b[0]).max(0.0) * (b[3] - b[1]).max(0.0);
    let union = area_a + area_b - inter;
    if union <= 1.0e-9 {
        0.0
    } else {
        (inter / union).clamp(0.0, 1.0)
    }
}

/// One raw track event recorded while associating components, keyed by
/// stable track indices (assigned in creation order).
#[derive(Clone, Copy, Debug)]
struct RawTrackEvent {
    kind: TrackEventKind,
    track: usize,
    frame: usize,
    frame_order: usize,
    related_anchor: [f32; 2],
    absorbed: bool,
}

fn track_candidate(
    comp: &ComponentObs,
    last: &ComponentObs,
    max_gap: usize,
) -> Option<(f32, f32)> {
    let order = comp.frame_order;
    if order <= last.frame_order || order - last.frame_order > max_gap + 1 {
        return None;
    }
    let a = comp.area_share.max(1.0e-6);
    let b = last.area_share.max(1.0e-6);
    let area_ratio = (a / b).max(b / a);
    if area_ratio > 5.0 {
        return None;
    }
    let iou = bbox_iou(last.bbox_norm, comp.bbox_norm);
    let dx = comp.center_norm[0] - last.center_norm[0];
    let dy = comp.center_norm[1] - last.center_norm[1];
    let dist = (dx * dx + dy * dy).sqrt();
    if iou < FEATURE_TRACK_IOU_MIN && dist > FEATURE_TRACK_MATCH_DISTANCE {
        return None;
    }
    Some((iou, dist))
}

/// Track localized components across frames by normalized bbox IoU and
/// centroid proximity. Deterministic: frame order, component area/center
/// order and lower-index tie breaks fully determine association. Fission
/// (one track splitting into two) and fusion (two tracks merging) are emitted
/// honestly from the same association pass.
fn track_components(
    per_frame: Vec<Vec<ComponentObs>>,
    max_gap: usize,
) -> (Vec<ComponentTrack>, Vec<RawTrackEvent>) {
    let mut tracks: Vec<ComponentTrack> = Vec::new();
    let mut absorbed_tracks: Vec<bool> = Vec::new();
    let mut events: Vec<RawTrackEvent> = Vec::new();
    for mut comps in per_frame {
        comps.sort_by(|a, b| {
            b.area_share
                .total_cmp(&a.area_share)
                .then_with(|| a.center_norm[0].total_cmp(&b.center_norm[0]))
                .then_with(|| a.center_norm[1].total_cmp(&b.center_norm[1]))
                .then_with(|| a.centroid_px.0.total_cmp(&b.centroid_px.0))
                .then_with(|| a.centroid_px.1.total_cmp(&b.centroid_px.1))
        });
        // Snapshot each track's state before this frame so fission/fusion
        // detection sees only the previous observation, never a same-frame
        // association.
        let previous: Vec<Option<ComponentObs>> =
            tracks.iter().map(|track| track.obs.last().copied()).collect();
        let existing_tracks = tracks.len();
        let mut matched: Vec<usize> = Vec::new();
        let mut frame_matches: Vec<(usize, ComponentObs)> = Vec::new();
        for comp in comps {
            let mut best: Option<(usize, f32, f32)> = None;
            for (ti, track) in tracks.iter().enumerate() {
                if matched.contains(&ti) || absorbed_tracks.get(ti).copied().unwrap_or(false) {
                    continue;
                }
                let Some(last) = track.obs.last() else {
                    continue;
                };
                let Some((iou, dist)) = track_candidate(&comp, last, max_gap) else {
                    continue;
                };
                let better = match best {
                    None => true,
                    Some((_, best_iou, best_dist)) => {
                        iou > best_iou + 1.0e-6
                            || ((iou - best_iou).abs() <= 1.0e-6 && dist < best_dist - 1.0e-6)
                    }
                };
                if better {
                    best = Some((ti, iou, dist));
                }
            }
            if let Some((ti, iou, _)) = best {
                matched.push(ti);
                let track = &mut tracks[ti];
                track.iou_sum += iou as f64;
                track.iou_count += 1.0;
                track.last_bbox_norm = comp.bbox_norm;
                track.last_center_norm = comp.center_norm;
                track.last_area_share = comp.area_share;
                track.obs.push(comp);
                frame_matches.push((ti, comp));
            } else {
                // A new component overlapping a track already matched in this
                // frame is a fission of that matched parent.
                let mut fission_parent: Option<(usize, f32, f32)> = None;
                for (ti, last) in previous.iter().enumerate() {
                    if !matched.contains(&ti) {
                        continue;
                    }
                    let Some(last) = last else {
                        continue;
                    };
                    let Some((iou, dist)) = track_candidate(&comp, last, max_gap) else {
                        continue;
                    };
                    let better = match fission_parent {
                        None => true,
                        Some((_, best_iou, best_dist)) => {
                            iou > best_iou + 1.0e-6
                                || ((iou - best_iou).abs() <= 1.0e-6
                                    && dist < best_dist - 1.0e-6)
                        }
                    };
                    if better {
                        fission_parent = Some((ti, iou, dist));
                    }
                }
                let child = tracks.len();
                if let Some((parent, _, _)) = fission_parent {
                    let parent_anchor = frame_matches
                        .iter()
                        .find(|(ti, _)| *ti == parent)
                        .map(|(_, obs)| obs.anchor)
                        .unwrap_or(comp.anchor);
                    events.push(RawTrackEvent {
                        kind: TrackEventKind::Fission,
                        track: parent,
                        frame: comp.frame_index,
                        frame_order: comp.frame_order,
                        related_anchor: comp.anchor,
                        absorbed: false,
                    });
                    events.push(RawTrackEvent {
                        kind: TrackEventKind::Fission,
                        track: child,
                        frame: comp.frame_index,
                        frame_order: comp.frame_order,
                        related_anchor: parent_anchor,
                        absorbed: false,
                    });
                }
                tracks.push(ComponentTrack {
                    obs: vec![comp],
                    last_bbox_norm: comp.bbox_norm,
                    last_center_norm: comp.center_norm,
                    last_area_share: comp.area_share,
                    iou_sum: 0.0,
                    iou_count: 0.0,
                });
                absorbed_tracks.push(false);
            }
        }
        // Fusion: a track from a previous frame unmatched in this frame whose
        // prior bbox substantially overlaps a component now owned by another
        // track was absorbed into that surviving track.
        for ti in 0..existing_tracks {
            if matched.contains(&ti)
                || events.iter().any(|event| {
                    event.track == ti && event.kind == TrackEventKind::Fusion && event.absorbed
                })
            {
                continue;
            }
            let Some(last) = previous[ti] else {
                continue;
            };
            let mut best_merge: Option<(usize, f32, f32, ComponentObs)> = None;
            for (survivor, comp) in &frame_matches {
                let Some((iou, dist)) = track_candidate(comp, &last, max_gap) else {
                    continue;
                };
                let better = match best_merge {
                    None => true,
                    Some((_, best_iou, best_dist, _)) => {
                        iou > best_iou + 1.0e-6
                            || ((iou - best_iou).abs() <= 1.0e-6
                                && dist < best_dist - 1.0e-6)
                    }
                };
                if better {
                    best_merge = Some((*survivor, iou, dist, *comp));
                }
            }
            if let Some((survivor, _, _, comp)) = best_merge {
                if let Some(flag) = absorbed_tracks.get_mut(ti) {
                    *flag = true;
                }
                events.push(RawTrackEvent {
                    kind: TrackEventKind::Fusion,
                    track: ti,
                    frame: comp.frame_index,
                    frame_order: comp.frame_order,
                    related_anchor: comp.anchor,
                    absorbed: true,
                });
                events.push(RawTrackEvent {
                    kind: TrackEventKind::Fusion,
                    track: survivor,
                    frame: comp.frame_index,
                    frame_order: comp.frame_order,
                    related_anchor: last.anchor,
                    absorbed: false,
                });
            }
        }
    }
    (tracks, events)
}

fn aggregate_track(track: &ComponentTrack, denominator_frames: usize) -> TrackAggregate {
    let obs = &track.obs;
    let n = obs.len().max(1);
    let mut total_pixels = 0u32;
    let mut center_track = [0.0f64; 2];
    let mut center_window = [0.0f64; 2];
    let mut half_window = [0.0f64; 2];
    let mut anchor = [0.0f64; 2];
    let mut half_extent = [0.0f64; 3];
    let mut lifted = [0.0f64; 3];
    let mut raw = [0.0f64; 3];
    let mut luma = 0.0f64;
    let mut contrast = 0.0f64;
    let mut weight_w = 0.0f64;
    let mut cos2 = 0.0f64;
    let mut sin2 = 0.0f64;
    let mut area_min = f32::INFINITY;
    let mut area_max = 0.0f32;
    let mut area_sum = 0.0f32;
    let mut path_len = 0.0f64;
    let mut region_counts = std::collections::BTreeMap::new();
    let mut support_counts = std::collections::BTreeMap::new();
    let mut spatial = [0.0f64; 11];
    let mut mask_votes = [[0.0f64; 8]; 8];
    let mut aspect_sum = 0.0f64;
    let mut door_votes = 0usize;
    for (i, ob) in obs.iter().enumerate() {
        if ob.door_like {
            door_votes += 1;
        }
        total_pixels = total_pixels.saturating_add(ob.area_px as u32);
        let w = ob.area_px.max(1) as f64;
        weight_w += w;
        for axis in 0..2 {
            center_track[axis] += ob.center_norm[axis] as f64;
            center_window[axis] += ob.center_window[axis] as f64;
            half_window[axis] += ob.half_window[axis] as f64;
            anchor[axis] += ob.anchor[axis] as f64;
        }
        for axis in 0..2 {
            half_extent[axis] += ob.half_extent[axis] as f64;
        }
        for axis in 0..3 {
            lifted[axis] += ob.mean_lifted[axis] as f64 * w;
            raw[axis] += ob.mean_raw[axis] as f64 * w;
        }
        luma += ob.mean_luma as f64 * w;
        contrast += ob.residual_contrast as f64 * w;
        cos2 += (2.0 * ob.orientation_angle).cos();
        sin2 += (2.0 * ob.orientation_angle).sin();
        for row in 0..FeatureSilhouette::SIDE {
            let bits = ob.mask[row];
            for col in 0..FeatureSilhouette::SIDE {
                if bits & (1u8 << (FeatureSilhouette::SIDE - 1 - col)) != 0 {
                    mask_votes[row][col] += w;
                }
            }
        }
        aspect_sum += ob.aspect as f64 * w;
        area_min = area_min.min(ob.area_share);
        area_max = area_max.max(ob.area_share);
        area_sum += ob.area_share;
        *region_counts.entry(ob.region).or_insert(0usize) += 1;
        *support_counts.entry(ob.support).or_insert(0usize) += 1;
        spatial[0] += ob.spatial_form.orientation_anisotropy as f64 * w;
        spatial[1] += ob.spatial_form.edge_density as f64 * w;
        spatial[2] += ob.spatial_form.contrast as f64 * w;
        spatial[3] += ob.spatial_form.periodicity_scale as f64 * w;
        spatial[4] += ob.spatial_form.component_size_mean as f64 * w;
        spatial[5] += ob.spatial_form.relief as f64 * w;
        spatial[6] += ob.spatial_form.roughness as f64 * w;
        for band in 0..4 {
            spatial[7 + band] += ob.spatial_form.band_energy[band] as f64 * w;
        }
        if i > 0 {
            let prev = &obs[i - 1];
            let dx = ob.center_norm[0] - prev.center_norm[0];
            let dy = ob.center_norm[1] - prev.center_norm[1];
            path_len += ((dx * dx + dy * dy) as f64).sqrt();
        }
    }
    let first = &obs[0];
    let last = &obs[obs.len().saturating_sub(1)];
    let dx = last.center_norm[0] - first.center_norm[0];
    let dy = last.center_norm[1] - first.center_norm[1];
    let endpoint_disp = ((dx * dx + dy * dy) as f64).sqrt() as f32;
    let cos_mean = cos2 / n as f64;
    let sin_mean = sin2 / n as f64;
    let resultant = (cos_mean * cos_mean + sin_mean * sin_mean)
        .sqrt()
        .clamp(0.0, 1.0);
    let mean_angle = 0.5 * sin_mean.atan2(cos_mean);
    let region = region_counts
        .iter()
        .max_by(|a, b| a.1.cmp(b.1).then_with(|| b.0.cmp(a.0)))
        .map(|(r, _)| *r)
        .unwrap_or(first.region);
    let support = support_counts
        .iter()
        .max_by(|a, b| a.1.cmp(b.1).then_with(|| b.0.cmp(a.0)))
        .map(|(s, _)| *s)
        .unwrap_or(first.support);
    let inv_w = if weight_w > 0.0 { 1.0 / weight_w } else { 0.0 };
    let inv_n = 1.0 / n as f64;
    let mut mean_mask = [0u8; 8];
    for row in 0..FeatureSilhouette::SIDE {
        for col in 0..FeatureSilhouette::SIDE {
            if weight_w > 0.0 && mask_votes[row][col] > weight_w * 0.5 {
                mean_mask[row] |= 1u8 << (FeatureSilhouette::SIDE - 1 - col);
            }
        }
    }
    if FeatureSilhouette::occupied_cells(&mean_mask) == 0 {
        mean_mask = [0xFF; 8];
    }
    let mean_aspect = if weight_w > 0.0 {
        ((aspect_sum * inv_w) as f32).clamp(0.25, 4.0)
    } else {
        1.0
    };
    let band_energy = [
        (spatial[7] * inv_w).max(0.0) as f32,
        (spatial[8] * inv_w).max(0.0) as f32,
        (spatial[9] * inv_w).max(0.0) as f32,
        (spatial[10] * inv_w).max(0.0) as f32,
    ];
    let spatial_form = SpatialFormStats {
        band_energy,
        orientation_anisotropy: (spatial[0] * inv_w) as f32,
        edge_density: (spatial[1] * inv_w).max(0.0) as f32,
        contrast: (spatial[2] * inv_w).max(0.0) as f32,
        periodicity_scale: (spatial[3] * inv_w).max(0.0) as f32,
        component_size_mean: (spatial[4] * inv_w).max(0.0) as f32,
        relief: (spatial[5] * inv_w).clamp(0.0, 1.0) as f32,
        roughness: (spatial[6] * inv_w).clamp(0.0, 1.0) as f32,
    };
    let mean_area = area_sum / n as f32;
    let area_variation = if mean_area > 1.0e-6 {
        ((area_max - area_min) / mean_area).clamp(0.0, 10.0)
    } else {
        0.0
    };
    TrackAggregate {
        region,
        support,
        total_pixels,
        coverage: obs.len() as f32 / denominator_frames.max(1) as f32,
        mean_center_track: [
            (center_track[0] * inv_n) as f32,
            (center_track[1] * inv_n) as f32,
        ],
        mean_center_window: [
            (center_window[0] * inv_n) as f32,
            (center_window[1] * inv_n) as f32,
        ],
        mean_half_window: [
            (half_window[0] * inv_n) as f32,
            (half_window[1] * inv_n) as f32,
        ],
        mean_anchor: [(anchor[0] * inv_n) as f32, (anchor[1] * inv_n) as f32],
        mean_half_extent: [
            (half_extent[0] * inv_n) as f32,
            (half_extent[1] * inv_n) as f32,
        ],
        mean_lifted: [
            (lifted[0] * inv_w) as f32,
            (lifted[1] * inv_w) as f32,
            (lifted[2] * inv_w) as f32,
        ],
        mean_raw: [
            (raw[0] * inv_w) as f32,
            (raw[1] * inv_w) as f32,
            (raw[2] * inv_w) as f32,
        ],
        mean_luma: (luma * inv_w) as f32,
        residual_contrast: (contrast * inv_w) as f32,
        spatial_form,
        mean_angle,
        mean_mask,
        mean_aspect,
        orientation_var: (1.0 - resultant).clamp(0.0, 1.0) as f32,
        endpoint_disp,
        path_len: path_len as f32,
        area_variation,
        weight: mean_area.clamp(0.0, 1.0),
        first_frame: first.frame_index,
        last_frame: last.frame_index,
        iou_mean: if track.iou_count > 0.0 {
            (track.iou_sum / track.iou_count).clamp(0.0, 1.0) as f32
        } else {
            1.0
        },
        obs_len: obs.len(),
        door_like: door_votes * 2 >= obs.len(),
    }
}

fn support_orientation_vec(support: u16, angle: f64) -> [f32; 3] {
    let c = angle.cos() as f32;
    let s = angle.sin() as f32;
    let v = match support {
        1 => [c, s, 0.0],
        _ => [c, 0.0, s],
    };
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if len > 1.0e-6 && len.is_finite() {
        [v[0] / len, v[1] / len, v[2] / len]
    } else {
        [1.0, 0.0, 0.0]
    }
}

fn track_cadence_hz(track: &ComponentTrack) -> Option<f32> {
    if track.obs.len() < 3 {
        return None;
    }
    let duration = track
        .obs
        .last()
        .unwrap()
        .frame_index
        .saturating_sub(track.obs.first().unwrap().frame_index) as f32;
    if duration <= 0.0 {
        return None;
    }
    let values: Vec<f32> = track.obs.iter().map(|o| o.area_share).collect();
    let mean = values.iter().sum::<f32>() / values.len() as f32;
    let mut crossings = 0usize;
    for pair in values.windows(2) {
        let a = pair[0] - mean;
        let b = pair[1] - mean;
        if a * b < 0.0 {
            crossings += 1;
        }
    }
    if crossings >= 2 {
        Some((crossings as f32 / (2.0 * duration)).max(0.0))
    } else {
        None
    }
}

/// Normalized feature emission cue: mean luma above the neutral `0.50` floor
/// maps onto `0..FEATURE_EMISSION_MAX`; ceiling fixtures and bright wall
/// beacons share the one law, with luminaire thresholds applied by the
/// projector.
pub(crate) fn measured_feature_emission(mean_luma: f32) -> f32 {
    ((mean_luma - 0.50) * 3.0).clamp(0.0, FEATURE_EMISSION_MAX)
}

#[cfg(test)]
#[test]
fn bright_fixture_emission_clears_luminaire_cue_and_saturates() {
    assert_eq!(measured_feature_emission(0.45), 0.0);
    assert!((measured_feature_emission(0.61) - 0.30).abs() < 1.0e-6);
    assert_eq!(measured_feature_emission(0.95), FEATURE_EMISSION_MAX);
}

fn finalize_world_track(track: &ComponentTrack, agg: &TrackAggregate) -> FeatureDraft {
    let mut colour_var = 0.0f32;
    let mut luma_var = 0.0f32;
    for ob in &track.obs {
        let colour_delta = (0..3)
            .map(|c| (ob.mean_lifted[c] - agg.mean_lifted[c]).abs() / 255.0)
            .fold(0.0f32, f32::max);
        colour_var = colour_var.max(colour_delta);
        luma_var = luma_var.max((ob.mean_luma - agg.mean_luma).abs());
    }
    let temporal = if agg.obs_len <= 1 {
        TemporalMode::Transient
    } else if agg.endpoint_disp > FEATURE_MOTION_THRESHOLD
        || (agg.path_len > FEATURE_MOTION_THRESHOLD * 2.0
            && agg.endpoint_disp > FEATURE_MOTION_THRESHOLD * 0.5)
    {
        TemporalMode::Moving
    } else if agg.path_len > FEATURE_MOTION_THRESHOLD * 2.0
        || agg.area_variation > FEATURE_ANIMATION_AREA_THRESHOLD
        || agg.orientation_var > 0.06
        || colour_var > 0.18
        || luma_var > 0.15
    {
        TemporalMode::Animated
    } else if agg.coverage < 0.35 {
        TemporalMode::Transient
    } else {
        TemporalMode::Static
    };
    let contrast_conf = (agg.residual_contrast / 0.35).clamp(0.0, 1.0);
    let support_conf = agg.total_pixels as f32 / (agg.total_pixels as f32 + 32.0);
    let iou_conf = 0.6 + 0.4 * agg.iou_mean.clamp(0.0, 1.0);
    let confidence =
        (agg.coverage.clamp(0.0, 1.0) * (0.45 + 0.55 * contrast_conf) * support_conf * iou_conf)
            .clamp(0.01, 1.0);
    let emission = measured_feature_emission(agg.mean_luma);
    let relief = (agg.residual_contrast + 0.25 * agg.spatial_form.edge_density).clamp(0.0, 1.0);
    let lifetime_s = Some([agg.first_frame as f32, agg.last_frame as f32]);
    let cadence_hz = if matches!(temporal, TemporalMode::Animated | TemporalMode::Moving) {
        track_cadence_hz(track)
    } else {
        None
    };
    let silhouette = feature_silhouette_from_mask(
        agg.mean_mask,
        agg.mean_aspect,
        agg.mean_angle as f32,
        relief,
    );
    let object = ObjectDetail {
        anchor_world: None,
        orientation: Some(support_orientation_vec(agg.support, agg.mean_angle)),
        extent_world: None,
        depth: None,
        relief: Some(relief),
        attachment: ObjectAttachment::Surface,
        temporal,
        lifetime_s,
        cadence_hz,
        observer_attached: false,
        silhouette: Some(silhouette),
    };
    let mut spatial_form = agg.spatial_form;
    spatial_form.roughness = spatial_form.roughness.clamp(0.05, 0.95);
    spatial_form.relief = spatial_form.relief.clamp(0.0, 1.0);
    FeatureDraft {
        region_index: agg.region,
        support: agg.support,
        colour_raw: agg.mean_raw,
        anchor: [
            agg.mean_anchor[0].clamp(-0.45, 0.45),
            agg.mean_anchor[1].clamp(0.05, 0.95),
        ],
        half_extent: [
            agg.mean_half_extent[0].clamp(0.004, 0.45),
            agg.mean_half_extent[1].clamp(0.004, 0.45),
        ],
        emission,
        weight: agg.weight.clamp(0.0, 1.0),
        pixel_count: agg.total_pixels.max(1),
        confidence,
        provenance: observed_evidence_provenance(),
        object,
        spatial_form,
        form: if agg.support == 1 && agg.door_like {
            MATERIAL_FORM_DOOR
        } else {
            0
        },
        track: None,
        lift_bbox: Some((agg.mean_center_window, agg.mean_half_window)),
    }
}

fn bounded_track_samples(obs: &[ComponentObs]) -> Vec<TrackSample> {
    let n = obs.len();
    if n == 0 {
        return Vec::new();
    }
    let chosen: Vec<usize> = if n <= MAX_TRACK_SAMPLES {
        (0..n).collect()
    } else {
        (0..MAX_TRACK_SAMPLES)
            .map(|i| i * (n - 1) / (MAX_TRACK_SAMPLES - 1))
            .collect()
    };
    chosen
        .into_iter()
        .map(|index| {
            let ob = obs[index];
            TrackSample {
                frame: ob.frame_index,
                bbox: ob.bbox_norm,
                anchor: ob.anchor,
                scale: ob.half_extent,
                silhouette_fill: ob.silhouette_fill,
                area_share: ob.area_share,
            }
        })
        .collect()
}

fn track_trajectory(obs: &[ComponentObs], agg: &TrackAggregate) -> TrackTrajectory {
    let first = &obs[0];
    let last = &obs[obs.len() - 1];
    let mut min_scale = [f32::INFINITY; 2];
    let mut max_scale = [0.0f32; 2];
    let mut area_sum = 0.0f32;
    let mut fill_sum = 0.0f32;
    for ob in obs {
        for axis in 0..2 {
            min_scale[axis] = min_scale[axis].min(ob.half_extent[axis]);
            max_scale[axis] = max_scale[axis].max(ob.half_extent[axis]);
        }
        area_sum += ob.area_share;
        fill_sum += ob.silhouette_fill;
    }
    let inv = 1.0 / obs.len() as f32;
    TrackTrajectory {
        samples: obs.len(),
        start_frame: first.frame_index,
        end_frame: last.frame_index,
        start_anchor: first.anchor,
        end_anchor: last.anchor,
        path_length: agg.path_len.max(0.0),
        endpoint_displacement: agg.endpoint_disp.max(0.0),
        mean_scale: agg.mean_half_extent,
        min_scale,
        max_scale,
        mean_area_share: (area_sum * inv).clamp(0.0, 1.0),
        mean_silhouette_fill: (fill_sum * inv).clamp(0.0, 1.0),
    }
}

fn build_process_track(
    track: &ComponentTrack,
    agg: &TrackAggregate,
    track_id: usize,
    raw_events: &[RawTrackEvent],
    last_sequence_order: usize,
    base_confidence: f32,
    provenance: ProvenanceRecord,
) -> ProcessTrack {
    let obs = &track.obs;
    let first_order = obs.first().map_or(0, |ob| ob.frame_order);
    let last_order = obs.last().map_or(0, |ob| ob.frame_order);
    let lifetime_s = Some([agg.first_frame as f32, agg.last_frame as f32]);
    let own_events: Vec<&RawTrackEvent> = raw_events
        .iter()
        .filter(|event| event.track == track_id)
        .collect();
    let absorbed = own_events
        .iter()
        .any(|event| event.kind == TrackEventKind::Fusion && event.absorbed);
    let fission_at_start = own_events
        .iter()
        .any(|event| event.kind == TrackEventKind::Fission && event.frame_order == first_order);
    let mut events: Vec<TrackEvent> = own_events
        .iter()
        .map(|event| TrackEvent {
            kind: event.kind,
            frame: event.frame,
            lifetime_s,
            related_anchor: Some(event.related_anchor),
            confidence: base_confidence.clamp(0.0, 1.0),
            provenance,
        })
        .collect();
    if first_order > 0 && !fission_at_start {
        let frame = obs.first().map_or(0, |ob| ob.frame_index);
        events.push(TrackEvent {
            kind: TrackEventKind::Appearance,
            frame,
            lifetime_s,
            related_anchor: None,
            confidence: base_confidence.clamp(0.0, 1.0),
            provenance,
        });
    }
    if last_order < last_sequence_order && !absorbed {
        let frame = obs.last().map_or(0, |ob| ob.frame_index);
        events.push(TrackEvent {
            kind: TrackEventKind::Disappearance,
            frame,
            lifetime_s,
            related_anchor: None,
            confidence: base_confidence.clamp(0.0, 1.0),
            provenance,
        });
    }
    events.sort_by(|a, b| {
        a.frame
            .cmp(&b.frame)
            .then_with(|| a.kind.rank().cmp(&b.kind.rank()))
            .then_with(|| {
                let aa = a.related_anchor.unwrap_or([0.0, 0.0]);
                let ba = b.related_anchor.unwrap_or([0.0, 0.0]);
                aa[0].total_cmp(&ba[0]).then_with(|| aa[1].total_cmp(&ba[1]))
            })
    });
    ProcessTrack {
        samples: bounded_track_samples(obs),
        trajectory: track_trajectory(obs, agg),
        iou_confidence: agg.iou_mean.clamp(0.0, 1.0),
        events,
    }
}

fn finalize_mask_process(
    track: &ComponentTrack,
    agg: &TrackAggregate,
    track_id: usize,
    raw_events: &[RawTrackEvent],
    last_sequence_order: usize,
) -> FeatureDraft {
    let moving = agg.endpoint_disp > FEATURE_MOTION_THRESHOLD
        || (agg.path_len > FEATURE_MOTION_THRESHOLD * 2.0
            && agg.endpoint_disp > FEATURE_MOTION_THRESHOLD * 0.5);
    let (attachment, temporal, observer_attached, provenance) = if moving {
        (
            ObjectAttachment::Free,
            TemporalMode::Moving,
            false,
            observed_evidence_provenance(),
        )
    } else if agg.mean_center_track[1] >= 0.72 {
        (
            ObjectAttachment::CameraHeld,
            TemporalMode::ObserverAttached,
            true,
            ProvenanceRecord::new(
                Origin::Observed,
                crate::provenance::ProducerRelation::ObserverHeld,
                0,
            ),
        )
    } else {
        (
            ObjectAttachment::CameraViewport,
            TemporalMode::ObserverAttached,
            true,
            ProvenanceRecord::new(
                Origin::Observed,
                crate::provenance::ProducerRelation::ObserverViewport,
                0,
            ),
        )
    };
    let contrast_conf = (agg.residual_contrast / 0.35).clamp(0.0, 1.0);
    let support_conf = agg.total_pixels as f32 / (agg.total_pixels as f32 + 32.0);
    let iou_conf = 0.6 + 0.4 * agg.iou_mean.clamp(0.0, 1.0);
    let confidence =
        (agg.coverage.clamp(0.0, 1.0) * (0.45 + 0.55 * contrast_conf) * support_conf * iou_conf)
            .clamp(0.01, 1.0);
    let emission = measured_feature_emission(agg.mean_luma);
    let relief = (agg.residual_contrast + 0.5 * agg.spatial_form.contrast + 0.1).clamp(0.0, 1.0);
    let lifetime_s = Some([agg.first_frame as f32, agg.last_frame as f32]);
    let cadence_hz = track_cadence_hz(track);
    let silhouette = feature_silhouette_from_mask(
        agg.mean_mask,
        agg.mean_aspect,
        agg.mean_angle as f32,
        relief,
    );
    let object = ObjectDetail {
        anchor_world: None,
        orientation: Some(support_orientation_vec(agg.support, agg.mean_angle)),
        extent_world: None,
        depth: None,
        relief: Some(relief),
        attachment,
        temporal,
        lifetime_s,
        cadence_hz,
        observer_attached,
        silhouette: Some(silhouette),
    };
    let track = Some(build_process_track(
        track,
        agg,
        track_id,
        raw_events,
        last_sequence_order,
        confidence,
        provenance,
    ));
    let mut spatial_form = agg.spatial_form;
    spatial_form.roughness = spatial_form.roughness.clamp(0.05, 0.95);
    spatial_form.relief = spatial_form.relief.clamp(0.0, 1.0);
    FeatureDraft {
        region_index: agg.region,
        support: agg.support,
        colour_raw: agg.mean_raw,
        anchor: [
            agg.mean_anchor[0].clamp(-0.45, 0.45),
            agg.mean_anchor[1].clamp(0.05, 0.95),
        ],
        half_extent: [
            agg.mean_half_extent[0].clamp(0.004, 0.45),
            agg.mean_half_extent[1].clamp(0.004, 0.45),
        ],
        emission,
        weight: agg.weight.clamp(0.0, 1.0),
        pixel_count: agg.total_pixels.max(1),
        confidence,
        provenance,
        object,
        spatial_form,
        form: 0,
        track,
        lift_bbox: None,
    }
}

fn component_spatial_form(frame: &RoomFrame, pixels: &[(usize, usize)]) -> SpatialFormStats {
    if pixels.len() < 2 {
        return SpatialFormStats::default();
    }
    let (mut min_x, mut max_x, mut min_y, mut max_y) = (usize::MAX, 0usize, usize::MAX, 0usize);
    for &(x, y) in pixels {
        min_x = min_x.min(x);
        max_x = max_x.max(x);
        min_y = min_y.min(y);
        max_y = max_y.max(y);
    }
    let gw = max_x - min_x + 1;
    let gh = max_y - min_y + 1;
    let mut present = vec![false; gw * gh];
    let mut luma = vec![0.0f64; gw * gh];
    let mut sum = 0.0f64;
    let mut sum2 = 0.0f64;
    for &(x, y) in pixels {
        let idx = (y - min_y) * gw + (x - min_x);
        present[idx] = true;
        let l = pixel_luma(frame.at(x, y));
        luma[idx] = l;
        sum += l;
        sum2 += l * l;
    }
    let n = pixels.len() as f64;
    let mean = sum / n;
    let variance = (sum2 / n - mean * mean).max(0.0);
    let std = variance.sqrt();
    let (mut dx_sum, mut dx_n) = (0.0f64, 0.0f64);
    let (mut dy_sum, mut dy_n) = (0.0f64, 0.0f64);
    let (mut lap_sum, mut lap_n) = (0.0f64, 0.0f64);
    let (mut grad_sum, mut grad_n) = (0.0f64, 0.0f64);
    let mut scale_sum = [0.0f64; 4];
    let mut scale_n = [0.0f64; 4];
    const LAGS: [usize; 4] = [1, 2, 4, 8];
    for ly in 0..gh {
        for lx in 0..gw {
            let i = ly * gw + lx;
            if !present[i] {
                continue;
            }
            let l = luma[i];
            if lx + 1 < gw && present[i + 1] {
                dx_sum += (luma[i + 1] - l).abs();
                dx_n += 1.0;
            }
            if ly + 1 < gh && present[i + gw] {
                dy_sum += (luma[i + gw] - l).abs();
                dy_n += 1.0;
            }
            if lx > 0
                && lx + 1 < gw
                && ly > 0
                && ly + 1 < gh
                && present[i - 1]
                && present[i + 1]
                && present[i - gw]
                && present[i + gw]
            {
                let lap = (luma[i - 1] + luma[i + 1] + luma[i - gw] + luma[i + gw] - 4.0 * l).abs();
                lap_sum += lap;
                lap_n += 1.0;
            }
            if lx + 1 < gw && ly + 1 < gh && present[i + 1] && present[i + gw] {
                grad_sum += (luma[i + 1] - l).abs() + (luma[i + gw] - l).abs();
                grad_n += 1.0;
            }
            for (band, lag) in LAGS.iter().copied().enumerate() {
                if lx + lag < gw && present[i + lag] {
                    scale_sum[band] += (luma[i + lag] - l).abs();
                    scale_n[band] += 1.0;
                }
                if ly + lag < gh && present[i + lag * gw] {
                    scale_sum[band] += (luma[i + lag * gw] - l).abs();
                    scale_n[band] += 1.0;
                }
            }
        }
    }
    let dx = if dx_n > 0.0 { dx_sum / dx_n } else { 0.0 };
    let dy = if dy_n > 0.0 { dy_sum / dy_n } else { 0.0 };
    let edge_density = (0.5 * (dx + dy) / 255.0).clamp(0.0, 1.0);
    let contrast = (std / 255.0).clamp(0.0, 1.0);
    let orientation_anisotropy = ((dx + 0.5) / (dy + 0.5)).ln().clamp(-4.0, 4.0);
    let lap_mean = if lap_n > 0.0 { lap_sum / lap_n } else { 0.0 };
    let grad_mean = if grad_n > 0.0 { grad_sum / grad_n } else { 0.0 };
    let rough_ratio = (lap_mean / (grad_mean + 1.0)).clamp(0.0, 4.0);
    let roughness = (0.22 + 0.22 * rough_ratio).clamp(0.05, 0.95);
    let mut scale_total = 0.0;
    let mut dominant = 0usize;
    let mut scale = [0.0f64; 4];
    for band in 0..4 {
        if scale_n[band] > 0.0 {
            scale[band] = scale_sum[band] / scale_n[band];
        }
        scale_total += scale[band];
        if scale[band] > scale[dominant] {
            dominant = band;
        }
    }
    let mut band_energy = [0.0f32; 4];
    if scale_total > 1.0e-6 {
        for band in 0..4 {
            band_energy[band] = (scale[band] / scale_total).clamp(0.0, 1.0) as f32;
        }
    }
    let periodicity_scale = if scale_total > 1.0e-6 {
        [1usize, 2, 4, 8][dominant] as f32 / 320.0
    } else {
        0.0
    };
    let relief = (0.45 * edge_density + 0.55 * roughness).clamp(0.0, 1.0);
    SpatialFormStats {
        band_energy,
        orientation_anisotropy: orientation_anisotropy as f32,
        edge_density: edge_density as f32,
        contrast: contrast as f32,
        periodicity_scale,
        component_size_mean: 0.0,
        relief: relief as f32,
        roughness: roughness as f32,
    }
}

/// Extract localized residual connected components on one support band,
/// track them across the room's frames and return rank-bounded feature drafts.
fn extract_support_feature_drafts(
    cluster: &[usize],
    valid: &[ValidFrame],
    frames: &[RoomFrame],
    frame_masks: &[Option<Vec<bool>>],
    room_index: usize,
    support: u16,
    base_colour: [f32; 3],
    global_floor_colour: [f32; 3],
    global_ceil_colour: [f32; 3],
) -> Vec<FeatureDraft> {
    let mut per_frame: Vec<Vec<ComponentObs>> = Vec::new();
    let mut sequence = 0usize;
    for &slot in cluster {
        let item = &valid[slot];
        let frame = &frames[item.index];
        let mask = frame_masks.get(item.index).and_then(|mask| mask.as_deref());
        let w = item.x1 - item.x0;
        let h = item.y1 - item.y0;
        if w < 8 || h < 8 {
            sequence += 1;
            per_frame.push(Vec::new());
            continue;
        }
        let wall_y0 = item.y0 + (h * 30) / 100;
        let wall_y1 = (item.y0 + (h * 70) / 100).min(item.y1);
        let floor_y0 = (item.y0 + (h * 88) / 100).min(item.y1);
        let ceil_y1 = (item.y0 + (h * 10) / 100).max(item.y0 + 1).min(item.y1);
        let (by0, by1) = match support {
            2 => (item.y0, ceil_y1),
            1 => (wall_y0, wall_y1),
            _ => (floor_y0, item.y1),
        };
        if by1 <= by0 + 1 {
            sequence += 1;
            per_frame.push(Vec::new());
            continue;
        }
        let bh = by1 - by0;
        let mut residual = vec![false; w * bh];
        let mut luma_sum = 0.0f64;
        let mut luma_sq_sum = 0.0f64;
        let mut visible_count = 0u64;
        for y in by0..by1 {
            let ly = y - by0;
            for x in item.x0..item.x1 {
                if pixel_excluded(mask, frame.width, x, y) {
                    continue;
                }
                let rgb = frame.at(x, y);
                let luma = pixel_luma(rgb) / 255.0;
                luma_sum += luma;
                luma_sq_sum += luma * luma;
                visible_count += 1;
                let lifted = lift_rgb(rgb);
                let colour = [lifted[0] as f32, lifted[1] as f32, lifted[2] as f32];
                if support == 1
                    && (colour_close(colour, global_floor_colour)
                        || colour_close(colour, global_ceil_colour))
                {
                    continue;
                }
                let dist = (0..3)
                    .map(|c| (colour[c] - base_colour[c]).abs())
                    .fold(0.0f32, f32::max);
                if dist > FEATURE_RESIDUAL_DISTANCE
                    || (luma > FEATURE_BRIGHT_LUMA as f64 && dist > 20.0)
                {
                    residual[ly * w + (x - item.x0)] = true;
                }
            }
        }
        let band_luma = if visible_count > 0 {
            (luma_sum / visible_count as f64) as f32
        } else {
            0.0
        };
        let band_std = if visible_count > 1 {
            let mean = luma_sum / visible_count as f64;
            ((luma_sq_sum / visible_count as f64) - mean * mean)
                .max(0.0)
                .sqrt() as f32
        } else {
            0.0
        };
        let visible_world_pixels = w * h;
        let mut seen = vec![false; w * bh];
        let mut comps: Vec<ComponentObs> = Vec::new();
        for start in 0..w * bh {
            if seen[start] || !residual[start] {
                continue;
            }
            let mut stack = vec![start];
            seen[start] = true;
            let mut pixels: Vec<(usize, usize)> = Vec::new();
            while let Some(i) = stack.pop() {
                let lx = i % w;
                let ly = i / w;
                pixels.push((item.x0 + lx, by0 + ly));
                for dy in -1i32..=1 {
                    for dx in -1i32..=1 {
                        if dx == 0 && dy == 0 {
                            continue;
                        }
                        let nx = lx as i32 + dx;
                        let ny = ly as i32 + dy;
                        if nx < 0 || ny < 0 || nx >= w as i32 || ny >= bh as i32 {
                            continue;
                        }
                        let ni = ny as usize * w + nx as usize;
                        if !seen[ni] && residual[ni] {
                            seen[ni] = true;
                            stack.push(ni);
                        }
                    }
                }
            }
            let n = pixels.len();
            if n < FEATURE_COMPONENT_MIN_PIXELS {
                continue;
            }
            let area_share = n as f32 / visible_world_pixels as f32;
            if area_share < FEATURE_MIN_SHARE {
                continue;
            }
            let (mut min_x, mut max_x, mut min_y, mut max_y) =
                (usize::MAX, 0usize, usize::MAX, 0usize);
            let (mut sum_x, mut sum_y) = (0.0f64, 0.0f64);
            let mut sum_lifted = [0.0f64; 3];
            let mut sum_raw = [0.0f64; 3];
            let mut sum_luma = 0.0f64;
            for &(x, y) in &pixels {
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
                sum_x += x as f64 + 0.5;
                sum_y += y as f64 + 0.5;
                let rgb = frame.at(x, y);
                let lifted = lift_rgb(rgb);
                for c in 0..3 {
                    sum_lifted[c] += lifted[c] as f64;
                    sum_raw[c] += rgb[c] as f64;
                }
                sum_luma += pixel_luma(rgb) / 255.0;
            }
            let bbox_w = max_x - min_x + 1;
            let bbox_h = max_y - min_y + 1;
            let band_w = w;
            let band_h = bh;
            let cx = sum_x / n as f64;
            let cy = sum_y / n as f64;
            let (mut mu20, mut mu02, mut mu11) = (0.0f64, 0.0f64, 0.0f64);
            for &(x, y) in &pixels {
                let dx = x as f64 + 0.5 - cx;
                let dy = y as f64 + 0.5 - cy;
                mu20 += dx * dx;
                mu02 += dy * dy;
                mu11 += dx * dy;
            }
            mu20 /= n as f64;
            mu02 /= n as f64;
            mu11 /= n as f64;
            let orientation_angle = 0.5 * (2.0 * mu11).atan2(mu20 - mu02);
            let mean_lifted = [
                (sum_lifted[0] / n as f64) as f32,
                (sum_lifted[1] / n as f64) as f32,
                (sum_lifted[2] / n as f64) as f32,
            ];
            let mean_raw = [
                (sum_raw[0] / n as f64) as f32,
                (sum_raw[1] / n as f64) as f32,
                (sum_raw[2] / n as f64) as f32,
            ];
            let mean_luma = (sum_luma / n as f64) as f32;
            let silhouette_fill = (n as f32 / (bbox_w * bbox_h).max(1) as f32).clamp(0.0, 1.0);
            let silhouette_mask =
                component_silhouette_mask(&pixels, min_x, min_y, bbox_w, bbox_h);
            let silhouette_aspect =
                (bbox_w as f32 / bbox_h.max(1) as f32).clamp(0.25, 4.0);
            // Structured bright residual promotion: allow a bright component
            // (measured above its support band) to exceed the ordinary 8%
            // residual share when it is not a uniform full-band wash. Thin
            // full-span bright strips are windows/light strips and stay.
            let bright = mean_luma > 0.55 && mean_luma > band_luma + (0.5 * band_std).max(0.12);
            let band_covers_bbox = bbox_w >= (band_w * 9) / 10 && bbox_h >= (band_h * 9) / 10;
            let thin_span = (bbox_h >= (band_h * 85) / 100 && bbox_w <= (band_w * 8) / 100)
                || (bbox_w >= (band_w * 85) / 100 && bbox_h <= (band_h * 8) / 100);
            let structured_bright = bright
                && !(bbox_w >= (band_w * 92) / 100
                    && bbox_h >= (band_h * 92) / 100
                    && silhouette_fill > 0.80);
            let max_share = if structured_bright {
                FEATURE_STRUCTURED_MAX_SHARE
            } else {
                FEATURE_MAX_SHARE
            };
            if area_share > max_share {
                continue;
            }
            if band_covers_bbox && !(bright && silhouette_fill < 0.80) {
                continue;
            }
            if thin_span && !(bright && n >= FEATURE_COMPONENT_MIN_PIXELS * 2) {
                continue;
            }
            let colour_dev = (0..3)
                .map(|c| (mean_lifted[c] - base_colour[c]).abs() / 255.0)
                .fold(0.0f32, f32::max);
            let residual_contrast = (mean_luma - band_luma).abs().max(colour_dev);
            let spatial_form = component_spatial_form(frame, &pixels);
            let door_like = support == 1
                && bbox_h >= (band_h * 55) / 100
                && bbox_h * 10 >= bbox_w * 12;
            let center_window = [
                ((cx - item.x0 as f64) / w as f64) as f32,
                ((cy - item.y0 as f64) / h as f64) as f32,
            ];
            let half_window = [
                (bbox_w as f32 * 0.5 / w as f32).clamp(0.0, 0.5),
                (bbox_h as f32 * 0.5 / h as f32).clamp(0.0, 0.5),
            ];
            let bbox_norm = [
                (min_x - item.x0) as f32 / w as f32,
                (min_y - item.y0) as f32 / h as f32,
                (max_x + 1 - item.x0) as f32 / w as f32,
                (max_y + 1 - item.y0) as f32 / h as f32,
            ];
            let u = (cx - item.x0 as f64) / w as f64 - 0.5;
            let v = match support {
                0 => (cy - floor_y0 as f64) / (item.y1 - floor_y0).max(1) as f64,
                2 => (cy - item.y0 as f64) / (ceil_y1 - item.y0).max(1) as f64,
                _ => (cy - item.y0 as f64) / h as f64,
            };
            let anchor = [(u as f32).clamp(-0.45, 0.45), (v as f32).clamp(0.05, 0.95)];
            let half_extent = [
                (bbox_w as f32 * 0.5 / w as f32).clamp(0.004, 0.45),
                (bbox_h as f32 * 0.5 / h as f32).clamp(0.004, 0.45),
            ];
            comps.push(ComponentObs {
                region: room_index,
                frame_index: item.index,
                frame_order: sequence,
                support,
                bbox_norm,
                center_norm: center_window,
                center_window,
                half_window,
                anchor,
                half_extent,
                orientation_angle,
                centroid_px: (cx, cy),
                area_px: n,
                area_share,
                mean_lifted,
                mean_raw,
                mean_luma,
                residual_contrast,
                spatial_form,
                silhouette_fill,
                door_like,
                mask: silhouette_mask,
                aspect: silhouette_aspect,
            });
        }
        comps.sort_by(|a, b| {
            let sa = a.area_share * (0.5 + a.residual_contrast);
            let sb = b.area_share * (0.5 + b.residual_contrast);
            sb.total_cmp(&sa)
                .then_with(|| a.center_norm[0].total_cmp(&b.center_norm[0]))
                .then_with(|| a.center_norm[1].total_cmp(&b.center_norm[1]))
        });
        comps.truncate(FEATURE_TRACK_CANDIDATES_PER_FRAME);
        per_frame.push(comps);
        sequence += 1;
    }
    let (tracks, _events) = track_components(per_frame, FEATURE_TRACK_MAX_GAP);
    let mut drafts: Vec<FeatureDraft> = tracks
        .iter()
        .map(|track| {
            let agg = aggregate_track(track, cluster.len());
            (track, agg)
        })
        .filter(|(_, agg)| agg.obs_len >= 1)
        .map(|(track, agg)| finalize_world_track(track, &agg))
        .collect();

    drafts.sort_by(|a, b| {
        let sa = a.weight * (0.5 + a.confidence);
        let sb = b.weight * (0.5 + b.confidence);
        sb.total_cmp(&sa).then_with(|| {
            a.anchor[0]
                .total_cmp(&b.anchor[0])
                .then_with(|| a.anchor[1].total_cmp(&b.anchor[1]))
        })
    });
    drafts.truncate(FEATURE_MAX_PER_SUPPORT);
    drafts
}

/// Promote observer/actor exclusion masks into tracked processes. Mask pixels
/// never enter the world-surface residual extractor; each track is emitted on
/// the one record with explicit attachment/temporal/provenance.
fn extract_mask_process_drafts(
    valid: &[ValidFrame],
    frames: &[RoomFrame],
    frame_masks: &[Option<Vec<bool>>],
    slot_room: &[usize],
) -> Vec<FeatureDraft> {
    let mut per_frame: Vec<Vec<ComponentObs>> = Vec::new();
    let mut order = 0usize;
    for (slot, item) in valid.iter().enumerate() {
        let Some(mask) = frame_masks.get(item.index).and_then(|mask| mask.as_deref()) else {
            continue;
        };
        let frame = &frames[item.index];
        let width = frame.width;
        let height = frame.height;
        if width < 8 || height < 8 || mask.len() != width * height {
            continue;
        }
        let Some((x0, x1, y0, y1)) = world_bounds(frame) else {
            continue;
        };
        let region = slot_room.get(slot).copied().unwrap_or(usize::MAX);
        if region == usize::MAX {
            continue;
        }
        let w = x1 - x0;
        let h = y1 - y0;
        let wall_y0 = y0 + (h * 30) / 100;
        let wall_y1 = (y0 + (h * 70) / 100).min(y1);
        let floor_y0 = (y0 + (h * 88) / 100).min(y1);
        let ceil_y1 = (y0 + (h * 10) / 100).max(y0 + 1).min(y1);
        let mut seen = vec![false; width * height];
        let mut comps: Vec<ComponentObs> = Vec::new();
        for start in 0..width * height {
            if seen[start] || !mask[start] {
                continue;
            }
            let mut stack = vec![start];
            seen[start] = true;
            let mut pixels: Vec<(usize, usize)> = Vec::new();
            while let Some(i) = stack.pop() {
                let x = i % width;
                let y = i / width;
                pixels.push((x, y));
                for dy in -1i32..=1 {
                    for dx in -1i32..=1 {
                        if dx == 0 && dy == 0 {
                            continue;
                        }
                        let nx = x as i32 + dx;
                        let ny = y as i32 + dy;
                        if nx < 0 || ny < 0 || nx >= width as i32 || ny >= height as i32 {
                            continue;
                        }
                        let ni = ny as usize * width + nx as usize;
                        if !seen[ni] && mask[ni] {
                            seen[ni] = true;
                            stack.push(ni);
                        }
                    }
                }
            }
            let n = pixels.len();
            if n < MASK_COMPONENT_MIN_PIXELS {
                continue;
            }
            let area_share = n as f32 / (width * height) as f32;
            if area_share > 0.8 {
                continue;
            }
            let (mut min_x, mut max_x, mut min_y, mut max_y) =
                (usize::MAX, 0usize, usize::MAX, 0usize);
            let (mut sum_x, mut sum_y) = (0.0f64, 0.0f64);
            let mut sum_lifted = [0.0f64; 3];
            let mut sum_raw = [0.0f64; 3];
            let mut sum_luma = 0.0f64;
            for &(x, y) in &pixels {
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
                sum_x += x as f64 + 0.5;
                sum_y += y as f64 + 0.5;
                let rgb = frame.at(x, y);
                let lifted = lift_rgb(rgb);
                for c in 0..3 {
                    sum_lifted[c] += lifted[c] as f64;
                    sum_raw[c] += rgb[c] as f64;
                }
                sum_luma += pixel_luma(rgb) / 255.0;
            }
            let cx = sum_x / n as f64;
            let cy = sum_y / n as f64;
            let (mut mu20, mut mu02, mut mu11) = (0.0f64, 0.0f64, 0.0f64);
            for &(x, y) in &pixels {
                let dx = x as f64 + 0.5 - cx;
                let dy = y as f64 + 0.5 - cy;
                mu20 += dx * dx;
                mu02 += dy * dy;
                mu11 += dx * dy;
            }
            mu20 /= n as f64;
            mu02 /= n as f64;
            mu11 /= n as f64;
            let orientation_angle = 0.5 * (2.0 * mu11).atan2(mu20 - mu02);
            let mean_lifted = [
                (sum_lifted[0] / n as f64) as f32,
                (sum_lifted[1] / n as f64) as f32,
                (sum_lifted[2] / n as f64) as f32,
            ];
            let mean_raw = [
                (sum_raw[0] / n as f64) as f32,
                (sum_raw[1] / n as f64) as f32,
                (sum_raw[2] / n as f64) as f32,
            ];
            let mean_luma = (sum_luma / n as f64) as f32;
            let support = if cy < y0 as f64 || cy < ceil_y1 as f64 {
                2
            } else if cy >= y1 as f64 || cy >= floor_y0 as f64 {
                0
            } else if cy >= wall_y0 as f64 && cy < wall_y1 as f64 {
                1
            } else {
                1
            };
            let u = (cx - x0 as f64) / w as f64 - 0.5;
            let v = match support {
                0 => (cy - floor_y0 as f64) / (y1 - floor_y0).max(1) as f64,
                2 => (cy - y0 as f64) / (ceil_y1 - y0).max(1) as f64,
                _ => (cy - y0 as f64) / h as f64,
            };
            let anchor = [(u as f32).clamp(-0.45, 0.45), (v as f32).clamp(0.05, 0.95)];
            let bbox_w = max_x - min_x + 1;
            let bbox_h = max_y - min_y + 1;
            let silhouette_mask =
                component_silhouette_mask(&pixels, min_x, min_y, bbox_w, bbox_h);
            let silhouette_aspect =
                (bbox_w as f32 / bbox_h.max(1) as f32).clamp(0.25, 4.0);
            let half_extent = [
                (bbox_w as f32 * 0.5 / w as f32).clamp(0.004, 0.45),
                (bbox_h as f32 * 0.5 / h as f32).clamp(0.004, 0.45),
            ];
            let spatial_form = component_spatial_form(frame, &pixels);
            let residual_contrast =
                (spatial_form.contrast + 0.25 * spatial_form.edge_density).clamp(0.0, 1.0);
            comps.push(ComponentObs {
                region,
                frame_index: item.index,
                frame_order: order,
                support,
                bbox_norm: [
                    min_x as f32 / width as f32,
                    min_y as f32 / height as f32,
                    (max_x + 1) as f32 / width as f32,
                    (max_y + 1) as f32 / height as f32,
                ],
                center_norm: [cx as f32 / width as f32, cy as f32 / height as f32],
                center_window: [
                    ((cx - x0 as f64) / w as f64) as f32,
                    ((cy - y0 as f64) / h as f64) as f32,
                ],
                half_window: [
                    bbox_w as f32 * 0.5 / w as f32,
                    bbox_h as f32 * 0.5 / h as f32,
                ],
                anchor,
                half_extent,
                orientation_angle,
                centroid_px: (cx, cy),
                area_px: n,
                area_share,
                mean_lifted,
                mean_raw,
                mean_luma,
                residual_contrast,
                spatial_form,
                silhouette_fill: (n as f32 / (bbox_w * bbox_h).max(1) as f32).clamp(0.0, 1.0),
                door_like: false,
                mask: silhouette_mask,
                aspect: silhouette_aspect,
            });
        }
        comps.sort_by(|a, b| {
            let sa = a.area_share * (0.5 + a.residual_contrast);
            let sb = b.area_share * (0.5 + b.residual_contrast);
            sb.total_cmp(&sa)
                .then_with(|| a.center_norm[0].total_cmp(&b.center_norm[0]))
                .then_with(|| a.center_norm[1].total_cmp(&b.center_norm[1]))
        });
        comps.truncate(MASK_TRACK_CANDIDATES_PER_FRAME);
        per_frame.push(comps);
        order += 1;
    }
    if per_frame.is_empty() {
        return Vec::new();
    }
    let mask_frame_count = per_frame.len();
    let last_sequence_order = mask_frame_count.saturating_sub(1);
    let (tracks, events) = track_components(per_frame, FEATURE_TRACK_MAX_GAP);
    let mut drafts: Vec<FeatureDraft> = tracks
        .iter()
        .enumerate()
        .map(|(track_id, track)| {
            let agg = aggregate_track(track, mask_frame_count);
            (track_id, track, agg)
        })
        .filter(|(_, _, agg)| agg.obs_len >= 1)
        .map(|(track_id, track, agg)| {
            finalize_mask_process(track, &agg, track_id, &events, last_sequence_order)
        })
        .collect();
    drafts.sort_by(|a, b| {
        let sa = a.weight * (0.5 + a.confidence);
        let sb = b.weight * (0.5 + b.confidence);
        sb.total_cmp(&sa)
            .then_with(|| a.anchor[0].total_cmp(&b.anchor[0]))
            .then_with(|| a.anchor[1].total_cmp(&b.anchor[1]))
    });
    let mut counts: std::collections::BTreeMap<(usize, u16), usize> =
        std::collections::BTreeMap::new();
    let mut kept = Vec::new();
    for draft in drafts {
        if kept.len() >= MASK_MAX_TRACKS {
            break;
        }
        let entry = counts
            .entry((draft.region_index, draft.support))
            .or_insert(0);
        if *entry >= FEATURE_MAX_PER_SUPPORT {
            continue;
        }
        *entry += 1;
        kept.push(draft);
    }
    kept
}

fn feature_anchor_screen(draft: &FeatureDraft) -> (f32, f32) {
    let x = draft.anchor[0] + 0.5;
    let y = match draft.support {
        0 => 0.88 + draft.anchor[1] * 0.12,
        2 => draft.anchor[1] * 0.10,
        _ => draft.anchor[1],
    };
    (x, y)
}

/// Deterministic same-support anchor dedup: tracks whose screen anchors fall
/// within `FEATURE_ANCHOR_DEDUP_RADIUS` describe one component; keep the
/// strongest by support-weighted confidence and preserve original order.
fn dedup_feature_drafts(drafts: Vec<FeatureDraft>) -> Vec<FeatureDraft> {
    let mut order: Vec<usize> = (0..drafts.len()).collect();
    order.sort_by(|&a, &b| {
        let sa = drafts[a].weight * (0.5 + drafts[a].confidence);
        let sb = drafts[b].weight * (0.5 + drafts[b].confidence);
        sb.total_cmp(&sa).then_with(|| a.cmp(&b))
    });
    let mut kept: Vec<usize> = Vec::with_capacity(drafts.len());
    let mut kept_anchors: Vec<(usize, u16, bool, f32, f32)> = Vec::new();
    let mut accepted = vec![false; drafts.len()];
    for index in order {
        let draft = &drafts[index];
        let (x, y) = feature_anchor_screen(draft);
        let observer = draft.object.observer_attached;
        let duplicate = kept_anchors.iter().any(|&(region, support, obs, kx, ky)| {
            region == draft.region_index
                && support == draft.support
                && obs == observer
                && (x - kx).hypot(y - ky) <= FEATURE_ANCHOR_DEDUP_RADIUS
        });
        if duplicate {
            continue;
        }
        accepted[index] = true;
        kept.push(index);
        kept_anchors.push((draft.region_index, draft.support, observer, x, y));
    }
    let mut output: Vec<FeatureDraft> = Vec::with_capacity(kept.len());
    for (index, draft) in drafts.into_iter().enumerate() {
        if accepted[index] {
            output.push(draft);
        }
    }
    output
}

struct ObservedRoomDraft {
    support_count: u32,
    confidence: f32,
    light: [f32; 2],
    openness: f32,
    ceiling_openness: f32,
    portal_width: f32,
    portal: Option<PortalGeometry>,
}

/// One observer-frame pose (world-to-camera rotation, pinhole intrinsics).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ObserverViewPose {
    pub center: [f32; 3],
    pub world_to_camera: [[f32; 3]; 3],
    pub fx: f32,
    pub fy: f32,
    pub cx: f32,
    pub cy: f32,
}

/// Build an observer view pose from an evidence world-to-camera rotation.
/// Evidence quaternions keep camera +y up while image pixels grow downward;
/// flipping the camera y row puts both in the same y-down convention so depth
/// rays `(xc, yc, 1)` lift into the scene frame instead of mirroring vertically.
pub fn observer_view_pose(
    center: [f32; 3],
    mut world_to_camera: [[f32; 3]; 3],
    fx: f32,
    fy: f32,
    cx: f32,
    cy: f32,
) -> ObserverViewPose {
    for value in &mut world_to_camera[1] {
        *value = -*value;
    }
    ObserverViewPose {
        center,
        world_to_camera,
        fx,
        fy,
        cx,
        cy,
    }
}

/// One observed observer/evidence view that can lift world-space support.
/// Frames without pose/depth remain planar-labelled; masked pixels are
/// excluded exactly like scan-frame masks.
#[derive(Clone, Debug)]
pub struct ObserverView {
    pub frame: RoomFrame,
    pub mask: Option<Vec<bool>>,
    pub pose: Option<ObserverViewPose>,
    pub depth: Option<Vec<f32>>,
}

#[allow(clippy::too_many_arguments)]
fn intern_observed_material(
    set: &mut ObservedRoomSet,
    mut material: SeedMaterial,
    spatial: SpatialFormStats,
    radiance: Option<MeasuredRadiance>,
    holdout: Option<SpatialFormStats>,
    emission: f32,
    coverage: f32,
    support: u32,
    material_support: &mut Vec<u32>,
    material_spatial: &mut Vec<SpatialFormStats>,
    material_radiance: &mut Vec<Option<MeasuredRadiance>>,
    material_holdout: &mut Vec<Option<SpatialFormStats>>,
    material_emission: &mut Vec<f32>,
    material_coverage: &mut Vec<f32>,
    material_order: &mut Vec<AppearanceOrder>,
    order: AppearanceOrder,
) -> u16 {
    material.roughness = spatial.roughness;
    // Never merge an emissive feature/material onto a non-emissive surface.
    // Distinct supports with the same normalized albedo (e.g. a bright ceiling
    // grid and a mid-grey wall both normalized to reflectance 0.42) keep
    // separate p-sets when their measured spatial forms differ.
    let spatial_form_close = |lhs: &SpatialFormStats, rhs: &SpatialFormStats| -> bool {
        let band_diff: f32 = (0..4)
            .map(|i| (lhs.band_energy[i] - rhs.band_energy[i]).abs())
            .sum();
        band_diff <= 0.25
            && (lhs.edge_density - rhs.edge_density).abs() <= 0.08
            && (lhs.contrast - rhs.contrast).abs() <= 0.12
            && (lhs.orientation_anisotropy - rhs.orientation_anisotropy).abs() <= 0.80
    };
    let radiance_close = |lhs: Option<MeasuredRadiance>, rhs: Option<MeasuredRadiance>| -> bool {
        match (lhs, rhs) {
            (Some(a), Some(b)) => {
                (a.luma_mean - b.luma_mean).abs() <= RADIANCE_LUMA_MERGE_TOLERANCE
                    && (a.luma_std - b.luma_std).abs() <= RADIANCE_STD_MERGE_TOLERANCE
            }
            _ => true,
        }
    };
    let near_budget = set.materials.len() >= MAX_SEED_MATERIALS.saturating_sub(4);
    let existing = set.materials.iter().enumerate().position(|(idx, candidate)| {
        candidate.form == material.form
            && (0..3).all(|c| (candidate.albedo[c] - material.albedo[c]).abs() <= 0.04)
            && (candidate.roughness - material.roughness).abs() <= 0.04
            && (emission > 0.0) == (material_emission[idx] > 0.0)
            && (near_budget
                || (spatial_form_close(&material_spatial[idx], &spatial)
                    && radiance_close(material_radiance[idx], radiance)))
    });
    if let Some(index) = existing {
        let i = index as u16;
        material_support[index] = material_support[index].saturating_add(support);
        material_coverage[index] = (material_coverage[index] + coverage).clamp(0.0, 1.0);
        material_emission[index] = material_emission[index].max(emission);
        if material_holdout[index].is_none() {
            material_holdout[index] = holdout;
        }
        if material_radiance[index].is_none() {
            material_radiance[index] = radiance;
        }
        if material_order[index].is_identity() && !order.is_identity() {
            material_order[index] = order;
        }
        return i;
    }
    let index = set.materials.len() as u16;
    set.materials.push(material);
    material_support.push(support);
    material_spatial.push(spatial);
    material_radiance.push(radiance);
    material_holdout.push(holdout);
    material_emission.push(emission);
    material_coverage.push(coverage.clamp(0.0, 1.0));
    material_order.push(order);
    index
}

fn support_band_range(item: &ValidFrame, band: [f32; 2]) -> (usize, usize) {
    let h = item.y1.saturating_sub(item.y0);
    let y0 = item.y0 + (h as f32 * band[0]).round() as usize;
    let y1 = item.y0 + (h as f32 * band[1]).round() as usize;
    (y0.min(item.y1), y1.clamp(item.y0 + 1, item.y1))
}

fn sorted_median(values: &mut [f32], fallback: f32) -> f32 {
    if values.is_empty() {
        return fallback;
    }
    values.sort_by(|a, b| a.total_cmp(b));
    values[values.len() / 2]
}

fn sorted_percentile(values: &mut [f32], fraction: f32, fallback: f32) -> f32 {
    if values.is_empty() {
        return fallback;
    }
    values.sort_by(|a, b| a.total_cmp(b));
    let index = ((values.len().saturating_sub(1)) as f32 * fraction.clamp(0.0, 1.0))
        .round() as usize;
    values[index.min(values.len() - 1)]
}

const ORDER_DARK_QUANTILE: f32 = 0.18;
const ORDER_MORTAR_MIN_SEPARATION: f32 = 0.10;

/// Floor bands in first-person captures carry the observer-attached viewmodel
/// in the bottom centre. Mask that region for floor motif sampling (the left
/// and right floor quadrants still provide the measured support); no role or
/// game branch.
fn floor_order_sample_x(width: usize, x: usize) -> bool {
    let rel = x as f32 / width.max(1) as f32;
    !(0.36..=0.64).contains(&rel)
}

/// Measure the spatial order of a repeating surface motif: cell aspect, joint
/// width from measured dark gaps, block-width and course-height variation,
/// block-to-block tone variation and within-block texture contrast. Dark
/// pixels below the lowest quantile are treated as joints only when their
/// brightness separates from the face population; flat/unimodal surfaces
/// return zero structure so they stay measured flat. Returns
/// `(structure [aspect, stagger, joint, width_var], texture [tone, contrast, row_var, 0])`.
#[allow(clippy::too_many_arguments)]
fn measure_order_structure(
    cluster: &[usize],
    valid: &[ValidFrame],
    frames: &[RoomFrame],
    frame_masks: &[Option<Vec<bool>>],
    band: u8,
    target: [f32; 3],
    tolerance: f32,
    config: &AppearanceConfig,
) -> ([f32; 4], [f32; 4]) {
    let mut aspects: Vec<f32> = Vec::new();
    let mut width_vars: Vec<f32> = Vec::new();
    let mut row_vars: Vec<f32> = Vec::new();
    let mut tone_vars: Vec<f32> = Vec::new();
    let mut texture_vars: Vec<f32> = Vec::new();
    let mut edge_vars: Vec<f32> = Vec::new();
    let mut mortar_halves: Vec<f32> = Vec::new();
    for &slot in cluster {
        let item = &valid[slot];
        let frame = &frames[item.index];
        let mask = frame_masks.get(item.index).and_then(|mask| mask.as_deref());
        let (y0, y1) = support_band_range(
            item,
            match band {
                0 => config.floor_band,
                2 => config.ceiling_band,
                _ => config.wall_band,
            },
        );
        let (x0, x1) = (item.x0, item.x1);
        if x1 <= x0 + 3 || y1 <= y0 + 3 {
            continue;
        }
        let w = x1 - x0;
        let h = y1 - y0;
        let mut selected = vec![false; w * h];
        let mut value = vec![0.0f32; w * h];
        let mut values = Vec::new();
        for y in y0..y1 {
            for x in x0..x1 {
                if pixel_excluded(mask, frame.width, x, y)
                    || (band == 0 && !floor_order_sample_x(frame.width, x))
                {
                    continue;
                }
                let rgb = frame.at(x, y);
                if !order_colour_close(rgb, target, tolerance) {
                    continue;
                }
                let v = rgb[0].max(rgb[1]).max(rgb[2]) as f32 / 255.0;
                let i = (y - y0) * w + (x - x0);
                selected[i] = true;
                value[i] = v;
                values.push(v);
            }
        }
        if values.len() < (w * h / 32).max(48) {
            continue;
        }
        values.sort_by(|a, b| a.total_cmp(b));
        let dark_index = ((values.len() - 1) as f32 * ORDER_DARK_QUANTILE).round() as usize;
        let dark_threshold = values[dark_index.min(values.len() - 1)];
        let dark_mean = values[..=dark_index].iter().sum::<f32>() / (dark_index + 1) as f32;
        let face_slice = &values[(dark_index + 1).min(values.len() - 1)..];
        let face_mean = face_slice.iter().sum::<f32>() / face_slice.len().max(1) as f32;
        if face_mean - dark_mean < ORDER_MORTAR_MIN_SEPARATION {
            continue;
        }
        let mut block = vec![false; w * h];
        for i in 0..block.len() {
            block[i] = selected[i] && value[i] > dark_threshold;
        }
        let mut h_runs: Vec<(usize, f32)> = Vec::new();
        let mut h_gaps: Vec<f32> = Vec::new();
        for row in 0..h {
            let mut run_start = None;
            let mut sum = 0.0f32;
            let mut last_end: Option<usize> = None;
            for col in 0..=w {
                let on = col < w && block[row * w + col];
                if on {
                    if run_start.is_none() {
                        run_start = Some(col);
                        sum = 0.0;
                        if let Some(end) = last_end {
                            let gap = col - end;
                            if gap >= 1 {
                                h_gaps.push(gap as f32);
                            }
                        }
                    }
                    sum += value[row * w + col];
                } else if let Some(start) = run_start.take() {
                    let len = col - start;
                    if len >= 2 {
                        h_runs.push((len, sum / len as f32));
                        last_end = Some(col);
                    }
                }
            }
        }
        let mut v_runs: Vec<usize> = Vec::new();
        let mut v_gaps: Vec<f32> = Vec::new();
        for col in 0..w {
            let mut run_start = None;
            let mut last_end: Option<usize> = None;
            for row in 0..=h {
                let on = row < h && block[row * w + col];
                if on {
                    if run_start.is_none() {
                        run_start = Some(row);
                        if let Some(end) = last_end {
                            let gap = row - end;
                            if gap >= 1 {
                                v_gaps.push(gap as f32);
                            }
                        }
                    }
                } else if let Some(start) = run_start.take() {
                    let len = row - start;
                    if len >= 2 {
                        v_runs.push(len);
                        last_end = Some(row);
                    }
                }
            }
        }
        if h_runs.len() < 6 || v_runs.len() < 6 {
            continue;
        }
        let mut hl: Vec<f32> = h_runs.iter().map(|(len, _)| *len as f32).collect();
        let mut vl: Vec<f32> = v_runs.iter().map(|len| *len as f32).collect();
        let med_h = sorted_median(&mut hl, 4.0).max(1.0);
        let med_v = sorted_median(&mut vl, 4.0).max(1.0);
        aspects.push((med_h / med_v).clamp(0.5, 4.0));
        let q25h = sorted_percentile(&mut hl, 0.25, med_h);
        let q75h = sorted_percentile(&mut hl, 0.75, med_h);
        let q25v = sorted_percentile(&mut vl, 0.25, med_v);
        let q75v = sorted_percentile(&mut vl, 0.75, med_v);
        width_vars.push(((q75h - q25h) / (2.0 * med_h)).clamp(0.0, 0.60));
        row_vars.push(((q75v - q25v) / (2.0 * med_v)).clamp(0.0, 0.50));
        let med_gap_h = sorted_median(&mut h_gaps, 1.0).max(0.5);
        let med_gap_v = sorted_median(&mut v_gaps, 1.0).max(0.5);
        let q25g_h = sorted_percentile(&mut h_gaps, 0.25, med_gap_h);
        let q75g_h = sorted_percentile(&mut h_gaps, 0.75, med_gap_h);
        let q25g_v = sorted_percentile(&mut v_gaps, 0.25, med_gap_v);
        let q75g_v = sorted_percentile(&mut v_gaps, 0.75, med_gap_v);
        let gap_variation = 0.5
            * ((q75g_h - q25g_h) / med_gap_h + (q75g_v - q25g_v) / med_gap_v);
        edge_vars.push((gap_variation / 2.2).clamp(0.0, 1.0));
        let joint_h = med_gap_h / (2.0 * (med_h + med_gap_h));
        let joint_v = med_gap_v / (2.0 * (med_v + med_gap_v));
        mortar_halves.push((0.5 * (joint_h + joint_v)).clamp(0.02, 0.18));
        let run_count = h_runs.len() as f32;
        let mean_block = h_runs.iter().map(|(_, mean)| *mean).sum::<f32>() / run_count;
        if mean_block > 1.0e-4 {
            let between = h_runs
                .iter()
                .map(|(_, mean)| (*mean - mean_block).powi(2))
                .sum::<f32>()
                / run_count;
            tone_vars.push((between.sqrt() / mean_block).clamp(0.0, 0.8));
            let mut total_sum = 0.0f32;
            let mut total_sq = 0.0f32;
            let mut total_n = 0u32;
            for i in 0..block.len() {
                if block[i] {
                    total_sum += value[i];
                    total_sq += value[i] * value[i];
                    total_n += 1;
                }
            }
            if total_n > 0 {
                let total_mean = total_sum / total_n as f32;
                let total_var = (total_sq / total_n as f32 - total_mean * total_mean).max(0.0);
                let within_var = (total_var - between).max(0.0);
                let cv = within_var.sqrt() / mean_block.max(1.0e-4);
                texture_vars.push((cv / 0.35).clamp(0.0, 1.0));
            }
        }
    }
    // A motif must be supported across enough frames of the region cluster;
    // one or two contaminated/oblique frames cannot turn a flat floor or
    // ceiling into a patterned surface.
    let min_frames = (cluster.len() / 3).max(2);
    if aspects.len() < min_frames || mortar_halves.is_empty() {
        return ([0.0; 4], [0.0; 4]);
    }
    let aspect = sorted_percentile(&mut aspects, 0.85, 1.0).clamp(0.75, 3.0);
    // Bonded rectangular motifs use a half-cell running stagger up to panel
    // aspect; shallower/narrower motifs keep stack-bond alignment.
    let stagger = if aspect <= 2.2 { 0.5 } else { 0.0 };
    let mortar_half = sorted_median(&mut mortar_halves, 0.09).clamp(0.03, 0.16);
    let width_var = sorted_median(&mut width_vars, 0.12).clamp(0.08, 0.50);
    let row_var = sorted_median(&mut row_vars, 0.08).clamp(0.05, 0.32);
    let tone = sorted_median(&mut tone_vars, 0.15).clamp(0.05, 0.45);
    let tex = sorted_median(&mut texture_vars, 0.15).clamp(0.05, 0.85);
    let organic = sorted_median(&mut edge_vars, 0.20).clamp(0.0, 1.0);
    (
        [aspect, stagger, mortar_half, width_var],
        [tone, tex, row_var, organic],
    )
}

/// Measure an appearance order for one support band from pixels close to the
/// selected material's raw colour. Dark pixels below the lowest brightness
/// quantile are separated as measured mortar when their mean brightness is
/// clearly below the face population; only face pixels form the 3-cluster
/// palette, so mortar never leaks into block faces (and neutral highlights do
/// not pollute saturated blue walls). No source pixels or thumbnail are stored.
#[allow(clippy::too_many_arguments)]
fn measure_cluster_order(
    cluster: &[usize],
    valid: &[ValidFrame],
    frames: &[RoomFrame],
    frame_masks: &[Option<Vec<bool>>],
    band: u8,
    target: [f32; 3],
    tolerance: f32,
    config: &AppearanceConfig,
) -> AppearanceOrder {
    let mut stat = BandStat::default();
    for &slot in cluster {
        let item = &valid[slot];
        let frame = &frames[item.index];
        let mask = frame_masks.get(item.index).and_then(|mask| mask.as_deref());
        let (y0, y1) = support_band_range(
            item,
            match band {
                0 => config.floor_band,
                2 => config.ceiling_band,
                _ => config.wall_band,
            },
        );
        stat.add_rect_order(
            frame,
            item.x0,
            item.x1,
            y0,
            y1,
            mask,
            target,
            tolerance,
            band == 0,
        );
    }
    if stat.pixels == 0 {
        return AppearanceOrder::default();
    }
    let n = stat.pixels as f64;
    let overall = 0.2126 * stat.rgb_sum[0] / n
        + 0.7152 * stat.rgb_sum[1] / n
        + 0.0722 * stat.rgb_sum[2] / n;
    let cell_luma: [f64; 16] = std::array::from_fn(|cell| {
        let weight = stat.field_weight[cell];
        if weight > 0.0 {
            let r = stat.field_rgb[cell][0] / weight;
            let g = stat.field_rgb[cell][1] / weight;
            let b = stat.field_rgb[cell][2] / weight;
            0.2126 * r + 0.7152 * g + 0.0722 * b
        } else {
            overall
        }
    });
    let mut face_hist_count = [0.0f64; 64];
    let mut face_hist_rgb = [[0.0f64; 3]; 64];
    let mut face_pixels = 0.0f64;
    let mut mortar_sum = [0.0f64; 3];
    let mut mortar_pixels = 0.0f64;
    for &slot in cluster {
        let item = &valid[slot];
        let frame = &frames[item.index];
        let mask = frame_masks.get(item.index).and_then(|mask| mask.as_deref());
        let (y0, y1) = support_band_range(
            item,
            match band {
                0 => config.floor_band,
                2 => config.ceiling_band,
                _ => config.wall_band,
            },
        );
        let w = item.x1.saturating_sub(item.x0);
        let h = y1.saturating_sub(y0);
        if w < 4 || h < 2 {
            continue;
        }
        let mut selected = vec![false; w * h];
        let mut value = vec![0.0f32; w * h];
        let mut norm_rgb = vec![[0.0f64; 3]; w * h];
        let mut values: Vec<f32> = Vec::new();
        for y in y0..y1 {
            for x in item.x0..item.x1 {
                if pixel_excluded(mask, frame.width, x, y)
                    || (band == 0 && !floor_order_sample_x(frame.width, x))
                {
                    continue;
                }
                let rgb = frame.at(x, y);
                if !order_colour_close(rgb, target, tolerance) {
                    continue;
                }
                let cell_x = ((x - item.x0) * 4 / (item.x1 - item.x0).max(1)).min(3);
                let cell_y = ((y - item.y0) * 4 / (item.y1 - item.y0).max(1)).min(3);
                let cell = cell_y * 4 + cell_x;
                let gain = if cell_luma[cell] > 1.0 {
                    let lo = f64::from(config.order_normalize_gain[0]);
                    let hi = f64::from(config.order_normalize_gain[1]);
                    (overall / cell_luma[cell]).clamp(lo, hi)
                } else {
                    1.0
                };
                let i = (y - y0) * w + (x - item.x0);
                selected[i] = true;
                value[i] = rgb[0].max(rgb[1]).max(rgb[2]) as f32 / 255.0;
                norm_rgb[i] = [
                    (rgb[0] as f64 * gain).clamp(0.0, 255.0),
                    (rgb[1] as f64 * gain).clamp(0.0, 255.0),
                    (rgb[2] as f64 * gain).clamp(0.0, 255.0),
                ];
                values.push(value[i]);
            }
        }
        if values.len() < 32 {
            continue;
        }
        values.sort_by(|a, b| a.total_cmp(b));
        let dark_index = ((values.len() - 1) as f32 * ORDER_DARK_QUANTILE).round() as usize;
        let dark_threshold = values[dark_index.min(values.len() - 1)];
        let dark_mean = values[..=dark_index].iter().sum::<f32>() / (dark_index + 1) as f32;
        let face_slice = &values[(dark_index + 1).min(values.len() - 1)..];
        let face_mean = face_slice.iter().sum::<f32>() / face_slice.len().max(1) as f32;
        let use_mortar = face_mean - dark_mean >= ORDER_MORTAR_MIN_SEPARATION;
        // Palette clusters come from contiguous face runs (one measured brick
        // or block face), weighted by run area, so pixel-level grain stays in
        // the texture channel instead of becoming per-block checkerboard tone.
        for row in 0..h {
            let mut run_start: Option<usize> = None;
            for col in 0..=w {
                let i = row * w + col.min(w - 1);
                let is_face = col < w && selected[i] && (!use_mortar || value[i] > dark_threshold);
                if is_face {
                    if run_start.is_none() {
                        run_start = Some(col);
                    }
                } else if let Some(start) = run_start.take() {
                    let len = col - start;
                    if len >= 2 {
                        let mut sum = [0.0f64; 3];
                        for c in start..col {
                            for channel in 0..3 {
                                sum[channel] += norm_rgb[row * w + c][channel];
                            }
                        }
                        let mean = [
                            (sum[0] / len as f64).clamp(0.0, 255.0),
                            (sum[1] / len as f64).clamp(0.0, 255.0),
                            (sum[2] / len as f64).clamp(0.0, 255.0),
                        ];
                        let bin = ((mean[0] as usize / 64).min(3) << 4)
                            | ((mean[1] as usize / 64).min(3) << 2)
                            | (mean[2] as usize / 64).min(3);
                        face_hist_count[bin] += len as f64;
                        for channel in 0..3 {
                            face_hist_rgb[bin][channel] += mean[channel] * len as f64;
                        }
                        face_pixels += len as f64;
                    }
                }
            }
        }
        if use_mortar {
            for i in 0..w * h {
                if selected[i] && value[i] <= dark_threshold {
                    for channel in 0..3 {
                        mortar_sum[channel] += norm_rgb[i][channel];
                    }
                    mortar_pixels += 1.0;
                }
            }
        }
    }
    let total = face_pixels + mortar_pixels;
    if face_pixels <= 0.0 || total <= 0.0 {
        return AppearanceOrder::default();
    }
    let faces = rheo_holomovement::observe::weighted_palette_p_set(face_hist_count, face_hist_rgb, 3);
    let mut palette = AppearanceOrder::default().palette;
    let mut weights = [0.0f32; 4];
    for (slot, (weight, colour)) in faces.into_iter().take(3).enumerate() {
        palette[slot] = colour;
        weights[slot] = (weight / total) as f32;
    }
    if mortar_pixels > 0.0 {
        palette[3] = [
            (mortar_sum[0] / mortar_pixels / 255.0).clamp(0.0, 1.0) as f32,
            (mortar_sum[1] / mortar_pixels / 255.0).clamp(0.0, 1.0) as f32,
            (mortar_sum[2] / mortar_pixels / 255.0).clamp(0.0, 1.0) as f32,
        ];
        weights[3] = (mortar_pixels / total) as f32;
    } else {
        palette[3] = palette[0];
        weights[3] = 0.0;
    }
    let weight_sum: f32 = weights.iter().sum();
    if weight_sum > 1.0e-4 {
        for weight in &mut weights {
            *weight /= weight_sum;
        }
    }
    let overall = overall.max(1.0);
    let mut field = [[1.0f32; 4]; 4];
    for cell_y in 0..4 {
        for cell_x in 0..4 {
            let cell = cell_y * 4 + cell_x;
            let weight = stat.field_weight[cell];
            if weight > 0.0 {
                let r = stat.field_rgb[cell][0] / weight;
                let g = stat.field_rgb[cell][1] / weight;
                let b = stat.field_rgb[cell][2] / weight;
                let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
                field[cell_y][cell_x] = (luma / overall).clamp(0.25, 2.5) as f32;
            }
        }
    }
    let mut order = AppearanceOrder {
        palette,
        weights,
        field,
        structure: [0.0; 4],
        texture: [0.0; 4],
        ..AppearanceOrder::default()
    };
    let (structure, texture) = measure_order_structure(
        cluster,
        valid,
        frames,
        frame_masks,
        band,
        target,
        tolerance,
        config,
    );
    order.structure = structure;
    order.texture = texture;
    let mut order = activate_order(order, config);
    // Horizontal support bands (floor/ceiling) are easily contaminated by a
    // wall edge in close-to-wall frames without depth poses. Smooth horizontal
    // planes with insufficient measured within-face texture stay flat rather
    // than inventing masonry there.
    if band != 1 && !order.is_identity() && order.texture[1] < 0.25 {
        order = flatten_order(order);
    }
    order
}

/// Collapse a measured order to a single measured flat colour (palette mean)
/// while preserving the low-frequency field. A flat floor/ceiling is still
/// measured evidence; it must not fall back to an unmeasured procedural grid.
fn flatten_order(mut order: AppearanceOrder) -> AppearanceOrder {
    let weight_sum: f32 = order.weights.iter().sum();
    if weight_sum > 1.0e-6 {
        let mut mean = [0.0f32; 3];
        for (colour, weight) in order.palette.iter().zip(order.weights.iter()) {
            for c in 0..3 {
                mean[c] += colour[c] * (*weight / weight_sum);
            }
        }
        order.palette = [mean; 4];
        order.weights = [1.0, 0.0, 0.0, 0.0];
    }
    order.structure = [0.0; 4];
    order.texture = [0.0; 4];
    order.harmonics = [0.0; 8];
    order.grid = [[0; 8]; 8];
    order.grid_meta = [0.0; 4];
    order
}

/// Apply the validated activation gates to a measured appearance order.
/// Palette slots 0..2 are measured face clusters and slot 3 is reserved for
/// the measured mortar colour. Low-contrast, single-colour or jointless
/// support collapses to one measured flat cluster (no procedural lattice).
fn activate_order(mut order: AppearanceOrder, config: &AppearanceConfig) -> AppearanceOrder {
    if order.is_identity() {
        return order;
    }
    let base = order.palette[0];
    let contrast = order.palette[..3]
        .iter()
        .map(|c| {
            ((c[0] - base[0]).abs() + (c[1] - base[1]).abs() + (c[2] - base[2]).abs()) / 3.0
        })
        .fold(0.0f32, f32::max);
    let nonbase = 1.0 - order.weights[0];
    let significant_clusters = order.weights[..3]
        .iter()
        .filter(|weight| **weight > 0.02)
        .count();
    if contrast < config.order_contrast_min
        || nonbase < config.order_nonbase_min
        || significant_clusters <= 1
        || order.structure[2] <= 0.0
        || order.weights[3] <= 0.01
    {
        return flatten_order(order);
    }
    order.structure[0] = order.structure[0].clamp(0.75, 3.0);
    order.structure[1] = order.structure[1].clamp(0.0, 1.0);
    order.structure[2] = order.structure[2].clamp(0.03, 0.16);
    order.structure[3] = order.structure[3].clamp(0.08, 0.50);
    order.texture[0] = order.texture[0].clamp(0.04, 0.45);
    order.texture[1] = order.texture[1].clamp(0.04, 0.85);
    order.texture[2] = order.texture[2].clamp(0.05, 0.32);
    order.texture[3] = order.texture[3].clamp(0.0, 1.0);
    order
}

/// Observe the whole source video into the versioned `ObservedWorld`
/// contract: every valid sampled frame is assigned to one region (or counted
/// as an explicit refusal), and every region carries material p-sets/forms,
/// measured extents/openness, aperture/portal evidence, light distribution,
/// feature supports and temporal contact weights.
pub fn observe_world(frames: &[RoomFrame]) -> Result<ObservedWorld, String> {
    let masks: Vec<Option<Vec<bool>>> = vec![None; frames.len()];
    observe_world_with_observer(frames, &masks, &[])
}

/// Observe with per-frame observer/actor masks (true = excluded from world
/// pixels) and optional depth/pose-backed evidence views that lift
/// world-space support patches, floor/ceiling levels and contact relations.
pub fn observe_world_with_observer(
    frames: &[RoomFrame],
    frame_masks: &[Option<Vec<bool>>],
    views: &[ObserverView],
) -> Result<ObservedWorld, String> {
    observe_world_with_observer_config(
        frames,
        frame_masks,
        views,
        &AppearanceConfig::default(),
    )
}

/// As [`observe_world_with_observer`] with validated generic appearance-order
/// tuning (filter tolerance, field normalization range, activation gates).
pub fn observe_world_with_observer_config(
    frames: &[RoomFrame],
    frame_masks: &[Option<Vec<bool>>],
    views: &[ObserverView],
    appearance: &AppearanceConfig,
) -> Result<ObservedWorld, String> {
    if frames.is_empty() {
        return Err("observed level: no frames supplied".into());
    }
    let mut valid: Vec<ValidFrame> = Vec::new();
    let mut dropped_flat = 0usize;
    let dropped_border = 0usize;
    let mut dropped_card = 0usize;
    let mut dropped_overlay = 0usize;
    let mut global_floor: [BinStat; QUANT_BINS] = std::array::from_fn(|_| BinStat::new());
    let mut global_ceil: [BinStat; QUANT_BINS] = std::array::from_fn(|_| BinStat::new());
    let frame_metrics: Vec<Option<WorldFrameMetrics>> = frames
        .iter()
        .map(|frame| {
            let (x0, x1, y0, y1) = world_bounds(frame)?;
            Some(world_frame_metrics(frame, x0, x1, y0, y1))
        })
        .collect();
    for (index, frame) in frames.iter().enumerate() {
        let Some((x0, x1, y0, y1)) = world_bounds(frame) else {
            dropped_flat += 1;
            continue;
        };
        let border = border_color(frame);
        let (mean, std, _) = frame_stats(frame, x0, x1, y0, y1);
        if mean < MIN_MEAN || std < MIN_STD {
            dropped_flat += 1;
            continue;
        }
        // Persistent screen borders are valid world content for 2D / bounded
        // views (a framed platformer background is not a UI card). Flat and
        // card/overlay screens are already refused by the flat, card and wash
        // laws below; keep the border metric for diagnostics only.
        let _ = (border, border_fraction(frame, border, x0, x1, y0, y1));
        let metrics = frame_metrics[index].unwrap_or(WorldFrameMetrics {
            modal_share: 0.0,
            modal_luma: 0.0,
            modal_top_share: 0.0,
            modal_bottom_share: 0.0,
            edge_fraction: 0.0,
            mono_channel: 0,
            mono_fraction: 0.0,
        });
        // Screen cards/menus: one coarse flat background color dominates and
        // either carries dense glyph/art edges or spans both the top and
        // bottom screen bands (a world view splits its bands across distinct
        // ceiling/floor materials).
        if metrics.modal_share > CARD_MODAL_SHARE
            && (metrics.edge_fraction > CARD_EDGE_FRACTION
                || (metrics.modal_luma >= CARD_MODAL_MIN_LUMA
                    && metrics.modal_top_share > CARD_BAND_MODAL_SHARE
                    && metrics.modal_bottom_share > CARD_BAND_MODAL_SHARE))
        {
            dropped_card += 1;
            continue;
        }
        // Full-screen color wash (damage/fade overlay): one channel dominates
        // a single frame, unlike a genuinely colored room that persists in its
        // sampled neighbors.
        if metrics.mono_fraction > OVERLAY_MONO_FRACTION {
            let neighbor_fraction = |neighbor: Option<&Option<WorldFrameMetrics>>| -> f32 {
                neighbor
                    .and_then(|m| m.as_ref())
                    .filter(|m| m.mono_channel == metrics.mono_channel)
                    .map_or(0.0, |m| m.mono_fraction)
            };
            let prev = if index == 0 {
                1.0
            } else {
                neighbor_fraction(frame_metrics.get(index - 1))
            };
            let next = if index + 1 >= frames.len() {
                1.0
            } else {
                neighbor_fraction(frame_metrics.get(index + 1))
            };
            if prev < OVERLAY_NEIGHBOR_LIMIT && next < OVERLAY_NEIGHBOR_LIMIT {
                dropped_overlay += 1;
                continue;
            }
        }
        let mask = frame_masks.get(index).and_then(|mask| mask.as_deref());
        let h = y1 - y0;
        let floor_y0 = y0 + (h * 88) / 100;
        let ceil_y1 = y0 + (h * 10) / 100;
        add_band(frame, x0, x1, floor_y0, y1, &mut global_floor, mask);
        add_band(
            frame,
            x0,
            x1,
            y0,
            ceil_y1.max(y0 + 1),
            &mut global_ceil,
            mask,
        );
        valid.push(ValidFrame {
            index,
            x0,
            x1,
            y0,
            y1,
        });
    }
    if rheo_env::var_os("RHEO_OBSERVER_DEBUG").is_some() {
        eprintln!(
            "observed rooms: {} kept / {} sampled (dropped flat {} border {} card {} overlay {})",
            valid.len(),
            frames.len(),
            dropped_flat,
            dropped_border,
            dropped_card,
            dropped_overlay,
        );
    }
    if valid.is_empty() {
        return Err("observed level: no world frames survived overlay filtering".into());
    }
    let floor_order = sorted_bins(&global_floor);
    let ceil_order = sorted_bins(&global_ceil);
    let global_floor_colour = floor_order
        .first()
        .map(|i| global_floor[*i].mean())
        .unwrap_or([110.0; 3]);
    let global_ceil_colour = ceil_order
        .first()
        .map(|i| global_ceil[*i].mean())
        .unwrap_or([55.0; 3]);

    // Whole-video places are primary. A fit-split observer pose track is used
    // for place assignment only when it covers the frame timeline; a short
    // snippet cannot collapse a whole-video source seed to one place. In that
    // sparse case structural scan places hold and each view attaches to the
    // nearest structural place (the field/region dual is preserved).
    let (mut kept, mut view_regions) =
        if !views.is_empty() && views.len() * 4 >= valid.len() {
            match spatial_place_assignment(&valid, views) {
                Some(result) => result,
                None => structural_place_assignment(&valid, frames, frame_masks, views),
            }
        } else {
            structural_place_assignment(&valid, frames, frame_masks, views)
        };
    if kept.len() > MAX_OBSERVED_ROOMS {
        let features = structural_place_features(&valid, frames, frame_masks);
        let mapping = fold_overflow_groups(&mut kept, &features, MAX_OBSERVED_ROOMS);
        for region in &mut view_regions {
            *region = mapping.get(*region).copied().unwrap_or(0);
        }
    }

    if rheo_env::var_os("RHEO_OBSERVER_DEBUG").is_some() {
        let sizes: Vec<usize> = kept.iter().map(Vec::len).collect();
        eprintln!(
            "observed rooms: {} clusters kept (sizes {:?}) from {} valid frames",
            kept.len(),
            sizes,
            valid.len()
        );
    }
    let mut set = ObservedRoomSet {
        materials: Vec::new(),
        rooms: Vec::new(),
        features: Vec::new(),
    };
    let mut material_support: Vec<u32> = Vec::new();
    let mut material_spatial: Vec<SpatialFormStats> = Vec::new();
    let mut material_radiance: Vec<Option<MeasuredRadiance>> = Vec::new();
    let mut material_holdout: Vec<Option<SpatialFormStats>> = Vec::new();
    let mut material_emission: Vec<f32> = Vec::new();
    let mut material_coverage: Vec<f32> = Vec::new();
    let mut material_order: Vec<AppearanceOrder> = Vec::new();
    let valid_total = valid.len() as f32;
    let mut raw_geom: Vec<[f32; 3]> = Vec::new();
    let mut room_drafts: Vec<ObservedRoomDraft> = Vec::new();
    let mut pending_features: Vec<FeatureDraft> = Vec::new();
    let mut slot_room = vec![usize::MAX; valid.len()];
    for (room_index, cluster) in kept.iter().enumerate() {
        for &slot in cluster {
            slot_room[slot] = room_index;
        }
    }
    // Every valid frame is assigned to a kept region (refused frames are not
    // in `valid` and remain explicit chronology unknowns).
    for room in &mut slot_room {
        if *room == usize::MAX {
            *room = 0;
        }
    }
    // Per-frame chronology: every valid frame is assigned to one observed
    // region; refused frames remain explicit `u16::MAX` unknowns.
    let mut chronology = vec![u16::MAX; frames.len()];
    for (slot, &room) in slot_room.iter().enumerate() {
        chronology[valid[slot].index] = room as u16;
    }
    for (room_index, cluster) in kept.iter().enumerate() {
        let mut wall_bins: [BinStat; QUANT_BINS] = std::array::from_fn(|_| BinStat::new());
        let mut floor_bins: [BinStat; QUANT_BINS] = std::array::from_fn(|_| BinStat::new());
        let mut ceil_bins: [BinStat; QUANT_BINS] = std::array::from_fn(|_| BinStat::new());
        let mut grad_ratios: Vec<f64> = Vec::new();
        let mut wall_details: Vec<f64> = Vec::new();
        let mut wall_classes: Vec<u32> = Vec::new();
        let mut cluster_luma_sum = 0.0f64;
        let mut cluster_luma_sum2 = 0.0f64;
        let mut cluster_luma_count = 0.0f64;
        for &slot in cluster {
            let item = &valid[slot];
            let frame = &frames[item.index];
            let mask = frame_masks.get(item.index).and_then(|mask| mask.as_deref());
            let (wall_y0, wall_y1) = support_band_range(item, appearance.wall_band);
            let (floor_y0, floor_y1) = support_band_range(item, appearance.floor_band);
            let (ceil_y0, ceil_y1) = support_band_range(item, appearance.ceiling_band);
            add_band(
                frame,
                item.x0,
                item.x1,
                wall_y0,
                wall_y1,
                &mut wall_bins,
                mask,
            );
            add_band(
                frame,
                item.x0,
                item.x1,
                floor_y0,
                floor_y1,
                &mut floor_bins,
                mask,
            );
            add_band(
                frame,
                item.x0,
                item.x1,
                ceil_y0,
                ceil_y1,
                &mut ceil_bins,
                mask,
            );
            let mut luma_sum = 0.0f64;
            let mut luma_sum2 = 0.0f64;
            let mut luma_count = 0.0f64;
            let luma = |rgb: [u8; 3]| -> f64 {
                0.2126 * rgb[0] as f64 + 0.7152 * rgb[1] as f64 + 0.0722 * rgb[2] as f64
            };
            for y in wall_y0..wall_y1 {
                for x in item.x0..item.x1 {
                    let l = luma(frame.at(x, y));
                    luma_sum += l;
                    luma_sum2 += l * l;
                    luma_count += 1.0;
                }
            }
            cluster_luma_sum += luma_sum;
            cluster_luma_sum2 += luma_sum2;
            cluster_luma_count += luma_count;
            if let Some((detail, anisotropy)) = analysis_wall_texture_band(frame, appearance.wall_band) {
                grad_ratios.push(anisotropy);
                wall_details.push(detail);
                wall_classes.push(if anisotropy > WALL_PLANK_ANISOTROPY {
                    crate::material::MaterialForm::WOOD
                } else if detail < WALL_PANEL_DETAIL_RATIO {
                    MATERIAL_FORM_PANEL
                } else {
                    0
                });
            }
        }
        let cluster_luma_mean = cluster_luma_sum / cluster_luma_count.max(1.0);
        let cluster_luma_var = (cluster_luma_sum2 / cluster_luma_count.max(1.0)
            - cluster_luma_mean * cluster_luma_mean)
            .max(0.0);
        let room_light = [
            (cluster_luma_mean / 255.0).clamp(0.0, 1.0) as f32,
            (cluster_luma_var.sqrt() / 255.0).clamp(0.0, 1.0) as f32,
        ];
        grad_ratios.sort_by(|a, b| a.total_cmp(b));
        let wall_anisotropy = if grad_ratios.is_empty() {
            1.0
        } else {
            grad_ratios[grad_ratios.len() / 2]
        };
        wall_details.sort_by(|a, b| a.total_cmp(b));
        let wall_detail = if wall_details.is_empty() {
            f64::INFINITY
        } else {
            wall_details[wall_details.len() / 2]
        };
        if rheo_env::var_os("RHEO_OBSERVER_DEBUG").is_some() {
            let sample_frames: Vec<usize> = cluster
                .iter()
                .take(8)
                .map(|&slot| valid[slot].index)
                .collect();
            eprintln!(
                "observed room {room_index}: frames {} (sample {:?}) wall_detail {wall_detail:.3} anisotropy {wall_anisotropy:.3}",
                cluster.len(),
                sample_frames
            );
        }
        let wall_order = sorted_bins(&wall_bins);
        let wall_total: u64 = wall_bins.iter().map(|b| b.count).sum();
        let wall_bin = wall_order
            .iter()
            .copied()
            .find(|i| {
                let colour = wall_bins[*i].mean();
                !colour_close(colour, global_floor_colour)
                    && !colour_close(colour, global_ceil_colour)
            })
            .or_else(|| wall_order.first().copied())
            .unwrap_or(0);
        let wall_colour = wall_bins[wall_bin].mean();
        // Residual extraction is anchored to the modal wall-band surface
        // p-set (not the role-filtered wall material), so a room whose wall
        // shares a palette with the floor still has an honest base surface.
        let wall_surface_colour = wall_order
            .first()
            .map(|index| wall_bins[*index].mean())
            .unwrap_or(wall_colour);
        // Accent is a distinct wall p-set, not another quantized brightness
        // shade of the modal wall. Prefer the largest eligible bin whose
        // chromaticity direction differs from the wall p-set; a rare cyan
        // door/trim then survives beside a dominant blue/stone wall instead of
        // splitting the wall's own hue into two accent p-sets.
        let wall_chroma = chroma_direction(wall_colour);
        let eligible = |i: &usize| {
            let colour = wall_bins[*i].mean();
            *i != wall_bin
                && !colour_close(colour, global_floor_colour)
                && !colour_close(colour, global_ceil_colour)
                && wall_bins[*i].count as f32 >= ACCENT_MIN_SHARE * wall_total as f32
        };
        let accent_bin = wall_order
            .iter()
            .copied()
            .filter(eligible)
            .find(|i| {
                let chroma = chroma_direction(wall_bins[*i].mean());
                (0..3)
                    .map(|c| (chroma[c] - wall_chroma[c]).powi(2))
                    .sum::<f32>()
                    .sqrt()
                    > ACCENT_CHROMA_DISTANCE
            })
            .or_else(|| wall_order.iter().copied().filter(eligible).next())
            .unwrap_or(wall_bin);
        let accent_colour = wall_bins[accent_bin].mean();
        let floor_bin = sorted_bins(&floor_bins).first().copied().unwrap_or(0);
        let ceil_bin = sorted_bins(&ceil_bins).first().copied().unwrap_or(0);
        let floor_colour = if floor_bins[floor_bin].count > 0 {
            floor_bins[floor_bin].mean()
        } else {
            global_floor_colour
        };
        let ceil_colour = if ceil_bins[ceil_bin].count > 0 {
            ceil_bins[ceil_bin].mean()
        } else {
            global_ceil_colour
        };
        let wall_weight = if wall_total > 0 {
            wall_bins[wall_bin].count as f32 / wall_total as f32
        } else {
            1.0
        };
        let accent_weight = if wall_total > 0 {
            wall_bins[accent_bin].count as f32 / wall_total as f32
        } else {
            1.0
        };
        let floor_total: u64 = floor_bins.iter().map(|b| b.count).sum();
        let ceil_total: u64 = ceil_bins.iter().map(|b| b.count).sum();
        let floor_weight = if floor_total > 0 {
            floor_bins[floor_bin].count as f32 / floor_total as f32
        } else {
            1.0
        };
        let ceil_weight = if ceil_total > 0 {
            ceil_bins[ceil_bin].count as f32 / ceil_total as f32
        } else {
            1.0
        };
        let mut wall_form = [0u32, crate::material::MaterialForm::WOOD, MATERIAL_FORM_PANEL]
            .into_iter()
            .max_by(|a, b| {
                let count = |value: u32| wall_classes.iter().filter(|v| **v == value).count();
                count(*a).cmp(&count(*b)).then_with(|| b.cmp(a))
            })
            .unwrap_or(0);
        // Second pass over the cluster: wall coverage geometry and
        // support-anchored feature p-sets.
        let mut wall_cov_pixels = 0u64;
        let mut wall_band_pixels = 0u64;
        let mut columns_hit: Vec<bool> = Vec::new();
        let mut rows_hit: Vec<bool> = Vec::new();
        let mut wall_stat = BandStat::default();
        let mut floor_stat = BandStat::default();
        let mut ceil_stat = BandStat::default();
        let mut wall_hold_stat = BandStat::default();
        let mut floor_hold_stat = BandStat::default();
        let mut ceil_hold_stat = BandStat::default();
        let mut upper_pixels = 0u64;
        let mut non_ceil_upper = 0u64;
        for (cluster_index, &slot) in cluster.iter().enumerate() {
            let holdout_frame = (cluster_index + 1) % 4 == 3;
            let item = &valid[slot];
            let frame = &frames[item.index];
            let w = item.x1 - item.x0;
            let h = item.y1 - item.y0;
            let (wall_y0, wall_y1) = support_band_range(item, appearance.wall_band);
            let (floor_y0, floor_y1) = support_band_range(item, appearance.floor_band);
            let (ceil_y0, ceil_y1) = support_band_range(item, appearance.ceiling_band);
            let mask = frame_masks.get(item.index).and_then(|mask| mask.as_deref());
            wall_stat.add_rect(frame, item.x0, item.x1, wall_y0, wall_y1, mask);
            floor_stat.add_rect(frame, item.x0, item.x1, floor_y0, floor_y1, mask);
            ceil_stat.add_rect(frame, item.x0, item.x1, ceil_y0, ceil_y1, mask);
            if holdout_frame {
                wall_hold_stat.add_rect(frame, item.x0, item.x1, wall_y0, wall_y1, mask);
                floor_hold_stat.add_rect(frame, item.x0, item.x1, floor_y0, floor_y1, mask);
                ceil_hold_stat.add_rect(frame, item.x0, item.x1, ceil_y0, ceil_y1, mask);
            }
            if columns_hit.len() < w {
                columns_hit.resize(w, false);
            }
            if rows_hit.len() < h {
                rows_hit.resize(h, false);
            }
            let mut col_counts = vec![0u32; w];
            let mut row_counts = vec![0u32; h];
            for (ly, y) in (item.y0..item.y1).enumerate() {
                for (lx, x) in (item.x0..item.x1).enumerate() {
                    if pixel_excluded(mask, frame.width, x, y) {
                        continue;
                    }
                    let rgb = frame.at(x, y);
                    let colour = [rgb[0] as f32, rgb[1] as f32, rgb[2] as f32];
                    let near_wall = (0..3)
                        .map(|c| (colour[c] - wall_colour[c]).abs())
                        .fold(0.0f32, f32::max)
                        <= WALL_COVERAGE_DISTANCE;
                    if near_wall {
                        col_counts[lx] += 1;
                        row_counts[ly] += 1;
                    }
                    if y < ceil_y1.max(item.y0 + 1) {
                        upper_pixels += 1;
                        if !colour_close(colour, ceil_colour) {
                            non_ceil_upper += 1;
                        }
                    } else if y >= wall_y0 && y < wall_y1 {
                        wall_band_pixels += 1;
                        if near_wall {
                            wall_cov_pixels += 1;
                        }
                    }
                }
            }
            let min_col = (h / 8).max(1) as u32;
            let min_row = (w / 8).max(1) as u32;
            for (index, count) in col_counts.into_iter().enumerate() {
                if count >= min_col {
                    columns_hit[index] = true;
                }
            }
            for (index, count) in row_counts.into_iter().enumerate() {
                if count >= min_row {
                    rows_hit[index] = true;
                }
            }
        }
        let col_cov = if columns_hit.is_empty() {
            0.0
        } else {
            columns_hit.iter().filter(|v| **v).count() as f32 / columns_hit.len() as f32
        };
        let all_rows_hit = if rows_hit.is_empty() {
            0.0
        } else {
            rows_hit.iter().filter(|v| **v).count() as f32 / rows_hit.len() as f32
        };
        let pixel_cov = if wall_band_pixels > 0 {
            wall_cov_pixels as f32 / wall_band_pixels as f32
        } else {
            0.0
        };
        raw_geom.push([col_cov, pixel_cov, all_rows_hit]);
        let mut wall_stats = wall_stat.to_spatial_form();
        let mut floor_stats = floor_stat.to_spatial_form();
        let mut ceil_stats = ceil_stat.to_spatial_form();
        if let Some(&first_slot) = cluster.first() {
            let item = &valid[first_slot];
            let frame = &frames[item.index];
            let mask = frame_masks.get(item.index).and_then(|mask| mask.as_deref());
            let (wall_y0, wall_y1) = support_band_range(item, appearance.wall_band);
            let (floor_y0, floor_y1) = support_band_range(item, appearance.floor_band);
            let (ceil_y0, ceil_y1) = support_band_range(item, appearance.ceiling_band);
            wall_stats.component_size_mean =
                component_size_mean(frame, item.x0, item.x1, wall_y0, wall_y1, mask);
            floor_stats.component_size_mean =
                component_size_mean(frame, item.x0, item.x1, floor_y0, floor_y1, mask);
            ceil_stats.component_size_mean =
                component_size_mean(frame, item.x0, item.x1, ceil_y0, ceil_y1, mask);
        }
        wall_form = refined_wall_form(wall_form, &wall_stats);
        let holdout_from = |stat: &BandStat, base: &SpatialFormStats| -> Option<SpatialFormStats> {
            if stat.pixels == 0 {
                return None;
            }
            let mut stats = stat.to_spatial_form();
            stats.component_size_mean = base.component_size_mean;
            Some(stats)
        };
        let wall_holdout = holdout_from(&wall_hold_stat, &wall_stats);
        let floor_holdout = holdout_from(&floor_hold_stat, &floor_stats);
        let ceil_holdout = holdout_from(&ceil_hold_stat, &ceil_stats);
        // Accent/trim shares the wall band support and its measured structure.
        let accent_stats = wall_stats;
        let coverage = (cluster.len() as f32 / valid_total).clamp(0.0, 1.0);
        // Reflectance chroma comes from the un-lifted source pixels of the
        // selected modal bins; the lifted means above stay for matching.
        let wall_raw = wall_bins[wall_bin].raw_mean();
        let accent_raw = if wall_bins[accent_bin].count > 0 {
            wall_bins[accent_bin].raw_mean()
        } else {
            accent_colour
        };
        let floor_raw = if floor_bins[floor_bin].count > 0 {
            floor_bins[floor_bin].raw_mean()
        } else {
            floor_colour
        };
        let ceil_raw = if ceil_bins[ceil_bin].count > 0 {
            ceil_bins[ceil_bin].raw_mean()
        } else {
            ceil_colour
        };
        let mut wall_material = material_from_radiance(wall_raw, wall_weight);
        wall_material.form = wall_form;
        let accent_material = material_from_radiance(accent_raw, accent_weight);
        let floor_material = material_from_radiance(floor_raw, floor_weight);
        let ceil_material = material_from_radiance(ceil_raw, ceil_weight);
        let wall_radiance = wall_stat.measured_radiance();
        let tolerance = appearance.order_filter_tolerance;
        let wall_order = measure_cluster_order(
            cluster,
            &valid,
            &frames,
            &frame_masks,
            1,
            wall_raw,
            tolerance,
            appearance,
        );
        let accent_order = measure_cluster_order(
            cluster,
            &valid,
            &frames,
            &frame_masks,
            1,
            accent_raw,
            tolerance,
            appearance,
        );
        let floor_order = measure_cluster_order(
            cluster,
            &valid,
            &frames,
            &frame_masks,
            0,
            floor_raw,
            tolerance,
            appearance,
        );
        let ceil_order = measure_cluster_order(
            cluster,
            &valid,
            &frames,
            &frame_masks,
            2,
            ceil_raw,
            tolerance,
            appearance,
        );
        // Accent/trim shares the wall band's measured radiance statistics; its
        // mean colour comes from the accent bin so chroma stays honest.
        let accent_radiance = wall_radiance.map(|radiance| MeasuredRadiance {
            mean_rgb: [
                (accent_raw[0] / 255.0).clamp(0.0, 1.0),
                (accent_raw[1] / 255.0).clamp(0.0, 1.0),
                (accent_raw[2] / 255.0).clamp(0.0, 1.0),
            ],
            ..radiance
        });
        let floor_radiance = floor_stat.measured_radiance();
        let ceil_radiance = ceil_stat.measured_radiance();
        let wall_material = intern_observed_material(
            &mut set, wall_material, wall_stats, wall_radiance, wall_holdout, 0.0, coverage,
            cluster.len() as u32, &mut material_support, &mut material_spatial,
            &mut material_radiance, &mut material_holdout, &mut material_emission,
            &mut material_coverage, &mut material_order, wall_order,
        );
        let accent_material = intern_observed_material(
            &mut set, accent_material, accent_stats, accent_radiance, wall_holdout, 0.0, coverage,
            cluster.len() as u32, &mut material_support, &mut material_spatial,
            &mut material_radiance, &mut material_holdout, &mut material_emission,
            &mut material_coverage, &mut material_order, accent_order,
        );
        let floor_material = intern_observed_material(
            &mut set, floor_material, floor_stats, floor_radiance, floor_holdout, 0.0, coverage,
            cluster.len() as u32, &mut material_support, &mut material_spatial,
            &mut material_radiance, &mut material_holdout, &mut material_emission,
            &mut material_coverage, &mut material_order, floor_order,
        );
        let ceil_material = intern_observed_material(
            &mut set, ceil_material, ceil_stats, ceil_radiance, ceil_holdout, 0.0, coverage,
            cluster.len() as u32, &mut material_support, &mut material_spatial,
            &mut material_radiance, &mut material_holdout, &mut material_emission,
            &mut material_coverage, &mut material_order, ceil_order,
        );
        set.rooms.push(SeedRoom {
            wall: wall_material,
            accent: accent_material,
            floor: floor_material,
            ceiling: ceil_material,
            weight: coverage,
            width_scale: 1.0,
            depth_scale: 1.0,
            height_scale: 1.0,
            opening_share: accent_weight.clamp(0.0, 1.0),
            neighbors: [u16::MAX; 4],
        });
        let mut longest_gap = 0usize;
        let mut longest_start = 0usize;
        let mut run = 0usize;
        let mut run_start = 0usize;
        for (column, &hit) in columns_hit.iter().enumerate() {
            if hit {
                run = 0;
            } else {
                if run == 0 {
                    run_start = column;
                }
                run += 1;
                if run > longest_gap {
                    longest_gap = run;
                    longest_start = run_start;
                }
            }
        }
        let portal_width = if columns_hit.is_empty() {
            0.0
        } else {
            longest_gap as f32 / columns_hit.len() as f32
        };
        let openness = (1.0 - pixel_cov).clamp(0.0, 1.0);
        let ceiling_openness = if upper_pixels > 0 {
            non_ceil_upper as f32 / upper_pixels as f32
        } else {
            0.0
        };
        let portal = if portal_width > 1.0e-4 && !columns_hit.is_empty() {
            Some(PortalGeometry {
                width_share: portal_width.clamp(0.0, 1.0),
                height_share: openness.clamp(0.0, 1.0),
                offset_share: ((longest_start as f32 + longest_gap as f32 * 0.5)
                    / columns_hit.len() as f32
                    - 0.5)
                    .clamp(-0.5, 0.5),
                // Screen-space upper-band non-ceiling pixels are not a sky
                // aperture. Depth-gated observer support fills this from
                // unbounded overhead rays; planar captures keep it closed.
                open_sky_share: 0.0,
            })
        } else {
            None
        };
        let support_conf = cluster.len() as f32 / (cluster.len() as f32 + 3.0);
        let confidence = (support_conf * (0.5 + 0.5 * pixel_cov.clamp(0.0, 1.0))).clamp(0.0, 1.0);
        room_drafts.push(ObservedRoomDraft {
            support_count: cluster.len() as u32,
            confidence,
            light: room_light,
            openness,
            ceiling_openness,
            portal_width,
            portal,
        });
        // Localized residual connected components tracked across frames on
        // each support (wall, floor, ceiling). No hue/range threshold: the
        // residual is distance from the measured support surface p-set.
        pending_features.extend(extract_support_feature_drafts(
            cluster,
            &valid,
            &frames,
            frame_masks,
            room_index,
            1,
            wall_surface_colour,
            global_floor_colour,
            global_ceil_colour,
        ));
        pending_features.extend(extract_support_feature_drafts(
            cluster,
            &valid,
            &frames,
            frame_masks,
            room_index,
            0,
            floor_colour,
            global_floor_colour,
            global_ceil_colour,
        ));
        pending_features.extend(extract_support_feature_drafts(
            cluster,
            &valid,
            &frames,
            frame_masks,
            room_index,
            2,
            ceil_colour,
            global_floor_colour,
            global_ceil_colour,
        ));
    }
    // Observer/actor masks are promoted to tracked processes after the world
    // surface p-sets so observer layers never consume surface slots or get
    // baked into world surfaces.
    if frame_masks.iter().any(|mask| {
        mask.as_ref()
            .is_some_and(|pixels| pixels.iter().any(|v| *v))
    }) {
        pending_features.extend(extract_mask_process_drafts(
            &valid,
            &frames,
            frame_masks,
            &slot_room,
        ));
    }
    // Normalise observed room geometry variation to a bounded relative range
    // (uniform rooms stay at 1; varied room coverage varies dimensions).
    for (dim, slot, fallback_slot) in [
        (0usize, 0usize, 1usize),
        (1usize, 1usize, 1usize),
        (2usize, 2usize, 1usize),
    ] {
        let mut values: Vec<f32> = raw_geom.iter().map(|g| g[slot]).collect();
        let mut lo = values.iter().copied().fold(f32::INFINITY, f32::min);
        let mut hi = values.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        if hi - lo <= 0.02 {
            values = raw_geom.iter().map(|g| g[fallback_slot]).collect();
            lo = values.iter().copied().fold(f32::INFINITY, f32::min);
            hi = values.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        }
        for (room_idx, value) in values.iter().enumerate() {
            let scale = if hi - lo <= 0.02 {
                1.0
            } else {
                0.82 + 0.36 * (*value - lo) / (hi - lo)
            };
            match dim {
                0 => set.rooms[room_idx].width_scale = scale,
                1 => set.rooms[room_idx].depth_scale = scale,
                _ => set.rooms[room_idx].height_scale = scale,
            }
        }
    }
    // Observed room adjacency from chronological transitions between
    // consecutive frames; refused/unknown frames and self-stays create no
    // contact and never bridge across a gap.
    let n_rooms = kept.len();
    let mut transitions = vec![vec![0u32; n_rooms]; n_rooms];
    for pair in chronology.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if a == u16::MAX || b == u16::MAX || a == b {
            continue;
        }
        let (a, b) = (a as usize, b as usize);
        if a < n_rooms && b < n_rooms {
            transitions[a][b] += 1;
        }
    }
    for room_index in 0..n_rooms {
        let mut edges: Vec<(u16, u32)> = (0..n_rooms)
            .filter(|other| *other != room_index && transitions[room_index][*other] > 0)
            .map(|other| (other as u16, transitions[room_index][other]))
            .collect();
        edges.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        for (slot, (neighbor, _)) in edges.into_iter().take(4).enumerate() {
            set.rooms[room_index].neighbors[slot] = neighbor;
        }
    }
    // Materialise feature materials and records after all room materials so
    // room indices remain stable. When the 256-material budget is tight the
    // policy is explicit: feature candidates keep support-ranked slots and
    // overflow p-sets merge into the nearest retained albedo/form (never a
    // silent tail truncation).
    let pending_features = dedup_feature_drafts(pending_features);
    let requested_materials = set.materials.len() + pending_features.len();
    let mut merged_features = 0u32;
    // Deterministic per-place material budget: each observed place owns at
    // most four support role p-sets plus two dedicated feature p-sets, so
    // cross-place feature p-sets deduplicate into retained materials once a
    // place reaches its measured budget (total <= 6 materials per place).
    const MAX_FEATURE_MATERIALS_PER_ROOM: u8 = 2;
    let mut feature_materials_by_room = vec![0u8; n_rooms];
    let mut feature_materials_created = 0u32;
    let feature_material_cap = (n_rooms as u32).saturating_mul(MAX_FEATURE_MATERIALS_PER_ROOM as u32);
    let mut feature_meta: Vec<FeatureDraft> = Vec::with_capacity(pending_features.len());
    for draft in pending_features {
        let mut candidate_material = material_from_radiance(draft.colour_raw, draft.weight);
        candidate_material.form = draft.form;
        candidate_material.roughness = draft.spatial_form.roughness;
        let matching_existing = set.materials.iter().enumerate().position(|(idx, candidate)| {
            let band_diff: f32 = (0..4)
                .map(|i| (material_spatial[idx].band_energy[i] - draft.spatial_form.band_energy[i]).abs())
                .sum();
            candidate.form == candidate_material.form
                && (0..3).all(|c| (candidate.albedo[c] - candidate_material.albedo[c]).abs() <= 0.04)
                && (candidate.roughness - candidate_material.roughness).abs() <= 0.04
                && (draft.emission > 0.0) == (material_emission[idx] > 0.0)
                && band_diff <= 0.25
                && (material_spatial[idx].edge_density - draft.spatial_form.edge_density).abs() <= 0.08
                && (material_spatial[idx].contrast - draft.spatial_form.contrast).abs() <= 0.12
        });
        let room_slot = draft.region_index.min(n_rooms.saturating_sub(1));
        let room_has_feature_material_capacity = feature_materials_by_room
            .get(room_slot)
            .copied()
            .unwrap_or(MAX_FEATURE_MATERIALS_PER_ROOM)
            < MAX_FEATURE_MATERIALS_PER_ROOM;
        let global_has_feature_material_capacity = feature_materials_created < feature_material_cap;
        let material = if matching_existing.is_some()
            || (set.materials.len() < MAX_SEED_MATERIALS
                && room_has_feature_material_capacity
                && global_has_feature_material_capacity)
        {
            let before = set.materials.len();
            let index = intern_observed_material(
                &mut set,
                candidate_material,
                draft.spatial_form,
                None,
                None,
                draft.emission,
                draft.weight,
                draft.pixel_count,
                &mut material_support,
                &mut material_spatial,
                &mut material_radiance,
                &mut material_holdout,
                &mut material_emission,
                &mut material_coverage,
                &mut material_order,
                AppearanceOrder::default(),
            );
            if set.materials.len() == before {
                merged_features += 1;
            } else {
                if let Some(count) = feature_materials_by_room.get_mut(room_slot) {
                    *count = count.saturating_add(1);
                }
                feature_materials_created = feature_materials_created.saturating_add(1);
            }
            index
        } else {
            // Keep the world contract consistent under overflow: merge into
            // the nearest retained material by normalized reflectance albedo
            // (preferring matching emission sign so non-emissive walls stay
            // dark).
            let mut best = 0u16;
            let mut best_d = f32::INFINITY;
            let want_em = draft.emission > 0.0;
            for (candidate, m) in set.materials.iter().enumerate() {
                let penalty = if (material_emission[candidate] > 0.0) == want_em {
                    0.0
                } else {
                    10.0
                };
                let d = penalty
                    + (0..3)
                        .map(|c| (m.albedo[c] - candidate_material.albedo[c]).powi(2))
                        .sum::<f32>();
                if d < best_d {
                    best_d = d;
                    best = candidate as u16;
                }
            }
            merged_features += 1;
            best
        };
        set.features.push(SeedFeature {
            room: draft.region_index as u16,
            support: draft.support,
            material,
            anchor: draft.anchor,
            half_extent: draft.half_extent,
            emission: draft.emission,
            weight: draft.weight,
            provenance: draft.provenance,
        });
        feature_meta.push(draft);
    }
    let merge_policy = MaterialMergePolicy {
        budget: MAX_SEED_MATERIALS,
        requested: requested_materials,
        retained: set.materials.len().min(requested_materials),
        merged: merged_features,
        strategy: "support-ranked retain, nearest-albedo merge (deterministic)".into(),
    };

    // Mean observer camera center per spatial region for measured transit
    // motors along observed contacts.
    let mut region_cameras: Vec<Vec<[f32; 3]>> = vec![Vec::new(); n_rooms];
    for (view_index, view) in views.iter().enumerate() {
        let Some(pose) = view.pose.as_ref() else {
            continue;
        };
        let Some(region) = view_regions.get(view_index).copied() else {
            continue;
        };
        if region < region_cameras.len() && pose.center.iter().all(|v| v.is_finite()) {
            region_cameras[region].push(pose.center);
        }
    }
    let region_center = |region: usize| -> Option<[f32; 3]> {
        let cameras = region_cameras.get(region)?;
        if cameras.is_empty() {
            return None;
        }
        let inv = 1.0 / cameras.len() as f32;
        let mut center = [0.0f32; 3];
        for camera in cameras {
            for axis in 0..3 {
                center[axis] += camera[axis] * inv;
            }
        }
        Some(center)
    };
    // Undirected temporal contacts with normalised transition weights.
    let total_transitions: u32 = transitions.iter().flatten().sum();
    let mut world_contacts: Vec<ObservedContact> = Vec::new();
    for a in 0..n_rooms {
        for b in (a + 1)..n_rooms {
            let pair_transitions = transitions[a][b] + transitions[b][a];
            if pair_transitions > 0 {
                let weight =
                    (pair_transitions as f32 / total_transitions.max(1) as f32).clamp(0.0, 1.0);
                let (motor, level_delta) = match (region_center(a), region_center(b)) {
                    (Some(ca), Some(cb)) => {
                        let translation = [cb[0] - ca[0], cb[1] - ca[1], cb[2] - ca[2]];
                        let motor = (translation.iter().map(|v| v * v).sum::<f32>().sqrt() > 1.0e-4)
                            .then_some(TransitionMotor {
                                rotor: [1.0, 0.0, 0.0, 0.0],
                                translation,
                                scale: 1.0,
                            });
                        (motor, Some(translation[1]))
                    }
                    _ => (None, Some(0.0)),
                };
                world_contacts.push(ObservedContact {
                    a: a as u16,
                    b: b as u16,
                    transitions: pair_transitions,
                    weight,
                    relation: Some(ContactRelation {
                        portal: match (room_drafts[a].portal, room_drafts[b].portal) {
                            (Some(left), Some(right)) => Some(PortalGeometry {
                                width_share: 0.5 * (left.width_share + right.width_share),
                                height_share: 0.5 * (left.height_share + right.height_share),
                                offset_share: 0.5 * (left.offset_share + right.offset_share),
                                open_sky_share: 0.5 * (left.open_sky_share + right.open_sky_share),
                            }),
                            (Some(portal), None) | (None, Some(portal)) => Some(portal),
                            (None, None) => None,
                        },
                        dihedral: Some(0.0),
                        level_delta,
                        motor,
                        confidence: weight,
                        provenance: observed_evidence_provenance(),
                    }),
                });
            }
        }
    }
    let contact_weights = contact_weight_slots(&transitions);
    let materials: Vec<ObservedMaterial> = set
        .materials
        .iter()
        .zip(material_support.iter().copied())
        .enumerate()
        .map(|(index, (material, support))| {
            let stats = material_spatial
                .get(index)
                .copied()
                .unwrap_or(SpatialFormStats {
                    roughness: material.roughness,
                    ..SpatialFormStats::default()
                });
            let confidence = (support as f32 / (support as f32 + 3.0)).clamp(0.0, 1.0);
            let coverage = material_coverage.get(index).copied().unwrap_or(1.0);
            let emission = material_emission.get(index).copied().unwrap_or(0.0);
            ObservedMaterial::from_seed(*material, support).with_appearance(MaterialAppearance {
                metallic: 0.0,
                emission,
                spatial_form: stats,
                coverage,
                confidence,
                provenance: observed_evidence_provenance(),
                appearance: AppearanceRecord::observed_reflectance(
                    coverage,
                    index.min(u16::MAX as usize) as u16,
                ),
                prior_spatial_form: None,
                order: material_order.get(index).copied().unwrap_or_default(),
            })
        })
        .collect();
    // One measured residual target per observed material/support, derived from
    // the source support pixels (the measured spatial form already accumulated
    // by the observer pass) and its measured reflectance albedo.
    let residual_targets: Vec<Option<MaterialTarget>> = set
        .materials
        .iter()
        .enumerate()
        .map(|(index, material)| {
            let spatial = material_spatial
                .get(index)
                .copied()
                .unwrap_or(SpatialFormStats {
                    roughness: material.roughness,
                    ..SpatialFormStats::default()
                });
            let support = material_support.get(index).copied().unwrap_or(0) as f32;
            let coverage = material_coverage.get(index).copied().unwrap_or(1.0);
            let support_conf = (support / (support + 3.0)).clamp(0.0, 1.0);
            let weight = (coverage.clamp(0.0, 1.0) * support_conf).clamp(1.0e-4, 1.0);
            Some(MaterialTarget {
                spatial,
                albedo: material.albedo,
                weight,
            })
        })
        .collect();
    // One measured residual target per observed feature/object p-set, derived
    // from its localized residual-mask aggregate (extent, relief, albedo,
    // material form). Observer/free processes carry targets too; the residual
    // pass skips and counts them without mutating them.
    let object_targets: Vec<Option<ObjectTarget>> = feature_meta
        .iter()
        .map(|meta| {
            let measured = material_from_radiance(meta.colour_raw, meta.weight);
            let weight = (meta.weight.clamp(0.0, 1.0)
                * (0.25 + 0.75 * meta.confidence.clamp(0.0, 1.0)))
            .clamp(1.0e-4, 1.0);
            Some(ObjectTarget {
                half_extent: meta.half_extent,
                relief: meta.object.relief.unwrap_or(meta.spatial_form.relief),
                albedo: measured.albedo,
                form: meta.form,
                spatial: meta.spatial_form,
                weight,
            })
        })
        .collect();
    let features_world: Vec<ObservedFeature> = set
        .features
        .iter()
        .zip(feature_meta.iter())
        .map(|(feature, meta)| ObservedFeature {
            region: feature.room,
            support: feature.support,
            material: feature.material,
            anchor: feature.anchor,
            half_extent: feature.half_extent,
            emission: feature.emission,
            weight: feature.weight,
            support_count: meta.pixel_count,
            confidence: meta.confidence.clamp(0.0, 1.0),
            provenance: feature.provenance,
            object: Some(meta.object),
            track: meta.track.clone(),
        })
        .collect();
    let mut regions: Vec<ObservedRegion> = Vec::with_capacity(n_rooms);
    for (room_index, room) in set.rooms.iter().enumerate() {
        let draft = &room_drafts[room_index];
        let forms = [
            set.materials[room.wall as usize].form,
            set.materials[room.accent as usize].form,
            set.materials[room.floor as usize].form,
            set.materials[room.ceiling as usize].form,
        ];
        let extent = [room.width_scale, room.depth_scale, room.height_scale];
        let aspect = if extent[1] > 1.0e-6 {
            extent[0] / extent[1]
        } else {
            1.0
        };
        let mut features_by_support = [0usize; 3];
        let mut max_feature_emission = 0.0f32;
        let mut feature_refs: Vec<u16> = Vec::new();
        for (index, feature) in features_world.iter().enumerate() {
            if feature.region != room_index as u16 {
                continue;
            }
            let surface_owned = feature.object.as_ref().is_none_or(|object| {
                !object.observer_attached && object.attachment == ObjectAttachment::Surface
            });
            if !surface_owned {
                continue;
            }
            features_by_support[(feature.support as usize).min(2)] += 1;
            max_feature_emission = max_feature_emission.max(feature.emission.max(0.0));
            feature_refs.push(index.min(u16::MAX as usize) as u16);
        }
        let portal = draft.portal;
        regions.push(ObservedRegion {
            id: room_index as u16,
            materials: [room.wall, room.accent, room.floor, room.ceiling],
            forms,
            wall_form: forms[0],
            weight: room.weight,
            support_count: draft.support_count,
            confidence: draft.confidence,
            extent,
            aspect,
            openness: draft.openness,
            ceiling_openness: draft.ceiling_openness,
            aperture: room.opening_share.clamp(0.0, 1.0),
            portal_width: draft.portal_width,
            light: draft.light,
            features_by_support,
            max_feature_emission,
            contact: room.neighbors,
            contact_weights: contact_weights[room_index],
            support: Some(RegionSupport {
                support_space: SupportSpace::Planar,
                surface_patches: Vec::new(),
                support_materials: [room.floor, room.wall, room.ceiling],
                feature_refs,
                floor_level: None,
                ceiling_level: None,
                // No pose/depth evidence in the planar fallback: do not
                // promote the top-band ceiling heuristic into open sky.
                sky_openness: 0.0,
                portal,
                plane_family: [0.0, 0.0, 1.0],
                provenance: observed_evidence_provenance(),
            }),
        });
    }
    let unknown_frames = frames.len().saturating_sub(valid.len());
    let mut world = ObservedWorld {
        schema: OBSERVED_WORLD_SCHEMA.into(),
        frame_count: frames.len(),
        valid_frames: valid.len(),
        unknown_frames,
        unknown_fraction: if frames.is_empty() {
            0.0
        } else {
            unknown_frames as f32 / frames.len() as f32
        },
        dropped_frames: [dropped_flat, dropped_border, dropped_card, dropped_overlay],
        chronology,
        regions,
        materials,
        features: features_world,
        contacts: world_contacts,
        merge_policy,
        provenance: Origin::Observed,
        residual: None,
    };
    attach_observer_support(&mut world, &view_regions, views);
    let holdout_targets = if material_holdout.len() == world.materials.len() {
        Some(material_holdout.as_slice())
    } else {
        None
    };
    refine_observed_world_with_objects_and_holdout(
        &mut world,
        &residual_targets,
        &object_targets,
        holdout_targets,
        ResidualConfig {
            max_steps: 10,
            ..ResidualConfig::default()
        },
    )?;
    lift_observed_feature_details(&mut world, &feature_meta, &view_regions, views);
    world.validate()?;
    Ok(world)
}

/// Re-extract object/feature p-sets on a retained observed world using its
/// final place chronology. Region layout, materials, extents, contacts and
/// camera-derived support stay untouched; only features (and any new feature
/// materials they need inside the 256-material budget) are refreshed from the
/// same source frames. Each region/support keeps at most `per_support_cap`
/// strongest tracks after anchor dedup. Returns the refreshed feature count.
pub fn refresh_observed_world_features(
    world: &mut ObservedWorld,
    frames: &[RoomFrame],
    frame_masks: &[Option<Vec<bool>>],
    per_support_cap: usize,
) -> Result<usize, String> {
    if frames.len() != world.frame_count || world.chronology.len() != frames.len() {
        return Err("observed feature refresh: frame count does not match world chronology".into());
    }
    if world.regions.is_empty() || per_support_cap == 0 {
        return Err("observed feature refresh: world has no regions or zero cap".into());
    }
    let mut valid: Vec<ValidFrame> = Vec::new();
    for (index, frame) in frames.iter().enumerate() {
        if world.chronology[index] == u16::MAX {
            continue;
        }
        let Some((x0, x1, y0, y1)) = world_bounds(frame) else {
            continue;
        };
        valid.push(ValidFrame { index, x0, x1, y0, y1 });
    }
    if valid.is_empty() {
        return Err("observed feature refresh: no valid frames".into());
    }
    let n_regions = world.regions.len();
    let slot_room: Vec<usize> = valid
        .iter()
        .map(|item| (world.chronology[item.index] as usize).min(n_regions - 1))
        .collect();
    let mut global_floor: [BinStat; QUANT_BINS] = std::array::from_fn(|_| BinStat::new());
    let mut global_ceil: [BinStat; QUANT_BINS] = std::array::from_fn(|_| BinStat::new());
    let appearance = AppearanceConfig::default();
    for (slot, item) in valid.iter().enumerate() {
        let frame = &frames[item.index];
        let mask = frame_masks.get(item.index).and_then(|mask| mask.as_deref());
        let h = item.y1 - item.y0;
        let floor_y0 = item.y0 + (h * 88) / 100;
        let ceil_y1 = item.y0 + (h * 10) / 100;
        add_band(frame, item.x0, item.x1, floor_y0, item.y1, &mut global_floor, mask);
        add_band(
            frame,
            item.x0,
            item.x1,
            item.y0,
            ceil_y1.max(item.y0 + 1),
            &mut global_ceil,
            mask,
        );
        let _ = slot;
    }
    let global_floor_colour = sorted_bins(&global_floor)
        .first()
        .map(|i| global_floor[*i].mean())
        .unwrap_or([110.0; 3]);
    let global_ceil_colour = sorted_bins(&global_ceil)
        .first()
        .map(|i| global_ceil[*i].mean())
        .unwrap_or([55.0; 3]);
    let mut pending: Vec<FeatureDraft> = Vec::new();
    for room_index in 0..n_regions {
        let cluster: Vec<usize> = slot_room
            .iter()
            .enumerate()
            .filter(|(_, room)| **room == room_index)
            .map(|(slot, _)| slot)
            .collect();
        if cluster.is_empty() {
            continue;
        }
        let mut wall_bins: [BinStat; QUANT_BINS] = std::array::from_fn(|_| BinStat::new());
        let mut floor_bins: [BinStat; QUANT_BINS] = std::array::from_fn(|_| BinStat::new());
        let mut ceil_bins: [BinStat; QUANT_BINS] = std::array::from_fn(|_| BinStat::new());
        for &slot in &cluster {
            let item = &valid[slot];
            let frame = &frames[item.index];
            let mask = frame_masks.get(item.index).and_then(|mask| mask.as_deref());
            let (wall_y0, wall_y1) = support_band_range(item, appearance.wall_band);
            let (floor_y0, floor_y1) = support_band_range(item, appearance.floor_band);
            let (ceil_y0, ceil_y1) = support_band_range(item, appearance.ceiling_band);
            add_band(frame, item.x0, item.x1, wall_y0, wall_y1, &mut wall_bins, mask);
            add_band(frame, item.x0, item.x1, floor_y0, floor_y1, &mut floor_bins, mask);
            add_band(frame, item.x0, item.x1, ceil_y0, ceil_y1, &mut ceil_bins, mask);
        }
        let wall_surface_colour = sorted_bins(&wall_bins)
            .first()
            .map(|i| wall_bins[*i].mean())
            .unwrap_or([110.0; 3]);
        let floor_colour = sorted_bins(&floor_bins)
            .first()
            .map(|i| floor_bins[*i].mean())
            .unwrap_or(global_floor_colour);
        let ceil_colour = sorted_bins(&ceil_bins)
            .first()
            .map(|i| ceil_bins[*i].mean())
            .unwrap_or(global_ceil_colour);
        pending.extend(extract_support_feature_drafts(
            &cluster,
            &valid,
            frames,
            frame_masks,
            room_index,
            1,
            wall_surface_colour,
            global_floor_colour,
            global_ceil_colour,
        ));
        pending.extend(extract_support_feature_drafts(
            &cluster,
            &valid,
            frames,
            frame_masks,
            room_index,
            0,
            floor_colour,
            global_floor_colour,
            global_ceil_colour,
        ));
        pending.extend(extract_support_feature_drafts(
            &cluster,
            &valid,
            frames,
            frame_masks,
            room_index,
            2,
            ceil_colour,
            global_floor_colour,
            global_ceil_colour,
        ));
    }
    if frame_masks.iter().any(|mask| {
        mask.as_ref()
            .is_some_and(|pixels| pixels.iter().any(|v| *v))
    }) {
        pending.extend(extract_mask_process_drafts(
            &valid,
            frames,
            frame_masks,
            &slot_room,
        ));
    }
    let pending = dedup_feature_drafts(pending);
    let mut ranked = pending;
    ranked.sort_by(|a, b| {
        let sa = a.weight * (0.5 + a.confidence);
        let sb = b.weight * (0.5 + b.confidence);
        sb.total_cmp(&sa)
            .then_with(|| a.region_index.cmp(&b.region_index))
            .then_with(|| a.support.cmp(&b.support))
            .then_with(|| a.anchor[0].total_cmp(&b.anchor[0]))
            .then_with(|| a.anchor[1].total_cmp(&b.anchor[1]))
    });
    let mut counts: std::collections::BTreeMap<(usize, u16), usize> =
        std::collections::BTreeMap::new();
    let mut kept: Vec<FeatureDraft> = Vec::new();
    for draft in ranked {
        let entry = counts
            .entry((draft.region_index, draft.support))
            .or_insert(0);
        if *entry >= per_support_cap {
            continue;
        }
        *entry += 1;
        kept.push(draft);
    }
    kept.sort_by(|a, b| {
        a.region_index
            .cmp(&b.region_index)
            .then_with(|| a.support.cmp(&b.support))
            .then_with(|| {
                let sa = a.weight * (0.5 + a.confidence);
                let sb = b.weight * (0.5 + b.confidence);
                sb.total_cmp(&sa)
            })
            .then_with(|| a.anchor[0].total_cmp(&b.anchor[0]))
            .then_with(|| a.anchor[1].total_cmp(&b.anchor[1]))
    });
    let mut features: Vec<ObservedFeature> = Vec::with_capacity(kept.len());
    let mut appended_materials = 0usize;
    for draft in kept {
        let mut candidate_material = material_from_radiance(draft.colour_raw, draft.weight);
        candidate_material.form = draft.form;
        candidate_material.roughness = draft.spatial_form.roughness;
        let matching_existing = world.materials.iter().enumerate().position(|(idx, candidate)| {
            let appearance = candidate.appearance.as_ref();
            let stats = appearance.map(|a| a.spatial_form).unwrap_or_default();
            let emission = appearance.map(|a| a.emission).unwrap_or(0.0);
            let band_diff: f32 = (0..4)
                .map(|i| (stats.band_energy[i] - draft.spatial_form.band_energy[i]).abs())
                .sum();
            candidate.form == candidate_material.form
                && (0..3).all(|c| (candidate.albedo[c] - candidate_material.albedo[c]).abs() <= 0.04)
                && (candidate.roughness - candidate_material.roughness).abs() <= 0.04
                && (draft.emission > 0.0) == (emission > 0.0)
                && band_diff <= 0.25
                && (stats.edge_density - draft.spatial_form.edge_density).abs() <= 0.08
                && (stats.contrast - draft.spatial_form.contrast).abs() <= 0.12
                && idx < MAX_SEED_MATERIALS
        });
        let material = if let Some(index) = matching_existing {
            index as u16
        } else if world.materials.len() < MAX_SEED_MATERIALS {
            let index = world.materials.len();
            let coverage = draft.weight.clamp(0.0, 1.0);
            let confidence = draft.confidence.clamp(0.0, 1.0);
            let material = ObservedMaterial::from_seed(candidate_material, draft.pixel_count.max(1))
                .with_appearance(MaterialAppearance {
                    metallic: 0.0,
                    emission: draft.emission,
                    spatial_form: draft.spatial_form,
                    coverage,
                    confidence,
                    provenance: observed_evidence_provenance(),
                    appearance: AppearanceRecord::observed_reflectance(
                        coverage,
                        index.min(u16::MAX as usize) as u16,
                    ),
                    prior_spatial_form: None,
                    order: Default::default(),
                });
            world.materials.push(material);
            appended_materials += 1;
            index as u16
        } else {
            let mut best = 0u16;
            let mut best_d = f32::INFINITY;
            let want_em = draft.emission > 0.0;
            for (candidate, m) in world.materials.iter().enumerate() {
                let cand_em = m.appearance.as_ref().map(|a| a.emission).unwrap_or(0.0);
                let penalty = if (cand_em > 0.0) == want_em { 0.0 } else { 10.0 };
                let d = penalty
                    + (0..3)
                        .map(|c| (m.albedo[c] - candidate_material.albedo[c]).powi(2))
                        .sum::<f32>();
                if d < best_d {
                    best_d = d;
                    best = candidate as u16;
                }
            }
            best
        };
        features.push(ObservedFeature {
            region: draft.region_index as u16,
            support: draft.support,
            material,
            anchor: draft.anchor,
            half_extent: draft.half_extent,
            emission: draft.emission,
            weight: draft.weight,
            support_count: draft.pixel_count.max(1),
            confidence: draft.confidence.clamp(0.0, 1.0),
            provenance: draft.provenance,
            object: Some(draft.object),
            track: draft.track,
        });
    }
    if appended_materials > 0 {
        world.merge_policy.requested = world
            .merge_policy
            .requested
            .saturating_add(appended_materials);
        world.merge_policy.retained = world
            .merge_policy
            .retained
            .saturating_add(appended_materials);
    }
    world.features = features;
    for (room_index, region) in world.regions.iter_mut().enumerate() {
        let mut counts = [0usize; 3];
        let mut max_emission = 0.0f32;
        let mut refs: Vec<u16> = Vec::new();
        for (index, feature) in world.features.iter().enumerate() {
            if feature.region as usize != room_index {
                continue;
            }
            let surface_owned = feature.object.as_ref().is_none_or(|object| {
                !object.observer_attached && object.attachment == ObjectAttachment::Surface
            });
            max_emission = max_emission.max(feature.emission.max(0.0));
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
    world.validate()?;
    Ok(world.features.len())
}

const RECTIFIED_MOTIF_MIN_FILL: f32 = 0.25;
const RECTIFIED_MOTIF_MIN_CONTRAST: f32 = 0.06;

/// Measure one compact symbolic motif order from pose/depth-rectified support
/// samples. The grid stores classes (void/mortar/face/edge) and quantized
/// relative tone; the harmonic basis stores phase/orientation plus low-order
/// amplitudes. No source pixels are retained.
#[allow(clippy::too_many_arguments)]
fn measure_rectified_motif_order(
    samples: &[[f32; 3]],
    colors: &[[u8; 3]],
    centroid: [f32; 3],
    tu: [f32; 3],
    tv: [f32; 3],
    u_lo: f32,
    u_hi: f32,
    v_lo: f32,
    v_hi: f32,
    plane_confidence: f32,
) -> Option<([f32; 8], [[u8; 8]; 8], [f32; 4])> {
    if samples.len() < 32 || samples.len() != colors.len() {
        return None;
    }
    let du = u_hi - u_lo;
    let dv = v_hi - v_lo;
    if !du.is_finite() || !dv.is_finite() || du <= 1.0e-4 || dv <= 1.0e-4 {
        return None;
    }
    let mut sums = [[[0.0f64; 3]; 8]; 8];
    let mut counts = [[0u32; 8]; 8];
    for (p, rgb) in samples.iter().zip(colors.iter()) {
        let d = [
            p[0] - centroid[0],
            p[1] - centroid[1],
            p[2] - centroid[2],
        ];
        let u = d[0] * tu[0] + d[1] * tu[1] + d[2] * tu[2];
        let v = d[0] * tv[0] + d[1] * tv[1] + d[2] * tv[2];
        if !u.is_finite() || !v.is_finite() {
            continue;
        }
        let fx = ((u - u_lo) / du).clamp(0.0, 1.0 - 1.0e-6);
        let fy = ((v - v_lo) / dv).clamp(0.0, 1.0 - 1.0e-6);
        let x = ((fx * APPEARANCE_ORDER_GRID_SIDE as f32) as usize)
            .min(APPEARANCE_ORDER_GRID_SIDE - 1);
        let y = ((fy * APPEARANCE_ORDER_GRID_SIDE as f32) as usize)
            .min(APPEARANCE_ORDER_GRID_SIDE - 1);
        for channel in 0..3 {
            sums[y][x][channel] += rgb[channel] as f64 / 255.0;
        }
        counts[y][x] += 1;
    }
    let filled_count = counts.iter().flatten().filter(|count| **count > 0).count();
    let fill = filled_count as f32 / (APPEARANCE_ORDER_GRID_SIDE * APPEARANCE_ORDER_GRID_SIDE) as f32;
    if fill < RECTIFIED_MOTIF_MIN_FILL {
        return None;
    }
    let mut luma = [[-1.0f32; 8]; 8];
    let mut values = Vec::with_capacity(filled_count);
    let mut mean_luma = 0.0f64;
    for y in 0..8 {
        for x in 0..8 {
            let count = counts[y][x];
            if count == 0 {
                continue;
            }
            let inv = 1.0 / count as f64;
            let r = sums[y][x][0] * inv;
            let g = sums[y][x][1] * inv;
            let b = sums[y][x][2] * inv;
            let l = (0.2126 * r + 0.7152 * g + 0.0722 * b) as f32;
            luma[y][x] = l;
            values.push(l);
            mean_luma += l as f64;
        }
    }
    values.sort_by(|a, b| a.total_cmp(b));
    let quantile = |q: f32| -> f32 {
        let index = ((values.len().saturating_sub(1) as f32) * q).round() as usize;
        values[index.min(values.len() - 1)]
    };
    let lo = quantile(0.05);
    let hi = quantile(0.95);
    let span = (hi - lo).max(1.0e-4);
    let mean = (mean_luma / values.len() as f64) as f32;
    let tone_contrast = ((hi - lo) / mean.max(1.0e-3)).clamp(0.0, 1.0);
    if tone_contrast < RECTIFIED_MOTIF_MIN_CONTRAST {
        return None;
    }
    let mut norm = [[-1.0f32; 8]; 8];
    for y in 0..8 {
        for x in 0..8 {
            if counts[y][x] > 0 {
                norm[y][x] = ((luma[y][x] - lo) / span).clamp(0.0, 1.0);
            }
        }
    }
    let dark_cut = quantile(0.18);
    let mut gradient = [[0.0f32; 8]; 8];
    let mut grad_values = Vec::with_capacity(filled_count);
    for y in 0..8 {
        for x in 0..8 {
            if counts[y][x] == 0 {
                continue;
            }
            let mut sum = 0.0f32;
            let mut n = 0u32;
            let neighbors = [
                (x.wrapping_sub(1), y),
                (x + 1, y),
                (x, y.wrapping_sub(1)),
                (x, y + 1),
            ];
            for (nx, ny) in neighbors {
                if nx < 8 && ny < 8 && counts[ny][nx] > 0 {
                    sum += (norm[y][x] - norm[ny][nx]).abs();
                    n += 1;
                }
            }
            let g = if n > 0 { sum / n as f32 } else { 0.0 };
            gradient[y][x] = g;
            grad_values.push(g);
        }
    }
    grad_values.sort_by(|a, b| a.total_cmp(b));
    let grad_cut = if grad_values.is_empty() {
        0.0
    } else {
        grad_values[((grad_values.len() - 1) as f32 * 0.75).round() as usize]
    };
    let mut grid = [[0u8; 8]; 8];
    let mut mean_norm = 0.0f64;
    for y in 0..8 {
        for x in 0..8 {
            if counts[y][x] == 0 {
                continue;
            }
            mean_norm += norm[y][x] as f64;
            let class = if luma[y][x] <= dark_cut {
                APPEARANCE_ORDER_CLASS_MORTAR
            } else if gradient[y][x] > grad_cut.max(0.02) {
                APPEARANCE_ORDER_CLASS_EDGE
            } else {
                APPEARANCE_ORDER_CLASS_FACE
            };
            let tone = (norm[y][x] * 15.0).round().clamp(0.0, 15.0) as u8;
            grid[y][x] = appearance_order_grid_cell(class, tone);
        }
    }
    mean_norm /= values.len() as f64;
    let tau = std::f64::consts::TAU;
    let (mut cu, mut su, mut cv, mut sv) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    let (mut cd, mut sd, mut cf, mut sf) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    let (mut jxx, mut jyy, mut jxy) = (0.0f64, 0.0f64, 0.0f64);
    for y in 0..8 {
        for x in 0..8 {
            if counts[y][x] == 0 {
                continue;
            }
            let u = (x as f64 + 0.5) / 8.0;
            let v = (y as f64 + 0.5) / 8.0;
            let d = norm[y][x] as f64 - mean_norm;
            cu += d * (tau * u).cos();
            su += d * (tau * u).sin();
            cv += d * (tau * v).cos();
            sv += d * (tau * v).sin();
            cd += d * (tau * (u + v)).cos();
            sd += d * (tau * (u + v)).sin();
            let fine_u = 2.0 * tau * u;
            let fine_v = 2.0 * tau * v;
            cf += d * 0.5 * (fine_u.cos() + fine_v.cos());
            sf += d * 0.5 * (fine_u.sin() + fine_v.sin());
            let mut gx = 0.0f64;
            let mut gy = 0.0f64;
            if x > 0 && x + 1 < 8 && counts[y][x - 1] > 0 && counts[y][x + 1] > 0 {
                gx = (norm[y][x + 1] - norm[y][x - 1]) as f64 * 0.5;
            }
            if y > 0 && y + 1 < 8 && counts[y - 1][x] > 0 && counts[y + 1][x] > 0 {
                gy = (norm[y + 1][x] - norm[y - 1][x]) as f64 * 0.5;
            }
            jxx += gx * gx;
            jyy += gy * gy;
            jxy += gx * gy;
        }
    }
    let n = values.len() as f64;
    let amp_u = (cu * cu + su * su).sqrt() / n;
    let amp_v = (cv * cv + sv * sv).sqrt() / n;
    let amp_d = (cd * cd + sd * sd).sqrt() / n;
    let amp_f = (cf * cf + sf * sf).sqrt() / n;
    let phase = |sin: f64, cos: f64, amp: f64| -> f32 {
        if amp < 0.02 {
            0.0
        } else {
            (sin.atan2(cos).rem_euclid(tau) / tau) as f32
        }
    };
    let trace = jxx + jyy;
    let anisotropy = ((jxx - jyy).powi(2) + 4.0 * jxy * jxy).sqrt();
    let (cos2, sin2, orientation_strength) =
        if trace > 1.0e-12 && anisotropy > 1.0e-12 {
            (
                ((jxx - jyy) / anisotropy) as f32,
                ((2.0 * jxy) / anisotropy) as f32,
                (anisotropy / trace).clamp(0.0, 1.0) as f32,
            )
        } else {
            (0.0, 0.0, 0.0)
        };
    let harmonics = [
        phase(su, cu, amp_u),
        phase(sv, cv, amp_v),
        cos2.clamp(-1.0, 1.0),
        sin2.clamp(-1.0, 1.0),
        amp_u.clamp(0.0, 1.0) as f32,
        amp_v.clamp(0.0, 1.0) as f32,
        amp_d.clamp(0.0, 1.0) as f32,
        amp_f.clamp(0.0, 1.0) as f32,
    ];
    let grid_meta = [
        fill.clamp(0.0, 1.0),
        plane_confidence.clamp(0.0, 1.0),
        tone_contrast.clamp(0.0, 1.0),
        orientation_strength.clamp(0.0, 1.0),
    ];
    Some((harmonics, grid, grid_meta))
}

fn dominant_wall_inliers(samples: &[[f32; 3]]) -> Vec<usize> {
    if samples.len() < 8 {
        return (0..samples.len()).collect();
    }
    let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    for p in samples {
        for axis in 0..3 {
            lo[axis] = lo[axis].min(p[axis]);
            hi[axis] = hi[axis].max(p[axis]);
        }
    }
    let extent = ((hi[0] - lo[0]).powi(2)
        + (hi[1] - lo[1]).powi(2)
        + (hi[2] - lo[2]).powi(2))
    .sqrt();
    let tolerance = (extent * 0.02).clamp(0.05, 0.5);
    let stride = (samples.len() / 256).max(1);
    let reps: Vec<usize> = (0..samples.len()).step_by(stride).take(256).collect();
    if reps.len() < 3 {
        return (0..samples.len()).collect();
    }
    let mut state: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut next = |bound: usize| -> usize {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((state >> 33) as usize) % bound
    };
    let mut best: Option<(usize, f32, [f32; 3], f32)> = None;
    for _ in 0..512 {
        let i = next(reps.len());
        let mut j = next(reps.len());
        while j == i {
            j = next(reps.len());
        }
        let mut k = next(reps.len());
        while k == i || k == j {
            k = next(reps.len());
        }
        let a = samples[reps[i]];
        let b = samples[reps[j]];
        let c = samples[reps[k]];
        let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let normal = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let len = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
        if len <= 1.0e-4 {
            continue;
        }
        let normal = [normal[0] / len, normal[1] / len, normal[2] / len];
        if normal[1].abs() > 0.5 {
            continue;
        }
        let offset = -(normal[0] * a[0] + normal[1] * a[1] + normal[2] * a[2]);
        let mut count = 0usize;
        let mut residual = 0.0f32;
        for &index in &reps {
            let p = samples[index];
            let d = (normal[0] * p[0] + normal[1] * p[1] + normal[2] * p[2] + offset).abs();
            if d <= tolerance {
                count += 1;
                residual += d;
            }
        }
        if count < 3 {
            continue;
        }
        let mean_residual = residual / count as f32;
        if best.is_none_or(|(best_count, best_residual, ..)| {
            count > best_count || (count == best_count && mean_residual < best_residual)
        }) {
            best = Some((count, mean_residual, normal, offset));
        }
    }
    if let Some((_, _, normal, offset)) = best {
        let inliers: Vec<usize> = (0..samples.len())
            .filter(|&index| {
                let p = samples[index];
                (normal[0] * p[0] + normal[1] * p[1] + normal[2] * p[2] + offset).abs()
                    <= tolerance * 1.5
            })
            .collect();
        if inliers.len() >= 8 {
            return inliers;
        }
    }
    (0..samples.len()).collect()
}

fn attach_observer_support(
    world: &mut ObservedWorld,
    view_regions: &[usize],
    views: &[ObserverView],
) {
    if views.is_empty() || world.regions.is_empty() || view_regions.len() != views.len() {
        return;
    }
    let region_count = world.regions.len();
    let mut points: Vec<[Vec<[f32; 3]>; 3]> = (0..region_count)
        .map(|_| [Vec::new(), Vec::new(), Vec::new()])
        .collect();
    let mut colors: Vec<[Vec<[u8; 3]>; 3]> = (0..region_count)
        .map(|_| [Vec::new(), Vec::new(), Vec::new()])
        .collect();
    let mut camera_centers: Vec<Vec<[f64; 3]>> = vec![Vec::new(); region_count];
    let mut top_depth_total: Vec<u64> = vec![0; region_count];
    let mut top_depth_unbounded: Vec<u64> = vec![0; region_count];
    let mut radiance_rgb = vec![[[0.0f64; 3]; 3]; region_count];
    let mut radiance_luma = vec![[0.0f64; 3]; region_count];
    let mut radiance_luma2 = vec![[0.0f64; 3]; region_count];
    let mut radiance_count = vec![[0u64; 3]; region_count];
    const SKY_MIN_UNBOUNDED_FRACTION: f32 = 0.05;
    for (view_index, view) in views.iter().enumerate() {
        let (Some(pose), Some(depth)) = (view.pose, view.depth.as_ref()) else {
            continue;
        };
        let width = view.frame.width;
        let height = view.frame.height;
        if width == 0
            || height == 0
            || depth.len() != width * height
            || !pose.fx.is_finite()
            || !pose.fy.is_finite()
            || pose.fx <= 0.0
            || pose.fy <= 0.0
        {
            continue;
        }
        // Depth is evidence only when it carries relative structure; a flat
        // depth field (planar/raycast capture) stays honestly planar-labelled.
        let mut depth_sum = 0.0f64;
        let mut depth_sum2 = 0.0f64;
        let mut depth_count = 0u64;
        for &value in depth {
            if value.is_finite() && value > 0.05 && value < 250.0 {
                depth_sum += value as f64;
                depth_sum2 += (value as f64) * (value as f64);
                depth_count += 1;
            }
        }
        if depth_count < 64 {
            continue;
        }
        let mean = depth_sum / depth_count as f64;
        let variance = (depth_sum2 / depth_count as f64 - mean * mean).max(0.0);
        if mean <= 1.0e-6 || variance.sqrt() / mean < 0.05 {
            continue;
        }
        let Some((x0, x1, y0, y1)) = world_bounds(&view.frame) else {
            continue;
        };
        let mask = view.mask.as_deref();
        let Some(&region_index) = view_regions.get(view_index) else {
            continue;
        };
        if region_index >= region_count {
            continue;
        }
        let h = y1 - y0;
        let ceil_max = y0 + (h * 10) / 100;
        let wall_y0 = y0 + (h * 30) / 100;
        let wall_y1 = y0 + (h * 70) / 100;
        let floor_y0 = y0 + (h * 88) / 100;
        let rotation = &pose.world_to_camera;
        for y in (y0..y1).step_by(3) {
            for x in (x0..x1).step_by(3) {
                if pixel_excluded(mask, width, x, y) {
                    continue;
                }
                let support = if y < ceil_max {
                    2usize
                } else if y >= wall_y0 && y < wall_y1 {
                    1usize
                } else if y >= floor_y0 {
                    0usize
                } else {
                    continue;
                };
                let d = depth[y * width + x];
                if !d.is_finite() || d <= 0.05 {
                    continue;
                }
                if support == 2 {
                    top_depth_total[region_index] += 1;
                    if d > SKY_UNBOUNDED_DEPTH_M {
                        top_depth_unbounded[region_index] += 1;
                    }
                }
                if d > 250.0 {
                    continue;
                }
                let xc = (x as f32 + 0.5 - pose.cx) / pose.fx;
                let yc = (y as f32 + 0.5 - pose.cy) / pose.fy;
                let pc = [xc * d, yc * d, d];
                let p = [
                    pose.center[0]
                        + rotation[0][0] * pc[0]
                        + rotation[1][0] * pc[1]
                        + rotation[2][0] * pc[2],
                    pose.center[1]
                        + rotation[0][1] * pc[0]
                        + rotation[1][1] * pc[1]
                        + rotation[2][1] * pc[2],
                    pose.center[2]
                        + rotation[0][2] * pc[0]
                        + rotation[1][2] * pc[1]
                        + rotation[2][2] * pc[2],
                ];
                if !p.iter().all(|value| value.is_finite()) {
                    continue;
                }
                let rgb = view.frame.at(x, y);
                let r = rgb[0] as f64 / 255.0;
                let g = rgb[1] as f64 / 255.0;
                let b = rgb[2] as f64 / 255.0;
                let l = 0.2126 * r + 0.7152 * g + 0.0722 * b;
                let accum = &mut radiance_rgb[region_index][support];
                accum[0] += r;
                accum[1] += g;
                accum[2] += b;
                radiance_luma[region_index][support] += l;
                radiance_luma2[region_index][support] += l * l;
                radiance_count[region_index][support] += 1;
                if points[region_index][support].len() < 4096 {
                    points[region_index][support].push(p);
                    colors[region_index][support].push(rgb);
                }
                if camera_centers[region_index].len() < 64 {
                    camera_centers[region_index].push([
                        pose.center[0] as f64,
                        pose.center[1] as f64,
                        pose.center[2] as f64,
                    ]);
                }
            }
        }
    }
    let mut patched = 0usize;
    let mut rectified_updates: Vec<(usize, [f32; 8], [[u8; 8]; 8], [f32; 4])> = Vec::new();
    for region_index in 0..region_count {
        let support_materials = world.regions[region_index]
            .support
            .as_ref()
            .map(|support| support.support_materials)
            .unwrap_or([
                world.regions[region_index].materials[2],
                world.regions[region_index].materials[0],
                world.regions[region_index].materials[3],
            ]);
        let mut patches = Vec::new();
        let mut floor_level = None;
        let mut ceiling_level = None;
        let mut wall_normal = None;
        for support in 0..3usize {
            let samples = &points[region_index][support];
            if samples.len() < 8 {
                continue;
            }
            let sample_colors = &colors[region_index][support];
            let wall_indices = (support == 1).then(|| dominant_wall_inliers(samples));
            let plane_points: Vec<[f32; 3]> = match &wall_indices {
                Some(indices) if indices.len() >= 8 => {
                    indices.iter().map(|&index| samples[index]).collect()
                }
                _ => samples.clone(),
            };
            let plane_colors: Vec<[u8; 3]> = match &wall_indices {
                Some(indices) if indices.len() >= 8 => {
                    indices.iter().map(|&index| sample_colors[index]).collect()
                }
                _ => sample_colors.clone(),
            };
            let hint = if support == 1 {
                [0.0, 0.0, 1.0]
            } else {
                [0.0, 1.0, 0.0]
            };
            let Some((mut normal, _, centroid)) =
                crate::plane_fit::fit_plane_positions(&plane_points, Some(hint))
            else {
                continue;
            };
            if support == 1 {
                // A wall band can span multiple walls; constrain the measured
                // wall to the horizontal-normal vertical mode.
                let (mut cxx, mut cxz, mut czz) = (0.0f64, 0.0f64, 0.0f64);
                for p in &plane_points {
                    let dx = p[0] as f64 - centroid[0] as f64;
                    let dz = p[2] as f64 - centroid[2] as f64;
                    cxx += dx * dx;
                    cxz += dx * dz;
                    czz += dz * dz;
                }
                if cxx + czz > 1.0e-6 {
                    let theta = 0.5 * (2.0 * cxz).atan2(cxx - czz);
                    normal = [-(theta.sin() as f32), 0.0, theta.cos() as f32];
                }
            }
            if support == 0 && normal[1] < 0.0 {
                normal = [-normal[0], -normal[1], -normal[2]];
            }
            if support == 2 && normal[1] > 0.0 {
                normal = [-normal[0], -normal[1], -normal[2]];
            }
            if support == 1 && !camera_centers[region_index].is_empty() {
                let count = camera_centers[region_index].len() as f64;
                let mut mean = [0.0f32; 3];
                for center in &camera_centers[region_index] {
                    for axis in 0..3 {
                        mean[axis] += center[axis] as f32 / count as f32;
                    }
                }
                let toward = [
                    mean[0] - centroid[0],
                    mean[1] - centroid[1],
                    mean[2] - centroid[2],
                ];
                if normal[0] * toward[0] + normal[1] * toward[1] + normal[2] * toward[2] < 0.0 {
                    normal = [-normal[0], -normal[1], -normal[2]];
                }
            }
            let offset =
                -(normal[0] * centroid[0] + normal[1] * centroid[1] + normal[2] * centroid[2]);
            let rms = (plane_points
                .iter()
                .map(|p| {
                    let d = normal[0] * p[0] + normal[1] * p[1] + normal[2] * p[2] + offset;
                    d * d
                })
                .sum::<f32>()
                / plane_points.len() as f32)
                .sqrt();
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
            let (mut u_lo, mut u_hi, mut v_lo, mut v_hi) = (
                f32::INFINITY,
                f32::NEG_INFINITY,
                f32::INFINITY,
                f32::NEG_INFINITY,
            );
            for p in &plane_points {
                let d = [p[0] - centroid[0], p[1] - centroid[1], p[2] - centroid[2]];
                let u = d[0] * tu[0] + d[1] * tu[1] + d[2] * tu[2];
                let v = d[0] * tv[0] + d[1] * tv[1] + d[2] * tv[2];
                u_lo = u_lo.min(u);
                u_hi = u_hi.max(u);
                v_lo = v_lo.min(v);
                v_hi = v_hi.max(v);
            }
            let extent = [
                (0.5 * (u_hi - u_lo)).abs().max(0.05),
                (0.5 * (v_hi - v_lo)).abs().max(0.05),
            ];
            let coverage = (plane_points.len() as f32 / 256.0).clamp(0.0, 1.0);
            let confidence = ((plane_points.len() as f32 / (plane_points.len() as f32 + 32.0))
                * (1.0 / (1.0 + rms * 4.0)))
                .clamp(0.0, 1.0);
            if let Some((harmonics, grid, grid_meta)) = measure_rectified_motif_order(
                &plane_points,
                &plane_colors,
                centroid,
                tu,
                tv,
                u_lo,
                u_hi,
                v_lo,
                v_hi,
                confidence,
            ) {
                rectified_updates.push((
                    support_materials[support] as usize,
                    harmonics,
                    grid,
                    grid_meta,
                ));
            }
            let measured_radiance = if radiance_count[region_index][support] > 0 {
                let n = radiance_count[region_index][support] as f64;
                let rgb = radiance_rgb[region_index][support];
                let luma_mean = radiance_luma[region_index][support] / n;
                let luma_var =
                    (radiance_luma2[region_index][support] / n - luma_mean * luma_mean).max(0.0);
                Some(MeasuredRadiance {
                    mean_rgb: [
                        (rgb[0] / n).clamp(0.0, 1.0) as f32,
                        (rgb[1] / n).clamp(0.0, 1.0) as f32,
                        (rgb[2] / n).clamp(0.0, 1.0) as f32,
                    ],
                    luma_mean: luma_mean.clamp(0.0, 1.0) as f32,
                    luma_std: luma_var.sqrt() as f32,
                    samples: radiance_count[region_index][support].min(u32::MAX as u64) as u32,
                })
            } else {
                None
            };
            patches.push(SurfacePatch {
                support: support as u16,
                normal,
                center: Some(centroid),
                extent,
                material: support_materials[support],
                coverage,
                confidence,
                measured_radiance,
            });
            if support == 0 && normal[1].abs() > 0.7 {
                floor_level = Some(-offset / normal[1]);
            }
            if support == 2 && normal[1].abs() > 0.7 {
                ceiling_level = Some(-offset / normal[1]);
            }
            if support == 1 {
                wall_normal = Some(normal);
            }
        }
        if !patches.is_empty() {
            // Measured metric footprint proportion from the floor support
            // patch (major/minor extent ratio); area-preserving plan dims use
            // this instead of forcing every room to a square footprint.
            if let Some(floor_patch) = patches
                .iter()
                .find(|patch| patch.support == 0 && patch.normal[1].abs() > 0.7)
            {
                let lo = floor_patch.extent[0].min(floor_patch.extent[1]);
                let hi = floor_patch.extent[0].max(floor_patch.extent[1]);
                if lo.is_finite() && hi.is_finite() && lo > 0.05 && hi > 0.0 {
                    world.regions[region_index].aspect = (hi / lo).clamp(0.5, 2.5);
                }
            }
            if let Some(support) = world.regions[region_index].support.as_mut() {
                support.support_space = SupportSpace::Metric3D;
                support.surface_patches = patches;
                if let Some(normal) = wall_normal {
                    support.plane_family = normal;
                } else if let Some(first) = support.surface_patches.first() {
                    support.plane_family = first.normal;
                }
                if floor_level.is_some() {
                    support.floor_level = floor_level;
                }
                if ceiling_level.is_some() {
                    support.ceiling_level = ceiling_level;
                }
                // Depth-gated sky/ceiling classification: when Metric3D depth
                // covers the top band and virtually nothing reaches unbounded
                // sky range, treat it as a solid ceiling regardless of brightness.
                let mut bounded_sky_cap: Option<f32> = None;
                if top_depth_total[region_index] >= 32 {
                    let unbounded = top_depth_unbounded[region_index] as f32
                        / top_depth_total[region_index] as f32;
                    if unbounded < SKY_MIN_UNBOUNDED_FRACTION {
                        let bounded_openness = (unbounded / SKY_MIN_UNBOUNDED_FRACTION) * 0.45;
                        support.sky_openness = support.sky_openness.min(bounded_openness);
                        bounded_sky_cap = Some(bounded_openness);
                    } else {
                        // Actual unbounded overhead depth: measure the sky
                        // aperture share instead of inheriting screen heuristics.
                        support.sky_openness = unbounded.clamp(0.0, 1.0);
                    }
                }
                support.provenance = observed_evidence_provenance();
                if let Some(cap) = bounded_sky_cap {
                    world.regions[region_index].ceiling_openness =
                        world.regions[region_index].ceiling_openness.min(cap);
                }
            }
            patched += 1;
        }
    }
    for (material_index, harmonics, grid, grid_meta) in rectified_updates {
        let Some(material) = world.materials.get_mut(material_index) else {
            continue;
        };
        let Some(appearance) = material.appearance.as_mut() else {
            continue;
        };
        if appearance.order.is_identity() || appearance.order.structure[0] <= 0.0 {
            continue;
        }
        let existing_score =
            appearance.order.grid_meta[0] * appearance.order.grid_meta[1];
        let incoming_score = grid_meta[0] * grid_meta[1];
        if !appearance.order.has_grid() || incoming_score > existing_score + 1.0e-6 {
            appearance.order.harmonics = harmonics;
            appearance.order.grid = grid;
            appearance.order.grid_meta = grid_meta;
        }
    }
    if patched > 0 {
        let levels: Vec<Option<f32>> = world
            .regions
            .iter()
            .map(|region| region.support.as_ref().and_then(|s| s.floor_level))
            .collect();
        let normals: Vec<Option<[f32; 3]>> = world
            .regions
            .iter()
            .map(|region| match region.support.as_ref() {
                Some(support) if support.support_space == SupportSpace::Metric3D => {
                    Some(support.plane_family)
                }
                _ => None,
            })
            .collect();
        let skies: Vec<f32> = world
            .regions
            .iter()
            .map(|region| {
                region
                    .support
                    .as_ref()
                    .map(|support| support.sky_openness.clamp(0.0, 1.0))
                    .unwrap_or(0.0)
            })
            .collect();
        for contact in &mut world.contacts {
            let (a, b) = (contact.a as usize, contact.b as usize);
            if a >= levels.len() || b >= levels.len() {
                continue;
            }
            if let Some(relation) = contact.relation.as_mut() {
                if let (Some(na), Some(nb)) = (normals[a], normals[b]) {
                    let dot = (na[0] * nb[0] + na[1] * nb[1] + na[2] * nb[2]).clamp(-1.0, 1.0);
                    relation.dihedral = Some(dot.abs().clamp(0.0, 1.0).acos());
                }
                if let (Some(la), Some(lb)) = (levels[a], levels[b]) {
                    relation.level_delta = Some(lb - la);
                }
                if let Some(portal) = relation.portal.as_mut() {
                    // A portal is open-sky only when both sides have measured
                    // unbounded overhead depth; ceiling-band heuristics never
                    // open a portal.
                    let sky_a = skies.get(a).copied().unwrap_or(0.0);
                    let sky_b = skies.get(b).copied().unwrap_or(0.0);
                    portal.open_sky_share = if sky_a >= 0.5 && sky_b >= 0.5 {
                        0.5 * (sky_a + sky_b)
                    } else {
                        0.0
                    };
                }
            }
        }
    }
}

fn symmetric_eigen_3x3(mut a: [[f64; 3]; 3]) -> ([f64; 3], [[f64; 3]; 3]) {
    let mut v = [[1.0f64, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for _ in 0..32 {
        let (mut p, mut q, mut max_off) = (0usize, 1usize, 0.0f64);
        for i in 0..3 {
            for j in (i + 1)..3 {
                let value = a[i][j].abs();
                if value > max_off {
                    max_off = value;
                    p = i;
                    q = j;
                }
            }
        }
        if max_off < 1.0e-12 {
            break;
        }
        let theta = 0.5 * (2.0 * a[p][q]).atan2(a[q][q] - a[p][p]);
        let c = theta.cos();
        let s = theta.sin();
        for k in 0..3 {
            if k != p && k != q {
                let akp = a[k][p];
                let akq = a[k][q];
                a[k][p] = c * akp - s * akq;
                a[p][k] = a[k][p];
                a[k][q] = s * akp + c * akq;
                a[q][k] = a[k][q];
            }
        }
        let app = a[p][p];
        let aqq = a[q][q];
        let apq = a[p][q];
        a[p][p] = c * c * app - 2.0 * s * c * apq + s * s * aqq;
        a[q][q] = s * s * app + 2.0 * s * c * apq + c * c * aqq;
        a[p][q] = 0.0;
        a[q][p] = 0.0;
        for k in 0..3 {
            let vkp = v[k][p];
            let vkq = v[k][q];
            v[k][p] = c * vkp - s * vkq;
            v[k][q] = s * vkp + c * vkq;
        }
    }
    let mut pairs = [
        (a[0][0], [v[0][0], v[1][0], v[2][0]]),
        (a[1][1], [v[0][1], v[1][1], v[2][1]]),
        (a[2][2], [v[0][2], v[1][2], v[2][2]]),
    ];
    pairs.sort_by(|x, y| y.0.total_cmp(&x.0));
    (
        [pairs[0].0, pairs[1].0, pairs[2].0],
        [pairs[0].1, pairs[1].1, pairs[2].1],
    )
}

/// Lift world-space object detail (3D anchor/orientation/extent/depth/relief)
/// only for Metric3D regions backed by pose+depth evidence. Planar regions
/// keep their 3D fields honestly `None`.
fn lift_observed_feature_details(
    world: &mut ObservedWorld,
    drafts: &[FeatureDraft],
    view_regions: &[usize],
    views: &[ObserverView],
) {
    if views.is_empty()
        || drafts.len() != world.features.len()
        || world.regions.is_empty()
        || view_regions.len() != views.len()
    {
        return;
    }
    let mut samples: Vec<Vec<([f32; 3], f32)>> = vec![Vec::new(); world.features.len()];
    for (view_index, view) in views.iter().enumerate() {
        let (Some(pose), Some(depth)) = (view.pose, view.depth.as_ref()) else {
            continue;
        };
        let width = view.frame.width;
        let height = view.frame.height;
        if width == 0
            || height == 0
            || depth.len() != width * height
            || !pose.fx.is_finite()
            || !pose.fy.is_finite()
            || pose.fx <= 0.0
            || pose.fy <= 0.0
        {
            continue;
        }
        let mut depth_sum = 0.0f64;
        let mut depth_sum2 = 0.0f64;
        let mut depth_count = 0u64;
        for &value in depth {
            if value.is_finite() && value > 0.05 && value < 250.0 {
                depth_sum += value as f64;
                depth_sum2 += (value as f64) * (value as f64);
                depth_count += 1;
            }
        }
        if depth_count < 64 {
            continue;
        }
        let mean = depth_sum / depth_count as f64;
        let variance = (depth_sum2 / depth_count as f64 - mean * mean).max(0.0);
        if mean <= 1.0e-6 || variance.sqrt() / mean < 0.05 {
            continue;
        }
        let Some((x0, x1, y0, y1)) = world_bounds(&view.frame) else {
            continue;
        };
        let mask = view.mask.as_deref();
        let Some(&region_index) = view_regions.get(view_index) else {
            continue;
        };
        if region_index >= world.regions.len() {
            continue;
        }
        let is_metric = world
            .regions
            .get(region_index)
            .and_then(|region| region.support.as_ref())
            .is_some_and(|support| support.support_space == SupportSpace::Metric3D);
        if !is_metric {
            continue;
        }
        let w = x1 - x0;
        let h = y1 - y0;
        let rotation = &pose.world_to_camera;
        for (fi, draft) in drafts.iter().enumerate() {
            if draft.region_index != region_index
                || draft.object.observer_attached
                || draft.object.attachment != ObjectAttachment::Surface
            {
                continue;
            }
            let Some((center, half)) = draft.lift_bbox else {
                continue;
            };
            if samples[fi].len() >= 2048 {
                continue;
            }
            let cx = x0 as f32 + center[0] * w as f32;
            let cy = y0 as f32 + center[1] * h as f32;
            let hx = half[0] * w as f32;
            let hy = half[1] * h as f32;
            let px0 = ((cx - hx).floor().max(x0 as f32)) as usize;
            let px1 = ((cx + hx).ceil().min(x1 as f32)) as usize;
            let py0 = ((cy - hy).floor().max(y0 as f32)) as usize;
            let py1 = ((cy + hy).ceil().min(y1 as f32)) as usize;
            'rows: for y in py0..py1.min(y1) {
                for x in px0..px1.min(x1) {
                    if samples[fi].len() >= 2048 {
                        break 'rows;
                    }
                    if pixel_excluded(mask, width, x, y) {
                        continue;
                    }
                    let d = depth[y * width + x];
                    if !d.is_finite() || d <= 0.05 || d > 250.0 {
                        continue;
                    }
                    let xc = (x as f32 + 0.5 - pose.cx) / pose.fx;
                    let yc = (y as f32 + 0.5 - pose.cy) / pose.fy;
                    let pc = [xc * d, yc * d, d];
                    let p = [
                        pose.center[0]
                            + rotation[0][0] * pc[0]
                            + rotation[1][0] * pc[1]
                            + rotation[2][0] * pc[2],
                        pose.center[1]
                            + rotation[0][1] * pc[0]
                            + rotation[1][1] * pc[1]
                            + rotation[2][1] * pc[2],
                        pose.center[2]
                            + rotation[0][2] * pc[0]
                            + rotation[1][2] * pc[1]
                            + rotation[2][2] * pc[2],
                    ];
                    if p.iter().all(|value| value.is_finite()) {
                        samples[fi].push((p, d));
                    }
                }
            }
        }
    }
    for (fi, points) in samples.into_iter().enumerate() {
        if points.len() < 6 {
            continue;
        }
        let Some(object) = world
            .features
            .get_mut(fi)
            .and_then(|feature| feature.object.as_mut())
        else {
            continue;
        };
        let n = points.len() as f64;
        let mut centroid = [0.0f64; 3];
        let mut depth_sum = 0.0f64;
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        for &(p, d) in &points {
            for axis in 0..3 {
                centroid[axis] += p[axis] as f64;
                min[axis] = min[axis].min(p[axis]);
                max[axis] = max[axis].max(p[axis]);
            }
            depth_sum += d as f64;
        }
        for value in &mut centroid {
            *value /= n;
        }
        let mut cov = [[0.0f64; 3]; 3];
        for &(p, _) in &points {
            let d = [
                p[0] as f64 - centroid[0],
                p[1] as f64 - centroid[1],
                p[2] as f64 - centroid[2],
            ];
            for i in 0..3 {
                for j in 0..3 {
                    cov[i][j] += d[i] * d[j];
                }
            }
        }
        for i in 0..3 {
            for j in 0..3 {
                cov[i][j] /= n;
            }
        }
        let (vals, vecs) = symmetric_eigen_3x3(cov);
        let mut principal = vecs[0];
        let axis = (0..3)
            .max_by(|a, b| principal[*a].abs().total_cmp(&principal[*b].abs()))
            .unwrap_or(0);
        if principal[axis] < 0.0 {
            for value in &mut principal {
                *value = -*value;
            }
        }
        let len = (principal[0] * principal[0]
            + principal[1] * principal[1]
            + principal[2] * principal[2])
            .sqrt();
        let orientation = if len > 1.0e-6 && len.is_finite() {
            [
                (principal[0] / len) as f32,
                (principal[1] / len) as f32,
                (principal[2] / len) as f32,
            ]
        } else {
            [1.0, 0.0, 0.0]
        };
        let major = vals[0].max(0.0).sqrt();
        let thickness = vals[2].max(0.0).sqrt();
        let metric_relief = (thickness / (major + 1.0e-4)).clamp(0.0, 1.0) as f32;
        let existing_relief = object.relief.unwrap_or(0.0);
        let half_extent = [
            ((max[0] - min[0]) * 0.5).max(1.0e-4),
            ((max[1] - min[1]) * 0.5).max(1.0e-4),
            ((max[2] - min[2]) * 0.5).max(1.0e-4),
        ];
        object.anchor_world = Some([centroid[0] as f32, centroid[1] as f32, centroid[2] as f32]);
        object.orientation = Some(orientation);
        object.extent_world = Some(half_extent);
        object.depth = Some((depth_sum / n).max(0.0) as f32);
        object.relief = Some(metric_relief.max(existing_relief).clamp(0.0, 1.0));
    }
}

fn contact_weight_slots(transitions: &[Vec<u32>]) -> Vec<[f32; 4]> {
    let n = transitions.len();
    let mut out = vec![[0.0f32; 4]; n];
    for room in 0..n {
        let row_sum: u32 = transitions[room].iter().sum();
        let mut edges: Vec<(u16, u32)> = (0..n)
            .filter(|other| *other != room && transitions[room][*other] > 0)
            .map(|other| (other as u16, transitions[room][other]))
            .collect();
        edges.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        for (slot, (_, count)) in edges.into_iter().take(4).enumerate() {
            out[room][slot] = if row_sum > 0 {
                (count as f32 / row_sum as f32).clamp(0.0, 1.0)
            } else {
                0.0
            };
        }
    }
    out
}

/// Legacy diagnostic projection: observe the world contract and project its
/// fixed-room diagnostic section. Production unfolds `observe_world` directly.
pub fn observe_room_set(frames: &[RoomFrame]) -> Result<ObservedRoomSet, String> {
    observe_world(frames)?.project_room_set()
}

/// Extract the compact `SeedBiome` record from the observed whole-video room
/// set and the enfolded seed records. The observer digest binds the exact
/// observed-room section bytes supplied by the observation pass (not a
/// re-encoding, so legacy sections keep their provenance digest); the source
/// digest comes from the seed.
pub fn extract_seed_biome(
    seed: &ImplicateSeed,
    _rooms: &ObservedRoomSet,
    observer_bytes: &[u8],
) -> Result<SeedBiome, String> {
    let observer_digest: [u8; 32] = Sha256::digest(observer_bytes).into();
    SeedBiome::from_implicate(seed, observer_digest)
}

impl ObservedRoomSet {
    pub fn validate(&self) -> Result<(), String> {
        if self.rooms.len() > MAX_OBSERVED_ROOMS {
            return Err("observed room set exceeds the room bound".into());
        }
        for material in &self.materials {
            material.validate()?;
        }
        for room in &self.rooms {
            room.validate(self.materials.len(), self.rooms.len())?;
        }
        for feature in &self.features {
            feature.validate(self.rooms.len(), self.materials.len())?;
        }
        Ok(())
    }

    /// Encode the bundle `observed/rooms` section (version 2: rooms with
    /// geometry/openness + support-anchored features).
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        let mut out = Vec::with_capacity(
            20 + self.materials.len() * 24 + self.rooms.len() * 36 + self.features.len() * 32,
        );
        out.extend_from_slice(&ROOM_SECTION_MAGIC);
        out.extend_from_slice(&ROOM_SECTION_VERSION.to_le_bytes());
        out.extend_from_slice(&(self.rooms.len() as u32).to_le_bytes());
        out.extend_from_slice(&(self.materials.len() as u32).to_le_bytes());
        out.extend_from_slice(&(self.features.len() as u32).to_le_bytes());
        for m in &self.materials {
            for v in m.albedo {
                out.extend_from_slice(&v.to_le_bytes());
            }
            out.extend_from_slice(&m.roughness.to_le_bytes());
            out.extend_from_slice(&m.form.to_le_bytes());
            out.extend_from_slice(&m.weight.to_le_bytes());
        }
        for r in &self.rooms {
            for v in [r.wall, r.accent, r.floor, r.ceiling] {
                out.extend_from_slice(&v.to_le_bytes());
            }
            for v in [
                r.weight,
                r.width_scale,
                r.depth_scale,
                r.height_scale,
                r.opening_share,
            ] {
                out.extend_from_slice(&v.to_le_bytes());
            }
            for neighbor in r.neighbors {
                out.extend_from_slice(&neighbor.to_le_bytes());
            }
        }
        for f in &self.features {
            out.extend_from_slice(&f.room.to_le_bytes());
            out.extend_from_slice(&f.support.to_le_bytes());
            out.extend_from_slice(&f.material.to_le_bytes());
            out.extend_from_slice(&feature_provenance_code(f.provenance).to_le_bytes());
            for v in f.anchor.into_iter().chain(f.half_extent) {
                out.extend_from_slice(&v.to_le_bytes());
            }
            out.extend_from_slice(&f.emission.to_le_bytes());
            out.extend_from_slice(&f.weight.to_le_bytes());
        }
        Ok(out)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < 20 || bytes[0..4] != ROOM_SECTION_MAGIC {
            return Err("observed rooms section is not ROOM".into());
        }
        let version = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
        if version != ROOM_SECTION_VERSION {
            return Err(format!(
                "observed rooms version {version} is not {ROOM_SECTION_VERSION}"
            ));
        }
        let room_count = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
        let material_count = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
        let feature_count = u32::from_le_bytes(bytes[16..20].try_into().unwrap()) as usize;
        if room_count > MAX_OBSERVED_ROOMS || material_count > 1024 || feature_count > 4096 {
            return Err("observed rooms section exceeds its record bounds".into());
        }
        let expected = 20 + material_count * 24 + room_count * 36 + feature_count * 32;
        if bytes.len() != expected {
            return Err(format!(
                "observed rooms section is {} bytes, expected {expected}",
                bytes.len()
            ));
        }
        let mut offset = 20;
        let mut materials = Vec::with_capacity(material_count);
        for _ in 0..material_count {
            let f =
                |off: usize| -> f32 { f32::from_le_bytes(bytes[off..off + 4].try_into().unwrap()) };
            let albedo = [f(offset), f(offset + 4), f(offset + 8)];
            let roughness = f(offset + 12);
            let form = u32::from_le_bytes(bytes[offset + 16..offset + 20].try_into().unwrap());
            let weight = f(offset + 20);
            offset += 24;
            materials.push(SeedMaterial {
                albedo,
                roughness,
                form,
                weight,
            });
        }
        let mut rooms = Vec::with_capacity(room_count);
        for _ in 0..room_count {
            let u =
                |off: usize| -> u16 { u16::from_le_bytes(bytes[off..off + 2].try_into().unwrap()) };
            let f =
                |off: usize| -> f32 { f32::from_le_bytes(bytes[off..off + 4].try_into().unwrap()) };
            rooms.push(SeedRoom {
                wall: u(offset),
                accent: u(offset + 2),
                floor: u(offset + 4),
                ceiling: u(offset + 6),
                weight: f(offset + 8),
                width_scale: f(offset + 12),
                depth_scale: f(offset + 16),
                height_scale: f(offset + 20),
                opening_share: f(offset + 24),
                neighbors: [
                    u(offset + 28),
                    u(offset + 30),
                    u(offset + 32),
                    u(offset + 34),
                ],
            });
            offset += 36;
        }
        let mut features = Vec::with_capacity(feature_count);
        for _ in 0..feature_count {
            let u =
                |off: usize| -> u16 { u16::from_le_bytes(bytes[off..off + 2].try_into().unwrap()) };
            let f =
                |off: usize| -> f32 { f32::from_le_bytes(bytes[off..off + 4].try_into().unwrap()) };
            let room = u(offset);
            let support = u(offset + 2);
            let material = u(offset + 4);
            let provenance = feature_provenance_from(u(offset + 6));
            let anchor = [f(offset + 8), f(offset + 12)];
            let half_extent = [f(offset + 16), f(offset + 20)];
            let emission = f(offset + 24);
            let weight = f(offset + 28);
            offset += 32;
            features.push(SeedFeature {
                room,
                support,
                material,
                anchor,
                half_extent,
                emission,
                weight,
                provenance,
            });
        }
        let set = Self {
            materials,
            rooms,
            features,
        };
        set.validate()?;
        Ok(set)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic_room(wall: [u8; 3], floor: [u8; 3], ceiling: [u8; 3]) -> RoomFrame {
        let (width, height) = (320usize, 200usize);
        let border = [0u8, 56, 66];
        let mut rgb = vec![border; width * height];
        let (x0, x1, y0, y1) = (32, 288, 16, 140);
        for y in y0..y1 {
            for x in x0..x1 {
                let rel = (y - y0) as f32 / (y1 - y0) as f32;
                let colour = if rel < 0.12 {
                    ceiling
                } else if rel > 0.88 {
                    floor
                } else {
                    wall
                };
                rgb[y * width + x] = colour;
            }
        }
        RoomFrame { width, height, rgb }
    }

    #[test]
    fn refresh_features_preserves_regions_and_replaces_feature_set() {
        let mut frames = Vec::new();
        for _ in 0..3 {
            let mut frame = synthetic_room([110, 96, 82], [112, 112, 112], [55, 55, 55]);
            for y in 60..74 {
                for x in 140..156 {
                    frame.rgb[y * frame.width + x] = [235, 220, 160];
                }
            }
            frames.push(frame);
        }
        let mut world = observe_world(&frames).unwrap();
        let materials_before = world.materials.len();
        let geometry_before: Vec<(u16, [u16; 4], [u16; 4], [f32; 3])> = world
            .regions
            .iter()
            .map(|r| (r.id, r.materials, r.contact, r.extent))
            .collect();
        let chronology_before = world.chronology.clone();
        let masks = vec![None; frames.len()];
        let refreshed = refresh_observed_world_features(&mut world, &frames, &masks, 2)
            .expect("feature refresh");
        assert!(refreshed > 0, "bright wall patch yields a tracked feature");
        assert_eq!(world.chronology, chronology_before);
        assert!(world.materials.len() >= materials_before);
        assert!(world.materials.len() <= MAX_SEED_MATERIALS);
        let geometry_after: Vec<(u16, [u16; 4], [u16; 4], [f32; 3])> = world
            .regions
            .iter()
            .map(|r| (r.id, r.materials, r.contact, r.extent))
            .collect();
        assert_eq!(geometry_after, geometry_before);
        for region in &world.regions {
            assert!(region.features_by_support.iter().sum::<usize>() <= 6);
        }
        let encoded = world.encode().unwrap();
        let decoded = ObservedWorld::decode(&encoded).unwrap();
        assert_eq!(decoded, world);
    }

    #[test]
    fn color_aware_wall_texture_classifies_blue_brick_as_textured() {
        let make = |brick: bool| {
            let mut frame = synthetic_room([0, 0, 180], [128, 128, 128], [70, 70, 70]);
            if brick {
                for y in 40..118 {
                    for x in 32..288 {
                        let row = y / 10;
                        let col = (x + 8 * (row % 2)) / 16;
                        let mortar = y % 10 == 0 || (x + 8 * (row % 2)) % 16 == 0;
                        frame.rgb[y * frame.width + x] = if mortar {
                            [0, 0, 40]
                        } else {
                            let tone = 140 + ((row * 7 + col * 3) % 3) as u8 * 25;
                            [0, 0, tone]
                        };
                    }
                }
            }
            frame
        };
        let (brick_detail, _) = analysis_wall_texture(&make(true)).expect("brick texture");
        let (panel_detail, _) = analysis_wall_texture(&make(false)).expect("panel texture");
        assert!(brick_detail >= WALL_PANEL_DETAIL_RATIO, "blue brick detail {brick_detail}");
        assert!(panel_detail < WALL_PANEL_DETAIL_RATIO, "blue panel detail {panel_detail}");
        assert!(brick_detail > panel_detail * 2.0);
    }

    #[test]
    fn observes_ordered_room_set_from_frames_and_round_trips() {
        let rooms = [
            ([20, 30, 170], [112, 112, 112], [55, 55, 55]),
            ([150, 90, 30], [112, 112, 112], [55, 55, 55]),
            ([140, 140, 140], [112, 112, 112], [55, 55, 55]),
        ];
        let mut frames = Vec::new();
        for room in rooms {
            for _ in 0..4 {
                let mut frame = synthetic_room(room.0, room.1, room.2);
                // A UI/menu card that must be ignored.
                frames.push(frame.clone());
                if frames.len() == 1 {
                    frame = RoomFrame {
                        width: frame.width,
                        height: frame.height,
                        rgb: vec![[0, 56, 66]; frame.width * frame.height],
                    };
                    frames.insert(0, frame);
                }
            }
        }
        let set = observe_room_set(&frames).unwrap();
        assert_eq!(set.rooms.len(), 1, "palette-only room variants collapse to one spatial place");
        let wall_albedo = set.materials[set.rooms[0].wall as usize].albedo;
        assert!(wall_albedo.iter().all(|v| v.is_finite()));
        let bytes = set.encode().unwrap();
        let decoded = ObservedRoomSet::decode(&bytes).unwrap();
        assert_eq!(decoded, set);
        let again = observe_room_set(&frames).unwrap();
        assert_eq!(again, set);
    }

    #[test]
    fn vertical_plank_wall_observes_wood_form() {
        let mut frames = Vec::new();
        for _ in 0..4 {
            let mut frame = synthetic_room([150, 90, 30], [112, 112, 112], [55, 55, 55]);
            // Plank texture on the wall band only; ceiling/floor remain
            // distinct world support bands.
            for y in 42..116 {
                for x in 32..288 {
                    if (x / 6) % 2 == 0 {
                        frame.rgb[y * frame.width + x] = [150, 90, 30];
                    } else {
                        frame.rgb[y * frame.width + x] = [70, 40, 12];
                    }
                }
            }
            frames.push(frame);
        }
        let set = observe_room_set(&frames).unwrap();
        assert_eq!(set.rooms.len(), 1);
        assert_eq!(
            set.materials[set.rooms[0].wall as usize].form,
            crate::material::MaterialForm::WOOD
        );
    }

    #[test]
    fn smooth_wall_observes_panel_form() {
        let mut frames = Vec::new();
        for _ in 0..4 {
            let mut frame = synthetic_room([100, 110, 128], [112, 112, 112], [55, 55, 55]);
            // Flat industrial panels: low-detail wall face with a couple of
            // panel seams. No colour cue participates in the form choice.
            for y in 16..140 {
                for x in 32..288 {
                    if x % 64 == 0 || y % 50 == 0 {
                        frame.rgb[y * frame.width + x] = [52, 58, 68];
                    }
                }
            }
            frames.push(frame);
        }
        let set = observe_room_set(&frames).unwrap();
        assert_eq!(set.rooms.len(), 1);
        assert_eq!(
            set.materials[set.rooms[0].wall as usize].form,
            MATERIAL_FORM_PANEL
        );
    }

    #[test]
    fn block_masonry_with_flat_faces_stays_masonry() {
        let mut frames = Vec::new();
        for _ in 0..4 {
            let mut frame = synthetic_room([110, 96, 82], [112, 112, 112], [55, 55, 55]);
            // Coarse stone/brick blocks: large flat faces separated by dark
            // mortar joints (a masonry grid, not a smooth coated panel).
            // Varied face tones keep the frame's coarse modal share low, as
            // in a real lit room.
            let tones = [[90, 80, 70], [115, 100, 86], [135, 118, 100]];
            for y in 42..116 {
                for x in 32..288 {
                    let row = y / 10;
                    let col = (x + 8 * (row % 2)) / 16;
                    let mortar = y % 10 == 0 || (x + 8 * (row % 2)) % 16 == 0;
                    frame.rgb[y * frame.width + x] = if mortar {
                        [24, 20, 18]
                    } else {
                        tones[((row * 7 + col * 3) % 3) as usize]
                    };
                }
            }
            frames.push(frame);
        }
        let set = observe_room_set(&frames).unwrap();
        assert_eq!(set.rooms.len(), 1);
        assert_ne!(
            set.materials[set.rooms[0].wall as usize].form,
            MATERIAL_FORM_PANEL
        );
    }

    #[test]
    fn dark_colored_rooms_stay_distinct_in_lifted_extraction() {
        let mut frames = Vec::new();
        for _ in 0..4 {
            frames.push(synthetic_room([4, 6, 60], [60, 60, 60], [15, 15, 15]));
        }
        for _ in 0..4 {
            frames.push(synthetic_room([60, 6, 4], [60, 60, 60], [15, 15, 15]));
        }
        let set = observe_room_set(&frames).unwrap();
        assert_eq!(
            set.rooms.len(),
            1,
            "palette-only change in the same place must stay one spatial place"
        );
        let wall = set.materials[set.rooms[0].wall as usize].albedo;
        assert!(wall[0] > 0.0 || wall[2] > 0.0, "wall retains measured albedo {wall:?}");
    }

    #[test]
    fn biome_extracts_from_observed_rooms_and_source_swap_changes_it() {
        let make = |wall: [u8; 3]| {
            let mut frames = Vec::new();
            for _ in 0..4 {
                frames.push(synthetic_room(wall, [112, 112, 112], [55, 55, 55]));
            }
            let set = observe_room_set(&frames).unwrap();
            let mut seed = ImplicateSeed::new(
                0.25,
                crate::implicate::SeedBounds::new([-2.0; 3], [4.0; 3]).unwrap(),
                1,
                [9u8; 32],
            )
            .unwrap();
            for material in &set.materials {
                seed.push_material(*material).unwrap();
            }
            for room in &set.rooms {
                seed.rooms.push(*room);
            }
            for feature in &set.features {
                seed.features.push(*feature);
            }
            (set, seed)
        };
        let (set_a, seed_a) = make([20, 30, 170]);
        let bytes_a = set_a.encode().unwrap();
        let biome_a = extract_seed_biome(&seed_a, &set_a, &bytes_a).unwrap();
        assert_eq!(biome_a.regions.len(), 1);
        assert_eq!(biome_a.regions[0].materials, [0, 1, 2, 3]);
        assert_eq!(
            biome_a.observer_digest,
            <[u8; 32]>::from(Sha256::digest(&bytes_a))
        );
        let (set_b, seed_b) = make([170, 90, 30]);
        let bytes_b = set_b.encode().unwrap();
        let biome_b = extract_seed_biome(&seed_b, &set_b, &bytes_b).unwrap();
        assert_ne!(biome_a.observer_digest, biome_b.observer_digest);
        assert_ne!(biome_a.summary(), biome_b.summary());
    }

    fn world_with_dynamic_detail(
        wall: [u8; 3],
        floor: [u8; 3],
        ceiling: [u8; 3],
        seed: u32,
    ) -> RoomFrame {
        let (width, height) = (320usize, 200usize);
        let border = [0u8, 56, 66];
        let mut rgb = vec![border; width * height];
        let (x0, x1, y0, y1) = (32, 288, 16, 140);
        for y in y0..y1 {
            for x in x0..x1 {
                let rel = (y - y0) as f32 / (y1 - y0) as f32;
                let base = if rel < 0.12 {
                    ceiling
                } else if rel > 0.88 {
                    floor
                } else {
                    wall
                };
                // Non-flat world texture so the spatial-contrast floor and
                // edge density match a real rendered room.
                let n = ((x as u32 * 17 + y as u32 * 31 + seed * 7) % 23) as i32 - 11;
                rgb[y * width + x] = [
                    (base[0] as i32 + n).clamp(0, 255) as u8,
                    (base[1] as i32 + n).clamp(0, 255) as u8,
                    (base[2] as i32 + n).clamp(0, 255) as u8,
                ];
            }
        }
        RoomFrame { width, height, rgb }
    }

    #[test]
    fn screen_cards_and_transient_color_washes_are_not_world_observations() {
        let wall = [150, 150, 150];
        let floor = [112, 112, 112];
        let ceiling = [55, 55, 55];
        let mut frames = Vec::new();
        for k in 0..8 {
            frames.push(world_with_dynamic_detail(wall, floor, ceiling, k as u32));
        }
        // Teal intermission card: flat two-band background with dense glyphs.
        let (width, height) = (320usize, 200usize);
        let mut card = vec![[0u8, 60, 60]; width * height];
        for y in (24..126).step_by(9) {
            for x in 44..276 {
                card[y * width + x] = [220, 255, 255];
                card[(y + 1) * width + x] = [220, 255, 255];
            }
        }
        let card = RoomFrame {
            width,
            height,
            rgb: card,
        };
        // Transient red damage wash between two normal world frames.
        let mut wash = world_with_dynamic_detail(wall, floor, ceiling, 99);
        for rgb in &mut wash.rgb {
            rgb[0] = (rgb[0] as u16 * 2).min(255) as u8;
            rgb[1] /= 3;
            rgb[2] /= 3;
        }
        frames.insert(4, card);
        frames.insert(6, wash);
        let set = observe_room_set(&frames).expect("world room survives");
        assert_eq!(set.rooms.len(), 1);
        let wall_rgb = set.materials[set.rooms[0].wall as usize].albedo;
        assert!(
            (wall_rgb[0] - wall_rgb[1]).abs() < 0.08 && (wall_rgb[1] - wall_rgb[2]).abs() < 0.08,
            "room wall must remain neutral world wall, got {wall_rgb:?}"
        );
    }

    #[test]
    fn border_dominant_frames_are_not_world_observations() {
        let frame = RoomFrame {
            width: 320,
            height: 200,
            rgb: vec![[0, 56, 66]; 320 * 200],
        };
        assert!(observe_room_set(&[frame]).is_err());
    }

    #[test]
    fn observed_world_contract_tracks_unknowns_chronology_and_rich_invariants() {
        let mut frames = Vec::new();
        for _ in 0..4 {
            frames.push(synthetic_room([4, 6, 60], [60, 60, 60], [15, 15, 15]));
        }
        // One explicit UI/menu card refusal in the middle of the chronology.
        frames.push(RoomFrame {
            width: 320,
            height: 200,
            rgb: vec![[0, 56, 66]; 320 * 200],
        });
        for _ in 0..4 {
            frames.push(synthetic_room([60, 6, 4], [60, 60, 60], [15, 15, 15]));
        }
        let world = observe_world(&frames).expect("world contract");
        assert_eq!(world.schema, crate::observed_world::OBSERVED_WORLD_SCHEMA);
        assert_eq!(world.frame_count, 9);
        assert_eq!(world.valid_frames, 8);
        assert_eq!(world.unknown_frames, 1);
        assert!((world.unknown_fraction - 1.0 / 9.0).abs() < 1.0e-5);
        assert_eq!(world.dropped_frames.iter().sum::<usize>(), 1);
        assert_eq!(world.chronology[4], u16::MAX);
        assert!(world.chronology.iter().enumerate().all(|(i, slot)| {
            if i == 4 {
                *slot == u16::MAX
            } else {
                *slot != u16::MAX
            }
        }));
        assert_eq!(world.regions.len(), 1);
        assert_eq!(world.regions[0].support_count, 8);
        for region in &world.regions {
            assert!(region.support_count >= 4);
            assert!(region.confidence > 0.0 && region.confidence <= 1.0);
            assert!(region.openness >= 0.0 && region.openness <= 1.0);
            assert!(region.portal_width >= 0.0 && region.portal_width <= 1.0);
            assert!(region.ceiling_openness >= 0.0 && region.ceiling_openness <= 1.0);
            assert!(region.light[0] > 0.0 && region.light[1] >= 0.0);
            assert!(region.aspect > 0.0);
            assert!(region.forms.iter().all(|f| *f <= 9));
        }
        // The diagnostic projection round-trips through the same contract.
        let projected = world.project_room_set().unwrap();
        assert_eq!(projected.rooms.len(), 1);
        assert_eq!(projected, observe_room_set(&frames).unwrap());
        let encoded = world.encode().unwrap();
        assert_eq!(ObservedWorld::decode(&encoded).unwrap(), world);
    }

    #[test]
    fn bright_outdoor_and_dark_interior_stay_distinct_observed_regions() {
        let mut frames = Vec::new();
        for _ in 0..4 {
            frames.push(synthetic_room(
                [190, 200, 220],
                [200, 185, 150],
                [230, 238, 250],
            ));
        }
        for _ in 0..4 {
            frames.push(synthetic_room([55, 48, 42], [70, 70, 70], [22, 22, 22]));
        }
        let world = observe_world(&frames).unwrap();
        assert_eq!(
            world.regions.len(),
            1,
            "bright/dark palette variants of the same spatial layout are one place"
        );
        assert_eq!(world.regions[0].support_count, 8);
        assert!(world.regions[0].light[0] > 0.0);
    }

    #[test]
    fn repeated_space_and_distinct_spaces_have_measurable_theme_support() {
        let repeated: Vec<RoomFrame> = (0..8)
            .map(|_| synthetic_room([80, 110, 160], [110, 110, 110], [45, 45, 45]))
            .collect();
        let repeated_world = observe_world(&repeated).unwrap();
        assert_eq!(repeated_world.regions.len(), 1);
        assert_eq!(repeated_world.regions[0].support_count, 8);
        assert!((repeated_world.regions[0].weight - 1.0).abs() < 1.0e-6);
        let mut distinct = Vec::new();
        for wall in [[170, 40, 30], [40, 150, 60], [40, 70, 170]] {
            for _ in 0..4 {
                distinct.push(synthetic_room(wall, [110, 110, 110], [45, 45, 45]));
            }
        }
        let distinct_world = observe_world(&distinct).unwrap();
        assert_eq!(
            distinct_world.regions.len(),
            1,
            "palette-only wall changes without spatial motion stay one place"
        );
        assert_eq!(distinct_world.regions[0].support_count, 12);
        assert!((distinct_world.regions[0].weight - 1.0).abs() < 1.0e-6);
    }

    #[test]
    fn wood_masonry_and_panel_forms_are_measured_in_the_world_contract() {
        let mut frames = Vec::new();
        // Wood: vertical plank wall.
        for _ in 0..4 {
            let mut frame = synthetic_room([150, 90, 30], [112, 112, 112], [55, 55, 55]);
            for y in 42..116 {
                for x in 32..288 {
                    frame.rgb[y * frame.width + x] = if (x / 6) % 2 == 0 {
                        [150, 90, 30]
                    } else {
                        [70, 40, 12]
                    };
                }
            }
            frames.push(frame);
        }
        // Masonry: coarse blocks with dark mortar and varied face tones.
        for _ in 0..4 {
            let mut frame = synthetic_room([110, 96, 82], [112, 112, 112], [55, 55, 55]);
            let tones = [[90, 80, 70], [115, 100, 86], [135, 118, 100]];
            for y in 42..116 {
                for x in 32..288 {
                    let row = y / 10;
                    let col = (x + 8 * (row % 2)) / 16;
                    let mortar = y % 10 == 0 || (x + 8 * (row % 2)) % 16 == 0;
                    frame.rgb[y * frame.width + x] = if mortar {
                        [24, 20, 18]
                    } else {
                        tones[((row * 7 + col * 3) % 3) as usize]
                    };
                }
            }
            frames.push(frame);
        }
        // Panel: smooth coated wall with sparse seams.
        for _ in 0..4 {
            let mut frame = synthetic_room([100, 110, 128], [112, 112, 112], [55, 55, 55]);
            for y in 16..140 {
                for x in 32..288 {
                    if x % 64 == 0 || y % 50 == 0 {
                        frame.rgb[y * frame.width + x] = [52, 58, 68];
                    }
                }
            }
            frames.push(frame);
        }
        let world = observe_world(&frames).unwrap();
        assert_eq!(world.regions.len(), 3);
        let mut forms: Vec<u32> = world.regions.iter().map(|r| r.wall_form).collect();
        forms.sort_unstable();
        assert_eq!(
            forms,
            vec![0, 1, MATERIAL_FORM_PANEL],
            "wood, masonry and panel forms must all be measured"
        );
        for region in &world.regions {
            assert_eq!(region.forms[0], region.wall_form);
        }
        for material in &world.materials {
            let appearance = material
                .appearance
                .as_ref()
                .expect("v2 material appearance");
            assert!(appearance.spatial_form.contrast.is_finite());
            assert!(appearance.spatial_form.roughness > 0.0);
            assert!(appearance.coverage > 0.0);
            assert_eq!(appearance.provenance.origin, Origin::Observed);
        }
    }

    #[test]
    fn feature_materials_preserve_un_lifted_chroma_ratio() {
        let mut frames = Vec::new();
        for _ in 0..4 {
            let mut frame = synthetic_room([90, 90, 90], [112, 112, 112], [55, 55, 55]);
            for y in 52..92 {
                for x in 120..180 {
                    frame.rgb[y * frame.width + x] = [240, 100, 30];
                }
            }
            frames.push(frame);
        }
        let world = observe_world(&frames).expect("feature world");
        let feature = world
            .features
            .iter()
            .find(|feature| feature.support == 1)
            .unwrap_or_else(|| panic!("wall feature missing; features: {:?}", world.features.iter().map(|f| (f.support, f.emission, f.material, f.anchor)).collect::<Vec<_>>()));
        let material = &world.materials[feature.material as usize];
        assert!(
            material.albedo[0] > material.albedo[1] && material.albedo[1] > material.albedo[2],
            "feature material must preserve warm chroma ordering: {:?}",
            material.albedo
        );
        assert!(
            material.albedo[0] / material.albedo[2] > 3.0,
            "raw feature chroma must not collapse under gamma lift: {:?}",
            material.albedo
        );
    }

    #[test]
    fn structured_bright_residual_promotes_large_light_panel() {
        let mut frames = Vec::new();
        for _ in 0..4 {
            let mut frame = synthetic_room([70, 80, 90], [80, 80, 80], [40, 40, 40]);
            // A large bright wall light panel (>8% of the world window) that
            // the ordinary residual share cap would drop.
            for y in 66..86 {
                for x in 70..230 {
                    frame.rgb[y * frame.width + x] = [242, 240, 225];
                }
            }
            frames.push(frame);
        }
        let world = observe_world(&frames).expect("structured bright world");
        let feature = world
            .features
            .iter()
            .find(|feature| feature.support == 1 && feature.emission > 0.0)
            .expect("large bright wall panel promoted to an emissive feature");
        let material = &world.materials[feature.material as usize];
        assert!(
            feature.half_extent[0] > 0.20,
            "promoted panel must keep its measured extent: {:?}",
            feature.half_extent
        );
        assert!(material.albedo.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn observer_frame_masks_exclude_screen_attached_pixels_from_world_features() {
        let mut frames = Vec::new();
        let mut masks = Vec::new();
        for _ in 0..4 {
            let mut frame = synthetic_room([80, 90, 100], [90, 90, 90], [35, 35, 35]);
            for y in 45..85 {
                for x in 110..150 {
                    frame.rgb[y * frame.width + x] = [250, 220, 60];
                }
            }
            let mut mask = vec![false; frame.width * frame.height];
            for y in 45..85 {
                for x in 110..150 {
                    mask[y * frame.width + x] = true;
                }
            }
            frames.push(frame);
            masks.push(Some(mask));
        }
        let unmasked = observe_world(&frames).expect("unmasked world");
        let masked = observe_world_with_observer(&frames, &masks, &[]).expect("masked world");
        assert_eq!(unmasked.regions.len(), masked.regions.len());
        assert!(
            unmasked.features.len() >= masked.features.len(),
            "masked observer pixels must not add world features: {} vs {}",
            unmasked.features.len(),
            masked.features.len()
        );
        let unmasked_emissive = unmasked
            .features
            .iter()
            .filter(|feature| feature.emission > 0.0)
            .count();
        let masked_emissive = masked
            .features
            .iter()
            .filter(|feature| feature.emission > 0.0)
            .count();
        assert!(
            masked_emissive <= unmasked_emissive,
            "masked bright patch must not create an emissive world feature"
        );
        let unmasked_wall = unmasked.regions[0].materials[0] as usize;
        let masked_wall = masked.regions[0].materials[0] as usize;
        let unmasked_edge = unmasked.materials[unmasked_wall]
            .appearance
            .as_ref()
            .unwrap()
            .spatial_form
            .edge_density;
        let masked_edge = masked.materials[masked_wall]
            .appearance
            .as_ref()
            .unwrap()
            .spatial_form
            .edge_density;
        assert!(
            masked_edge <= unmasked_edge + 1.0e-5,
            "masked patch must not raise wall edge density: {masked_edge} vs {unmasked_edge}"
        );
        assert!(masked.regions.iter().all(|region| {
            region
                .support
                .as_ref()
                .is_some_and(|support| support.support_space == SupportSpace::Planar)
        }));
    }

    #[test]
    fn material_from_radiance_matches_enfold_reflectance_law() {
        let color = [200.0f32, 100.0, 50.0];
        let material = material_from_radiance(color, 1.0);
        let c = [
            (color[0] / 255.0) as f32,
            (color[1] / 255.0) as f32,
            (color[2] / 255.0) as f32,
        ];
        let luminance = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        let scale = 0.42 / luminance.max(0.05);
        let mean = (c[0] + c[1] + c[2]) / 3.0;
        let expected = [
            ((mean + (c[0] - mean) * 2.2) * scale).clamp(0.03, 0.85),
            ((mean + (c[1] - mean) * 2.2) * scale).clamp(0.03, 0.85),
            ((mean + (c[2] - mean) * 2.2) * scale).clamp(0.03, 0.85),
        ];
        for axis in 0..3 {
            assert!(
                (material.albedo[axis] - expected[axis]).abs() < 1.0e-6,
                "channel {axis}: {} vs {}",
                material.albedo[axis],
                expected[axis]
            );
        }
        let spread = material.albedo[0] - material.albedo[2];
        assert!(spread > 0.25, "chroma must follow the enfold 2.2 expansion: {spread}");
    }

    #[test]
    fn dominant_wall_inliers_selects_largest_vertical_wall() {
        let mut points = Vec::new();
        for index in 0..60 {
            let t = index as f32 / 59.0;
            points.push([t * 4.0 - 2.0, ((index % 7) as f32 / 7.0) * 2.0 - 1.0, 4.0]);
        }
        for index in 0..15 {
            points.push([2.0, (index % 5) as f32 * 0.3, index as f32 * 0.1]);
        }
        points.push([0.0, 0.5, 5.0]);
        points.push([0.4, 0.3, 5.4]);
        let inliers = dominant_wall_inliers(&points);
        assert!(inliers.len() >= 60, "inliers {}", inliers.len());
        let selected: Vec<[f32; 3]> = inliers.iter().map(|&index| points[index]).collect();
        let (normal, _, centroid) =
            crate::plane_fit::fit_plane_positions(&selected, Some([0.0, 0.0, 1.0]))
                .expect("dominant wall plane");
        assert!(normal[1].abs() < 0.2, "wall normal {normal:?}");
        assert!((centroid[2] - 4.0).abs() < 0.3, "wall centroid {centroid:?}");
        assert!(normal[2].abs() > 0.8, "wall axis normal {normal:?}");
    }

    #[test]
    fn observer_view_pose_aligns_evidence_y_up_with_pixel_y_down() {
        // Evidence rotation is identity with camera +y up; pixel y grows down.
        let pose = observer_view_pose(
            [0.0, 1.5, 0.0],
            [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            160.0,
            160.0,
            80.0,
            45.0,
        );
        // A floor point below the camera: delta = (0, -1.5, 3) in world.
        let delta = [0.0f32, -1.5, 3.0];
        let p = [
            pose.world_to_camera[0][0] * delta[0]
                + pose.world_to_camera[0][1] * delta[1]
                + pose.world_to_camera[0][2] * delta[2],
            pose.world_to_camera[1][0] * delta[0]
                + pose.world_to_camera[1][1] * delta[1]
                + pose.world_to_camera[1][2] * delta[2],
            pose.world_to_camera[2][0] * delta[0]
                + pose.world_to_camera[2][1] * delta[1]
                + pose.world_to_camera[2][2] * delta[2],
        ];
        // Image y is positive below centre for a floor point.
        assert!(p[1] / p[2] > 0.0, "floor point must project below centre");
        // Inverse lift used by the observer support pass.
        let pc = [p[0] / p[2] * 3.0, p[1] / p[2] * 3.0, 3.0];
        let world = [
            pose.center[0]
                + pose.world_to_camera[0][0] * pc[0]
                + pose.world_to_camera[1][0] * pc[1]
                + pose.world_to_camera[2][0] * pc[2],
            pose.center[1]
                + pose.world_to_camera[0][1] * pc[0]
                + pose.world_to_camera[1][1] * pc[1]
                + pose.world_to_camera[2][1] * pc[2],
            pose.center[2]
                + pose.world_to_camera[0][2] * pc[0]
                + pose.world_to_camera[1][2] * pc[1]
                + pose.world_to_camera[2][2] * pc[2],
        ];
        assert!((world[0]).abs() < 1e-6);
        assert!((world[1]).abs() < 1e-6, "floor point y {}", world[1]);
        assert!((world[2] - 3.0).abs() < 1e-6);
    }

    #[test]
    fn observer_depth_pose_views_lift_metric_support_planes_and_levels() {
        let frames: Vec<RoomFrame> = (0..4)
            .map(|_| synthetic_room([80, 90, 100], [90, 90, 90], [35, 35, 35]))
            .collect();
        let view_frame = frames[0].clone();
        let width = view_frame.width;
        let height = view_frame.height;
        let (x0, x1, y0, y1) = world_bounds(&view_frame).expect("world bounds");
        let h = y1 - y0;
        let ceil_max = y0 + (h * 10) / 100;
        let wall_y0 = y0 + (h * 30) / 100;
        let wall_y1 = y0 + (h * 70) / 100;
        let floor_y0 = y0 + (h * 88) / 100;
        let fx = 160.0f32;
        let fy = 160.0f32;
        let cx = width as f32 * 0.5;
        let cy = height as f32 * 0.5;
        let center_y = 1.5f32;
        let wall_z = 4.0f32;
        let ceiling_y = 3.0f32;
        let mut depth = vec![wall_z; width * height];
        for y in 0..height {
            let yc = (y as f32 + 0.5 - cy) / fy;
            for x in 0..width {
                if x < x0 || x >= x1 {
                    depth[y * width + x] = 0.0;
                } else if y < ceil_max && yc < -1.0e-4 {
                    depth[y * width + x] = (ceiling_y - center_y) / (-yc);
                } else if y >= floor_y0 && yc > 1.0e-4 {
                    depth[y * width + x] = center_y / yc;
                } else if y >= wall_y0 && y < wall_y1 {
                    depth[y * width + x] = wall_z;
                } else {
                    depth[y * width + x] = wall_z;
                }
            }
        }
        let view = ObserverView {
            frame: view_frame,
            mask: None,
            pose: Some(ObserverViewPose {
                center: [0.0, center_y, 0.0],
                // world-to-camera: camera x right, y down, z forward.
                world_to_camera: [[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0]],
                fx,
                fy,
                cx,
                cy,
            }),
            depth: Some(depth),
        };
        let world = observe_world_with_observer(&frames, &vec![None; frames.len()], &[view])
            .expect("metric support world");
        assert_eq!(world.regions.len(), 1);
        let support = world.regions[0].support.as_ref().expect("support");
        assert_eq!(support.support_space, SupportSpace::Metric3D);
        assert!(
            support.surface_patches.len() >= 2,
            "expected floor/wall/ceiling patches"
        );
        assert!(
            support
                .surface_patches
                .iter()
                .any(|patch| patch.support == 0)
        );
        assert!(
            support
                .surface_patches
                .iter()
                .any(|patch| patch.support == 1)
        );
        let wall_patch = support
            .surface_patches
            .iter()
            .find(|patch| patch.support == 1)
            .expect("wall patch");
        assert!(
            wall_patch.normal[1].abs() < 1.0e-3,
            "wall support plane must be vertical: {:?}",
            wall_patch.normal
        );
        let floor_level = support.floor_level.expect("floor level");
        let ceiling_level = support.ceiling_level.expect("ceiling level");
        let floor_patch = support
            .surface_patches
            .iter()
            .find(|patch| patch.support == 0)
            .expect("floor patch");
        let floor_lo = floor_patch.extent[0].min(floor_patch.extent[1]);
        let floor_hi = floor_patch.extent[0].max(floor_patch.extent[1]);
        let expected_aspect = (floor_hi / floor_lo).clamp(0.5, 2.5);
        assert!(
            (world.regions[0].aspect - expected_aspect).abs() < 1.0e-4,
            "metric floor profile must set region aspect: {} vs {}",
            world.regions[0].aspect,
            expected_aspect
        );
        assert!((floor_level - 0.0).abs() < 0.2, "floor {floor_level}");
        assert!(
            (ceiling_level - ceiling_y).abs() < 0.3,
            "ceiling {ceiling_level}"
        );
        assert!(
            support.sky_openness < 0.5 && world.regions[0].ceiling_openness < 0.5,
            "bounded overhead depth must classify as a solid ceiling, not open sky: sky={} ceil_open={}",
            support.sky_openness,
            world.regions[0].ceiling_openness
        );
        for patch in &support.surface_patches {
            assert!(
                patch
                    .extent
                    .iter()
                    .all(|value| value.is_finite() && *value > 0.0)
            );
            assert!(patch.coverage.is_finite() && patch.confidence.is_finite());
            let radiance = patch
                .measured_radiance
                .expect("metric support patch carries world-space radiance");
            assert!(radiance.samples > 0 && radiance.luma_mean > 0.0 && radiance.luma_std >= 0.0);
        }
        let patch_luma = |wanted: u16| -> f32 {
            support
                .surface_patches
                .iter()
                .find(|patch| patch.support == wanted)
                .and_then(|patch| patch.measured_radiance)
                .expect("support radiance")
                .luma_mean
        };
        let ceiling_luma = patch_luma(2);
        let wall_luma = patch_luma(1);
        let floor_luma = patch_luma(0);
        assert!(
            ceiling_luma < wall_luma * 0.65 && ceiling_luma < floor_luma * 0.65,
            "world-space ceiling radiance must stay darker than wall/floor: {ceiling_luma} vs {wall_luma}/{floor_luma}"
        );
        assert!(
            (wall_luma - 0.347).abs() < 0.08 && (floor_luma - 0.353).abs() < 0.08,
            "world-space wall/floor radiance must track measured pixel colour: {wall_luma}/{floor_luma}"
        );
    }

    #[test]
    fn rectified_observer_support_measures_symbolic_motif_grid() {
        let appearance = AppearanceConfig {
            order_contrast_min: 0.0,
            order_nonbase_min: 0.0,
            ..AppearanceConfig::default()
        };
        let brick_frame = || {
            let mut frame = synthetic_room([90, 90, 105], [110, 110, 110], [55, 55, 55]);
            let tones = [[24, 24, 140], [56, 56, 220], [12, 12, 70]];
            for y in 52..105 {
                for x in 32..288 {
                    let row = y / 8;
                    let col = (x + 4 * (row % 2)) / 12;
                    let mortar = y % 8 == 0 || (x + 4 * (row % 2)) % 12 == 0;
                    frame.rgb[y * frame.width + x] = if mortar {
                        [4, 4, 16]
                    } else {
                        tones[((row * 5 + col * 3) % 3) as usize]
                    };
                }
            }
            frame
        };
        let frames: Vec<RoomFrame> = (0..4).map(|_| brick_frame()).collect();
        let view_frame = frames[0].clone();
        let width = view_frame.width;
        let height = view_frame.height;
        let (x0, x1, y0, y1) = world_bounds(&view_frame).expect("world bounds");
        let h = y1 - y0;
        let ceil_max = y0 + (h * 10) / 100;
        let floor_y0 = y0 + (h * 88) / 100;
        let fx = 160.0f32;
        let fy = 160.0f32;
        let cx = width as f32 * 0.5;
        let cy = height as f32 * 0.5;
        let center_y = 1.5f32;
        let wall_z = 4.0f32;
        let ceiling_y = 3.0f32;
        let mut depth = vec![wall_z; width * height];
        for y in 0..height {
            let yc = (y as f32 + 0.5 - cy) / fy;
            for x in 0..width {
                if x < x0 || x >= x1 {
                    depth[y * width + x] = 0.0;
                } else if y < ceil_max && yc < -1.0e-4 {
                    depth[y * width + x] = (ceiling_y - center_y) / (-yc);
                } else if y >= floor_y0 && yc > 1.0e-4 {
                    depth[y * width + x] = center_y / yc;
                } else {
                    depth[y * width + x] = wall_z;
                }
            }
        }
        let view = ObserverView {
            frame: view_frame,
            mask: None,
            pose: Some(ObserverViewPose {
                center: [0.0, center_y, 0.0],
                world_to_camera: [[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0]],
                fx,
                fy,
                cx,
                cy,
            }),
            depth: Some(depth),
        };
        let masks = vec![None; frames.len()];
        let world = observe_world_with_observer_config(&frames, &masks, &[view], &appearance)
            .expect("rectified motif world");
        assert_eq!(world.regions.len(), 1);
        let support = world.regions[0].support.as_ref().expect("support");
        assert_eq!(support.support_space, SupportSpace::Metric3D);
        let wall_material = support.support_materials[1] as usize;
        let wall_order = world
            .materials
            .get(wall_material)
            .and_then(|material| material.appearance.as_ref())
            .map(|appearance| appearance.order)
            .expect("wall order");
        let order_json = serde_json::to_value(wall_order).expect("order json");
        let grid = order_json
            .get("grid")
            .and_then(|value| value.as_array())
            .expect("rectified wall must measure a symbolic grid");
        assert_eq!(grid.len(), 8);
        let mut faces = 0usize;
        let mut mortar = 0usize;
        for row in grid {
            let row = row.as_array().expect("grid row");
            assert_eq!(row.len(), 8);
            for cell in row {
                let cell = cell.as_u64().expect("grid cell") as u8;
                assert_eq!(cell & 0x30, 0, "reserved grid bits must stay zero");
                match cell >> 6 {
                    1 => mortar += 1,
                    2 | 3 => faces += 1,
                    _ => {}
                }
            }
        }
        assert!(faces > 0 && mortar > 0, "grid separates faces ({faces}) and mortar ({mortar})");
        let meta = order_json
            .get("grid_meta")
            .and_then(|value| value.as_array())
            .expect("grid metadata");
        assert_eq!(meta.len(), 4);
        let meta = |index: usize| meta[index].as_f64().expect("meta number");
        assert!(meta(0) > 0.5, "grid fill {}", meta(0));
        assert!(meta(1) > 0.0, "grid confidence {}", meta(1));
        assert!(meta(2) > 0.05, "grid contrast {}", meta(2));
        let harmonics = order_json
            .get("harmonics")
            .and_then(|value| value.as_array())
            .expect("harmonic basis");
        assert_eq!(harmonics.len(), 8);
        assert!(harmonics.iter().all(|value| value.as_f64().is_some()));
        let planar = observe_world_with_observer_config(&frames, &masks, &[], &appearance)
            .expect("planar fallback world");
        assert!(
            planar.materials.iter().all(|material| material
                .appearance
                .as_ref()
                .map_or(true, |appearance| serde_json::to_value(appearance.order)
                    .ok()
                    .and_then(|value| value.get("grid").cloned())
                    .is_none())),
            "planar pose/depth-free capture must keep periodic-statistics fallback only"
        );
    }

    #[test]
    fn live_observer_residual_improves_measured_wall_form_without_hue_roles() {
        let mut frames = Vec::new();
        for _ in 0..4 {
            let mut frame = synthetic_room([120, 120, 120], [112, 112, 112], [55, 55, 55]);
            for y in 42..116 {
                for x in 32..288 {
                    frame.rgb[y * frame.width + x] = if (x / 4 + y / 5) % 2 == 0 {
                        [170, 170, 170]
                    } else {
                        [80, 80, 80]
                    };
                }
            }
            frames.push(frame);
        }
        let world = observe_world(&frames).expect("observed world");
        assert_eq!(world.regions.len(), 1);
        let residual = world.residual.as_ref().expect("residual summary");
        residual.validate().unwrap();
        assert!(residual.steps >= 1 && residual.steps <= 10);
        assert!(residual.updated_materials >= 1);
        assert_eq!(residual.skipped_inferred, 0);
        assert_eq!(residual.skipped_radiance, 0);
        assert!(residual.mean_delta_after < residual.mean_delta_before);
        assert!(residual.converged);
        let decision = residual.acceptance.as_ref().expect("acceptance decision");
        decision.validate().unwrap();
        assert!(decision.accepted);
        assert!(decision.acceptance.heldout_error_after < decision.acceptance.heldout_error_before);
        assert!(decision.acceptance.consistency_after < decision.acceptance.consistency_before);
        assert_eq!(decision.channels.len(), 6);
        assert!(decision.channels.iter().any(|channel| channel.measured));
        // Reproduce the source-pixel wall target independently.
        let mut stat = BandStat::default();
        for frame in &frames {
            let (x0, x1, y0, y1) = world_bounds(frame).expect("world bounds");
            let h = y1 - y0;
            stat.add_rect(
                frame,
                x0,
                x1,
                y0 + (h * 30) / 100,
                y0 + (h * 70) / 100,
                None,
            );
        }
        let mut measured = stat.to_spatial_form();
        let first = &frames[0];
        let (x0, x1, y0, y1) = world_bounds(first).expect("world bounds");
        let h = y1 - y0;
        measured.component_size_mean = component_size_mean(
            first,
            x0,
            x1,
            y0 + (h * 30) / 100,
            y0 + (h * 70) / 100,
            None,
        );
        let wall_index = world.regions[0].materials[0] as usize;
        let appearance = world.materials[wall_index]
            .appearance
            .as_ref()
            .expect("observed wall appearance");
        let prior = appearance.prior_spatial_form.expect("prediction prior");
        let before = crate::residual_refine::form_delta(&prior, &measured);
        let after = crate::residual_refine::form_delta(&appearance.spatial_form, &measured);
        assert!(before > 1.0e-3, "prior must mismatch measured form: {before}");
        assert!(
            after < before * 0.05,
            "residual must fold measured wall detail: {before} -> {after}"
        );
        let direction = measured.edge_density - prior.edge_density;
        let moved = appearance.spatial_form.edge_density - prior.edge_density;
        assert!(
            direction * moved > 0.0,
            "edge residual moved {prior:?} -> {} toward {measured:?}",
            appearance.spatial_form.edge_density
        );
        assert_eq!(
            world.surface_forms()[wall_index].spatial,
            appearance.spatial_form
        );
        assert_eq!(appearance.provenance.origin, Origin::Observed);
        assert_eq!(observe_world(&frames).expect("deterministic repeat"), world);
    }

    #[test]
    fn door_form_is_measured_from_wall_set_geometry_not_hue() {
        let mut frames = Vec::new();
        for _ in 0..4 {
            let mut frame = synthetic_room([120, 120, 120], [112, 112, 112], [55, 55, 55]);
            // Neutral panel seams plus a tall door-like inset in the wall band.
            for y in 16..140 {
                for x in 32..288 {
                    if x % 64 == 0 || y % 50 == 0 {
                        frame.rgb[y * frame.width + x] = [96, 96, 96];
                    }
                }
            }
            for y in 56..102 {
                for x in 150..184 {
                    frame.rgb[y * frame.width + x] = [230, 230, 230];
                }
            }
            frames.push(frame);
        }
        let world = observe_world(&frames).expect("door world");
        assert_eq!(world.regions.len(), 1);
        let wall_form = world.regions[0].wall_form;
        assert_ne!(
            wall_form, MATERIAL_FORM_DOOR,
            "the wall p-set is not itself a door form"
        );
        let door_materials: Vec<&ObservedMaterial> = world
            .features
            .iter()
            .filter(|feature| feature.support == 1)
            .map(|feature| &world.materials[feature.material as usize])
            .filter(|material| material.form == MATERIAL_FORM_DOOR)
            .collect();
        assert!(
            !door_materials.is_empty(),
            "door-like wall inset must be classified as door form; wall form {wall_form}; features {:?}",
            world
                .features
                .iter()
                .map(|f| (f.support, f.material, world.materials[f.material as usize].form, f.anchor))
                .collect::<Vec<_>>()
        );
        assert_ne!(door_materials[0].form, MATERIAL_FORM_PANEL);
        assert_ne!(door_materials[0].form, 0);
        let door_appearance = door_materials[0].appearance.as_ref().expect("door appearance");
        assert!(door_appearance.spatial_form.contrast > 0.0);
        assert!(door_materials[0].roughness > 0.0);
        assert_eq!(observe_world(&frames).expect("repeat"), world);
    }

    #[test]
    fn material_spatial_psets_and_portal_geometry_measure_form_without_hue_roles() {
        let mut frames = Vec::new();
        // Neutral gray grille room with a central dark wall-band gap.
        for _ in 0..4 {
            let mut frame = synthetic_room([120, 120, 120], [112, 112, 112], [55, 55, 55]);
            for y in 42..116 {
                for x in 32..288 {
                    let gap = (140..180).contains(&x);
                    let stripe = (x / 4) % 2 == 0;
                    frame.rgb[y * frame.width + x] = if gap {
                        [55, 55, 55]
                    } else if stripe {
                        [160, 160, 160]
                    } else {
                        [80, 80, 80]
                    };
                }
            }
            frames.push(frame);
        }
        // Separate neutral smooth room (brightness differs, no hue semantics).
        for _ in 0..4 {
            frames.push(synthetic_room(
                [105, 105, 105],
                [112, 112, 112],
                [55, 55, 55],
            ));
        }
        let world = observe_world(&frames).expect("two neutral rooms");
        assert_eq!(world.regions.len(), 2);
        let wall_stats = |region: &ObservedRegion| -> SpatialFormStats {
            world.materials[region.materials[0] as usize]
                .appearance
                .as_ref()
                .expect("material appearance")
                .spatial_form
        };
        let stats: Vec<SpatialFormStats> = world.regions.iter().map(wall_stats).collect();
        let textured = if stats[0].edge_density > stats[1].edge_density {
            0
        } else {
            1
        };
        let smooth = 1 - textured;
        assert!(
            stats[textured].edge_density > stats[smooth].edge_density * 1.5,
            "textured grille must carry higher edge density: {:?}",
            stats
        );
        assert!(
            stats[textured].band_energy != stats[smooth].band_energy,
            "multi-scale band energies must discriminate form"
        );
        let portals: Vec<PortalGeometry> = world
            .regions
            .iter()
            .filter_map(|region| region.support.as_ref().and_then(|support| support.portal))
            .collect();
        assert!(!portals.is_empty(), "wall gap must produce portal geometry");
        assert!(portals.iter().all(|portal| {
            portal.width_share > 0.0
                && portal.width_share <= 1.0
                && portal.height_share.is_finite()
                && (0.0..=1.0).contains(&portal.height_share)
                && portal.offset_share.abs() <= 0.5
                && (0.0..=1.0).contains(&portal.open_sky_share)
                && portal.open_sky_share == 0.0
        }));
        assert!(
            world
                .regions
                .iter()
                .all(|region| region
                    .support
                    .as_ref()
                    .is_some_and(|support| support.sky_openness == 0.0)),
            "planar fallback must not turn top-band heuristic into open sky"
        );
        for contact in &world.contacts {
            let relation = contact.relation.as_ref().expect("contact relation detail");
            assert_eq!(relation.provenance.origin, Origin::Observed);
            assert!(relation.confidence > 0.0 && relation.confidence <= 1.0);
        }
        let atlas_slots: std::collections::BTreeSet<u16> = world
            .materials
            .iter()
            .filter_map(|material| material.appearance.as_ref())
            .map(|appearance| appearance.appearance.atlas_slot)
            .collect();
        assert_eq!(
            atlas_slots.len(),
            world.materials.len(),
            "every material p-set must own a distinct atlas slot"
        );
        let graph = world.contact_graph_metrics();
        assert_eq!(graph.regions, 2);
        assert!(graph.chronology_contact_coverage.is_finite());
    }

    fn paint_rect(
        frame: &mut RoomFrame,
        x0: usize,
        x1: usize,
        y0: usize,
        y1: usize,
        colour: [u8; 3],
    ) {
        for y in y0..y1.min(frame.height) {
            for x in x0..x1.min(frame.width) {
                frame.rgb[y * frame.width + x] = colour;
            }
        }
    }

    fn nearest_feature<'a>(
        world: &'a ObservedWorld,
        support: u16,
        anchor: [f32; 2],
    ) -> &'a ObservedFeature {
        world
            .features
            .iter()
            .filter(|feature| feature.support == support)
            .min_by(|a, b| {
                let da = (a.anchor[0] - anchor[0]).powi(2) + (a.anchor[1] - anchor[1]).powi(2);
                let db = (b.anchor[0] - anchor[0]).powi(2) + (b.anchor[1] - anchor[1]).powi(2);
                da.total_cmp(&db)
            })
            .expect("feature on support")
    }

    #[test]
    fn localized_wall_and_floor_objects_fill_measured_object_detail() {
        let mut frames = Vec::new();
        for _ in 0..4 {
            let mut frame = synthetic_room([80, 90, 100], [90, 90, 90], [35, 35, 35]);
            // Horizontal localized object on the wall band.
            paint_rect(&mut frame, 120, 168, 62, 86, [230, 190, 50]);
            // Horizontal localized object on the floor band.
            paint_rect(&mut frame, 100, 160, 127, 138, [240, 60, 40]);
            frames.push(frame);
        }
        let world = observe_world(&frames).expect("observed object world");
        assert_eq!(world.regions.len(), 1);

        let wall = nearest_feature(&world, 1, [-0.0625, 0.468]);
        let wall_object = wall.object.as_ref().expect("wall object detail");
        assert!(
            (wall.anchor[0] + 0.0625).abs() < 0.04,
            "wall anchor {:?}",
            wall.anchor
        );
        assert!(
            (wall.anchor[1] - 0.468).abs() < 0.07,
            "wall v {:?}",
            wall.anchor
        );
        assert!(
            wall.half_extent[0] > 0.05 && wall.half_extent[0] < 0.16,
            "wall extent {:?}",
            wall.half_extent
        );
        assert_eq!(wall_object.attachment, ObjectAttachment::Surface);
        assert_eq!(wall_object.temporal, TemporalMode::Static);
        assert!(!wall_object.observer_attached);
        assert!(wall_object.orientation.is_some());
        let orientation = wall_object.orientation.unwrap();
        assert!(
            orientation[0].abs() > 0.8,
            "horizontal wall object orientation {orientation:?}"
        );
        assert!(wall_object.relief.is_some_and(|r| r > 0.1));
        assert!(wall_object.lifetime_s.is_some());
        assert!(wall_object.anchor_world.is_none());
        assert!(wall_object.extent_world.is_none());
        assert!(wall_object.depth.is_none());
        assert_eq!(wall.provenance.origin, Origin::Observed);
        assert_eq!(
            wall.provenance.producer,
            crate::provenance::ProducerRelation::ObservedEvidence
        );
        let material = world.materials[wall.material as usize]
            .appearance
            .as_ref()
            .expect("feature material appearance");
        assert!(material.spatial_form.roughness > 0.0);

        let floor = nearest_feature(&world, 0, [-0.117, 0.5]);
        let floor_object = floor.object.as_ref().expect("floor object detail");
        assert!(
            (floor.anchor[1] - 0.5).abs() < 0.25,
            "floor v {:?}",
            floor.anchor
        );
        assert!(
            floor.half_extent[0] > 0.05,
            "floor extent {:?}",
            floor.half_extent
        );
        assert_eq!(floor_object.attachment, ObjectAttachment::Surface);
        assert_eq!(floor_object.temporal, TemporalMode::Static);
        let floor_orientation = floor_object.orientation.expect("floor orientation");
        assert!(floor_orientation[0].abs() > 0.8);
        assert!(floor_object.relief.is_some_and(|r| r > 0.05));
        assert!(floor_object.anchor_world.is_none());
        assert!(floor_object.extent_world.is_none());
        assert!(floor_object.depth.is_none());

        assert_eq!(observe_world(&frames).expect("repeat"), world);
    }

    #[test]
    fn measured_feature_silhouette_preserves_mask_aspect_and_attachment_bounds() {
        use crate::observed_world::FeatureSilhouette;
        let mut frames = Vec::new();
        for _ in 0..4 {
            let mut frame = synthetic_room([80, 90, 100], [90, 90, 90], [35, 35, 35]);
            // A clipped-corner wall fixture: non-rectangular silhouette, no
            // longer a plain rectangle, with enough pixels for a static track.
            paint_rect(&mut frame, 120, 156, 56, 88, [230, 190, 50]);
            for y in 56..64 {
                for x in 120..128 {
                    frame.rgb[y * frame.width + x] = [80, 90, 100];
                }
            }
            for y in 80..88 {
                for x in 148..156 {
                    frame.rgb[y * frame.width + x] = [80, 90, 100];
                }
            }
            frames.push(frame);
        }
        let world = observe_world(&frames).expect("silhouette feature world");
        let feature = world
            .features
            .iter()
            .find(|feature| {
                feature.support == 1
                    && feature
                        .object
                        .as_ref()
                        .and_then(|object| object.silhouette)
                        .is_some()
            })
            .expect("measured wall feature silhouette");
        let object = feature.object.as_ref().expect("object detail");
        let silhouette = object.silhouette.expect("silhouette record");
        silhouette.validate().expect("valid silhouette");
        assert_eq!(silhouette.occupancy, FeatureSilhouette::occupancy_of(&silhouette.mask));
        assert!(silhouette.occupancy > 0.25 && silhouette.occupancy < 0.98);
        assert!(silhouette.mask.iter().any(|row| row.count_ones() < 8));
        assert!(silhouette.aspect > 0.25 && silhouette.aspect <= 4.0);
        assert!(silhouette.orientation.is_finite());
        assert!(silhouette.attachment_depth > 0.0);
        assert!(silhouette.attachment_depth.abs() <= silhouette.bevel + 1.0e-4);
        assert!(silhouette.bevel <= 0.06);
        assert!(silhouette.outline > 0.0 && silhouette.outline <= 1.0);
        let json = serde_json::to_value(&feature.object).expect("object json");
        assert_eq!(json["silhouette"]["mask"].as_array().map(Vec::len), Some(8));
        let decoded: crate::observed_world::ObjectDetail =
            serde_json::from_value(json).expect("decode silhouette");
        assert_eq!(decoded.silhouette, Some(silhouette));
    }

    #[test]
    fn tracked_world_objects_separate_static_moving_and_animated_modes() {
        let mut frames = Vec::new();
        for k in 0..4usize {
            let mut frame = synthetic_room([80, 90, 100], [90, 90, 90], [35, 35, 35]);
            // Static wall object.
            paint_rect(&mut frame, 60, 88, 60, 78, [230, 190, 50]);
            // Moving floor object: shifts 8 px per frame.
            let mx = 80 + 8 * k;
            paint_rect(&mut frame, mx, mx + 36, 127, 137, [240, 60, 40]);
            // Animated ceiling object: alternating size/area.
            if k % 2 == 0 {
                paint_rect(&mut frame, 180, 200, 18, 26, [140, 240, 140]);
            } else {
                paint_rect(&mut frame, 174, 210, 18, 28, [140, 240, 140]);
            }
            frames.push(frame);
        }
        let world = observe_world(&frames).expect("tracked modes world");
        assert_eq!(world.regions.len(), 1);
        let static_feature = nearest_feature(&world, 1, [-0.25, 0.46]);
        let moving_feature = nearest_feature(&world, 0, [-0.19, 0.5]);
        let animated_feature = nearest_feature(&world, 2, [0.12, 0.5]);
        let static_detail = static_feature.object.as_ref().unwrap();
        let moving_detail = moving_feature.object.as_ref().unwrap();
        let animated_detail = animated_feature.object.as_ref().unwrap();
        assert_eq!(static_detail.temporal, TemporalMode::Static);
        assert_eq!(moving_detail.temporal, TemporalMode::Moving);
        assert_eq!(animated_detail.temporal, TemporalMode::Animated);
        for detail in [static_detail, moving_detail, animated_detail] {
            assert_eq!(detail.attachment, ObjectAttachment::Surface);
            assert!(!detail.observer_attached);
            let life = detail.lifetime_s.expect("lifetime");
            assert!(life[0] <= life[1]);
            assert!(detail.relief.is_some());
            assert!(detail.orientation.is_some());
        }
        assert!(static_detail.lifetime_s.unwrap()[1] > static_detail.lifetime_s.unwrap()[0]);
        assert!(moving_detail.lifetime_s.unwrap()[1] > moving_detail.lifetime_s.unwrap()[0]);
        assert!(animated_detail.cadence_hz.is_some());
        assert_eq!(observe_world(&frames).expect("repeat"), world);
    }

    #[test]
    fn observer_masks_become_separate_attached_or_free_processes() {
        let mut frames = Vec::new();
        let mut masks = Vec::new();
        for _ in 0..4 {
            let mut frame = synthetic_room([80, 90, 100], [90, 90, 90], [35, 35, 35]);
            // A dim world object on the wall, plus a bright observer-layer box.
            paint_rect(&mut frame, 200, 228, 60, 78, [180, 120, 60]);
            paint_rect(&mut frame, 110, 150, 50, 80, [250, 220, 60]);
            let mut mask = vec![false; frame.width * frame.height];
            for y in 50..80 {
                for x in 110..150 {
                    mask[y * frame.width + x] = true;
                }
            }
            frames.push(frame);
            masks.push(Some(mask));
        }
        let world =
            observe_world_with_observer(&frames, &masks, &[]).expect("masked observer world");
        let surface: Vec<&ObservedFeature> = world
            .features
            .iter()
            .filter(|feature| {
                feature
                    .object
                    .as_ref()
                    .is_some_and(|object| !object.observer_attached)
            })
            .collect();
        let observer: Vec<&ObservedFeature> = world
            .features
            .iter()
            .filter(|feature| {
                feature
                    .object
                    .as_ref()
                    .is_some_and(|object| object.observer_attached)
            })
            .collect();
        assert_eq!(surface.len(), 1, "one world-surface object");
        assert_eq!(observer.len(), 1, "one observer-attached process");
        let surface_detail = surface[0].object.as_ref().unwrap();
        let observer_detail = observer[0].object.as_ref().unwrap();
        assert_eq!(surface_detail.attachment, ObjectAttachment::Surface);
        assert_eq!(surface_detail.temporal, TemporalMode::Static);
        assert_eq!(
            surface[0].provenance.producer,
            crate::provenance::ProducerRelation::ObservedEvidence
        );
        assert!(matches!(
            observer_detail.attachment,
            ObjectAttachment::CameraViewport | ObjectAttachment::CameraHeld
        ));
        assert_eq!(observer_detail.temporal, TemporalMode::ObserverAttached);
        assert!(matches!(
            observer[0].provenance.producer,
            crate::provenance::ProducerRelation::ObserverViewport
                | crate::provenance::ProducerRelation::ObserverHeld
        ));
        assert_ne!(
            observer[0].provenance.producer,
            surface[0].provenance.producer
        );
        // Observer layer never enters world-surface ownership or luminaire stats.
        let region = &world.regions[0];
        let support = region.support.as_ref().expect("region support");
        let observer_index = world
            .features
            .iter()
            .position(|feature| {
                feature
                    .object
                    .as_ref()
                    .is_some_and(|object| object.observer_attached)
            })
            .unwrap() as u16;
        assert!(!support.feature_refs.contains(&observer_index));
        assert_eq!(region.features_by_support[1], 1);
        assert!(region.max_feature_emission < observer[0].emission);
        assert_eq!(
            observe_world_with_observer(&frames, &masks, &[]).expect("repeat"),
            world
        );

        // A moving mask track is a free world actor process, not an attached
        // HUD/viewmodel layer, and still never enters world surfaces.
        let mut moving_frames = Vec::new();
        let mut moving_masks = Vec::new();
        for k in 0..4usize {
            let frame = synthetic_room([80, 90, 100], [90, 90, 90], [35, 35, 35]);
            let mut mask = vec![false; frame.width * frame.height];
            let x0 = 80 + 10 * k;
            for y in 60..90 {
                for x in x0..x0 + 30 {
                    mask[y * frame.width + x] = true;
                }
            }
            moving_frames.push(frame);
            moving_masks.push(Some(mask));
        }
        let moving_world = observe_world_with_observer(&moving_frames, &moving_masks, &[])
            .expect("moving actor mask world");
        let actor = moving_world
            .features
            .iter()
            .find(|feature| {
                feature
                    .object
                    .as_ref()
                    .is_some_and(|object| object.attachment == ObjectAttachment::Free)
            })
            .expect("free actor process");
        let actor_detail = actor.object.as_ref().unwrap();
        assert!(!actor_detail.observer_attached);
        assert_eq!(actor_detail.temporal, TemporalMode::Moving);
        assert!(actor_detail.lifetime_s.is_some());
        let region = &moving_world.regions[0];
        assert_eq!(region.features_by_support[1], 0);
        assert!(region.support.as_ref().unwrap().feature_refs.is_empty());
    }

    #[test]
    fn metric_depth_lifts_wall_object_world_fields() {
        let mut frames = Vec::new();
        for _ in 0..4 {
            let mut frame = synthetic_room([80, 90, 100], [90, 90, 90], [35, 35, 35]);
            paint_rect(&mut frame, 120, 168, 60, 84, [230, 190, 50]);
            frames.push(frame);
        }
        let view_frame = frames[0].clone();
        let width = view_frame.width;
        let height = view_frame.height;
        let (x0, x1, y0, y1) = world_bounds(&view_frame).expect("world bounds");
        let h = y1 - y0;
        let ceil_max = y0 + (h * 10) / 100;
        let floor_y0 = y0 + (h * 88) / 100;
        let fx = 160.0f32;
        let fy = 160.0f32;
        let cx = width as f32 * 0.5;
        let cy = height as f32 * 0.5;
        let center_y = 1.5f32;
        let wall_z = 4.0f32;
        let ceiling_y = 3.0f32;
        let mut depth = vec![wall_z; width * height];
        for y in 0..height {
            let yc = (y as f32 + 0.5 - cy) / fy;
            for x in 0..width {
                if x < x0 || x >= x1 {
                    depth[y * width + x] = 0.0;
                } else if y < ceil_max && yc < -1.0e-4 {
                    depth[y * width + x] = (ceiling_y - center_y) / (-yc);
                } else if y >= floor_y0 && yc > 1.0e-4 {
                    depth[y * width + x] = center_y / yc;
                } else {
                    depth[y * width + x] = wall_z;
                }
            }
        }
        // Localized object protrudes from the wall in depth evidence.
        for y in 60..84 {
            for x in 120..168 {
                depth[y * width + x] = wall_z - 0.6;
            }
        }
        let view = ObserverView {
            frame: view_frame,
            mask: None,
            pose: Some(ObserverViewPose {
                center: [0.0, center_y, 0.0],
                world_to_camera: [[1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0]],
                fx,
                fy,
                cx,
                cy,
            }),
            depth: Some(depth),
        };
        let world = observe_world_with_observer(&frames, &vec![None; frames.len()], &[view])
            .expect("metric object world");
        let support = world.regions[0].support.as_ref().unwrap();
        assert_eq!(support.support_space, SupportSpace::Metric3D);
        let feature = nearest_feature(&world, 1, [-0.0625, 0.468]);
        let detail = feature.object.as_ref().unwrap();
        assert!(
            detail
                .anchor_world
                .is_some_and(|a| a.iter().all(|v| v.is_finite()))
        );
        assert!(
            detail
                .extent_world
                .is_some_and(|e| { e.iter().all(|v| v.is_finite() && *v > 0.0) })
        );
        assert!(detail.depth.is_some_and(|d| d > 2.0 && d < 5.0));
        assert!(detail.relief.is_some_and(|r| r > 0.05));
        assert!(
            detail.orientation.is_some_and(|o| {
                (o[0] * o[0] + o[1] * o[1] + o[2] * o[2] - 1.0).abs() < 1.0e-3
            })
        );
        assert_eq!(
            observe_world_with_observer(&frames, &vec![None; frames.len()], &[])
                .expect("planar repeat")
                .features[0]
                .object
                .as_ref()
                .unwrap()
                .anchor_world,
            None
        );
    }

    fn mask_box(frame: &RoomFrame, x0: usize, x1: usize, y0: usize, y1: usize) -> Vec<bool> {
        let mut mask = vec![false; frame.width * frame.height];
        for y in y0..y1.min(frame.height) {
            for x in x0..x1.min(frame.width) {
                mask[y * frame.width + x] = true;
            }
        }
        mask
    }

    fn track_features(world: &ObservedWorld) -> Vec<&ObservedFeature> {
        world
            .features
            .iter()
            .filter(|feature| feature.track.is_some())
            .collect()
    }

    #[test]
    fn process_tracks_carry_silhouette_trajectory_iou_and_lifetime_events() {
        // Static observer-attached layer across the whole observed sequence.
        let mut static_frames = Vec::new();
        let mut static_masks = Vec::new();
        for _ in 0..4 {
            let frame = synthetic_room([80, 90, 100], [90, 90, 90], [35, 35, 35]);
            static_masks.push(Some(mask_box(&frame, 110, 150, 50, 80)));
            static_frames.push(frame);
        }
        let static_world = observe_world_with_observer(&static_frames, &static_masks, &[])
            .expect("static observer track");
        let static_features = track_features(&static_world);
        assert_eq!(static_features.len(), 1);
        let static_track = static_features[0].track.as_ref().unwrap();
        let static_detail = static_features[0].object.as_ref().unwrap();
        assert!(static_detail.observer_attached);
        assert_eq!(static_detail.temporal, TemporalMode::ObserverAttached);
        assert_eq!(static_track.samples.len(), 4);
        assert_eq!(static_track.trajectory.samples, 4);
        assert!(static_track.iou_confidence > 0.9);
        assert!(static_track.events.is_empty());
        assert_eq!(static_track.samples[0].bbox, static_track.samples[3].bbox);
        assert!(static_track.samples.iter().all(|sample| {
            sample.silhouette_fill > 0.9 && sample.area_share > 0.0 && sample.scale[0] > 0.0
        }));
        static_track.validate().unwrap();
        assert_eq!(
            observe_world_with_observer(&static_frames, &static_masks, &[])
                .expect("repeat")
                .features,
            static_world.features
        );

        // Free moving actor across the whole sequence: trajectory advances.
        let mut moving_frames = Vec::new();
        let mut moving_masks = Vec::new();
        for k in 0..4usize {
            let frame = synthetic_room([80, 90, 100], [90, 90, 90], [35, 35, 35]);
            let x0 = 80 + 12 * k;
            moving_masks.push(Some(mask_box(&frame, x0, x0 + 30, 60, 90)));
            moving_frames.push(frame);
        }
        let moving_world = observe_world_with_observer(&moving_frames, &moving_masks, &[])
            .expect("moving actor track");
        let moving_features = track_features(&moving_world);
        assert_eq!(moving_features.len(), 1);
        let moving = moving_features[0];
        let moving_detail = moving.object.as_ref().unwrap();
        assert_eq!(moving_detail.attachment, ObjectAttachment::Free);
        assert!(!moving_detail.observer_attached);
        let moving_track = moving.track.as_ref().unwrap();
        assert_eq!(moving_track.samples.len(), 4);
        assert!(moving_track.trajectory.endpoint_displacement > 0.05);
        assert!(
            moving_track.trajectory.path_length
                >= moving_track.trajectory.endpoint_displacement - 1.0e-5
        );
        assert!(
            moving_track.trajectory.start_anchor[0] < moving_track.trajectory.end_anchor[0],
            "free actor trajectory must advance across the window"
        );
        assert!(moving_track.samples[0].bbox != moving_track.samples[3].bbox);
        assert!(moving_track.events.is_empty());

        // Mid-sequence appearance and disappearance with frame/lifetime/provenance.
        let mut event_frames = Vec::new();
        let mut event_masks = Vec::new();
        for k in 0..4usize {
            let frame = synthetic_room([80, 90, 100], [90, 90, 90], [35, 35, 35]);
            let mask = if (1..=2).contains(&k) {
                mask_box(&frame, 120, 160, 55, 85)
            } else {
                vec![false; frame.width * frame.height]
            };
            event_masks.push(Some(mask));
            event_frames.push(frame);
        }
        let event_world = observe_world_with_observer(&event_frames, &event_masks, &[])
            .expect("appearing process");
        let event_features = track_features(&event_world);
        assert_eq!(event_features.len(), 1);
        let event_feature = event_features[0];
        let event_track = event_feature.track.as_ref().unwrap();
        assert_eq!(event_track.samples.len(), 2);
        assert_eq!(event_track.trajectory.start_frame, 1);
        assert_eq!(event_track.trajectory.end_frame, 2);
        let appearance = event_track
            .events
            .iter()
            .find(|event| event.kind == TrackEventKind::Appearance)
            .expect("appearance event");
        let disappearance = event_track
            .events
            .iter()
            .find(|event| event.kind == TrackEventKind::Disappearance)
            .expect("disappearance event");
        assert_eq!(appearance.frame, 1);
        assert_eq!(appearance.lifetime_s, Some([1.0, 2.0]));
        assert_eq!(appearance.provenance, event_feature.provenance);
        assert_eq!(disappearance.frame, 2);
        assert_eq!(disappearance.lifetime_s, Some([1.0, 2.0]));
        assert_eq!(disappearance.provenance, event_feature.provenance);
        assert_eq!(
            observe_world_with_observer(&event_frames, &event_masks, &[])
                .expect("repeat")
                .features,
            event_world.features
        );
    }

    #[test]
    fn process_tracks_record_fission_and_fusion_honestly() {
        // Fission: one component splits into two components that persist.
        let mut fission_frames = Vec::new();
        let mut fission_masks = Vec::new();
        for k in 0..4usize {
            let frame = synthetic_room([80, 90, 100], [90, 90, 90], [35, 35, 35]);
            let mask = if k < 2 {
                mask_box(&frame, 100, 180, 60, 90)
            } else {
                let mut mask = mask_box(&frame, 100, 138, 60, 90);
                let right = mask_box(&frame, 142, 180, 60, 90);
                for (a, b) in mask.iter_mut().zip(right) {
                    *a |= b;
                }
                mask
            };
            fission_masks.push(Some(mask));
            fission_frames.push(frame);
        }
        let fission_world = observe_world_with_observer(&fission_frames, &fission_masks, &[])
            .expect("fission world");
        let fission_features = track_features(&fission_world);
        assert_eq!(fission_features.len(), 2);
        let fission_events: Vec<(&ObservedFeature, &TrackEvent)> = fission_features
            .iter()
            .flat_map(|feature| {
                feature
                    .track
                    .as_ref()
                    .unwrap()
                    .events
                    .iter()
                    .filter(|event| event.kind == TrackEventKind::Fission)
                    .map(move |event| (*feature, event))
            })
            .collect();
        assert_eq!(fission_events.len(), 2, "parent and child record fission");
        for (feature, event) in &fission_events {
            assert_eq!(event.frame, 2);
            assert!(event.related_anchor.is_some());
            assert_eq!(event.provenance, feature.provenance);
            assert_eq!(event.lifetime_s, feature.object.unwrap().lifetime_s);
        }
        assert_eq!(
            observe_world_with_observer(&fission_frames, &fission_masks, &[])
                .expect("repeat")
                .features,
            fission_world.features
        );

        // Fusion: two components merge into one component that persists.
        let mut fusion_frames = Vec::new();
        let mut fusion_masks = Vec::new();
        for k in 0..4usize {
            let frame = synthetic_room([80, 90, 100], [90, 90, 90], [35, 35, 35]);
            let mask = if k < 2 {
                let mut mask = mask_box(&frame, 90, 128, 60, 90);
                let right = mask_box(&frame, 152, 190, 60, 90);
                for (a, b) in mask.iter_mut().zip(right) {
                    *a |= b;
                }
                mask
            } else {
                mask_box(&frame, 90, 190, 60, 90)
            };
            fusion_masks.push(Some(mask));
            fusion_frames.push(frame);
        }
        let fusion_world = observe_world_with_observer(&fusion_frames, &fusion_masks, &[])
            .expect("fusion world");
        let fusion_features = track_features(&fusion_world);
        assert_eq!(fusion_features.len(), 2);
        let fusion_events: Vec<(&ObservedFeature, &TrackEvent)> = fusion_features
            .iter()
            .flat_map(|feature| {
                feature
                    .track
                    .as_ref()
                    .unwrap()
                    .events
                    .iter()
                    .filter(|event| event.kind == TrackEventKind::Fusion)
                    .map(move |event| (*feature, event))
            })
            .collect();
        assert_eq!(fusion_events.len(), 2, "absorbed and surviving tracks record fusion");
        for (feature, event) in &fusion_events {
            assert_eq!(event.frame, 2);
            assert!(event.related_anchor.is_some());
            assert_eq!(event.provenance, feature.provenance);
        }
        // World-surface objects stay unchanged: no track evidence is attached.
        let mut surface_frames = Vec::new();
        for _ in 0..4 {
            let mut frame = synthetic_room([80, 90, 100], [90, 90, 90], [35, 35, 35]);
            paint_rect(&mut frame, 120, 168, 62, 86, [230, 190, 50]);
            surface_frames.push(frame);
        }
        let surface_world = observe_world(&surface_frames).expect("surface world");
        assert!(surface_world
            .features
            .iter()
            .all(|feature| feature.track.is_none()));
        assert_eq!(
            observe_world_with_observer(&fusion_frames, &fusion_masks, &[])
                .expect("repeat")
                .features,
            fusion_world.features
        );
    }
    #[test]
    fn spatial_places_are_pose_driven_not_palette_driven() {
        let blue = synthetic_room([40, 70, 170], [110, 110, 110], [45, 45, 45]);
        let red = synthetic_room([170, 40, 30], [110, 110, 110], [45, 45, 45]);
        let pose_at = |center: [f32; 3]| ObserverViewPose {
            center,
            world_to_camera: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            fx: 200.0,
            fy: 200.0,
            cx: 160.0,
            cy: 100.0,
        };
        let far_views = vec![
            ObserverView {
                frame: blue.clone(),
                mask: None,
                pose: Some(pose_at([0.0, 0.0, 0.0])),
                depth: None,
            },
            ObserverView {
                frame: blue.clone(),
                mask: None,
                pose: Some(pose_at([8.0, 0.0, 0.0])),
                depth: None,
            },
        ];
        let far_world = observe_world_with_observer(
            &[blue.clone(), blue.clone()],
            &[None, None],
            &far_views,
        )
        .expect("far spatial world");
        assert_eq!(far_world.regions.len(), 2, "same palette in two places stays two places");
        assert_eq!(far_world.contacts.len(), 1);
        assert!(
            far_world.contacts[0]
                .relation
                .and_then(|relation| relation.motor)
                .is_some(),
            "spatial contact carries a measured camera transit motor"
        );
        let same_pose_views = vec![
            ObserverView {
                frame: blue.clone(),
                mask: None,
                pose: Some(pose_at([0.0, 0.0, 0.0])),
                depth: None,
            },
            ObserverView {
                frame: red.clone(),
                mask: None,
                pose: Some(pose_at([0.0, 0.0, 0.0])),
                depth: None,
            },
        ];
        let same_world = observe_world_with_observer(
            &[blue, red],
            &[None, None],
            &same_pose_views,
        )
        .expect("same-place world");
        assert_eq!(same_world.regions.len(), 1, "palette change in one place stays one place");
    }

    #[test]
    fn material_interning_preserves_measured_spatial_form_differences() {
        let mut set = ObservedRoomSet {
            materials: Vec::new(),
            rooms: Vec::new(),
            features: Vec::new(),
        };
        let mut material_support = Vec::new();
        let mut material_spatial = Vec::new();
        let mut material_radiance = Vec::new();
        let mut material_holdout = Vec::new();
        let mut material_emission = Vec::new();
        let mut material_coverage = Vec::new();
        let mut material_order = Vec::new();
        let base = material_from_radiance([105.0, 110.0, 92.0], 1.0);
        let smooth = SpatialFormStats {
            band_energy: [0.50, 0.20, 0.10, 0.20],
            edge_density: 0.02,
            contrast: 0.08,
            orientation_anisotropy: 0.10,
            ..Default::default()
        };
        let gridded = SpatialFormStats {
            band_energy: [0.10, 0.40, 0.40, 0.10],
            edge_density: 0.12,
            contrast: 0.25,
            orientation_anisotropy: 0.80,
            ..Default::default()
        };
        let mut intern = |spatial: SpatialFormStats| {
            intern_observed_material(
                &mut set,
                base,
                spatial,
                None,
                None,
                0.0,
                1.0,
                4,
                &mut material_support,
                &mut material_spatial,
                &mut material_radiance,
                &mut material_holdout,
                &mut material_emission,
                &mut material_coverage,
                &mut material_order,
                AppearanceOrder::default(),
            )
        };
        let first = intern(smooth);
        let repeated = intern(smooth);
        let distinct = intern(gridded);
        assert_eq!(first, repeated, "identical observed spatial forms must merge");
        assert_ne!(
            first, distinct,
            "distinct measured spatial forms with equal albedo keep separate material p-sets"
        );
        assert_eq!(set.materials.len(), 2);
    }

    #[test]
    fn material_interning_preserves_measured_radiance_differences() {
        let mut set = ObservedRoomSet {
            materials: Vec::new(),
            rooms: Vec::new(),
            features: Vec::new(),
        };
        let mut material_support = Vec::new();
        let mut material_spatial = Vec::new();
        let mut material_radiance = Vec::new();
        let mut material_holdout = Vec::new();
        let mut material_emission = Vec::new();
        let mut material_coverage = Vec::new();
        let mut material_order = Vec::new();
        let base = material_from_radiance([105.0, 110.0, 92.0], 1.0);
        let spatial = SpatialFormStats {
            band_energy: [0.13, 0.21, 0.30, 0.36],
            edge_density: 0.024,
            contrast: 0.098,
            orientation_anisotropy: 0.03,
            roughness: 0.44,
            ..Default::default()
        };
        let dim = MeasuredRadiance {
            mean_rgb: [0.30, 0.324, 0.245],
            luma_mean: 0.314,
            luma_std: 0.11,
            samples: 512,
        };
        let bright = MeasuredRadiance {
            mean_rgb: [0.431, 0.452, 0.343],
            luma_mean: 0.44,
            luma_std: 0.186,
            samples: 512,
        };
        let mut intern = |radiance: MeasuredRadiance| {
            intern_observed_material(
                &mut set,
                base,
                spatial,
                Some(radiance),
                None,
                0.0,
                1.0,
                4,
                &mut material_support,
                &mut material_spatial,
                &mut material_radiance,
                &mut material_holdout,
                &mut material_emission,
                &mut material_coverage,
                &mut material_order,
                AppearanceOrder::default(),
            )
        };
        let wall = intern(dim);
        let repeated = intern(dim);
        let ceiling = intern(bright);
        assert_eq!(wall, repeated, "equal measured radiance merges");
        assert_ne!(
            wall, ceiling,
            "identical de-lit reflectance with distinct measured radiance keeps a separate p-set"
        );
        assert_eq!(set.materials.len(), 2);
    }

    #[test]
    fn measured_spatial_form_refines_panel_versus_masonry() {
        let flat = SpatialFormStats::default();
        let panel_like = SpatialFormStats {
            band_energy: [0.13, 0.21, 0.30, 0.36],
            edge_density: 0.024,
            contrast: 0.098,
            orientation_anisotropy: 0.03,
            ..flat
        };
        let masonry_like = SpatialFormStats {
            band_energy: [0.14, 0.23, 0.29, 0.34],
            edge_density: 0.063,
            contrast: 0.192,
            orientation_anisotropy: 0.02,
            ..flat
        };
        assert_eq!(refined_wall_form(0, &panel_like), MATERIAL_FORM_PANEL);
        assert_eq!(refined_wall_form(0, &masonry_like), 0);
        assert_eq!(
            refined_wall_form(crate::material::MaterialForm::WOOD, &panel_like),
            crate::material::MaterialForm::WOOD
        );
    }

    fn patterned_room(pattern: usize) -> RoomFrame {
        let mut frame = synthetic_room([90, 100, 110], [112, 112, 112], [55, 55, 55]);
        for y in 42..116 {
            for x in 32..288 {
                let dark = match pattern {
                    0 => (x / 6) % 2 == 0,
                    1 => y % 10 == 0 || (x + 8 * ((y / 10) % 2)) % 16 == 0,
                    2 => x % 64 == 0 || y % 50 == 0,
                    3 => (y / 4) % 2 == 0,
                    4 => ((x / 16) + (y / 16)) % 2 == 0,
                    _ => ((x + y) / 6) % 2 == 0,
                };
                frame.rgb[y * frame.width + x] = if dark {
                    [70, 45, 20]
                } else {
                    [150, 100, 55]
                };
            }
        }
        frame
    }

    #[test]
    fn structural_descriptor_is_palette_invariant_and_retains_edge_density() {
        let feature = |frame: &RoomFrame| {
            let (x0, x1, y0, y1) = world_bounds(frame).expect("world bounds");
            structural_feature(frame, x0, x1, y0, y1, None)
        };
        let palette_a = synthetic_room([20, 30, 170], [112, 112, 112], [55, 55, 55]);
        let palette_b = synthetic_room([140, 140, 140], [112, 112, 112], [55, 55, 55]);
        let fa = feature(&palette_a);
        let fb = feature(&palette_b);
        let cells = PLACE_GRID * PLACE_GRID;
        assert_eq!(fa.len(), cells * 3);
        assert!(fa.iter().chain(fb.iter()).all(|v| v.is_finite()));
        assert!(
            structural_distance(&fa, &fb) <= PLACE_STRUCTURE_TOLERANCE,
            "palette-only variants stay within the structural merge tolerance"
        );
        let mut wood = synthetic_room([150, 90, 30], [112, 112, 112], [55, 55, 55]);
        for y in 42..116 {
            for x in 32..288 {
                wood.rgb[y * wood.width + x] = if (x / 6) % 2 == 0 {
                    [150, 90, 30]
                } else {
                    [70, 40, 12]
                };
            }
        }
        let mut panel = synthetic_room([100, 110, 128], [112, 112, 112], [55, 55, 55]);
        for y in 16..140 {
            for x in 32..288 {
                if x % 64 == 0 || y % 50 == 0 {
                    panel.rgb[y * panel.width + x] = [52, 58, 68];
                }
            }
        }
        let fw = feature(&wood);
        let fp = feature(&panel);
        assert!(
            structural_distance(&fw, &fp) > PLACE_STRUCTURE_TOLERANCE,
            "spatial texture difference separates structural places"
        );
        let edge_energy = |f: &[f32]| -> f32 {
            f[cells..2 * cells].iter().map(|v| v.abs()).sum()
        };
        assert!(
            edge_energy(&fw) > edge_energy(&fp),
            "descriptor retains edge-magnitude density"
        );
    }

    #[test]
    fn structural_place_groups_respect_support_floor_coverage_and_first_appearance() {
        let frames: Vec<RoomFrame> = (0..42).map(|index| patterned_room(index % 6)).collect();
        let masks = vec![None; frames.len()];
        let valid: Vec<ValidFrame> = frames
            .iter()
            .enumerate()
            .map(|(index, frame)| {
                let (x0, x1, y0, y1) = world_bounds(frame).unwrap();
                ValidFrame {
                    index,
                    x0,
                    x1,
                    y0,
                    y1,
                }
            })
            .collect();
        let groups = structural_place_groups(&valid, &frames, &masks);
        let support_floor = (valid.len() as f64).sqrt().ceil() as usize;
        assert!(
            groups.len() >= 2 && groups.len() <= 24,
            "structural places stay bounded: {}",
            groups.len()
        );
        let mut seen = vec![false; valid.len()];
        let mut first_slots = Vec::new();
        for group in &groups {
            assert!(
                !group.is_empty() && group.len() >= support_floor,
                "every place meets the sqrt-derived support floor"
            );
            first_slots.push(*group.iter().min().unwrap());
            for &slot in group {
                assert!(!seen[slot], "each valid frame is assigned once");
                seen[slot] = true;
            }
        }
        assert!(seen.iter().all(|assigned| *assigned));
        assert!(
            first_slots.windows(2).all(|pair| pair[0] < pair[1]),
            "places are ordered by first appearance"
        );
        let again = structural_place_groups(&valid, &frames, &masks);
        assert_eq!(again, groups, "deterministic structural place groups");
    }

    #[test]
    fn structural_contacts_ignore_refused_gaps_and_self_stays() {
        let card = RoomFrame {
            width: 320,
            height: 200,
            rgb: vec![[0, 56, 66]; 320 * 200],
        };
        let frames = vec![
            patterned_room(0),
            patterned_room(0),
            card,
            patterned_room(2),
            patterned_room(2),
        ];
        let world = observe_world(&frames).expect("world with refused gap");
        assert_eq!(world.regions.len(), 2);
        assert_eq!(world.unknown_frames, 1);
        assert_eq!(world.chronology[2], u16::MAX);
        assert!(
            world
                .chronology
                .iter()
                .enumerate()
                .all(|(index, slot)| index == 2 || *slot != u16::MAX),
            "every valid frame has a region assignment"
        );
        assert!(
            world.contacts.is_empty(),
            "refused gaps bridge no room contact: {:?}",
            world.contacts
        );
    }

    #[test]
    fn structural_contacts_form_connected_chronological_graph() {
        let patterns = [0usize, 2, 3];
        let frames: Vec<RoomFrame> = (0..12)
            .map(|index| patterned_room(patterns[index % patterns.len()]))
            .collect();
        let world = observe_world(&frames).expect("cycled structural world");
        assert_eq!(world.regions.len(), 3);
        assert!(world.regions.iter().all(|region| region.support_count == 4));
        assert!(world.chronology.iter().all(|slot| *slot != u16::MAX));
        let first_occurrence: Vec<usize> = (0..world.regions.len())
            .map(|region| {
                world
                    .chronology
                    .iter()
                    .position(|slot| *slot as usize == region)
                    .unwrap()
            })
            .collect();
        assert!(first_occurrence.windows(2).all(|pair| pair[0] < pair[1]));
        let mut adjacency = vec![Vec::new(); world.regions.len()];
        for contact in &world.contacts {
            adjacency[contact.a as usize].push(contact.b as usize);
            adjacency[contact.b as usize].push(contact.a as usize);
        }
        let mut seen = vec![false; world.regions.len()];
        let mut stack = vec![0usize];
        seen[0] = true;
        while let Some(room) = stack.pop() {
            for &neighbor in &adjacency[room] {
                if !seen[neighbor] {
                    seen[neighbor] = true;
                    stack.push(neighbor);
                }
            }
        }
        assert!(seen.iter().all(|visited| *visited), "contact graph is connected");
    }

    #[test]
    fn appearance_order_captures_blue_block_wall_and_keeps_gray_floor_flat() {
        let mut frames = Vec::new();
        for _ in 0..4 {
            let mut frame = synthetic_room([90, 90, 105], [110, 110, 110], [55, 55, 55]);
            // Distinct blue block tones across 64-level colour bins and dark
            // mortar so the measured palette keeps separate clusters.
            let tones = [[24, 24, 140], [56, 56, 220], [12, 12, 70]];
            for y in 52..105 {
                for x in 32..288 {
                    let row = y / 8;
                    let col = (x + 4 * (row % 2)) / 12;
                    let mortar = y % 8 == 0 || (x + 4 * (row % 2)) % 12 == 0;
                    frame.rgb[y * frame.width + x] = if mortar {
                        [4, 4, 16]
                    } else {
                        tones[((row * 5 + col * 3) % 3) as usize]
                    };
                }
            }
            frames.push(frame);
        }
        let appearance = AppearanceConfig {
            order_contrast_min: 0.0,
            order_nonbase_min: 0.0,
            ..AppearanceConfig::default()
        };
        let masks = vec![None; frames.len()];
        let world = observe_world_with_observer_config(&frames, &masks, &[], &appearance)
            .expect("synthetic brick world");
        let wall = world
            .materials
            .iter()
            .find_map(|material| {
                let order = material.appearance.as_ref()?.order;
                (!order.is_identity()
                    && order.structure[0] > 0.0
                    && order
                        .palette
                        .iter()
                        .take(3)
                        .any(|c| c[2] > c[0] + 0.15 && c[2] > c[1] + 0.15))
                    .then_some(order)
            })
            .expect("measured patterned blue wall order");
        assert!(wall.weights.iter().sum::<f32>() > 0.98);
        assert!(wall.palette.iter().any(|c| c[2] > c[0] + 0.15 && c[2] > c[1] + 0.15));
        assert!(wall.field.iter().flatten().all(|v| v.is_finite() && *v >= 0.25));
        // The synthetic wall is 12x8 running-bond brick (aspect 1.5). The
        // measured order must recover elongate motifs, running-bond stagger,
        // measured mortar width and size/tone variation (not a square grid).
        assert!(
            wall.structure[0] > 1.1,
            "measured brick aspect should be elongated: {:?}",
            wall.structure
        );
        assert!(wall.structure[1] >= 0.5, "running bond stagger: {:?}", wall.structure);
        assert!(wall.structure[2] > 0.02 && wall.structure[2] <= 0.16);
        assert!(wall.structure[3] > 0.05, "dynamic size variation: {:?}", wall.structure);
        assert!(wall.texture[0] > 0.0 && wall.texture[1] > 0.0, "measured tone/texture: {:?}", wall.texture);
        assert!(wall.texture[2] > 0.0, "measured course variation: {:?}", wall.texture);
        let face_brightness = wall.palette[..3]
            .iter()
            .map(|c| c[0] + c[1] + c[2])
            .fold(0.0f32, f32::max);
        let mortar_brightness = wall.palette[3][0] + wall.palette[3][1] + wall.palette[3][2];
        assert!(
            mortar_brightness < face_brightness * 0.65,
            "measured mortar colour must be dark relative to faces: {:?}",
            wall.palette
        );
        // Flat gray floor under a vertical brightness gradient must not turn
        // its low-frequency field into a high-contrast tile palette.
        let floor_materials: Vec<_> = world
            .regions
            .iter()
            .filter_map(|region| world.materials.get(region.materials[2] as usize))
            .collect();
        let mut measured_floors = 0usize;
        for material in floor_materials {
            let Some(order) = material.appearance.as_ref().map(|a| a.order) else { continue };
            if order.is_identity() {
                continue;
            }
            measured_floors += 1;
            assert!(
                order.weights[0] > 0.55 || order.palette.iter().all(|c| (c[0] - c[2]).abs() < 0.2),
                "flat floor order should be dominated by one neutral cluster: {:?}",
                order
            );
            // A flat measured support stays measured (single palette cluster,
            // no lattice) instead of falling back to a procedural tile grid.
            assert!(order.weights[0] > 0.98, "flat floor collapses to one cluster: {:?}", order);
            assert!(order.structure.iter().all(|v| *v == 0.0), "flat floor has no motif: {:?}", order.structure);
        }
        assert!(measured_floors > 0, "floor order should be measured, not identity");
    }

    #[test]
    fn appearance_order_separates_wolf_blue_wall_door_and_flat_supports() {
        let mut frames = Vec::new();
        for _ in 0..4 {
            let mut frame = synthetic_room([90, 90, 105], [110, 110, 110], [45, 45, 45]);
            let tones = [[24, 24, 140], [56, 56, 220], [12, 12, 70]];
            for y in 52..105 {
                for x in 32..288 {
                    let row = y / 8;
                    let col = (x + 4 * (row % 2)) / 12;
                    let mortar = y % 8 == 0 || (x + 4 * (row % 2)) % 12 == 0;
                    frame.rgb[y * frame.width + x] = if mortar {
                        [4, 4, 16]
                    } else {
                        tones[((row * 5 + col * 3) % 3) as usize]
                    };
                }
            }
            for y in 42..112 {
                for x in 118..190 {
                    let border = y == 42 || y == 111 || x == 118 || x == 189;
                    frame.rgb[y * frame.width + x] = if border {
                        [8, 40, 45]
                    } else {
                        [16, 200, 210]
                    };
                }
            }
            for y in 16..24 {
                for x in 32..288 {
                    frame.rgb[y * frame.width + x] = [4, 4, 8];
                }
            }
            frames.push(frame);
        }
        let appearance = AppearanceConfig {
            order_contrast_min: 0.0,
            order_nonbase_min: 0.0,
            ..AppearanceConfig::default()
        };
        let masks = vec![None; frames.len()];
        let world = observe_world_with_observer_config(&frames, &masks, &[], &appearance)
            .expect("wolf-like synthetic world");
        let orders: Vec<AppearanceOrder> = world
            .materials
            .iter()
            .filter_map(|material| material.appearance.as_ref().map(|a| a.order))
            .filter(|order| !order.is_identity())
            .collect();
        let wall = orders
            .iter()
            .find(|order| {
                order.structure[0] > 0.0
                    && order.palette[..3]
                        .iter()
                        .any(|c| c[2] > c[0] + 0.15 && c[2] > c[1] + 0.15 && c[1] < c[2] * 0.65)
            })
            .expect("blue block wall order");
        let face_peak = wall.palette[..3]
            .iter()
            .map(|c| c[0] + c[1] + c[2])
            .fold(0.0f32, f32::max);
        let mortar_sum = wall.palette[3][0] + wall.palette[3][1] + wall.palette[3][2];
        assert!(
            mortar_sum < face_peak * 0.65,
            "blue wall dark mortar must stay darker than faces: {:?}",
            wall.palette
        );
        assert!(
            orders.iter().any(|order| order.palette[..3]
                .iter()
                .any(|c| c[1] > c[0] + 0.20 && c[2] > c[0] + 0.20 && c[1] > c[2] * 0.75)),
            "cyan door/accent p-set must separate from blue wall: {orders:?}"
        );
        assert!(
            orders.iter().any(|order| {
                order.structure.iter().all(|v| *v == 0.0)
                    && order.weights[0] > 0.98
                    && order.palette[0][0] + order.palette[0][1] + order.palette[0][2] < 1.2
            }),
            "flat gray floor/ceiling and black sky must stay measured flat, not tiled"
        );
    }

    #[test]
    fn appearance_order_measures_rusted_panel_rivets_and_orange_trim() {
        let make = |warm: bool| -> AppearanceOrder {
            let mut frames = Vec::new();
            for _ in 0..4 {
                let mut frame = synthetic_room(
                    if warm { [112, 68, 42] } else { [96, 102, 106] },
                    [82, 80, 78],
                    [35, 34, 33],
                );
                for y in 32..122 {
                    for x in 32..288 {
                        let sx = (x - 32) % 24;
                        let sy = (y - 32) % 18;
                        let seam = sx < 3 || sy < 3;
                        let rivet = (7..=8).contains(&sx) && (7..=8).contains(&sy);
                        let panel = ((x - 32) / 24 + (y - 32) / 18) % 3;
                        frame.rgb[y * frame.width + x] = if seam {
                            if warm { [20, 14, 12] } else { [14, 18, 20] }
                        } else if rivet {
                            if warm { [190, 120, 65] } else { [150, 155, 160] }
                        } else if warm {
                            [[112, 68, 42], [132, 82, 50], [96, 58, 36]][panel as usize]
                        } else {
                            [[74, 80, 84], [102, 108, 112], [62, 68, 72]][panel as usize]
                        };
                    }
                }
                if warm {
                    for y in 44..110 {
                        for x in 140..170 {
                            let border = y == 44 || y == 109 || x == 140 || x == 169;
                            frame.rgb[y * frame.width + x] = if border {
                                [28, 16, 8]
                            } else {
                                [230, 125, 25]
                            };
                        }
                    }
                }
                frames.push(frame);
            }
            let appearance = AppearanceConfig {
                order_contrast_min: 0.0,
                order_nonbase_min: 0.0,
                ..AppearanceConfig::default()
            };
            let masks = vec![None; frames.len()];
            let world = observe_world_with_observer_config(&frames, &masks, &[], &appearance)
                .expect("panel world");
            let orders: Vec<_> = world
                .materials
                .iter()
                .filter_map(|material| material.appearance.as_ref().map(|a| a.order))
                .collect();
            orders
                .iter()
                .copied()
                .find(|order| order.structure[0] > 0.0 && order.structure[2] > 0.02)
                .unwrap_or_else(|| panic!("patterned panel order: {orders:?}"))
        };
        let rusted = make(true);
        let control = make(false);
        let face = rusted.palette[..3]
            .iter()
            .copied()
            .max_by(|a, b| {
                (a[0] + a[1] + a[2])
                    .total_cmp(&(b[0] + b[1] + b[2]))
            })
            .expect("rust face");
        assert!(
            face[0] > face[1] + 0.04 && face[1] > face[2] + 0.02,
            "rusted panel face must preserve warm rust chroma: {:?}",
            rusted.palette
        );
        let mortar_luma =
            rusted.palette[3][0] + rusted.palette[3][1] + rusted.palette[3][2];
        assert!(
            mortar_luma < face[0] + face[1] + face[2],
            "panel seam mortar must measure darker than faces: {:?}",
            rusted.palette
        );
        assert!(
            rusted.texture[1] > 0.0 && rusted.structure[0] > 0.7,
            "rusted panels must carry measured texture/aspect: {:?}/{:?}",
            rusted.texture,
            rusted.structure
        );
        let control_face = control.palette[..3]
            .iter()
            .copied()
            .max_by(|a, b| {
                (a[0] + a[1] + a[2])
                    .total_cmp(&(b[0] + b[1] + b[2]))
            })
            .expect("control face");
        assert!(
            control_face[2] >= control_face[0],
            "generic gray/teal control must not read as warm rust: {:?}",
            control.palette
        );
        assert_ne!(rusted, control);
        let orange_world = observe_world_with_observer_config(
            &{
                let mut frames = Vec::new();
                for _ in 0..4 {
                    let mut frame = synthetic_room([90, 82, 78], [82, 80, 78], [35, 34, 33]);
                    for y in 40..114 {
                        for x in 118..194 {
                            let border = y == 40 || y == 113 || x == 118 || x == 193;
                            frame.rgb[y * frame.width + x] = if border {
                                [28, 16, 8]
                            } else {
                                [230, 125, 25]
                            };
                        }
                    }
                    frames.push(frame);
                }
                frames
            },
            &vec![None; 4],
            &[],
            &AppearanceConfig {
                order_contrast_min: 0.0,
                order_nonbase_min: 0.0,
                ..AppearanceConfig::default()
            },
        )
        .expect("orange trim world");
        assert!(
            orange_world.materials.iter().any(|material| material
                .appearance
                .as_ref()
                .is_some_and(|appearance| appearance.order.palette[..3]
                    .iter()
                    .any(|c| c[0] > c[1] + 0.18 && c[1] > c[2] + 0.10))),
            "orange trim p-set must separate as its own warm accent order"
        );
    }

    #[test]
    fn appearance_order_measures_organic_gap_irregularity_over_clean_grid() {
        let appearance = AppearanceConfig {
            order_contrast_min: 0.0,
            order_nonbase_min: 0.0,
            ..AppearanceConfig::default()
        };
        let make = |ragged: bool| -> AppearanceOrder {
            let mut frames = Vec::new();
            for _ in 0..4 {
                let mut frame = synthetic_room([90, 90, 105], [110, 110, 110], [55, 55, 55]);
                for y in 52..106 {
                    for x in 32..288 {
                        let cy = y - 52;
                        let row = cy / 8;
                        let wy = cy % 8;
                        let sx = x - 32 + (row % 2) * 6;
                        let col = sx / 12;
                        let wx = sx % 12;
                        let mut face = wy >= 1 && wx >= 1;
                        if ragged && face {
                            // Chipped/rounded corners and ragged edge bites
                            // widen the mortar gap non-uniformly.
                            let top_bite = ((row * 7 + col * 11) % 5 == 0) && wy <= 3 && (wx <= 2 || wx >= 9);
                            let side_bite = ((row * 5 + col * 3) % 7 == 0) && wx <= 3 && (wy <= 1 || wy >= 6);
                            let edge_bite = ((row * 13 + col * 17) % 11 == 0)
                                && (wy == 1 || wy == 6 || wx == 1 || wx == 10)
                                && ((x * 3 + y * 5) % 4 == 0);
                            if top_bite || side_bite || edge_bite {
                                face = false;
                            }
                        }
                        frame.rgb[y * frame.width + x] = if face {
                            let shade = if ragged && ((row * 3 + col * 5) % 6 == 0) {
                                [56, 56, 220]
                            } else if (row + col) % 3 == 0 {
                                [24, 24, 140]
                            } else {
                                [12, 12, 70]
                            };
                            shade
                        } else {
                            [4, 4, 16]
                        };
                    }
                }
                frames.push(frame);
            }
            let masks = vec![None; frames.len()];
            let world = observe_world_with_observer_config(&frames, &masks, &[], &appearance)
                .expect("synthetic brick world");
            world
                .materials
                .iter()
                .find_map(|material| {
                    let order = material.appearance.as_ref()?.order;
                    (order.structure[0] > 0.0).then_some(order)
                })
                .expect("patterned wall order")
        };
        let clean = make(false);
        let ragged = make(true);
        assert!(
            clean.texture[3] < 0.2,
            "clean rectangular bricks should measure low organic irregularity: {:?}",
            clean.texture
        );
        assert!(
            ragged.texture[3] > clean.texture[3] + 0.15,
            "chipped/ragged mortar gaps must measure more organic than a clean grid: clean {:?} ragged {:?}",
            clean.texture,
            ragged.texture
        );
    }

    #[test]
    fn structural_overflow_folds_into_nearest_kept_centroid() {
        let features: Vec<Vec<f32>> = (0..5).map(|i| vec![i as f32]).collect();
        let mut groups = vec![vec![0], vec![1], vec![2], vec![3], vec![4]];
        let mapping = fold_overflow_groups(&mut groups, &features, 3);
        assert_eq!(groups.len(), 3);
        assert_eq!(mapping, vec![0, 1, 2, 2, 2]);
        let mut kept_slots: Vec<usize> = groups.iter().flatten().copied().collect();
        kept_slots.sort_unstable();
        assert_eq!(kept_slots, vec![0, 1, 2, 3, 4]);
    }

    #[test]
    fn tile_feature_grid_preserves_observed_cell_order_and_statistics() {
        let mut rgb = Vec::new();
        for y in 0..4 {
            for x in 0..4 {
                if x < 2 && y < 2 {
                    rgb.push([10, 20, 30]);
                } else {
                    rgb.push([200, 100, 50]);
                }
            }
        }
        let frame = RoomFrame {
            width: 4,
            height: 4,
            rgb,
        };
        let (shape, features) = tile_feature_grid(&frame, 2).unwrap();
        assert_eq!(shape, [2, 2, 1]);
        assert_eq!(features.len(), 4);
        assert!(features.iter().all(|row| row.len() == 12));
        let dark = features[0][3];
        let bright = features[1][3];
        assert!(dark < 0.15);
        assert!(bright > 0.4);
        assert!(tile_feature_grid(&frame, 1).is_err());
        assert!(tile_feature_grid(&frame, 8).is_err());
        let (shape, appearance) = tile_appearance_grid(&frame, 2).unwrap();
        assert_eq!(shape, [2, 2, 1]);
        assert_eq!(appearance.len(), 4);
        assert!(appearance.iter().all(|row| row.len() == 8 * 8 * 3));
        assert!(appearance.iter().all(|row| row.iter().all(|value| (0.0..=1.0).contains(value))));
    }
}
