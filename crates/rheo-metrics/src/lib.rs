//! Pure measurements for ECRS gates.
//!
//! These functions are diagnostics, never the product. A parity number can
//! certify a reconstruction; the progress contract (P0–P4) decides. The gate
//! report is deliberately small and provenance-aware.

use std::collections::BTreeMap;

use image::RgbImage;
use rheo_evidence::{Evidence, Split};
use serde::{Deserialize, Serialize};

/// Pixel colour MAE and a 2-px-tolerant edge IoU over `rows`.
pub fn frame_parity(render: &RgbImage, source: &RgbImage, rows: u32) -> (f64, f64) {
    let width = render.width().min(source.width());
    let rows = rows.min(render.height()).min(source.height());
    let mut error = 0.0f64;
    let mut count = 0usize;
    let mut a_edges = vec![false; (width * rows) as usize];
    let mut b_edges = vec![false; (width * rows) as usize];
    let luma = |image: &RgbImage, x: u32, y: u32| -> i32 {
        let p = image.get_pixel(x, y);
        (p[0] as i32 * 299 + p[1] as i32 * 587 + p[2] as i32 * 114) / 1000
    };
    for y in 0..rows {
        for x in 0..width {
            let a = render.get_pixel(x, y);
            let b = source.get_pixel(x, y);
            for channel in 0..3 {
                error += (a[channel] as i32 - b[channel] as i32).abs() as f64;
            }
            count += 3;
            if x == 0 || y == 0 || x + 1 >= width || y + 1 >= rows {
                continue;
            }
            let gx = (luma(render, x + 1, y) - luma(render, x - 1, y)).abs();
            let gy = (luma(render, x, y + 1) - luma(render, x, y - 1)).abs();
            let sx = (luma(source, x + 1, y) - luma(source, x - 1, y)).abs();
            let sy = (luma(source, x, y + 1) - luma(source, x, y - 1)).abs();
            if gx + gy > 24 {
                dilate(&mut a_edges, width, rows, x, y);
            }
            if sx + sy > 24 {
                dilate(&mut b_edges, width, rows, x, y);
            }
        }
    }
    let mae = if count == 0 {
        0.0
    } else {
        error / count as f64
    };
    let mut intersection = 0usize;
    let mut union = 0usize;
    for (a, b) in a_edges.iter().zip(b_edges.iter()) {
        intersection += (*a && *b) as usize;
        union += (*a || *b) as usize;
    }
    let edge = if union == 0 {
        1.0
    } else {
        intersection as f64 / union as f64
    };
    (mae, edge)
}

fn dilate(mask: &mut [bool], width: u32, rows: u32, x: u32, y: u32) {
    for dy in -2i32..=2 {
        for dx in -2i32..=2 {
            let (nx, ny) = (x as i32 + dx, y as i32 + dy);
            if nx >= 0 && ny >= 0 && nx < width as i32 && ny < rows as i32 {
                mask[ny as usize * width as usize + nx as usize] = true;
            }
        }
    }
}

/// Strong local differences between two frames, as `(area, bbox)` regions.
pub fn frame_diff_regions(
    render: &RgbImage,
    source: &RgbImage,
    rows: u32,
    threshold: i32,
    min_area: usize,
) -> Vec<(usize, [u32; 4])> {
    let width = render.width().min(source.width());
    let rows = rows.min(render.height()).min(source.height());
    let mut mask = vec![false; (width * rows) as usize];
    for y in 0..rows {
        for x in 0..width {
            let a = render.get_pixel(x, y);
            let b = source.get_pixel(x, y);
            let diff = (0..3)
                .map(|c| (a[c] as i32 - b[c] as i32).abs())
                .max()
                .unwrap_or(0);
            if diff > threshold {
                mask[y as usize * width as usize + x as usize] = true;
            }
        }
    }
    let mut seen = vec![false; mask.len()];
    let mut regions = Vec::new();
    for start in 0..mask.len() {
        if !mask[start] || seen[start] {
            continue;
        }
        let mut stack = vec![start];
        seen[start] = true;
        let mut area = 0usize;
        let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0u32, 0u32);
        while let Some(index) = stack.pop() {
            area += 1;
            let x = (index % width as usize) as u32;
            let y = (index / width as usize) as u32;
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
            for dy in -1i32..=1 {
                for dx in -1i32..=1 {
                    let (ny, nx) = (y as i32 + dy, x as i32 + dx);
                    if ny < 0 || nx < 0 || ny >= rows as i32 || nx >= width as i32 {
                        continue;
                    }
                    let next = ny as usize * width as usize + nx as usize;
                    if mask[next] && !seen[next] {
                        seen[next] = true;
                        stack.push(next);
                    }
                }
            }
        }
        if area >= min_area {
            regions.push((area, [x0, y0, x1, y1]));
        }
    }
    regions.sort_by(|a, b| b.0.cmp(&a.0));
    regions
}

/// Intersection-over-union of two boolean masks.
pub fn mask_iou(a: &[bool], b: &[bool]) -> f64 {
    let mut intersection = 0usize;
    let mut union = 0usize;
    for (a, b) in a.iter().zip(b.iter()) {
        intersection += (*a && *b) as usize;
        union += (*a || *b) as usize;
    }
    if union == 0 {
        1.0
    } else {
        intersection as f64 / union as f64
    }
}

/// Mean IoU across a labelled pair of masks; `(count, iou)`.
///
/// One pass builds a per-class intersection/union histogram, then the mean is
/// read in class order. The pre-rewrite form rescanned both masks once per
/// class (`O(classes * n)`); this is `O(n + classes)` and keeps the exact
/// summation order, so the floating-point result is bit-identical. A label
/// outside `0..classes` is ignored, as before.
pub fn mean_iou(a: &[u32], b: &[u32], classes: u32) -> (usize, f64) {
    let mut intersection = vec![0usize; classes as usize];
    let mut union = vec![0usize; classes as usize];
    for (left, right) in a.iter().zip(b.iter()) {
        if let Some(slot) = union.get_mut(*left as usize) {
            *slot += 1;
        }
        if right != left {
            if let Some(slot) = union.get_mut(*right as usize) {
                *slot += 1;
            }
        }
        if left == right {
            if let Some(slot) = intersection.get_mut(*left as usize) {
                *slot += 1;
            }
        }
    }
    let mut sum = 0.0;
    let mut used = 0;
    for class in 0..classes as usize {
        if union[class] > 0 {
            sum += intersection[class] as f64 / union[class] as f64;
            used += 1;
        }
    }
    (used, if used == 0 { 0.0 } else { sum / used as f64 })
}

/// Local 11×11 uniform-window SSIM map over grayscale values in `0..=255`.
pub fn ssim_map(source: &[f32], render: &[f32], width: usize, height: usize) -> Vec<f32> {
    let c1 = (0.01f32 * 255.0).powi(2);
    let c2 = (0.03f32 * 255.0).powi(2);
    let mu_a = box_mean(source, width, height, 5);
    let mu_b = box_mean(render, width, height, 5);
    let aa = box_mean(
        &source.iter().map(|value| value * value).collect::<Vec<_>>(),
        width,
        height,
        5,
    );
    let bb = box_mean(
        &render.iter().map(|value| value * value).collect::<Vec<_>>(),
        width,
        height,
        5,
    );
    let ab = box_mean(
        &source
            .iter()
            .zip(render.iter())
            .map(|(a, b)| a * b)
            .collect::<Vec<_>>(),
        width,
        height,
        5,
    );
    (0..width * height)
        .map(|pixel| {
            let a = mu_a[pixel];
            let b = mu_b[pixel];
            let va = (aa[pixel] - a * a).max(0.0);
            let vb = (bb[pixel] - b * b).max(0.0);
            let cov = ab[pixel] - a * b;
            let numerator = (2.0 * a * b + c1) * (2.0 * cov + c2);
            let denominator = (a * a + b * b + c1) * (va + vb + c2);
            numerator / denominator
        })
        .collect()
}

fn box_mean(values: &[f32], width: usize, height: usize, radius: usize) -> Vec<f32> {
    let mut integral = vec![0.0f64; (width + 1) * (height + 1)];
    for y in 0..height {
        let mut row = 0.0f64;
        for x in 0..width {
            row += values[y * width + x] as f64;
            integral[(y + 1) * (width + 1) + x + 1] = integral[y * (width + 1) + x + 1] + row;
        }
    }
    let mut output = vec![0.0f32; width * height];
    for y in 0..height {
        let y0 = y.saturating_sub(radius);
        let y1 = (y + radius + 1).min(height);
        for x in 0..width {
            let x0 = x.saturating_sub(radius);
            let x1 = (x + radius + 1).min(width);
            let total = integral[y1 * (width + 1) + x1]
                - integral[y0 * (width + 1) + x1]
                - integral[y1 * (width + 1) + x0]
                + integral[y0 * (width + 1) + x0];
            output[y * width + x] = (total / ((x1 - x0) * (y1 - y0)) as f64) as f32;
        }
    }
    output
}

/// Mean SSIM and MAE over the shared frame, using grayscale in `0..=255`.
pub fn ssim_mae(source: &RgbImage, render: &RgbImage, rows: u32) -> (f64, f64) {
    let width = source.width().min(render.width()) as usize;
    let height = rows.min(source.height()).min(render.height()) as usize;
    if width == 0 || height == 0 {
        return (0.0, 0.0);
    }
    let gray = |image: &RgbImage| {
        let mut values = Vec::with_capacity(width * height);
        for y in 0..height {
            for x in 0..width {
                let p = image.get_pixel(x as u32, y as u32);
                values.push(p[0] as f32 * 0.2126 + p[1] as f32 * 0.7152 + p[2] as f32 * 0.0722);
            }
        }
        values
    };
    let a = gray(source);
    let b = gray(render);
    let map = ssim_map(&a, &b, width, height);
    let ssim = map.iter().map(|value| *value as f64).sum::<f64>() / map.len() as f64;
    let mae = a
        .iter()
        .zip(b.iter())
        .map(|(a, b)| (*a as f64 - *b as f64).abs())
        .sum::<f64>()
        / a.len() as f64;
    (ssim, mae)
}

/// Held-out (or fit) reprojection statistics.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ReprojectionStats {
    pub count: usize,
    pub mean_px: f64,
    pub median_px: f64,
    pub p90_px: f64,
}

fn reprojection_errors(
    evidence: &Evidence,
    split: Split,
) -> Result<impl Iterator<Item = (&str, f64)>, String> {
    let intrinsics = evidence
        .intrinsics
        .ok_or("reprojection: evidence has no camera intrinsics")?;
    let cameras: BTreeMap<&str, &rheo_evidence::CameraPose> = evidence
        .cameras
        .iter()
        .map(|camera| (camera.name.as_str(), camera))
        .collect();
    let observations = evidence.points.iter().flat_map(|point| {
        point.observations.iter().map(move |observation| (point.xyz, observation))
    });
    Ok(observations.filter_map(move |(xyz, observation)| {
        let camera = cameras.get(observation.camera.as_str())?;
        if camera.split != split {
            return None;
        }
        let [u, v, _] = camera.project(intrinsics, xyz)?;
        let error = f64::from((u - observation.uv[0]).hypot(v - observation.uv[1]));
        error.is_finite().then_some((camera.name.as_str(), error))
    }))
}

/// Mean pixel residual and observation count per camera in the requested split.
pub fn camera_reprojection_means(
    evidence: &Evidence,
    split: Split,
) -> Result<BTreeMap<&str, (f64, usize)>, String> {
    let mut rows = BTreeMap::<_, (f64, usize)>::new();
    for (name, error) in reprojection_errors(evidence, split)? {
        let (sum, count) = rows.entry(name).or_default();
        *sum += error;
        *count += 1;
    }
    for (sum, count) in rows.values_mut() {
        *sum /= *count as f64;
    }
    Ok(rows)
}

/// Project every evidence observation through its camera and return the
/// reprojection error distribution for the requested split.
pub fn reprojection_stats(evidence: &Evidence, split: Split) -> Result<ReprojectionStats, String> {
    let mut errors: Vec<_> = reprojection_errors(evidence, split)?.map(|(_, error)| error).collect();
    if errors.is_empty() {
        return Err("reprojection: no observations for this split".into());
    }
    errors.sort_by(f64::total_cmp);
    let count = errors.len();
    let percentile = |fraction: f64| errors[((count - 1) as f64 * fraction).round() as usize];
    Ok(ReprojectionStats {
        count,
        mean_px: errors.iter().sum::<f64>() / count as f64,
        median_px: percentile(0.5),
        p90_px: percentile(0.9),
    })
}

/// Discrete normalized AUSE for `(uncertainty, error)` pairs. Each retained
/// fraction has equal weight. Ties use the expected curve over random tie
/// orders, so an uninformative ranking cannot benefit from input order.
/// Returns `None` when there is no nonzero error or no ranking to evaluate.
pub fn sparsification_error(samples: &[(f64, f64)]) -> Option<f64> {
    let n = samples.len();
    if n < 2 || samples.iter().any(|(u, e)| !u.is_finite() || !e.is_finite() || *e < 0.0) {
        return None;
    }
    let mean = samples.iter().map(|(_, error)| error).sum::<f64>() / n as f64;
    if mean == 0.0 {
        return None;
    }
    let mut ranked = samples.to_vec();
    ranked.sort_by(|a, b| a.0.total_cmp(&b.0));
    let expected_errors = ranked.chunk_by(|a, b| a.0 == b.0).flat_map(|group| {
        let mean = group.iter().map(|(_, error)| error).sum::<f64>() / group.len() as f64;
        std::iter::repeat_n(mean, group.len())
    });
    let mut oracle: Vec<_> = samples.iter().map(|(_, error)| *error).collect();
    oracle.sort_by(f64::total_cmp);
    let mut gap = 0.0;
    let area: f64 = expected_errors
        .zip(oracle)
        .enumerate()
        .map(|(i, (predicted, best))| {
            gap += predicted - best;
            gap / (i + 1) as f64
        })
        .sum();
    Some((area / (mean * n as f64)).max(0.0))
}

#[cfg(test)]
mod sparsification_tests {
    use super::sparsification_error;

    #[test]
    fn oracle_uniform_and_reversed_have_distinct_areas() {
        assert_eq!(sparsification_error(&[(1.0, 1.0), (2.0, 3.0)]), Some(0.0));
        assert_eq!(sparsification_error(&[(2.0, 1.0), (1.0, 3.0)]), Some(0.5));
        assert_eq!(sparsification_error(&[(1.0, 1.0), (1.0, 3.0)]), Some(0.25));
        assert_eq!(sparsification_error(&[(1.0, 3.0), (1.0, 1.0)]), Some(0.25));
    }

    #[test]
    fn scale_does_not_change_ranking_and_missing_signal_abstains() {
        let rows = [(3.0, 1.0), (1.0, 2.0), (2.0, 3.0)];
        let scaled = rows.map(|(u, e)| (u / 2.0, e));
        assert_eq!(sparsification_error(&rows), sparsification_error(&scaled));
        assert_eq!(sparsification_error(&rows[..1]), None);
        assert_eq!(sparsification_error(&[(0.0, 0.0), (1.0, 0.0)]), None);
        assert_eq!(sparsification_error(&[(0.0, 1.0), (1.0, f64::NAN)]), None);
    }
}

/// Held-out predictive calibration of the reprojection noise model.
///
/// The scale comes from fit-split residual norms (Rayleigh median). The
/// holdout is then scored against that fixed predictive distribution: 68/95%
/// radial coverage, mean NLL and the standardized squared residual. This is
/// observation-level calibration, not posterior pose coverage.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct PredictiveCalibration {
    pub fit_count: usize,
    pub holdout_count: usize,
    pub sigma_px: f64,
    pub holdout_median_px: f64,
    pub coverage_68: f64,
    pub coverage_95: f64,
    pub coverage_1sigma: f64,
    pub coverage_2sigma: f64,
    pub nll_mean: f64,
    pub expected_nll: f64,
    pub standardized_mean: f64,
    /// Coverage of the same holdout under a 10x overconfident sigma; this is
    /// the metric's negative control and must fail.
    pub overconfident_coverage_68: f64,
}

/// Estimate a Rayleigh scale from fit residuals and score the holdout.
pub fn predictive_calibration(evidence: &Evidence) -> Result<PredictiveCalibration, String> {
    let fit = residual_norms(evidence, Split::Fit)?;
    let holdout = residual_norms(evidence, Split::Holdout)?;
    let mut fit_sorted = fit.clone();
    fit_sorted.sort_by(f64::total_cmp);
    let median = fit_sorted[fit_sorted.len() / 2];
    // Rayleigh median = sigma * sqrt(2 ln 2).
    let sigma = (median / (2.0f64 * std::f64::consts::LN_2).sqrt()).max(1.0e-9);
    let radius = |probability: f64| sigma * (-2.0 * (1.0 - probability).ln()).sqrt();
    let fraction = |limit: f64| {
        holdout.iter().filter(|value| **value <= limit).count() as f64 / holdout.len() as f64
    };
    let r68 = radius(0.68);
    let r95 = radius(0.95);
    let nll_mean = holdout
        .iter()
        .map(|value| {
            (2.0 * std::f64::consts::PI * sigma * sigma).ln()
                + value * value / (2.0 * sigma * sigma)
        })
        .sum::<f64>()
        / holdout.len() as f64;
    let standardized_mean = holdout
        .iter()
        .map(|value| value * value / (2.0 * sigma * sigma))
        .sum::<f64>()
        / holdout.len() as f64;
    let mut holdout_sorted = holdout.clone();
    holdout_sorted.sort_by(f64::total_cmp);
    Ok(PredictiveCalibration {
        fit_count: fit.len(),
        holdout_count: holdout.len(),
        sigma_px: sigma,
        holdout_median_px: holdout_sorted[holdout_sorted.len() / 2],
        coverage_68: fraction(r68),
        coverage_95: fraction(r95),
        coverage_1sigma: fraction(sigma),
        coverage_2sigma: fraction(2.0 * sigma),
        nll_mean,
        expected_nll: (2.0 * std::f64::consts::PI * sigma * sigma).ln() + 1.0,
        standardized_mean,
        overconfident_coverage_68: fraction(r68 / 10.0),
    })
}

/// Synthetic occluded candidate pool: four x-bands, five cameras each.
///
/// Cameras look along +z with a narrow field of view, so each sees one band.
/// Candidate order interleaves bands; the uniform baseline's stride aliases
/// with that order. This tests the selector, not real camera placement.
pub fn synthetic_occluded_pool() -> Result<(Evidence, Vec<rheo_evidence::CameraPose>), String> {
    use rheo_evidence::{CameraIntrinsics, CameraPose, EvidencePoint, Gauge, Provenance, Split};
    let centers = [-7.5f32, -1.5, 4.5, 10.5];
    let mut evidence = Evidence::new(
        "synthetic-occluded",
        "synthetic",
        Gauge {
            scale_m_per_unit: 1.0,
            camera_height_m: 1.6,
        },
    );
    evidence.intrinsics = Some(CameraIntrinsics {
        width: 640,
        height: 360,
        fx: 500.0,
        fy: 500.0,
        cx: 320.0,
        cy: 180.0,
    });
    for (band, center) in centers.iter().enumerate() {
        for index in 0..100 {
            let x = center + ((index % 10) as f32 - 4.5) * 0.3;
            let y = ((index / 10) as f32 - 4.5) * 0.2;
            evidence.points.push(EvidencePoint {
                xyz: [x, y, 5.0],
                rgb: [0; 3],
                covariance: None,
                observations: Vec::new(),
                reprojection_error: Some(0.5),
                normal: None,
                provenance: Provenance::Observed,
            });
            let _ = band;
        }
    }
    let mut candidates = Vec::new();
    for repeat in 0..5 {
        for (band, center) in centers.iter().enumerate() {
            candidates.push(CameraPose {
                name: format!("band{band}_{repeat}"),
                split: Split::Holdout,
                center: [*center + repeat as f32 * 0.05, 0.0, 0.0],
                quaternion: [1.0, 0.0, 0.0, 0.0],
                covariance: None,
                provenance: Provenance::Observed,
            });
        }
    }
    Ok((evidence, candidates))
}

/// Active-view selection over candidate cameras.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ActiveSelection {
    pub count: usize,
    pub active: Vec<usize>,
    pub uniform: Vec<usize>,
    pub active_coverage: f64,
    pub uniform_coverage: f64,
    pub active_weight: f64,
    pub uniform_weight: f64,
    pub shuffled_coverage: Vec<f64>,
    pub coverage_gain: f64,
}

/// Greedy active-view selection by newly covered points.
///
/// A view is scored by the fit-point reprojection weight it sees that no
/// selected view has covered yet, with a small weight for overlap. The uniform
/// baseline takes evenly spaced candidates; the shuffled control draws
/// deterministic random subsets. Coverage is the union of visible points.
fn weighted_points(evidence: &Evidence) -> Vec<([f32; 3], f64)> {
    evidence
        .points
        .iter()
        .map(|point| {
            let weight = 1.0 / (1.0 + point.reprojection_error.unwrap_or(0.5) as f64);
            (point.xyz, weight)
        })
        .collect()
}

pub fn select_active_views(
    evidence: &Evidence,
    candidates: &[rheo_evidence::CameraPose],
    count: usize,
) -> Result<ActiveSelection, String> {
    let intrinsics = evidence
        .intrinsics
        .ok_or("active views: evidence has no intrinsics")?;
    if candidates.len() < count || count == 0 {
        return Err("active views: not enough candidates".into());
    }
    let points = weighted_points(evidence);
    let visible: Vec<Vec<usize>> = candidates
        .iter()
        .map(|camera| {
            points
                .iter()
                .enumerate()
                .filter(|(_, (xyz, _))| visible(camera, *xyz, intrinsics, f32::INFINITY))
                .map(|(index, _)| index)
                .collect()
        })
        .collect();
    Ok(select_from_visibility(
        &points,
        visible,
        count,
        candidates.len(),
    ))
}

/// Select active views using externally computed visibility masks.
///
/// Each mask lists the indices of evidence points visible from that candidate.
/// The caller supplies the masks so an occlusion field (for example a TSDF
/// raycast) can replace frustum visibility without coupling this crate to the
/// ingest stack.
pub fn select_active_views_masked(
    evidence: &Evidence,
    candidates: &[rheo_evidence::CameraPose],
    visible: &[Vec<usize>],
    count: usize,
) -> Result<ActiveSelection, String> {
    if candidates.len() < count || count == 0 {
        return Err("active views: not enough candidates".into());
    }
    if visible.len() != candidates.len() {
        return Err("active views: mask count does not match candidates".into());
    }
    let points = weighted_points(evidence);
    if visible.iter().flatten().any(|index| *index >= points.len()) {
        return Err("active views: visibility mask index out of range".into());
    }
    Ok(select_from_visibility(
        &points,
        visible.to_vec(),
        count,
        candidates.len(),
    ))
}

fn select_from_visibility(
    points: &[([f32; 3], f64)],
    visible: Vec<Vec<usize>>,
    count: usize,
    candidates_len: usize,
) -> ActiveSelection {
    let mut covered = vec![false; points.len()];
    let mut active = Vec::new();
    for _ in 0..count {
        let mut best: Option<(usize, f64)> = None;
        for index in 0..candidates_len {
            if active.contains(&index) {
                continue;
            }
            let gain: f64 = visible[index]
                .iter()
                .filter(|point| !covered[**point])
                .map(|point| points[*point].1)
                .sum();
            if best.is_none_or(|(_, score)| gain > score) {
                best = Some((index, gain));
            }
        }
        let Some((index, _)) = best else {
            break;
        };
        active.push(index);
        for point in &visible[index] {
            covered[*point] = true;
        }
    }
    let uniform: Vec<usize> = (0..count)
        .map(|index| index * candidates_len / count)
        .collect();
    let coverage = |selection: &[usize]| {
        let mut covered = vec![false; points.len()];
        for index in selection {
            for point in &visible[*index] {
                covered[*point] = true;
            }
        }
        covered.iter().filter(|value| **value).count() as f64 / points.len() as f64
    };
    let weight = |selection: &[usize]| {
        let mut covered = vec![false; points.len()];
        let mut total = 0.0;
        for index in selection {
            for point in &visible[*index] {
                if !covered[*point] {
                    covered[*point] = true;
                    total += points[*point].1;
                }
            }
        }
        total
    };
    let active_coverage = coverage(&active);
    let uniform_coverage = coverage(&uniform);
    let mut state = 0x9e37_79b9_u64;
    let mut shuffled_coverage = Vec::new();
    for _ in 0..5 {
        let mut pool: Vec<usize> = (0..candidates_len).collect();
        for index in (1..pool.len()).rev() {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            let swap = (state >> 33) as usize % (index + 1);
            pool.swap(index, swap);
        }
        shuffled_coverage.push(coverage(&pool[..count]));
    }
    ActiveSelection {
        count,
        active_coverage,
        uniform_coverage,
        active_weight: weight(&active),
        uniform_weight: weight(&uniform),
        shuffled_coverage,
        coverage_gain: active_coverage - uniform_coverage,
        active,
        uniform,
    }
}

fn visible(
    camera: &rheo_evidence::CameraPose,
    xyz: [f32; 3],
    intrinsics: rheo_evidence::CameraIntrinsics,
    max_range: f32,
) -> bool {
    let Some([u, v, _]) = camera.project(intrinsics, xyz) else {
        return false;
    };
    let delta = [
        xyz[0] - camera.center[0],
        xyz[1] - camera.center[1],
        xyz[2] - camera.center[2],
    ];
    u >= 0.0
        && v >= 0.0
        && u < intrinsics.width as f32
        && v < intrinsics.height as f32
        && (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt() <= max_range
}

/// Like [`select_active_views`], but with a per-candidate maximum range.
/// This creates depth diversity from real scene points without synthetic data.
pub fn select_active_views_range(
    evidence: &Evidence,
    candidates: &[rheo_evidence::CameraPose],
    count: usize,
    max_range: f32,
) -> Result<ActiveSelection, String> {
    let intrinsics = evidence
        .intrinsics
        .ok_or("active views: evidence has no intrinsics")?;
    if candidates.len() < count || count == 0 {
        return Err("active views: not enough candidates".into());
    }
    let points = weighted_points(evidence);
    let visible: Vec<Vec<usize>> = candidates
        .iter()
        .map(|camera| {
            points
                .iter()
                .enumerate()
                .filter(|(_, (xyz, _))| visible(camera, *xyz, intrinsics, max_range))
                .map(|(index, _)| index)
                .collect()
        })
        .collect();
    Ok(select_from_visibility(
        &points,
        visible,
        count,
        candidates.len(),
    ))
}

/// Orbit candidates in the real scene frame, with a range limit.
pub fn real_orbit_candidates(
    evidence: &Evidence,
    directions: usize,
    radius_m: f32,
) -> Vec<rheo_evidence::CameraPose> {
    let fit: Vec<&rheo_evidence::CameraPose> = evidence
        .cameras
        .iter()
        .filter(|camera| camera.split == rheo_evidence::Split::Fit)
        .collect();
    if fit.is_empty() {
        return Vec::new();
    }
    let center = fit.iter().fold([0.0f32; 3], |mut sum, camera| {
        sum[0] += camera.center[0] / fit.len() as f32;
        sum[1] += camera.center[1] / fit.len() as f32;
        sum[2] += camera.center[2] / fit.len() as f32;
        sum
    });
    let mut candidates = Vec::new();
    for index in 0..directions.max(4) {
        let angle = index as f32 / directions.max(4) as f32 * std::f32::consts::TAU;
        let position = [
            center[0] + radius_m * angle.cos(),
            center[1] + 0.2,
            center[2] + radius_m * angle.sin(),
        ];
        let target = [center[0], center[1] + 0.6, center[2]];
        let z = normalize3([
            target[0] - position[0],
            target[1] - position[1],
            target[2] - position[2],
        ]);
        let up = [0.0, 1.0, 0.0];
        let x = normalize3(cross3(up, z));
        let y = cross3(z, x);
        let quaternion = quaternion_from_basis(x, y, z);
        candidates.push(rheo_evidence::CameraPose {
            name: format!("orbit_{index:02}"),
            split: rheo_evidence::Split::Holdout,
            center: position,
            quaternion,
            covariance: None,
            provenance: rheo_evidence::Provenance::Inferred,
        });
    }
    candidates
}

fn normalize3(value: [f32; 3]) -> [f32; 3] {
    let length = (value[0] * value[0] + value[1] * value[1] + value[2] * value[2]).sqrt();
    if length < 1.0e-9 {
        [0.0, 0.0, 1.0]
    } else {
        [value[0] / length, value[1] / length, value[2] / length]
    }
}

fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// World-to-camera quaternion from basis columns (x, y, z).
fn quaternion_from_basis(x: [f32; 3], y: [f32; 3], z: [f32; 3]) -> [f32; 4] {
    // R = [x y z]; world-to-camera q is the rotation of R.
    let trace = x[0] + y[1] + z[2];
    if trace > 0.0 {
        let s = (trace + 1.0).sqrt() * 2.0;
        [
            0.25 * s,
            (y[2] - z[1]) / s,
            (z[0] - x[2]) / s,
            (x[1] - y[0]) / s,
        ]
    } else if x[0] > y[1] && x[0] > z[2] {
        let s = (1.0 + x[0] - y[1] - z[2]).sqrt() * 2.0;
        [
            (y[2] - z[1]) / s,
            0.25 * s,
            (x[1] + y[0]) / s,
            (x[2] + z[0]) / s,
        ]
    } else if y[1] > z[2] {
        let s = (1.0 + y[1] - x[0] - z[2]).sqrt() * 2.0;
        [
            (z[0] - x[2]) / s,
            (x[1] + y[0]) / s,
            0.25 * s,
            (y[2] + z[1]) / s,
        ]
    } else {
        let s = (1.0 + z[2] - x[0] - y[1]).sqrt() * 2.0;
        [
            (x[1] - y[0]) / s,
            (x[2] + z[0]) / s,
            (y[2] + z[1]) / s,
            0.25 * s,
        ]
    }
}

/// Split-conformal calibration of the predictive reprojection scale.
///
/// Half the holdout cameras set the inflation factor; the other half is
/// untouched and measures the result. This is predictive calibration, not a
/// posterior: it assumes the holdout error scale is stationary across frames.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct SplitCalibration {
    pub fit_count: usize,
    pub calibration_count: usize,
    pub test_count: usize,
    pub sigma_fit_px: f64,
    pub inflation: f64,
    pub sigma_test_px: f64,
    pub test_coverage_68: f64,
    pub test_coverage_95: f64,
    pub test_nll: f64,
    pub expected_nll: f64,
    pub test_standardized_mean: f64,
    pub uncalibrated_coverage_68: f64,
}

/// Learn a scale on even holdout cameras and test on odd ones.
pub fn split_predictive_calibration(evidence: &Evidence) -> Result<SplitCalibration, String> {
    let fit = residual_norms(evidence, Split::Fit)?;
    let holdout = residuals_by_camera(evidence, Split::Holdout)?;
    let mut cameras: Vec<String> = holdout.iter().map(|(camera, _)| camera.clone()).collect();
    cameras.sort();
    cameras.dedup();
    if cameras.len() < 2 {
        return Err("split calibration: need at least two holdout cameras".into());
    }
    let mut calibration = Vec::new();
    let mut test = Vec::new();
    for (index, camera) in cameras.iter().enumerate() {
        let destination = if index % 2 == 0 {
            &mut calibration
        } else {
            &mut test
        };
        destination.extend(
            holdout
                .iter()
                .filter(|(name, _)| name == camera)
                .map(|(_, value)| *value),
        );
    }
    if calibration.is_empty() || test.is_empty() {
        return Err("split calibration: empty split".into());
    }
    let mut fit_sorted = fit.clone();
    fit_sorted.sort_by(f64::total_cmp);
    let sigma_fit =
        (fit_sorted[fit_sorted.len() / 2] / (2.0f64 * std::f64::consts::LN_2).sqrt()).max(1.0e-9);
    // Maximum-likelihood Rayleigh scale for the calibration half.
    let rms = (calibration.iter().map(|value| value * value).sum::<f64>()
        / calibration.len() as f64)
        .sqrt();
    let inflation = (rms / (2.0f64).sqrt() / sigma_fit).max(1.0e-9);
    let sigma_test = sigma_fit * inflation;
    let radius = |probability: f64| sigma_test * (-2.0 * (1.0 - probability).ln()).sqrt();
    let fraction = |values: &[f64], limit: f64| {
        values.iter().filter(|value| **value <= limit).count() as f64 / values.len() as f64
    };
    let test_nll = test
        .iter()
        .map(|value| {
            (2.0 * std::f64::consts::PI * sigma_test * sigma_test).ln()
                + value * value / (2.0 * sigma_test * sigma_test)
        })
        .sum::<f64>()
        / test.len() as f64;
    let test_standardized_mean = test
        .iter()
        .map(|value| value * value / (2.0 * sigma_test * sigma_test))
        .sum::<f64>()
        / test.len() as f64;
    Ok(SplitCalibration {
        fit_count: fit.len(),
        calibration_count: calibration.len(),
        test_count: test.len(),
        sigma_fit_px: sigma_fit,
        inflation,
        sigma_test_px: sigma_test,
        test_coverage_68: fraction(&test, radius(0.68)),
        test_coverage_95: fraction(&test, radius(0.95)),
        test_nll,
        expected_nll: (2.0 * std::f64::consts::PI * sigma_test * sigma_test).ln() + 1.0,
        test_standardized_mean,
        uncalibrated_coverage_68: fraction(&test, radius(0.68) / inflation),
    })
}

/// Two-component Rayleigh mixture calibration.
///
/// The residual law has a sharp core and a heavy tail; one Rayleigh scale
/// over-covers the core and under-covers the tail. The mixture is fitted on
/// the even holdout cameras and tested on the odd cameras.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MixtureCalibration {
    pub calibration_count: usize,
    pub test_count: usize,
    pub core_weight: f64,
    pub core_sigma_px: f64,
    pub tail_sigma_px: f64,
    pub test_coverage_68: f64,
    pub test_coverage_95: f64,
    pub test_nll: f64,
    pub single_coverage_68: f64,
    pub single_coverage_95: f64,
    /// Mean absolute quantile calibration error over 10 predicted quantiles.
    pub ece: f64,
    /// `(predicted, observed)` pairs for the reliability curve.
    pub ece_bins: Vec<[f64; 2]>,
    /// Same curve under a 4x overconfident mixture; the negative control.
    pub overconfident_ece: f64,
}

/// Fit a two-component Rayleigh mixture by EM.
pub fn fit_rayleigh_mixture(values: &[f64]) -> (f64, f64, f64) {
    if values.is_empty() {
        return (0.8, 1.0, 3.0);
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let median = sorted[sorted.len() / 2];
    let p90 = sorted[((sorted.len() - 1) as f64 * 0.9).round() as usize];
    let mut core = (median / (2.0f64 * std::f64::consts::LN_2).sqrt()).max(1.0e-6);
    let mut tail = (p90 / 2.146).max(core * 2.0);
    let mut weight = 0.8f64;
    for _ in 0..200 {
        let mut core_sum = 0.0;
        let mut tail_sum = 0.0;
        let mut core_r2 = 0.0;
        let mut tail_r2 = 0.0;
        for value in values {
            let value = *value;
            let f_core = (value / (core * core)) * (-value * value / (2.0 * core * core)).exp();
            let f_tail = (value / (tail * tail)) * (-value * value / (2.0 * tail * tail)).exp();
            let numerator = weight * f_core;
            let denominator = numerator + (1.0 - weight) * f_tail;
            let gamma = if denominator > 0.0 {
                numerator / denominator
            } else {
                0.5
            };
            core_sum += gamma;
            tail_sum += 1.0 - gamma;
            core_r2 += gamma * value * value;
            tail_r2 += (1.0 - gamma) * value * value;
        }
        if core_sum < 1.0e-6 || tail_sum < 1.0e-6 {
            break;
        }
        weight = (core_sum / values.len() as f64).clamp(0.05, 0.95);
        core = (core_r2 / (2.0 * core_sum)).sqrt().max(1.0e-6);
        tail = (tail_r2 / (2.0 * tail_sum)).sqrt().max(core * 1.05);
    }
    (weight, core, tail)
}

/// Split-conformal calibration with a two-component Rayleigh predictive.
pub fn split_mixture_calibration(evidence: &Evidence) -> Result<MixtureCalibration, String> {
    let holdout = residuals_by_camera(evidence, Split::Holdout)?;
    let mut cameras: Vec<String> = holdout.iter().map(|(camera, _)| camera.clone()).collect();
    cameras.sort();
    cameras.dedup();
    if cameras.len() < 2 {
        return Err("mixture calibration: need at least two holdout cameras".into());
    }
    let mut calibration = Vec::new();
    let mut test = Vec::new();
    for (index, camera) in cameras.iter().enumerate() {
        let destination = if index % 2 == 0 {
            &mut calibration
        } else {
            &mut test
        };
        destination.extend(
            holdout
                .iter()
                .filter(|(name, _)| name == camera)
                .map(|(_, value)| *value),
        );
    }
    let (weight, core, tail) = fit_rayleigh_mixture(&calibration);
    let cdf = |value: f64| {
        weight * (1.0 - (-value * value / (2.0 * core * core)).exp())
            + (1.0 - weight) * (1.0 - (-value * value / (2.0 * tail * tail)).exp())
    };
    let upper = test.iter().copied().fold(0.0f64, f64::max).max(core) * 10.0 + 1.0;
    let radius = |probability: f64| {
        let mut low = 0.0;
        let mut high = upper;
        for _ in 0..80 {
            let middle = 0.5 * (low + high);
            if cdf(middle) < probability {
                low = middle;
            } else {
                high = middle;
            }
        }
        0.5 * (low + high)
    };
    let fraction = |values: &[f64], limit: f64| {
        values.iter().filter(|value| **value <= limit).count() as f64 / values.len() as f64
    };
    let nll = test
        .iter()
        .map(|value| {
            let value = *value;
            let core_density =
                (value / (core * core)) * (-value * value / (2.0 * core * core)).exp();
            let tail_density =
                (value / (tail * tail)) * (-value * value / (2.0 * tail * tail)).exp();
            let density = weight * core_density + (1.0 - weight) * tail_density;
            -density.max(1.0e-300).ln()
        })
        .sum::<f64>()
        / test.len() as f64;
    let rms = (calibration.iter().map(|value| value * value).sum::<f64>()
        / calibration.len() as f64)
        .sqrt();
    let single = (rms / (2.0f64).sqrt()).max(1.0e-9);
    let single_radius = |probability: f64| single * (-2.0 * (1.0 - probability).ln()).sqrt();
    let quantiles = [
        0.05f64, 0.15, 0.25, 0.35, 0.45, 0.55, 0.65, 0.75, 0.85, 0.95,
    ];
    let mut ece_bins = Vec::new();
    for probability in quantiles {
        let limit = radius(probability);
        let observed =
            test.iter().filter(|value| **value <= limit).count() as f64 / test.len() as f64;
        ece_bins.push([probability, observed]);
    }
    let ece = ece_bins
        .iter()
        .map(|[predicted, observed]| (predicted - observed).abs())
        .sum::<f64>()
        / ece_bins.len() as f64;
    let overconfident_cdf = |value: f64| {
        let core = core / 4.0;
        let tail = tail / 4.0;
        weight * (1.0 - (-value * value / (2.0 * core * core)).exp())
            + (1.0 - weight) * (1.0 - (-value * value / (2.0 * tail * tail)).exp())
    };
    let overconfident_radius = |probability: f64| {
        let mut low = 0.0;
        let mut high = upper;
        for _ in 0..80 {
            let middle = 0.5 * (low + high);
            if overconfident_cdf(middle) < probability {
                low = middle;
            } else {
                high = middle;
            }
        }
        0.5 * (low + high)
    };
    let overconfident_ece = quantiles
        .iter()
        .map(|probability| {
            let limit = overconfident_radius(*probability);
            let observed =
                test.iter().filter(|value| **value <= limit).count() as f64 / test.len() as f64;
            (probability - observed).abs()
        })
        .sum::<f64>()
        / quantiles.len() as f64;
    Ok(MixtureCalibration {
        calibration_count: calibration.len(),
        test_count: test.len(),
        core_weight: weight,
        core_sigma_px: core,
        tail_sigma_px: tail,
        test_coverage_68: fraction(&test, radius(0.68)),
        test_coverage_95: fraction(&test, radius(0.95)),
        test_nll: nll,
        single_coverage_68: fraction(&test, single_radius(0.68)),
        single_coverage_95: fraction(&test, single_radius(0.95)),
        ece,
        ece_bins,
        overconfident_ece,
    })
}

fn residuals_by_camera(evidence: &Evidence, split: Split) -> Result<Vec<(String, f64)>, String> {
    let intrinsics = evidence
        .intrinsics
        .ok_or("calibration: evidence has no camera intrinsics")?;
    let cameras: BTreeMap<&str, &rheo_evidence::CameraPose> = evidence
        .cameras
        .iter()
        .map(|camera| (camera.name.as_str(), camera))
        .collect();
    let mut errors = Vec::new();
    for point in &evidence.points {
        for observation in &point.observations {
            let Some(camera) = cameras.get(observation.camera.as_str()) else {
                continue;
            };
            if camera.split != split {
                continue;
            }
            if let Some(value) = observation_error(camera, point.xyz, observation.uv, intrinsics) {
                errors.push((camera.name.clone(), value));
            }
        }
    }
    if errors.is_empty() {
        return Err("calibration: no observations for this split".into());
    }
    Ok(errors)
}

fn observation_error(
    camera: &rheo_evidence::CameraPose,
    xyz: [f32; 3],
    uv: [f32; 2],
    intrinsics: rheo_evidence::CameraIntrinsics,
) -> Option<f64> {
    let [u, v, _] = camera.project(intrinsics, xyz)?;
    Some((u - uv[0]).hypot(v - uv[1]) as f64)
}

fn residual_norms(evidence: &Evidence, split: Split) -> Result<Vec<f64>, String> {
    Ok(residuals_by_camera(evidence, split)?
        .into_iter()
        .map(|(_, value)| value)
        .collect())
}

/// What kind of evidence a numeric claim carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MetricTag {
    /// Reproduced by a named command from a named fixture.
    Measured,
    /// Computed from one or more measured relations.
    Derived,
    /// A budget, target or fixture prior with no measurement behind it.
    Assumed,
}

impl MetricTag {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Measured => "measured",
            Self::Derived => "derived",
            Self::Assumed => "assumed",
        }
    }
}

/// One numeric claim, keyed by the relation it belongs to.
#[derive(Clone, Copy, Debug)]
pub struct MetricClaim {
    pub name: &'static str,
    pub relation: &'static str,
    pub value: f64,
    pub unit: &'static str,
    pub tag: MetricTag,
    pub source: &'static str,
    pub limit: Option<&'static str>,
}

#[derive(Clone, Debug, Default)]
pub struct MetricAudit {
    pub claims: usize,
    pub measured: usize,
    pub derived: usize,
    pub assumed: usize,
    pub ambiguous: Vec<(f64, usize)>,
}

/// Validate the claim ledger. A claim needs a relation, a source and, when
/// assumed, a limit. Ambiguous values are reported by relation/name collision.
pub fn audit(claims: &[MetricClaim]) -> Result<MetricAudit, Vec<String>> {
    let mut errors = Vec::new();
    let mut result = MetricAudit {
        claims: claims.len(),
        ..Default::default()
    };
    for claim in claims {
        if claim.name.is_empty() || claim.relation.is_empty() {
            errors.push(format!("claim {:?} has no name or relation", claim.name));
        }
        if claim.source.is_empty() {
            errors.push(format!("{} has no source", claim.name));
        }
        match claim.tag {
            MetricTag::Measured => result.measured += 1,
            MetricTag::Derived => result.derived += 1,
            MetricTag::Assumed => {
                result.assumed += 1;
                if claim.limit.unwrap_or("").is_empty() {
                    errors.push(format!("{} is assumed without a limit", claim.name));
                }
            }
        }
    }
    let mut groups: Vec<(u64, f64, Vec<MetricTag>)> = Vec::new();
    for claim in claims {
        let bits = claim.value.to_bits();
        if let Some(group) = groups.iter_mut().find(|(b, _, _)| *b == bits) {
            if !group.2.contains(&claim.tag) {
                group.2.push(claim.tag);
            }
        } else {
            groups.push((bits, claim.value, vec![claim.tag]));
        }
    }
    for (_, value, tags) in groups {
        if tags.len() > 1 {
            result.ambiguous.push((value, tags.len()));
        }
    }
    if errors.is_empty() {
        Ok(result)
    } else {
        Err(errors)
    }
}

/// One gate relation. `Unknown` is a result, not a failure.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Verdict {
    Pass,
    Fail,
    Unknown,
}

/// A measured relation with its ceiling and comparison frame.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GateFinding {
    pub relation: String,
    pub measured: Option<f64>,
    pub ceiling: Option<f64>,
    pub margin: Option<f64>,
    pub first_frame: Option<usize>,
    pub arrow: String,
    pub verdict: Verdict,
    pub message: String,
}

impl GateFinding {
    pub fn new(relation: impl Into<String>, measured: f64, ceiling: f64) -> Self {
        let margin = ceiling - measured;
        Self {
            relation: relation.into(),
            measured: Some(measured),
            ceiling: Some(ceiling),
            margin: Some(margin),
            first_frame: None,
            arrow: String::new(),
            verdict: if margin >= 0.0 {
                Verdict::Pass
            } else {
                Verdict::Fail
            },
            message: String::new(),
        }
    }

    pub fn unknown(relation: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            relation: relation.into(),
            measured: None,
            ceiling: None,
            margin: None,
            first_frame: None,
            arrow: String::new(),
            verdict: Verdict::Unknown,
            message: message.into(),
        }
    }
}

/// The minimal gate report consumed by the ledger.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct GateReport {
    pub findings: Vec<GateFinding>,
}

impl GateReport {
    pub fn passed(&self) -> bool {
        self.findings
            .iter()
            .all(|finding| finding.verdict == Verdict::Pass)
            && !self.findings.is_empty()
    }

    pub fn first_failure(&self) -> Option<&GateFinding> {
        self.findings
            .iter()
            .find(|finding| finding.verdict == Verdict::Fail)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    fn image(value: u8) -> RgbImage {
        RgbImage::from_pixel(8, 8, Rgb([value, value, value]))
    }

    fn gaussian(state: &mut u64) -> f64 {
        let mut uniform = || {
            *state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            ((*state >> 11) as f64) / ((1u64 << 53) as f64)
        };
        let u1 = uniform().max(1.0e-9);
        let u2 = uniform();
        (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
    }

    fn noisy_evidence(fit_sigma: f64, holdout_sigma: f64) -> Evidence {
        use rheo_evidence::{
            CameraIntrinsics, CameraPose, EvidenceObservation, EvidencePoint, Gauge, Provenance,
            Split,
        };
        let mut evidence = Evidence::new(
            "calibration",
            "synthetic",
            Gauge {
                scale_m_per_unit: 1.0,
                camera_height_m: 1.6,
            },
        );
        evidence.intrinsics = Some(CameraIntrinsics {
            width: 640,
            height: 360,
            fx: 500.0,
            fy: 500.0,
            cx: 320.0,
            cy: 180.0,
        });
        for (name, split) in [
            ("fit", Split::Fit),
            ("holdout", Split::Holdout),
            ("holdout2", Split::Holdout),
        ] {
            evidence.cameras.push(CameraPose {
                name: name.into(),
                split,
                center: [0.0, 0.0, 0.0],
                quaternion: [1.0, 0.0, 0.0, 0.0],
                covariance: None,
                provenance: Provenance::Observed,
            });
        }
        let mut state = 17u64;
        for index in 0..1200 {
            let x = (index % 30) as f32 * 0.1 - 1.5;
            let y = (index / 30) as f32 * 0.1 - 2.0;
            let z = 8.0 + (index % 11) as f32 * 0.3;
            let u = 500.0 * x / z + 320.0;
            let v = 500.0 * y / z + 180.0;
            let mut observations = Vec::new();
            for (camera, sigma) in [
                ("fit", fit_sigma),
                ("holdout", holdout_sigma),
                ("holdout2", holdout_sigma),
            ] {
                observations.push(EvidenceObservation {
                    camera: camera.into(),
                    uv: [
                        u + (gaussian(&mut state) * sigma) as f32,
                        v + (gaussian(&mut state) * sigma) as f32,
                    ],
                });
            }
            evidence.points.push(EvidencePoint {
                xyz: [x, y, z],
                rgb: [0; 3],
                covariance: None,
                observations,
                reprojection_error: None,
                normal: None,
                provenance: Provenance::Observed,
            });
        }
        evidence
    }

    #[test]
    fn calibration_is_nominal_when_holdout_matches_fit_noise() {
        let evidence = noisy_evidence(0.5, 0.5);
        let calibration = predictive_calibration(&evidence).unwrap();
        assert_eq!(calibration.fit_count, 1200);
        assert_eq!(calibration.holdout_count, 2400);
        assert!(
            (calibration.coverage_68 - 0.68).abs() < 0.08,
            "{calibration:?}"
        );
        assert!(
            (calibration.coverage_95 - 0.95).abs() < 0.04,
            "{calibration:?}"
        );
        assert!(
            calibration.overconfident_coverage_68 < 0.2,
            "{calibration:?}"
        );
    }

    #[test]
    fn rayleigh_mixture_recovers_core_and_tail() {
        let mut state = 23u64;
        let mut values = Vec::new();
        for index in 0..1000 {
            let sigma = if index < 900 { 0.5 } else { 4.0 };
            let mut uniform = || {
                state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                ((state >> 11) as f64) / ((1u64 << 53) as f64)
            };
            let radius = sigma * (-2.0 * uniform().max(1.0e-9).ln()).sqrt();
            values.push(radius);
        }
        let (weight, core, tail) = fit_rayleigh_mixture(&values);
        assert!((weight - 0.9).abs() < 0.05, "{weight}");
        assert!((core - 0.5).abs() < 0.08, "{core}");
        assert!((tail - 4.0).abs() < 0.9, "{tail}");
    }

    #[test]
    fn active_views_beat_uniform_on_an_occluded_pool() {
        let (evidence, candidates) = synthetic_occluded_pool().unwrap();
        let selection = select_active_views(&evidence, &candidates, 5).unwrap();
        assert!(selection.active_coverage >= 0.99, "{selection:?}");
        assert!(selection.coverage_gain >= 0.10, "{selection:?}");
        assert!(
            selection
                .shuffled_coverage
                .iter()
                .all(|coverage| *coverage < selection.active_coverage),
            "{selection:?}"
        );
    }

    #[test]
    fn active_views_prefer_new_points_over_a_redundant_camera() {
        use rheo_evidence::{
            CameraIntrinsics, CameraPose, EvidencePoint, Gauge, Provenance, Split,
        };
        let mut evidence = Evidence::new(
            "redundant",
            "synthetic",
            Gauge {
                scale_m_per_unit: 1.0,
                camera_height_m: 1.6,
            },
        );
        evidence.intrinsics = Some(CameraIntrinsics {
            width: 640,
            height: 360,
            fx: 500.0,
            fy: 500.0,
            cx: 320.0,
            cy: 180.0,
        });
        for index in 0..1100 {
            let x = if index < 1000 { 0.0 } else { 8.0 };
            evidence.points.push(EvidencePoint {
                xyz: [x, (index % 10) as f32 * 0.1 - 0.5, 5.0],
                rgb: [0; 3],
                covariance: None,
                observations: Vec::new(),
                reprojection_error: Some(0.5),
                normal: None,
                provenance: Provenance::Observed,
            });
        }
        let candidates = [
            CameraPose {
                name: "a".into(),
                split: Split::Holdout,
                center: [0.0, 0.0, 0.0],
                quaternion: [1.0, 0.0, 0.0, 0.0],
                covariance: None,
                provenance: Provenance::Observed,
            },
            CameraPose {
                name: "duplicate".into(),
                split: Split::Holdout,
                center: [0.01, 0.0, 0.0],
                quaternion: [1.0, 0.0, 0.0, 0.0],
                covariance: None,
                provenance: Provenance::Observed,
            },
            CameraPose {
                name: "b".into(),
                split: Split::Holdout,
                center: [8.0, 0.0, 0.0],
                quaternion: [1.0, 0.0, 0.0, 0.0],
                covariance: None,
                provenance: Provenance::Observed,
            },
        ];
        let selection = select_active_views(&evidence, &candidates, 2).unwrap();
        assert!(selection.active_coverage > 0.99, "{selection:?}");
        assert_eq!(selection.active, vec![0, 2], "{selection:?}");
    }

    #[test]
    fn mixture_ece_is_small_when_noise_matches() {
        let evidence = noisy_evidence(0.5, 0.5);
        let calibration = split_mixture_calibration(&evidence).unwrap();
        assert!(calibration.ece < 0.08, "{calibration:?}");
        assert!(
            calibration.overconfident_ece > calibration.ece,
            "{calibration:?}"
        );
    }

    #[test]
    fn split_calibration_learns_a_scale() {
        let evidence = noisy_evidence(0.5, 2.0);
        let calibration = split_predictive_calibration(&evidence).unwrap();
        assert!(calibration.inflation > 2.0, "{calibration:?}");
        assert!(
            (calibration.test_coverage_68 - 0.68).abs() < 0.08,
            "{calibration:?}"
        );
        assert!(
            (calibration.test_coverage_95 - 0.95).abs() < 0.05,
            "{calibration:?}"
        );
        assert!(
            calibration.uncalibrated_coverage_68 < 0.3,
            "{calibration:?}"
        );
    }

    #[test]
    fn calibration_detects_miscalibrated_holdout() {
        let evidence = noisy_evidence(0.5, 3.0);
        let calibration = predictive_calibration(&evidence).unwrap();
        assert!(calibration.coverage_68 < 0.3, "{calibration:?}");
        assert!(calibration.standardized_mean > 5.0, "{calibration:?}");
    }

    #[test]
    fn identical_frames_have_zero_mae_and_full_edge_iou() {
        let a = image(100);
        let (mae, edge) = frame_parity(&a, &a, 8);
        assert!(mae < 1.0e-9);
        assert!((edge - 1.0).abs() < 1.0e-9);
    }

    #[test]
    fn diff_regions_find_a_rectangle() {
        let mut a = image(0);
        let b = image(0);
        for y in 2..5 {
            for x in 3..6 {
                a.put_pixel(x, y, Rgb([255, 255, 255]));
            }
        }
        let regions = frame_diff_regions(&a, &b, 8, 50, 4);
        assert_eq!(regions.len(), 1);
        assert_eq!(regions[0].0, 9);
    }

    #[test]
    fn iou_is_one_for_equal_masks_and_zero_for_disjoint() {
        assert!((mask_iou(&[true, false], &[true, false]) - 1.0).abs() < 1.0e-9);
        assert!((mask_iou(&[true, false], &[false, true]) - 0.0).abs() < 1.0e-9);
        let (used, iou) = mean_iou(&[0, 0, 1], &[0, 0, 1], 2);
        assert_eq!(used, 2);
        assert!((iou - 1.0).abs() < 1.0e-9);
    }

    /// The pre-rewrite `O(classes * n)` form, kept only as the differential
    /// oracle: the rewritten histogram must agree with it bit for bit.
    fn mean_iou_reference(a: &[u32], b: &[u32], classes: u32) -> (usize, f64) {
        let mut sum = 0.0;
        let mut used = 0;
        for class in 0..classes {
            let intersection = a
                .iter()
                .zip(b.iter())
                .filter(|(a, b)| **a == class && **b == class)
                .count();
            let union = a
                .iter()
                .zip(b.iter())
                .filter(|(a, b)| **a == class || **b == class)
                .count();
            if union > 0 {
                sum += intersection as f64 / union as f64;
                used += 1;
            }
        }
        (used, if used == 0 { 0.0 } else { sum / used as f64 })
    }

    /// Every mask pair up to length 3 over three labels, every class count
    /// `0..=4`, plus masks with labels outside `classes`.
    fn mean_iou_cases() -> Vec<(Vec<u32>, Vec<u32>, u32)> {
        fn masks(len: usize, labels: u32) -> Vec<Vec<u32>> {
            let mut out = vec![Vec::new()];
            for _ in 0..len {
                let mut next = Vec::new();
                for prefix in &out {
                    for label in 0..labels {
                        let mut mask = prefix.clone();
                        mask.push(label);
                        next.push(mask);
                    }
                }
                out = next;
            }
            out
        }
        let mut cases = Vec::new();
        for len in 0..=3 {
            let all = masks(len, 3);
            for a in &all {
                for b in &all {
                    for classes in 0..=4 {
                        cases.push((a.clone(), b.clone(), classes));
                    }
                }
            }
        }
        let a = vec![0, 1, 2, 3, 4, 1];
        let b = vec![0, 2, 2, 4, 4, 0];
        for classes in 0..=7 {
            cases.push((a.clone(), b.clone(), classes));
        }
        cases
    }

    #[test]
    fn mean_iou_matches_the_reference_over_a_grid() {
        for (a, b, classes) in mean_iou_cases() {
            assert_eq!(
                mean_iou(&a, &b, classes),
                mean_iou_reference(&a, &b, classes),
                "a={a:?} b={b:?} classes={classes}"
            );
        }
    }

    /// Two plausible wrong rewrites; the grid must disagree with each, so the
    /// oracle is live rather than a tautology.
    #[test]
    fn the_grid_kills_the_named_mean_iou_mutants() {
        fn union_double_counts(a: &[u32], b: &[u32], classes: u32) -> (usize, f64) {
            let mut intersection = vec![0usize; classes as usize];
            let mut union = vec![0usize; classes as usize];
            for (left, right) in a.iter().zip(b.iter()) {
                if let Some(slot) = union.get_mut(*left as usize) {
                    *slot += 1;
                }
                if let Some(slot) = union.get_mut(*right as usize) {
                    *slot += 1;
                }
                if left == right {
                    if let Some(slot) = intersection.get_mut(*left as usize) {
                        *slot += 1;
                    }
                }
            }
            let mut sum = 0.0;
            let mut used = 0;
            for class in 0..classes as usize {
                if union[class] > 0 {
                    sum += intersection[class] as f64 / union[class] as f64;
                    used += 1;
                }
            }
            (used, if used == 0 { 0.0 } else { sum / used as f64 })
        }
        fn used_counts_empty_classes(a: &[u32], b: &[u32], classes: u32) -> (usize, f64) {
            let (_, iou) = mean_iou(a, b, classes);
            (classes as usize, iou)
        }
        let cases = mean_iou_cases();
        for mutant in [
            union_double_counts as fn(&[u32], &[u32], u32) -> (usize, f64),
            used_counts_empty_classes,
        ] {
            let killed = cases
                .iter()
                .any(|(a, b, classes)| mutant(a, b, *classes) != mean_iou_reference(a, b, *classes));
            assert!(killed, "a mutant survived the differential grid");
        }
    }

    #[test]
    fn ssim_is_one_for_identical_frames() {
        let a = image(100);
        let (ssim, mae) = ssim_mae(&a, &a, 8);
        assert!((ssim - 1.0).abs() < 1.0e-4);
        assert!(mae < 1.0e-9);
    }

    #[test]
    fn reprojection_is_zero_for_a_centered_point() {
        use rheo_evidence::{
            CameraIntrinsics, CameraPose, EvidenceObservation, EvidencePoint, Gauge, Provenance,
        };
        let mut evidence = Evidence::new(
            "test",
            "test",
            Gauge {
                scale_m_per_unit: 1.0,
                camera_height_m: 1.6,
            },
        );
        evidence.intrinsics = Some(CameraIntrinsics {
            width: 100,
            height: 100,
            fx: 100.0,
            fy: 100.0,
            cx: 50.0,
            cy: 50.0,
        });
        evidence.cameras.push(CameraPose {
            name: "fit".into(),
            split: Split::Fit,
            center: [0.0; 3],
            quaternion: [1.0, 0.0, 0.0, 0.0],
            covariance: None,
            provenance: Provenance::Observed,
        });
        evidence.cameras.push(CameraPose {
            name: "holdout".into(),
            split: Split::Holdout,
            center: [0.0; 3],
            quaternion: [1.0, 0.0, 0.0, 0.0],
            covariance: None,
            provenance: Provenance::Observed,
        });
        evidence.points.push(EvidencePoint {
            xyz: [0.0, 0.0, 10.0],
            rgb: [0; 3],
            covariance: None,
            observations: vec![EvidenceObservation {
                camera: "fit".into(),
                uv: [50.0, 50.0],
            }],
            reprojection_error: None,
            normal: None,
            provenance: Provenance::Observed,
        });
        let stats = reprojection_stats(&evidence, Split::Fit).unwrap();
        assert_eq!(stats.count, 1);
        assert!(stats.median_px < 1.0e-4, "{stats:?}");
        evidence.points[0].observations.extend([
            EvidenceObservation { camera: "fit".into(), uv: [56.0, 50.0] },
            EvidenceObservation { camera: "holdout".into(), uv: [50.0, 54.0] },
        ]);
        for (split, name, expected) in [(Split::Fit, "fit", (3.0, 2)), (Split::Holdout, "holdout", (4.0, 1))] {
            let means = camera_reprojection_means(&evidence, split).unwrap();
            assert_eq!(means, BTreeMap::from([(name, expected)]));
            assert_eq!(reprojection_stats(&evidence, split).unwrap().mean_px, expected.0);
        }
    }

    #[test]
    fn gate_report_separates_pass_and_failure() {
        let mut report = GateReport::default();
        report
            .findings
            .push(GateFinding::new("support", 0.04, 0.10));
        assert!(report.passed());
        report
            .findings
            .push(GateFinding::new("aperture", 0.30, 0.20));
        assert!(!report.passed());
        assert_eq!(report.first_failure().unwrap().relation, "aperture");
    }

    #[test]
    fn assumed_claims_need_a_limit() {
        let claims = [MetricClaim {
            name: "budget",
            relation: "gate",
            value: 16.0,
            unit: "ms",
            tag: MetricTag::Assumed,
            source: "budget",
            limit: None,
        }];
        assert!(audit(&claims).is_err());
    }
}
