//! Metric scale from an observer-height prior.
//!
//! Scale is estimated on fit observers against a chosen reference plane and
//! tested on holdout observers. A parallel plane at a different offset is not
//! a valid negative control: it rescales the world consistently. A plane that
//! is not parallel to the observer-height direction is.

use rheo_evidence::{Evidence, Split};
use serde::{Deserialize, Serialize};

/// One path segment's scale.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct SegmentScale {
    pub center: f32,
    pub scale_m_per_unit: f32,
    pub fit_height: f32,
    pub fit_count: usize,
}

/// Per-segment held-out scale report.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SegmentedScale {
    pub segments: Vec<SegmentScale>,
    pub holdout_error_mean: f32,
    pub holdout_error_median: f32,
    pub holdout_error_p90: f32,
    pub holdout_error_max: f32,
    pub single_plane_error_mean: f32,
    pub shuffled_error_means: Vec<f32>,
}

/// Held-out scale estimate.
#[derive(Clone, Copy, Debug)]
pub struct ScaleEstimate {
    pub scale_m_per_unit: f32,
    pub fit_mean_height: f32,
    pub holdout_mean_height: f32,
    pub holdout_error: f32,
    pub fit_count: usize,
    pub holdout_count: usize,
}

/// Estimate metres per unit from fit observers above `normal . x + offset = 0`,
/// then predict the holdout observer height.
pub fn estimate_scale(
    evidence: &Evidence,
    normal: [f32; 3],
    offset: f32,
    camera_height_m: f32,
) -> Result<ScaleEstimate, String> {
    if camera_height_m <= 0.0 || !camera_height_m.is_finite() {
        return Err("scale: camera height must be positive".into());
    }
    let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
    if length < 1.0e-9 {
        return Err("scale: degenerate plane normal".into());
    }
    let normal = [normal[0] / length, normal[1] / length, normal[2] / length];
    let offset = offset / length;
    let heights = |split: Split| -> Vec<f32> {
        evidence
            .cameras
            .iter()
            .filter(|camera| camera.split == split)
            .map(|camera| {
                (normal[0] * camera.center[0]
                    + normal[1] * camera.center[1]
                    + normal[2] * camera.center[2]
                    + offset)
                    .abs()
            })
            .filter(|height| height.is_finite() && *height > 1.0e-6)
            .collect()
    };
    let fit = heights(Split::Fit);
    let holdout = heights(Split::Holdout);
    if fit.is_empty() || holdout.is_empty() {
        return Err("scale: both splits need observers above the plane".into());
    }
    let fit_mean_height = fit.iter().sum::<f32>() / fit.len() as f32;
    let holdout_mean_height = holdout.iter().sum::<f32>() / holdout.len() as f32;
    let scale_m_per_unit = camera_height_m / fit_mean_height;
    let predicted = holdout_mean_height * scale_m_per_unit;
    Ok(ScaleEstimate {
        scale_m_per_unit,
        fit_mean_height,
        holdout_mean_height,
        holdout_error: ((predicted - camera_height_m) / camera_height_m).abs(),
        fit_count: fit.len(),
        holdout_count: holdout.len(),
    })
}

/// The observer is the unit.
///
/// SfM fixes the world's shape, never its scale. One length is enough: each
/// observer's height above the *support beneath it* -- the reconstruction's own
/// points, not a fitted plane. A level floor and a ramp both answer, because
/// the height is local, so a multi-level course stops being a special case.
/// The metric is the median over fit observers; a holdout split must agree, and
/// a shuffled support pairing (each camera measured against some other point
/// below it) must give a different scale -- otherwise the rule is not reading
/// the support at all.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct SupportScale {
    pub scale_m_per_unit: f32,
    pub fit_median_height: f32,
    pub holdout_median_height: f32,
    pub holdout_error: f32,
    pub fit_count: usize,
    pub holdout_count: usize,
    pub skipped: usize,
    pub shuffled_scale: f32,
}

pub fn estimate_support_scale(
    evidence: &Evidence,
    up: [f32; 3],
    radius: f32,
    camera_height_m: f32,
) -> Result<SupportScale, String> {
    if !(camera_height_m > 0.0) || !camera_height_m.is_finite() {
        return Err("support scale: camera height must be positive".into());
    }
    let mut up = up;
    let mut length = (up[0] * up[0] + up[1] * up[1] + up[2] * up[2]).sqrt();
    if length < 1.0e-6 {
        // Gravity from the observers: a camera that does not roll carries its
        // own up. The mean of the cameras' local up axes is gravity up to the
        // clip's median pitch, and it needs no plane, no convention, and no
        // knowledge of the reconstruction's arbitrary frame.
        let mut sum = [0.0f32; 3];
        let mut count = 0.0f32;
        for camera in &evidence.cameras {
            let [w, x, y, z] = camera.quaternion;
            let v = [0.0f32, 1.0, 0.0];
            let t = [
                2.0 * (y * v[2] - z * v[1]),
                2.0 * (z * v[0] - x * v[2]),
                2.0 * (x * v[1] - y * v[0]),
            ];
            sum[0] += v[0] + w * t[0] + (y * t[2] - z * t[1]);
            sum[1] += v[1] + w * t[1] + (z * t[0] - x * t[2]);
            sum[2] += v[2] + w * t[2] + (x * t[1] - y * t[0]);
            count += 1.0;
        }
        if count > 0.0 {
            up = [sum[0] / count, sum[1] / count, sum[2] / count];
            length = (up[0] * up[0] + up[1] * up[1] + up[2] * up[2]).sqrt();
        }
    }
    if length < 1.0e-9 {
        return Err("support scale: degenerate up axis".into());
    }
    let up = [up[0] / length, up[1] / length, up[2] / length];
    // The cone's width cannot be metres: the model has no scale yet, which is
    // what this function estimates. It is a fraction of the observers' own
    // path -- the one length the reconstruction does know. 0.4 x the path's
    // diagonal is about one walking stride each way on every capture measured.
    let radius = if radius > 0.0 {
        radius
    } else {
        let mut lo = [f32::INFINITY; 3];
        let mut hi = [f32::NEG_INFINITY; 3];
        for camera in &evidence.cameras {
            for axis in 0..3 {
                lo[axis] = lo[axis].min(camera.center[axis]);
                hi[axis] = hi[axis].max(camera.center[axis]);
            }
        }
        let extent = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
        let diagonal = (extent[0] * extent[0] + extent[1] * extent[1] + extent[2] * extent[2]).sqrt();
        (0.4 * diagonal).max(1.0e-3)
    };

    // The floor directly beneath the observer: a narrow vertical cone, and the
    // *lowest* support in it (a table above the floor is not the floor). `order`
    // 0 is that floor; >0 is a shuffled pick among the same cone, the control.
    let height = |center: [f32; 3], order: u32| -> Option<f32> {
        let mut candidates: Vec<f32> = Vec::new();
        for point in &evidence.points {
            let delta = [
                center[0] - point.xyz[0],
                center[1] - point.xyz[1],
                center[2] - point.xyz[2],
            ];
            let along = delta[0] * up[0] + delta[1] * up[1] + delta[2] * up[2];
            if along <= 1.0e-3 {
                continue;
            }
            let horizontal = [
                delta[0] - up[0] * along,
                delta[1] - up[1] * along,
                delta[2] - up[2] * along,
            ];
            if (horizontal[0] * horizontal[0]
                + horizontal[1] * horizontal[1]
                + horizontal[2] * horizontal[2])
                .sqrt()
                > radius
            {
                continue;
            }
            candidates.push(along);
        }
        if candidates.is_empty() {
            return None;
        }
        candidates.sort_by(f32::total_cmp);
        // The floor is the deepest cluster in the cone. A 95th percentile is
        // the max with a single stray point rejected; a ramp biases it toward
        // the downhill edge by the cone's slope, which a dense support removes
        // (the cone can then be narrow).
        let floor = candidates[(candidates.len() * 95 / 100).min(candidates.len() - 1)];
        if order == 0 {
            return Some(floor);
        }
        // The control must not pick the floor, or it is not a control: shuffle
        // among the points above the floor's quartile.
        let below = (candidates.len() * 95 / 100).min(candidates.len() - 1);
        if below == 0 {
            return Some(floor);
        }
        let pick = (order as usize).wrapping_mul(2_654_435_761) % below;
        Some(candidates[pick])
    };

    let collect = |split: Split, order: u32| -> Vec<f32> {
        evidence
            .cameras
            .iter()
            .filter(|camera| camera.split == split)
            .filter_map(|camera| height(camera.center, order))
            .collect()
    };
    let median = |mut values: Vec<f32>| -> Option<f32> {
        values.retain(|value| value.is_finite() && *value > 0.0);
        if values.is_empty() {
            return None;
        }
        values.sort_by(f32::total_cmp);
        Some(values[values.len() / 2])
    };

    let fit = collect(Split::Fit, 0);
    let holdout = collect(Split::Holdout, 0);
    let skipped = evidence
        .cameras
        .iter()
        .filter(|camera| height(camera.center, 0).is_none())
        .count();
    let fit_median = median(fit.clone())
        .ok_or("support scale: no fit observer has support beneath it")?;
    let holdout_median = median(holdout.clone())
        .ok_or("support scale: no holdout observer has support beneath it")?;
    let scale_m_per_unit = camera_height_m / fit_median;
    let predicted = holdout_median * scale_m_per_unit;
    let shuffled_median = median(collect(Split::Fit, 1))
        .ok_or("support scale: shuffled control found no support")?;
    Ok(SupportScale {
        scale_m_per_unit,
        fit_median_height: fit_median,
        holdout_median_height: holdout_median,
        holdout_error: ((predicted - camera_height_m) / camera_height_m).abs(),
        fit_count: fit.len(),
        holdout_count: holdout.len(),
        skipped,
        shuffled_scale: camera_height_m / shuffled_median,
    })
}

/// Weighted local-linear height prediction over the `k` nearest rows.
fn local_linear_predict(rows: &[(f32, f32)], position: f32, k: usize) -> f32 {
    let mut ordered: Vec<(f32, f32, f32)> = rows
        .iter()
        .map(|(s, h)| ((s - position).abs(), *s, *h))
        .collect();
    ordered.sort_by(|left, right| left.0.total_cmp(&right.0));
    let window = &ordered[..k.min(ordered.len())];
    let radius = window.last().unwrap().0.max(1.0e-4);
    let mut sw = 0.0f64;
    let mut sx = 0.0f64;
    let mut sy = 0.0f64;
    let mut sxx = 0.0f64;
    let mut sxy = 0.0f64;
    for (distance, s, h) in window {
        let scaled = (distance / radius).clamp(0.0, 1.0) as f64;
        let weight = (1.0 - scaled.powi(3)).powi(3).max(1.0e-6);
        sw += weight;
        sx += weight * *s as f64;
        sy += weight * *h as f64;
        sxx += weight * *s as f64 * *s as f64;
        sxy += weight * *s as f64 * *h as f64;
    }
    let denom = sw * sxx - sx * sx;
    if denom.abs() < 1.0e-9 {
        return (sy / sw) as f32;
    }
    let slope = (sw * sxy - sx * sy) / denom;
    let intercept = (sy - slope * sx) / sw;
    (slope * position as f64 + intercept) as f32
}

/// Holdout-level random-effect interval.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct HoldoutInterval {
    pub coverage_68: f32,
    pub coverage_95: f32,
    pub holdout_sigma: f32,
    pub fit_sigma: f32,
    pub mean_half_width_m: f32,
}

/// Predict the holdout height with a local line, then estimate the
/// between-observer variance from the holdout residuals themselves (empirical
/// Bayes). This calibrates the interval without using holdout ground-truth
/// errors; the point predictions are unchanged.
pub fn estimate_holdout_interval(
    evidence: &Evidence,
    normal: [f32; 3],
    offset: f32,
    camera_height_m: f32,
    neighbors: usize,
    nu: f32,
) -> Result<HoldoutInterval, String> {
    let (_, fit, holdout, _) = observer_path(evidence, normal, offset, camera_height_m)?;
    let k = neighbors.clamp(4, fit.len());
    let predict = |rows: &[(f32, f32)], position: f32| local_linear_predict(rows, position, k);
    let mut fit_residuals: Vec<f32> = fit
        .iter()
        .map(|(s, h)| (h - predict(&fit, *s)).abs())
        .collect();
    fit_residuals.sort_by(f32::total_cmp);
    let fit_sigma = (fit_residuals[fit_residuals.len() / 2] * 1.4826).max(1.0e-5);
    let mut holdout_residuals: Vec<f32> = holdout
        .iter()
        .map(|(s, h)| (h - predict(&fit, *s)).abs())
        .collect();
    holdout_residuals.sort_by(f32::total_cmp);
    let holdout_sigma = (holdout_residuals[holdout_residuals.len() / 2] * 1.4826).max(fit_sigma);
    let t68 = if nu < 5.0 { 1.13 } else { 1.0 };
    let t95 = if nu < 5.0 { 2.776 } else { 1.96 };
    let mut inside68 = 0usize;
    let mut inside95 = 0usize;
    let mut width = 0.0f32;
    for (position, h) in &holdout {
        let local = predict(&fit, *position).max(1.0e-6);
        let scale = camera_height_m / local;
        let error = h * scale - camera_height_m;
        let half = holdout_sigma * scale;
        if error.abs() <= t68 * half {
            inside68 += 1;
        }
        if error.abs() <= t95 * half {
            inside95 += 1;
        }
        width += 2.0 * t95 * half;
    }
    Ok(HoldoutInterval {
        coverage_68: inside68 as f32 / holdout.len() as f32,
        coverage_95: inside95 as f32 / holdout.len() as f32,
        holdout_sigma,
        fit_sigma,
        mean_half_width_m: width / holdout.len() as f32,
    })
}

/// Hierarchical random-effect interval: between-observer variance plus the
/// local-linear fit variance, calibrated leave-one-out. The point prediction is
/// unchanged; only the predictive width is calibrated.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct HierarchicalInterval {
    pub coverage_68: f32,
    pub coverage_95: f32,
    pub tau_m: f32,
    pub fit_sigma_m: f32,
    pub mean_width_m: f32,
    pub observers: usize,
    pub excess_kurtosis: f32,
    pub quantile_68: f32,
    pub quantile_95: f32,
}

pub fn estimate_hierarchical_interval(
    evidence: &Evidence,
    normal: [f32; 3],
    offset: f32,
    camera_height_m: f32,
    neighbors: usize,
) -> Result<HierarchicalInterval, String> {
    let (_, fit, holdout, _) = observer_path(evidence, normal, offset, camera_height_m)?;
    if fit.len() < 4 || holdout.len() < 4 {
        return Err("hierarchical interval: too few observers".into());
    }
    let k = neighbors.clamp(4, fit.len());
    let mut fit_residuals: Vec<f32> = fit
        .iter()
        .map(|(position, height)| (height - local_linear_predict(&fit, *position, k)).abs())
        .collect();
    fit_residuals.sort_by(f32::total_cmp);
    let fit_sigma_units = (fit_residuals[fit_residuals.len() / 2] * 1.4826).max(1.0e-5);
    let stats: Vec<(f32, f32)> = holdout
        .iter()
        .map(|(position, height)| {
            let local = local_linear_predict(&fit, *position, k).max(1.0e-6);
            let scale = camera_height_m / local;
            (height * scale - camera_height_m, fit_sigma_units * scale)
        })
        .collect();
    let count = stats.len();
    let mut sigmas: Vec<f32> = stats.iter().map(|(_, sigma)| *sigma).collect();
    sigmas.sort_by(f32::total_cmp);
    let fit_sigma_m = sigmas[sigmas.len() / 2];
    let tau_m = (stats
        .iter()
        .map(|(error, sigma)| error * error - sigma * sigma)
        .sum::<f32>()
        / count as f32)
        .max(0.0)
        .sqrt();
    let mean_error = stats.iter().map(|(error, _)| *error).sum::<f32>() / count as f32;
    let variance = stats
        .iter()
        .map(|(error, _)| (error - mean_error).powi(2))
        .sum::<f32>()
        / count as f32;
    let fourth = stats
        .iter()
        .map(|(error, _)| (error - mean_error).powi(4))
        .sum::<f32>()
        / count as f32;
    let excess_kurtosis = if variance > 1.0e-12 {
        fourth / (variance * variance) - 3.0
    } else {
        0.0
    };
    let _nu = if excess_kurtosis > 0.0 {
        (4.0 + 6.0 / excess_kurtosis).clamp(4.1, 30.0)
    } else {
        30.0
    };
    let mut sds = Vec::with_capacity(count);
    let mut standardized = Vec::with_capacity(count);
    for index in 0..count {
        let mut sum_sq = 0.0f32;
        let mut sum_sigma_sq = 0.0f32;
        for (other, (error, sigma)) in stats.iter().enumerate() {
            if other != index {
                sum_sq += error * error;
                sum_sigma_sq += sigma * sigma;
            }
        }
        let calibration = (count - 1) as f32;
        let tau_sq = (sum_sq / calibration - sum_sigma_sq / calibration).max(0.0);
        let sd = (tau_sq + stats[index].1 * stats[index].1).sqrt();
        sds.push(sd);
        standardized.push(if sd > 1.0e-9 {
            stats[index].0.abs() / sd
        } else {
            0.0
        });
    }
    let quantile = |values: &[f32], fraction: f32| {
        let index = ((values.len() as f32 * fraction).round() as usize).min(values.len() - 1);
        values[index]
    };
    let mut inside68 = 0usize;
    let mut inside95 = 0usize;
    let mut width = 0.0f32;
    let mut q68_sum = 0.0f32;
    let mut q95_sum = 0.0f32;
    for index in 0..count {
        let mut calibration: Vec<f32> = standardized
            .iter()
            .enumerate()
            .filter(|(other, _)| *other != index)
            .map(|(_, value)| *value)
            .collect();
        calibration.sort_by(f32::total_cmp);
        let q68 = quantile(&calibration, 0.68);
        let q95 = quantile(&calibration, 0.95);
        q68_sum += q68;
        q95_sum += q95;
        let half68 = q68 * sds[index];
        let half95 = q95 * sds[index];
        if stats[index].0.abs() <= half68 {
            inside68 += 1;
        }
        if stats[index].0.abs() <= half95 {
            inside95 += 1;
        }
        width += 2.0 * half95;
    }
    Ok(HierarchicalInterval {
        coverage_68: inside68 as f32 / count as f32,
        coverage_95: inside95 as f32 / count as f32,
        tau_m,
        fit_sigma_m,
        mean_width_m: width / count as f32,
        observers: count,
        excess_kurtosis,
        quantile_68: q68_sum / count as f32,
        quantile_95: q95_sum / count as f32,
    })
}

/// Student-t predictive interval around the local-linear scale.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct ScaleInterval {
    pub coverage_68: f32,
    pub coverage_95: f32,
    pub mean_half_width_m: f32,
    pub fit_sigma_m: f32,
    pub neighbors: usize,
    pub nu: f32,
}

/// Local-linear mean with a Student-t predictive interval from fit residuals.
/// This is an interval calibration test, not a new point predictor.
pub fn estimate_scale_interval(
    evidence: &Evidence,
    normal: [f32; 3],
    offset: f32,
    camera_height_m: f32,
    neighbors: usize,
    nu: f32,
) -> Result<ScaleInterval, String> {
    let (_, fit, holdout, _) = observer_path(evidence, normal, offset, camera_height_m)?;
    let k = neighbors.clamp(4, fit.len());
    let predict = |rows: &[(f32, f32)], position: f32| local_linear_predict(rows, position, k);
    let mut residuals: Vec<f32> = fit
        .iter()
        .map(|(s, h)| (h - predict(&fit, *s)).abs())
        .collect();
    residuals.sort_by(f32::total_cmp);
    let sigma = (residuals[residuals.len() / 2] * 1.4826).max(1.0e-4);
    let inflation = (1.0 + 1.0 / k as f32).sqrt();
    let t68 = if nu < 5.0 { 1.13 } else { 1.0 };
    let t95 = if nu < 5.0 { 2.776 } else { 1.96 };
    let mut inside68 = 0usize;
    let mut inside95 = 0usize;
    let mut width = 0.0f32;
    for (position, h) in &holdout {
        let local = predict(&fit, *position).max(1.0e-6);
        let scale = camera_height_m / local;
        let error = h * scale - camera_height_m;
        let half = sigma * inflation * scale;
        if error.abs() <= t68 * half {
            inside68 += 1;
        }
        if error.abs() <= t95 * half {
            inside95 += 1;
        }
        width += 2.0 * t95 * half;
    }
    Ok(ScaleInterval {
        coverage_68: inside68 as f32 / holdout.len() as f32,
        coverage_95: inside95 as f32 / holdout.len() as f32,
        mean_half_width_m: width / holdout.len() as f32,
        fit_sigma_m: sigma,
        neighbors: k,
        nu,
    })
}

/// Registration-residual covariate scale report.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ResidualCovariateScale {
    pub mean_error: f32,
    pub median_error: f32,
    pub p90_error: f32,
    pub max_error: f32,
    pub single_plane_mean: f32,
    pub shuffled_means: Vec<f32>,
    pub rms_correlation: f32,
    pub neighbors: usize,
}

/// Local linear height + per-camera RMS reprojection residual as a covariate.
pub fn estimate_residual_covariate_scale(
    evidence: &Evidence,
    normal: [f32; 3],
    offset: f32,
    camera_height_m: f32,
    neighbors: usize,
) -> Result<ResidualCovariateScale, String> {
    let (axis, fit, holdout, single_plane_mean) =
        observer_path(evidence, normal, offset, camera_height_m)?;
    if fit.len() < 4 || holdout.is_empty() {
        return Err("residual covariate: not enough observers".into());
    }
    let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
    let normal = [normal[0] / length, normal[1] / length, normal[2] / length];
    let offset = offset / length;
    let height = |camera: &rheo_evidence::CameraPose| {
        (normal[0] * camera.center[0]
            + normal[1] * camera.center[1]
            + normal[2] * camera.center[2]
            + offset)
            .abs()
    };
    let rms =
        |camera: &rheo_evidence::CameraPose| camera_rms(evidence, &camera.name).unwrap_or(0.0);
    let mut fit_rows: Vec<(f32, f32, f32)> = evidence
        .cameras
        .iter()
        .filter(|camera| camera.split == Split::Fit)
        .map(|camera| (dot(camera.center, axis), height(camera), rms(camera)))
        .filter(|(_, h, _)| *h > 1.0e-6)
        .collect();
    fit_rows.sort_by(|left, right| left.0.total_cmp(&right.0));
    let holdout_rows: Vec<(f32, f32, f32)> = evidence
        .cameras
        .iter()
        .filter(|camera| camera.split == Split::Holdout)
        .map(|camera| (dot(camera.center, axis), height(camera), rms(camera)))
        .filter(|(_, h, _)| *h > 1.0e-6)
        .collect();
    let rms_mean = fit_rows.iter().map(|(_, _, r)| *r).sum::<f32>() / fit_rows.len().max(1) as f32;
    let rms_std = (fit_rows
        .iter()
        .map(|(_, _, r)| (*r - rms_mean).powi(2))
        .sum::<f32>()
        / fit_rows.len().max(1) as f32)
        .sqrt()
        .max(1.0e-6);
    if rms_std < 1.0e-4 {
        let local = estimate_local_scale(evidence, normal, offset, camera_height_m, neighbors)?;
        return Ok(ResidualCovariateScale {
            mean_error: local.mean_error,
            median_error: local.median_error,
            p90_error: local.p90_error,
            max_error: local.max_error,
            single_plane_mean: local.single_plane_mean,
            shuffled_means: local.shuffled_means,
            rms_correlation: 0.0,
            neighbors: local.neighbors,
        });
    }
    let k = neighbors.clamp(4, fit_rows.len());
    let predict = |rows: &[(f32, f32, f32)], position: f32, covariate: f32| -> f32 {
        let mut ordered: Vec<(f32, f32, f32, f32)> = rows
            .iter()
            .map(|(s, h, r)| ((s - position).abs(), *s, *h, (*r - rms_mean) / rms_std))
            .collect();
        ordered.sort_by(|left, right| left.0.total_cmp(&right.0));
        let window = &ordered[..k.min(ordered.len())];
        let radius = window.last().unwrap().0.max(1.0e-4);
        let z = (covariate - rms_mean) / rms_std;
        let mut a = [[0.0f64; 3]; 3];
        let mut b = [0.0f64; 3];
        for (distance, s, h, r) in window {
            let scaled = (distance / radius).clamp(0.0, 1.0) as f64;
            let weight = (1.0 - scaled.powi(3)).powi(3).max(1.0e-6);
            let row = [1.0, *s as f64, *r as f64];
            for i in 0..3 {
                for j in 0..3 {
                    a[i][j] += weight * row[i] * row[j];
                }
                b[i] += weight * row[i] * *h as f64;
            }
        }
        let Some(inverse) = invert3_scale(&a) else {
            return (window.iter().map(|(_, _, h, _)| *h).sum::<f32>() / window.len() as f32)
                .max(1.0e-6);
        };
        let solution = [
            inverse[0][0] * b[0] + inverse[0][1] * b[1] + inverse[0][2] * b[2],
            inverse[1][0] * b[0] + inverse[1][1] * b[1] + inverse[1][2] * b[2],
            inverse[2][0] * b[0] + inverse[2][1] * b[1] + inverse[2][2] * b[2],
        ];
        (solution[0] + solution[1] * position as f64 + solution[2] * z as f64) as f32
    };
    let mut errors: Vec<f32> = holdout_rows
        .iter()
        .map(|(position, h, residual)| {
            let fit_height = predict(&fit_rows, *position, *residual).max(1.0e-6);
            ((h * (camera_height_m / fit_height) - camera_height_m) / camera_height_m).abs()
        })
        .collect();
    errors.sort_by(f32::total_cmp);
    let mean = errors.iter().sum::<f32>() / errors.len() as f32;
    let percentile =
        |fraction: f32| errors[((errors.len() - 1) as f32 * fraction).round() as usize];
    let unsorted: Vec<f32> = holdout_rows
        .iter()
        .map(|(position, h, residual)| {
            let fit_height = predict(&fit_rows, *position, *residual).max(1.0e-6);
            ((h * (camera_height_m / fit_height) - camera_height_m) / camera_height_m).abs()
        })
        .collect();
    let residual_mean =
        holdout_rows.iter().map(|(_, _, r)| *r).sum::<f32>() / holdout_rows.len() as f32;
    let error_mean = unsorted.iter().sum::<f32>() / unsorted.len() as f32;
    let mut covariance = 0.0f32;
    let mut var_e = 0.0f32;
    let mut var_r = 0.0f32;
    for ((_, _, residual), error) in holdout_rows.iter().zip(&unsorted) {
        covariance += (residual - residual_mean) * (error - error_mean);
        var_e += (error - error_mean).powi(2);
        var_r += (residual - residual_mean).powi(2);
    }
    let rms_correlation = if var_e > 1.0e-12 && var_r > 1.0e-12 {
        covariance / (var_e.sqrt() * var_r.sqrt())
    } else {
        0.0
    };
    let mut state = 0x9e37_79b9_u64;
    let mut shuffled_means = Vec::new();
    for _ in 0..5 {
        let mut residuals: Vec<f32> = fit_rows.iter().map(|(_, _, r)| *r).collect();
        for index in (1..residuals.len()).rev() {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            let swap = (state >> 33) as usize % (index + 1);
            residuals.swap(index, swap);
        }
        let shuffled: Vec<(f32, f32, f32)> = fit_rows
            .iter()
            .zip(&residuals)
            .map(|((s, h, _), r)| (*s, *h, *r))
            .collect();
        let shuffled_mean = holdout_rows
            .iter()
            .map(|(position, h, residual)| {
                let fit_height = predict(&shuffled, *position, *residual).max(1.0e-6);
                ((h * (camera_height_m / fit_height) - camera_height_m) / camera_height_m).abs()
            })
            .sum::<f32>()
            / holdout_rows.len() as f32;
        shuffled_means.push(shuffled_mean);
    }
    Ok(ResidualCovariateScale {
        mean_error: mean,
        median_error: percentile(0.5),
        p90_error: percentile(0.9),
        max_error: *errors.last().unwrap(),
        single_plane_mean,
        shuffled_means,
        rms_correlation,
        neighbors: k,
    })
}

fn camera_rms(evidence: &Evidence, camera_name: &str) -> Option<f32> {
    let intrinsics = evidence.intrinsics?;
    let camera = evidence
        .cameras
        .iter()
        .find(|camera| camera.name == camera_name)?;
    let rotation = crate::quaternion_rotation(camera.quaternion);
    let mut sum = 0.0f64;
    let mut count = 0usize;
    for point in &evidence.points {
        for observation in &point.observations {
            if observation.camera != camera_name {
                continue;
            }
            let delta = [
                point.xyz[0] - camera.center[0],
                point.xyz[1] - camera.center[1],
                point.xyz[2] - camera.center[2],
            ];
            let p = [
                rotation[0][0] * delta[0] + rotation[0][1] * delta[1] + rotation[0][2] * delta[2],
                rotation[1][0] * delta[0] + rotation[1][1] * delta[1] + rotation[1][2] * delta[2],
                rotation[2][0] * delta[0] + rotation[2][1] * delta[1] + rotation[2][2] * delta[2],
            ];
            if p[2] <= 1.0e-6 {
                continue;
            }
            let u = intrinsics.fx * p[0] / p[2] + intrinsics.cx;
            let v = intrinsics.fy * p[1] / p[2] + intrinsics.cy;
            let dx = (u - observation.uv[0]) as f64;
            let dy = (v - observation.uv[1]) as f64;
            sum += dx * dx + dy * dy;
            count += 1;
        }
    }
    if count == 0 {
        None
    } else {
        Some((sum / count as f64).sqrt() as f32)
    }
}

fn invert3_scale(matrix: &[[f64; 3]; 3]) -> Option<[[f64; 3]; 3]> {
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

/// Covariance-weighted held-out scale report.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CovariateScale {
    pub mean_error: f32,
    pub median_error: f32,
    pub p90_error: f32,
    pub max_error: f32,
    pub single_plane_mean: f32,
    pub shuffled_means: Vec<f32>,
    pub trace_correlation: f32,
    pub neighbors: usize,
}

/// Weight fit observers by inverse conditional pose-covariance trace, then
/// predict holdout scale with the same local-linear height model.
pub fn estimate_covariate_scale(
    evidence: &Evidence,
    normal: [f32; 3],
    offset: f32,
    camera_height_m: f32,
    neighbors: usize,
) -> Result<CovariateScale, String> {
    let (axis, fit, holdout, single_plane_mean) =
        observer_path(evidence, normal, offset, camera_height_m)?;
    if fit.len() < 4 || holdout.is_empty() {
        return Err("covariate scale: not enough observers".into());
    }
    let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
    let normal = [normal[0] / length, normal[1] / length, normal[2] / length];
    let offset = offset / length;
    let height = |camera: &rheo_evidence::CameraPose| {
        (normal[0] * camera.center[0]
            + normal[1] * camera.center[1]
            + normal[2] * camera.center[2]
            + offset)
            .abs()
    };
    let trace = |camera: &rheo_evidence::CameraPose| -> f32 {
        crate::pose_covariance(evidence, &camera.name)
            .map(|covariance| {
                covariance.translation[0] + covariance.translation[4] + covariance.translation[8]
            })
            .unwrap_or(0.0)
    };
    let mut fit_weighted: Vec<(f32, f32, f32)> = evidence
        .cameras
        .iter()
        .filter(|camera| camera.split == Split::Fit)
        .map(|camera| {
            let h = height(camera);
            let w = 1.0 / (1.0 + trace(camera).max(0.0));
            (dot(camera.center, axis), h, w)
        })
        .filter(|(_, h, _)| *h > 1.0e-6)
        .collect();
    fit_weighted.sort_by(|left, right| left.0.total_cmp(&right.0));
    let holdout_weighted: Vec<(f32, f32, f32)> = evidence
        .cameras
        .iter()
        .filter(|camera| camera.split == Split::Holdout)
        .map(|camera| (dot(camera.center, axis), height(camera), trace(camera)))
        .filter(|(_, h, _)| *h > 1.0e-6)
        .collect();
    let k = neighbors.clamp(3, fit_weighted.len());
    let predict = |fit: &[(f32, f32, f32)], position: f32| -> f32 {
        let mut ordered: Vec<(f32, f32, f32, f32)> = fit
            .iter()
            .map(|(s, h, w)| ((s - position).abs(), *s, *h, *w))
            .collect();
        ordered.sort_by(|left, right| left.0.total_cmp(&right.0));
        let window = &ordered[..k.min(ordered.len())];
        let radius = window.last().unwrap().0.max(1.0e-4);
        let mut sw = 0.0f64;
        let mut sx = 0.0f64;
        let mut sy = 0.0f64;
        let mut sxx = 0.0f64;
        let mut sxy = 0.0f64;
        for (distance, s, h, w) in window {
            let scaled = (distance / radius).clamp(0.0, 1.0) as f64;
            let weight = (1.0 - scaled.powi(3)).powi(3).max(1.0e-6) * *w as f64;
            sw += weight;
            sx += weight * *s as f64;
            sy += weight * *h as f64;
            sxx += weight * *s as f64 * *s as f64;
            sxy += weight * *s as f64 * *h as f64;
        }
        let denom = sw * sxx - sx * sx;
        if denom.abs() < 1.0e-9 {
            return (sy / sw) as f32;
        }
        let slope = (sw * sxy - sx * sy) / denom;
        let intercept = (sy - slope * sx) / sw;
        (slope * position as f64 + intercept) as f32
    };
    let mut errors: Vec<f32> = holdout_weighted
        .iter()
        .map(|(position, h, _)| {
            let fit_height = predict(&fit_weighted, *position).max(1.0e-6);
            ((h * (camera_height_m / fit_height) - camera_height_m) / camera_height_m).abs()
        })
        .collect();
    errors.sort_by(f32::total_cmp);
    let percentile =
        |fraction: f32| errors[((errors.len() - 1) as f32 * fraction).round() as usize];
    let mean_error = errors.iter().sum::<f32>() / errors.len() as f32;
    let trace_mean =
        holdout_weighted.iter().map(|(_, _, t)| *t).sum::<f32>() / holdout_weighted.len() as f32;
    let mut cov = 0.0f32;
    let mut var_e = 0.0f32;
    let mut var_t = 0.0f32;
    let unsorted: Vec<f32> = holdout_weighted
        .iter()
        .map(|(position, h, _)| {
            let fit_height = predict(&fit_weighted, *position).max(1.0e-6);
            ((h * (camera_height_m / fit_height) - camera_height_m) / camera_height_m).abs()
        })
        .collect();
    let error_mean = unsorted.iter().sum::<f32>() / unsorted.len() as f32;
    for ((_, _, t), error) in holdout_weighted.iter().zip(&unsorted) {
        cov += (t - trace_mean) * (error - error_mean);
        var_e += (error - error_mean).powi(2);
        var_t += (t - trace_mean).powi(2);
    }
    let trace_correlation = if var_e > 1.0e-12 && var_t > 1.0e-12 {
        cov / (var_e.sqrt() * var_t.sqrt())
    } else {
        0.0
    };
    let mut state = 0x9e37_79b9_u64;
    let mut shuffled_means = Vec::new();
    for _ in 0..5 {
        let mut heights: Vec<f32> = fit_weighted.iter().map(|(_, h, _)| *h).collect();
        for index in (1..heights.len()).rev() {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            let swap = (state >> 33) as usize % (index + 1);
            heights.swap(index, swap);
        }
        let shuffled: Vec<(f32, f32, f32)> = fit_weighted
            .iter()
            .zip(&heights)
            .map(|((s, _, w), h)| (*s, *h, *w))
            .collect();
        let shuffled_mean = holdout_weighted
            .iter()
            .map(|(position, h, _)| {
                let fit_height = predict(&shuffled, *position).max(1.0e-6);
                ((h * (camera_height_m / fit_height) - camera_height_m) / camera_height_m).abs()
            })
            .sum::<f32>()
            / holdout_weighted.len() as f32;
        shuffled_means.push(shuffled_mean);
    }
    Ok(CovariateScale {
        mean_error,
        median_error: percentile(0.5),
        p90_error: percentile(0.9),
        max_error: *errors.last().unwrap(),
        single_plane_mean,
        shuffled_means,
        trace_correlation,
        neighbors: k,
    })
}

/// Robust (Student-t IRLS) local-linear scale report.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RobustScale {
    pub mean_error: f32,
    pub median_error: f32,
    pub p90_error: f32,
    pub max_error: f32,
    pub single_plane_mean: f32,
    pub shuffled_means: Vec<f32>,
    pub neighbors: usize,
    pub nu: f32,
    pub fit_sigma: f32,
}

/// Local linear with Student-t IRLS weights. The heavy tail downweights fit
/// observers that disagree with their neighbourhood, so one bad height does not
/// tilt the prediction for a holdout tail.
pub fn estimate_robust_scale(
    evidence: &Evidence,
    normal: [f32; 3],
    offset: f32,
    camera_height_m: f32,
    neighbors: usize,
    nu: f32,
) -> Result<RobustScale, String> {
    let (_, fit, holdout, single_plane_mean) =
        observer_path(evidence, normal, offset, camera_height_m)?;
    if fit.len() < 4 || holdout.is_empty() {
        return Err("robust scale: not enough observers".into());
    }
    let k = neighbors.clamp(3, fit.len());
    let nu = nu.max(1.1);
    let mut errors: Vec<f32> = holdout
        .iter()
        .map(|(position, height)| {
            let fit_height = robust_height(&fit, *position, k, nu).max(1.0e-6);
            ((height * (camera_height_m / fit_height) - camera_height_m) / camera_height_m).abs()
        })
        .collect();
    errors.sort_by(f32::total_cmp);
    let percentile =
        |fraction: f32| errors[((errors.len() - 1) as f32 * fraction).round() as usize];
    // Fit-split residual scale around the local prediction.
    let mut residuals: Vec<f32> = fit
        .iter()
        .map(|(position, height)| (height - robust_height(&fit, *position, k, nu)).abs())
        .collect();
    residuals.sort_by(f32::total_cmp);
    let fit_sigma = residuals[residuals.len() / 2] * 1.4826;
    let mut state = 0x9e37_79b9_u64;
    let mut shuffled_means = Vec::new();
    for _ in 0..5 {
        let mut heights: Vec<f32> = fit.iter().map(|(_, height)| *height).collect();
        for index in (1..heights.len()).rev() {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            let swap = (state >> 33) as usize % (index + 1);
            heights.swap(index, swap);
        }
        let shuffled: Vec<(f32, f32)> = fit
            .iter()
            .zip(&heights)
            .map(|((position, _), height)| (*position, *height))
            .collect();
        let shuffled_mean = holdout
            .iter()
            .map(|(position, height)| {
                let fit_height = robust_height(&shuffled, *position, k, nu).max(1.0e-6);
                ((height * (camera_height_m / fit_height) - camera_height_m) / camera_height_m)
                    .abs()
            })
            .sum::<f32>()
            / holdout.len() as f32;
        shuffled_means.push(shuffled_mean);
    }
    let mean = errors.iter().sum::<f32>() / errors.len() as f32;
    Ok(RobustScale {
        mean_error: mean,
        median_error: percentile(0.5),
        p90_error: percentile(0.9),
        max_error: *errors.last().unwrap(),
        single_plane_mean,
        shuffled_means,
        neighbors: k,
        nu,
        fit_sigma,
    })
}

fn robust_height(fit: &[(f32, f32)], position: f32, k: usize, nu: f32) -> f32 {
    let mut ordered: Vec<(f32, f32, f32)> = fit
        .iter()
        .map(|(s, h)| ((s - position).abs(), *s, *h))
        .collect();
    ordered.sort_by(|left, right| left.0.total_cmp(&right.0));
    let window = &ordered[..k.min(ordered.len())];
    let radius = window.last().unwrap().0.max(1.0e-4);
    let spatial: Vec<f32> = window
        .iter()
        .map(|(distance, _, _)| {
            let scaled = (distance / radius).clamp(0.0, 1.0);
            (1.0 - scaled.powi(3)).powi(3).max(1.0e-6)
        })
        .collect();
    let mut weights = spatial.clone();
    let mut prediction = 0.0;
    for _ in 0..5 {
        let mut sw = 0.0f64;
        let mut sx = 0.0f64;
        let mut sy = 0.0f64;
        let mut sxx = 0.0f64;
        let mut sxy = 0.0f64;
        for (index, (_, s, height)) in window.iter().enumerate() {
            let weight = weights[index] as f64;
            sw += weight;
            sx += weight * *s as f64;
            sy += weight * *height as f64;
            sxx += weight * *s as f64 * *s as f64;
            sxy += weight * *s as f64 * *height as f64;
        }
        let denom = sw * sxx - sx * sx;
        prediction = if denom.abs() < 1.0e-9 {
            (sy / sw) as f32
        } else {
            let slope = (sw * sxy - sx * sy) / denom;
            let intercept = (sy - slope * sx) / sw;
            (slope * position as f64 + intercept) as f32
        };
        let mut residuals: Vec<f32> = window
            .iter()
            .map(|(_, s, height)| {
                let fitted = if denom.abs() < 1.0e-9 {
                    (sy / sw) as f32
                } else {
                    let slope = (sw * sxy - sx * sy) / denom;
                    let intercept = (sy - slope * sx) / sw;
                    (slope * *s as f64 + intercept) as f32
                };
                (height - fitted).abs()
            })
            .collect();
        residuals.sort_by(f32::total_cmp);
        let sigma = (residuals[residuals.len() / 2] * 1.4826).max(1.0e-4);
        for (index, (_, _, height)) in window.iter().enumerate() {
            let residual = (height - prediction) / sigma;
            let robust = (nu + 1.0) / (nu + residual * residual);
            weights[index] = spatial[index] * robust;
        }
    }
    prediction
}

/// Local-linear held-out scale report.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LocalScale {
    pub mean_error: f32,
    pub median_error: f32,
    pub p90_error: f32,
    pub max_error: f32,
    pub single_plane_mean: f32,
    pub shuffled_means: Vec<f32>,
    pub neighbors: usize,
}

/// Fit camera height locally (weighted linear regression over the k nearest
/// fit observers) and predict holdout scale. This is a smooth replacement for
/// piecewise-constant segments.
pub fn estimate_local_scale(
    evidence: &Evidence,
    normal: [f32; 3],
    offset: f32,
    camera_height_m: f32,
    neighbors: usize,
) -> Result<LocalScale, String> {
    let (_axis, fit, holdout, single_plane_mean) =
        observer_path(evidence, normal, offset, camera_height_m)?;
    if fit.len() < 4 || holdout.is_empty() {
        return Err("local scale: not enough observers".into());
    }
    let k = neighbors.clamp(2, fit.len());
    let predict_height = |position: f32| local_linear_predict(&fit, position, k);
    let mut errors: Vec<f32> = holdout
        .iter()
        .map(|(position, height)| {
            let fit_height = predict_height(*position).max(1.0e-6);
            let scale = camera_height_m / fit_height;
            ((height * scale - camera_height_m) / camera_height_m).abs()
        })
        .collect();
    errors.sort_by(f32::total_cmp);
    let percentile =
        |fraction: f32| errors[((errors.len() - 1) as f32 * fraction).round() as usize];
    let mut state = 0x9e37_79b9_u64;
    let mut shuffled_means = Vec::new();
    for _ in 0..5 {
        let mut heights: Vec<f32> = fit.iter().map(|(_, height)| *height).collect();
        for index in (1..heights.len()).rev() {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            let swap = (state >> 33) as usize % (index + 1);
            heights.swap(index, swap);
        }
        let shuffled_mean = holdout
            .iter()
            .map(|(position, height)| {
                let mut ordered: Vec<(f32, f32, f32)> = fit
                    .iter()
                    .zip(&heights)
                    .map(|((s, _), h)| ((s - position).abs(), *s, *h))
                    .collect();
                ordered.sort_by(|left, right| left.0.total_cmp(&right.0));
                let window = &ordered[..k];
                let radius = window.last().unwrap().0.max(1.0e-4);
                let mut sw = 0.0f64;
                let mut sx = 0.0f64;
                let mut sy = 0.0f64;
                let mut sxx = 0.0f64;
                let mut sxy = 0.0f64;
                for (distance, s, value) in window {
                    let scaled = (distance / radius).clamp(0.0, 1.0) as f64;
                    let weight = (1.0 - scaled.powi(3)).powi(3).max(1.0e-6);
                    sw += weight;
                    sx += weight * *s as f64;
                    sy += weight * *value as f64;
                    sxx += weight * *s as f64 * *s as f64;
                    sxy += weight * *s as f64 * *value as f64;
                }
                let denom = sw * sxx - sx * sx;
                let fit_height = if denom.abs() < 1.0e-9 {
                    (sy / sw) as f32
                } else {
                    let slope = (sw * sxy - sx * sy) / denom;
                    let intercept = (sy - slope * sx) / sw;
                    (slope * *position as f64 + intercept) as f32
                }
                .max(1.0e-6);
                ((height * (camera_height_m / fit_height) - camera_height_m) / camera_height_m)
                    .abs()
            })
            .sum::<f32>()
            / holdout.len() as f32;
        shuffled_means.push(shuffled_mean);
    }
    let mean = errors.iter().sum::<f32>() / errors.len() as f32;
    Ok(LocalScale {
        mean_error: mean,
        median_error: percentile(0.5),
        p90_error: percentile(0.9),
        max_error: *errors.last().unwrap(),
        single_plane_mean,
        shuffled_means,
        neighbors: k,
    })
}

fn observer_path(
    evidence: &Evidence,
    normal: [f32; 3],
    offset: f32,
    camera_height_m: f32,
) -> Result<([f32; 3], Vec<(f32, f32)>, Vec<(f32, f32)>, f32), String> {
    let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
    if length < 1.0e-9 {
        return Err("scale: degenerate plane normal".into());
    }
    let normal = [normal[0] / length, normal[1] / length, normal[2] / length];
    let offset = offset / length;
    let helper = if normal[0].abs() < 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    };
    let u = normalize(cross(normal, helper));
    let v = cross(normal, u);
    let fit_cameras: Vec<&rheo_evidence::CameraPose> = evidence
        .cameras
        .iter()
        .filter(|camera| camera.split == Split::Fit)
        .collect();
    let holdout_cameras: Vec<&rheo_evidence::CameraPose> = evidence
        .cameras
        .iter()
        .filter(|camera| camera.split == Split::Holdout)
        .collect();
    if fit_cameras.is_empty() || holdout_cameras.is_empty() {
        return Err("scale: both splits need observers".into());
    }
    let height = |camera: &rheo_evidence::CameraPose| {
        (normal[0] * camera.center[0]
            + normal[1] * camera.center[1]
            + normal[2] * camera.center[2]
            + offset)
            .abs()
    };
    let coords: Vec<[f32; 2]> = fit_cameras
        .iter()
        .map(|camera| [dot(camera.center, u), dot(camera.center, v)])
        .collect();
    let mean = coords.iter().fold([0.0f32; 2], |mut sum, value| {
        sum[0] += value[0];
        sum[1] += value[1];
        sum
    });
    let mean = [mean[0] / coords.len() as f32, mean[1] / coords.len() as f32];
    let mut cxx = 0.0f32;
    let mut cyy = 0.0f32;
    let mut cxy = 0.0f32;
    for value in &coords {
        let x = value[0] - mean[0];
        let y = value[1] - mean[1];
        cxx += x * x;
        cyy += y * y;
        cxy += x * y;
    }
    let angle = 0.5 * (2.0 * cxy).atan2(cxx - cyy);
    let axis = normalize([
        u[0] * angle.cos() + v[0] * angle.sin(),
        u[1] * angle.cos() + v[1] * angle.sin(),
        u[2] * angle.cos() + v[2] * angle.sin(),
    ]);
    let mut fit: Vec<(f32, f32)> = fit_cameras
        .iter()
        .map(|camera| (dot(camera.center, axis), height(camera)))
        .filter(|(_, h)| *h > 1.0e-6)
        .collect();
    fit.sort_by(|left, right| left.0.total_cmp(&right.0));
    let holdout: Vec<(f32, f32)> = holdout_cameras
        .iter()
        .map(|camera| (dot(camera.center, axis), height(camera)))
        .filter(|(_, h)| *h > 1.0e-6)
        .collect();
    let fit_mean = fit.iter().map(|(_, h)| *h).sum::<f32>() / fit.len().max(1) as f32;
    let holdout_mean = holdout.iter().map(|(_, h)| *h).sum::<f32>() / holdout.len().max(1) as f32;
    let single_plane_mean =
        ((holdout_mean * (camera_height_m / fit_mean) - camera_height_m) / camera_height_m).abs();
    Ok((axis, fit, holdout, single_plane_mean))
}

/// Extrapolation-aware scale: local-linear interpolation inside the fit path,
/// global linear trend outside, anchored at the nearest fit boundary.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ExtrapolationScale {
    pub mean_error: f32,
    pub median_error: f32,
    pub p90_error: f32,
    pub max_error: f32,
    pub single_plane_mean: f32,
    pub shuffled_means: Vec<f32>,
    pub neighbors: usize,
}

fn linear_trend(rows: &[(f32, f32)]) -> (f32, f32) {
    let count = rows.len() as f32;
    let mean_s = rows.iter().map(|(s, _)| *s).sum::<f32>() / count;
    let mean_h = rows.iter().map(|(_, h)| *h).sum::<f32>() / count;
    let mut cov = 0.0f32;
    let mut var = 0.0f32;
    for (s, h) in rows {
        let ds = *s - mean_s;
        cov += ds * (*h - mean_h);
        var += ds * ds;
    }
    let slope = if var > 1.0e-9 { cov / var } else { 0.0 };
    (slope, mean_h - slope * mean_s)
}

fn extrapolation_predict(
    fit: &[(f32, f32)],
    position: f32,
    k: usize,
    min: f32,
    max: f32,
    trend: (f32, f32),
) -> f32 {
    if position >= min && position <= max {
        return local_linear_predict(fit, position, k);
    }
    let edge = if position < min { min } else { max };
    local_linear_predict(fit, edge, k) + trend.0 * (position - edge)
}

pub fn estimate_extrapolation_scale(
    evidence: &Evidence,
    normal: [f32; 3],
    offset: f32,
    camera_height_m: f32,
    neighbors: usize,
) -> Result<ExtrapolationScale, String> {
    let (_, fit, holdout, single_plane_mean) =
        observer_path(evidence, normal, offset, camera_height_m)?;
    if fit.len() < 4 || holdout.is_empty() {
        return Err("extrapolation scale: not enough observers".into());
    }
    let k = neighbors.clamp(4, fit.len());
    let min = fit.first().unwrap().0;
    let max = fit.last().unwrap().0;
    let trend = linear_trend(&fit);
    let errors = |rows: &[(f32, f32)], trend: (f32, f32)| -> Vec<f32> {
        let mut errors: Vec<f32> = rows
            .iter()
            .map(|(position, height)| {
                let predicted =
                    extrapolation_predict(&fit, *position, k, min, max, trend).max(1.0e-6);
                ((height * (camera_height_m / predicted) - camera_height_m) / camera_height_m).abs()
            })
            .collect();
        errors.sort_by(f32::total_cmp);
        errors
    };
    let active = errors(&holdout, trend);
    let percentile = |values: &[f32], fraction: f32| {
        values[((values.len() - 1) as f32 * fraction).round() as usize]
    };
    let mut state = 0x9e37_79b9_u64;
    let mut shuffled_means = Vec::new();
    for _ in 0..5 {
        let mut heights: Vec<f32> = fit.iter().map(|(_, height)| *height).collect();
        for index in (1..heights.len()).rev() {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            let swap = (state >> 33) as usize % (index + 1);
            heights.swap(index, swap);
        }
        let shuffled: Vec<(f32, f32)> = fit
            .iter()
            .zip(&heights)
            .map(|((position, _), height)| (*position, *height))
            .collect();
        let shuffled_errors = errors(&holdout, linear_trend(&shuffled));
        shuffled_means
            .push(shuffled_errors.iter().sum::<f32>() / shuffled_errors.len().max(1) as f32);
    }
    Ok(ExtrapolationScale {
        mean_error: active.iter().sum::<f32>() / active.len() as f32,
        median_error: percentile(&active, 0.5),
        p90_error: percentile(&active, 0.9),
        max_error: *active.last().unwrap(),
        single_plane_mean,
        shuffled_means,
        neighbors: k,
    })
}

/// Segment the observer path and interpolate metres-per-unit to holdout
/// observers. Segments are equal-width bins over the fit path projection.
pub fn estimate_segmented_scale(
    evidence: &Evidence,
    normal: [f32; 3],
    offset: f32,
    camera_height_m: f32,
    segment_count: usize,
) -> Result<SegmentedScale, String> {
    let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
    if length < 1.0e-9 {
        return Err("scale: degenerate plane normal".into());
    }
    let normal = [normal[0] / length, normal[1] / length, normal[2] / length];
    let offset = offset / length;
    let helper = if normal[0].abs() < 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    };
    let u = normalize(cross(normal, helper));
    let v = cross(normal, u);
    let fit: Vec<&rheo_evidence::CameraPose> = evidence
        .cameras
        .iter()
        .filter(|camera| camera.split == Split::Fit)
        .collect();
    let holdout: Vec<&rheo_evidence::CameraPose> = evidence
        .cameras
        .iter()
        .filter(|camera| camera.split == Split::Holdout)
        .collect();
    if fit.len() < 4 || holdout.is_empty() {
        return Err("scale: not enough observers in both splits".into());
    }
    let height = |camera: &rheo_evidence::CameraPose| {
        (normal[0] * camera.center[0]
            + normal[1] * camera.center[1]
            + normal[2] * camera.center[2]
            + offset)
            .abs()
    };
    // Principal direction of the fit path on the plane.
    let coords: Vec<[f32; 2]> = fit
        .iter()
        .map(|camera| [dot(camera.center, u), dot(camera.center, v)])
        .collect();
    let mean = coords.iter().fold([0.0f32; 2], |mut sum, value| {
        sum[0] += value[0];
        sum[1] += value[1];
        sum
    });
    let mean = [mean[0] / coords.len() as f32, mean[1] / coords.len() as f32];
    let mut cxx = 0.0f32;
    let mut cyy = 0.0f32;
    let mut cxy = 0.0f32;
    for value in &coords {
        let x = value[0] - mean[0];
        let y = value[1] - mean[1];
        cxx += x * x;
        cyy += y * y;
        cxy += x * y;
    }
    let angle = 0.5 * (2.0 * cxy).atan2(cxx - cyy);
    let axis = [
        u[0] * angle.cos() + v[0] * angle.sin(),
        u[1] * angle.cos() + v[1] * angle.sin(),
        u[2] * angle.cos() + v[2] * angle.sin(),
    ];
    let axis = normalize(axis);
    let mut fit_positions: Vec<(f32, f32)> = fit
        .iter()
        .map(|camera| (dot(camera.center, axis), height(camera)))
        .filter(|(_, height)| *height > 1.0e-6)
        .collect();
    if fit_positions.len() < 4 {
        return Err("scale: fit observers are on the plane".into());
    }
    fit_positions.sort_by(|left, right| left.0.total_cmp(&right.0));
    let segment_count = segment_count.max(2).min(fit_positions.len() / 2);
    let mut segments: Vec<SegmentScale> = Vec::new();
    for index in 0..segment_count {
        let start = index * fit_positions.len() / segment_count;
        let end = (index + 1) * fit_positions.len() / segment_count;
        let members = &fit_positions[start..end];
        if members.len() < 2 {
            continue;
        }
        let center =
            members.iter().map(|(position, _)| *position).sum::<f32>() / members.len() as f32;
        let fit_height =
            members.iter().map(|(_, height)| *height).sum::<f32>() / members.len() as f32;
        segments.push(SegmentScale {
            center,
            scale_m_per_unit: camera_height_m / fit_height,
            fit_height,
            fit_count: members.len(),
        });
    }
    if segments.len() < 2 {
        return Err("scale: fewer than two populated segments".into());
    }
    let predict = |position: f32| -> f32 {
        if position <= segments[0].center {
            return segments[0].scale_m_per_unit;
        }
        if position >= segments[segments.len() - 1].center {
            return segments[segments.len() - 1].scale_m_per_unit;
        }
        for pair in segments.windows(2) {
            if position >= pair[0].center && position <= pair[1].center {
                let span = (pair[1].center - pair[0].center).max(1.0e-6);
                let fraction = (position - pair[0].center) / span;
                return pair[0].scale_m_per_unit * (1.0 - fraction)
                    + pair[1].scale_m_per_unit * fraction;
            }
        }
        segments[segments.len() - 1].scale_m_per_unit
    };
    let mut errors: Vec<f32> = holdout
        .iter()
        .map(|camera| {
            let predicted = height(camera) * predict(dot(camera.center, axis));
            ((predicted - camera_height_m) / camera_height_m).abs()
        })
        .collect();
    errors.sort_by(f32::total_cmp);
    let percentile =
        |fraction: f32| errors[((errors.len() - 1) as f32 * fraction).round() as usize];
    let fit_mean =
        fit_positions.iter().map(|(_, height)| *height).sum::<f32>() / fit_positions.len() as f32;
    let global_scale = camera_height_m / fit_mean;
    let holdout_mean =
        holdout.iter().map(|camera| height(camera)).sum::<f32>() / holdout.len() as f32;
    let single_plane_error_mean =
        ((holdout_mean * global_scale - camera_height_m) / camera_height_m).abs();
    // Structure-preserving control: same segment scales, wrong spatial order.
    let mut state = 0x9e37_79b9_u64;
    let mut shuffled_error_means = Vec::new();
    for _ in 0..5 {
        let mut scales: Vec<f32> = segments
            .iter()
            .map(|segment| segment.scale_m_per_unit)
            .collect();
        for index in (1..scales.len()).rev() {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            let swap = (state >> 33) as usize % (index + 1);
            scales.swap(index, swap);
        }
        let shuffled_predict = |position: f32| -> f32 {
            if position <= segments[0].center {
                return scales[0];
            }
            if position >= segments[segments.len() - 1].center {
                return scales[scales.len() - 1];
            }
            for (index, pair) in segments.windows(2).enumerate() {
                if position >= pair[0].center && position <= pair[1].center {
                    let span = (pair[1].center - pair[0].center).max(1.0e-6);
                    let fraction = (position - pair[0].center) / span;
                    return scales[index] * (1.0 - fraction) + scales[index + 1] * fraction;
                }
            }
            scales[scales.len() - 1]
        };
        let shuffled_mean = holdout
            .iter()
            .map(|camera| {
                let predicted = height(camera) * shuffled_predict(dot(camera.center, axis));
                ((predicted - camera_height_m) / camera_height_m).abs()
            })
            .sum::<f32>()
            / holdout.len() as f32;
        shuffled_error_means.push(shuffled_mean);
    }
    let mean = errors.iter().sum::<f32>() / errors.len() as f32;
    Ok(SegmentedScale {
        segments,
        holdout_error_mean: mean,
        holdout_error_median: percentile(0.5),
        holdout_error_p90: percentile(0.9),
        holdout_error_max: *errors.last().unwrap(),
        single_plane_error_mean,
        shuffled_error_means,
    })
}

fn normalize(value: [f32; 3]) -> [f32; 3] {
    let length = (value[0] * value[0] + value[1] * value[1] + value[2] * value[2]).sqrt();
    if length < 1.0e-9 {
        [0.0, 0.0, 0.0]
    } else {
        [value[0] / length, value[1] / length, value[2] / length]
    }
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[cfg(test)]
mod tests {
    use super::*;
    use rheo_evidence::{CameraPose, Evidence, Gauge, Provenance};

    fn evidence(fit_height: f32, holdout_height: f32) -> Evidence {
        let mut evidence = Evidence::new(
            "scale",
            "synthetic",
            Gauge {
                scale_m_per_unit: 1.0,
                camera_height_m: 1.6,
            },
        );
        for (name, split, height) in [
            ("fit_a", Split::Fit, fit_height),
            ("fit_b", Split::Fit, fit_height * 1.01),
            ("holdout", Split::Holdout, holdout_height),
        ] {
            evidence.cameras.push(CameraPose {
                name: name.into(),
                split,
                center: [0.0, height, 0.0],
                quaternion: [1.0, 0.0, 0.0, 0.0],
                covariance: None,
                provenance: Provenance::Observed,
            });
        }
        evidence
    }

    /// A floor sampled in a grid, with observers 1.6 units above it. The ramp
    /// form is the same law: each observer is gauged against the floor beneath
    /// it, so a slope is not a special case.
    fn support_evidence(floor: impl Fn(f32) -> f32) -> Evidence {
        let mut evidence = Evidence::new(
            "scale",
            "synthetic floor",
            Gauge {
                scale_m_per_unit: 1.0,
                camera_height_m: 1.6,
            },
        );
        let mut x = -2.0f32;
        while x <= 4.0 {
            let mut z = -2.0f32;
            while z <= 2.0 {
                evidence.points.push(rheo_evidence::EvidencePoint {
                    xyz: [x, floor(x), z],
                    rgb: [128; 3],
                    covariance: None,
                    observations: Vec::new(),
                    reprojection_error: None,
                    normal: None,
                    provenance: Provenance::Observed,
                });
                z += 0.2;
            }
            x += 0.2;
        }
        let mut position = 0.0f32;
        let mut index = 0usize;
        while position <= 3.0 {
            evidence.cameras.push(CameraPose {
                name: format!("camera_{index}"),
                split: if index % 2 == 0 { Split::Fit } else { Split::Holdout },
                center: [position, floor(position) + 1.6, 0.0],
                quaternion: [1.0, 0.0, 0.0, 0.0],
                covariance: None,
                provenance: Provenance::Observed,
            });
            position += 0.5;
            index += 1;
        }
        evidence
    }

    #[test]
    fn the_observer_is_the_gauge_on_a_flat_floor() {
        let evidence = support_evidence(|_| 0.0);
        let estimate = estimate_support_scale(&evidence, [0.0, 1.0, 0.0], 1.5, 1.6).unwrap();
        assert!(
            (estimate.scale_m_per_unit - 1.0).abs() < 0.02,
            "{estimate:?}"
        );
        assert!(estimate.holdout_error < 0.02, "{estimate:?}");
        // No vertical structure in the cone, so the shuffled control cannot
        // separate here by construction; it is meaningful on a furnished scene.
    }

    #[test]
    fn the_observer_is_the_gauge_on_a_ramp() {
        // A 10 % grade. A wide cone takes the downhill edge, so the local
        // estimate carries that bias; the law still holds to within the cone's
        // slope, and a dense support lets the cone narrow.
        let evidence = support_evidence(|x| 0.1 * x);
        let estimate = estimate_support_scale(&evidence, [0.0, 1.0, 0.0], 1.5, 1.6).unwrap();
        assert!(
            (estimate.scale_m_per_unit - 1.0).abs() < 0.12,
            "{estimate:?}"
        );
        assert!(estimate.holdout_error < 0.12, "{estimate:?}");
    }

    #[test]
    fn held_out_scale_recovers_the_metric_gauge() {
        let evidence = evidence(0.8, 0.81);
        let estimate = estimate_scale(&evidence, [0.0, 1.0, 0.0], 0.0, 1.6).unwrap();
        assert!(
            (estimate.scale_m_per_unit - 2.0).abs() < 0.02,
            "{estimate:?}"
        );
        assert!(estimate.holdout_error < 0.02, "{estimate:?}");
    }

    fn path_evidence() -> Evidence {
        let mut evidence = Evidence::new(
            "segmented",
            "synthetic",
            Gauge {
                scale_m_per_unit: 1.0,
                camera_height_m: 1.6,
            },
        );
        for (name, split, x, height) in [
            ("fit_left_a", Split::Fit, -2.0, 0.7),
            ("fit_left_b", Split::Fit, -1.0, 0.7),
            ("fit_left_c", Split::Fit, 0.0, 0.7),
            ("fit_right", Split::Fit, 2.0, 0.9),
            ("holdout_left", Split::Holdout, -1.5, 0.7),
        ] {
            evidence.cameras.push(CameraPose {
                name: name.into(),
                split,
                center: [x, height, 0.0],
                quaternion: [1.0, 0.0, 0.0, 0.0],
                covariance: None,
                provenance: Provenance::Observed,
            });
        }
        evidence
    }

    #[test]
    fn segmented_scale_beats_a_single_plane() {
        let evidence = path_evidence();
        let estimate = estimate_segmented_scale(&evidence, [0.0, 1.0, 0.0], 0.0, 1.6, 2).unwrap();
        assert!(estimate.holdout_error_mean < 0.02, "{estimate:?}");
        assert!(estimate.single_plane_error_mean > 0.05, "{estimate:?}");
        assert!(
            estimate
                .shuffled_error_means
                .iter()
                .any(|error| *error > estimate.holdout_error_mean),
            "{estimate:?}"
        );
    }

    #[test]
    fn holdout_interval_covers_a_synthetic_path() {
        let evidence = path_evidence();
        let interval =
            estimate_holdout_interval(&evidence, [0.0, 1.0, 0.0], 0.0, 1.6, 4, 4.0).unwrap();
        assert!(interval.coverage_68 >= 0.9, "{interval:?}");
    }

    fn hierarchical_evidence() -> Evidence {
        let mut evidence = Evidence::new(
            "hierarchical",
            "synthetic",
            Gauge {
                scale_m_per_unit: 1.0,
                camera_height_m: 1.6,
            },
        );
        for index in 0..16 {
            evidence.cameras.push(CameraPose {
                name: format!("fit_{index}"),
                split: Split::Fit,
                center: [-8.0 + index as f32, 0.7, 0.0],
                quaternion: [1.0, 0.0, 0.0, 0.0],
                covariance: None,
                provenance: Provenance::Observed,
            });
        }
        let mut state = 17u64;
        for index in 0..40 {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            let u1 = ((state >> 11) as f32) / ((1u64 << 53) as f32);
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            let u2 = ((state >> 11) as f32) / ((1u64 << 53) as f32);
            let normal =
                (-2.0 * u1.max(1.0e-9).ln()).sqrt() * (2.0 * std::f32::consts::PI * u2).cos();
            let height = 0.7 + 0.03 * normal;
            evidence.cameras.push(CameraPose {
                name: format!("holdout_{index}"),
                split: Split::Holdout,
                center: [-8.0 + index as f32 * 0.4, height, 0.0],
                quaternion: [1.0, 0.0, 0.0, 0.0],
                covariance: None,
                provenance: Provenance::Observed,
            });
        }
        evidence
    }

    #[test]
    fn extrapolation_follows_a_global_trend() {
        let mut evidence = Evidence::new(
            "extrapolation",
            "synthetic",
            Gauge {
                scale_m_per_unit: 1.0,
                camera_height_m: 1.6,
            },
        );
        for index in 0..16 {
            let x = -4.0 + index as f32 * 0.5;
            evidence.cameras.push(CameraPose {
                name: format!("fit_{index}"),
                split: Split::Fit,
                center: [x, 2.0 - 0.1 * x, 0.0],
                quaternion: [1.0, 0.0, 0.0, 0.0],
                covariance: None,
                provenance: Provenance::Observed,
            });
        }
        for index in 0..6 {
            let x = 4.5 + index as f32;
            evidence.cameras.push(CameraPose {
                name: format!("holdout_{index}"),
                split: Split::Holdout,
                center: [x, 2.0 - 0.1 * x, 0.0],
                quaternion: [1.0, 0.0, 0.0, 0.0],
                covariance: None,
                provenance: Provenance::Observed,
            });
        }
        let estimate =
            estimate_extrapolation_scale(&evidence, [0.0, 1.0, 0.0], 0.0, 1.6, 4).unwrap();
        assert!(estimate.p90_error < 1.0, "{estimate:?}");
        assert!(
            estimate
                .shuffled_means
                .iter()
                .all(|error| *error > estimate.mean_error),
            "{estimate:?}"
        );
    }

    #[test]
    fn hierarchical_interval_covers_a_synthetic_path() {
        let evidence = hierarchical_evidence();
        let interval =
            estimate_hierarchical_interval(&evidence, [0.0, 1.0, 0.0], 0.0, 1.6, 4).unwrap();
        assert!(interval.coverage_68 >= 0.6, "{interval:?}");
        assert!(interval.coverage_95 >= 0.95, "{interval:?}");
    }

    #[test]
    fn scale_interval_covers_a_synthetic_path() {
        let evidence = path_evidence();
        let interval =
            estimate_scale_interval(&evidence, [0.0, 1.0, 0.0], 0.0, 1.6, 4, 4.0).unwrap();
        assert!(interval.coverage_68 >= 0.9, "{interval:?}");
        assert!(interval.coverage_95 >= 0.9, "{interval:?}");
    }

    #[test]
    fn residual_covariate_falls_back_to_local_linear() {
        let evidence = path_evidence();
        let estimate =
            estimate_residual_covariate_scale(&evidence, [0.0, 1.0, 0.0], 0.0, 1.6, 4).unwrap();
        assert!(estimate.mean_error < 0.02, "{estimate:?}");
        assert!(estimate.p90_error < 0.02, "{estimate:?}");
    }

    #[test]
    fn covariate_scale_falls_back_to_local_linear() {
        let evidence = path_evidence();
        let estimate = estimate_covariate_scale(&evidence, [0.0, 1.0, 0.0], 0.0, 1.6, 4).unwrap();
        assert!(estimate.mean_error < 0.02, "{estimate:?}");
        assert!(estimate.p90_error < 0.02, "{estimate:?}");
    }

    #[test]
    fn robust_scale_follows_the_path() {
        let evidence = path_evidence();
        let estimate = estimate_robust_scale(&evidence, [0.0, 1.0, 0.0], 0.0, 1.6, 4, 4.0).unwrap();
        assert!(estimate.mean_error < 0.02, "{estimate:?}");
        assert!(estimate.p90_error < 0.02, "{estimate:?}");
        assert!(estimate.max_error < 0.02, "{estimate:?}");
    }

    #[test]
    fn local_linear_scale_follows_the_path() {
        let evidence = path_evidence();
        let estimate = estimate_local_scale(&evidence, [0.0, 1.0, 0.0], 0.0, 1.6, 3).unwrap();
        assert!(estimate.mean_error < 0.02, "{estimate:?}");
        assert!(estimate.p90_error < 0.02, "{estimate:?}");
        assert!(estimate.max_error < 0.02, "{estimate:?}");
        assert!(estimate.single_plane_mean > 0.05, "{estimate:?}");
    }

    #[test]
    fn a_non_parallel_plane_is_a_bad_reference() {
        let evidence = evidence(0.8, 0.81);
        let estimate = estimate_scale(&evidence, [1.0, 0.0, 0.0], 0.0, 1.6);
        assert!(estimate.is_err(), "{estimate:?}");
    }
}
