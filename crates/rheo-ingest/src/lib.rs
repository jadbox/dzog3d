//! Ingest evidence from a COLMAP sparse model.
//!
//! This is the first slice of `rheo-ingest`: read a COLMAP model, convert the
//! cameras and points into the typed evidence record, and preserve fit/holdout.
//! No OWDP, no frame dump, no game record.

pub mod colmap;
pub mod sfm;

use std::collections::BTreeMap;
use std::path::Path;

use rheo_evidence::{
    CameraIntrinsics, CameraPose, Evidence, EvidenceObservation, EvidencePoint, Gauge, Provenance,
    Split,
};

pub use colmap::{Camera, ColmapImage, ColmapModel};

/// Convert a COLMAP sparse model directory into typed evidence.
///
/// The first half of the registered images is the fit set; the second half is
/// holdout. The caller supplies the metric gauge (COLMAP has no metric scale).
pub fn evidence_from_model(
    model_dir: &Path,
    gauge: Gauge,
    source: impl Into<String>,
) -> Result<Evidence, String> {
    let model = ColmapModel::read(model_dir)?;
    let points = colmap::read_points_detailed(model_dir)?;
    let frames = model.images.len();
    if frames < 2 {
        return Err("ingest: at least two registered frames are required".into());
    }
    // COLMAP's image order is not chronological. Sort by the deterministic
    // frame name before splitting, or the holdout becomes an arbitrary subset.
    let mut images = model.images.clone();
    images.sort_by(|a, b| a.name.cmp(&b.name));
    let split_at = frames / 2;
    let camera = model.single_camera()?;
    let (fx, fy, cx, cy) = camera.intrinsics();
    let mut evidence = Evidence::new(
        source,
        format!(
            "{frames} COLMAP frames; fit {split_at}, holdout {}",
            frames - split_at
        ),
        gauge,
    );
    evidence.intrinsics = Some(CameraIntrinsics {
        width: camera.width as u32,
        height: camera.height as u32,
        fx: fx as f32,
        fy: fy as f32,
        cx: cx as f32,
        cy: cy as f32,
    });
    for (index, image) in images.iter().enumerate() {
        let rotation = colmap::quaternion_rotation(image.qvec);
        let translation = image.tvec;
        // COLMAP stores world-to-camera; evidence stores camera center.
        let center = [
            -(rotation[0][0] * translation[0]
                + rotation[1][0] * translation[1]
                + rotation[2][0] * translation[2]) as f32,
            -(rotation[0][1] * translation[0]
                + rotation[1][1] * translation[1]
                + rotation[2][1] * translation[2]) as f32,
            -(rotation[0][2] * translation[0]
                + rotation[1][2] * translation[1]
                + rotation[2][2] * translation[2]) as f32,
        ];
        let mut q = image.qvec;
        let norm = (q.iter().map(|value| value * value).sum::<f64>()).sqrt();
        if norm > 0.0 {
            for value in &mut q {
                *value /= norm;
            }
        }
        evidence.cameras.push(CameraPose {
            name: image.name.clone(),
            split: if index < split_at {
                Split::Fit
            } else {
                Split::Holdout
            },
            center,
            quaternion: [q[0] as f32, q[1] as f32, q[2] as f32, q[3] as f32],
            covariance: None,
            provenance: Provenance::Observed,
        });
    }
    // Observations are keyed by point id; COLMAP's per-point track is the
    // support that BA and held-out reprojection need.
    let mut observations: BTreeMap<i64, Vec<EvidenceObservation>> = BTreeMap::new();
    for image in &images {
        for observation in &image.observations {
            observations
                .entry(observation.point)
                .or_default()
                .push(EvidenceObservation {
                    camera: image.name.clone(),
                    uv: [observation.x as f32, observation.y as f32],
                });
        }
    }
    for point in points {
        evidence.points.push(EvidencePoint {
            xyz: [
                point.xyz[0] as f32,
                point.xyz[1] as f32,
                point.xyz[2] as f32,
            ],
            rgb: point.rgb,
            covariance: None,
            observations: observations.remove(&point.id).unwrap_or_default(),
            reprojection_error: Some(point.error as f32),
            provenance: Provenance::Observed,
        });
    }
    evidence.validate()?;
    Ok(evidence)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn film_run_sparse_model_becomes_evidence_when_present() {
        let dir = Path::new("/mnt/storage/opencode/ecrs_film/sparse/0");
        if !dir.exists() {
            return;
        }
        let evidence = evidence_from_model(
            dir,
            Gauge {
                scale_m_per_unit: 0.8369,
                camera_height_m: 1.6,
            },
            "sources/film-run.mp4",
        )
        .unwrap();
        assert_eq!(evidence.cameras.len(), 64);
        assert!(evidence.points.len() > 10_000);
        let observations: usize = evidence
            .points
            .iter()
            .map(|point| point.observations.len())
            .sum();
        assert_eq!(observations, 111_415, "COLMAP point observations");
        assert_eq!(
            evidence
                .cameras
                .iter()
                .filter(|c| c.split == Split::Fit)
                .count(),
            32
        );
        assert_eq!(
            evidence
                .cameras
                .iter()
                .filter(|c| c.split == Split::Holdout)
                .count(),
            32
        );
        evidence.validate().unwrap();
    }
}
