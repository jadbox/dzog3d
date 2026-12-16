//! Bundle adapter for the deterministic observer record.
//!
//! Reads OBSV/DNSV evidence like the enfolder, converts the observed alpha
//! channel into observer/HUD mask summaries, computes a coarse optical-motion
//! and attention summary from the observed frames, and stamps the unified
//! capture model and PGA camera motors into `rheo_dzog::observer`.

use std::collections::BTreeMap;

use rheo_dzog::implicate::{
    SeedAppearanceBand, SeedFeature, SeedMaterial, SeedMotor, SeedPlane,
};
use rheo_dzog::provenance::{Origin, ProvenanceRecord};
use rheo_dzog::observer::{
    AttachmentPage, AttachmentRelation, AttachmentSupport, HELD_ATTACHMENT_ID,
    LAYER_HELD, LAYER_ORIGIN_INFERRED, LAYER_ORIGIN_OBSERVED, LAYER_ORIGIN_UNKNOWN,
    LAYER_UNKNOWN, LAYER_VIEWPORT, LAYER_WORLD_STATIC,
    ObserverAttachment, ObserverFrameInput, ObserverLayerFrame, ObserverMaskSummary,
    ObservedPageRef, ObserverMotionSummary, ObserverRecord, VIEWPORT_ATTACHMENT_ID,
    build_observer_record, class_occlusion_order,
};

use crate::calibrate::{bundle_depth_scale, calibrate_and_apply, scale_depth_views};
use crate::capture::{
    CaptureAssessOptions, assess_views, capture_view,
};
use crate::evidence::{
    DepthView, ObservedView, camera_basis, camera_ray_at, parse_dnsv, parse_obsv,
};

/// Named prior: screen-fixed HUD cells with temporal luma standard deviation
/// at or below this (0..255 luma) are viewport candidates.
pub const SCREEN_STABILITY_LUMA_STD: f32 = 8.0;
/// Named prior: masked depth below this fraction of the observed scene median
/// depth is a near-depth held-item candidate.
pub const HELD_NEAR_DEPTH_RATIO: f32 = 0.55;
/// Named prior: uniform floor score for ambiguous masked cells in the layered
/// posterior; below competing cues they resolve to `unknown`.
pub const LAYER_UNKNOWN_PRIOR: f32 = 0.25;
/// Named prior: attachment material roughness when no roughness measure exists.
pub const ATTACHMENT_ROUGHNESS_PRIOR: f32 = 0.5;
/// Named prior: flow magnitude (downsampled grid cells/frame) at which the
/// screen-fixed motion hypothesis loses half its score.
pub const FLOW_SIGMA_CELLS: f32 = 1.0;
/// Named priors for screen-space shape (edge) and text/stroke cues.
pub const SHAPE_EDGE_PRIOR: f32 = 80.0;
pub const TEXT_STROKE_PRIOR: f32 = 120.0;
/// Named priors for temporal linking of the two-model world-flow bank:
/// maximum coefficient distance for association, exponential blend weight
/// toward the new observation, and frames a track coasts when occluded.
pub const FLOW_TRACK_LINK_PRIOR: f32 = 0.30;
pub const FLOW_TRACK_BLEND_PRIOR: f32 = 0.35;
pub const FLOW_TRACK_MAX_MISSED_PRIOR: u32 = 2;
/// Named priors for MLESAC/T-Linkage world-flow model selection.
pub const FLOW_MLESAC_SIGMA_CELLS: f32 = 1.0;
pub const FLOW_MLESAC_INLIER_MIX: f32 = 0.75;
pub const FLOW_TLINKAGE_TAU: f32 = 0.35;
pub const FLOW_MODEL_MIN_INLIERS: usize = 4;
pub const FLOW_MODEL_MAX: usize = 3;
pub const FLOW_MODEL_CANDIDATES: usize = 64;

/// Options for observer extraction.
#[derive(Clone, Debug)]
pub struct ObserverOptions {
    pub capture: CaptureAssessOptions,
    /// Capture cadence used to stamp the observer time base. Defaults to the
    /// `dzog-gen` extraction cadence (6 fps) when the bundle carries no rate.
    pub fps: f32,
}

impl Default for ObserverOptions {
    fn default() -> Self {
        Self {
            capture: CaptureAssessOptions::default(),
            fps: 6.0,
        }
    }
}

/// Observe a bundle's appearance + dense evidence.
pub fn observe_bundle(bundle: &[u8], options: &ObserverOptions) -> Result<ObserverRecord, String> {
    if !options.fps.is_finite() || options.fps <= 0.0 {
        return Err("observer: fps must be finite and positive".into());
    }
    let appearance = rheo_bundle::read_section(bundle, "evidence/appearance")
        .map_err(|error| format!("observer: no evidence/appearance section: {error}"))?;
    let dense = rheo_bundle::read_section(bundle, "evidence/dense")
        .map_err(|error| format!("observer: no evidence/dense section: {error}"))?;
    let views = parse_obsv(&appearance)?;
    let mut depths = parse_dnsv(&dense)?;
    if let Some(scale) = bundle_depth_scale(bundle) {
        scale_depth_views(&mut depths, scale);
    }
    if options.capture.calibrate {
        calibrate_and_apply(&views, &mut depths);
    }
    observe_views(&views, &depths, options)
}

/// Observe already-parsed views and depths. Pure and deterministic.
pub fn observe_views(
    views: &[ObservedView],
    depths: &BTreeMap<String, DepthView>,
    options: &ObserverOptions,
) -> Result<ObserverRecord, String> {
    if !options.fps.is_finite() || options.fps <= 0.0 {
        return Err("observer: fps must be finite and positive".into());
    }
    let capture = assess_views(views, depths, &options.capture)?;
    let step_s = 1.0 / options.fps;
    let mut inputs = Vec::with_capacity(views.len());
    let mut previous_luma: Option<LumaGrid> = None;
    let mut grids: Vec<LumaGrid> = Vec::with_capacity(views.len());
    let mut mask_grids: Vec<Vec<bool>> = Vec::with_capacity(views.len());
    let mut alpha_grids: Vec<Vec<f32>> = Vec::with_capacity(views.len());
    let mut depth_grids: Vec<Option<Vec<f32>>> = Vec::with_capacity(views.len());
    let mut depth_medians: Vec<Option<f32>> = Vec::with_capacity(views.len());
    let mut flow_fields: Vec<Option<FlowField>> = Vec::with_capacity(views.len());
    for (index, view) in views.iter().enumerate() {
        let width = view.width as usize;
        let height = view.height as usize;
        if width == 0 || height == 0 {
            return Err(format!("observer: view {} has empty extent", view.name));
        }
        if view.alpha.len() != width * height {
            return Err(format!(
                "observer: view {} alpha size {} does not match {}x{}",
                view.name,
                view.alpha.len(),
                width,
                height
            ));
        }
        let total = (width * height) as f32;
        let observed = view.alpha.iter().filter(|&&a| a >= 128).count();
        let coverage = observed as f32 / total;
        let mask_bits: Vec<bool> = view.alpha.iter().map(|&a| a < 128).collect();
        let mask = ObserverMaskSummary::from_mask(width, height, &mask_bits);
        let grid = luma_grid(&view.rgb, width, height, 160)?;
        let attention = attention_center(&grid);
        let flow_field = previous_luma
            .as_ref()
            .and_then(|previous| per_cell_flow(previous, &grid));
        let flow = flow_field
            .as_ref()
            .map(|field| flow_summary(field, grid.down));
        let mask_grid = downsample_mask(&mask_bits, width, height, grid.down.round() as usize);
        let alpha_grid = downsample_soft_alpha(
            &view.alpha,
            width,
            height,
            grid.width,
            grid.height,
        );
        let depth_sample = depths.get(&view.name).map(|depth| {
            let sampled = downsample_depth(depth, width, height, grid.width, grid.height);
            let median = median_observed_depth(&sampled, &mask_grid);
            (sampled, median)
        });
        let (depth_grid, depth_median) = match depth_sample {
            Some((sampled, median)) => (Some(sampled), median),
            None => (None, None),
        };
        previous_luma = Some(grid.clone());
        grids.push(grid);
        mask_grids.push(mask_grid);
        alpha_grids.push(alpha_grid);
        depth_grids.push(depth_grid);
        depth_medians.push(depth_median);
        flow_fields.push(flow_field);
        inputs.push(ObserverFrameInput {
            time_s: index as f32 * step_s,
            step_s,
            view: capture_view(view),
            coverage,
            mask,
            attention,
            flow,
            pose_sigma: None,
        });
    }
    let record = build_observer_record(&inputs, capture)?;
    let (layers, attachments) = extract_layers_and_attachments(
        views,
        &grids,
        &mask_grids,
        &alpha_grids,
        &depth_grids,
        &depth_medians,
        &flow_fields,
        step_s,
    )?;
    record.with_layers(layers)?.with_attachments(attachments)
}

#[derive(Clone)]
struct LumaGrid {
    values: Vec<f32>,
    rgb: Vec<[f32; 3]>,
    width: usize,
    height: usize,
    down: f32,
}

fn downsample_mask(
    mask: &[bool],
    width: usize,
    height: usize,
    down: usize,
) -> Vec<bool> {
    let down = down.max(1);
    let out_width = width.div_ceil(down);
    let out_height = height.div_ceil(down);
    let mut out = Vec::with_capacity(out_width * out_height);
    for oy in 0..out_height {
        for ox in 0..out_width {
            let x0 = ox * down;
            let y0 = oy * down;
            let x1 = (x0 + down).min(width);
            let y1 = (y0 + down).min(height);
            let mut any = false;
            for y in y0..y1 {
                for x in x0..x1 {
                    if mask[y * width + x] {
                        any = true;
                        break;
                    }
                }
                if any {
                    break;
                }
            }
            out.push(any);
        }
    }
    out
}

/// Downsample the observed alpha channel into soft attachment matte coverage
/// (1 = fully observer-attached; 0 = observed world).
fn downsample_soft_alpha(
    alpha: &[u8],
    width: usize,
    height: usize,
    out_width: usize,
    out_height: usize,
) -> Vec<f32> {
    let mut out = Vec::with_capacity(out_width * out_height);
    for oy in 0..out_height {
        let y0 = oy * height / out_height.max(1);
        let y1 = ((oy + 1) * height / out_height.max(1)).max(y0 + 1).min(height);
        for ox in 0..out_width {
            let x0 = ox * width / out_width.max(1);
            let x1 = ((ox + 1) * width / out_width.max(1)).max(x0 + 1).min(width);
            let mut sum = 0.0f32;
            let mut count = 0usize;
            for y in y0..y1 {
                for x in x0..x1 {
                    sum += 1.0 - alpha[y * width + x] as f32 / 255.0;
                    count += 1;
                }
            }
            out.push(if count == 0 { 0.0 } else { (sum / count as f32).clamp(0.0, 1.0) });
        }
    }
    out
}

/// Screen-space shape (edge) and text/stroke cues from a luma grid.
fn shape_text_cues(grid: &LumaGrid, cell: usize) -> (f32, f32) {
    let w = grid.width;
    let h = grid.height;
    if w < 2 || h < 2 || cell >= grid.values.len() {
        return (0.0, 0.0);
    }
    let x = cell % w;
    let y = cell / w;
    let at = |xx: usize, yy: usize| grid.values[yy * w + xx];
    let c = grid.values[cell];
    let l = at(x.saturating_sub(1), y);
    let r = at((x + 1).min(w - 1), y);
    let u = at(x, y.saturating_sub(1));
    let d = at(x, (y + 1).min(h - 1));
    let gx = (r - l) * 0.5;
    let gy = (d - u) * 0.5;
    let edge = (gx * gx + gy * gy).sqrt();
    let shape = (edge / SHAPE_EDGE_PRIOR).clamp(0.0, 1.0);
    let lap = ((l + r - 2.0 * c).abs() + (u + d - 2.0 * c).abs()) * 0.5;
    let text = (lap / TEXT_STROKE_PRIOR).clamp(0.0, 1.0);
    (shape, text)
}

/// Refine soft matte alpha only in the one-cell boundary band of the attached
/// mask; interior and world cells remain unchanged.
fn refine_matte_boundary(
    alpha: &[f32],
    mask: &[bool],
    width: usize,
    height: usize,
) -> Vec<f32> {
    let mut out = alpha.to_vec();
    if alpha.len() != width * height || mask.len() != width * height {
        return out;
    }
    for y in 0..height {
        for x in 0..width {
            let cell = y * width + x;
            if !mask[cell] {
                continue;
            }
            let mut boundary = false;
            let mut sum = 0.0f32;
            let mut count = 0usize;
            for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                let nx = x as i32 + dx;
                let ny = y as i32 + dy;
                if nx < 0 || ny < 0 || nx >= width as i32 || ny >= height as i32 {
                    continue;
                }
                let neighbor = ny as usize * width + nx as usize;
                if !mask[neighbor] {
                    boundary = true;
                }
                sum += alpha[neighbor];
                count += 1;
            }
            if boundary && count > 0 {
                let neighbor_avg = sum / count as f32;
                out[cell] = (0.5 * alpha[cell] + 0.5 * neighbor_avg).clamp(0.0, 1.0);
            }
        }
    }
    out
}

fn downsample_depth(
    depth: &DepthView,
    width: usize,
    height: usize,
    out_width: usize,
    out_height: usize,
) -> Vec<f32> {
    let dw = depth.width.max(1) as usize;
    let dh = depth.height.max(1) as usize;
    let mut out = Vec::with_capacity(out_width * out_height);
    for oy in 0..out_height {
        for ox in 0..out_width {
            let x = ((ox * width / out_width) * dw / width.max(1)).min(dw - 1);
            let y = ((oy * height / out_height) * dh / height.max(1)).min(dh - 1);
            let value = depth.at(x, y);
            out.push(if value.is_finite() && value > 0.05 { value } else { 0.0 });
        }
    }
    out
}

fn median_observed_depth(depth: &[f32], mask: &[bool]) -> Option<f32> {
    let mut values: Vec<f32> = depth
        .iter()
        .zip(mask)
        .filter_map(|(value, masked)| (!*masked && *value > 0.05).then_some(*value))
        .collect();
    if values.is_empty() {
        return None;
    }
    values.sort_by(f32::total_cmp);
    Some(values[values.len() / 2])
}

fn bbox_from_mask(mask: &[bool], width: usize, height: usize) -> Option<[f32; 4]> {
    let mut x0 = width;
    let mut y0 = height;
    let mut x1 = 0usize;
    let mut y1 = 0usize;
    let mut any = false;
    for y in 0..height {
        for x in 0..width {
            if mask[y * width + x] {
                any = true;
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x + 1);
                y1 = y1.max(y + 1);
            }
        }
    }
    any.then_some([
        x0 as f32 / width as f32,
        y0 as f32 / height as f32,
        x1 as f32 / width as f32,
        y1 as f32 / height as f32,
    ])
}

#[derive(Default)]
struct LayerAccum {
    rgb_sum: [f64; 3],
    rgb_count: usize,
    depth_sum: f64,
    depth_count: usize,
    active_frames: usize,
    centroids: Vec<(usize, [f32; 2])>,
    /// Camera-local 3D held points accumulated as moments for plane fitting
    /// (first and second moments, not a point list).
    point_count: usize,
    point_sum: [f64; 3],
    point_second: [[f64; 3]; 3],
}

impl LayerAccum {
    fn push_point(&mut self, point: [f32; 3]) {
        if !point.iter().all(|v| v.is_finite()) {
            return;
        }
        self.point_count += 1;
        for i in 0..3 {
            self.point_sum[i] += point[i] as f64;
            for j in 0..3 {
                self.point_second[i][j] += point[i] as f64 * point[j] as f64;
            }
        }
    }
}

fn extract_layers_and_attachments(
    views: &[ObservedView],
    grids: &[LumaGrid],
    mask_grids: &[Vec<bool>],
    alpha_grids: &[Vec<f32>],
    depth_grids: &[Option<Vec<f32>>],
    depth_medians: &[Option<f32>],
    flow_fields: &[Option<FlowField>],
    step_s: f32,
) -> Result<(Vec<ObserverLayerFrame>, Vec<ObserverAttachment>), String> {
    if grids.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }
    let width = grids[0].width;
    let height = grids[0].height;
    if grids
        .iter()
        .any(|grid| grid.width != width || grid.height != height)
    {
        return Err("observer: frame grids differ in size".into());
    }
    let cells = width * height;
    let frames = grids.len();
    let mut std_luma = vec![0.0f32; cells];
    let mut masked_frames = vec![0usize; cells];
    for cell in 0..cells {
        let mut values = Vec::new();
        for frame in 0..frames {
            if mask_grids[frame][cell] {
                values.push(grids[frame].values[cell]);
            }
        }
        masked_frames[cell] = values.len();
        if values.len() >= 2 {
            let mean = values.iter().sum::<f32>() / values.len() as f32;
            let variance = values
                .iter()
                .map(|value| {
                    let d = *value - mean;
                    d * d
                })
                .sum::<f32>()
                / values.len() as f32;
            std_luma[cell] = variance.max(0.0).sqrt();
        } else {
            std_luma[cell] = SCREEN_STABILITY_LUMA_STD;
        }
    }

    let mut viewport_pages = Vec::with_capacity(frames);
    let mut held_pages = Vec::with_capacity(frames);
    let mut layers = Vec::with_capacity(frames);
    let mut viewport_accum = LayerAccum::default();
    let mut held_accum = LayerAccum::default();
    let mut viewport_color_frames: Vec<Option<[f32; 3]>> = Vec::with_capacity(frames);
    let mut held_color_frames: Vec<Option<[f32; 3]>> = Vec::with_capacity(frames);
    let mut any_viewport = false;
    let mut any_held = false;
    let mut flow_tracks: Vec<FlowTrack> = Vec::new();
    let mut homography_track: Option<(HomographyFlow, u32)> = None;
    let mut depth_track: Option<(DepthAwareFlow, u32)> = None;

    for frame in 0..frames {
        let mut class = vec![LAYER_WORLD_STATIC; cells];
        let mut confidence = vec![255u8; cells];
        let mut provenance = vec![LAYER_ORIGIN_OBSERVED; cells];
        let mut occlusion = vec![class_occlusion_order(LAYER_WORLD_STATIC); cells];
        let mut coverage_counts = [0usize; 5];
        let mut viewport = vec![false; cells];
        let mut held = vec![false; cells];
        let mut viewport_conf = vec![0.0f32; cells];
        let mut held_conf = vec![0.0f32; cells];
        let median = depth_medians[frame];
        let observed_hypotheses = flow_fields[frame]
            .as_ref()
            .map(|flow| fit_world_flow_hypotheses(flow, &mask_grids[frame]))
            .unwrap_or_default();
        let hypotheses =
            link_world_flow_hypotheses(&mut flow_tracks, &observed_hypotheses);
        let observed_homography = flow_fields[frame]
            .as_ref()
            .and_then(|flow| fit_homography_flow(flow, &mask_grids[frame]));
        let homography_model =
            link_homography_track(&mut homography_track, observed_homography);
        let depth_median = depth_medians[frame];
        let observed_depth = match (
            flow_fields[frame].as_ref(),
            depth_grids[frame].as_deref(),
            depth_median,
        ) {
            (Some(flow), Some(depth), Some(median)) => {
                fit_depth_aware_flow(flow, &mask_grids[frame], depth, median)
            }
            _ => None,
        };
        let depth_model = link_depth_track(&mut depth_track, observed_depth);
        let refined_matte = refine_matte_boundary(
            &alpha_grids[frame],
            &mask_grids[frame],
            width,
            height,
        );
        let mut viewport_alpha = 0.0f32;
        let mut held_alpha = 0.0f32;
        let mut viewport_rgb = [0.0f64; 3];
        let mut viewport_count = 0usize;
        let mut viewport_cx = 0.0f64;
        let mut viewport_cy = 0.0f64;
        let mut held_rgb = [0.0f64; 3];
        let mut held_count = 0usize;
        let mut held_cx = 0.0f64;
        let mut held_cy = 0.0f64;
        let mut held_depth_sum = 0.0f64;
        let mut held_depth_count = 0usize;
        let view = views.get(frame);
        let view_basis = view.map(|view| camera_basis(view));

        for cell in 0..cells {
            if !mask_grids[frame][cell] {
                coverage_counts[LAYER_WORLD_STATIC as usize] += 1;
                continue;
            }
            let persistence =
                (masked_frames[cell] as f32 / frames as f32).clamp(0.0, 1.0);
            let stability = if masked_frames[cell] >= 2 {
                (1.0 - std_luma[cell] / SCREEN_STABILITY_LUMA_STD).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let mut near = 0.0f32;
            let mut depth_value = None;
            if let (Some(depth_grid), Some(median)) = (&depth_grids[frame], median) {
                let value = depth_grid[cell];
                if value > 0.05 {
                    depth_value = Some(value);
                    let threshold = median * HELD_NEAR_DEPTH_RATIO;
                    if value < threshold {
                        near = (1.0 - value / threshold.max(1.0e-6)).clamp(0.0, 1.0);
                    }
                }
            }
            let (screen_fixed, world_mismatch) = match &flow_fields[frame] {
                Some(flow) if !hypotheses.is_empty() && flow.valid[cell] => {
                    let fx = flow.dx[cell];
                    let fy = flow.dy[cell];
                    let nx = (cell % width) as f32 / width as f32;
                    let ny = (cell / width) as f32 / height as f32;
                    let magnitude = (fx * fx + fy * fy).sqrt();
                    let screen_fixed =
                        1.0 / (1.0 + (magnitude / FLOW_SIGMA_CELLS).powi(2));
                    let residual = hypotheses
                        .iter()
                        .map(|model| {
                            let pred_x = model.a[0] + model.a[1] * nx + model.a[2] * ny;
                            let pred_y = model.b[0] + model.b[1] * nx + model.b[2] * ny;
                            ((fx - pred_x).powi(2) + (fy - pred_y).powi(2)).sqrt()
                        })
                        .fold(f32::INFINITY, f32::min);
                    let mut residual = residual;
                    if let Some(homography) = &homography_model {
                        if let Some((pred_x, pred_y)) = homography.predict(nx, ny) {
                            let hr = ((fx - pred_x).powi(2) + (fy - pred_y).powi(2)).sqrt();
                            residual = residual.min(hr);
                        }
                    }
                    if let (Some(depth_model), Some(depth), Some(median)) =
                        (&depth_model, depth_grids[frame].as_deref(), depth_median)
                    {
                        let z = depth.get(cell).copied().unwrap_or(0.0);
                        if z.is_finite() && z > 0.05 && median > 0.0 {
                            let disparity = median / z - 1.0;
                            let (pred_x, pred_y) = depth_model.predict(nx, ny, disparity);
                            let dr = ((fx - pred_x).powi(2) + (fy - pred_y).powi(2)).sqrt();
                            residual = residual.min(dr);
                        }
                    }
                    let mismatch =
                        1.0 - 1.0 / (1.0 + (residual / FLOW_SIGMA_CELLS).powi(2));
                    (screen_fixed.clamp(0.0, 1.0), mismatch.clamp(0.0, 1.0))
                }
                _ => (0.5, 0.5),
            };
            let (shape_cue, text_cue) = shape_text_cues(&grids[frame], cell);
            let viewport_score = stability
                * (1.0 - near)
                * (0.6 + 0.4 * persistence)
                * (0.5 + 0.5 * screen_fixed)
                * (0.8 + 0.2 * text_cue);
            let held_score = near
                * (0.6 + 0.4 * persistence)
                * (0.75 + 0.25 * world_mismatch)
                * (0.8 + 0.2 * shape_cue);
            let dynamic_score = ((1.0 - stability)
                * (1.0 - near)
                * (0.5 + 0.5 * persistence)
                * (0.5 + 0.5 * (1.0 - screen_fixed))
                * (0.5 + 0.5 * world_mismatch))
                .clamp(0.0, 1.0);
            let unknown_score = LAYER_UNKNOWN_PRIOR;
            let scores = [0.0f32, viewport_score, held_score, dynamic_score, unknown_score];
            let total: f32 = scores.iter().sum();
            if total > 0.0 {
                let matte = refined_matte[cell].clamp(0.0, 1.0);
                viewport_alpha += scores[LAYER_VIEWPORT as usize] / total * matte;
                held_alpha += scores[LAYER_HELD as usize] / total * matte;
            }
            let mut best = LAYER_UNKNOWN as usize;
            let mut best_score = -1.0f32;
            for index in 1..5 {
                if scores[index] > best_score {
                    best_score = scores[index];
                    best = index;
                }
            }
            let posterior = if total > 0.0 {
                (best_score / total).clamp(0.0, 1.0)
            } else {
                0.0
            };
            class[cell] = best as u8;
            confidence[cell] = (posterior * 255.0).round().clamp(0.0, 255.0) as u8;
            provenance[cell] = if best as u8 == LAYER_UNKNOWN {
                LAYER_ORIGIN_UNKNOWN
            } else {
                LAYER_ORIGIN_INFERRED
            };
            occlusion[cell] = class_occlusion_order(class[cell]);
            coverage_counts[best] += 1;
            let ox = (cell % width) as f64 + 0.5;
            let oy = (cell / width) as f64 + 0.5;
            match best as u8 {
                LAYER_VIEWPORT => {
                    viewport[cell] = true;
                    viewport_conf[cell] = posterior;
                    for channel in 0..3 {
                        viewport_rgb[channel] += grids[frame].rgb[cell][channel] as f64;
                    }
                    viewport_cx += ox;
                    viewport_cy += oy;
                    viewport_count += 1;
                }
                LAYER_HELD => {
                    held[cell] = true;
                    held_conf[cell] = posterior;
                    for channel in 0..3 {
                        held_rgb[channel] += grids[frame].rgb[cell][channel] as f64;
                    }
                    held_cx += ox;
                    held_cy += oy;
                    held_count += 1;
                    if let Some(value) = depth_value {
                        held_depth_sum += value as f64;
                        held_depth_count += 1;
                        if let (Some(view), Some((forward, right, up))) =
                            (view, view_basis)
                        {
                            let ox_i = cell % width;
                            let oy_i = cell / width;
                            let px = (ox_i as f32 + 0.5) / width as f32
                                * view.width as f32;
                            let py = (oy_i as f32 + 0.5) / height as f32
                                * view.height as f32;
                            let ray = camera_ray_at(view, px, py);
                            let dot = |a: [f32; 3], b: [f32; 3]| {
                                a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
                            };
                            held_accum.push_point([
                                dot(ray, right) * value,
                                dot(ray, up) * value,
                                dot(ray, forward) * value,
                            ]);
                        }
                    }
                }
                _ => {}
            }
        }

        let mut coverage = [0.0f32; 5];
        for index in 0..5 {
            coverage[index] = coverage_counts[index] as f32 / cells as f32;
        }
        layers.push(ObserverLayerFrame {
            width,
            height,
            class,
            confidence,
            provenance,
            coverage,
            occlusion,
        });

        let (vp_cov, vp_conf) = layer_stats(&viewport, &viewport_conf, cells as f32);
        let (hd_cov, hd_conf) = layer_stats(&held, &held_conf, cells as f32);
        any_viewport |= vp_cov > 0.0;
        any_held |= hd_cov > 0.0;
        let time_s = frame as f32 * step_s;
        let viewport_bbox = bbox_from_mask(&viewport, width, height);
        let held_bbox = bbox_from_mask(&held, width, height);
        let viewport_page_ref = viewport_bbox.map(|bbox| ObservedPageRef {
            view_index: frame as u32,
            grid_width: width,
            grid_height: height,
            bbox: Some(bbox),
            provenance: Origin::Inferred,
        });
        let held_page_ref = held_bbox.map(|bbox| ObservedPageRef {
            view_index: frame as u32,
            grid_width: width,
            grid_height: height,
            bbox: Some(bbox),
            provenance: Origin::Inferred,
        });
        viewport_pages.push(AttachmentPage {
            time_s,
            coverage: vp_cov,
            alpha: Some(viewport_alpha.clamp(0.0, 1.0)),
            bbox: viewport_bbox,
            confidence: vp_conf,
            observed_page: viewport_page_ref,
            provenance: Origin::Inferred,
        });
        held_pages.push(AttachmentPage {
            time_s,
            coverage: hd_cov,
            alpha: Some(held_alpha.clamp(0.0, 1.0)),
            bbox: held_bbox,
            confidence: hd_conf,
            observed_page: held_page_ref,
            provenance: Origin::Inferred,
        });

        if viewport_count > 0 {
            let inv = 1.0 / viewport_count as f64;
            let mean_color = [
                (viewport_rgb[0] * inv) as f32,
                (viewport_rgb[1] * inv) as f32,
                (viewport_rgb[2] * inv) as f32,
            ];
            for channel in 0..3 {
                viewport_accum.rgb_sum[channel] += viewport_rgb[channel];
            }
            viewport_accum.rgb_count += viewport_count;
            viewport_accum.active_frames += 1;
            viewport_color_frames.push(Some(mean_color));
            viewport_accum.centroids.push((
                frame,
                [
                    (viewport_cx * inv / width as f64) as f32,
                    (viewport_cy * inv / height as f64) as f32,
                ],
            ));
        } else {
            viewport_color_frames.push(None);
        }
        if held_count > 0 {
            let inv = 1.0 / held_count as f64;
            let mean_color = [
                (held_rgb[0] * inv) as f32,
                (held_rgb[1] * inv) as f32,
                (held_rgb[2] * inv) as f32,
            ];
            for channel in 0..3 {
                held_accum.rgb_sum[channel] += held_rgb[channel];
            }
            held_accum.rgb_count += held_count;
            held_accum.active_frames += 1;
            held_accum.depth_sum += held_depth_sum;
            held_accum.depth_count += held_depth_count;
            held_color_frames.push(Some(mean_color));
            held_accum.centroids.push((
                frame,
                [
                    (held_cx * inv / width as f64) as f32,
                    (held_cy * inv / height as f64) as f32,
                ],
            ));
        } else {
            held_color_frames.push(None);
        }
    }

    let mut attachments = Vec::new();
    if any_viewport {
        let mean_cov = viewport_pages
            .iter()
            .map(|page| page.coverage)
            .sum::<f32>()
            / frames as f32;
        let support = build_support(
            &viewport_pages,
            &viewport_color_frames,
            &viewport_accum,
            mean_cov,
            false,
        )?;
        attachments.push(ObserverAttachment {
            id: VIEWPORT_ATTACHMENT_ID,
            relation: AttachmentRelation::fixed_viewport(),
            support,
            pages: viewport_pages,
            occlusion_order: 0.0,
            provenance: Origin::Inferred,
        });
    }
    if any_held {
        let mean_cov = held_pages
            .iter()
            .map(|page| page.coverage)
            .sum::<f32>()
            / frames as f32;
        let support = build_support(
            &held_pages,
            &held_color_frames,
            &held_accum,
            mean_cov,
            true,
        )?;
        attachments.push(ObserverAttachment {
            id: HELD_ATTACHMENT_ID,
            relation: AttachmentRelation::camera_local(rheo_dzog::Pga3::identity()),
            support,
            pages: held_pages,
            occlusion_order: 1.0,
            provenance: Origin::Inferred,
        });
    }
    Ok((layers, attachments))
}

/// Fit the measured camera-local held support plane from 3D point moments.
/// Returns `(unit normal, offset)` for `n·p + offset = 0`, orienting the normal
/// toward the camera forward hemisphere (+z). Returns `None` when fewer than
/// three points or a degenerate covariance exist.
fn fit_held_plane(accum: &LayerAccum) -> Option<([f32; 3], f32)> {
    if accum.point_count < 3 {
        return None;
    }
    let inv = 1.0 / accum.point_count as f64;
    let centroid = [
        accum.point_sum[0] * inv,
        accum.point_sum[1] * inv,
        accum.point_sum[2] * inv,
    ];
    let mut cov = [[0.0f32; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            let value = accum.point_second[i][j] * inv
                - centroid[i] * centroid[j];
            cov[i][j] = value as f32;
        }
    }
    // Jacobi eigen-decomposition; smallest eigenvalue eigenvector is normal.
    let mut a = cov;
    let mut v = [[1.0f32, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for _ in 0..24 {
        let (mut p, mut q) = (0usize, 1usize);
        let mut max = a[0][1].abs();
        for (i, j) in [(0, 2), (1, 2)] {
            if a[i][j].abs() > max {
                max = a[i][j].abs();
                p = i;
                q = j;
            }
        }
        if max < 1.0e-9 {
            break;
        }
        let theta = 0.5 * (2.0 * a[p][q]).atan2(a[q][q] - a[p][p]);
        let (s, c) = theta.sin_cos();
        let mut j = [[1.0f32, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        j[p][p] = c;
        j[q][q] = c;
        j[p][q] = s;
        j[q][p] = -s;
        let mut next = [[0.0f32; 3]; 3];
        for r in 0..3 {
            for col in 0..3 {
                let mut sum = 0.0f32;
                for k in 0..3 {
                    sum += j[k][r] * a[k][col];
                }
                next[r][col] = sum;
            }
        }
        a = [[0.0f32; 3]; 3];
        for r in 0..3 {
            for col in 0..3 {
                let mut sum = 0.0f32;
                for k in 0..3 {
                    sum += next[r][k] * j[k][col];
                }
                a[r][col] = sum;
            }
        }
        let mut nv = [[0.0f32; 3]; 3];
        for r in 0..3 {
            for col in 0..3 {
                let mut sum = 0.0f32;
                for k in 0..3 {
                    sum += v[r][k] * j[k][col];
                }
                nv[r][col] = sum;
            }
        }
        v = nv;
    }
    let eigenvalues = [a[0][0], a[1][1], a[2][2]];
    let min_index = (0..3)
        .min_by(|x, y| eigenvalues[*x].total_cmp(&eigenvalues[*y]))?;
    if !eigenvalues[min_index].is_finite() {
        return None;
    }
    let mut normal = [v[0][min_index], v[1][min_index], v[2][min_index]];
    let len = (normal[0] * normal[0]
        + normal[1] * normal[1]
        + normal[2] * normal[2])
        .sqrt();
    if !len.is_finite() || len <= 1.0e-6 {
        return None;
    }
    for value in &mut normal {
        *value /= len;
    }
    // Orient the normal into the camera forward hemisphere (+z).
    if normal[2] < 0.0 {
        normal = [-normal[0], -normal[1], -normal[2]];
    }
    let offset = -(normal[0] as f64 * centroid[0]
        + normal[1] as f64 * centroid[1]
        + normal[2] as f64 * centroid[2]) as f32;
    Some((normal, offset))
}

fn build_support(
    pages: &[AttachmentPage],
    color_frames: &[Option<[f32; 3]>],
    accum: &LayerAccum,
    mean_coverage: f32,
    held: bool,
) -> Result<AttachmentSupport, String> {
    if accum.rgb_count == 0 {
        return Ok(AttachmentSupport::default());
    }
    let inv = 1.0 / accum.rgb_count as f64;
    let albedo = [
        (accum.rgb_sum[0] * inv).clamp(0.0, 1.0) as f32,
        (accum.rgb_sum[1] * inv).clamp(0.0, 1.0) as f32,
        (accum.rgb_sum[2] * inv).clamp(0.0, 1.0) as f32,
    ];
    let material = SeedMaterial {
        albedo,
        roughness: ATTACHMENT_ROUGHNESS_PRIOR,
        form: 0,
        weight: mean_coverage.max(1.0e-6),
    };
    let colors: Vec<[f32; 3]> = color_frames.iter().flatten().copied().collect();
    let mut coefficient = [0.0f32; 3];
    if colors.len() >= 2 {
        for channel in 0..3 {
            let mean = colors.iter().map(|c| c[channel] as f64).sum::<f64>() / colors.len() as f64;
            let variance = colors
                .iter()
                .map(|c| {
                    let d = c[channel] as f64 - mean;
                    d * d
                })
                .sum::<f64>()
                / colors.len() as f64;
            coefficient[channel] = variance.max(0.0).sqrt() as f32;
        }
    }
    let band = SeedAppearanceBand {
        material: 0,
        frequency: [0.0; 3],
        phase: [0.0; 3],
        coefficient,
    };
    let mean_depth = if accum.depth_count > 0 {
        (accum.depth_sum / accum.depth_count as f64) as f32
    } else {
        1.0
    };
    let (plane_normal, plane_offset) = if held {
        fit_held_plane(accum).unwrap_or(([0.0, 0.0, 1.0], -mean_depth))
    } else {
        ([0.0, 0.0, 1.0], -1.0)
    };
    let plane = SeedPlane::new(
        plane_normal,
        plane_offset,
        mean_coverage.clamp(0.0, 1.0),
        0.0,
    )?;

    let bboxes: Vec<[f32; 4]> = pages.iter().filter_map(|page| page.bbox).collect();
    let feature = if bboxes.is_empty() {
        None
    } else {
        let inv_b = 1.0 / bboxes.len() as f32;
        let x0 = bboxes.iter().map(|b| b[0]).sum::<f32>() * inv_b;
        let y0 = bboxes.iter().map(|b| b[1]).sum::<f32>() * inv_b;
        let x1 = bboxes.iter().map(|b| b[2]).sum::<f32>() * inv_b;
        let y1 = bboxes.iter().map(|b| b[3]).sum::<f32>() * inv_b;
        let center_x = 0.5 * (x0 + x1);
        let center_y = 0.5 * (y0 + y1);
        Some(SeedFeature {
            room: 0,
            support: 1,
            material: 0,
            anchor: [center_x - 0.5, (1.0 - center_y).clamp(0.0, 1.0)],
            half_extent: [
                ((x1 - x0) * 0.5).max(0.0),
                ((y1 - y0) * 0.5).max(0.0),
            ],
            emission: 0.0,
            weight: mean_coverage.max(1.0e-6),
            provenance: ProvenanceRecord::inferred_closure(0),
        })
    };

    let mut motors = Vec::new();
    if accum.centroids.len() >= 2 {
        let mut dx = 0.0f64;
        let mut dy = 0.0f64;
        let mut count = 0usize;
        for pair in accum.centroids.windows(2) {
            let dt = (pair[1].0.saturating_sub(pair[0].0)).max(1) as f64;
            dx += (pair[1].1[0] - pair[0].1[0]) as f64 / dt;
            dy += (pair[1].1[1] - pair[0].1[1]) as f64 / dt;
            count += 1;
        }
        if count > 0 {
            let translation = [(dx / count as f64) as f32, (dy / count as f64) as f32, 0.0];
            motors.push(SeedMotor::new(
                translation,
                [0.0, 0.0, 0.0, 1.0],
                accum.active_frames as f32,
                0,
            )?);
        }
    }

    Ok(AttachmentSupport {
        planes: vec![plane],
        materials: vec![material],
        features: feature.into_iter().collect(),
        motors,
        bands: vec![band],
    })
}

fn layer_stats(mask: &[bool], confidence: &[f32], cells: f32) -> (f32, f32) {
    let mut count = 0usize;
    let mut conf_sum = 0.0f32;
    for (masked, conf) in mask.iter().zip(confidence) {
        if *masked {
            count += 1;
            conf_sum += *conf;
        }
    }
    if count == 0 {
        (0.0, 0.0)
    } else {
        (count as f32 / cells, (conf_sum / count as f32).clamp(0.0, 1.0))
    }
}

/// Box-downsample RGB to a luma grid of at most `max_dim` on the long side.
fn luma_grid(rgb: &[[u8; 3]], width: usize, height: usize, max_dim: usize) -> Result<LumaGrid, String> {
    if rgb.len() != width * height {
        return Err("observer: RGB frame does not match its extent".into());
    }
    let down = ((width.max(height) + max_dim - 1) / max_dim).max(1);
    let out_width = width.div_ceil(down);
    let out_height = height.div_ceil(down);
    let mut values = Vec::with_capacity(out_width * out_height);
    let mut rgb_out = Vec::with_capacity(out_width * out_height);
    for oy in 0..out_height {
        for ox in 0..out_width {
            let x0 = ox * down;
            let y0 = oy * down;
            let x1 = (x0 + down).min(width);
            let y1 = (y0 + down).min(height);
            let mut sum = 0.0f32;
            let mut rsum = 0.0f32;
            let mut gsum = 0.0f32;
            let mut bsum = 0.0f32;
            let mut count = 0usize;
            for y in y0..y1 {
                for x in x0..x1 {
                    let p = rgb[y * width + x];
                    sum += 0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32;
                    rsum += p[0] as f32;
                    gsum += p[1] as f32;
                    bsum += p[2] as f32;
                    count += 1;
                }
            }
            values.push(if count == 0 { 0.0 } else { sum / count as f32 });
            rgb_out.push(if count == 0 {
                [0.0; 3]
            } else {
                let inv = 1.0 / (count as f32 * 255.0);
                [rsum * inv, gsum * inv, bsum * inv]
            });
        }
    }
    Ok(LumaGrid {
        values,
        rgb: rgb_out,
        width: out_width,
        height: out_height,
        down: down as f32,
    })
}

fn attention_center(grid: &LumaGrid) -> Option<[f32; 2]> {
    let w = grid.width;
    let h = grid.height;
    if w < 2 || h < 2 {
        return None;
    }
    let mut energy = 0.0f64;
    let mut sx = 0.0f64;
    let mut sy = 0.0f64;
    for y in 0..h - 1 {
        for x in 0..w - 1 {
            let center = grid.values[y * w + x];
            let gx = grid.values[y * w + x + 1] - center;
            let gy = grid.values[(y + 1) * w + x] - center;
            let g = (gx * gx + gy * gy) as f64;
            if !g.is_finite() {
                continue;
            }
            energy += g;
            sx += g * (x as f64 + 0.5) / w as f64;
            sy += g * (y as f64 + 0.5) / h as f64;
        }
    }
    if energy <= 1.0e-8 {
        return None;
    }
    Some([(sx / energy) as f32, (sy / energy) as f32])
}

#[derive(Clone)]
struct FlowField {
    width: usize,
    height: usize,
    dx: Vec<f32>,
    dy: Vec<f32>,
    residual: Vec<f32>,
    valid: Vec<bool>,
    radius: f32,
}

fn per_cell_flow(previous: &LumaGrid, current: &LumaGrid) -> Option<FlowField> {
    if previous.width != current.width || previous.height != current.height {
        return None;
    }
    let w = current.width;
    let h = current.height;
    let cells = w * h;
    let block = (w.min(h) / 10).clamp(6, 16);
    let radius = (block / 2).clamp(2, 4);
    if w < block + 2 * radius + 1 || h < block + 2 * radius + 1 {
        return None;
    }
    let sample_step = (block / 6).max(1);
    let mut dxs = vec![0.0f32; cells];
    let mut dys = vec![0.0f32; cells];
    let mut residuals = vec![0.0f32; cells];
    let mut valid = vec![false; cells];
    let mut blocks = 0usize;
    let mut y0 = radius;
    while y0 + block + radius <= h {
        let mut x0 = radius;
        while x0 + block + radius <= w {
            let mut best = f32::INFINITY;
            let mut best_shift = (0i32, 0i32);
            for dy in -(radius as i32)..=(radius as i32) {
                for dx in -(radius as i32)..=(radius as i32) {
                    let mut sad = 0.0f64;
                    let mut count = 0usize;
                    let mut yy = 0usize;
                    while yy < block {
                        let mut xx = 0usize;
                        while xx < block {
                            let ay = y0 + yy;
                            let ax = x0 + xx;
                            let by = (ay as i32 + dy) as usize;
                            let bx = (ax as i32 + dx) as usize;
                            let a = previous.values[ay * w + ax];
                            let b = current.values[by * w + bx];
                            sad += (a - b).abs() as f64;
                            count += 1;
                            xx += sample_step;
                        }
                        yy += sample_step;
                    }
                    let mean = if count == 0 { 0.0 } else { sad / count as f64 };
                    if (mean as f32) < best {
                        best = mean as f32;
                        best_shift = (dx, dy);
                    }
                }
            }
            for yy in y0..(y0 + block).min(h) {
                for xx in x0..(x0 + block).min(w) {
                    let index = yy * w + xx;
                    dxs[index] = best_shift.0 as f32;
                    dys[index] = best_shift.1 as f32;
                    residuals[index] = (best / 255.0) as f32;
                    valid[index] = true;
                }
            }
            blocks += 1;
            x0 += block;
        }
        y0 += block;
    }
    if blocks == 0 {
        return None;
    }
    Some(FlowField {
        width: w,
        height: h,
        dx: dxs,
        dy: dys,
        residual: residuals,
        valid,
        radius: radius as f32,
    })
}

fn flow_summary(flow: &FlowField, down: f32) -> ObserverMotionSummary {
    let valid: Vec<usize> = flow
        .valid
        .iter()
        .enumerate()
        .filter_map(|(index, ok)| ok.then_some(index))
        .collect();
    if valid.is_empty() {
        return ObserverMotionSummary {
            mean_flow: [0.0; 2],
            residual: 0.0,
            dynamic_fraction: 0.0,
            confidence: 0.0,
        };
    }
    let count = valid.len() as f64;
    let mean_x = valid.iter().map(|i| flow.dx[*i] as f64).sum::<f64>() / count;
    let mean_y = valid.iter().map(|i| flow.dy[*i] as f64).sum::<f64>() / count;
    let residual = valid.iter().map(|i| flow.residual[*i] as f64).sum::<f64>() / count;
    let threshold = flow.radius as f64 * 0.5;
    let dynamic = valid
        .iter()
        .filter(|i| {
            let ex = flow.dx[**i] as f64 - mean_x;
            let ey = flow.dy[**i] as f64 - mean_y;
            ex * ex + ey * ey > threshold * threshold
        })
        .count();
    ObserverMotionSummary {
        mean_flow: [
            (mean_x * down as f64) as f32,
            (mean_y * down as f64) as f32,
        ],
        residual: residual as f32,
        dynamic_fraction: dynamic as f32 / valid.len() as f32,
        confidence: (1.0 - residual as f32).clamp(0.0, 1.0),
    }
}

#[derive(Clone, Copy)]
struct AffineFlow {
    a: [f32; 3],
    b: [f32; 3],
}

fn fit_affine_cells(
    flow: &FlowField,
    mask_grid: &[bool],
    subset: Option<&[usize]>,
) -> Option<AffineFlow> {
    let mut normal = [[0.0f64; 3]; 3];
    let mut rhs_x = [0.0f64; 3];
    let mut rhs_y = [0.0f64; 3];
    let mut count = 0usize;
    let cells = subset
        .map(|cells| cells.to_vec())
        .unwrap_or_else(|| (0..flow.dx.len()).collect());
    for cell in cells {
        if cell >= flow.dx.len() || mask_grid.get(cell).copied().unwrap_or(true) || !flow.valid[cell] {
            continue;
        }
        let nx = (cell % flow.width) as f64 / flow.width as f64;
        let ny = (cell / flow.width) as f64 / flow.height as f64;
        let basis = [1.0, nx, ny];
        for i in 0..3 {
            for j in 0..3 {
                normal[i][j] += basis[i] * basis[j];
            }
            rhs_x[i] += basis[i] * flow.dx[cell] as f64;
            rhs_y[i] += basis[i] * flow.dy[cell] as f64;
        }
        count += 1;
    }
    if count < 3 {
        return None;
    }
    let solved = solve3(normal, rhs_x, rhs_y)?;
    Some(AffineFlow {
        a: [solved.0[0] as f32, solved.0[1] as f32, solved.0[2] as f32],
        b: [solved.1[0] as f32, solved.1[1] as f32, solved.1[2] as f32],
    })
}

fn fit_world_flow(flow: &FlowField, mask_grid: &[bool]) -> Option<AffineFlow> {
    fit_affine_cells(flow, mask_grid, None)
}

struct DeterministicRng(u64);
impl DeterministicRng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    fn index(&mut self, bound: usize) -> usize {
        (self.next() % bound.max(1) as u64) as usize
    }
}

#[derive(Clone, Copy)]
struct FlowTrack {
    model: AffineFlow,
    age: u32,
    missed: u32,
}

impl Default for FlowTrack {
    fn default() -> Self {
        Self {
            model: AffineFlow {
                a: [0.0; 3],
                b: [0.0; 3],
            },
            age: 0,
            missed: 0,
        }
    }
}

fn affine_flow_distance(left: &AffineFlow, right: &AffineFlow) -> f32 {
    let mut distance = 0.0f32;
    for index in 0..3 {
        distance += (left.a[index] - right.a[index]).abs();
        distance += (left.b[index] - right.b[index]).abs();
    }
    distance
}

fn blend_affine_flow(previous: &AffineFlow, observed: &AffineFlow, blend: f32) -> AffineFlow {
    let mut out = *observed;
    for index in 0..3 {
        out.a[index] = previous.a[index] * (1.0 - blend) + observed.a[index] * blend;
        out.b[index] = previous.b[index] * (1.0 - blend) + observed.b[index] * blend;
    }
    out
}

/// Temporal linking + occlusion coasting for the world-flow hypothesis bank.
/// Each observed model associates to the nearest unmatched existing track
/// within `FLOW_TRACK_LINK_PRIOR`; matched tracks blend toward the observation
/// (`FLOW_TRACK_BLEND_PRIOR`). Unmatched tracks coast for up to
/// `FLOW_TRACK_MAX_MISSED_PRIOR` occluded frames before retiring. New
/// observations start a new track. Deterministic, capped at two models.
fn link_world_flow_hypotheses(
    tracks: &mut Vec<FlowTrack>,
    observed: &[AffineFlow],
) -> Vec<AffineFlow> {
    let mut used = vec![false; tracks.len()];
    let mut matched_observed = vec![false; observed.len()];
    for (observation_index, model) in observed.iter().enumerate().take(2) {
        let mut best: Option<(usize, f32)> = None;
        for (track_index, track) in tracks.iter().enumerate() {
            if used[track_index] {
                continue;
            }
            let distance = affine_flow_distance(&track.model, model);
            if best.is_none_or(|(_, best_distance)| distance < best_distance) {
                best = Some((track_index, distance));
            }
        }
        if let Some((track_index, distance)) = best {
            if distance <= FLOW_TRACK_LINK_PRIOR {
                used[track_index] = true;
                matched_observed[observation_index] = true;
                let track = &mut tracks[track_index];
                track.model = blend_affine_flow(&track.model, model, FLOW_TRACK_BLEND_PRIOR);
                track.age = track.age.saturating_add(1);
                track.missed = 0;
            }
        }
    }
    for (track_index, track) in tracks.iter_mut().enumerate() {
        if !used[track_index] {
            track.missed = track.missed.saturating_add(1);
        }
    }
    for (observation_index, model) in observed.iter().enumerate().take(2) {
        if !matched_observed[observation_index] && tracks.len() < FLOW_MODEL_MAX {
            tracks.push(FlowTrack {
                model: *model,
                age: 1,
                missed: 0,
            });
        }
    }
    tracks.retain(|track| track.missed <= FLOW_TRACK_MAX_MISSED_PRIOR);
    tracks.truncate(FLOW_MODEL_MAX);
    tracks.iter().map(|track| track.model).collect()
}

#[derive(Clone, Copy, Debug)]
struct HomographyFlow {
    h: [f64; 8],
}

impl HomographyFlow {
    fn predict(&self, nx: f32, ny: f32) -> Option<(f32, f32)> {
        let x = nx as f64;
        let y = ny as f64;
        let denom = self.h[6] * x + self.h[7] * y + 1.0;
        if denom.abs() < 1.0e-9 {
            return None;
        }
        Some((
            ((self.h[0] * x + self.h[1] * y + self.h[2]) / denom) as f32 - nx,
            ((self.h[3] * x + self.h[4] * y + self.h[5]) / denom) as f32 - ny,
        ))
    }
}

fn solve_linear_n(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for column in 0..n {
        let mut pivot = column;
        for row in (column + 1)..n {
            if a[row][column].abs() > a[pivot][column].abs() {
                pivot = row;
            }
        }
        if a[pivot][column].abs() < 1.0e-12 {
            return None;
        }
        a.swap(column, pivot);
        b.swap(column, pivot);
        let diag = a[column][column];
        for j in column..n {
            a[column][j] /= diag;
        }
        b[column] /= diag;
        for row in 0..n {
            if row == column {
                continue;
            }
            let factor = a[row][column];
            if factor == 0.0 {
                continue;
            }
            for j in column..n {
                a[row][j] -= factor * a[column][j];
            }
            b[row] -= factor * b[column];
        }
    }
    Some(b)
}

/// Rotation/homography world-flow family: fit a projective cell-to-cell map
/// from the measured per-cell flow (projective motion of a planar/rotating
/// environment is not affine). Returns `None` when fewer than four valid
/// background cells exist or the system is degenerate.
fn fit_homography_flow(flow: &FlowField, mask_grid: &[bool]) -> Option<HomographyFlow> {
    let mut normal = vec![vec![0.0f64; 8]; 8];
    let mut rhs = vec![0.0f64; 8];
    let mut count = 0usize;
    for cell in 0..flow.dx.len() {
        if mask_grid.get(cell).copied().unwrap_or(true) || !flow.valid[cell] {
            continue;
        }
        let x = ((cell % flow.width) as f64 + 0.5) / flow.width as f64;
        let y = ((cell / flow.width) as f64 + 0.5) / flow.height as f64;
        let u = x + flow.dx[cell] as f64;
        let v = y + flow.dy[cell] as f64;
        let row_u = [x, y, 1.0, 0.0, 0.0, 0.0, -x * u, -y * u];
        let row_v = [0.0, 0.0, 0.0, x, y, 1.0, -x * v, -y * v];
        for i in 0..8 {
            rhs[i] += row_u[i] * u + row_v[i] * v;
            for j in 0..8 {
                normal[i][j] += row_u[i] * row_u[j] + row_v[i] * row_v[j];
            }
        }
        count += 1;
    }
    if count < 4 {
        return None;
    }
    let h = solve_linear_n(normal, rhs)?;
    let mut out = [0.0f64; 8];
    out.copy_from_slice(&h);
    Some(HomographyFlow { h: out })
}

#[derive(Clone, Copy, Debug)]
struct DepthAwareFlow {
    a: [f64; 4],
    b: [f64; 4],
}

impl DepthAwareFlow {
    fn predict(&self, nx: f32, ny: f32, disparity: f32) -> (f32, f32) {
        let x = nx as f64;
        let y = ny as f64;
        let d = disparity as f64;
        let px = self.a[0] + self.a[1] * x + self.a[2] * y + self.a[3] * d;
        let py = self.b[0] + self.b[1] * x + self.b[2] * y + self.b[3] * d;
        (px as f32, py as f32)
    }
}

/// Depth-aware world-flow family: flow = affine(cell) + disparity coefficient
/// where disparity = median_depth / depth - 1 (camera translation parallax).
/// Returns `None` when depth is unavailable or fewer than four valid cells.
fn fit_depth_aware_flow(
    flow: &FlowField,
    mask_grid: &[bool],
    depth_grid: &[f32],
    median_depth: f32,
) -> Option<DepthAwareFlow> {
    if !median_depth.is_finite() || median_depth <= 0.0 {
        return None;
    }
    let mut normal = vec![vec![0.0f64; 4]; 4];
    let mut rhs_x = vec![0.0f64; 4];
    let mut rhs_y = vec![0.0f64; 4];
    let mut count = 0usize;
    for cell in 0..flow.dx.len() {
        if mask_grid.get(cell).copied().unwrap_or(true) || !flow.valid[cell] {
            continue;
        }
        let z = depth_grid.get(cell).copied().unwrap_or(0.0);
        if !z.is_finite() || z <= 0.05 {
            continue;
        }
        let x = ((cell % flow.width) as f64 + 0.5) / flow.width as f64;
        let y = ((cell / flow.width) as f64 + 0.5) / flow.height as f64;
        let d = (median_depth as f64 / z as f64) - 1.0;
        let basis = [1.0, x, y, d];
        for i in 0..4 {
            for j in 0..4 {
                normal[i][j] += basis[i] * basis[j];
            }
            rhs_x[i] += basis[i] * flow.dx[cell] as f64;
            rhs_y[i] += basis[i] * flow.dy[cell] as f64;
        }
        count += 1;
    }
    if count < 4 {
        return None;
    }
    let ax = solve_linear_n(normal.clone(), rhs_x)?;
    let by = solve_linear_n(normal, rhs_y)?;
    let mut a = [0.0f64; 4];
    let mut b = [0.0f64; 4];
    a.copy_from_slice(&ax);
    b.copy_from_slice(&by);
    Some(DepthAwareFlow { a, b })
}

fn blend_homography(previous: &HomographyFlow, observed: &HomographyFlow, blend: f32) -> HomographyFlow {
    let mut out = *observed;
    for index in 0..8 {
        out.h[index] = previous.h[index] * (1.0 - blend) as f64
            + observed.h[index] * blend as f64;
    }
    out
}

fn blend_depth_aware(previous: &DepthAwareFlow, observed: &DepthAwareFlow, blend: f32) -> DepthAwareFlow {
    let mut out = *observed;
    for index in 0..4 {
        out.a[index] = previous.a[index] * (1.0 - blend) as f64
            + observed.a[index] * blend as f64;
        out.b[index] = previous.b[index] * (1.0 - blend) as f64
            + observed.b[index] * blend as f64;
    }
    out
}

fn link_homography_track(
    track: &mut Option<(HomographyFlow, u32)>,
    observed: Option<HomographyFlow>,
) -> Option<HomographyFlow> {
    let previous = track.take();
    match (previous, observed) {
        (Some((mut model, _)), Some(obs)) => {
            model = blend_homography(&model, &obs, FLOW_TRACK_BLEND_PRIOR);
            *track = Some((model, 0));
            Some(model)
        }
        (Some((model, missed)), None) => {
            let missed = missed + 1;
            if missed <= FLOW_TRACK_MAX_MISSED_PRIOR {
                *track = Some((model, missed));
                Some(model)
            } else {
                None
            }
        }
        (None, Some(obs)) => {
            *track = Some((obs, 0));
            Some(obs)
        }
        (None, None) => None,
    }
}

fn link_depth_track(
    track: &mut Option<(DepthAwareFlow, u32)>,
    observed: Option<DepthAwareFlow>,
) -> Option<DepthAwareFlow> {
    let previous = track.take();
    match (previous, observed) {
        (Some((mut model, _)), Some(obs)) => {
            model = blend_depth_aware(&model, &obs, FLOW_TRACK_BLEND_PRIOR);
            *track = Some((model, 0));
            Some(model)
        }
        (Some((model, missed)), None) => {
            let missed = missed + 1;
            if missed <= FLOW_TRACK_MAX_MISSED_PRIOR {
                *track = Some((model, missed));
                Some(model)
            } else {
                None
            }
        }
        (None, Some(obs)) => {
            *track = Some((obs, 0));
            Some(obs)
        }
        (None, None) => None,
    }
}

/// Multi-model world-flow hypothesis selection by deterministic MLESAC
/// scoring followed by T-Linkage preference clustering. Minimal affine
/// hypotheses are sampled from valid background cells, scored by a Gaussian+
/// outlier mixture log-likelihood, clustered by Jaccard distance of their
/// residual preference sets, and refit by least squares on each cluster's
/// inliers. Deduplicated and capped at `FLOW_MODEL_MAX` models.
fn fit_world_flow_hypotheses(flow: &FlowField, mask_grid: &[bool]) -> Vec<AffineFlow> {
    let valid_cells: Vec<usize> = (0..flow.dx.len())
        .filter(|cell| {
            !mask_grid.get(*cell).copied().unwrap_or(true)
                && flow.valid[*cell]
                && flow.dx[*cell].is_finite()
                && flow.dy[*cell].is_finite()
        })
        .collect();
    if valid_cells.len() < 3 {
        return Vec::new();
    }
    let sigma = FLOW_MLESAC_SIGMA_CELLS.max(1.0e-4);
    let outlier_density = 1.0 / ((2.0 * flow.radius.max(1.0) + 1.0).powi(2));
    let pi = FLOW_MLESAC_INLIER_MIX.clamp(0.05, 0.99);
    let norm = 1.0 / (sigma * (2.0 * std::f32::consts::PI).sqrt());
    let score = |model: &AffineFlow| -> f32 {
        let mut ll = 0.0f64;
        for &cell in &valid_cells {
            let nx = (cell % flow.width) as f32 / flow.width as f32;
            let ny = (cell / flow.width) as f32 / flow.height as f32;
            let px = model.a[0] + model.a[1] * nx + model.a[2] * ny;
            let py = model.b[0] + model.b[1] * nx + model.b[2] * ny;
            let rx = flow.dx[cell] - px;
            let ry = flow.dy[cell] - py;
            let r2 = rx * rx + ry * ry;
            let gaussian = (-0.5 * r2 / (sigma * sigma)).exp() * norm;
            let p = (pi * gaussian + (1.0 - pi) * outlier_density).max(1.0e-8);
            ll += p.ln() as f64;
        }
        ll as f32
    };
    let is_inlier = |model: &AffineFlow, cell: usize| -> bool {
        let nx = (cell % flow.width) as f32 / flow.width as f32;
        let ny = (cell / flow.width) as f32 / flow.height as f32;
        let px = model.a[0] + model.a[1] * nx + model.a[2] * ny;
        let py = model.b[0] + model.b[1] * nx + model.b[2] * ny;
        let rx = flow.dx[cell] - px;
        let ry = flow.dy[cell] - py;
        (rx * rx + ry * ry).sqrt() <= 2.5 * sigma
    };
    let mut candidates: Vec<(f32, AffineFlow)> = Vec::new();
    if let Some(model) = fit_world_flow(flow, mask_grid) {
        candidates.push((score(&model), model));
    }
    let mut rng = DeterministicRng(
        0x9e37_79b9_7f4a_7c15
            ^ ((flow.width as u64) << 32)
            ^ (valid_cells.len() as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9),
    );
    for _ in 0..160 {
        let i = valid_cells[rng.index(valid_cells.len())];
        let j = valid_cells[rng.index(valid_cells.len())];
        let k = valid_cells[rng.index(valid_cells.len())];
        if i == j || j == k || i == k {
            continue;
        }
        let sample = [i, j, k];
        if let Some(model) = fit_affine_cells(flow, mask_grid, Some(&sample)) {
            let ll = score(&model);
            if ll.is_finite() {
                candidates.push((ll, model));
            }
        }
    }
    if candidates.is_empty() {
        return Vec::new();
    }
    candidates.sort_by(|a, b| b.0.total_cmp(&a.0));
    // Keep distinct hypotheses only: near-identical candidates would create
    // dense preference bridges during agglomerative clustering.
    let mut distinct: Vec<(f32, AffineFlow)> = Vec::new();
    for candidate in candidates {
        if distinct
            .iter()
            .any(|(_, existing)| affine_flow_distance(existing, &candidate.1) < 0.05)
        {
            continue;
        }
        distinct.push(candidate);
        if distinct.len() >= FLOW_MODEL_CANDIDATES {
            break;
        }
    }
    let candidates = distinct;
    // Preference sets over valid cells (T-Linkage / J-Linkage incidence),
    // stored as bitsets so pairwise Jaccard distances are word-parallel on
    // real capture resolutions instead of quadratic in valid-cell count.
    let words = valid_cells.len().div_ceil(64);
    let preferences: Vec<Vec<u64>> = candidates
        .iter()
        .map(|(_, model)| {
            let mut bits = vec![0u64; words];
            for (index, cell) in valid_cells.iter().enumerate() {
                if is_inlier(model, *cell) {
                    bits[index / 64] |= 1u64 << (index % 64);
                }
            }
            bits
        })
        .collect();
    let preference_counts: Vec<usize> = preferences
        .iter()
        .map(|bits| bits.iter().map(|word| word.count_ones() as usize).sum())
        .collect();
    let distance = |a: usize, b: usize| -> f32 {
        let pa = &preferences[a];
        let pb = &preferences[b];
        let intersection: usize = pa
            .iter()
            .zip(pb)
            .map(|(x, y)| (*x & *y).count_ones() as usize)
            .sum();
        let union = preference_counts[a] + preference_counts[b] - intersection;
        if union == 0 {
            1.0
        } else {
            1.0 - intersection as f32 / union as f32
        }
    };
    // Agglomerative T-Linkage: merge nearest preference clusters until the
    // Jaccard threshold is exceeded.
    let mut clusters: Vec<Vec<usize>> = (0..candidates.len()).map(|i| vec![i]).collect();
    loop {
        let mut best: Option<(usize, usize, f32)> = None;
        for i in 0..clusters.len() {
            for j in (i + 1)..clusters.len() {
                // Complete-linkage distance: all cross-cluster preference
                // pairs must agree before merging, preventing a single mixed
                // affine bridge from chaining two independent world planes.
                let mut max_distance = 0.0f32;
                for &a in &clusters[i] {
                    for &b in &clusters[j] {
                        max_distance = max_distance.max(distance(a, b));
                    }
                }
                if best.is_none_or(|(_, _, best_distance)| max_distance < best_distance) {
                    best = Some((i, j, max_distance));
                }
            }
        }
        let Some((i, j, d)) = best else {
            break;
        };
        if d > FLOW_TLINKAGE_TAU {
            break;
        }
        let moved = clusters.remove(j);
        clusters[i].extend(moved);
    }
    let mut models: Vec<(usize, f32, AffineFlow)> = Vec::new();
    for cluster in clusters {
        // Representative candidate = best MLESAC likelihood in the cluster;
        // refit on its inlier subset (weighted by the same cells).
        let Some(&representative) = cluster.iter().max_by(|a, b| {
            candidates[**a]
                .0
                .total_cmp(&candidates[**b].0)
        }) else {
            continue;
        };
        let candidate = candidates[representative].1;
        let subset: Vec<usize> = valid_cells
            .iter()
            .copied()
            .filter(|cell| is_inlier(&candidate, *cell))
            .collect();
        if subset.len() < FLOW_MODEL_MIN_INLIERS {
            continue;
        }
        let Some(refit) = fit_affine_cells(flow, mask_grid, Some(&subset)) else {
            continue;
        };
        let support = valid_cells
            .iter()
            .filter(|cell| is_inlier(&refit, **cell))
            .count();
        if support < FLOW_MODEL_MIN_INLIERS {
            continue;
        }
        let ll = score(&refit);
        let mut duplicate = false;
        for (existing_support, existing_ll, existing) in models.iter_mut() {
            if affine_flow_distance(existing, &refit) < 0.05 {
                if support > *existing_support
                    || (support == *existing_support && ll > *existing_ll)
                {
                    *existing_support = support;
                    *existing_ll = ll;
                    *existing = refit;
                }
                duplicate = true;
                break;
            }
        }
        if !duplicate {
            models.push((support, ll, refit));
        }
    }
    models.sort_by(|a, b| {
        b.0.cmp(&a.0).then_with(|| b.1.total_cmp(&a.1))
    });
    let mut unique: Vec<AffineFlow> = Vec::new();
    for (_, _, model) in models {
        if unique
            .iter()
            .any(|existing| affine_flow_distance(existing, &model) < 0.05)
        {
            continue;
        }
        unique.push(model);
        if unique.len() >= FLOW_MODEL_MAX {
            break;
        }
    }
    unique
}

fn solve3(
    mut m: [[f64; 3]; 3],
    mut x: [f64; 3],
    mut y: [f64; 3],
) -> Option<([f64; 3], [f64; 3])> {
    for column in 0..3 {
        let mut pivot = column;
        for row in (column + 1)..3 {
            if m[row][column].abs() > m[pivot][column].abs() {
                pivot = row;
            }
        }
        if m[pivot][column].abs() < 1.0e-12 {
            return None;
        }
        if pivot != column {
            m.swap(column, pivot);
            x.swap(column, pivot);
            y.swap(column, pivot);
        }
        let diagonal = m[column][column];
        for j in column..3 {
            m[column][j] /= diagonal;
        }
        x[column] /= diagonal;
        y[column] /= diagonal;
        for row in 0..3 {
            if row == column {
                continue;
            }
            let factor = m[row][column];
            if factor == 0.0 {
                continue;
            }
            for j in column..3 {
                m[row][j] -= factor * m[column][j];
            }
            x[row] -= factor * x[column];
            y[row] -= factor * y[column];
        }
    }
    Some((x, y))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::evidence::DepthView;

    fn view(name: &str, position: [f32; 3], shift: usize) -> ObservedView {
        let width = 48u32;
        let height = 32u32;
        let mut rgb = Vec::with_capacity((width * height) as usize);
        let mut alpha = vec![255u8; (width * height) as usize];
        for y in 0..height as usize {
            for x in 0..width as usize {
                let v = ((x + y + shift) * 4 % 256) as u8;
                if y >= height as usize * 15 / 16 {
                    alpha[y * width as usize + x] = 0;
                    rgb.push([240, 240, 240]);
                } else {
                    rgb.push([v, (v / 2).wrapping_add(30), 200 - v / 2]);
                }
            }
        }
        ObservedView {
            name: name.into(),
            position,
            yaw: 0.0,
            pitch: 0.0,
            fov_deg: 70.0,
            roll: 0.0,
            width,
            height,
            rgb,
            alpha,
        }
    }

    fn depth() -> DepthView {
        let width = 48usize;
        let height = 32usize;
        let mut depth = Vec::with_capacity(width * height);
        for y in 0..height {
            for x in 0..width {
                depth.push(4.0 + 0.03 * x as f32 + 0.02 * y as f32);
            }
        }
        DepthView {
            width: width as u32,
            height: height as u32,
            depth,
        }
    }

    #[test]
    fn synthetic_observer_record_is_deterministic_and_summarizes_masks_flow() {
        let views = vec![
            view("a", [0.0, 1.6, 0.0], 0),
            view("b", [0.3, 1.6, 0.0], 2),
        ];
        let mut depths = BTreeMap::new();
        depths.insert("a".into(), depth());
        depths.insert("b".into(), depth());
        let options = ObserverOptions {
            capture: CaptureAssessOptions {
                max_points: 400,
                calibrate: false,
                ..CaptureAssessOptions::default()
            },
            fps: 10.0,
        };
        let record = observe_views(&views, &depths, &options).unwrap();
        assert_eq!(record.frames.len(), 2);
        assert_eq!(record.schema, rheo_dzog::observer::OBSERVER_SCHEMA);
        assert_eq!(record.frames[1].time_s, 0.1);
        assert!(record.mask_coverage.unwrap() > 0.0);
        assert!(record.frames[0].mask.as_ref().unwrap().bottom_share > 0.9);
        assert!(record.frames[1].flow.is_some());
        assert!(record.frames[1].attention.is_some());
        assert!(record.refusal.is_none(), "{:?}", record.refusal);
        let viewport = record
            .attachments
            .iter()
            .find(|attachment| attachment.id == VIEWPORT_ATTACHMENT_ID)
            .expect("stable screen mask becomes viewport attachment");
        assert!(viewport.relation.local_motor.is_none());
        assert!(viewport.pages.iter().any(|page| page.coverage > 0.0));
        assert!(viewport.pages.iter().any(|page| page.alpha.is_some_and(|alpha| alpha > 0.0)));
        assert!(viewport.pages.iter().any(|page| page.observed_page.is_some()));
        assert!(viewport.relation.viewport_transform[0] == 1.0);
        assert_eq!(record.layers.len(), 2);
        assert_eq!(viewport.support.planes.len(), 1);
        assert_eq!(viewport.support.materials.len(), 1);
        assert_eq!(viewport.support.bands.len(), 1);
        assert_eq!(viewport.support.features.len(), 1);
        assert_eq!(viewport.support.motors.len(), 1);
        viewport.validate().unwrap();
        let again = observe_views(&views, &depths, &options).unwrap();
        assert_eq!(record, again);
    }

    #[test]
    fn near_depth_masked_region_becomes_held_attachment() {
        let width = 48u32;
        let height = 32u32;
        let mut views = Vec::new();
        for (index, name) in ["a", "b"].into_iter().enumerate() {
            let mut rgb = Vec::new();
            let mut alpha = vec![255u8; (width * height) as usize];
            for y in 0..height as usize {
                for x in 0..width as usize {
                    let v = ((x + y + index * 3) * 5 % 256) as u8;
                    if (20..28).contains(&x) && (16..30).contains(&y) {
                        alpha[y * width as usize + x] = 0;
                    }
                    rgb.push([v, 40, 200 - v / 2]);
                }
            }
            views.push(ObservedView {
                name: name.into(),
                position: [index as f32 * 0.3, 1.6, 0.0],
                yaw: 0.0,
                pitch: 0.0,
                fov_deg: 70.0,
                roll: 0.0,
                width,
                height,
                rgb,
                alpha,
            });
        }
        let mut depth_view = depth();
        for y in 16..30 {
            for x in 20..28 {
                depth_view.depth[y * 48 + x] = 0.4;
            }
        }
        let mut depths = BTreeMap::new();
        depths.insert("a".into(), depth_view.clone());
        depths.insert("b".into(), depth_view);
        let options = ObserverOptions {
            capture: CaptureAssessOptions {
                max_points: 400,
                calibrate: false,
                ..CaptureAssessOptions::default()
            },
            fps: 10.0,
        };
        let record = observe_views(&views, &depths, &options).unwrap();
        let held = record
            .attachments
            .iter()
            .find(|attachment| attachment.id == HELD_ATTACHMENT_ID)
            .expect("near-depth masked region becomes held attachment");
        assert!(held.relation.local_motor.is_some());
        assert!(held.pages.iter().any(|page| page.coverage > 0.0));
        assert!(held.pages.iter().any(|page| page.bbox.is_some()));
        assert!(held.support.planes.len() == 1);
        assert!(held.support.materials.len() == 1);
        assert!(held.support.motors.len() == 1);
        assert_eq!(record.layers.len(), 2);
        let plane = &held.support.planes[0];
        assert!(plane.normal[2].abs() > 0.9, "flat held patch normal {:?}", plane.normal);
        assert!(plane.offset < -0.2 && plane.offset > -0.6, "offset {}", plane.offset);
        held.validate().unwrap();
    }

    #[test]
    fn held_support_plane_fits_measured_camera_local_depth() {
        let width = 48u32;
        let height = 32u32;
        let plane_normal_raw = [0.25f32, 0.18, 1.0];
        let plane_len = (plane_normal_raw[0] * plane_normal_raw[0]
            + plane_normal_raw[1] * plane_normal_raw[1]
            + plane_normal_raw[2] * plane_normal_raw[2])
            .sqrt();
        let plane_normal = [
            plane_normal_raw[0] / plane_len,
            plane_normal_raw[1] / plane_len,
            plane_normal_raw[2] / plane_len,
        ];
        let plane_distance = 0.45f32;
        let mut views = Vec::new();
        for (index, name) in ["a", "b"].into_iter().enumerate() {
            let mut rgb = Vec::new();
            let mut alpha = vec![255u8; (width * height) as usize];
            for y in 0..height as usize {
                for x in 0..width as usize {
                    let v = ((x + y + index * 3) * 5 % 256) as u8;
                    if (20..28).contains(&x) && (16..30).contains(&y) {
                        alpha[y * width as usize + x] = 0;
                    }
                    rgb.push([v, 40, 200 - v / 2]);
                }
            }
            views.push(ObservedView {
                name: name.into(),
                position: [index as f32 * 0.3, 1.6, 0.0],
                yaw: 0.0,
                pitch: 0.0,
                fov_deg: 70.0,
                roll: 0.0,
                width,
                height,
                rgb,
                alpha,
            });
        }
        let mut depths = BTreeMap::new();
        for view in &views {
            let mut depth_view = depth();
            for y in 16..30usize {
                for x in 20..28usize {
                    let ray = camera_ray_at(view, x as f32 + 0.5, y as f32 + 0.5);
                    let along = ray[0] * plane_normal[0]
                        + ray[1] * plane_normal[1]
                        + ray[2] * plane_normal[2];
                    depth_view.depth[y * 48 + x] = (plane_distance / along).clamp(0.2, 0.6);
                }
            }
            depths.insert(view.name.clone(), depth_view);
        }
        let options = ObserverOptions {
            capture: CaptureAssessOptions {
                max_points: 400,
                calibrate: false,
                ..CaptureAssessOptions::default()
            },
            fps: 10.0,
        };
        let record = observe_views(&views, &depths, &options).unwrap();
        let held = record
            .attachments
            .iter()
            .find(|attachment| attachment.id == HELD_ATTACHMENT_ID)
            .expect("slanted near-depth region becomes held attachment");
        let plane = &held.support.planes[0];
        let align = (plane.normal[0] * plane_normal[0]
            + plane.normal[1] * plane_normal[1]
            + plane.normal[2] * plane_normal[2])
            .abs();
        assert!(align > 0.95, "normal {:?} vs {:?}", plane.normal, plane_normal);
        assert!(
            (plane.offset + plane_distance).abs() < 0.03,
            "offset {} vs {}",
            plane.offset,
            -plane_distance
        );
    }

    fn test_options() -> ObserverOptions {
        ObserverOptions {
            capture: CaptureAssessOptions {
                max_points: 400,
                calibrate: false,
                ..CaptureAssessOptions::default()
            },
            fps: 10.0,
        }
    }

    fn toggle_fixture(
        hud: bool,
        weapon: bool,
        near_weapon: bool,
    ) -> (Vec<ObservedView>, BTreeMap<String, DepthView>) {
        let width = 48u32;
        let height = 32u32;
        let mut views = Vec::new();
        let mut depth_view = depth();
        for (index, name) in ["a", "b"].into_iter().enumerate() {
            let shift = index * 2;
            let mut rgb = Vec::with_capacity((width * height) as usize);
            let mut alpha = vec![255u8; (width * height) as usize];
            for y in 0..height as usize {
                for x in 0..width as usize {
                    let v = ((x + y + shift) * 4 % 256) as u8;
                    let in_hud = hud && y >= 30;
                    let in_weapon = weapon && (20..28).contains(&x) && (16..30).contains(&y);
                    if in_hud {
                        alpha[y * width as usize + x] = 0;
                        rgb.push([240, 240, 240]);
                    } else if in_weapon {
                        alpha[y * width as usize + x] = 0;
                        rgb.push([v, 40, 200 - v / 2]);
                        if near_weapon {
                            depth_view.depth[y * 48 + x] = 0.4;
                        }
                    } else {
                        rgb.push([v, (v / 2).wrapping_add(30), 200 - v / 2]);
                    }
                }
            }
            views.push(ObservedView {
                name: name.into(),
                position: [index as f32 * 0.3, 1.6, 0.0],
                yaw: 0.0,
                pitch: 0.0,
                fov_deg: 70.0,
                roll: 0.0,
                width,
                height,
                rgb,
                alpha,
            });
        }
        let mut depths = BTreeMap::new();
        depths.insert("a".into(), depth_view.clone());
        depths.insert("b".into(), depth_view);
        (views, depths)
    }

    #[test]
    fn hud_toggle_counterfactual_isolates_viewport_support() {
        let options = test_options();
        let (on_views, on_depths) = toggle_fixture(true, false, false);
        let (off_views, off_depths) = toggle_fixture(false, false, false);
        let on = observe_views(&on_views, &on_depths, &options).unwrap();
        let off = observe_views(&off_views, &off_depths, &options).unwrap();
        assert!(on
            .attachments
            .iter()
            .any(|attachment| attachment.id == VIEWPORT_ATTACHMENT_ID));
        assert!(!off
            .attachments
            .iter()
            .any(|attachment| attachment.id == VIEWPORT_ATTACHMENT_ID));
        assert!(on.layers[0].coverage[LAYER_VIEWPORT as usize] > 0.0);
        assert_eq!(off.layers[0].coverage[LAYER_VIEWPORT as usize], 0.0);
        assert!((off.layers[0].coverage[LAYER_WORLD_STATIC as usize] - 1.0).abs() < 1.0e-6);
        assert!(on.layers[0].coverage[LAYER_WORLD_STATIC as usize] < 1.0);
        assert_eq!(on.layers.len(), off.layers.len());
    }

    #[test]
    fn weapon_counterfactual_isolates_held_support() {
        let options = test_options();
        let (near_views, near_depths) = toggle_fixture(false, true, true);
        let (far_views, far_depths) = toggle_fixture(false, true, false);
        let near = observe_views(&near_views, &near_depths, &options).unwrap();
        let far = observe_views(&far_views, &far_depths, &options).unwrap();
        assert!(near
            .attachments
            .iter()
            .any(|attachment| attachment.id == HELD_ATTACHMENT_ID));
        assert!(!far
            .attachments
            .iter()
            .any(|attachment| attachment.id == HELD_ATTACHMENT_ID));
        assert!(near.layers[0].coverage[LAYER_HELD as usize] > 0.0);
        assert_eq!(far.layers[0].coverage[LAYER_HELD as usize], 0.0);
        assert!(
            (near.layers[0].coverage[LAYER_WORLD_STATIC as usize]
                - far.layers[0].coverage[LAYER_WORLD_STATIC as usize])
                .abs()
                < 1.0e-6
        );
    }

    #[test]
    fn layered_masks_and_support_have_provenance_and_no_world_leakage() {
        let options = test_options();
        let (views, depths) = toggle_fixture(true, true, true);
        let record = observe_views(&views, &depths, &options).unwrap();
        assert_eq!(record.layers.len(), views.len());
        for (frame_index, layer) in record.layers.iter().enumerate() {
            layer.validate().unwrap();
            let sum: f32 = layer.coverage.iter().sum();
            assert!((sum - 1.0).abs() < 1.0e-5);
            let view = &views[frame_index];
            let width = view.width as usize;
            let height = view.height as usize;
            assert_eq!(layer.width, width);
            assert_eq!(layer.height, height);
            assert_eq!(layer.occlusion.len(), width * height);
            for y in 0..height {
                for x in 0..width {
                    let cell = y * width + x;
                    let masked = view.alpha[cell] < 128;
                    assert_eq!(
                        layer.occlusion[cell],
                        class_occlusion_order(layer.class[cell])
                    );
                    if masked {
                        assert_ne!(layer.class[cell], LAYER_WORLD_STATIC);
                        if layer.class[cell] == LAYER_UNKNOWN {
                            assert_eq!(layer.provenance[cell], LAYER_ORIGIN_UNKNOWN);
                        } else {
                            assert_eq!(layer.provenance[cell], LAYER_ORIGIN_INFERRED);
                            assert!(
                                layer.occlusion[cell]
                                    < class_occlusion_order(LAYER_WORLD_STATIC)
                            );
                        }
                    } else {
                        assert_eq!(layer.class[cell], LAYER_WORLD_STATIC);
                        assert_eq!(layer.provenance[cell], LAYER_ORIGIN_OBSERVED);
                    }
                }
            }
        }
        for attachment in &record.attachments {
            attachment.validate().unwrap();
            assert!(!attachment.support.planes.is_empty());
            assert!(!attachment.support.materials.is_empty());
            assert!(!attachment.support.bands.is_empty());
            assert!(!attachment.support.features.is_empty());
            assert!(!attachment.support.motors.is_empty());
            let class_code = if attachment.id == VIEWPORT_ATTACHMENT_ID {
                LAYER_VIEWPORT
            } else {
                LAYER_HELD
            };
            for (frame_index, page) in attachment.pages.iter().enumerate() {
                let expected = record.layers[frame_index].coverage[class_code as usize];
                assert!((page.coverage - expected).abs() < 1.0e-5);
                if page.coverage > 0.0 {
                    let page_ref = page.observed_page.as_ref().expect("observed page carrier");
                    assert_eq!(page_ref.view_index as usize, frame_index);
                    assert!(page.alpha.is_some());
                }
            }
        }
    }

    #[test]
    fn observer_holdout_calibrates_page_cues_and_counts_leaks() {
        let (views, depths) = toggle_fixture(true, true, true);
        let record = observe_views(&views, &depths, &test_options()).unwrap();
        let report = rheo_dzog::observer::evaluate_observer_holdout(&record, 1).unwrap();
        assert_eq!(report.train_frames, 1);
        assert_eq!(report.heldout_frames, 1);
        assert!(report.confidence_threshold.is_finite());
        assert!(report.alpha_threshold.is_finite());
        assert!((0.0..=1.0).contains(&report.heldout_precision));
        assert!((0.0..=1.0).contains(&report.heldout_recall));
        assert_eq!(report.heldout_world_leaks, 0);
        assert_eq!(report.heldout_page_leaks, 0);
        assert_eq!(report.heldout_provenance_mismatches, 0);
        assert_eq!(report.heldout_occlusion_mismatches, 0);
        // Deterministic repeat.
        let again = rheo_dzog::observer::evaluate_observer_holdout(&record, 1).unwrap();
        assert_eq!(report, again);
        // Tampered held-out frame must expose world-provenance and occlusion leaks.
        let mut tampered = record.clone();
        tampered.layers[1].provenance[0] = LAYER_ORIGIN_INFERRED;
        tampered.layers[1].occlusion[0] = (tampered.layers[1].occlusion[0] + 1) % 5;
        let leaked = rheo_dzog::observer::evaluate_observer_holdout(&tampered, 1).unwrap();
        assert!(leaked.heldout_world_leaks > 0);
        assert!(leaked.heldout_occlusion_mismatches > 0);
        // Split must leave at least one train and one held-out frame.
        assert!(rheo_dzog::observer::evaluate_observer_holdout(&record, 0).is_err());
        assert!(rheo_dzog::observer::evaluate_observer_holdout(&record, 2).is_err());
    }

    #[test]
    fn observer_holdout_multi_calibrates_across_clips_and_detects_tamper() {
        let (hv, hd) = toggle_fixture(true, true, true);
        let (wv, wd) = toggle_fixture(false, true, true);
        let options = test_options();
        let r1 = observe_views(&hv, &hd, &options).unwrap();
        let r2 = observe_views(&wv, &wd, &options).unwrap();
        let report = rheo_dzog::observer::evaluate_observer_holdout_multi(&[r1.clone(), r2.clone()], 0.5).unwrap();
        assert_eq!(report.train_frames, 2);
        assert_eq!(report.heldout_frames, 2);
        assert_eq!(report.heldout_world_leaks, 0);
        assert_eq!(report.heldout_page_leaks, 0);
        assert_eq!(report.heldout_provenance_mismatches, 0);
        assert_eq!(report.heldout_occlusion_mismatches, 0);
        let again = rheo_dzog::observer::evaluate_observer_holdout_multi(&[r1.clone(), r2.clone()], 0.5).unwrap();
        assert_eq!(report, again);
        let mut bad = r2;
        bad.layers[1].provenance[0] = LAYER_ORIGIN_INFERRED;
        let leaked = rheo_dzog::observer::evaluate_observer_holdout_multi(&[r1, bad], 0.5).unwrap();
        assert!(leaked.heldout_world_leaks > 0);
        assert!(rheo_dzog::observer::evaluate_observer_holdout_multi(&[], 0.5).is_err());
        assert!(rheo_dzog::observer::evaluate_observer_holdout_multi(&[], 1.0).is_err());
    }

    #[test]
    fn per_cell_flow_recovers_screen_translation_and_affine_world_model() {
        let width = 48usize;
        let height = 32usize;
        let make_grid = |shift: usize| {
            let mut values = Vec::with_capacity(width * height);
            let mut rgb = Vec::with_capacity(width * height);
            for y in 0..height {
                for x in 0..width {
                    let v = (((x + shift) * 7 + y * 3) % 256) as f32;
                    values.push(v);
                    rgb.push([v / 255.0, 0.5, 0.5]);
                }
            }
            LumaGrid {
                values,
                rgb,
                width,
                height,
                down: 1.0,
            }
        };
        let previous = make_grid(0);
        let current = make_grid(2);
        let flow = per_cell_flow(&previous, &current).expect("flow");
        let cell = (height / 2) * width + width / 2;
        assert!(flow.valid[cell]);
        assert!((flow.dx[cell].abs() - 2.0).abs() <= 1.0, "dx={}", flow.dx[cell]);
        let mask = vec![false; width * height];
        let model = fit_world_flow(&flow, &mask).expect("affine world model");
        let summary = flow_summary(&flow, 1.0);
        assert!(summary.mean_flow[0] != 0.0 || summary.mean_flow[1] != 0.0);
        assert!(model.a[0].is_finite() && model.b[0].is_finite());
    }

    #[test]
    fn fully_masked_views_refuse_world_claim() {
        let mut hidden = view("hidden", [0.0, 1.6, 0.0], 0);
        hidden.alpha.fill(0);
        let mut depths = BTreeMap::new();
        depths.insert("hidden".into(), depth());
        let options = ObserverOptions {
            capture: CaptureAssessOptions {
                max_points: 128,
                calibrate: false,
                ..CaptureAssessOptions::default()
            },
            fps: 10.0,
        };
        let record = observe_views(&[hidden], &depths, &options).unwrap();
        assert!(record.refusal.is_some());
        assert_eq!(record.coverage, 0.0);
    }
    #[test]
    fn flow_hypothesis_bank_keeps_two_world_planes() {
        let width = 8usize;
        let height = 8usize;
        let cells = width * height;
        let mut dx = vec![0.0f32; cells];
        let mut dy = vec![0.0f32; cells];
        for y in 0..height {
            for x in 0..width {
                let cell = y * width + x;
                dx[cell] = if x < width / 2 { 1.0 } else { 5.0 };
                dy[cell] = 0.0;
            }
        }
        let flow = FlowField {
            width,
            height,
            dx,
            dy,
            residual: vec![0.0; cells],
            valid: vec![true; cells],
            radius: 2.0,
        };
        let mask = vec![false; cells];
        let models = fit_world_flow_hypotheses(&flow, &mask);
        assert!(models.len() >= 2, "two independent flow planes must be kept");
        let left = 4 * width + 1;
        let right = 4 * width + 6;
        let nx = (left % width) as f32 / width as f32;
        let ny = (left / width) as f32 / height as f32;
        let left_min = models
            .iter()
            .map(|model| {
                let px = model.a[0] + model.a[1] * nx + model.a[2] * ny;
                (px - flow.dx[left]).abs()
            })
            .fold(f32::INFINITY, f32::min);
        let nx = (right % width) as f32 / width as f32;
        let ny = (right / width) as f32 / height as f32;
        let right_min = models
            .iter()
            .map(|model| {
                let px = model.a[0] + model.a[1] * nx + model.a[2] * ny;
                (px - flow.dx[right]).abs()
            })
            .fold(f32::INFINITY, f32::min);
        assert!(left_min < 0.15, "left plane residual {left_min}");
        assert!(right_min < 0.15, "right plane residual {right_min}");
        // A single uniform flow model collapses to one hypothesis.
        let single = FlowField {
            width,
            height,
            dx: vec![2.0; cells],
            dy: vec![0.0; cells],
            residual: vec![0.0; cells],
            valid: vec![true; cells],
            radius: 2.0,
        };
        assert_eq!(fit_world_flow_hypotheses(&single, &mask).len(), 1);
    }

    #[test]
    fn flow_hypothesis_bitsets_handle_multiword_capture_grids() {
        let width = 20usize;
        let height = 16usize;
        let cells = width * height;
        assert!(cells > 64 * 4, "exercise multiple 64-bit preference words");
        let mut dx = vec![0.0f32; cells];
        let mut dy = vec![0.0f32; cells];
        for y in 0..height {
            for x in 0..width {
                dx[y * width + x] = if x < width / 2 { 1.0 } else { 6.0 };
            }
        }
        let flow = FlowField {
            width,
            height,
            dx,
            dy,
            residual: vec![0.0; cells],
            valid: vec![true; cells],
            radius: 2.0,
        };
        let models = fit_world_flow_hypotheses(&flow, &vec![false; cells]);
        assert!(models.len() >= 2, "two planes must survive over >4 words");
        assert!(models.len() <= FLOW_MODEL_MAX);
        for (x, expected) in [(3usize, 1.0f32), (17usize, 6.0f32)] {
            let cell = 8 * width + x;
            let nx = (cell % width) as f32 / width as f32;
            let ny = (cell / width) as f32 / height as f32;
            let best = models
                .iter()
                .map(|m| (m.a[0] + m.a[1] * nx + m.a[2] * ny - expected).abs())
                .fold(f32::INFINITY, f32::min);
            assert!(best < 0.2, "multiword model residual {best}");
        }
    }

    #[test]
    fn homography_flow_fits_projective_rotation_motion_field() {
        let width = 16usize;
        let height = 12usize;
        let cells = width * height;
        let h = [1.04f64, 0.03, 0.0, -0.02, 0.98, 0.0, 0.04, -0.03];
        let mut dx = vec![0.0f32; cells];
        let mut dy = vec![0.0f32; cells];
        for y in 0..height {
            for x in 0..width {
                let nx = (x as f64 + 0.5) / width as f64;
                let ny = (y as f64 + 0.5) / height as f64;
                let denom = h[6] * nx + h[7] * ny + 1.0;
                let u = (h[0] * nx + h[1] * ny + h[2]) / denom;
                let v = (h[3] * nx + h[4] * ny + h[5]) / denom;
                let cell = y * width + x;
                dx[cell] = (u - nx) as f32;
                dy[cell] = (v - ny) as f32;
            }
        }
        let flow = FlowField {
            width,
            height,
            dx,
            dy,
            residual: vec![0.0; cells],
            valid: vec![true; cells],
            radius: 2.0,
        };
        let mask = vec![false; cells];
        let model = fit_homography_flow(&flow, &mask).expect("homography fit");
        let mut max_residual = 0.0f32;
        for y in 0..height {
            for x in 0..width {
                let nx = (x as f32 + 0.5) / width as f32;
                let ny = (y as f32 + 0.5) / height as f32;
                let (px, py) = model.predict(nx, ny).unwrap();
                let cell = y * width + x;
                max_residual = max_residual.max(
                    ((px - flow.dx[cell]).powi(2) + (py - flow.dy[cell]).powi(2)).sqrt(),
                );
            }
        }
        assert!(max_residual < 1.0e-3, "homography residual {max_residual}");
        assert!(fit_homography_flow(&flow, &vec![true; cells]).is_none());
    }

    #[test]
    fn depth_aware_flow_fits_translation_parallax_field() {
        let width = 12usize;
        let height = 10usize;
        let cells = width * height;
        let median = 4.0f32;
        let mut depths = Vec::with_capacity(cells);
        let mut dx = vec![0.0f32; cells];
        let mut dy = vec![0.0f32; cells];
        let truth = DepthAwareFlow {
            a: [0.02, 0.01, -0.005, 0.08],
            b: [-0.01, 0.004, 0.015, -0.05],
        };
        for y in 0..height {
            for x in 0..width {
                let cell = y * width + x;
                let z = 2.0 + (x + y) as f32 * 0.15;
                depths.push(z);
                let nx = (x as f32 + 0.5) / width as f32;
                let ny = (y as f32 + 0.5) / height as f32;
                let d = median / z - 1.0;
                let (px, py) = truth.predict(nx, ny, d);
                dx[cell] = px;
                dy[cell] = py;
            }
        }
        let flow = FlowField {
            width,
            height,
            dx,
            dy,
            residual: vec![0.0; cells],
            valid: vec![true; cells],
            radius: 2.0,
        };
        let mask = vec![false; cells];
        let model = fit_depth_aware_flow(&flow, &mask, &depths, median).expect("depth flow");
        let mut max_residual = 0.0f32;
        for y in 0..height {
            for x in 0..width {
                let cell = y * width + x;
                let nx = (x as f32 + 0.5) / width as f32;
                let ny = (y as f32 + 0.5) / height as f32;
                let d = median / depths[cell] - 1.0;
                let (px, py) = model.predict(nx, ny, d);
                max_residual = max_residual.max(
                    ((px - flow.dx[cell]).powi(2) + (py - flow.dy[cell]).powi(2)).sqrt(),
                );
            }
        }
        assert!(max_residual < 1.0e-3, "depth flow residual {max_residual}");
        assert!(fit_depth_aware_flow(&flow, &vec![true; cells], &depths, median).is_none());
        assert!(fit_depth_aware_flow(&flow, &mask, &depths, 0.0).is_none());
    }

    #[test]
    fn temporal_homography_and_depth_tracks_blend_and_coast() {
        let h1 = HomographyFlow { h: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0] };
        let h2 = HomographyFlow { h: [1.1, 0.02, 0.01, -0.01, 1.05, 0.02, 0.01, -0.02] };
        let mut track = None;
        let first = link_homography_track(&mut track, Some(h1)).unwrap();
        assert_eq!(first.h, h1.h);
        let blended = link_homography_track(&mut track, Some(h2)).unwrap();
        assert!((blended.h[0] - (0.65 * 1.0 + 0.35 * 1.1)).abs() < 1.0e-6);
        // Coasts for two missing frames, retires on third.
        assert!(link_homography_track(&mut track, None).is_some());
        assert!(link_homography_track(&mut track, None).is_some());
        assert!(link_homography_track(&mut track, None).is_none());
        assert!(track.is_none());

        let d1 = DepthAwareFlow { a: [0.0; 4], b: [0.0; 4] };
        let d2 = DepthAwareFlow { a: [1.0, 0.2, 0.1, 0.4], b: [-1.0, 0.1, 0.3, -0.2] };
        let mut dtrack = None;
        assert!(link_depth_track(&mut dtrack, Some(d1)).is_some());
        let dblend = link_depth_track(&mut dtrack, Some(d2)).unwrap();
        assert!((dblend.a[0] - 0.35).abs() < 1.0e-6);
        assert!(link_depth_track(&mut dtrack, None).is_some());
        assert!(link_depth_track(&mut dtrack, None).is_some());
        assert!(link_depth_track(&mut dtrack, None).is_none());
    }

    #[test]
    fn temporal_flow_tracker_links_models_and_coasts_occlusion() {
        let model_a = AffineFlow {
            a: [1.0, 0.1, 0.0],
            b: [0.0, 0.0, 0.1],
        };
        let model_b = AffineFlow {
            a: [4.0, -0.2, 0.0],
            b: [0.2, 0.0, -0.1],
        };
        let mut tracks = Vec::new();
        let first = link_world_flow_hypotheses(&mut tracks, &[model_a, model_b]);
        assert_eq!(first.len(), 2);
        let jittered_a = AffineFlow {
            a: [1.05, 0.12, 0.01],
            b: [0.01, -0.01, 0.11],
        };
        let jittered_b = AffineFlow {
            a: [3.95, -0.18, 0.01],
            b: [0.21, 0.01, -0.11],
        };
        let second = link_world_flow_hypotheses(&mut tracks, &[jittered_b, jittered_a]);
        assert_eq!(second.len(), 2);
        let min_a = second
            .iter()
            .map(|model| affine_flow_distance(model, &jittered_a))
            .fold(f32::INFINITY, f32::min);
        let min_b = second
            .iter()
            .map(|model| affine_flow_distance(model, &jittered_b))
            .fold(f32::INFINITY, f32::min);
        assert!(
            min_a < 0.10 && min_b < 0.10,
            "tracks must blend toward observations: {min_a}, {min_b}"
        );
        let only_a = link_world_flow_hypotheses(&mut tracks, &[jittered_a]);
        assert_eq!(only_a.len(), 2, "occluded model coasts one frame");
        let still_a = link_world_flow_hypotheses(&mut tracks, &[jittered_a]);
        assert_eq!(still_a.len(), 2, "occluded model coasts second frame");
        let retired = link_world_flow_hypotheses(&mut tracks, &[jittered_a]);
        assert_eq!(retired.len(), 1, "occluded model retires after max missed");
        let unrelated = AffineFlow {
            a: [9.0, 4.0, -3.0],
            b: [6.0, 2.0, -2.0],
        };
        let replaced = link_world_flow_hypotheses(&mut tracks, &[unrelated]);
        assert!(replaced.len() <= FLOW_MODEL_MAX);
        assert!(
            replaced
                .iter()
                .any(|model| affine_flow_distance(model, &unrelated) < 1.0e-3)
        );
        assert!(tracks.len() <= FLOW_MODEL_MAX);
    }

    #[test]
    fn shape_text_cues_and_boundary_matte_are_band_limited_and_deterministic() {
        let width = 5usize;
        let height = 5usize;
        let flat = LumaGrid {
            values: vec![120.0; width * height],
            rgb: vec![[0.5; 3]; width * height],
            width,
            height,
            down: 1.0,
        };
        let mut checker_vals = vec![0.0; width * height];
        for y in 0..height {
            for x in 0..width {
                checker_vals[y * width + x] = if (x + y) % 2 == 0 { 20.0 } else { 240.0 };
            }
        }
        let checker = LumaGrid {
            values: checker_vals,
            rgb: vec![[0.5; 3]; width * height],
            width,
            height,
            down: 1.0,
        };
        let ramp = LumaGrid {
            values: (0..width * height)
                .map(|index| (index % width) as f32 * 60.0)
                .collect(),
            rgb: vec![[0.5; 3]; width * height],
            width,
            height,
            down: 1.0,
        };
        let cell = 2 * width + 2;
        let (flat_shape, flat_text) = shape_text_cues(&flat, cell);
        let (chk_shape, _chk_text) = shape_text_cues(&checker, cell);
        let (ramp_shape, ramp_text) = shape_text_cues(&ramp, cell);
        let (_, chk_text) = shape_text_cues(&checker, cell);
        assert_eq!(flat_shape, 0.0);
        assert_eq!(flat_text, 0.0);
        assert!(chk_text > 0.5, "checker text/stroke cue");
        assert!(ramp_shape > 0.5, "ramp edge/shape cue");
        assert!(ramp_text.is_finite() && chk_shape.is_finite());

        let mut mask = vec![false; width * height];
        for y in 1..4 {
            for x in 1..4 {
                mask[y * width + x] = true;
            }
        }
        let alpha: Vec<f32> = mask.iter().map(|inside| if *inside { 1.0 } else { 0.0 }).collect();
        let refined = refine_matte_boundary(&alpha, &mask, width, height);
        assert_eq!(refined[cell], 1.0, "interior matte is untouched");
        let edge = width + 2; // top-middle of the 3x3 mask
        assert!(refined[edge] < 1.0 && refined[edge] > 0.0, "edge refines");
        assert_eq!(refined[0], 0.0, "world cells are untouched");
        assert_eq!(refined, refine_matte_boundary(&alpha, &mask, width, height));
    }
}
