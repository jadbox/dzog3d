//! Benchmark cases and negative controls.
//!
//! The first gate is P0 evidence fidelity: reprojection on held-out
//! observations must beat a shuffled-association control. A metric that
//! cannot fail is not a gate.

use std::path::PathBuf;

use rheo_evidence::{Evidence, Split};
use rheo_metrics::{ReprojectionStats, reprojection_stats};
use serde::{Deserialize, Serialize};

/// One P0 case.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Case {
    pub name: String,
    pub evidence: PathBuf,
    #[serde(default = "default_split")]
    pub split: Split,
    /// Maximum acceptable median reprojection error in pixels.
    pub max_median_px: f64,
    /// Maximum acceptable mean reprojection error in pixels.
    #[serde(default = "default_mean")]
    pub max_mean_px: f64,
    /// True mean must be at most this fraction of the shuffled control.
    /// Median is not a valid association control: a shuffled observation can
    /// still land near the image centre, so the mean/p90 separates the cases.
    #[serde(default = "default_ratio")]
    pub control_ratio: f64,
}

fn default_split() -> Split {
    Split::Holdout
}

fn default_ratio() -> f64 {
    0.10
}

fn default_mean() -> f64 {
    2.0
}

/// Result of one P0 case.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CaseResult {
    pub name: String,
    pub true_stats: ReprojectionStats,
    pub shuffled_stats: ReprojectionStats,
    pub passed: bool,
}

/// Run one case against its shuffled-association control.
pub fn run_case(case: &Case) -> Result<CaseResult, String> {
    let text = std::fs::read_to_string(&case.evidence)
        .map_err(|error| format!("{}: {error}", case.evidence.display()))?;
    let evidence = Evidence::from_json(&text)?;
    let true_stats = reprojection_stats(&evidence, case.split)?;
    let shuffled = shuffle_observations(&evidence);
    let shuffled_stats = reprojection_stats(&shuffled, case.split)?;
    let passed = true_stats.median_px <= case.max_median_px
        && true_stats.mean_px <= case.max_mean_px
        && true_stats.mean_px <= case.control_ratio * shuffled_stats.mean_px
        && true_stats.p90_px <= shuffled_stats.p90_px;
    Ok(CaseResult {
        name: case.name.clone(),
        true_stats,
        shuffled_stats,
        passed,
    })
}

/// Deterministic permutation of observations across points. Cameras and UVs
/// stay real; the 3D supports are wrong. This is the cheapest negative control
/// that a reprojection metric must reject.
pub fn shuffle_observations(evidence: &Evidence) -> Evidence {
    let mut shuffled = evidence.clone();
    let counts: Vec<usize> = shuffled
        .points
        .iter()
        .map(|point| point.observations.len())
        .collect();
    let mut observations: Vec<_> = shuffled
        .points
        .iter_mut()
        .flat_map(|point| std::mem::take(&mut point.observations))
        .collect();
    if observations.len() > 1 {
        observations.rotate_left(1);
    }
    let mut cursor = 0;
    for (point, count) in shuffled.points.iter_mut().zip(counts) {
        point.observations = observations[cursor..cursor + count].to_vec();
        cursor += count;
    }
    shuffled
}

/// A benchmark report.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Report {
    pub cases: Vec<CaseResult>,
}

impl Report {
    pub fn passed(&self) -> bool {
        !self.cases.is_empty() && self.cases.iter().all(|case| case.passed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rheo_evidence::{
        CameraIntrinsics, CameraPose, EvidenceObservation, EvidencePoint, Gauge, Provenance,
    };

    fn evidence() -> Evidence {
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
        for (name, split) in [("fit", Split::Fit), ("holdout", Split::Holdout)] {
            evidence.cameras.push(CameraPose {
                name: name.into(),
                split,
                center: [0.0; 3],
                quaternion: [1.0, 0.0, 0.0, 0.0],
                covariance: None,
                provenance: Provenance::Observed,
            });
        }
        for (x, u) in [(0.0, 50.0), (1.0, 60.0), (-1.0, 40.0)] {
            evidence.points.push(EvidencePoint {
                xyz: [x, 0.0, 10.0],
                rgb: [0; 3],
                covariance: None,
                observations: vec![EvidenceObservation {
                    camera: "holdout".into(),
                    uv: [u, 50.0],
                }],
                reprojection_error: None,
                provenance: Provenance::Observed,
            });
        }
        evidence
    }

    #[test]
    fn true_evidence_beats_the_shuffled_control() {
        let evidence = evidence();
        let path = std::env::temp_dir().join(format!("rheo-bench-{}.json", std::process::id()));
        std::fs::write(&path, evidence.to_json().unwrap()).unwrap();
        let case = Case {
            name: "synthetic".into(),
            evidence: path.clone(),
            split: Split::Holdout,
            max_median_px: 1.0,
            max_mean_px: 2.0,
            control_ratio: 0.10,
        };
        let result = run_case(&case).unwrap();
        assert!(result.passed, "{result:?}");
        assert!(result.true_stats.median_px < result.shuffled_stats.median_px);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_shuffled_case_rejects_the_gate() {
        let evidence = evidence();
        let shuffled = shuffle_observations(&evidence);
        let stats = reprojection_stats(&shuffled, Split::Holdout).unwrap();
        assert!(stats.median_px > 1.0, "{stats:?}");
    }
}
