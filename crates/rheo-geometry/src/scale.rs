//! Metric scale from an observer-height prior.
//!
//! Scale is estimated on fit observers against a chosen reference plane and
//! tested on holdout observers. A parallel plane at a different offset is not
//! a valid negative control: it rescales the world consistently. A plane that
//! is not parallel to the observer-height direction is.

use rheo_evidence::{Evidence, Split};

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

    #[test]
    fn a_non_parallel_plane_is_a_bad_reference() {
        let evidence = evidence(0.8, 0.81);
        let estimate = estimate_scale(&evidence, [1.0, 0.0, 0.0], 0.0, 1.6);
        assert!(estimate.is_err(), "{estimate:?}");
    }
}
