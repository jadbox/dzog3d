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
//! frame whose world window is mostly that screen color is a UI/menu card and
//! is not a world observation. Surviving frames are clustered in temporal
//! order by the total-variation distance of their spatial wall-band material
//! p-sets (coarse 4-level RGB quantizer). Each class yields an observed room:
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
    AppearanceRecord, ContactRelation, MaterialAppearance, MaterialMergePolicy, OBSERVED_WORLD_SCHEMA,
    ObjectAttachment, ObjectDetail, ObservedContact, ObservedFeature, ObservedMaterial,
    ObservedRegion, ObservedWorld, PortalGeometry, RegionSupport, SpatialFormStats, SupportSpace,
    SurfacePatch, TemporalMode, observed_evidence_provenance,
};
use crate::provenance::{Origin, ProvenanceRecord};

/// Magic of a bundle `observed/rooms` section.
pub const ROOM_SECTION_MAGIC: [u8; 4] = *b"ROOM";
/// Binary format version.
pub const ROOM_SECTION_VERSION: u32 = 2;
/// Hard bound on observed room records.
pub const MAX_OBSERVED_ROOMS: usize = 64;

const QUANT_BINS: usize = 512;
/// Four-band lifted-colour histogram used to segment observed spaces:
/// mid-band world colours, upper band, wall band and lower band. The
/// per-frame display lift (square root of encoded RGB) keeps dark gameplay
/// rooms separable instead of collapsing every near-black view into one
/// shared bin; each band histogram is a view-tolerant material p-set.
const ROOM_CLUSTER_BANDS: [(usize, usize); 4] = [(15, 75), (0, 18), (18, 60), (60, 100)];
const ROOM_CLUSTER_BINS: usize = 64;
/// Deterministic k-means room budget: roughly one observed room theme per
/// eleven valid frames, bounded to keep seed materials within the 256-record
/// budget while covering the whole source video.
const ROOM_CLUSTER_FRAME_DIVISOR: usize = 11;
const ROOM_CLUSTER_MAX: usize = 24;
const ROOM_CLUSTER_MIN: usize = 8;
/// Centroids closer than this are the same observed space (small lighting
/// or weapon-detail jitter); merge them before the support-floor pruning so a
/// single room cannot split into near-duplicate clusters.
const ROOM_CLUSTER_MERGE_DISTANCE: f32 = 0.05;
/// A room must persist for at least this many sampled frames (1 fps scan).
const MIN_ROOM_FRAMES: usize = 3;
/// Screen border/background distance (max channel diff, 0..255).
const BORDER_DISTANCE: u8 = 14;
/// A world window mostly equal to the screen border is a UI/menu card.
const BORDER_FRACTION_LIMIT: f32 = 0.25;
/// A very dark outer ring is a dark scene, not a flat screen card; only
/// chromatic/bright borders trigger the border-card rejection. Dark menus
/// still fall out through the flat/card/overlay filters.
const BORDER_MIN_LUMA: u8 = 24;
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
/// Observed feature emission is a normalized cue, capped so an isolated
/// bright pixel cluster from one room cannot dominate the global light rig
/// (the closure applies `OBSERVED_LUMINAIRE_EMISSION_GAIN` to lamp cues).
const FEATURE_EMISSION_MAX: f32 = 0.18;
const WALL_COVERAGE_DISTANCE: f32 = 55.0;
const FEATURE_MIN_SHARE: f32 = 0.004;
const FEATURE_MAX_SHARE: f32 = 0.08;
const FEATURE_DISTANCE: f32 = 85.0;
const FEATURE_MAX_PER_SUPPORT: usize = 2;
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
/// Seed material form id for observed flat industrial wall panelling. The
/// renderer's analytic form registry reserves kind 9 for techbase panels.
pub const MATERIAL_FORM_PANEL: u32 = 9;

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
}

impl BinStat {
    fn new() -> Self {
        Self {
            count: 0,
            sum: [0.0; 3],
        }
    }

    fn add(&mut self, rgb: [u8; 3]) {
        self.count += 1;
        self.sum[0] += rgb[0] as f64;
        self.sum[1] += rgb[1] as f64;
        self.sum[2] += rgb[2] as f64;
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
}

struct ValidFrame {
    index: usize,
    x0: usize,
    x1: usize,
    y0: usize,
    y1: usize,
    feature: Vec<f32>,
}

fn quant512(rgb: [u8; 3]) -> usize {
    let r = (rgb[0] >> 5) as usize;
    let g = (rgb[1] >> 5) as usize;
    let b = (rgb[2] >> 5) as usize;
    r * 64 + g * 8 + b
}

fn quant64(rgb: [u8; 3]) -> usize {
    let r = (rgb[0] >> 6) as usize;
    let g = (rgb[1] >> 6) as usize;
    let b = (rgb[2] >> 6) as usize;
    r * 16 + g * 4 + b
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
                        let l = frame_luma(frame.at((x as i32 + dx) as usize, (y as i32 + dy) as usize));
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
        (255.0 * (v as f32 / 255.0).sqrt()).round().clamp(0.0, 255.0) as u8
    };
    [lift(rgb[0]), lift(rgb[1]), lift(rgb[2])]
}

fn pixel_excluded(mask: Option<&[bool]>, width: usize, x: usize, y: usize) -> bool {
    mask.is_some_and(|mask| mask.get(y * width + x).copied().unwrap_or(false))
}

fn coarse_feature(
    frame: &RoomFrame,
    x0: usize,
    x1: usize,
    y0: usize,
    y1: usize,
    mask: Option<&[bool]>,
) -> Vec<f32> {
    let h = y1 - y0;
    let mut out = Vec::with_capacity(ROOM_CLUSTER_BANDS.len() * ROOM_CLUSTER_BINS);
    for (band_a, band_b) in ROOM_CLUSTER_BANDS {
        let ya = (y0 + (h * band_a) / 100).min(y1.saturating_sub(1));
        let yb = (y0 + (h * band_b) / 100).max(ya + 1).min(y1);
        let mut counts = [0u32; ROOM_CLUSTER_BINS];
        let mut total = 0u64;
        for y in ya..yb {
            for x in x0..x1 {
                if pixel_excluded(mask, frame.width, x, y) {
                    continue;
                }
                counts[quant64(lift_rgb(frame.at(x, y)))] += 1;
                total += 1;
            }
        }
        let inv = 1.0 / total.max(1) as f32;
        out.extend(counts.into_iter().map(|c| c as f32 * inv));
    }
    out
}

fn cluster_distance(a: &[f32], b: &[f32]) -> f32 {
    0.5 * a
        .iter()
        .zip(b)
        .map(|(x, y)| (x - y).abs())
        .sum::<f32>()
}

/// Deterministic farthest-first k-means over the valid frames' four-band
/// lifted colour p-sets. Every valid frame is assigned to one observed room
/// theme (the whole source video seeds the level); clusters smaller than the
/// support floor merge into their nearest theme, and themes are ordered by
/// first temporal appearance (region 0 is the first observed space).
fn kmeans_room_clusters(features: &[Vec<f32>]) -> Vec<Vec<usize>> {
    let n = features.len();
    if n == 0 {
        return Vec::new();
    }
    let target = (n / ROOM_CLUSTER_FRAME_DIVISOR).clamp(ROOM_CLUSTER_MIN, ROOM_CLUSTER_MAX);
    let mut seeds = vec![0usize];
    let mut nearest: Vec<f32> = features.iter().map(|f| cluster_distance(f, &features[0])).collect();
    while seeds.len() < target.min(n) {
        let (index, distance) = nearest
            .iter()
            .copied()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(&b.1).then_with(|| b.0.cmp(&a.0)))
            .unwrap_or((0, 0.0));
        if distance <= 1.0e-4 {
            break;
        }
        seeds.push(index);
        for (slot, item) in features.iter().enumerate() {
            nearest[slot] = nearest[slot].min(cluster_distance(item, &features[index]));
        }
    }
    let k = seeds.len();
    let mut centroids: Vec<Vec<f32>> = seeds.iter().map(|&i| features[i].clone()).collect();
    let mut assign = vec![usize::MAX; n];
    for _ in 0..24 {
        let mut next = vec![0usize; n];
        for (slot, feature) in features.iter().enumerate() {
            let mut best = 0usize;
            let mut best_d = f32::INFINITY;
            for (ci, centroid) in centroids.iter().enumerate() {
                let d = cluster_distance(feature, centroid);
                if d < best_d {
                    best_d = d;
                    best = ci;
                }
            }
            next[slot] = best;
        }
        if next == assign {
            break;
        }
        assign = next;
        let mut sums = vec![vec![0.0f32; features[0].len()]; k];
        let mut counts = vec![0usize; k];
        for (slot, feature) in features.iter().enumerate() {
            let c = assign[slot];
            counts[c] += 1;
            for (acc, value) in sums[c].iter_mut().zip(feature) {
                *acc += *value;
            }
        }
        for ci in 0..k {
            if counts[ci] > 0 {
                let inv = 1.0 / counts[ci] as f32;
                for (acc, value) in centroids[ci].iter_mut().zip(&sums[ci]) {
                    *acc = *value * inv;
                }
            }
        }
    }
    let mut members: Vec<Vec<usize>> = vec![Vec::new(); k];
    for (slot, &ci) in assign.iter().enumerate() {
        if ci < members.len() {
            members[ci].push(slot);
        }
    }
    members.retain(|m| !m.is_empty());
    let centroid_of = |m: &[usize], features: &[Vec<f32>]| -> Vec<f32> {
        let mut acc = vec![0.0f32; features[0].len()];
        for &slot in m {
            for (a, v) in acc.iter_mut().zip(&features[slot]) {
                *a += *v;
            }
        }
        let inv = 1.0 / m.len().max(1) as f32;
        acc.iter_mut().for_each(|v| *v *= inv);
        acc
    };
    loop {
        let mut closest: Option<(usize, usize, f32)> = None;
        for a in 0..members.len() {
            let ca = centroid_of(&members[a], features);
            for b in (a + 1)..members.len() {
                let cb = centroid_of(&members[b], features);
                let d = cluster_distance(&ca, &cb);
                if d <= ROOM_CLUSTER_MERGE_DISTANCE
                    && closest.is_none_or(|(_, _, best)| d < best)
                {
                    closest = Some((a, b, d));
                }
            }
        }
        let Some((a, b, _)) = closest else {
            break;
        };
        let moved = members.remove(b);
        members[a].extend(moved);
        members[a].sort_unstable();
    }
    let support_floor = MIN_ROOM_FRAMES.max(n / 64);
    while members.len() > 1 {
        let Some((small, _)) = members
            .iter()
            .enumerate()
            .filter(|(_, m)| m.len() < support_floor)
            .min_by_key(|(_, m)| m.len())
        else {
            break;
        };
        let removed = members.remove(small);
        let small_centroid = centroid_of(&removed, features);
        let nearest = members
            .iter()
            .enumerate()
            .map(|(ci, m)| (ci, cluster_distance(&small_centroid, &centroid_of(m, features))))
            .min_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)))
            .map(|(ci, _)| ci)
            .unwrap_or(0);
        members[nearest].extend(removed);
    }
    for cluster in &mut members {
        cluster.sort_unstable();
    }
    members.sort_by_key(|m| m.first().copied().unwrap_or(usize::MAX));
    members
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
            let lifted = lift_rgb(frame.at(x, y));
            bins[quant512(lifted)].add(lifted);
        }
    }
}

fn colour_close(a: [f32; 3], b: [f32; 3]) -> bool {
    (0..3)
        .map(|c| (a[c] - b[c]).abs())
        .fold(0.0f32, f32::max)
        <= SUPPORT_COLOUR_DISTANCE
}

fn sorted_bins(bins: &[BinStat; QUANT_BINS]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..QUANT_BINS).filter(|i| bins[*i].count > 0).collect();
    order.sort_by(|a, b| {
        bins[*b]
            .count
            .cmp(&bins[*a].count)
            .then_with(|| a.cmp(b))
    });
    order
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
        ((mean + (c[0] - mean)) * scale).clamp(0.03, 0.85),
        ((mean + (c[1] - mean)) * scale).clamp(0.03, 0.85),
        ((mean + (c[2] - mean)) * scale).clamp(0.03, 0.85),
    ];
    SeedMaterial {
        albedo,
        roughness: 0.75,
        form: 0,
        weight: weight.max(0.0),
    }
}

fn pixel_luma(rgb: [u8; 3]) -> f64 {
    0.2126 * rgb[0] as f64 + 0.7152 * rgb[1] as f64 + 0.0722 * rgb[2] as f64
}

/// Per-support-band spatial statistics measured directly from source pixels.
/// This is a form measurement (edge energy, orientation, scale bands,
/// roughness/relief), not a hue or brightness category.
#[derive(Clone, Copy, Default)]
struct BandStat {
    pixels: u64,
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
                let l = pixel_luma(frame.at(x, y));
                self.pixels += 1;
                self.luma_sum += l;
                self.luma_sum2 += l * l;
                let right_ok = x + 1 < x1
                    && !pixel_excluded(mask, frame.width, x + 1, y);
                let down_ok = y + 1 < y1
                    && !pixel_excluded(mask, frame.width, x, y + 1);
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
                    if x + lag < x1
                        && !pixel_excluded(mask, frame.width, x + lag, y)
                    {
                        let d = (pixel_luma(frame.at(x + lag, y)) - l).abs();
                        self.scale_sum[band] += d;
                        self.scale_n[band] += 1.0;
                    }
                    if y + lag < y1
                        && !pixel_excluded(mask, frame.width, x, y + lag)
                    {
                        let d = (pixel_luma(frame.at(x, y + lag)) - l).abs();
                        self.scale_sum[band] += d;
                        self.scale_n[band] += 1.0;
                    }
                }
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
        let dx = if self.dx_n > 0.0 { self.dx_sum / self.dx_n } else { 0.0 };
        let dy = if self.dy_n > 0.0 { self.dy_sum / self.dy_n } else { 0.0 };
        let edge_density = (0.5 * (dx + dy) / 255.0).clamp(0.0, 1.0);
        let contrast = (std / 255.0).clamp(0.0, 1.0);
        let orientation_anisotropy = ((dx + 0.5) / (dy + 0.5)).ln().clamp(-4.0, 4.0) as f32;
        let lap_mean = if self.lap_n > 0.0 { self.lap_sum / self.lap_n } else { 0.0 };
        let grad_mean = if self.grad_n > 0.0 { self.grad_sum / self.grad_n } else { 0.0 };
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
    let mean_grad = if grad_n > 0 { grad_sum / grad_n as f64 } else { 0.0 };
    let threshold = (mean_grad * 1.2).max(2.0);
    let active = |i: usize| visible[i] && (grad[i] > threshold || (luma[i] - mean_luma).abs() > 48.0);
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

struct FeatureAccum {
    bins: [BinStat; QUANT_BINS],
    anchor_u: [f64; QUANT_BINS],
    anchor_v: [f64; QUANT_BINS],
    /// Raw display-luma sum per lifted colour bin; emission is a source
    /// radiance cue and is not taken from the lifted extraction colour.
    raw_luma: [f64; QUANT_BINS],
    pixels: u64,
}

impl FeatureAccum {
    fn new() -> Self {
        Self {
            bins: std::array::from_fn(|_| BinStat::new()),
            anchor_u: [0.0; QUANT_BINS],
            anchor_v: [0.0; QUANT_BINS],
            raw_luma: [0.0; QUANT_BINS],
            pixels: 0,
        }
    }

    fn add(&mut self, rgb: [u8; 3], u: f64, v: f64) {
        let lifted = lift_rgb(rgb);
        let bin = quant512(lifted);
        self.bins[bin].add(lifted);
        self.anchor_u[bin] += u;
        self.anchor_v[bin] += v;
        self.raw_luma[bin] += 0.2126 * rgb[0] as f64
            + 0.7152 * rgb[1] as f64
            + 0.0722 * rgb[2] as f64;
        self.pixels += 1;
    }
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
    if frames.is_empty() {
        return Err("observed level: no frames supplied".into());
    }
    let mut valid: Vec<ValidFrame> = Vec::new();
    let mut dropped_flat = 0usize;
    let mut dropped_border = 0usize;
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
    let mut previous_luma: Option<(usize, usize, Vec<f32>)> = None;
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
        if border.iter().copied().max().unwrap_or(0) >= BORDER_MIN_LUMA
            && border_fraction(frame, border, x0, x1, y0, y1) > BORDER_FRACTION_LIMIT
        {
            dropped_border += 1;
            continue;
        }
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
        let mask = frame_masks
            .get(index)
            .and_then(|mask| mask.as_deref());
        let mut feature = coarse_feature(frame, x0, x1, y0, y1, mask);
        let h = y1 - y0;
        let w = x1 - x0;
        // Motion/change and spatial-edge descriptors join the appearance
        // p-set so region assignment is not colour alone.
        let mut luma = Vec::with_capacity(w * h);
        let mut edge_sum = 0.0f64;
        let mut edge_n = 0u64;
        for y in y0..y1 {
            for x in x0..x1 {
                if pixel_excluded(mask, frame.width, x, y) {
                    continue;
                }
                let l = pixel_luma(frame.at(x, y)) / 255.0;
                luma.push(l as f32);
                if x + 1 < x1 && !pixel_excluded(mask, frame.width, x + 1, y) {
                    edge_sum += (l - pixel_luma(frame.at(x + 1, y)) / 255.0).abs();
                    edge_n += 1;
                }
                if y + 1 < y1 && !pixel_excluded(mask, frame.width, x, y + 1) {
                    edge_sum += (l - pixel_luma(frame.at(x, y + 1)) / 255.0).abs();
                    edge_n += 1;
                }
            }
        }
        let motion = previous_luma
            .as_ref()
            .filter(|(pw, ph, prev)| {
                *pw == luma.len().max(1) && *ph == 1 && prev.len() == luma.len()
            })
            .map(|(_, _, prev)| {
                luma.iter()
                    .zip(prev)
                    .map(|(a, b)| (a - b).abs())
                    .sum::<f32>()
                    / luma.len().max(1) as f32
            })
            .unwrap_or(0.0);
        previous_luma = Some((luma.len(), 1, luma));
        feature.push(motion);
        feature.push(if edge_n > 0 {
            (edge_sum / edge_n as f64) as f32
        } else {
            0.0
        });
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
            feature,
        });
    }
    if std::env::var_os("RHEO_OBSERVER_DEBUG").is_some() {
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

    // Whole-video visual theme clustering over the four-band lifted p-sets.
    let feature_list: Vec<Vec<f32>> = valid.iter().map(|item| item.feature.clone()).collect();
    let mut kept = kmeans_room_clusters(&feature_list);
    if kept.len() > MAX_OBSERVED_ROOMS {
        kept.truncate(MAX_OBSERVED_ROOMS);
    }

    if std::env::var_os("RHEO_OBSERVER_DEBUG").is_some() {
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
    let mut room_centroids: Vec<Vec<f32>> = Vec::with_capacity(kept.len());
    let mut material_support: Vec<u32> = Vec::new();
    let mut material_spatial: Vec<SpatialFormStats> = Vec::new();
    let mut material_emission: Vec<f32> = Vec::new();
    let mut material_coverage: Vec<f32> = Vec::new();
    let valid_total = valid.len() as f32;
    let mut raw_geom: Vec<[f32; 3]> = Vec::new();
    let mut room_drafts: Vec<ObservedRoomDraft> = Vec::new();
    let mut pending_features: Vec<(usize, u16, [f32; 3], [f32; 2], [f32; 2], f32, f32, u32)> =
        Vec::new();
    for (room_index, cluster) in kept.iter().enumerate() {
        let feature_len = valid
            .first()
            .map(|frame| frame.feature.len())
            .unwrap_or(0);
        let mut centroid = vec![0.0f32; feature_len];
        for &slot in cluster {
            for (sum, value) in centroid.iter_mut().zip(&valid[slot].feature) {
                *sum += *value;
            }
        }
        if !cluster.is_empty() {
            let inv = 1.0 / cluster.len() as f32;
            for sum in &mut centroid {
                *sum *= inv;
            }
        }
        room_centroids.push(centroid);
        let mut wall_bins: [BinStat; QUANT_BINS] = std::array::from_fn(|_| BinStat::new());
        let mut floor_bins: [BinStat; QUANT_BINS] = std::array::from_fn(|_| BinStat::new());
        let mut ceil_bins: [BinStat; QUANT_BINS] = std::array::from_fn(|_| BinStat::new());
        let mut grad_ratios: Vec<f64> = Vec::new();
        let mut wall_details: Vec<f64> = Vec::new();
        let mut cluster_luma_sum = 0.0f64;
        let mut cluster_luma_sum2 = 0.0f64;
        let mut cluster_luma_count = 0.0f64;
        for &slot in cluster {
            let item = &valid[slot];
            let frame = &frames[item.index];
            let mask = frame_masks
                .get(item.index)
                .and_then(|mask| mask.as_deref());
            let h = item.y1 - item.y0;
            let wall_y0 = item.y0 + (h * 30) / 100;
            let wall_y1 = item.y0 + (h * 70) / 100;
            let floor_y0 = item.y0 + (h * 88) / 100;
            let ceil_y1 = item.y0 + (h * 10) / 100;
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
                item.y1,
                &mut floor_bins,
                mask,
            );
            add_band(
                frame,
                item.x0,
                item.x1,
                item.y0,
                ceil_y1.max(item.y0 + 1),
                &mut ceil_bins,
                mask,
            );
            let mut grad_x = 0.0f64;
            let mut grad_y = 0.0f64;
            let mut luma_sum = 0.0f64;
            let mut luma_sum2 = 0.0f64;
            let mut luma_count = 0.0f64;
            let mut grad_samples = 0.0f64;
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
            for y in wall_y0..wall_y1.saturating_sub(1) {
                for x in item.x0..item.x1.saturating_sub(1) {
                    let l0 = luma(frame.at(x, y));
                    grad_x += (l0 - luma(frame.at(x + 1, y))).abs();
                    grad_y += (l0 - luma(frame.at(x, y + 1))).abs();
                    grad_samples += 1.0;
                }
            }
            grad_ratios.push(grad_x / grad_y.max(1.0e-3));
            cluster_luma_sum += luma_sum;
            cluster_luma_sum2 += luma_sum2;
            cluster_luma_count += luma_count;
            let mean = luma_sum / luma_count.max(1.0);
            let variance = (luma_sum2 / luma_count.max(1.0) - mean * mean).max(0.0);
            let luma_std = variance.sqrt().max(WALL_DETAIL_LUMA_FLOOR);
            let detail = (grad_x + grad_y) / grad_samples.max(1.0) / luma_std;
            wall_details.push(detail);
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
        if std::env::var_os("RHEO_OBSERVER_DEBUG").is_some() {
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
        let accent_bin = wall_order
            .iter()
            .copied()
            .filter(|i| *i != wall_bin)
            .find(|i| {
                let colour = wall_bins[*i].mean();
                !colour_close(colour, global_floor_colour)
                    && !colour_close(colour, global_ceil_colour)
                    && wall_bins[*i].count as f32 >= ACCENT_MIN_SHARE * wall_total as f32
            })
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
        let base = set.materials.len() as u16;
        let mut wall_material = material_from_radiance(wall_colour, wall_weight);
        if wall_anisotropy > WALL_PLANK_ANISOTROPY {
            wall_material.form = crate::material::MaterialForm::WOOD;
        } else if wall_detail < WALL_PANEL_DETAIL_RATIO {
            wall_material.form = MATERIAL_FORM_PANEL;
        }
        set.materials.push(wall_material);
        let accent_material = material_from_radiance(accent_colour, accent_weight);
        let floor_material = material_from_radiance(floor_colour, floor_weight);
        let ceil_material = material_from_radiance(ceil_colour, ceil_weight);
        set.materials.push(accent_material);
        set.materials.push(floor_material);
        set.materials.push(ceil_material);
        material_support.extend([cluster.len() as u32; 4]);
        set.rooms.push(SeedRoom {
            wall: base,
            accent: base + 1,
            floor: base + 2,
            ceiling: base + 3,
            weight: cluster.len() as f32 / valid_total,
            width_scale: 1.0,
            depth_scale: 1.0,
            height_scale: 1.0,
            opening_share: accent_weight.clamp(0.0, 1.0),
            neighbors: [u16::MAX; 4],
        });

        // Second pass over the cluster: wall coverage geometry and
        // support-anchored feature p-sets.
        let mut wall_cov_pixels = 0u64;
        let mut wall_band_pixels = 0u64;
        let mut columns_hit: Vec<bool> = Vec::new();
        let mut rows_hit: Vec<bool> = Vec::new();
        let mut wall_feat = FeatureAccum::new();
        let mut floor_feat = FeatureAccum::new();
        let mut ceil_feat = FeatureAccum::new();
        let mut wall_stat = BandStat::default();
        let mut floor_stat = BandStat::default();
        let mut ceil_stat = BandStat::default();
        let mut upper_pixels = 0u64;
        let mut non_ceil_upper = 0u64;
        for &slot in cluster {
            let item = &valid[slot];
            let frame = &frames[item.index];
            let w = item.x1 - item.x0;
            let h = item.y1 - item.y0;
            let wall_y0 = item.y0 + (h * 30) / 100;
            let wall_y1 = item.y0 + (h * 70) / 100;
            let floor_y0 = item.y0 + (h * 88) / 100;
            let ceil_y1 = item.y0 + (h * 10) / 100;
            let mask = frame_masks
                .get(item.index)
                .and_then(|mask| mask.as_deref());
            wall_stat.add_rect(frame, item.x0, item.x1, wall_y0, wall_y1, mask);
            floor_stat.add_rect(frame, item.x0, item.x1, floor_y0, item.y1, mask);
            ceil_stat.add_rect(
                frame,
                item.x0,
                item.x1,
                item.y0,
                ceil_y1.max(item.y0 + 1),
                mask,
            );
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
                    let near_wall =
                        (0..3).map(|c| (colour[c] - wall_colour[c]).abs()).fold(0.0f32, f32::max)
                            <= WALL_COVERAGE_DISTANCE;
                    if near_wall {
                        col_counts[lx] += 1;
                        row_counts[ly] += 1;
                    }
                    if y < ceil_y1.max(item.y0 + 1) {
                        upper_pixels += 1;
                        if !colour_close(colour, ceil_colour) {
                            non_ceil_upper += 1;
                            let u = lx as f64 / w.max(1) as f64 - 0.5;
                            let v = (y - item.y0) as f64 / (ceil_y1 - item.y0).max(1) as f64;
                            ceil_feat.add(rgb, u, v);
                        }
                    } else if y >= wall_y0 && y < wall_y1 {
                        wall_band_pixels += 1;
                        if near_wall {
                            wall_cov_pixels += 1;
                        } else if !colour_close(colour, global_floor_colour)
                            && !colour_close(colour, global_ceil_colour)
                        {
                            let u = lx as f64 / w.max(1) as f64 - 0.5;
                            let v = ly as f64 / h.max(1) as f64;
                            wall_feat.add(rgb, u, v);
                        }
                    } else if y >= floor_y0 {
                        if !colour_close(colour, floor_colour) {
                            let u = lx as f64 / w.max(1) as f64 - 0.5;
                            let v = (y - floor_y0) as f64 / (item.y1 - floor_y0).max(1) as f64;
                            floor_feat.add(rgb, u, v);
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
            let mask = frame_masks
                .get(item.index)
                .and_then(|mask| mask.as_deref());
            let h = item.y1 - item.y0;
            let wall_y0 = item.y0 + (h * 30) / 100;
            let wall_y1 = item.y0 + (h * 70) / 100;
            let floor_y0 = item.y0 + (h * 88) / 100;
            let ceil_y1 = item.y0 + (h * 10) / 100;
            wall_stats.component_size_mean = component_size_mean(
                frame,
                item.x0,
                item.x1,
                wall_y0,
                wall_y1,
                mask,
            );
            floor_stats.component_size_mean = component_size_mean(
                frame,
                item.x0,
                item.x1,
                floor_y0,
                item.y1,
                mask,
            );
            ceil_stats.component_size_mean = component_size_mean(
                frame,
                item.x0,
                item.x1,
                item.y0,
                ceil_y1.max(item.y0 + 1),
                mask,
            );
        }
        // Accent/trim shares the wall band support and its measured structure.
        let accent_stats = wall_stats;
        for (offset, stats) in [wall_stats, accent_stats, floor_stats, ceil_stats]
            .into_iter()
            .enumerate()
        {
            let material_index = base as usize + offset;
            if let Some(material) = set.materials.get_mut(material_index) {
                material.roughness = stats.roughness;
            }
            material_spatial.push(stats);
            material_emission.push(0.0);
            material_coverage.push((cluster.len() as f32 / valid_total).clamp(0.0, 1.0));
        }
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
                open_sky_share: ceiling_openness.clamp(0.0, 1.0),
            })
        } else {
            None
        };
        let support_conf = cluster.len() as f32 / (cluster.len() as f32 + 3.0);
        let confidence = (support_conf * (0.5 + 0.5 * pixel_cov.clamp(0.0, 1.0)))
            .clamp(0.0, 1.0);
        room_drafts.push(ObservedRoomDraft {
            support_count: cluster.len() as u32,
            confidence,
            light: room_light,
            openness,
            ceiling_openness,
            portal_width,
            portal,
        });
        // Collect candidate features from this room's non-surface p-sets.
        for (support, accum) in [(1u16, &wall_feat), (0u16, &floor_feat), (2u16, &ceil_feat)] {
            if accum.pixels == 0 {
                continue;
            }
            let mut order: Vec<usize> = (0..QUANT_BINS)
                .filter(|i| accum.bins[*i].count > 0)
                .collect();
            order.sort_by(|a, b| accum.bins[*b].count.cmp(&accum.bins[*a].count));
            let mut taken = 0usize;
            for bin in order {
                if taken >= FEATURE_MAX_PER_SUPPORT {
                    break;
                }
                let stat = &accum.bins[bin];
                let count = stat.count;
                let share = count as f32 / accum.pixels as f32;
                if share < FEATURE_MIN_SHARE || share > FEATURE_MAX_SHARE {
                    continue;
                }
                let colour = stat.mean();
                let exclude = match support {
                    0 => floor_colour,
                    2 => ceil_colour,
                    _ => wall_colour,
                };
                if (0..3).map(|c| (colour[c] - exclude[c]).abs()).fold(0.0f32, f32::max)
                    <= FEATURE_DISTANCE
                {
                    continue;
                }
                let u = (accum.anchor_u[bin] / count as f64) as f32;
                let v = (accum.anchor_v[bin] / count as f64) as f32;
                let half = [
                    (share * 1.5).clamp(0.012, 0.14),
                    (share * 1.1).clamp(0.010, 0.12),
                ];
                let raw_luma = accum.raw_luma[bin] / count.max(1) as f64 / 255.0;
                let emission = ((raw_luma as f32 - 0.55) * 3.0).clamp(0.0, FEATURE_EMISSION_MAX);
                pending_features.push((
                    room_index,
                    support,
                    colour,
                    [u.clamp(-0.45, 0.45), v.clamp(0.05, 0.95)],
                    half,
                    emission,
                    share,
                    count as u32,
                ));
                taken += 1;
            }
        }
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
    // Observed room adjacency from temporal transitions between room classes.
    let n_rooms = kept.len();
    let mut transitions = vec![vec![0u32; n_rooms]; n_rooms];
    let mut slot_room = vec![usize::MAX; valid.len()];
    for (room_index, cluster) in kept.iter().enumerate() {
        for slot in cluster {
            slot_room[*slot] = room_index;
        }
    }
    for pair in slot_room.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if a != usize::MAX && b != usize::MAX && a != b {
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
    let requested_materials = set.materials.len() + pending_features.len();
    let room_material_count = set.materials.len();
    let free_feature_slots = MAX_SEED_MATERIALS.saturating_sub(room_material_count);
    let keep_features = pending_features.len().min(free_feature_slots);
    let mut merged_features = 0u32;
    for (feature_index, (room_index, support, colour, anchor, half, emission, weight, count)) in
        pending_features.into_iter().enumerate()
    {
        let material = if feature_index < keep_features {
            let index = set.materials.len() as u16;
            let material = material_from_radiance(colour, weight);
            material_spatial.push(SpatialFormStats {
                roughness: material.roughness,
                ..SpatialFormStats::default()
            });
            material_emission.push(emission);
            material_coverage.push(weight.clamp(0.0, 1.0));
            set.materials.push(material);
            material_support.push(count);
            index
        } else {
            // Keep the world contract consistent under overflow: merge into
            // the nearest retained material by lifted albedo.
            let mut best = 0u16;
            let mut best_d = f32::INFINITY;
            for (candidate, m) in set.materials.iter().enumerate() {
                let d = (0..3)
                    .map(|c| (m.albedo[c] - colour[c] / 255.0).powi(2))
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
            room: room_index as u16,
            support,
            material,
            anchor,
            half_extent: half,
            emission,
            weight,
            provenance: ProvenanceRecord::new(
                Origin::Observed,
                crate::provenance::ProducerRelation::ObservedEvidence,
                0,
            ),
        });
    }
    let merge_policy = MaterialMergePolicy {
        budget: MAX_SEED_MATERIALS,
        requested: requested_materials,
        retained: set.materials.len().min(requested_materials),
        merged: merged_features,
        strategy: "support-ranked retain, nearest-albedo merge (deterministic)".into(),
    };

    // Per-frame chronology: every valid frame is assigned to one observed
    // region; refused frames remain explicit `u16::MAX` unknowns.
    let mut chronology = vec![u16::MAX; frames.len()];
    for (slot, &room) in slot_room.iter().enumerate() {
        if room != usize::MAX {
            chronology[valid[slot].index] = room as u16;
        }
    }
    // Undirected temporal contacts with normalised transition weights.
    let total_transitions: u32 = transitions.iter().flatten().sum();
    let mut world_contacts: Vec<ObservedContact> = Vec::new();
    for a in 0..n_rooms {
        for b in (a + 1)..n_rooms {
            let pair_transitions = transitions[a][b] + transitions[b][a];
            if pair_transitions > 0 {
                let weight = (pair_transitions as f32 / total_transitions.max(1) as f32)
                    .clamp(0.0, 1.0);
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
                                open_sky_share: 0.5
                                    * (left.open_sky_share + right.open_sky_share),
                            }),
                            (Some(portal), None) | (None, Some(portal)) => Some(portal),
                            (None, None) => None,
                        },
                        dihedral: None,
                        level_delta: None,
                        motor: None,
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
            })
        })
        .collect();
    let features_world: Vec<ObservedFeature> = set
        .features
        .iter()
        .map(|feature| ObservedFeature {
            region: feature.room,
            support: feature.support,
            material: feature.material,
            anchor: feature.anchor,
            half_extent: feature.half_extent,
            emission: feature.emission,
            weight: feature.weight,
            support_count: materials
                .get(feature.material as usize)
                .map(|m| m.support_count)
                .unwrap_or(0),
            confidence: feature.weight.clamp(0.0, 1.0),
            provenance: feature.provenance,
            object: Some(ObjectDetail {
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
            }),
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
        for feature in set.features.iter().filter(|f| f.room as usize == room_index) {
            features_by_support[(feature.support as usize).min(2)] += 1;
            max_feature_emission = max_feature_emission.max(feature.emission.max(0.0));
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
                feature_refs: features_world
                    .iter()
                    .enumerate()
                    .filter(|(_, feature)| feature.region == room_index as u16)
                    .map(|(index, _)| index.min(u16::MAX as usize) as u16)
                    .collect(),
                floor_level: None,
                ceiling_level: None,
                sky_openness: draft.ceiling_openness.clamp(0.0, 1.0),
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
    };
    attach_observer_support(&mut world, &room_centroids, views);
    world.validate()?;
    Ok(world)
}

fn attach_observer_support(
    world: &mut ObservedWorld,
    room_centroids: &[Vec<f32>],
    views: &[ObserverView],
) {
    if views.is_empty()
        || world.regions.is_empty()
        || room_centroids.len() != world.regions.len()
    {
        return;
    }
    let region_count = world.regions.len();
    let mut points: Vec<[Vec<[f32; 3]>; 3]> = (0..region_count)
        .map(|_| [Vec::new(), Vec::new(), Vec::new()])
        .collect();
    let mut camera_centers: Vec<Vec<[f64; 3]>> = vec![Vec::new(); region_count];
    for view in views {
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
        let feature = coarse_feature(&view.frame, x0, x1, y0, y1, mask);
        let Some((region_index, _)) = room_centroids
            .iter()
            .enumerate()
            .map(|(index, centroid)| (index, cluster_distance(&feature, centroid)))
            .min_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)))
        else {
            continue;
        };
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
                if !p.iter().all(|value| value.is_finite()) {
                    continue;
                }
                if points[region_index][support].len() < 4096 {
                    points[region_index][support].push(p);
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
            let hint = if support == 1 {
                [0.0, 0.0, 1.0]
            } else {
                [0.0, 1.0, 0.0]
            };
            let Some((mut normal, _, centroid)) =
                crate::plane_fit::fit_plane_positions(samples, Some(hint))
            else {
                continue;
            };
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
                if normal[0] * toward[0] + normal[1] * toward[1] + normal[2] * toward[2]
                    < 0.0
                {
                    normal = [-normal[0], -normal[1], -normal[2]];
                }
            }
            let offset = -(normal[0] * centroid[0]
                + normal[1] * centroid[1]
                + normal[2] * centroid[2]);
            let rms = (samples
                .iter()
                .map(|p| {
                    let d = normal[0] * p[0] + normal[1] * p[1] + normal[2] * p[2] + offset;
                    d * d
                })
                .sum::<f32>()
                / samples.len() as f32)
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
            let (mut u_lo, mut u_hi, mut v_lo, mut v_hi) =
                (f32::INFINITY, f32::NEG_INFINITY, f32::INFINITY, f32::NEG_INFINITY);
            for p in samples {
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
            let coverage = (samples.len() as f32 / 256.0).clamp(0.0, 1.0);
            let confidence = ((samples.len() as f32 / (samples.len() as f32 + 32.0))
                * (1.0 / (1.0 + rms * 4.0)))
                .clamp(0.0, 1.0);
            patches.push(SurfacePatch {
                support: support as u16,
                normal,
                center: Some(centroid),
                extent,
                material: support_materials[support],
                coverage,
                confidence,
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
                support.provenance = observed_evidence_provenance();
            }
            patched += 1;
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
        for contact in &mut world.contacts {
            let (a, b) = (contact.a as usize, contact.b as usize);
            if a >= levels.len() || b >= levels.len() {
                continue;
            }
            if let Some(relation) = contact.relation.as_mut() {
                if let (Some(na), Some(nb)) = (normals[a], normals[b]) {
                    let dot = (na[0] * nb[0] + na[1] * nb[1] + na[2] * nb[2])
                        .clamp(-1.0, 1.0);
                    relation.dihedral = Some(dot.abs().clamp(0.0, 1.0).acos());
                }
                if let (Some(la), Some(lb)) = (levels[a], levels[b]) {
                    relation.level_delta = Some(lb - la);
                }
            }
        }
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
            let f = |off: usize| -> f32 {
                f32::from_le_bytes(bytes[off..off + 4].try_into().unwrap())
            };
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
            let u = |off: usize| -> u16 {
                u16::from_le_bytes(bytes[off..off + 2].try_into().unwrap())
            };
            let f = |off: usize| -> f32 {
                f32::from_le_bytes(bytes[off..off + 4].try_into().unwrap())
            };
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
            let u = |off: usize| -> u16 {
                u16::from_le_bytes(bytes[off..off + 2].try_into().unwrap())
            };
            let f = |off: usize| -> f32 {
                f32::from_le_bytes(bytes[off..off + 4].try_into().unwrap())
            };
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
        RoomFrame {
            width,
            height,
            rgb,
        }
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
        assert_eq!(set.rooms.len(), 3);
        let wall_albedos: Vec<[f32; 3]> = set
            .rooms
            .iter()
            .map(|r| set.materials[r.wall as usize].albedo)
            .collect();
        assert!(wall_albedos[0][2] > wall_albedos[0][0]);
        assert!(wall_albedos[1][0] > wall_albedos[1][2]);
        assert!((wall_albedos[2][0] - wall_albedos[2][1]).abs() < 0.05);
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
            2,
            "dark blue and dark red rooms must not collapse into one bin"
        );
        let mut walls: Vec<[f32; 3]> = set
            .rooms
            .iter()
            .map(|r| set.materials[r.wall as usize].albedo)
            .collect();
        walls.sort_by(|a, b| (a[0] - a[2]).total_cmp(&(b[0] - b[2])));
        assert!(walls[0][2] > walls[0][0], "blue wall keeps blue dominance: {walls:?}");
        assert!(walls[1][0] > walls[1][2], "red wall keeps red dominance: {walls:?}");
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

    fn world_with_dynamic_detail(wall: [u8; 3], floor: [u8; 3], ceiling: [u8; 3], seed: u32) -> RoomFrame {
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
        RoomFrame {
            width,
            height,
            rgb,
        }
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
        let card = RoomFrame { width, height, rgb: card };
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
            (wall_rgb[0] - wall_rgb[1]).abs() < 0.08
                && (wall_rgb[1] - wall_rgb[2]).abs() < 0.08,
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
            if i == 4 { *slot == u16::MAX } else { *slot != u16::MAX }
        }));
        assert_eq!(world.regions.len(), 2);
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
        assert_eq!(projected.rooms.len(), 2);
        assert_eq!(projected, observe_room_set(&frames).unwrap());
        let encoded = world.encode().unwrap();
        assert_eq!(ObservedWorld::decode(&encoded).unwrap(), world);
    }

    #[test]
    fn bright_outdoor_and_dark_interior_stay_distinct_observed_regions() {
        let mut frames = Vec::new();
        for _ in 0..4 {
            frames.push(synthetic_room([190, 200, 220], [200, 185, 150], [230, 238, 250]));
        }
        for _ in 0..4 {
            frames.push(synthetic_room([55, 48, 42], [70, 70, 70], [22, 22, 22]));
        }
        let world = observe_world(&frames).unwrap();
        assert_eq!(world.regions.len(), 2);
        let mut lights: Vec<f32> = world.regions.iter().map(|r| r.light[0]).collect();
        lights.sort_by(f32::total_cmp);
        assert!(
            lights[1] > lights[0] + 0.25,
            "bright outdoor and dark interior must differ in measured light: {lights:?}"
        );
        assert!(world.regions.iter().all(|r| r.support_count == 4));
        assert!(world.regions.iter().all(|r| (r.weight - 0.5).abs() < 1.0e-4));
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
        assert_eq!(distinct_world.regions.len(), 3);
        assert!(distinct_world.regions.iter().all(|r| r.support_count >= 3));
        assert!(distinct_world
            .regions
            .iter()
            .all(|r| (r.weight - 1.0 / 3.0).abs() < 0.05));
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
            let appearance = material.appearance.as_ref().expect("v2 material appearance");
            assert!(appearance.spatial_form.contrast.is_finite());
            assert!(appearance.spatial_form.roughness > 0.0);
            assert!(appearance.coverage > 0.0);
            assert_eq!(appearance.provenance.origin, Origin::Observed);
        }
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
        let world = observe_world_with_observer(
            &frames,
            &vec![None; frames.len()],
            &[view],
        )
        .expect("metric support world");
        assert_eq!(world.regions.len(), 1);
        let support = world.regions[0].support.as_ref().expect("support");
        assert_eq!(support.support_space, SupportSpace::Metric3D);
        assert!(support.surface_patches.len() >= 2, "expected floor/wall/ceiling patches");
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
        let floor_level = support.floor_level.expect("floor level");
        let ceiling_level = support.ceiling_level.expect("ceiling level");
        assert!((floor_level - 0.0).abs() < 0.2, "floor {floor_level}");
        assert!((ceiling_level - ceiling_y).abs() < 0.3, "ceiling {ceiling_level}");
        for patch in &support.surface_patches {
            assert!(patch.extent.iter().all(|value| value.is_finite() && *value > 0.0));
            assert!(patch.coverage.is_finite() && patch.confidence.is_finite());
        }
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
            frames.push(synthetic_room([105, 105, 105], [112, 112, 112], [55, 55, 55]));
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
        let textured = if stats[0].edge_density > stats[1].edge_density { 0 } else { 1 };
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
        }));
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
}
