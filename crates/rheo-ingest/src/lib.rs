//! Ingest evidence from a COLMAP sparse model.
//!
//! This is the first slice of `rheo-ingest`: read a COLMAP model, convert the
//! cameras and points into the typed evidence record, and preserve fit/holdout.
//! No OWDP, no frame dump, no game record.

pub mod colmap;
pub mod panel;
pub mod dense;
pub mod illuminant;
pub mod lamp;
pub mod sfm;
pub mod stage;
pub mod sun;
pub mod tsdf;

use std::collections::BTreeMap;
use std::path::Path;

use rheo_evidence::{
    CameraIntrinsics, CameraPose, Evidence, EvidenceObservation, EvidencePoint, Gauge, Provenance,
    Split,
};

pub use colmap::{Camera, ColmapImage, ColmapModel};

/// Convert a COLMAP sparse model directory into typed evidence.
///
/// Every eighth registered image (name order) is designated a holdout
/// measurement pick; the rest are fit. The designation exists only to
/// build measurement bundles for acceptance gating — product bundles
/// fit every registered frame (`DZOG_FIT_ALL`), because a field that
/// never sees part of the footage cannot represent that part (Q2 hole,
/// ledger 9.40/9.41). The caller supplies the metric gauge (COLMAP has
/// no metric scale).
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
    // Measurement picks are strided through the whole trajectory (not a
    // contiguous half, which blinds the fit set to the path tail — the
    // Q2 coverage hole — and not alternating every frame, which makes
    // holdout poses near-duplicates of their fit neighbors). Downstream
    // product fits may include the picks (DZOG_FIT_ALL); the gate's
    // measurement bundle excludes pick neighborhoods (designate_picks).
    let is_pick = |index: usize| index % 8 == 4;
    let fit_count = frames - (0..frames).filter(|&i| is_pick(i)).count();
    let camera = model.single_camera()?;
    // The engine's one projection is a pinhole. A model that carries lens
    // distortion states a different camera; its observations will reproject
    // with a bias that is not geometry (measured: 34.8 px median on a k1 of
    // -0.041). Rendered footage -- a game, a screen capture -- has no lens, so
    // the honest model is PINHOLE. Warn rather than seed a distorted camera.
    if camera.model != 0 && camera.model != 1 {
        eprintln!(
            "ingest: camera model {} carries lens distortion; the engine projects a \
             pinhole, so the seed will inherit a projection bias. Re-run COLMAP with \
             --ImageReader.camera_model PINHOLE for rendered footage.",
            camera.model
        );
    }
    let (fx, fy, cx, cy) = camera.intrinsics();
    let mut evidence = Evidence::new(
        source,
        format!(
            "{frames} COLMAP frames; fit {fit_count}, holdout {}",
            frames - fit_count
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
            split: if is_pick(index) {
                Split::Holdout
            } else {
                Split::Fit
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
            normal: None,
            provenance: Provenance::Observed,
        });
    }
    evidence.validate()?;
    Ok(evidence)
}

/// Convert a registered hold-out model using the fit model's camera set.
///
/// The fit model supplies the observed points and the names that are `Fit`;
/// images newly registered in `model_dir` are `Holdout`. This is the honest
/// split for a fit-only reconstruction plus image registration.
pub fn evidence_from_registration(
    fit_model_dir: &Path,
    model_dir: &Path,
    gauge: Gauge,
    source: impl Into<String>,
) -> Result<Evidence, String> {
    let fit_model = ColmapModel::read(fit_model_dir)?;
    let fit_names: std::collections::BTreeSet<&str> = fit_model
        .images
        .iter()
        .map(|image| image.name.as_str())
        .collect();
    let model = ColmapModel::read(model_dir)?;
    let points = colmap::read_points_detailed(model_dir)?;
    let mut images = model.images.clone();
    images.sort_by(|a, b| a.name.cmp(&b.name));
    let camera = model.single_camera()?;
    let (fx, fy, cx, cy) = camera.intrinsics();
    let mut evidence = Evidence::new(
        source,
        format!(
            "{} fit cameras; {} registered holdout cameras",
            fit_names.len(),
            images.len().saturating_sub(fit_names.len())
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
    for image in &images {
        let rotation = colmap::quaternion_rotation(image.qvec);
        let translation = image.tvec;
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
            split: if fit_names.contains(image.name.as_str()) {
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
            normal: None,
            provenance: Provenance::Observed,
        });
    }
    evidence.validate()?;
    Ok(evidence)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A clip must not fail on its container. The formats a game capture may
    /// arrive in are all loadable; the engine is not allowed to know the game,
    /// and it is not allowed to know the encoder either.
    #[test]
    fn every_capture_container_loads() {
        let dir = std::env::temp_dir().join("rheo_ingest_formats");
        std::fs::create_dir_all(&dir).expect("temp dir");
        let frame = image::RgbImage::from_fn(8, 8, |x, y| {
            image::Rgb([(x * 30) as u8, (y * 30) as u8, 128])
        });
        for format in [
            image::ImageFormat::Png,
            image::ImageFormat::Jpeg,
            image::ImageFormat::Bmp,
            image::ImageFormat::Tga,
            image::ImageFormat::WebP,
            image::ImageFormat::Gif,
        ] {
            let path = dir.join(format!("frame.{:?}", format));
            frame.save_with_format(&path, format).expect("write frame");
            let loaded = image::open(&path).expect("load frame");
            assert_eq!((loaded.width(), loaded.height()), (8, 8), "{format:?}");
        }
    }

    #[test]
    fn fit_model_registers_a_true_holdout_when_present() {
        let fit = Path::new("/mnt/storage/opencode/migration_fit/sparse/0");
        let registered = Path::new("/mnt/storage/opencode/migration_fit/holdout_sparse");
        if !fit.exists() || !registered.exists() {
            return;
        }
        let evidence = evidence_from_registration(
            fit,
            registered,
            Gauge {
                scale_m_per_unit: 0.8369,
                camera_height_m: 1.6,
            },
            "sources/film-run.mp4",
        )
        .unwrap();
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
            20
        );
        let holdout_observations: usize = evidence
            .points
            .iter()
            .flat_map(|point| &point.observations)
            .filter(|observation| observation.camera.as_str() > "00031.png")
            .count();
        assert_eq!(holdout_observations, 5_012);
        evidence.validate().unwrap();
    }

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
