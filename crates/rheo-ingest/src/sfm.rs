//! Sparse SfM orchestration: video/frames -> COLMAP -> typed evidence.
//!
//! Dense MVS and BA covariance are separate stages. This module owns frame
//! extraction, the COLMAP stage sequence, model selection and evidence
//! conversion. It never writes an OWDP record or a game bundle.

use std::path::{Path, PathBuf};
use std::process::Command;

use rheo_evidence::{Evidence, Gauge};

use crate::colmap::ColmapModel;
use crate::evidence_from_model;

/// Sparse SfM options.
#[derive(Clone, Debug)]
pub struct SparseOptions {
    /// Source video; ignored when `images` is set.
    pub video: Option<PathBuf>,
    /// Existing frame directory.
    pub images: Option<PathBuf>,
    /// Work directory (database, sparse models, extracted frames).
    pub work: PathBuf,
    /// Video start in seconds.
    pub start: f64,
    /// Video duration in seconds.
    pub duration: f64,
    /// Sample rate.
    pub fps: f64,
    /// Extraction width; height is 9/16.
    pub width: usize,
    /// Horizontal field of view used for the COLMAP camera prior.
    pub hfov: f64,
    /// COLMAP threads.
    pub threads: usize,
    /// SIFT features per image.
    pub features: usize,
    /// Sequential matcher overlap.
    pub overlap: usize,
    /// `sequential` or `exhaustive`.
    pub matching: String,
    /// Ignore-mask directory: black mask pixels are excluded from matching.
    /// Screen-locked HUD and viewmodel are excluded this way instead of by
    /// guessing a crop rectangle.
    pub mask_path: Option<PathBuf>,
    /// Metric gauge supplied by the caller; S1 will estimate it from ground.
    pub gauge: Gauge,
}

impl Default for SparseOptions {
    fn default() -> Self {
        Self {
            video: None,
            images: None,
            work: PathBuf::new(),
            start: 0.0,
            duration: 30.0,
            fps: 6.0,
            width: 640,
            hfov: 90.0,
            threads: 8,
            features: 8192,
            overlap: 10,
            matching: "sequential".into(),
            mask_path: None,
            gauge: Gauge {
                scale_m_per_unit: 1.0,
                camera_height_m: 1.6,
            },
        }
    }
}

/// What sparse SfM measured.
#[derive(Clone, Debug)]
pub struct SparseStats {
    pub frames: usize,
    pub registered: usize,
    pub model: PathBuf,
    pub evidence: Evidence,
}

/// Run sparse SfM and return typed evidence.
pub fn run(options: &SparseOptions, source: impl Into<String>) -> Result<SparseStats, String> {
    if !(options.fps.is_finite() && options.fps > 0.0) {
        return Err("sfm: --fps must be positive".into());
    }
    if options.work.as_os_str().is_empty() {
        return Err("sfm: --work is required".into());
    }
    if options.hfov <= 0.0 || options.hfov >= 180.0 {
        return Err("sfm: --hfov must be in (0,180)".into());
    }
    std::fs::create_dir_all(&options.work)
        .map_err(|error| format!("{}: {error}", options.work.display()))?;
    let images = match &options.images {
        Some(images) => images.clone(),
        None => {
            let video = options.video.as_ref().ok_or("sfm: --video or --images")?;
            extract_frames(video, &options.work, options)?
        }
    };
    let mut names: Vec<String> = std::fs::read_dir(&images)
        .map_err(|error| format!("{}: {error}", images.display()))?
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| entry.file_name().to_str().map(str::to_owned))
        .filter(|name| name.ends_with(".png"))
        .collect();
    names.sort();
    if names.is_empty() {
        return Err(format!("{}: no PNG frames", images.display()));
    }
    let frames = names.len();
    let (width, height) = image::image_dimensions(images.join(&names[0]))
        .map_err(|error| format!("{}: {error}", images.join(&names[0]).display()))?;
    let width = width as usize;
    let height = height as usize;
    let focal = width as f64 / (2.0 * (options.hfov.to_radians() / 2.0).tan());
    eprintln!("sfm: {frames} frames at {width}x{height}, focal {focal:.2}");

    let database = options.work.join("database.db");
    let sparse = options.work.join("sparse");
    if !database.exists() {
        let camera_params = format!(
            "{focal},{:.1},{:.1}",
            width as f64 / 2.0,
            height as f64 / 2.0
        );
        run_stage(
            "features",
            &[
                "feature_extractor".into(),
                "--database_path".into(),
                path(&database),
                "--image_path".into(),
                path(&images),
                "--ImageReader.camera_model".into(),
                "SIMPLE_PINHOLE".into(),
                "--ImageReader.camera_params".into(),
                camera_params,
                "--ImageReader.single_camera".into(),
                "1".into(),
                "--FeatureExtraction.num_threads".into(),
                options.threads.to_string(),
                "--SiftExtraction.max_num_features".into(),
                options.features.to_string(),
                // Rendered footage is soft and anti-aliased: its corner response
                // sits below a photograph's. Measured on an Overwatch course,
                // the strict default registers 4/320 frames and the loose
                // threshold registers 101, so the threshold is a capture
                // property, not a quality knob.
                "--SiftExtraction.peak_threshold".into(),
                "0.002".into(),
                "--SiftExtraction.edge_threshold".into(),
                "12".into(),
            ]
            .into_iter()
            .chain(options.mask_path.as_ref().into_iter().flat_map(|mask| {
                ["--ImageReader.mask_path".to_string(), path(mask)]
            }))
            .collect::<Vec<_>>(),
        )?;
        if options.matching == "exhaustive" {
            run_stage(
                "matching",
                &[
                    "exhaustive_matcher".into(),
                    "--database_path".into(),
                    path(&database),
                    "--FeatureMatching.num_threads".into(),
                    options.threads.to_string(),
                ],
            )?;
        } else {
            run_stage(
                "matching",
                &[
                    "sequential_matcher".into(),
                    "--database_path".into(),
                    path(&database),
                    "--FeatureMatching.num_threads".into(),
                    options.threads.to_string(),
                    "--SequentialMatching.overlap".into(),
                    options.overlap.to_string(),
                ],
            )?;
        }
    } else {
        eprintln!("sfm: reusing {}", database.display());
    }
    if !sparse.join("0").exists() {
        std::fs::create_dir_all(&sparse)
            .map_err(|error| format!("{}: {error}", sparse.display()))?;
        run_stage(
            "mapping",
            &[
                "mapper".into(),
                "--database_path".into(),
                path(&database),
                "--image_path".into(),
                path(&images),
                "--output_path".into(),
                path(&sparse),
                "--Mapper.num_threads".into(),
                options.threads.to_string(),
                "--Mapper.multiple_models".into(),
                "1".into(),
                "--Mapper.ba_global_frames_ratio".into(),
                "1.1".into(),
                "--Mapper.ba_global_max_refinements".into(),
                "5".into(),
            ],
        )?;
    } else {
        eprintln!("sfm: reusing {}", sparse.display());
    }
    let (model, registered) = select_model(&sparse)?;
    let evidence = evidence_from_model(&model, options.gauge, source)?;
    Ok(SparseStats {
        frames,
        registered,
        model,
        evidence,
    })
}

fn select_model(sparse: &Path) -> Result<(PathBuf, usize), String> {
    let mut best: Option<(PathBuf, usize)> = None;
    for entry in std::fs::read_dir(sparse)
        .map_err(|error| format!("{}: {error}", sparse.display()))?
        .filter_map(|entry| entry.ok())
    {
        if !entry.path().is_dir()
            || entry
                .file_name()
                .to_str()
                .and_then(|n| n.parse::<usize>().ok())
                .is_none()
        {
            continue;
        }
        let Ok(model) = ColmapModel::read(&entry.path()) else {
            continue;
        };
        if best
            .as_ref()
            .is_none_or(|(_, current)| model.images.len() > *current)
        {
            best = Some((entry.path(), model.images.len()));
        }
    }
    best.ok_or_else(|| format!("{}: no readable model", sparse.display()))
}

fn extract_frames(video: &Path, work: &Path, options: &SparseOptions) -> Result<PathBuf, String> {
    let frames = work.join("frames");
    std::fs::create_dir_all(&frames).map_err(|error| format!("{}: {error}", frames.display()))?;
    let has_frames = std::fs::read_dir(&frames)
        .map(|mut entries| entries.any(|entry| entry.is_ok()))
        .unwrap_or(false);
    if has_frames {
        eprintln!("sfm: reusing {}", frames.display());
        return Ok(frames);
    }
    // Preserve source aspect (portrait phone footage must not squash to
    // 16:9 — measured: river 720x1280 at 43/84 registered squashed vs
    // filmrun 96/96 at native 16:9). Downstream reads true frame dims.
    let filter = format!("fps={},scale={}:-2", options.fps, options.width);
    let pattern = frames.join("%05d.png");
    let ffmpeg = std::env::var("RHEO_FFMPEG").unwrap_or_else(|_| "ffmpeg".into());
    run_tool(
        &ffmpeg,
        "frames",
        &[
            "-hide_banner".into(),
            "-loglevel".into(),
            "error".into(),
            "-y".into(),
            "-ss".into(),
            options.start.to_string(),
            "-t".into(),
            options.duration.to_string(),
            "-i".into(),
            path(video),
            "-vf".into(),
            filter,
            "-start_number".into(),
            "0".into(),
            path(&pattern),
        ],
    )
    .map_err(|error| format!("ffmpeg: {error}"))?;
    Ok(frames)
}

fn run_stage(stage: &str, args: &[String]) -> Result<(), String> {
    run_tool("colmap", stage, args)
}

fn run_tool(tool: &str, stage: &str, args: &[String]) -> Result<(), String> {
    eprintln!("sfm: {stage}");
    let status = Command::new(tool)
        .args(args)
        .status()
        .map_err(|error| format!("{tool} {stage}: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{tool} {stage} failed: {status}"))
    }
}

fn path(value: &Path) -> String {
    value.display().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_options_are_finite() {
        let options = SparseOptions::default();
        assert!(options.fps > 0.0);
        assert!(options.hfov > 0.0 && options.hfov < 180.0);
        options.gauge.validate().unwrap();
    }

    #[test]
    fn missing_work_is_rejected() {
        let options = SparseOptions {
            video: Some(PathBuf::from("missing.mp4")),
            ..Default::default()
        };
        assert!(run(&options, "test").is_err());
    }
}
