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
}

#[derive(Clone, Copy, Debug)]
struct Detection {
    frame: usize,
    centroid: [f32; 2],
    /// Camera motion at the detection, pixels per frame.
    background: [f32; 2],
}

#[derive(Clone, Debug)]
struct Track {
    last_frame: usize,
    last_centroid: [f32; 2],
    samples: Vec<TrackSample>,
    residuals: Vec<f32>,
    motion: [f32; 2],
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
    detections.sort_by_key(|detection| detection.frame);
    let mut tracks: Vec<Track> = Vec::new();
    for detection in detections {
        let nearest = tracks
            .iter()
            .enumerate()
            .filter(|(_, track)| detection.frame == track.last_frame + 1)
            .map(|(index, track)| {
                let dx = detection.centroid[0] - track.last_centroid[0];
                let dy = detection.centroid[1] - track.last_centroid[1];
                (index, (dx * dx + dy * dy).sqrt())
            })
            .filter(|(_, distance)| *distance < 40.0)
            .min_by(|left, right| left.1.total_cmp(&right.1));
        match nearest {
            Some((index, _)) => {
                let track = &mut tracks[index];
                track.last_frame = detection.frame;
                track.last_centroid = detection.centroid;
                let residual = [
                    detection.centroid[0] - track.last_centroid[0] - detection.background[0],
                    detection.centroid[1] - track.last_centroid[1] - detection.background[1],
                ];
                track.samples.push(TrackSample {
                    t: detection.frame as f32 / options.fps,
                    xyz: [
                        track.motion[0] * options.metres_per_pixel,
                        track.motion[1] * options.metres_per_pixel,
                        0.0,
                    ],
                });
                track.motion[0] += residual[0];
                track.motion[1] += residual[1];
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
    Ok(TrackReport {
        frames: frames.len(),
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
        tracks: summaries,
    })
}

fn apply_injection(frame: &mut image::GrayImage, injection: Injection, index: usize) {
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
            let x0 = (40.0 + speed_px * index as f32) as i32;
            let y0 = frame.height() as i32 / 2 - size as i32 / 2;
            for y in y0..y0 + size as i32 {
                for x in x0..x0 + size as i32 {
                    if x >= 0 && y >= 0 && x < frame.width() as i32 && y < frame.height() as i32 {
                        // A textured target: a uniform square is ambiguous to
                        // block matching and must not be used as a control.
                        let cell = ((x - x0) / 4 + (y - y0) / 4) % 2;
                        let value = if cell == 0 { 250 } else { 5 };
                        frame.put_pixel(x as u32, y as u32, image::Luma([value]));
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
    // Warp the previous frame by the global model and difference. This is
    // more sensitive to a compact mover than matching the mover's own block.
    let mut warped = vec![None; width * height];
    for y in 0..height {
        for x in 0..width {
            let (u, v) = global_motion(&model, x as f32, y as f32);
            let tx = x as i32 + u.round() as i32;
            let ty = y as i32 + v.round() as i32;
            if tx >= 0 && ty >= 0 && tx < width as i32 && ty < height as i32 {
                warped[(ty as usize) * width + tx as usize] = Some(previous[y * width + x]);
            }
        }
    }
    let mut mask = vec![false; width * height];
    for index in 0..width * height {
        if let Some(value) = warped[index] {
            if (value as i32 - next[index] as i32).abs() > 30 {
                mask[index] = true;
            }
        }
    }
    let min_area = (options.block * options.block).max(40);
    let mut visited = vec![false; width * height];
    let mut detections = Vec::new();
    for seed in 0..width * height {
        if !mask[seed] || visited[seed] {
            continue;
        }
        let mut queue = vec![seed];
        visited[seed] = true;
        let mut area = 0usize;
        let mut sum_x = 0.0;
        let mut sum_y = 0.0;
        while let Some(index) = queue.pop() {
            let x = index % width;
            let y = index / width;
            area += 1;
            sum_x += x as f32;
            sum_y += y as f32;
            let neighbours = [
                (x > 0).then(|| index - 1),
                (x + 1 < width).then(|| index + 1),
                (y > 0).then(|| index - width),
                (y + 1 < height).then(|| index + width),
            ];
            for neighbour in neighbours.into_iter().flatten() {
                if mask[neighbour] && !visited[neighbour] {
                    visited[neighbour] = true;
                    queue.push(neighbour);
                }
            }
        }
        if area >= min_area {
            let centroid = [sum_x / area as f32, sum_y / area as f32];
            let background = global_motion(&model, centroid[0], centroid[1]);
            detections.push(Detection {
                frame,
                centroid,
                background: [background.0, background.1],
            });
        }
    }
    (
        valid_fraction,
        residual_sum / motions.len() as f32,
        detections,
    )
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

fn global_motion(model: &[f32; 12], x: f32, y: f32) -> (f32, f32) {
    let b = basis(x, y);
    let mut u = 0.0;
    let mut v = 0.0;
    for index in 0..6 {
        u += model[index] * b[index];
        v += model[6 + index] * b[index];
    }
    (u, v)
}

fn solve_global(motions: &[(f32, f32, f32, f32, usize, usize)]) -> [f32; 12] {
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
