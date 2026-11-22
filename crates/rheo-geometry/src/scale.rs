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
    let mean = errors.iter().sum::<f32>() / errors.len() as f32;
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
    fn a_non_parallel_plane_is_a_bad_reference() {
        let evidence = evidence(0.8, 0.81);
        let estimate = estimate_scale(&evidence, [1.0, 0.0, 0.0], 0.0, 1.6);
        assert!(estimate.is_err(), "{estimate:?}");
    }
}
