//! Block-matching video tracker with camera-motion compensation.
//!
//! Each frame pair is segmented into blocks. A coarse SAD search gives local
//! motion; a robust affine model absorbs camera motion; residual blocks are
//! connected into detections and linked into tracks. Track positions are the
//! integrated residual (motion relative to the scene), so a static object on a
//! moving camera is `static`, not `translation`.
//!
//! This is a measurement instrument. It reports coverage and failures; it does
//! not assume every residual is an actor.

pub mod actor_residual;
pub mod flow;
pub mod holo;
pub mod observer;

use std::path::{Path, PathBuf};

use image::imageops::FilterType;
use rheo_motion::{AgencyEvidence, MotionClass, TrackSample, agency, classify};
use serde::{Deserialize, Serialize};

/// Tracker options.
#[derive(Clone, Copy, Debug)]
pub struct TrackOptions {
    pub width: u32,
    pub height: u32,
    pub block: usize,
    pub stride: usize,
    pub search_px: i32,
    pub min_sad: f32,
    pub min_residual_px: f32,
    pub min_component_blocks: usize,
    pub min_track_len: usize,
    pub fps: f32,
    pub metres_per_pixel: f32,
}

impl Default for TrackOptions {
    fn default() -> Self {
        Self {
            width: 480,
            height: 270,
            block: 8,
            stride: 4,
            search_px: 12,
            min_sad: 24.0,
            min_residual_px: 2.5,
            min_component_blocks: 2,
            min_track_len: 5,
            fps: 10.0,
            metres_per_pixel: 0.01,
        }
    }
}

/// Injected control. `None` is the real clip.
#[derive(Clone, Copy, Debug)]
pub enum Injection {
    None,
    /// Whole-frame pan, `px_per_frame` accumulating with frame index.
    Pan {
        px_per_frame: f32,
    },
    /// Bright square moving horizontally.
    Patch {
        size: usize,
        speed_px: f32,
    },
}

/// One classified track.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TrackSummary {
    pub samples: usize,
    pub class: String,
    /// Agency label after the intervention gate; no interventions in the real
    /// clip means movers are `animating_asset`, never `agent`.
    pub agency: String,
    pub period_s: Option<f32>,
    pub confidence: f32,
    pub mean_residual_px: f32,
    pub motion_px: [f32; 2],
    /// Integrated residual path length; robust to oscillation.
    pub path_px: f32,
}

/// Tracker report.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TrackReport {
    pub frames: usize,
    pub mean_valid_fraction: f32,
    pub detections: usize,
    pub tracks: Vec<TrackSummary>,
    pub classified: usize,
    pub static_tracks: usize,
    pub translation_tracks: usize,
    pub periodic_tracks: usize,
    pub unknown_tracks: usize,
    pub mean_residual_px: f32,
    pub longest_track_samples: usize,
    pub max_motion_px: f32,
    pub max_path_px: f32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Detection {
    pub(crate) frame: usize,
    pub(crate) centroid: [f32; 2],
    /// Camera motion at the detection, pixels per frame.
    pub(crate) background: [f32; 2],
    /// Edge magnitude of a 32x32 patch at the component bbox center.
    pub(crate) template: [u8; 1024],
    /// Direct residual flow, when the detector supplies it.
    pub(crate) residual: Option<[f32; 2]>,
}

#[derive(Clone, Debug)]
struct Track {
    last_frame: usize,
    last_centroid: [f32; 2],
    samples: Vec<TrackSample>,
    residuals: Vec<f32>,
    motion: [f32; 2],
    path: f32,
    velocity: [f32; 2],
    template: [u8; 1024],
    smoothed: [f32; 2],
}

/// Track a directory of ordered PNG frames.
pub fn track_dir(
    dir: &Path,
    options: TrackOptions,
    injection: Injection,
) -> Result<TrackReport, String> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|error| format!("{}: {error}", dir.display()))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|extension| extension == "png"))
        .collect();
    paths.sort();
    track_frames(&paths, options, injection)
}

/// Track an explicit ordered frame list.
pub fn track_frames(
    paths: &[PathBuf],
    options: TrackOptions,
    injection: Injection,
) -> Result<TrackReport, String> {
    if paths.len() < 2 {
        return Err("track: at least two frames are required".into());
    }
    let mut frames = Vec::new();
    for (index, path) in paths.iter().enumerate() {
        let image = image::open(path)
            .map_err(|error| format!("{}: {error}", path.display()))?
            .to_luma8();
        let mut small =
            image::imageops::resize(&image, options.width, options.height, FilterType::Triangle);
        apply_injection(&mut small, injection, index);
        frames.push(small);
    }
    let width = options.width as usize;
    let height = options.height as usize;
    let mut detections = Vec::new();
    let mut valid_fraction_sum = 0.0f32;
    let mut residual_sum = 0.0f32;
    let mut residual_count = 0usize;
    for frame in 0..frames.len().saturating_sub(1) {
        let (valid, residual_mean, mut frame_detections) = frame_detections(
            frames[frame].as_raw(),
            frames[frame + 1].as_raw(),
            width,
            height,
            options,
            frame,
        );
        valid_fraction_sum += valid;
        residual_sum += residual_mean;
        residual_count += 1;
        detections.append(&mut frame_detections);
    }
    Ok(assemble(
        frames.len(),
        valid_fraction_sum,
        residual_sum,
        residual_count,
        detections,
        options,
    ))
}

pub(crate) fn assemble(
    frames: usize,
    valid_fraction_sum: f32,
    residual_sum: f32,
    residual_count: usize,
    mut detections: Vec<Detection>,
    options: TrackOptions,
) -> TrackReport {
    detections.sort_by_key(|detection| detection.frame);
    let mut tracks: Vec<Track> = Vec::new();
    for detection in detections {
        let nearest = tracks
            .iter()
            .enumerate()
            .filter(|(_, track)| detection.frame == track.last_frame + 1)
            .map(|(index, track)| {
                let expected = [
                    track.last_centroid[0] + track.velocity[0],
                    track.last_centroid[1] + track.velocity[1],
                ];
                let dx = detection.centroid[0] - expected[0];
                let dy = detection.centroid[1] - expected[1];
                let distance = (dx * dx + dy * dy).sqrt();
                let speed = (track.velocity[0] * track.velocity[0]
                    + track.velocity[1] * track.velocity[1])
                    .sqrt();
                let gate = 30.0 + 0.8 * speed;
                let similarity = ncc(&track.template, &detection.template);
                (index, distance + (1.0 - similarity) * 24.0)
            })
            .filter(|(index, _)| {
                let track = &tracks[*index];
                let expected = [
                    track.last_centroid[0] + track.velocity[0],
                    track.last_centroid[1] + track.velocity[1],
                ];
                let dx = detection.centroid[0] - expected[0];
                let dy = detection.centroid[1] - expected[1];
                let speed = (track.velocity[0] * track.velocity[0]
                    + track.velocity[1] * track.velocity[1])
                    .sqrt();
                (dx * dx + dy * dy).sqrt() < 30.0 + 0.8 * speed
            })
            .min_by(|left, right| left.1.total_cmp(&right.1));
        match nearest {
            Some((index, _)) => {
                let track = &mut tracks[index];
                let previous = track.last_centroid;
                track.last_frame = detection.frame;
                track.last_centroid = detection.centroid;
                // Residual must use the centroid before the update.
                let residual = detection.residual.unwrap_or([
                    detection.centroid[0] - previous[0] - detection.background[0],
                    detection.centroid[1] - previous[1] - detection.background[1],
                ]);
                track.samples.push(TrackSample {
                    t: detection.frame as f32 / options.fps,
                    xyz: [
                        track.smoothed[0] * options.metres_per_pixel,
                        track.smoothed[1] * options.metres_per_pixel,
                        0.0,
                    ],
                });
                track.motion[0] += residual[0];
                track.motion[1] += residual[1];
                track.path += (residual[0] * residual[0] + residual[1] * residual[1]).sqrt();
                let observed = [
                    detection.centroid[0] - previous[0],
                    detection.centroid[1] - previous[1],
                ];
                track.velocity[0] = 0.7 * track.velocity[0] + 0.3 * observed[0];
                track.velocity[1] = 0.7 * track.velocity[1] + 0.3 * observed[1];
                track.template = detection.template;
                track.smoothed[0] = 0.5 * track.smoothed[0] + 0.5 * track.motion[0];
                track.smoothed[1] = 0.5 * track.smoothed[1] + 0.5 * track.motion[1];
                track
                    .residuals
                    .push((residual[0] * residual[0] + residual[1] * residual[1]).sqrt());
            }
            None => tracks.push(Track {
                last_frame: detection.frame,
                last_centroid: detection.centroid,
                samples: vec![TrackSample {
                    t: detection.frame as f32 / options.fps,
                    xyz: [0.0, 0.0, 0.0],
                }],
                residuals: vec![0.0],
                motion: [0.0, 0.0],
                path: 0.0,
                velocity: [0.0, 0.0],
                template: detection.template,
                smoothed: [0.0, 0.0],
            }),
        }
    }
    let mut summaries = Vec::new();
    let mut static_tracks = 0;
    let mut translation_tracks = 0;
    let mut periodic_tracks = 0;
    let mut unknown_tracks = 0;
    for track in tracks
        .into_iter()
        .filter(|track| track.samples.len() >= options.min_track_len)
    {
        let classification = classify(&track.samples);
        let summary = TrackSummary {
            samples: track.samples.len(),
            class: match classification.class {
                MotionClass::Static => "static",
                MotionClass::Translation => "translation",
                MotionClass::Periodic { .. } => "periodic",
                MotionClass::Unknown => "unknown",
            }
            .into(),
            agency: agency(classification.class, AgencyEvidence::None).into(),
            period_s: match classification.class {
                MotionClass::Periodic { period_s } => Some(period_s),
                _ => None,
            },
            confidence: classification.confidence,
            mean_residual_px: track.residuals.iter().sum::<f32>() / track.residuals.len() as f32,
            motion_px: track.motion,
            path_px: track.path,
        };
        match classification.class {
            MotionClass::Static => static_tracks += 1,
            MotionClass::Translation => translation_tracks += 1,
            MotionClass::Periodic { .. } => periodic_tracks += 1,
            MotionClass::Unknown => unknown_tracks += 1,
        }
        summaries.push(summary);
    }
    // Agency is intervention-gated; the real clip supplies no interventions.
    let classified = summaries
        .iter()
        .filter(|summary| summary.class != "unknown")
        .count();
    TrackReport {
        frames,
        mean_valid_fraction: valid_fraction_sum / residual_count.max(1) as f32,
        detections: summaries.iter().map(|summary| summary.samples).sum(),
        classified,
        static_tracks,
        translation_tracks,
        periodic_tracks,
        unknown_tracks,
        mean_residual_px: residual_sum / residual_count.max(1) as f32,
        longest_track_samples: summaries
            .iter()
            .map(|track| track.samples)
            .max()
            .unwrap_or(0),
        max_motion_px: summaries
            .iter()
            .map(|track| {
                (track.motion_px[0] * track.motion_px[0] + track.motion_px[1] * track.motion_px[1])
                    .sqrt()
            })
            .fold(0.0, f32::max),
        max_path_px: summaries
            .iter()
            .map(|track| track.path_px)
            .fold(0.0, f32::max),
        tracks: summaries,
    }
}

pub(crate) fn apply_injection(frame: &mut image::GrayImage, injection: Injection, index: usize) {
    match injection {
        Injection::None => {}
        Injection::Pan { px_per_frame } => {
            let shift = (px_per_frame * index as f32).round() as i32;
            let width = frame.width() as i32;
            let height = frame.height() as i32;
            let source = frame.clone();
            for y in 0..height {
                for x in 0..width {
                    let sx = (x - shift).clamp(0, width - 1) as u32;
                    frame.put_pixel(x as u32, y as u32, *source.get_pixel(sx, y as u32));
                }
            }
        }
        Injection::Patch { size, speed_px } => {
            let x0 = 20 + (speed_px * index as f32) as i32;
            let y0 = frame.height() as i32 / 2 - size as i32 / 2;
            for y in y0..y0 + size as i32 {
                for x in x0..x0 + size as i32 {
                    if x >= 0 && y >= 0 && x < frame.width() as i32 && y < frame.height() as i32 {
                        // Deterministic noise, not a checkerboard: a periodic
                        // texture aliases under a +20 px shift (20 mod 8 = 4)
                        // and the tracker locks onto the -4 px alias.
                        let mut hash = ((x - x0) as u32).wrapping_mul(0x9e37_79b9)
                            ^ ((y - y0) as u32).wrapping_mul(0x85eb_ca6b);
                        hash ^= hash >> 16;
                        hash = hash.wrapping_mul(0x7feb_352d);
                        hash ^= hash >> 15;
                        frame.put_pixel(x as u32, y as u32, image::Luma([(hash & 0xFF) as u8]));
                    }
                }
            }
        }
    }
}

/// Returns `(valid_fraction, mean_residual, detections)` for one frame pair.
fn frame_detections(
    previous: &[u8],
    next: &[u8],
    width: usize,
    height: usize,
    options: TrackOptions,
    frame: usize,
) -> (f32, f32, Vec<Detection>) {
    let block = options.block;
    let stride = options.stride;
    let radius = options.search_px;
    let mut motions: Vec<(f32, f32, f32, f32, usize, usize)> = Vec::new();
    let columns = (width - block) / stride + 1;
    let rows = (height - block) / stride + 1;
    for row in 0..rows {
        for column in 0..columns {
            let x0 = column * stride;
            let y0 = row * stride;
            let mut best = (f32::INFINITY, 0i32, 0i32);
            let mut second = f32::INFINITY;
            for dy in (-radius..=radius).step_by(2) {
                for dx in (-radius..=radius).step_by(2) {
                    if x0 as i32 + dx < 0
                        || y0 as i32 + dy < 0
                        || x0 as i32 + dx + block as i32 > width as i32
                        || y0 as i32 + dy + block as i32 > height as i32
                    {
                        continue;
                    }
                    let sad = block_sad(previous, next, width, x0, y0, dx, dy, block);
                    if sad < best.0 {
                        second = best.0;
                        best = (sad, dx, dy);
                    } else if sad < second {
                        second = sad;
                    }
                }
            }
            if !best.0.is_finite() || best.0 / 16.0 > options.min_sad {
                continue;
            }
            // Ambiguity rejection: a match must beat the runner-up.
            if second.is_finite() && best.0 > 0.85 * second {
                continue;
            }
            motions.push((
                (x0 + block / 2) as f32,
                (y0 + block / 2) as f32,
                best.1 as f32,
                best.2 as f32,
                column,
                row,
            ));
        }
    }
    let valid_fraction = motions.len() as f32 / (columns * rows).max(1) as f32;
    if motions.len() < 6 {
        return (valid_fraction, 0.0, Vec::new());
    }
    // Robust quadratic fit of camera motion; a running camera has strong
    // parallax that an affine model cannot absorb.
    let mut model = solve_global(&motions);
    for _ in 0..2 {
        let residuals: Vec<f32> = motions
            .iter()
            .map(|(x, y, u, v, _, _)| {
                let predicted = global_motion(&model, *x, *y);
                ((u - predicted.0).powi(2) + (v - predicted.1).powi(2)).sqrt()
            })
            .collect();
        let mut sorted = residuals.clone();
        sorted.sort_by(f32::total_cmp);
        let cutoff = sorted[(sorted.len() as f32 * 0.8) as usize];
        let kept: Vec<_> = motions
            .iter()
            .zip(&residuals)
            .filter(|(_, residual)| **residual <= cutoff)
            .map(|(motion, _)| *motion)
            .collect();
        if kept.len() < 6 {
            break;
        }
        model = solve_global(&kept);
    }
    let mut residual_sum = 0.0;
    for (x, y, u, v, _, _) in &motions {
        let predicted = global_motion(&model, *x, *y);
        let rx = u - predicted.0;
        let ry = v - predicted.1;
        residual_sum += (rx * rx + ry * ry).sqrt();
    }
    // Piecewise affine compensation: a running camera has depth-dependent
    // parallax that one global model cannot absorb. Each tile gets its own
    // affine fit, with the global quadratic as fallback.
    let tiles = fit_tiles(&motions, width, height, &model, 2, 2);
    let mut warped = vec![None; width * height];
    let mut valid = vec![false; width * height];
    for y in 0..height {
        for x in 0..width {
            let tile = tile_index(x, y, width, height, 2, 2);
            let local = tiles[tile];
            let (u, v) = affine(&local, x as f32, y as f32);
            let tx = x as i32 + u.round() as i32;
            let ty = y as i32 + v.round() as i32;
            if tx >= 0 && ty >= 0 && tx < width as i32 && ty < height as i32 {
                // A strict forward-backward test rejects movers as
                // disocclusions. Keep the forward warp; erosion and the
                // coarse-cell threshold remove thin occlusion edges.
                warped[(ty as usize) * width + tx as usize] = Some(previous[y * width + x]);
                valid[(ty as usize) * width + tx as usize] = true;
            }
        }
    }
    let mut mask = vec![false; width * height];
    for index in 0..width * height {
        if valid[index] {
            if let Some(value) = warped[index] {
                if (value as i32 - next[index] as i32).abs() > 30 {
                    mask[index] = true;
                }
            }
        }
    }
    // Erode one pixel: thin occlusion boundaries are not movers.
    let mut eroded = vec![false; width * height];
    for y in 1..height - 1 {
        for x in 1..width - 1 {
            let index = y * width + x;
            if mask[index]
                && mask[index - 1]
                && mask[index + 1]
                && mask[index - width]
                && mask[index + width]
            {
                eroded[index] = true;
            }
        }
    }
    mask = eroded;
    // Coarse cells: a textured mover breaks into checkerboard fragments at
    // pixel scale. A cell is occupied when enough of its pixels changed;
    // thin occlusion edges do not fill a cell.
    let cell = 16usize;
    let grid_width = width / cell;
    let grid_height = height / cell;
    let mut cells = vec![false; grid_width * grid_height];
    for gy in 0..grid_height {
        for gx in 0..grid_width {
            let mut changed = 0usize;
            for y in 0..cell {
                for x in 0..cell {
                    let index = (gy * cell + y) * width + gx * cell + x;
                    if mask[index] {
                        changed += 1;
                    }
                }
            }
            cells[gy * grid_width + gx] = changed * 5 >= cell * cell;
        }
    }
    let mut visited = vec![false; cells.len()];
    let mut detections = Vec::new();
    for seed in 0..cells.len() {
        if !cells[seed] || visited[seed] {
            continue;
        }
        let mut queue = vec![seed];
        visited[seed] = true;
        let mut count = 0usize;
        let mut sum_x = 0.0;
        let mut sum_y = 0.0;
        let mut min_cell = [usize::MAX; 2];
        let mut max_cell = [0usize; 2];
        while let Some(index) = queue.pop() {
            let x = index % grid_width;
            let y = index / grid_width;
            count += 1;
            min_cell[0] = min_cell[0].min(x);
            min_cell[1] = min_cell[1].min(y);
            max_cell[0] = max_cell[0].max(x);
            max_cell[1] = max_cell[1].max(y);
            sum_x += (x * cell) as f32 + cell as f32 / 2.0;
            sum_y += (y * cell) as f32 + cell as f32 / 2.0;
            let neighbours = [
                (x > 0).then(|| index - 1),
                (x + 1 < grid_width).then(|| index + 1),
                (y > 0).then(|| index - grid_width),
                (y + 1 < grid_height).then(|| index + grid_width),
            ];
            for neighbour in neighbours.into_iter().flatten() {
                if cells[neighbour] && !visited[neighbour] {
                    visited[neighbour] = true;
                    queue.push(neighbour);
                }
            }
        }
        if count >= options.min_component_blocks {
            let centroid = [sum_x / count as f32, sum_y / count as f32];
            let background = global_motion(&model, centroid[0], centroid[1]);
            let bbox_center = [
                (min_cell[0] as f32 + max_cell[0] as f32 + 1.0) * cell as f32 / 2.0,
                (min_cell[1] as f32 + max_cell[1] as f32 + 1.0) * cell as f32 / 2.0,
            ];
            detections.push(Detection {
                frame,
                centroid,
                background: [background.0, background.1],
                template: edges(&patch32(next, width, height, bbox_center)),
                residual: None,
            });
        }
    }
    (
        valid_fraction,
        residual_sum / motions.len() as f32,
        detections,
    )
}

fn patch32(frame: &[u8], width: usize, height: usize, center: [f32; 2]) -> [u8; 1024] {
    let mut out = [0u8; 1024];
    let x0 = center[0].round() as i32 - 16;
    let y0 = center[1].round() as i32 - 16;
    for y in 0..32 {
        for x in 0..32 {
            let sx = x0 + x as i32;
            let sy = y0 + y as i32;
            out[y * 32 + x] = if sx >= 0 && sy >= 0 && sx < width as i32 && sy < height as i32 {
                frame[sy as usize * width + sx as usize]
            } else {
                0
            };
        }
    }
    out
}

fn edges(patch: &[u8; 1024]) -> [u8; 1024] {
    let mut out = [0u8; 1024];
    for y in 1..31 {
        for x in 1..31 {
            let at = |dx: i32, dy: i32| {
                patch[(y as i32 + dy) as usize * 32 + (x as i32 + dx) as usize] as i32
            };
            let gx = -at(-1, -1) - 2 * at(-1, 0) - at(-1, 1) + at(1, -1) + 2 * at(1, 0) + at(1, 1);
            let gy = -at(-1, -1) - 2 * at(0, -1) - at(1, -1) + at(-1, 1) + 2 * at(0, 1) + at(1, 1);
            out[y * 32 + x] = ((gx * gx + gy * gy) as f32).sqrt().min(255.0) as u8;
        }
    }
    out
}

fn ncc(a: &[u8; 1024], b: &[u8; 1024]) -> f32 {
    let mean_a = a.iter().map(|value| *value as f32).sum::<f32>() / 1024.0;
    let mean_b = b.iter().map(|value| *value as f32).sum::<f32>() / 1024.0;
    let mut covariance = 0.0;
    let mut variance_a = 0.0;
    let mut variance_b = 0.0;
    for index in 0..1024 {
        let da = a[index] as f32 - mean_a;
        let db = b[index] as f32 - mean_b;
        covariance += da * db;
        variance_a += da * da;
        variance_b += db * db;
    }
    if variance_a < 1.0e-6 || variance_b < 1.0e-6 {
        return 0.0;
    }
    covariance / (variance_a.sqrt() * variance_b.sqrt())
}

fn tile_index(
    x: usize,
    y: usize,
    width: usize,
    height: usize,
    columns: usize,
    rows: usize,
) -> usize {
    let column = (x * columns / width.max(1)).min(columns - 1);
    let row = (y * rows / height.max(1)).min(rows - 1);
    row * columns + column
}

fn fit_tiles(
    motions: &[(f32, f32, f32, f32, usize, usize)],
    width: usize,
    height: usize,
    fallback: &[f32; 12],
    columns: usize,
    rows: usize,
) -> Vec<[f32; 6]> {
    let mut tiles = Vec::with_capacity(columns * rows);
    for row in 0..rows {
        for column in 0..columns {
            let x0 = column as f32 * width as f32 / columns as f32;
            let x1 = (column + 1) as f32 * width as f32 / columns as f32;
            let y0 = row as f32 * height as f32 / rows as f32;
            let y1 = (row + 1) as f32 * height as f32 / rows as f32;
            let margin_x = (x1 - x0) * 0.5;
            let margin_y = (y1 - y0) * 0.5;
            let subset: Vec<_> = motions
                .iter()
                .filter(|(x, y, _, _, _, _)| {
                    *x >= x0 - margin_x
                        && *x <= x1 + margin_x
                        && *y >= y0 - margin_y
                        && *y <= y1 + margin_y
                })
                .copied()
                .collect();
            let model = if subset.len() >= 6 {
                fit_affine_robust(&subset)
            } else {
                let global = fallback;
                [
                    global[1], global[2], global[0], global[7], global[8], global[6],
                ]
            };
            // Fallback: quadratic reduced to affine around the tile center.
            let model = if subset.len() >= 6 {
                model
            } else {
                let cx = 0.5 * (x0 + x1);
                let cy = 0.5 * (y0 + y1);
                let (u, v) = global_motion(fallback, cx, cy);
                let du_dx = fallback[1] + 2.0 * fallback[3] * cx + fallback[4] * cy;
                let du_dy = fallback[2] + fallback[4] * cx + 2.0 * fallback[5] * cy;
                let dv_dx = fallback[7] + 2.0 * fallback[9] * cx + fallback[10] * cy;
                let dv_dy = fallback[8] + fallback[10] * cx + 2.0 * fallback[11] * cy;
                [
                    du_dx,
                    du_dy,
                    u - du_dx * cx - du_dy * cy,
                    dv_dx,
                    dv_dy,
                    v - dv_dx * cx - dv_dy * cy,
                ]
            };
            tiles.push(model);
        }
    }
    tiles
}

fn fit_affine_robust(motions: &[(f32, f32, f32, f32, usize, usize)]) -> [f32; 6] {
    let first = fit_affine(motions);
    let residuals: Vec<f32> = motions
        .iter()
        .map(|(x, y, u, v, _, _)| {
            let (pu, pv) = affine(&first, *x, *y);
            ((u - pu).powi(2) + (v - pv).powi(2)).sqrt()
        })
        .collect();
    let mut sorted = residuals.clone();
    sorted.sort_by(f32::total_cmp);
    let cutoff = sorted[(sorted.len() as f32 * 0.7) as usize];
    let kept: Vec<_> = motions
        .iter()
        .zip(&residuals)
        .filter(|(_, residual)| **residual <= cutoff)
        .map(|(motion, _)| *motion)
        .collect();
    if kept.len() >= 6 {
        fit_affine(&kept)
    } else {
        first
    }
}

fn fit_affine(motions: &[(f32, f32, f32, f32, usize, usize)]) -> [f32; 6] {
    let mut normal = [[0.0f64; 3]; 3];
    let mut rhs_u = [0.0f64; 3];
    let mut rhs_v = [0.0f64; 3];
    for (x, y, u, v, _, _) in motions {
        let row = [*x as f64, *y as f64, 1.0];
        for a in 0..3 {
            for b in 0..3 {
                normal[a][b] += row[a] * row[b];
            }
            rhs_u[a] += row[a] * *u as f64;
            rhs_v[a] += row[a] * *v as f64;
        }
    }
    let Some(inverse) = invert3(&normal) else {
        return [0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
    };
    let solve = |rhs: [f64; 3]| {
        [
            (inverse[0][0] * rhs[0] + inverse[0][1] * rhs[1] + inverse[0][2] * rhs[2]) as f32,
            (inverse[1][0] * rhs[0] + inverse[1][1] * rhs[1] + inverse[1][2] * rhs[2]) as f32,
            (inverse[2][0] * rhs[0] + inverse[2][1] * rhs[1] + inverse[2][2] * rhs[2]) as f32,
        ]
    };
    let u = solve(rhs_u);
    let v = solve(rhs_v);
    [u[0], u[1], u[2], v[0], v[1], v[2]]
}

fn affine(model: &[f32; 6], x: f32, y: f32) -> (f32, f32) {
    (
        model[0] * x + model[1] * y + model[2],
        model[3] * x + model[4] * y + model[5],
    )
}

fn invert3(matrix: &[[f64; 3]; 3]) -> Option<[[f64; 3]; 3]> {
    let determinant = matrix[0][0] * (matrix[1][1] * matrix[2][2] - matrix[1][2] * matrix[2][1])
        - matrix[0][1] * (matrix[1][0] * matrix[2][2] - matrix[1][2] * matrix[2][0])
        + matrix[0][2] * (matrix[1][0] * matrix[2][1] - matrix[1][1] * matrix[2][0]);
    if determinant.abs() < 1.0e-12 {
        return None;
    }
    Some([
        [
            (matrix[1][1] * matrix[2][2] - matrix[1][2] * matrix[2][1]) / determinant,
            (matrix[0][2] * matrix[2][1] - matrix[0][1] * matrix[2][2]) / determinant,
            (matrix[0][1] * matrix[1][2] - matrix[0][2] * matrix[1][1]) / determinant,
        ],
        [
            (matrix[1][2] * matrix[2][0] - matrix[1][0] * matrix[2][2]) / determinant,
            (matrix[0][0] * matrix[2][2] - matrix[0][2] * matrix[2][0]) / determinant,
            (matrix[0][2] * matrix[1][0] - matrix[0][0] * matrix[1][2]) / determinant,
        ],
        [
            (matrix[1][0] * matrix[2][1] - matrix[1][1] * matrix[2][0]) / determinant,
            (matrix[0][1] * matrix[2][0] - matrix[0][0] * matrix[2][1]) / determinant,
            (matrix[0][0] * matrix[1][1] - matrix[0][1] * matrix[1][0]) / determinant,
        ],
    ])
}

fn block_sad(
    previous: &[u8],
    next: &[u8],
    width: usize,
    x0: usize,
    y0: usize,
    dx: i32,
    dy: i32,
    block: usize,
) -> f32 {
    let mut total = 0.0f32;
    let mut count = 0.0f32;
    for y in (0..block).step_by(2) {
        for x in (0..block).step_by(2) {
            let a = previous[(y0 + y) * width + x0 + x] as f32;
            let b = next[((y0 as i32 + y as i32 + dy) as usize) * width
                + (x0 as i32 + x as i32 + dx) as usize] as f32;
            total += (a - b).abs();
            count += 1.0;
        }
    }
    total / count
}

fn basis(x: f32, y: f32) -> [f32; 6] {
    [1.0, x, y, x * x, x * y, y * y]
}

pub(crate) fn global_motion(model: &[f32; 12], x: f32, y: f32) -> (f32, f32) {
    let b = basis(x, y);
    let mut u = 0.0;
    let mut v = 0.0;
    for index in 0..6 {
        u += model[index] * b[index];
        v += model[6 + index] * b[index];
    }
    (u, v)
}

pub(crate) fn solve_global(motions: &[(f32, f32, f32, f32, usize, usize)]) -> [f32; 12] {
    let mut normal = [[0.0f64; 6]; 6];
    let mut rhs_u = [0.0f64; 6];
    let mut rhs_v = [0.0f64; 6];
    for (x, y, u, v, _, _) in motions {
        let row = basis(*x, *y);
        for a in 0..6 {
            for b in 0..6 {
                normal[a][b] += row[a] as f64 * row[b] as f64;
            }
            rhs_u[a] += row[a] as f64 * *u as f64;
            rhs_v[a] += row[a] as f64 * *v as f64;
        }
    }
    let Some(inverse) = invert6(&normal) else {
        let mut identity = [0.0; 12];
        identity[0] = 1.0;
        identity[6] = 1.0;
        return identity;
    };
    let solve = |rhs: [f64; 6]| {
        let mut output = [0.0f32; 6];
        for a in 0..6 {
            output[a] = (0..6).map(|b| inverse[a][b] * rhs[b]).sum::<f64>() as f32;
        }
        output
    };
    let u = solve(rhs_u);
    let v = solve(rhs_v);
    [
        u[0], u[1], u[2], u[3], u[4], u[5], v[0], v[1], v[2], v[3], v[4], v[5],
    ]
}

fn invert6(matrix: &[[f64; 6]; 6]) -> Option<[[f64; 6]; 6]> {
    let mut a = *matrix;
    let mut inverse = [[0.0f64; 6]; 6];
    for (index, row) in inverse.iter_mut().enumerate() {
        row[index] = 1.0;
    }
    for column in 0..6 {
        let pivot = (column..6).max_by(|&left, &right| {
            a[left][column]
                .abs()
                .partial_cmp(&a[right][column].abs())
                .unwrap()
        })?;
        if a[pivot][column].abs() < 1.0e-12 {
            return None;
        }
        if pivot != column {
            a.swap(pivot, column);
            inverse.swap(pivot, column);
        }
        let scale = a[column][column];
        for value in &mut a[column] {
            *value /= scale;
        }
        for value in &mut inverse[column] {
            *value /= scale;
        }
        for row in 0..6 {
            if row == column {
                continue;
            }
            let factor = a[row][column];
            for index in 0..6 {
                a[row][index] -= factor * a[column][index];
                inverse[row][index] -= factor * inverse[column][index];
            }
        }
    }
    Some(inverse)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patch_injection_moves_across_frames() {
        let mut first = image::GrayImage::from_pixel(480, 270, image::Luma([0]));
        let mut second = first.clone();
        apply_injection(
            &mut first,
            Injection::Patch {
                size: 64,
                speed_px: 12.0,
            },
            0,
        );
        apply_injection(
            &mut second,
            Injection::Patch {
                size: 64,
                speed_px: 12.0,
            },
            10,
        );
        assert!(first.get_pixel(40 + 32, 135)[0] > 0);
        // The patch has moved away from its first position.
        assert_eq!(second.get_pixel(40 + 32, 135)[0], 0);
        assert!(second.get_pixel(160 + 32, 135)[0] > 0);
    }

    #[test]
    fn frame_detection_finds_a_moving_patch() {
        let mut first = image::GrayImage::from_pixel(480, 270, image::Luma([40]));
        let mut second = first.clone();
        // Static texture so the global model has support.
        for y in (0..270).step_by(16) {
            for x in (0..480).step_by(16) {
                let value = if ((x / 16) + (y / 16)) % 2 == 0 {
                    90
                } else {
                    20
                };
                for dy in 0..16 {
                    for dx in 0..16 {
                        if x + dx < 480 && y + dy < 270 {
                            first.put_pixel(x + dx, y + dy, image::Luma([value]));
                            second.put_pixel(x + dx, y + dy, image::Luma([value]));
                        }
                    }
                }
            }
        }
        draw_patch(&mut first, 100, 100);
        draw_patch(&mut second, 112, 100);
        let (_, _, detections) = frame_detections(
            first.as_raw(),
            second.as_raw(),
            480,
            270,
            TrackOptions::default(),
            0,
        );
        assert!(
            detections.iter().any(|detection| {
                (detection.centroid[0] - 144.0).abs() < 24.0
                    && (detection.centroid[1] - 132.0).abs() < 24.0
            }),
            "{detections:?}"
        );
    }

    #[test]
    fn synthetic_sequence_tracks_a_mover() {
        let dir = std::env::temp_dir().join(format!("rheo-track-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut paths = Vec::new();
        for index in 0..40 {
            let mut frame = image::GrayImage::from_pixel(480, 270, image::Luma([40]));
            for y in (0..270).step_by(16) {
                for x in (0..480).step_by(16) {
                    let value = if ((x / 16) + (y / 16)) % 2 == 0 {
                        90
                    } else {
                        20
                    };
                    for dy in 0..16 {
                        for dx in 0..16 {
                            if x + dx < 480 && y + dy < 270 {
                                frame.put_pixel(x + dx, y + dy, image::Luma([value]));
                            }
                        }
                    }
                }
            }
            draw_patch(&mut frame, 40 + 6 * index, 100);
            let path = dir.join(format!("{index:03}.png"));
            frame.save(&path).unwrap();
            paths.push(path);
        }
        let report = track_frames(
            &paths,
            TrackOptions {
                fps: 10.0,
                ..Default::default()
            },
            Injection::None,
        )
        .unwrap();
        assert!(report.longest_track_samples >= 20, "{report:?}");
        assert!(report.max_motion_px > 100.0, "{report:?}");
        let _ = std::fs::remove_dir_all(dir);
    }

    fn draw_patch(frame: &mut image::GrayImage, x0: usize, y0: usize) {
        for y in 0..64 {
            for x in 0..64 {
                let cell = (x / 4 + y / 4) % 2;
                frame.put_pixel(
                    x0 as u32 + x as u32,
                    y0 as u32 + y as u32,
                    image::Luma([if cell == 0 { 250 } else { 5 }]),
                );
            }
        }
    }

    #[test]
    fn affine_fit_absorbs_a_global_pan() {
        let mut motions = Vec::new();
        for y in 0..10 {
            for x in 0..10 {
                motions.push((x as f32 * 20.0, y as f32 * 20.0, 5.0, -3.0, x, y));
            }
        }
        let model = solve_global(&motions);
        let predicted = global_motion(&model, 60.0, 80.0);
        assert!((predicted.0 - 5.0).abs() < 1.0e-3);
        assert!((predicted.1 + 3.0).abs() < 1.0e-3);
    }
}
