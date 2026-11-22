//! Coarse TSDF from COLMAP photometric depth maps.
//!
//! The grid is a measurement product, not a render surface. It is written as
//! `RTSDF1` with bounds, voxel size, and fused signed distances. Points are
//! fit-only; no game record.

use std::path::{Path, PathBuf};

use crate::colmap::{ColmapModel, quaternion_rotation, read_points};

/// TSDF options.
#[derive(Clone, Debug)]
pub struct TsdfOptions {
    pub dense: PathBuf,
    pub out: PathBuf,
    pub resolution: usize,
    pub max_frames: usize,
    pub margin_m: f32,
}

impl Default for TsdfOptions {
    fn default() -> Self {
        Self {
            dense: PathBuf::new(),
            out: PathBuf::new(),
            resolution: 64,
            max_frames: 0,
            margin_m: 0.5,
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
    let resolution = options.resolution.clamp(16, 128);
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
                    let observed = depth[(v as usize) * width + u as usize] as f64;
                    if !observed.is_finite() || observed <= 0.0 {
                        continue;
                    }
                    let sdf = (observed - p[2]).clamp(-trunc, trunc) as f32;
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
    fn missing_dense_path_is_rejected() {
        assert!(run(&TsdfOptions::default()).is_err());
    }
}
