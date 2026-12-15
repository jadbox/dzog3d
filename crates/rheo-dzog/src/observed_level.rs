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

use crate::implicate::{SeedMaterial, SeedRoom};

/// Magic of a bundle `observed/rooms` section.
pub const ROOM_SECTION_MAGIC: [u8; 4] = *b"ROOM";
/// Binary format version.
pub const ROOM_SECTION_VERSION: u32 = 1;
/// Hard bound on observed room records.
pub const MAX_OBSERVED_ROOMS: usize = 64;

const QUANT_BINS: usize = 512;
const COARSE_BINS: usize = 64;
/// Total-variation radius (L1/2) of the coarse wall-band histogram. Two
/// frames whose wall materials differ by more than one third of their
/// histogram mass observe different room materials; this is the material
/// partition radius, not a style switch.
const ROOM_TV_RADIUS: f32 = 0.55;
/// A room must persist for at least this many sampled frames (1 fps scan).
const MIN_ROOM_FRAMES: usize = 3;
/// Screen border/background distance (max channel diff, 0..255).
const BORDER_DISTANCE: u8 = 14;
/// A world window mostly equal to the screen border is a UI/menu card.
const BORDER_FRACTION_LIMIT: f32 = 0.25;
const MIN_MEAN: f32 = 10.0;
const MIN_STD: f32 = 5.0;
/// Colours this close to the global floor/ceiling support p-set are support
/// (not wall) materials when selecting a room's wall p-set.
const SUPPORT_COLOUR_DISTANCE: f32 = 28.0;
/// A secondary wall p-set needs this share of wall pixels to be the accent.
const ACCENT_MIN_SHARE: f32 = 0.02;
/// Horizontal-to-vertical luminance-gradient ratio above which the wall is
/// observed to be vertical timber panelling (strong vertical seams) rather
/// than block masonry. This is a measured texture orientation, not a colour.
const WALL_PLANK_ANISOTROPY: f64 = 2.5;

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

fn frame_stats(frame: &RoomFrame, x0: usize, x1: usize, y0: usize, y1: usize) -> (f32, f32, f32) {
    let count = ((x1 - x0) * (y1 - y0)) as f64;
    let mut sum = 0.0f64;
    let mut sum2 = 0.0f64;
    for y in y0..y1 {
        for x in x0..x1 {
            let rgb = frame.at(x, y);
            for v in rgb {
                sum += v as f64;
                sum2 += (v as f64) * (v as f64);
            }
        }
    }
    let n = count * 3.0;
    let mean = sum / n;
    let variance = (sum2 / n - mean * mean).max(0.0);
    (mean as f32, variance.sqrt() as f32, n as f32)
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

fn coarse_feature(
    frame: &RoomFrame,
    x0: usize,
    x1: usize,
    y0: usize,
    y1: usize,
) -> Vec<f32> {
    let h = y1 - y0;
    let my0 = y0 + h / 4;
    let my1 = y0 + (3 * h) / 4;
    let mut counts = vec![0u32; COARSE_BINS];
    let mut total = 0u64;
    for y in my0..my1 {
        for x in x0..x1 {
            counts[quant64(frame.at(x, y))] += 1;
            total += 1;
        }
    }
    let inv = 1.0 / total.max(1) as f32;
    counts.into_iter().map(|c| c as f32 * inv).collect()
}

fn add_band(
    frame: &RoomFrame,
    x0: usize,
    x1: usize,
    y0: usize,
    y1: usize,
    bins: &mut [BinStat; QUANT_BINS],
) {
    for y in y0..y1 {
        for x in x0..x1 {
            bins[quant512(frame.at(x, y))].add(frame.at(x, y));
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
        ((mean + (c[0] - mean) * 2.2) * scale).clamp(0.03, 0.85),
        ((mean + (c[1] - mean) * 2.2) * scale).clamp(0.03, 0.85),
        ((mean + (c[2] - mean) * 2.2) * scale).clamp(0.03, 0.85),
    ];
    SeedMaterial {
        albedo,
        roughness: 0.75,
        form: 0,
        weight: weight.max(0.0),
    }
}

/// Observe the ordered set of room motifs in a sampled source video.
pub fn observe_room_set(frames: &[RoomFrame]) -> Result<ObservedRoomSet, String> {
    if frames.is_empty() {
        return Err("observed level: no frames supplied".into());
    }
    let mut valid: Vec<ValidFrame> = Vec::new();
    let mut global_floor: [BinStat; QUANT_BINS] = std::array::from_fn(|_| BinStat::new());
    let mut global_ceil: [BinStat; QUANT_BINS] = std::array::from_fn(|_| BinStat::new());
    for (index, frame) in frames.iter().enumerate() {
        let Some((x0, x1, y0, y1)) = world_bounds(frame) else {
            continue;
        };
        let border = border_color(frame);
        let (mean, std, _) = frame_stats(frame, x0, x1, y0, y1);
        if mean < MIN_MEAN || std < MIN_STD {
            continue;
        }
        if border_fraction(frame, border, x0, x1, y0, y1) > BORDER_FRACTION_LIMIT {
            continue;
        }
        let feature = coarse_feature(frame, x0, x1, y0, y1);
        let h = y1 - y0;
        let floor_y0 = y0 + (h * 88) / 100;
        let ceil_y1 = y0 + (h * 10) / 100;
        add_band(frame, x0, x1, floor_y0, y1, &mut global_floor);
        add_band(frame, x0, x1, y0, ceil_y1.max(y0 + 1), &mut global_ceil);
        valid.push(ValidFrame {
            index,
            x0,
            x1,
            y0,
            y1,
            feature,
        });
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

    // Temporal leader clustering by wall-band material p-set.
    let mut centroids: Vec<Vec<f32>> = Vec::new();
    let mut members: Vec<Vec<usize>> = Vec::new();
    for (slot, item) in valid.iter().enumerate() {
        let mut best = None;
        let mut best_distance = f32::INFINITY;
        for (ci, centroid) in centroids.iter().enumerate() {
            let distance = 0.5
                * centroid
                    .iter()
                    .zip(&item.feature)
                    .map(|(a, b)| (a - b).abs())
                    .sum::<f32>();
            if distance < best_distance {
                best_distance = distance;
                best = Some(ci);
            }
        }
        if let Some(ci) = best
            && best_distance < ROOM_TV_RADIUS
        {
            let n = members[ci].len() as f32;
            for (a, b) in centroids[ci].iter_mut().zip(&item.feature) {
                *a = (*a * n + *b) / (n + 1.0);
            }
            members[ci].push(slot);
        } else {
            centroids.push(item.feature.clone());
            members.push(vec![slot]);
        }
    }
    let mut kept: Vec<Vec<usize>> = members
        .iter()
        .filter(|m| m.len() >= MIN_ROOM_FRAMES)
        .cloned()
        .collect();
    if kept.is_empty() {
        let mut all: Vec<Vec<usize>> = members;
        all.sort_by_key(|m| std::cmp::Reverse(m.len()));
        if let Some(largest) = all.into_iter().next() {
            kept.push(largest);
        }
    }
    if kept.len() > MAX_OBSERVED_ROOMS {
        kept.truncate(MAX_OBSERVED_ROOMS);
    }

    let mut set = ObservedRoomSet {
        materials: Vec::new(),
        rooms: Vec::new(),
    };
    let valid_total = valid.len() as f32;
    for cluster in &kept {
        let mut wall_bins: [BinStat; QUANT_BINS] = std::array::from_fn(|_| BinStat::new());
        let mut floor_bins: [BinStat; QUANT_BINS] = std::array::from_fn(|_| BinStat::new());
        let mut ceil_bins: [BinStat; QUANT_BINS] = std::array::from_fn(|_| BinStat::new());
        let mut grad_ratios: Vec<f64> = Vec::new();
        for &slot in cluster {
            let item = &valid[slot];
            let frame = &frames[item.index];
            let h = item.y1 - item.y0;
            let wall_y0 = item.y0 + (h * 30) / 100;
            let wall_y1 = item.y0 + (h * 70) / 100;
            let floor_y0 = item.y0 + (h * 88) / 100;
            let ceil_y1 = item.y0 + (h * 10) / 100;
            add_band(frame, item.x0, item.x1, wall_y0, wall_y1, &mut wall_bins);
            add_band(frame, item.x0, item.x1, floor_y0, item.y1, &mut floor_bins);
            add_band(frame, item.x0, item.x1, item.y0, ceil_y1.max(item.y0 + 1), &mut ceil_bins);
            let mut grad_x = 0.0f64;
            let mut grad_y = 0.0f64;
            for y in wall_y0..wall_y1.saturating_sub(1) {
                for x in item.x0..item.x1.saturating_sub(1) {
                    let luma = |rgb: [u8; 3]| -> f64 {
                        0.2126 * rgb[0] as f64 + 0.7152 * rgb[1] as f64 + 0.0722 * rgb[2] as f64
                    };
                    let l0 = luma(frame.at(x, y));
                    grad_x += (l0 - luma(frame.at(x + 1, y))).abs();
                    grad_y += (l0 - luma(frame.at(x, y + 1))).abs();
                }
            }
            grad_ratios.push(grad_x / grad_y.max(1.0e-3));
        }
        grad_ratios.sort_by(|a, b| a.total_cmp(b));
        let wall_anisotropy = if grad_ratios.is_empty() {
            1.0
        } else {
            grad_ratios[grad_ratios.len() / 2]
        };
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
        let floor_bin = sorted_bins(&floor_bins)
            .first()
            .copied()
            .unwrap_or(0);
        let ceil_bin = sorted_bins(&ceil_bins)
            .first()
            .copied()
            .unwrap_or(0);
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
        }
        set.materials.push(wall_material);
        set.materials
            .push(material_from_radiance(accent_colour, accent_weight));
        set.materials
            .push(material_from_radiance(floor_colour, floor_weight));
        set.materials
            .push(material_from_radiance(ceil_colour, ceil_weight));
        set.rooms.push(SeedRoom {
            wall: base,
            accent: base + 1,
            floor: base + 2,
            ceiling: base + 3,
            weight: cluster.len() as f32 / valid_total,
        });
    }
    Ok(set)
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
            room.validate(self.materials.len())?;
        }
        Ok(())
    }

    /// Encode the bundle `observed/rooms` section.
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        let mut out = Vec::with_capacity(
            16 + self.materials.len() * 24 + self.rooms.len() * 12,
        );
        out.extend_from_slice(&ROOM_SECTION_MAGIC);
        out.extend_from_slice(&ROOM_SECTION_VERSION.to_le_bytes());
        out.extend_from_slice(&(self.rooms.len() as u32).to_le_bytes());
        out.extend_from_slice(&(self.materials.len() as u32).to_le_bytes());
        for m in &self.materials {
            for v in m.albedo {
                out.extend_from_slice(&v.to_le_bytes());
            }
            out.extend_from_slice(&m.roughness.to_le_bytes());
            out.extend_from_slice(&m.form.to_le_bytes());
            out.extend_from_slice(&m.weight.to_le_bytes());
        }
        for r in &self.rooms {
            out.extend_from_slice(&r.wall.to_le_bytes());
            out.extend_from_slice(&r.accent.to_le_bytes());
            out.extend_from_slice(&r.floor.to_le_bytes());
            out.extend_from_slice(&r.ceiling.to_le_bytes());
            out.extend_from_slice(&r.weight.to_le_bytes());
        }
        Ok(out)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < 16 || bytes[0..4] != ROOM_SECTION_MAGIC {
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
        if room_count > MAX_OBSERVED_ROOMS || material_count > 1024 {
            return Err("observed rooms section exceeds its record bounds".into());
        }
        let expected = 16 + material_count * 24 + room_count * 12;
        if bytes.len() != expected {
            return Err(format!(
                "observed rooms section is {} bytes, expected {expected}",
                bytes.len()
            ));
        }
        let mut offset = 16;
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
            let wall = u(offset);
            let accent = u(offset + 2);
            let floor = u(offset + 4);
            let ceiling = u(offset + 6);
            let weight =
                f32::from_le_bytes(bytes[offset + 8..offset + 12].try_into().unwrap());
            offset += 12;
            rooms.push(SeedRoom {
                wall,
                accent,
                floor,
                ceiling,
                weight,
            });
        }
        let set = Self { materials, rooms };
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
            for y in 16..140 {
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
    fn border_dominant_frames_are_not_world_observations() {
        let frame = RoomFrame {
            width: 320,
            height: 200,
            rgb: vec![[0, 56, 66]; 320 * 200],
        };
        assert!(observe_room_set(&[frame]).is_err());
    }
}
