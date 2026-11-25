//! Coarse TSDF from COLMAP photometric depth maps.
//!
//! The grid is a measurement product, not a render surface. It is written as
//! `RTSDF1` with bounds, voxel size, and fused signed distances. Points are
//! fit-only; no game record.

use std::path::{Path, PathBuf};

use crate::colmap::{ColmapModel, quaternion_rotation, read_points};

/// Ray samples per TSDF voxel.
const RAY_STEP_VOXELS: f32 = 0.5;
/// Negative distances shallower than this are treated as surface noise.
const SURFACE_EPSILON_VOXELS: f32 = 0.05;

/// TSDF options.
#[derive(Clone, Debug)]
pub struct TsdfOptions {
    pub dense: PathBuf,
    pub out: PathBuf,
    pub resolution: usize,
    pub max_frames: usize,
    pub margin_m: f32,
    /// Per-image screen-fixed masks (`<image>.png`, non-zero = ignore). The
    /// depth maps reconstruct the HUD and the weapon as a near surface; without
    /// the mask they are fused into the volume and become the "floor" under the
    /// observer, which is a measurement artefact, not geometry.
    pub mask: Option<PathBuf>,
}

impl Default for TsdfOptions {
    fn default() -> Self {
        Self {
            dense: PathBuf::new(),
            out: PathBuf::new(),
            resolution: 64,
            max_frames: 0,
            margin_m: 0.5,
            mask: None,
        }
    }
}

/// TSDF result.
#[derive(Clone, Debug)]
pub struct TsdfStats {
    pub resolution: usize,
    pub voxel_size: f32,
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub frames: usize,
    pub observed_voxels: usize,
}

impl TsdfStats {
    pub fn as_json(&self) -> serde_json::Value {
        serde_json::json!({
            "resolution": self.resolution,
            "voxel_size": self.voxel_size,
            "min": self.min,
            "max": self.max,
            "frames": self.frames,
            "observed_voxels": self.observed_voxels,
        })
    }
}

/// Fuse depth maps into a coarse TSDF and write `RTSDF1`.
pub fn run(options: &TsdfOptions) -> Result<TsdfStats, String> {
    if options.dense.as_os_str().is_empty() || options.out.as_os_str().is_empty() {
        return Err("tsdf: --dense and --out are required".into());
    }
    let resolution = options.resolution.clamp(16, 384);
    let model = ColmapModel::read(&options.dense.join("sparse"))?;
    let points = read_points(&options.dense.join("sparse"))?;
    if points.is_empty() {
        return Err("tsdf: sparse model has no points".into());
    }
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for point in &points {
        for axis in 0..3 {
            min[axis] = min[axis].min(point[axis]);
            max[axis] = max[axis].max(point[axis]);
        }
    }
    let margin = options.margin_m as f64;
    let extent = (0..3)
        .map(|axis| (max[axis] - min[axis]) + 2.0 * margin)
        .fold(0.0f64, f64::max);
    if !extent.is_finite() || extent <= 0.0 {
        return Err("tsdf: degenerate bounds".into());
    }
    let voxel = extent / resolution as f64;
    let trunc = (4.0 * voxel).max(0.02);
    let mut tsdf = vec![0.0f32; resolution * resolution * resolution];
    let mut weights = vec![0.0f32; resolution * resolution * resolution];
    let mut frames = 0usize;
    for image in &model.images {
        if options.max_frames > 0 && frames >= options.max_frames {
            break;
        }
        let depth_path = options
            .dense
            .join("stereo")
            .join("depth_maps")
            .join(format!("{}.photometric.bin", image.name));
        if !depth_path.exists() {
            continue;
        }
        let mask = options.mask.as_ref().and_then(|dir| {
            let path = dir.join(format!("{}.png", image.name));
            image::open(&path).ok().map(|image| {
                let gray = image.to_luma8();
                (gray.width() as i64, gray.height() as i64, gray.into_raw())
            })
        });
        let (width, height, depth) = match read_depth(&depth_path) {
            Ok(value) => value,
            Err(error) => {
                eprintln!("tsdf: skip {}: {error}", image.name);
                continue;
            }
        };
        let camera = model
            .cameras
            .get(&image.camera_id)
            .ok_or("tsdf: missing camera")?;
        let (fx, fy, cx, cy) = camera.intrinsics();
        let rotation = quaternion_rotation(image.qvec);
        let translation = image.tvec;
        let center = [
            -(rotation[0][0] * translation[0]
                + rotation[1][0] * translation[1]
                + rotation[2][0] * translation[2]),
            -(rotation[0][1] * translation[0]
                + rotation[1][1] * translation[1]
                + rotation[2][1] * translation[2]),
            -(rotation[0][2] * translation[0]
                + rotation[1][2] * translation[1]
                + rotation[2][2] * translation[2]),
        ];
        for z_index in 0..resolution {
            for y_index in 0..resolution {
                for x_index in 0..resolution {
                    let point = [
                        min[0] - margin + (x_index as f64 + 0.5) * voxel,
                        min[1] - margin + (y_index as f64 + 0.5) * voxel,
                        min[2] - margin + (z_index as f64 + 0.5) * voxel,
                    ];
                    let delta = [
                        point[0] - center[0],
                        point[1] - center[1],
                        point[2] - center[2],
                    ];
                    let p = [
                        rotation[0][0] * delta[0]
                            + rotation[0][1] * delta[1]
                            + rotation[0][2] * delta[2],
                        rotation[1][0] * delta[0]
                            + rotation[1][1] * delta[1]
                            + rotation[1][2] * delta[2],
                        rotation[2][0] * delta[0]
                            + rotation[2][1] * delta[1]
                            + rotation[2][2] * delta[2],
                    ];
                    if p[2] <= 1.0e-6 {
                        continue;
                    }
                    let u = (fx * p[0] / p[2] + cx).round() as i64;
                    let v = (fy * p[1] / p[2] + cy).round() as i64;
                    if u < 0 || v < 0 || u >= width as i64 || v >= height as i64 {
                        continue;
                    }
                    if let Some((mask_width, mask_height, ref mask_pixels)) = mask {
                        if mask_width == width as i64
                            && mask_height == height as i64
                            && mask_pixels[(v as usize) * width + u as usize] > 0
                        {
                            continue;
                        }
                    }
                    let observed = depth[(v as usize) * width + u as usize] as f64;
                    if !observed.is_finite() || observed <= 0.0 {
                        continue;
                    }
                    let delta_depth = observed - p[2];
                    // Occluded voxels carry no surface information. Fusing
                    // them smears the zero level set across the volume.
                    if delta_depth < -trunc {
                        continue;
                    }
                    let sdf = delta_depth.min(trunc) as f32;
                    let index = (z_index * resolution + y_index) * resolution + x_index;
                    tsdf[index] = (tsdf[index] * weights[index] + sdf) / (weights[index] + 1.0);
                    weights[index] += 1.0;
                }
            }
        }
        frames += 1;
    }
    if frames == 0 {
        return Err("tsdf: no depth maps fused".into());
    }
    let observed_voxels = weights.iter().filter(|weight| **weight > 0.0).count();
    let mut bytes = Vec::with_capacity(8 + 3 * 4 * 2 + 4 + tsdf.len() * 4);
    bytes.extend_from_slice(b"RTSDF1\0");
    bytes.extend_from_slice(&(resolution as u32).to_le_bytes());
    for value in [min[0] - margin, min[1] - margin, min[2] - margin] {
        bytes.extend_from_slice(&(value as f32).to_le_bytes());
    }
    for value in [max[0] + margin, max[1] + margin, max[2] + margin] {
        bytes.extend_from_slice(&(value as f32).to_le_bytes());
    }
    bytes.extend_from_slice(&(voxel as f32).to_le_bytes());
    for value in &tsdf {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    std::fs::write(&options.out, &bytes)
        .map_err(|error| format!("{}: {error}", options.out.display()))?;
    Ok(TsdfStats {
        resolution,
        voxel_size: voxel as f32,
        min: [
            min[0] as f32 - margin as f32,
            min[1] as f32 - margin as f32,
            min[2] as f32 - margin as f32,
        ],
        max: [
            max[0] as f32 + margin as f32,
            max[1] as f32 + margin as f32,
            max[2] as f32 + margin as f32,
        ],
        frames,
        observed_voxels,
    })
}

/// COLMAP array: three ascii `&`-terminated fields, then channel-major floats.
fn read_depth(path: &Path) -> Result<(usize, usize, Vec<f32>), String> {
    let bytes = std::fs::read(path).map_err(|error| format!("{error}"))?;
    let mut offset = 0usize;
    let mut fields = [0usize; 3];
    for field in &mut fields {
        let mut token = Vec::new();
        loop {
            let Some(byte) = bytes.get(offset) else {
                return Err("bad depth array header".into());
            };
            offset += 1;
            if *byte == b'&' {
                break;
            }
            token.push(*byte);
        }
        *field = std::str::from_utf8(&token)
            .ok()
            .and_then(|value| value.parse().ok())
            .ok_or("bad depth array header")?;
    }
    let [width, height, channels] = fields;
    let expected = width
        .checked_mul(height)
        .and_then(|pixels| pixels.checked_mul(channels))
        .and_then(|values| values.checked_mul(4))
        .ok_or("depth array is too large")?;
    if bytes.len() < offset + expected {
        return Err("truncated depth array".into());
    }
    let raw = &bytes[offset..offset + expected];
    let values: Vec<f32> = raw
        .chunks_exact(4)
        .map(|chunk| f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]))
        .collect();
    let depth = if channels == 1 {
        values
    } else {
        values[..width * height].to_vec()
    };
    Ok((width, height, depth))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn depth_array_reader_handles_the_colmap_header() {
        let path = std::env::temp_dir().join(format!("rheo-depth-{}.bin", std::process::id()));
        let mut bytes = b"2&2&1&".to_vec();
        for value in [1.0f32, 2.0, 3.0, 4.0] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        std::fs::write(&path, bytes).unwrap();
        let (width, height, values) = read_depth(&path).unwrap();
        assert_eq!((width, height), (2, 2));
        assert_eq!(values, vec![1.0, 2.0, 3.0, 4.0]);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn tsdf_raycast_blocks_observed_surface() {
        let r = 8usize;
        let mut grid = TsdfGrid {
            resolution: r,
            min: [0.0; 3],
            max: [8.0; 3],
            voxel: 1.0,
            values: vec![1.0; r * r * r],
        };
        for y in 4..6 {
            for z in 0..r {
                grid.values[(z * r + y) * r + 4] = -1.0;
            }
        }
        assert!(!visible_through_tsdf(
            &grid,
            [0.0, 4.0, 4.0],
            [7.0, 4.0, 4.0],
            0.5
        ));
        assert!(visible_through_tsdf(
            &grid,
            [0.0, 4.0, 4.0],
            [3.0, 4.0, 4.0],
            0.5
        ));
        assert!(visible_through_tsdf(
            &grid,
            [0.0, 6.0, 6.0],
            [7.0, 6.0, 6.0],
            0.5
        ));
    }

    #[test]
    fn missing_dense_path_is_rejected() {
        assert!(run(&TsdfOptions::default()).is_err());
    }
}

/// Parsed TSDF grid.
pub struct TsdfGrid {
    pub resolution: usize,
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub voxel: f32,
    pub values: Vec<f32>,
}

/// Read an `RTSDF1` file.
pub fn read_tsdf(path: &Path) -> Result<TsdfGrid, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    if bytes.len() < 39 || &bytes[..7] != b"RTSDF1\0" {
        return Err("tsdf: bad RTSDF1 header".into());
    }
    let resolution = u32::from_le_bytes(bytes[7..11].try_into().unwrap()) as usize;
    let mut min = [0.0f32; 3];
    let mut max = [0.0f32; 3];
    for (index, value) in min.iter_mut().enumerate() {
        *value = f32::from_le_bytes(bytes[11 + index * 4..15 + index * 4].try_into().unwrap());
    }
    for (index, value) in max.iter_mut().enumerate() {
        *value = f32::from_le_bytes(bytes[23 + index * 4..27 + index * 4].try_into().unwrap());
    }
    let voxel = f32::from_le_bytes(bytes[35..39].try_into().unwrap());
    let expected = resolution * resolution * resolution * 4;
    if bytes.len() < 39 + expected {
        return Err("tsdf: truncated grid".into());
    }
    let values = bytes[39..39 + expected]
        .chunks_exact(4)
        .map(|chunk| f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]))
        .collect();
    Ok(TsdfGrid {
        resolution,
        min,
        max,
        voxel,
        values,
    })
}

/// Sample the nearest voxel; `None` outside the grid.
fn tsdf_sample(grid: &TsdfGrid, point: [f32; 3]) -> Option<f32> {
    let r = grid.resolution;
    let axis = |value: f32, min: f32| {
        let index = ((value - min) / grid.voxel).floor();
        (index >= 0.0 && index < r as f32).then_some(index as usize)
    };
    let (x, y, z) = (
        axis(point[0], grid.min[0])?,
        axis(point[1], grid.min[1])?,
        axis(point[2], grid.min[2])?,
    );
    grid.values.get((z * r + y) * r + x).copied()
}

/// True when the segment from `camera` to `point` stays out of observed
/// negative TSDF space. Unobserved voxels (zero) are treated as unknown and do
/// not occlude; `margin` skips the surface band around the target itself.
pub fn visible_through_tsdf(
    grid: &TsdfGrid,
    camera: [f32; 3],
    point: [f32; 3],
    margin: f32,
) -> bool {
    let delta = [
        point[0] - camera[0],
        point[1] - camera[1],
        point[2] - camera[2],
    ];
    let length = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
    if !length.is_finite() || length <= 1.0e-6 {
        return true;
    }
    let step = (grid.voxel * RAY_STEP_VOXELS).max(1.0e-3);
    let start = grid.voxel * RAY_STEP_VOXELS;
    let end = length - margin.max(grid.voxel);
    if end <= start {
        return true;
    }
    let steps = (((end - start) / step).ceil() as usize).max(1);
    let threshold = -SURFACE_EPSILON_VOXELS * grid.voxel;
    for index in 0..=steps {
        let t = start + (end - start) * index as f32 / steps as f32;
        let sample = [
            camera[0] + delta[0] / length * t,
            camera[1] + delta[1] / length * t,
            camera[2] + delta[2] / length * t,
        ];
        if let Some(value) = tsdf_sample(grid, sample)
            && value < threshold
        {
            return false;
        }
    }
    true
}

/// Visibility masks from a TSDF raycast, in evidence/world units.
///
/// `tsdf_scale` maps evidence units into the TSDF frame; use 1.0 when the TSDF
/// was built in the evidence frame. A point is visible when it projects inside
/// the camera frustum and the ray to it does not enter an observed surface.
pub fn occlusion_masks(
    grid: &TsdfGrid,
    evidence: &rheo_evidence::Evidence,
    candidates: &[rheo_evidence::CameraPose],
    margin: f32,
    tsdf_scale: f32,
) -> Result<Vec<Vec<usize>>, String> {
    let intrinsics = evidence
        .intrinsics
        .ok_or("active views: evidence has no intrinsics")?;
    let scale = tsdf_scale;
    if !scale.is_finite() || scale <= 0.0 {
        return Err("active views: tsdf scale must be positive".into());
    }
    let model = |value: [f32; 3]| [value[0] / scale, value[1] / scale, value[2] / scale];
    let points: Vec<[f32; 3]> = evidence
        .points
        .iter()
        .map(|point| model(point.xyz))
        .collect();
    let mut masks = Vec::with_capacity(candidates.len());
    for camera in candidates {
        let center = model(camera.center);
        let mut visible = Vec::new();
        for (index, point) in points.iter().enumerate() {
            let Some([u, v, _]) = camera.project(intrinsics, evidence.points[index].xyz) else {
                continue;
            };
            if u < 0.0 || v < 0.0 || u >= intrinsics.width as f32 || v >= intrinsics.height as f32 {
                continue;
            }
            if visible_through_tsdf(grid, center, *point, margin) {
                visible.push(index);
            }
        }
        masks.push(visible);
    }
    Ok(masks)
}

fn opposite_signs(a: f32, b: f32) -> bool {
    (a > 0.0 && b < 0.0) || (a < 0.0 && b > 0.0)
}

/// Zero-crossing surface samples: position and unit normal.
///
/// Every voxel whose sign changes to a 6-neighbour is a surface sample. The
/// normal is the normalized central-difference gradient of the signed
/// distance, which points toward free space. When the cap is exceeded, a
/// uniform stride over the scan order keeps coverage rather than truncating
/// one corner of the volume.
pub fn surface_samples(grid: &TsdfGrid, max_points: usize) -> Vec<([f32; 3], [f32; 3])> {
    let r = grid.resolution;
    let mut samples = Vec::new();
    for z in 1..r - 1 {
        for y in 1..r - 1 {
            for x in 1..r - 1 {
                let index = (z * r + y) * r + x;
                let value = grid.values[index];
                let neighbours = [
                    grid.values[index - 1],
                    grid.values[index + 1],
                    grid.values[index - r],
                    grid.values[index + r],
                    grid.values[index - r * r],
                    grid.values[index + r * r],
                ];
                // Strict opposite signs: an unobserved voxel is zero, and a
                // zero-to-positive step is the observation boundary, not a
                // surface. Counting it fabricates lattice planes in free space.
                if !neighbours
                    .iter()
                    .any(|neighbour| opposite_signs(value, *neighbour))
                {
                    continue;
                }
                let gradient = [
                    grid.values[index + 1] - grid.values[index - 1],
                    grid.values[index + r] - grid.values[index - r],
                    grid.values[index + r * r] - grid.values[index - r * r],
                ];
                let length = (gradient[0] * gradient[0]
                    + gradient[1] * gradient[1]
                    + gradient[2] * gradient[2])
                    .sqrt();
                if length < 1.0e-9 {
                    continue;
                }
                samples.push((
                    [
                        grid.min[0] + (x as f32 + 0.5) * grid.voxel,
                        grid.min[1] + (y as f32 + 0.5) * grid.voxel,
                        grid.min[2] + (z as f32 + 0.5) * grid.voxel,
                    ],
                    [
                        gradient[0] / length,
                        gradient[1] / length,
                        gradient[2] / length,
                    ],
                ));
            }
        }
    }
    if max_points > 0 && samples.len() > max_points {
        let stride = samples.len().div_ceil(max_points);
        samples = samples.into_iter().step_by(stride).collect();
    }
    samples
}

/// Positions only; normals are dropped.
pub fn surface_points(grid: &TsdfGrid, max_points: usize) -> Vec<[f32; 3]> {
    surface_samples(grid, max_points)
        .into_iter()
        .map(|(xyz, _)| xyz)
        .collect()
}

/// Append TSDF surface points to an evidence record as `Inferred` points.
pub fn evidence_with_tsdf(
    tsdf: &Path,
    evidence: &rheo_evidence::Evidence,
    max_points: usize,
) -> Result<rheo_evidence::Evidence, String> {
    let grid = read_tsdf(tsdf)?;
    let mut evidence = evidence.clone();
    for (xyz, normal) in surface_samples(&grid, max_points) {
        evidence.points.push(rheo_evidence::EvidencePoint {
            xyz,
            rgb: [0, 0, 0],
            covariance: None,
            observations: Vec::new(),
            reprojection_error: None,
            normal: Some(normal),
            provenance: rheo_evidence::Provenance::Inferred,
        });
    }
    evidence.validate()?;
    Ok(evidence)
}

#[cfg(test)]
mod tsdf_tests {
    use super::*;

    #[test]
    fn tsdf_header_round_trips_a_tiny_grid() {
        let mut bytes = b"RTSDF1\0".to_vec();
        let resolution = 3u32;
        bytes.extend_from_slice(&resolution.to_le_bytes());
        for value in [-1.0f32, -1.0, -1.0] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        for value in [1.0f32, 1.0, 1.0] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        bytes.extend_from_slice(&0.5f32.to_le_bytes());
        for _ in 0..27 {
            bytes.extend_from_slice(&1.0f32.to_le_bytes());
        }
        let path = std::env::temp_dir().join(format!("rheo-tsdf-{}.bin", std::process::id()));
        std::fs::write(&path, bytes).unwrap();
        let grid = read_tsdf(&path).unwrap();
        assert_eq!(grid.resolution, 3);
        assert_eq!(grid.voxel, 0.5);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn gradient_normals_point_toward_free_space() {
        let resolution = 5usize;
        let values = (0..resolution * resolution * resolution)
            .map(|index| {
                let y = (index / resolution) % resolution;
                y as f32 - 2.0 + 0.1
            })
            .collect();
        let grid = TsdfGrid {
            resolution,
            min: [0.0; 3],
            max: [1.0; 3],
            voxel: 0.2,
            values,
        };
        let samples = surface_samples(&grid, 0);
        assert!(!samples.is_empty());
        for (_, normal) in samples {
            assert!(normal[1] > 0.99, "{normal:?}");
        }
    }
}
