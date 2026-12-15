//! Bundle adapter for the deterministic observer record.
//!
//! Reads OBSV/DNSV evidence like the enfolder, converts the observed alpha
//! channel into observer/HUD mask summaries, computes a coarse optical-motion
//! and attention summary from the observed frames, and stamps the unified
//! capture model and PGA camera motors into `rheo_dzog::observer`.

use std::collections::BTreeMap;

use rheo_dzog::observer::{
    AttachmentPage, AttachmentRelation, AttachmentSupport, HELD_ATTACHMENT_ID,
    ObserverAttachment, ObserverFrameInput, ObserverMaskSummary, ObserverMotionSummary,
    ObserverRecord, VIEWPORT_ATTACHMENT_ID, build_observer_record,
};

use crate::calibrate::{bundle_depth_scale, calibrate_and_apply, scale_depth_views};
use crate::capture::{
    CaptureAssessOptions, assess_views, capture_view,
};
use crate::evidence::{DepthView, ObservedView, parse_dnsv, parse_obsv};

/// Named prior: screen-fixed HUD cells with temporal luma standard deviation
/// at or below this (0..255 luma) are viewport candidates.
pub const SCREEN_STABILITY_LUMA_STD: f32 = 8.0;
/// Named prior: masked depth below this fraction of the observed scene median
/// depth is a near-depth held-item candidate.
pub const HELD_NEAR_DEPTH_RATIO: f32 = 0.55;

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
    let mut depth_grids: Vec<Option<Vec<f32>>> = Vec::with_capacity(views.len());
    let mut depth_medians: Vec<Option<f32>> = Vec::with_capacity(views.len());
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
        let flow = previous_luma
            .as_ref()
            .and_then(|previous| coarse_motion(previous, &grid));
        let mask_grid = downsample_mask(&mask_bits, width, height, grid.down.round() as usize);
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
        depth_grids.push(depth_grid);
        depth_medians.push(depth_median);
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
    let attachments = extract_attachments(
        &grids,
        &mask_grids,
        &depth_grids,
        &depth_medians,
        step_s,
    );
    record.with_attachments(attachments)
}

#[derive(Clone)]
struct LumaGrid {
    values: Vec<f32>,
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

fn extract_attachments(
    grids: &[LumaGrid],
    mask_grids: &[Vec<bool>],
    depth_grids: &[Option<Vec<f32>>],
    depth_medians: &[Option<f32>],
    step_s: f32,
) -> Vec<ObserverAttachment> {
    if grids.is_empty() {
        return Vec::new();
    }
    let width = grids[0].width;
    let height = grids[0].height;
    if grids
        .iter()
        .any(|grid| grid.width != width || grid.height != height)
    {
        return Vec::new();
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
    let mut any_viewport = false;
    let mut any_held = false;
    for frame in 0..frames {
        let mut viewport = vec![false; cells];
        let mut held = vec![false; cells];
        let mut viewport_conf = vec![0.0f32; cells];
        let mut held_conf = vec![0.0f32; cells];
        let median = depth_medians[frame];
        for cell in 0..cells {
            if !mask_grids[frame][cell] {
                continue;
            }
            if let (Some(depth_grid), Some(median)) = (&depth_grids[frame], median) {
                let value = depth_grid[cell];
                let threshold = median * HELD_NEAR_DEPTH_RATIO;
                if value > 0.05 && value < threshold {
                    held[cell] = true;
                    held_conf[cell] = (1.0 - value / threshold.max(1.0e-6)).clamp(0.0, 1.0);
                    continue;
                }
            }
            if masked_frames[cell] >= 2 && std_luma[cell] <= SCREEN_STABILITY_LUMA_STD {
                viewport[cell] = true;
                viewport_conf[cell] = (1.0 - std_luma[cell] / SCREEN_STABILITY_LUMA_STD).clamp(0.0, 1.0);
            }
        }
        let (vp_cov, vp_conf) = layer_stats(&viewport, &viewport_conf, cells as f32);
        let (hd_cov, hd_conf) = layer_stats(&held, &held_conf, cells as f32);
        any_viewport |= vp_cov > 0.0;
        any_held |= hd_cov > 0.0;
        let time_s = frame as f32 * step_s;
        viewport_pages.push(AttachmentPage {
            time_s,
            coverage: vp_cov,
            alpha: None,
            bbox: bbox_from_mask(&viewport, width, height),
            confidence: vp_conf,
            provenance: rheo_dzog::provenance::Origin::Inferred,
        });
        held_pages.push(AttachmentPage {
            time_s,
            coverage: hd_cov,
            alpha: None,
            bbox: bbox_from_mask(&held, width, height),
            confidence: hd_conf,
            provenance: rheo_dzog::provenance::Origin::Inferred,
        });
    }
    let mut attachments = Vec::new();
    if any_viewport {
        attachments.push(ObserverAttachment {
            id: VIEWPORT_ATTACHMENT_ID,
            relation: AttachmentRelation::fixed_viewport(),
            support: AttachmentSupport::default(),
            pages: viewport_pages,
            occlusion_order: 0.0,
            provenance: rheo_dzog::provenance::Origin::Inferred,
        });
    }
    if any_held {
        attachments.push(ObserverAttachment {
            id: HELD_ATTACHMENT_ID,
            relation: AttachmentRelation::camera_local(rheo_dzog::Pga3::identity()),
            support: AttachmentSupport::default(),
            pages: held_pages,
            occlusion_order: 1.0,
            provenance: rheo_dzog::provenance::Origin::Inferred,
        });
    }
    attachments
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
    for oy in 0..out_height {
        for ox in 0..out_width {
            let x0 = ox * down;
            let y0 = oy * down;
            let x1 = (x0 + down).min(width);
            let y1 = (y0 + down).min(height);
            let mut sum = 0.0f32;
            let mut count = 0usize;
            for y in y0..y1 {
                for x in x0..x1 {
                    let p = rgb[y * width + x];
                    sum += 0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32;
                    count += 1;
                }
            }
            values.push(if count == 0 { 0.0 } else { sum / count as f32 });
        }
    }
    Ok(LumaGrid {
        values,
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

fn coarse_motion(previous: &LumaGrid, current: &LumaGrid) -> Option<ObserverMotionSummary> {
    if previous.width != current.width || previous.height != current.height {
        return None;
    }
    let w = current.width;
    let h = current.height;
    let block = (w.min(h) / 10).clamp(6, 16);
    let radius = (block / 2).clamp(2, 5);
    if w < block + 2 * radius + 1 || h < block + 2 * radius + 1 {
        return None;
    }
    let sample_step = (block / 6).max(1);
    let mut flows = Vec::new();
    let mut residual_sum = 0.0f64;
    let mut block_count = 0usize;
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
            flows.push(best_shift);
            residual_sum += (best / 255.0) as f64;
            block_count += 1;
            x0 += block;
        }
        y0 += block;
    }
    if block_count == 0 {
        return None;
    }
    let mean_x = flows.iter().map(|f| f.0 as f64).sum::<f64>() / block_count as f64;
    let mean_y = flows.iter().map(|f| f.1 as f64).sum::<f64>() / block_count as f64;
    let threshold = (radius as f64) * 0.5;
    let dynamic = flows
        .iter()
        .filter(|(dx, dy)| {
            let ex = *dx as f64 - mean_x;
            let ey = *dy as f64 - mean_y;
            ex * ex + ey * ey > threshold * threshold
        })
        .count();
    let residual = (residual_sum / block_count as f64) as f32;
    let confidence = (1.0 - residual).clamp(0.0, 1.0);
    Some(ObserverMotionSummary {
        mean_flow: [
            (mean_x * current.down as f64) as f32,
            (mean_y * current.down as f64) as f32,
        ],
        residual,
        dynamic_fraction: dynamic as f32 / block_count as f32,
        confidence,
    })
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
        assert!(viewport.relation.viewport_transform[0] == 1.0);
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
}
