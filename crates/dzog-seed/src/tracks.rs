//! Direct observed pixel-feature tracks (P1).
//!
//! Tracks textured corners across observed views via normalized cross
//! correlation, predicts each track from its depth-lifted/triangulated
//! landmark and the observed camera basis, and emits multi-view landmarks with
//! observed pixel centers for the capture factor graph. No semantic or game
//! branch appears here; all output stays inferred over observed evidence.

use std::collections::BTreeMap;

use rheo_dzog::capture::{CaptureEvidence, CaptureObservation, CapturePoint, CaptureView};
use serde::{Deserialize, Serialize};
use rheo_dzog::provenance::Origin;

use crate::capture::capture_view;
use crate::evidence::{DepthView, ObservedView, alpha_observed_at, camera_ray_at};
use crate::calibrate::{bundle_depth_scale, calibrate_and_apply, scale_depth_views};
use crate::evidence::{parse_dnsv, parse_obsv};

/// Named prior: patch half-size for normalized cross-correlation matching.
pub const PIXEL_TRACK_PATCH_RADIUS: i32 = 2;
/// Named prior: local pixel search half-radius around the landmark prediction.
pub const PIXEL_TRACK_SEARCH_RADIUS: i32 = 5;
/// Named prior: minimum normalized cross-correlation for a matched patch.
pub const PIXEL_TRACK_MIN_NCC: f32 = 0.5;
/// Named priors for feature selection and track bookkeeping.
pub const PIXEL_TRACK_GRID_STRIDE: usize = 8;
pub const PIXEL_TRACK_MIN_GRADIENT: f32 = 2.0;
pub const PIXEL_TRACK_MIN_SPACING: i32 = 8;
pub const PIXEL_TRACK_MAX_TRACKS: usize = 768;
pub const PIXEL_TRACK_MAX_NEW_PER_VIEW: usize = 192;
pub const PIXEL_TRACK_MAX_MISSED_FRAMES: u32 = 1;
/// Named prior: epipolar-line search gate in pixels (0 disables the gate).
pub const PIXEL_TRACK_EPIPOLAR_TOL_PX: f32 = 4.0;
/// Named prior: minimum NCC margin between the best peak and the strongest
/// well-separated competing peak (0 disables the ambiguity gate).
pub const PIXEL_TRACK_AMBIGUITY_MARGIN: f32 = 0.0;
pub const PIXEL_TRACK_AMBIGUITY_SEPARATION_PX: i32 = 2;
/// Named prior: quadratic distance-from-prediction penalty on NCC search
/// score (0 = pure max-NCC).
pub const PIXEL_TRACK_DISTANCE_PENALTY: f32 = 1.7;
/// Named prior: forward-backward match consistency tolerance in pixels
/// (0 disables the backward check) and backward search radius.
pub const PIXEL_TRACK_BACKWARD_TOL_PX: f32 = 1.0;
pub const PIXEL_TRACK_BACKWARD_SEARCH_RADIUS: i32 = 3;
/// Named prior: minimum camera baseline (metres) before the epipolar gate is
/// applied (near-static frames fall back to full patch search).
pub const PIXEL_TRACK_MIN_EPIPOLAR_BASELINE_M: f32 = 0.02;
pub const PIXEL_TRACK_MIN_DEPTH: f32 = 0.05;
pub const PIXEL_TRACK_MAX_DEPTH: f32 = 40.0;
/// Named prior: minimum pixel variance for a usable texture patch.
pub const PIXEL_TRACK_MIN_VARIANCE: f32 = 1.0e-3;
/// Named prior: 3x3 triangulation matrix pivot tolerance.
pub const PIXEL_TRACK_TRIANGULATION_EPS: f64 = 1.0e-9;
/// Named prior: triangulation reprojection RMS (pixels) quality gate
/// (0 disables; 0.9 is the measured clean-track gate on real Q2).
pub const PIXEL_TRACK_MAX_REPROJECTION_RMS_PX: f32 = 0.9;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PixelTrackOptions {
    pub patch_radius: i32,
    pub search_radius: i32,
    pub min_ncc: f32,
    pub grid_stride: usize,
    pub min_gradient: f32,
    pub min_spacing: i32,
    pub max_tracks: usize,
    pub max_new_per_view: usize,
    pub max_missed_frames: u32,
    pub epipolar_tol_px: f32,
    pub ambiguity_margin: f32,
    pub distance_penalty: f32,
    pub backward_tol_px: f32,
    pub max_reprojection_rms_px: f32,
}

impl Default for PixelTrackOptions {
    fn default() -> Self {
        Self {
            patch_radius: PIXEL_TRACK_PATCH_RADIUS,
            search_radius: PIXEL_TRACK_SEARCH_RADIUS,
            min_ncc: PIXEL_TRACK_MIN_NCC,
            grid_stride: PIXEL_TRACK_GRID_STRIDE,
            min_gradient: PIXEL_TRACK_MIN_GRADIENT,
            min_spacing: PIXEL_TRACK_MIN_SPACING,
            max_tracks: PIXEL_TRACK_MAX_TRACKS,
            max_new_per_view: PIXEL_TRACK_MAX_NEW_PER_VIEW,
            max_missed_frames: PIXEL_TRACK_MAX_MISSED_FRAMES,
            epipolar_tol_px: PIXEL_TRACK_EPIPOLAR_TOL_PX,
            ambiguity_margin: PIXEL_TRACK_AMBIGUITY_MARGIN,
            distance_penalty: PIXEL_TRACK_DISTANCE_PENALTY,
            backward_tol_px: PIXEL_TRACK_BACKWARD_TOL_PX,
            max_reprojection_rms_px: PIXEL_TRACK_MAX_REPROJECTION_RMS_PX,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PixelTrackSummary {
    pub views: usize,
    pub tracks_started: usize,
    pub tracks_kept: usize,
    pub observations: usize,
    pub linked_tracks: usize,
    pub max_views_per_track: usize,
    pub mean_ncc: f32,
    pub min_ncc: f32,
    pub triangulated_tracks: usize,
    pub rejected_matches: usize,
    #[serde(default)]
    pub reprojection_rejected_tracks: usize,
    pub observations_per_view: Vec<usize>,
    pub provenance: Origin,
}

struct Frame {
    width: usize,
    height: usize,
    luma: Vec<f32>,
    observed: Vec<bool>,
    depth: Vec<f32>,
}

struct Track {
    observations: Vec<CaptureObservation>,
    landmark: [f32; 3],
    template: Vec<f32>,
    prev_x: i32,
    prev_y: i32,
    prev_view: usize,
    missed: u32,
    ncc_sum: f64,
    ncc_count: usize,
    triangulated: bool,
}

fn build_frame(view: &ObservedView, depth: Option<&DepthView>) -> Result<Frame, String> {
    let width = view.width as usize;
    let height = view.height as usize;
    if width == 0 || height == 0 {
        return Err("pixel tracks: empty view extent".into());
    }
    if view.rgb.len() != width * height || view.alpha.len() != width * height {
        return Err(format!("pixel tracks: view {} buffers do not match extent", view.name));
    }
    let mut luma = Vec::with_capacity(width * height);
    let mut observed = Vec::with_capacity(width * height);
    let mut depths = vec![0.0f32; width * height];
    let dw = depth.map(|d| d.width.max(1) as usize).unwrap_or(1);
    let dh = depth.map(|d| d.height.max(1) as usize).unwrap_or(1);
    for y in 0..height {
        for x in 0..width {
            let index = y * width + x;
            let p = view.rgb[index];
            luma.push(0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32);
            observed.push(view.alpha[index] >= 128);
            if let Some(depth) = depth {
                let sx = (x * dw / width).min(dw - 1);
                let sy = (y * dh / height).min(dh - 1);
                depths[index] = depth.at(sx, sy);
            }
        }
    }
    Ok(Frame {
        width,
        height,
        luma,
        observed,
        depth: depths,
    })
}

fn patch_bounds_ok(frame: &Frame, cx: i32, cy: i32, radius: i32) -> bool {
    cx - radius >= 0
        && cy - radius >= 0
        && cx + radius < frame.width as i32
        && cy + radius < frame.height as i32
}

fn normalized_patch(frame: &Frame, cx: i32, cy: i32, radius: i32) -> Option<Vec<f32>> {
    if radius < 1 || !patch_bounds_ok(frame, cx, cy, radius) {
        return None;
    }
    let side = (2 * radius + 1) as usize;
    let n = side * side;
    let mut values = Vec::with_capacity(n);
    let mut sum = 0.0f64;
    for dy in -radius..=radius {
        for dx in -radius..=radius {
            let x = (cx + dx) as usize;
            let y = (cy + dy) as usize;
            let index = y * frame.width + x;
            if !frame.observed[index] {
                return None;
            }
            let value = frame.luma[index] as f64;
            values.push(value);
            sum += value;
        }
    }
    let mean = sum / n as f64;
    let var = values
        .iter()
        .map(|v| {
            let d = *v - mean;
            d * d
        })
        .sum::<f64>()
        / n as f64;
    if var <= PIXEL_TRACK_MIN_VARIANCE as f64 {
        return None;
    }
    let inv_std = 1.0 / var.sqrt();
    Some(
        values
            .into_iter()
            .map(|v| ((v - mean) * inv_std) as f32)
            .collect(),
    )
}

fn ncc_with_template(
    frame: &Frame,
    cx: i32,
    cy: i32,
    radius: i32,
    template: &[f32],
) -> Option<f32> {
    if radius < 1 || !patch_bounds_ok(frame, cx, cy, radius) {
        return None;
    }
    let side = (2 * radius + 1) as usize;
    let n = side * side;
    if template.len() != n {
        return None;
    }
    let mut values = [0.0f32; 289];
    if n > values.len() {
        return None;
    }
    let mut sum = 0.0f64;
    let mut index = 0usize;
    for dy in -radius..=radius {
        for dx in -radius..=radius {
            let x = (cx + dx) as usize;
            let y = (cy + dy) as usize;
            let at = y * frame.width + x;
            if !frame.observed[at] {
                return None;
            }
            let value = frame.luma[at];
            values[index] = value;
            sum += value as f64;
            index += 1;
        }
    }
    let mean = sum / n as f64;
    let mut var = 0.0f64;
    for value in values.iter().take(n) {
        let d = *value as f64 - mean;
        var += d * d;
    }
    var /= n as f64;
    if var <= PIXEL_TRACK_MIN_VARIANCE as f64 {
        return None;
    }
    let inv_std = 1.0 / var.sqrt();
    let mut dot = 0.0f64;
    for (i, t) in template.iter().enumerate() {
        dot += *t as f64 * ((values[i] as f64 - mean) * inv_std);
    }
    Some((dot / n as f64) as f32)
}

fn solve3(mut a: [[f64; 3]; 3], mut b: [f64; 3]) -> Option<[f64; 3]> {
    for col in 0..3 {
        let mut pivot = col;
        for row in (col + 1)..3 {
            if a[row][col].abs() > a[pivot][col].abs() {
                pivot = row;
            }
        }
        if a[pivot][col].abs() < PIXEL_TRACK_TRIANGULATION_EPS {
            return None;
        }
        a.swap(col, pivot);
        b.swap(col, pivot);
        let diag = a[col][col];
        for j in col..3 {
            a[col][j] /= diag;
        }
        b[col] /= diag;
        for row in 0..3 {
            if row == col {
                continue;
            }
            let factor = a[row][col];
            for j in col..3 {
                a[row][j] -= factor * a[col][j];
            }
            b[row] -= factor * b[col];
        }
    }
    Some([b[0], b[1], b[2]])
}

fn triangulate(
    observations: &[CaptureObservation],
    views: &[CaptureView],
) -> Option<[f32; 3]> {
    if observations.len() < 2 {
        return None;
    }
    let mut a = [[0.0f64; 3]; 3];
    let mut b = [0.0f64; 3];
    for obs in observations {
        let view = views.get(obs.view)?;
        let ray = view.pixel_ray(obs.uv)?;
        let d = [ray[0] as f64, ray[1] as f64, ray[2] as f64];
        let c = [
            view.center[0] as f64,
            view.center[1] as f64,
            view.center[2] as f64,
        ];
        for i in 0..3 {
            for j in 0..3 {
                let proj = if i == j { 1.0 } else { 0.0 } - d[i] * d[j];
                a[i][j] += proj;
                b[i] += proj * c[j];
            }
        }
    }
    let solved = solve3(a, b)?;
    let point = [solved[0] as f32, solved[1] as f32, solved[2] as f32];
    if !point.iter().all(|v| v.is_finite()) {
        return None;
    }
    // Reject solutions behind any observing camera.
    for obs in observations {
        let view = views.get(obs.view)?;
        let delta = [
            point[0] - view.center[0],
            point[1] - view.center[1],
            point[2] - view.center[2],
        ];
        let depth = delta[0] * view.forward[0]
            + delta[1] * view.forward[1]
            + delta[2] * view.forward[2];
        if depth <= 1.0e-3 {
            return None;
        }
    }
    Some(point)
}

fn select_features(frame: &Frame, options: &PixelTrackOptions) -> Vec<(f32, i32, i32)> {
    if options.grid_stride == 0 || frame.width < 3 || frame.height < 3 {
        return Vec::new();
    }
    let mut candidates = Vec::new();
    let stride = options.grid_stride;
    let mut y = stride as i32;
    while (y as usize) + 1 < frame.height {
        let mut x = stride as i32;
        while (x as usize) + 1 < frame.width {
            let xi = x as usize;
            let yi = y as usize;
            let index = yi * frame.width + xi;
            if frame.observed[index] {
                let depth = frame.depth[index];
                if depth.is_finite()
                    && depth >= PIXEL_TRACK_MIN_DEPTH
                    && depth <= PIXEL_TRACK_MAX_DEPTH
                {
                    let gx = frame.luma[index + 1] - frame.luma[index - 1];
                    let gy = frame.luma[index + frame.width] - frame.luma[index - frame.width];
                    let score = gx.abs() + gy.abs();
                    if score >= options.min_gradient {
                        candidates.push((score, x, y));
                    }
                }
            }
            x += stride as i32;
        }
        y += stride as i32;
    }
    candidates.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(&b.1)).then_with(|| a.2.cmp(&b.2)));
    candidates
}

fn epipolar_line_distance_px(
    prev: &CaptureView,
    prev_uv: [f32; 2],
    current: &CaptureView,
    current_uv: [f32; 2],
) -> Option<f32> {
    let ray0 = prev.pixel_ray(prev_uv)?;
    let b = [
        current.center[0] as f64 - prev.center[0] as f64,
        current.center[1] as f64 - prev.center[1] as f64,
        current.center[2] as f64 - prev.center[2] as f64,
    ];
    let baseline = (b[0] * b[0] + b[1] * b[1] + b[2] * b[2]).sqrt();
    if baseline < PIXEL_TRACK_MIN_EPIPOLAR_BASELINE_M as f64 {
        return None;
    }
    let d0 = [ray0[0] as f64, ray0[1] as f64, ray0[2] as f64];
    let n = [
        d0[1] * b[2] - d0[2] * b[1],
        d0[2] * b[0] - d0[0] * b[2],
        d0[0] * b[1] - d0[1] * b[0],
    ];
    let right = [
        current.right[0] as f64,
        current.right[1] as f64,
        current.right[2] as f64,
    ];
    let up = [
        current.up[0] as f64,
        current.up[1] as f64,
        current.up[2] as f64,
    ];
    let forward = [
        current.forward[0] as f64,
        current.forward[1] as f64,
        current.forward[2] as f64,
    ];
    let dot = |a: [f64; 3], v: [f64; 3]| a[0] * v[0] + a[1] * v[1] + a[2] * v[2];
    let tan_half = (0.5 * current.fov_y as f64).tan();
    let aspect = current.width as f64 / current.height.max(1) as f64;
    let width = current.width.max(1) as f64;
    let height = current.height.max(1) as f64;
    let sx_coeff = 2.0 * tan_half * aspect / width;
    let sy_coeff = -2.0 * tan_half / height;
    let right_n = dot(right, n);
    let up_n = dot(up, n);
    let forward_n = dot(forward, n);
    let l_x = sx_coeff * right_n;
    let l_y = sy_coeff * up_n;
    let denom = (l_x * l_x + l_y * l_y).sqrt();
    if denom <= 1.0e-12 {
        return None;
    }
    let px = current_uv[0] as f64;
    let py = current_uv[1] as f64;
    let sx = (2.0 * px / width - 1.0) * tan_half * aspect;
    let sy = (1.0 - 2.0 * py / height) * tan_half;
    let value = forward_n + sx * right_n + sy * up_n;
    Some((value.abs() / denom) as f32)
}

fn lift_point(
    view: &ObservedView,
    frame: &Frame,
    x: i32,
    y: i32,
) -> Option<[f32; 3]> {
    let depth = frame.depth.get(y as usize * frame.width + x as usize)?;
    if !depth.is_finite()
        || *depth < PIXEL_TRACK_MIN_DEPTH
        || *depth > PIXEL_TRACK_MAX_DEPTH
    {
        return None;
    }
    let ray = camera_ray_at(view, x as f32 + 0.5, y as f32 + 0.5);
    Some([
        view.position[0] + ray[0] * depth,
        view.position[1] + ray[1] * depth,
        view.position[2] + ray[2] * depth,
    ])
}

fn track_reprojection_rms(
    observations: &[CaptureObservation],
    landmark: [f32; 3],
    views: &[CaptureView],
) -> f32 {
    if observations.is_empty() {
        return f32::INFINITY;
    }
    let mut sum_sq = 0.0f64;
    for obs in observations {
        let Some(view) = views.get(obs.view) else {
            return f32::INFINITY;
        };
        let Some(pred) = view.project_perspective(landmark) else {
            return f32::INFINITY;
        };
        let dx = (pred[0] - obs.uv[0]) as f64;
        let dy = (pred[1] - obs.uv[1]) as f64;
        sum_sq += dx * dx + dy * dy;
    }
    (sum_sq / observations.len() as f64).sqrt() as f32
}

/// Track observed pixel features across views and return multi-view landmarks.
pub fn track_pixel_features(
    views: &[ObservedView],
    depths: &BTreeMap<String, DepthView>,
    options: &PixelTrackOptions,
) -> Result<(CaptureEvidence, PixelTrackSummary), String> {
    if options.patch_radius < 1 || options.search_radius < 0 {
        return Err("pixel tracks: patch/search radii are invalid".into());
    }
    if !options.min_ncc.is_finite() || options.min_ncc <= 0.0 {
        return Err("pixel tracks: min_ncc must be finite and positive".into());
    }
    if options.grid_stride == 0 || options.max_tracks == 0 || options.max_new_per_view == 0 {
        return Err("pixel tracks: stride/track caps must be non-zero".into());
    }
    if !options.max_reprojection_rms_px.is_finite() || options.max_reprojection_rms_px < 0.0 {
        return Err("pixel tracks: max_reprojection_rms_px must be finite and non-negative".into());
    }
    let capture_views: Vec<CaptureView> = views.iter().map(capture_view).collect();
    let mut tracks: Vec<Track> = Vec::new();
    let mut finished_tracks: Vec<Track> = Vec::new();
    let mut tracks_started = 0usize;
    let mut rejected_matches = 0usize;
    let mut reprojection_rejected_tracks = 0usize;
    let mut ncc_sum = 0.0f64;
    let mut ncc_count = 0usize;
    let mut min_ncc_seen = f32::INFINITY;
    let mut previous_frame: Option<Frame> = None;
    for (view_index, view) in views.iter().enumerate() {
        let depth_view = depths.get(&view.name);
        let frame = build_frame(view, depth_view)?;
        if view_index > 0 {
            let capture = &capture_views[view_index];
            for track in tracks.iter_mut() {
                let template = track.template.clone();
                let Some(predicted) = capture.project_perspective(track.landmark) else {
                    track.missed += 1;
                    continue;
                };
                let center_x = predicted[0].round() as i32;
                let center_y = predicted[1].round() as i32;
                let mut best: Option<(f32, i32, i32)> = None;
                let mut best_score = f32::NEG_INFINITY;
                let search = options.search_radius;
                let search_area = (search * search).max(1) as f32;
                let prev_capture = &capture_views[track.prev_view];
                let prev_uv = [
                    track.prev_x as f32 + 0.5,
                    track.prev_y as f32 + 0.5,
                ];
                for dy in -search..=search {
                    for dx in -search..=search {
                        let cx = center_x + dx;
                        let cy = center_y + dy;
                        if !patch_bounds_ok(&frame, cx, cy, options.patch_radius) {
                            continue;
                        }
                        if options.epipolar_tol_px > 0.0 && track.prev_view != view_index {
                            let cur_uv = [cx as f32 + 0.5, cy as f32 + 0.5];
                            if let Some(distance) = epipolar_line_distance_px(
                                prev_capture,
                                prev_uv,
                                capture,
                                cur_uv,
                            ) {
                                if distance > options.epipolar_tol_px {
                                    continue;
                                }
                            }
                        }
                        let Some(ncc) = ncc_with_template(
                            &frame,
                            cx,
                            cy,
                            options.patch_radius,
                            &template,
                        ) else {
                            continue;
                        };
                        if ncc >= options.min_ncc {
                            let distance_sq = (dx * dx + dy * dy) as f32;
                            let score =
                                ncc - options.distance_penalty * (distance_sq / search_area);
                            if score > best_score {
                                best_score = score;
                                best = Some((ncc, cx, cy));
                            }
                        }
                    }
                }
                let Some((best_ncc, best_x, best_y)) = best else {
                    track.missed += 1;
                    rejected_matches += 1;
                    continue;
                };
                if options.ambiguity_margin > 0.0 {
                    let separation = PIXEL_TRACK_AMBIGUITY_SEPARATION_PX;
                    let mut second_best = 0.0f32;
                    for dy in -search..=search {
                        for dx in -search..=search {
                            let cx = center_x + dx;
                            let cy = center_y + dy;
                            if (cx - best_x).abs() <= separation
                                && (cy - best_y).abs() <= separation
                            {
                                continue;
                            }
                            if !patch_bounds_ok(&frame, cx, cy, options.patch_radius) {
                                continue;
                            }
                            if let Some(ncc) = ncc_with_template(
                                &frame,
                                cx,
                                cy,
                                options.patch_radius,
                                &template,
                            ) {
                                second_best = second_best.max(ncc);
                            }
                        }
                    }
                    if best_ncc - second_best < options.ambiguity_margin {
                        track.missed += 1;
                        rejected_matches += 1;
                        continue;
                    }
                }
                if options.backward_tol_px > 0.0 && track.prev_view + 1 == view_index {
                    if let Some(prev_frame) = previous_frame.as_ref() {
                        if let Some(current_template) =
                            normalized_patch(&frame, best_x, best_y, options.patch_radius)
                        {
                            let radius = PIXEL_TRACK_BACKWARD_SEARCH_RADIUS;
                            let mut back_best: Option<(f32, i32, i32)> = None;
                            for by in -radius..=radius {
                                for bx in -radius..=radius {
                                    let x = track.prev_x + bx;
                                    let y = track.prev_y + by;
                                    if !patch_bounds_ok(prev_frame, x, y, options.patch_radius) {
                                        continue;
                                    }
                                    if let Some(ncc) = ncc_with_template(
                                        prev_frame,
                                        x,
                                        y,
                                        options.patch_radius,
                                        &current_template,
                                    ) {
                                        if ncc >= options.min_ncc
                                            && back_best
                                                .is_none_or(|(best_ncc, _, _)| ncc > best_ncc)
                                        {
                                            back_best = Some((ncc, x, y));
                                        }
                                    }
                                }
                            }
                            let Some((_, back_x, back_y)) = back_best else {
                                track.missed += 1;
                                rejected_matches += 1;
                                continue;
                            };
                            let dx = (back_x - track.prev_x) as f32;
                            let dy = (back_y - track.prev_y) as f32;
                            if (dx * dx + dy * dy).sqrt() > options.backward_tol_px {
                                track.missed += 1;
                                rejected_matches += 1;
                                continue;
                            }
                        }
                    }
                }
                // Parabolic subpixel peak around the integer NCC maximum.
                let ncc_at = |x: i32, y: i32| -> f32 {
                    ncc_with_template(&frame, x, y, options.patch_radius, &template)
                        .unwrap_or(best_ncc)
                };
                let left = ncc_at(best_x - 1, best_y);
                let right = ncc_at(best_x + 1, best_y);
                let up_ncc = ncc_at(best_x, best_y - 1);
                let down_ncc = ncc_at(best_x, best_y + 1);
                let subpixel = |l: f32, c: f32, r: f32| -> f32 {
                    let denom = l - 2.0 * c + r;
                    if denom.abs() < 1.0e-6 {
                        0.0
                    } else {
                        (0.5 * (l - r) / denom).clamp(-0.5, 0.5)
                    }
                };
                let sub_x = subpixel(left, best_ncc, right);
                let sub_y = subpixel(up_ncc, best_ncc, down_ncc);
                track.observations.push(CaptureObservation {
                    view: view_index,
                    uv: [best_x as f32 + 0.5 + sub_x, best_y as f32 + 0.5 + sub_y],
                });
                if let Some(patch) = normalized_patch(&frame, best_x, best_y, options.patch_radius)
                {
                    track.template = patch;
                }
                track.prev_x = best_x;
                track.prev_y = best_y;
                track.prev_view = view_index;
                track.missed = 0;
                track.ncc_sum += best_ncc as f64;
                track.ncc_count += 1;
                ncc_sum += best_ncc as f64;
                ncc_count += 1;
                min_ncc_seen = min_ncc_seen.min(best_ncc);
                if let Some(point) = triangulate(&track.observations, &capture_views) {
                    track.landmark = point;
                    track.triangulated = true;
                }
            }
            let mut active = Vec::with_capacity(tracks.len());
            for track in tracks.drain(..) {
                if track.missed <= options.max_missed_frames {
                    active.push(track);
                } else if track.observations.len() >= 2 {
                    finished_tracks.push(track);
                }
            }
            tracks = active;
        }
        if let Some(depth_view) = depth_view {
            let _ = depth_view;
            let candidates = select_features(&frame, options);
            let mut added = 0usize;
            for (_, x, y) in candidates {
                if tracks.len() >= options.max_tracks || added >= options.max_new_per_view {
                    break;
                }
                if tracks.iter().any(|track| {
                    (track.prev_x - x).abs() < options.min_spacing
                        && (track.prev_y - y).abs() < options.min_spacing
                }) {
                    continue;
                }
                if !alpha_observed_at(view, x as f32 + 0.5, y as f32 + 0.5) {
                    continue;
                }
                let Some(landmark) = lift_point(view, &frame, x, y) else {
                    continue;
                };
                let Some(template) = normalized_patch(&frame, x, y, options.patch_radius)
                else {
                    continue;
                };
                tracks.push(Track {
                    observations: vec![CaptureObservation {
                        view: view_index,
                        uv: [x as f32 + 0.5, y as f32 + 0.5],
                    }],
                    landmark,
                    template,
                    prev_x: x,
                    prev_y: y,
                    prev_view: view_index,
                    missed: 0,
                    ncc_sum: 0.0,
                    ncc_count: 0,
                    triangulated: false,
                });
                tracks_started += 1;
                added += 1;
            }
        }
        previous_frame = Some(frame);
    }
    let mut points = Vec::new();
    let mut triangulated_tracks = 0usize;
    let mut max_views = 0usize;
    let mut observations = 0usize;
    let mut observations_per_view = vec![0usize; views.len()];
    for track in finished_tracks.into_iter().chain(tracks.into_iter()) {
        if track.observations.len() < 2 {
            continue;
        }
        if options.max_reprojection_rms_px > 0.0 {
            let reproj_rms = track_reprojection_rms(
                &track.observations,
                track.landmark,
                &capture_views,
            );
            if reproj_rms > options.max_reprojection_rms_px {
                reprojection_rejected_tracks += 1;
                continue;
            }
        }
        if track.triangulated {
            triangulated_tracks += 1;
        }
        max_views = max_views.max(track.observations.len());
        observations += track.observations.len();
        for obs in &track.observations {
            if obs.view < observations_per_view.len() {
                observations_per_view[obs.view] += 1;
            }
        }
        points.push(CapturePoint {
            xyz: track.landmark,
            normal: None,
            observations: track.observations,
        });
    }
    let tracks_kept = points.len();
    let summary = PixelTrackSummary {
        views: views.len(),
        tracks_started,
        tracks_kept,
        observations,
        linked_tracks: tracks_kept,
        max_views_per_track: max_views,
        mean_ncc: if ncc_count > 0 {
            (ncc_sum / ncc_count as f64) as f32
        } else {
            0.0
        },
        min_ncc: if ncc_count > 0 { min_ncc_seen } else { 0.0 },
        triangulated_tracks,
        rejected_matches,
        reprojection_rejected_tracks,
        observations_per_view,
        provenance: Origin::Inferred,
    };
    Ok((
        CaptureEvidence {
            views: capture_views,
            points,
        },
        summary,
    ))
}

/// Track pixel features from bundle sections (same calibration path as
/// capture assessment).
pub fn track_bundle(
    bundle: &[u8],
    capture: &crate::capture::CaptureAssessOptions,
    options: &PixelTrackOptions,
) -> Result<(CaptureEvidence, PixelTrackSummary), String> {
    let appearance = rheo_bundle::read_section(bundle, "evidence/appearance")
        .map_err(|error| format!("pixel tracks: no evidence/appearance section: {error}"))?;
    let dense = rheo_bundle::read_section(bundle, "evidence/dense")
        .map_err(|error| format!("pixel tracks: no evidence/dense section: {error}"))?;
    let views = parse_obsv(&appearance)?;
    let mut depths = parse_dnsv(&dense)?;
    if let Some(scale) = bundle_depth_scale(bundle) {
        scale_depth_views(&mut depths, scale);
    }
    if capture.calibrate {
        calibrate_and_apply(&views, &mut depths);
    }
    track_pixel_features(&views, &depths, options)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::evidence::camera_basis;

    fn render_plane_view(
        name: &str,
        center: [f32; 3],
        width: u32,
        height: u32,
    ) -> (ObservedView, DepthView) {
        let mut view = ObservedView {
            name: name.into(),
            position: center,
            yaw: 0.0,
            pitch: 0.0,
            fov_deg: 60.0,
            roll: 0.0,
            width,
            height,
            rgb: vec![[0; 3]; (width * height) as usize],
            alpha: vec![255; (width * height) as usize],
        };
        let mut depth = DepthView {
            width,
            height,
            depth: vec![0.0; (width * height) as usize],
        };
        let (forward, right, up) = camera_basis(&view);
        let tan_half = (0.5 * view.fov_deg.to_radians()).tan();
        let aspect = width as f32 / height as f32;
        for y in 0..height {
            for x in 0..width {
                let sx = (2.0 * (x as f32 + 0.5) / width as f32 - 1.0) * tan_half * aspect;
                let sy = (1.0 - 2.0 * (y as f32 + 0.5) / height as f32) * tan_half;
                let raw = [
                    forward[0] + sx * right[0] + sy * up[0],
                    forward[1] + sx * right[1] + sy * up[1],
                    forward[2] + sx * right[2] + sy * up[2],
                ];
                let len = (raw[0] * raw[0] + raw[1] * raw[1] + raw[2] * raw[2]).sqrt();
                let ray = [raw[0] / len, raw[1] / len, raw[2] / len];
                let t = (4.0 - center[2]) / ray[2];
                let wx = center[0] + ray[0] * t;
                let wy = center[1] + ray[1] * t;
                let hash = |ix: i32, iy: i32| -> f32 {
                    let mut h = (ix as u32).wrapping_mul(374_761_393)
                        ^ (iy as u32).wrapping_mul(668_265_263);
                    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
                    ((h >> 8) & 0xffff) as f32 / 65535.0
                };
                let noise = |x: f32, y: f32| -> f32 {
                    let ix = x.floor() as i32;
                    let iy = y.floor() as i32;
                    let fx = x - ix as f32;
                    let fy = y - iy as f32;
                    let sx = fx * fx * (3.0 - 2.0 * fx);
                    let sy = fy * fy * (3.0 - 2.0 * fy);
                    let a = hash(ix, iy) * (1.0 - sx) + hash(ix + 1, iy) * sx;
                    let b = hash(ix, iy + 1) * (1.0 - sx) + hash(ix + 1, iy + 1) * sx;
                    a * (1.0 - sy) + b * sy
                };
                let tex = (noise(wx * 5.0, wy * 5.0) * 0.7
                    + noise(wx * 11.0 + 7.0, wy * 11.0 + 3.0) * 0.3)
                    .clamp(0.0, 1.0);
                let tex2 = noise(wx * 7.0 + 17.0, wy * 7.0 + 11.0).clamp(0.0, 1.0);
                let index = (y * width + x) as usize;
                let r = (tex * 255.0) as u8;
                let g = (tex2 * 255.0) as u8;
                let b = (((tex + tex2) * 0.5) * 255.0) as u8;
                view.rgb[index] = [r, g, b];
                depth.depth[index] = t;
            }
        }
        view.alpha.fill(255);
        (view, depth)
    }

    #[test]
    fn pixel_tracks_keep_finished_tracks_and_apply_reprojection_gate() {
        let (v0, d0) = render_plane_view("v0", [0.0, 0.0, 0.0], 64, 48);
        let (v1, d1) = render_plane_view("v1", [0.4, 0.0, 0.0], 64, 48);
        let (mut v2, d2) = render_plane_view("v2", [0.8, 0.0, 0.0], 64, 48);
        v2.alpha.fill(0);
        let mut depths = BTreeMap::new();
        depths.insert(v0.name.clone(), d0);
        depths.insert(v1.name.clone(), d1);
        depths.insert(v2.name.clone(), d2);
        let options = PixelTrackOptions {
            grid_stride: 4,
            min_spacing: 4,
            search_radius: 6,
            min_ncc: 0.7,
            max_tracks: 128,
            max_new_per_view: 32,
            max_reprojection_rms_px: 0.9,
            ..Default::default()
        };
        let (evidence, summary) =
            track_pixel_features(&[v0.clone(), v1.clone(), v2.clone()], &depths, &options)
                .unwrap();
        assert!(summary.tracks_kept >= 5, "finished tracks kept {}", summary.tracks_kept);
        assert_eq!(summary.observations_per_view[2], 0);
        assert!(summary.max_views_per_track <= 2);
        assert!(summary.reprojection_rejected_tracks <= summary.tracks_started);
        for point in &evidence.points {
            let rms = track_reprojection_rms(
                &point.observations,
                point.xyz,
                &evidence.views,
            );
            assert!(rms <= 0.9, "filtered track reprojection rms {rms}");
        }
        assert!(track_pixel_features(
            &[v0],
            &depths,
            &PixelTrackOptions {
                max_reprojection_rms_px: -1.0,
                ..options
            }
        )
        .is_err());
    }

    #[test]
    fn pixel_tracks_match_textured_views_and_triangulate() {
        let (v0, d0) = render_plane_view("v0", [0.0, 0.0, 0.0], 64, 48);
        let (v1, d1) = render_plane_view("v1", [0.4, 0.0, 0.0], 64, 48);
        let mut depths = BTreeMap::new();
        depths.insert(v0.name.clone(), d0);
        depths.insert(v1.name.clone(), d1);
        let options = PixelTrackOptions {
            grid_stride: 4,
            min_spacing: 4,
            search_radius: 6,
            min_ncc: 0.7,
            max_tracks: 128,
            max_new_per_view: 32,
            ..Default::default()
        };
        let (evidence, summary) =
            track_pixel_features(&[v0, v1], &depths, &options).unwrap();
        assert_eq!(summary.views, 2);
        assert!(summary.tracks_kept >= 5, "linked tracks {}", summary.tracks_kept);
        assert_eq!(summary.linked_tracks, summary.tracks_kept);
        assert!(summary.observations >= summary.tracks_kept * 2);
        assert_eq!(summary.max_views_per_track, 2);
        assert!(summary.mean_ncc > 0.8, "mean ncc {}", summary.mean_ncc);
        assert!(summary.min_ncc >= options.min_ncc);
        assert!(summary.triangulated_tracks >= 5);
        assert!(evidence.views.len() == 2);
        assert!(evidence
            .points
            .iter()
            .all(|point| point.observations.len() >= 2));
        // Triangulated landmarks should lie near the rendered z=4 plane.
        let mean_z = evidence
            .points
            .iter()
            .map(|point| point.xyz[2])
            .sum::<f32>()
            / evidence.points.len() as f32;
        assert!((mean_z - 4.0).abs() < 0.25, "mean z {mean_z}");
    }
}
