//! Dense MVS orchestration: COLMAP undistort + PatchMatch stereo.
//!
//! This emits a dense workspace and a manifest. TSDF conversion / evidence
//! sampling is the next stage; no OWDP or game record is written.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Dense options.
#[derive(Clone, Debug)]
pub struct DenseOptions {
    pub images: PathBuf,
    pub model: PathBuf,
    pub dense: PathBuf,
    pub iterations: u32,
    /// Keyframe spacing as a fraction of the observers' path diagonal; `0`
    /// keeps every registered image. The model itself is subset, so the
    /// undistorted images, the sparse model and every track agree.
    pub keyframe_ratio: f32,
    /// Undistort at no more than this linear size; `0` keeps the capture's own.
    /// The dense pass only needs the support's own resolution, not the frame's.
    pub max_image_size: i32,
    /// `-1` CPU, `>=0` GPU index; verified with nvidia-smi.
    pub gpu: i32,
}

impl Default for DenseOptions {
    fn default() -> Self {
        Self {
            images: PathBuf::new(),
            model: PathBuf::new(),
            dense: PathBuf::new(),
            iterations: 5,
            keyframe_ratio: 0.0,
            max_image_size: 0,
            gpu: 0,
        }
    }
}

/// What dense orchestration measured.
#[derive(Clone, Debug)]
pub struct DenseStats {
    pub width: u32,
    pub height: u32,
    pub images: usize,
    pub depth_maps: usize,
    pub gpu: i32,
}

impl DenseStats {
    pub fn as_json(&self) -> serde_json::Value {
        serde_json::json!({
            "width": self.width,
            "height": self.height,
            "images": self.images,
            "depth_maps": self.depth_maps,
            "gpu": self.gpu,
        })
    }
}

/// Run undistort + PatchMatch if the dense workspace is not complete.
pub fn run(options: &DenseOptions) -> Result<DenseStats, String> {
    for (label, path) in [
        ("images", &options.images),
        ("model", &options.model),
        ("dense", &options.dense),
    ] {
        if path.as_os_str().is_empty() {
            return Err(format!("dense: --{label} is required"));
        }
    }
    if !options.images.is_dir() {
        return Err(format!(
            "dense: {} is not a directory",
            options.images.display()
        ));
    }
    if !options.model.is_dir() {
        return Err(format!(
            "dense: {} is not a directory",
            options.model.display()
        ));
    }
    std::fs::create_dir_all(&options.dense)
        .map_err(|error| format!("{}: {error}", options.dense.display()))?;
    let dense_images = options.dense.join("images");
    if !dense_images.is_dir() {
        // A keyframed run subsets the model, not just the image list: COLMAP's
        // workspace requires the two to agree, and a list alone aborts it.
        let model_path = if options.keyframe_ratio > 0.0 {
            subset_model(options)?
        } else {
            options.model.clone()
        };
        let mut args = vec![
            "image_undistorter".into(),
            "--image_path".into(),
            path(&options.images),
            "--input_path".into(),
            path(&model_path),
            "--output_path".into(),
            path(&options.dense),
            "--output_type".into(),
            "COLMAP".into(),
        ];
        if options.max_image_size > 0 {
            args.push("--max_image_size".into());
            args.push(options.max_image_size.to_string());
        }
        run_tool("colmap", "undistort", &args)?;
    }
    let depth_maps = options.dense.join("stereo").join("depth_maps");
    let complete = std::fs::read_dir(&dense_images)
        .map(|entries| {
            entries
                .filter_map(|entry| entry.ok())
                .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "png"))
                .all(|entry| {
                    let name = entry.file_name().to_string_lossy().to_string();
                    depth_maps.join(format!("{name}.photometric.bin")).exists()
                })
        })
        .unwrap_or(false);
    let mut gpu = options.gpu;
    if gpu >= 0 {
        let visible = Command::new("nvidia-smi")
            .arg("-L")
            .output()
            .map(|output| output.status.success() && !output.stdout.is_empty())
            .unwrap_or(false);
        if !visible {
            eprintln!("dense: no GPU visible; falling back to CPU");
            gpu = -1;
        }
    }
    if !complete {
        let mut args = vec![
            "patch_match_stereo".into(),
            "--workspace_path".into(),
            path(&options.dense),
            "--workspace_format".into(),
            "COLMAP".into(),
            "--PatchMatchStereo.geom_consistency".into(),
            "false".into(),
            "--PatchMatchStereo.depth_min".into(),
            "0.1".into(),
            "--PatchMatchStereo.depth_max".into(),
            "500".into(),
            "--PatchMatchStereo.num_iterations".into(),
            options.iterations.to_string(),
        ];
        if gpu >= 0 {
            args.push("--PatchMatchStereo.gpu_index".into());
            args.push(gpu.to_string());
        }
        run_tool("colmap", "dense", &args)?;
    } else {
        eprintln!("dense: reusing {}", options.dense.display());
    }
    let mut names = Vec::new();
    for entry in std::fs::read_dir(&dense_images)
        .map_err(|error| format!("{}: {error}", dense_images.display()))?
        .filter_map(|entry| entry.ok())
    {
        if entry.path().extension().is_some_and(|ext| ext == "png") {
            names.push(entry.path());
        }
    }
    names.sort();
    let (width, height) = names
        .first()
        .map(|path| {
            image::image_dimensions(path).map_err(|error| format!("{}: {error}", path.display()))
        })
        .transpose()?
        .unwrap_or((0, 0));
    let depth_maps = std::fs::read_dir(&depth_maps)
        .map(|entries| {
            entries
                .filter_map(|entry| entry.ok())
                .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "bin"))
                .count()
        })
        .unwrap_or(0);
    Ok(DenseStats {
        width,
        height,
        images: names.len(),
        depth_maps,
        gpu,
    })
}

/// Subset the sparse model to keyframes spaced by a fraction of the observers'
/// own path, and return the subset's directory. The spacing is a distance in
/// the model's units, so it comes from the one length the model has: its path.
fn subset_model(options: &DenseOptions) -> Result<std::path::PathBuf, String> {
    let model = crate::colmap::ColmapModel::read(&options.model)?;
    let points = crate::colmap::read_points_detailed(&options.model)?;
    let mut images: Vec<(&str, [f64; 3])> = model
        .images
        .iter()
        .map(|image| (image.name.as_str(), image.center()))
        .collect();
    images.sort_by(|left, right| left.0.cmp(right.0));
    if images.len() < 2 {
        return Ok(options.model.clone());
    }
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for (_, center) in &images {
        for axis in 0..3 {
            lo[axis] = lo[axis].min(center[axis]);
            hi[axis] = hi[axis].max(center[axis]);
        }
    }
    let extent = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
    let diagonal = (extent[0] * extent[0] + extent[1] * extent[1] + extent[2] * extent[2]).sqrt();
    let spacing = options.keyframe_ratio as f64 * diagonal.max(1.0e-9);
    let mut keep: std::collections::HashSet<String> = Default::default();
    let mut last: Option<[f64; 3]> = None;
    for (name, center) in &images {
        let spaced = match last {
            None => true,
            Some(previous) => {
                let d = [center[0] - previous[0], center[1] - previous[1], center[2] - previous[2]];
                (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() >= spacing
            }
        };
        if spaced {
            keep.insert((*name).to_string());
            last = Some(*center);
        }
    }
    let dir = options.dense.join("sparse_subset");
    let stats = crate::colmap::write_subset(&dir, &model, &points, &keep)?;
    eprintln!("dense: {} keyframes of {} images", stats[1], images.len());
    Ok(dir)
}

fn run_tool(tool: &str, stage: &str, args: &[String]) -> Result<(), String> {
    eprintln!("dense: {stage}");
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
    fn missing_paths_are_rejected() {
        assert!(run(&DenseOptions::default()).is_err());
    }
}
