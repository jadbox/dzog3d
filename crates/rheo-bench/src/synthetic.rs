//! Deterministic synthetic P0 scenes with known cameras and points.
//!
//! These are geometry benchmarks: they test reprojection, the shuffled-support
//! control and BA covariance. They are not rendered visual scenes and do not
//! claim empirical calibration.

use std::path::Path;

use rheo_evidence::{
    CameraIntrinsics, CameraPose, Evidence, EvidenceObservation, EvidencePoint, Gauge, Provenance,
    Split,
};
use serde::{Deserialize, Serialize};

use crate::Case;

/// Ground truth for one synthetic scene.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Truth {
    pub name: String,
    pub noise_sigma_px: f32,
    pub cameras: Vec<[f32; 3]>,
    pub points: Vec<[f32; 3]>,
    pub relations: Vec<String>,
}

/// One synthetic scene.
pub struct Synthetic {
    pub evidence: Evidence,
    pub truth: Truth,
    pub case: Case,
}

/// Twenty deterministic scenes: varying noise, camera count and point count.
pub fn suite() -> Vec<Synthetic> {
    (0..20).map(|index| scene(index)).collect()
}

fn scene(index: usize) -> Synthetic {
    let sigma = 0.20 + 0.04 * index as f32;
    let cameras_count = 4 + index % 3;
    let point_rows = 4 + index % 5;
    let width = 640u32;
    let height = 360u32;
    let fx = 500.0f32;
    let cx = width as f32 / 2.0;
    let cy = height as f32 / 2.0;
    let name = format!("synthetic_{index:02}");
    let mut evidence = Evidence::new(
        format!("synthetic:{index:02}"),
        format!("{cameras_count} cameras, {point_rows} rows"),
        Gauge {
            scale_m_per_unit: 1.0,
            camera_height_m: 1.6,
        },
    );
    evidence.intrinsics = Some(CameraIntrinsics {
        width,
        height,
        fx,
        fy: fx,
        cx,
        cy,
    });
    let mut truth_cameras = Vec::new();
    let mut truth_points = Vec::new();
    let mut points = Vec::new();
    for row in 0..point_rows {
        for column in 0..5 {
            let x = -2.0 + column as f32 * 1.0;
            let y = 0.2 + row as f32 * 0.55;
            let z = 4.0 + (row % 3) as f32 * 1.4;
            truth_points.push([x, y, z]);
            points.push(EvidencePoint {
                xyz: [x, y, z],
                rgb: [120, 110, 100],
                covariance: None,
                observations: Vec::new(),
                reprojection_error: None,
                normal: None,
                provenance: Provenance::Observed,
            });
        }
    }
    let mut seed = 0x9e37_79b9_u64 ^ index as u64;
    for camera_index in 0..cameras_count {
        let center = [0.0, 1.6, camera_index as f32 * 1.0];
        truth_cameras.push(center);
        let split = if camera_index < cameras_count / 2 {
            Split::Fit
        } else {
            Split::Holdout
        };
        evidence.cameras.push(CameraPose {
            name: format!("cam_{camera_index:02}"),
            split,
            center,
            quaternion: [1.0, 0.0, 0.0, 0.0],
            covariance: None,
            provenance: Provenance::Observed,
        });
    }
    for point in points.iter_mut() {
        for camera in evidence.cameras.iter() {
            let delta = [
                point.xyz[0] - camera.center[0],
                point.xyz[1] - camera.center[1],
                point.xyz[2] - camera.center[2],
            ];
            if delta[2] <= 1.0e-3 {
                continue;
            }
            let u = fx * delta[0] / delta[2] + cx;
            let v = fx * delta[1] / delta[2] + cy;
            let noise = noise(&mut seed, sigma);
            let observation = EvidenceObservation {
                camera: camera.name.clone(),
                uv: [u + noise[0], v + noise[1]],
            };
            point.observations.push(observation);
        }
    }
    evidence.points = points;
    evidence.validate().expect("synthetic evidence validates");
    let relations = vec![
        "support:ground".into(),
        "repetition:rows".into(),
        "aperture:opening".into(),
    ];
    let truth = Truth {
        name: name.clone(),
        noise_sigma_px: sigma,
        cameras: truth_cameras,
        points: truth_points,
        relations,
    };
    let case = Case {
        name: name.clone(),
        evidence: Path::new(&format!("{name}.evidence.json")).to_path_buf(),
        split: Split::Holdout,
        max_median_px: 3.0,
        max_mean_px: 3.5,
        control_ratio: 0.10,
        noise_sigma_px: Some(sigma),
    };
    Synthetic {
        evidence,
        truth,
        case,
    }
}

fn noise(seed: &mut u64, sigma: f32) -> [f32; 2] {
    let mut value = || {
        *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        ((*seed >> 11) as f32) / ((1u64 << 53) as f32)
    };
    let u1 = value().max(1.0e-6);
    let u2 = value();
    let radius = (-2.0 * u1.ln()).sqrt() * sigma;
    let angle = 2.0 * std::f32::consts::PI * u2;
    [radius * angle.cos(), radius * angle.sin()]
}

/// Write the suite and its cases to a directory.
pub fn write_suite(dir: &Path, count: usize) -> Result<Vec<Case>, String> {
    std::fs::create_dir_all(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    let mut cases = Vec::new();
    for scene in suite().into_iter().take(count) {
        let evidence = dir.join(format!("{}.evidence.json", scene.truth.name));
        let truth = dir.join(format!("{}.truth.json", scene.truth.name));
        std::fs::write(&evidence, scene.evidence.to_json()?).map_err(|error| error.to_string())?;
        std::fs::write(
            &truth,
            serde_json::to_vec_pretty(&scene.truth).map_err(|error| error.to_string())?,
        )
        .map_err(|error| error.to_string())?;
        cases.push(Case {
            evidence,
            ..scene.case
        });
    }
    std::fs::write(
        dir.join("cases.json"),
        serde_json::to_vec_pretty(&cases).map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())?;
    Ok(cases)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twenty_scenes_validate_and_cover_noise_levels() {
        let suite = suite();
        assert_eq!(suite.len(), 20);
        assert!(suite.iter().all(|scene| scene.evidence.validate().is_ok()));
        assert!(
            suite.first().unwrap().truth.noise_sigma_px
                < suite.last().unwrap().truth.noise_sigma_px
        );
        assert!(suite.iter().all(|scene| !scene.evidence.points.is_empty()));
        assert!(suite.iter().all(|scene| {
            scene
                .evidence
                .points
                .iter()
                .any(|point| !point.observations.is_empty())
        }));
    }
}
