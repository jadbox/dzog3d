//! Ingest evidence from a COLMAP sparse model.
//!
//! This is the first slice of `rheo-ingest`: read a COLMAP model, convert the
//! cameras and points into the typed evidence record, and preserve fit/holdout.
//! No OWDP, no frame dump, no game record.

pub mod colmap;
pub mod sfm;

use std::path::Path;

use rheo_evidence::{CameraPose, Evidence, EvidencePoint, Gauge, Provenance, Split};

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
    let points = colmap::read_points(model_dir)?;
    let frames = model.images.len();
    if frames < 2 {
        return Err("ingest: at least two registered frames are required".into());
    }
    // COLMAP's image order is not chronological. Sort by the deterministic
    // frame name before splitting, or the holdout becomes an arbitrary subset.
    let mut images = model.images.clone();
    images.sort_by(|a, b| a.name.cmp(&b.name));
    let split_at = frames / 2;
    let mut evidence = Evidence::new(
        source,
        format!(
            "{frames} COLMAP frames; fit {split_at}, holdout {}",
            frames - split_at
        ),
        gauge,
    );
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
    for point in points {
        evidence.points.push(EvidencePoint {
            xyz: [point[0] as f32, point[1] as f32, point[2] as f32],
            rgb: [0, 0, 0],
            covariance: None,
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
