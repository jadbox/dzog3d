//! Minimal reader for COLMAP's sparse binary model.
//!
//! Only `cameras.bin` and `images.bin` are needed for dense-depth conversion.
//! The layout is COLMAP's documented little-endian binary format. A small
//! native parser keeps the ingest dependency-free; `colmap` is invoked as a
//! process, not linked as a library.

use std::collections::BTreeMap;
use std::io::{Cursor, Read};
use std::path::Path;

/// One COLMAP camera.
#[derive(Clone, Debug, PartialEq)]
pub struct Camera {
    /// Camera id.
    pub id: i32,
    /// COLMAP camera model id.
    pub model: i32,
    /// Image width.
    pub width: u64,
    /// Image height.
    pub height: u64,
    /// Model parameters, focal first.
    pub params: Vec<f64>,
}

impl Camera {
    /// Focal length in pixels (first parameter of every COLMAP model).
    pub fn focal(&self) -> f64 {
        self.params.first().copied().unwrap_or(0.0)
    }
}

/// One registered COLMAP image.
#[derive(Clone, Debug, PartialEq)]
pub struct ColmapImage {
    /// Image id.
    pub id: i32,
    /// Quaternion `(w, x, y, z)` of `cam_from_world`.
    pub qvec: [f64; 4],
    /// Translation of `cam_from_world`.
    pub tvec: [f64; 3],
    /// Camera id.
    pub camera_id: i32,
    /// Source file name.
    pub name: String,
}

/// A sparse COLMAP model.
#[derive(Clone, Debug, PartialEq)]
pub struct ColmapModel {
    /// Cameras by id.
    pub cameras: BTreeMap<i32, Camera>,
    /// Registered images, in file order.
    pub images: Vec<ColmapImage>,
}

impl ColmapModel {
    /// Read `cameras.bin` and `images.bin` from a model directory.
    pub fn read(dir: &Path) -> Result<Self, String> {
        let cameras = read_cameras(&dir.join("cameras.bin"))?;
        let images = read_images(&dir.join("images.bin"))?;
        if cameras.is_empty() {
            return Err(format!("{}: no cameras", dir.display()));
        }
        if images.is_empty() {
            return Err(format!("{}: no registered images", dir.display()));
        }
        Ok(Self { cameras, images })
    }

    /// The single camera, or an error when the model is multi-camera.
    pub fn single_camera(&self) -> Result<&Camera, String> {
        if self.cameras.len() != 1 {
            return Err(format!(
                "model has {} cameras; dense-depth needs one",
                self.cameras.len()
            ));
        }
        self.cameras.values().next().ok_or("no camera".into())
    }

    /// Registered camera centres.
    pub fn centres(&self) -> Vec<[f64; 3]> {
        self.images.iter().map(|image| self.pose(image).0).collect()
    }

    /// World-space camera centre and forward axis for one image.
    ///
    /// COLMAP stores `cam_from_world = [R | t]`; the centre is `-R^T t` and
    /// forward is `R^T e_z`, the camera's world-space `+z` axis.
    pub fn pose(&self, image: &ColmapImage) -> ([f64; 3], [f64; 3]) {
        let r = quaternion_rotation(image.qvec);
        let t = image.tvec;
        let centre = [
            -(r[0][0] * t[0] + r[1][0] * t[1] + r[2][0] * t[2]),
            -(r[0][1] * t[0] + r[1][1] * t[1] + r[2][1] * t[2]),
            -(r[0][2] * t[0] + r[1][2] * t[1] + r[2][2] * t[2]),
        ];
        let forward = [r[2][0], r[2][1], r[2][2]];
        (centre, forward)
    }
}

/// Rotation matrix from a COLMAP quaternion `(w, x, y, z)`.
pub fn quaternion_rotation(q: [f64; 4]) -> [[f64; 3]; 3] {
    let norm = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    if !(norm.is_finite() && norm > 0.0) {
        return [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    }
    let [w, x, y, z] = q.map(|value| value / norm);
    [
        [
            1.0 - 2.0 * (y * y + z * z),
            2.0 * (x * y - z * w),
            2.0 * (x * z + y * w),
        ],
        [
            2.0 * (x * y + z * w),
            1.0 - 2.0 * (x * x + z * z),
            2.0 * (y * z - x * w),
        ],
        [
            2.0 * (x * z - y * w),
            2.0 * (y * z + x * w),
            1.0 - 2.0 * (x * x + y * y),
        ],
    ]
}

fn read_cameras(path: &Path) -> Result<BTreeMap<i32, Camera>, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut cursor = Cursor::new(bytes.as_slice());
    let count = read_u64(&mut cursor, path)?;
    let mut cameras = BTreeMap::new();
    for _ in 0..count {
        let id = read_i32(&mut cursor, path)?;
        let model = read_i32(&mut cursor, path)?;
        let width = read_u64(&mut cursor, path)?;
        let height = read_u64(&mut cursor, path)?;
        let params = params_for_model(model)
            .ok_or_else(|| format!("{}: unknown camera model {model}", path.display()))?;
        let mut values = Vec::with_capacity(params);
        for _ in 0..params {
            values.push(read_f64(&mut cursor, path)?);
        }
        cameras.insert(
            id,
            Camera {
                id,
                model,
                width,
                height,
                params: values,
            },
        );
    }
    Ok(cameras)
}

fn read_images(path: &Path) -> Result<Vec<ColmapImage>, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut cursor = Cursor::new(bytes.as_slice());
    let count = read_u64(&mut cursor, path)?;
    let mut images = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let id = read_i32(&mut cursor, path)?;
        let mut qvec = [0.0; 4];
        for value in &mut qvec {
            *value = read_f64(&mut cursor, path)?;
        }
        let mut tvec = [0.0; 3];
        for value in &mut tvec {
            *value = read_f64(&mut cursor, path)?;
        }
        let camera_id = read_i32(&mut cursor, path)?;
        let name = read_c_string(&mut cursor, path)?;
        let points = read_u64(&mut cursor, path)?;
        // Each point2D is two f64 and one i64 (24 bytes).
        let next = cursor.position() + points * 24;
        if next > bytes.len() as u64 {
            return Err(format!("{}: truncated point observations", path.display()));
        }
        cursor.set_position(next);
        images.push(ColmapImage {
            id,
            qvec,
            tvec,
            camera_id,
            name,
        });
    }
    Ok(images)
}

/// Read the sparse 3-D point positions from `points3D.bin`. The gauge only
/// needs positions; the track and color payload are skipped.
pub fn read_points(dir: &Path) -> Result<Vec<[f64; 3]>, String> {
    let path = dir.join("points3D.bin");
    let bytes = std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut cursor = Cursor::new(bytes.as_slice());
    let count = read_u64(&mut cursor, &path)?;
    let mut points = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let _id = read_i64(&mut cursor, &path)?;
        let x = read_f64(&mut cursor, &path)?;
        let y = read_f64(&mut cursor, &path)?;
        let z = read_f64(&mut cursor, &path)?;
        points.push([x, y, z]);
        let _rgb = read_bytes::<3>(&mut cursor, &path)?;
        let _error = read_f64(&mut cursor, &path)?;
        let track = read_u64(&mut cursor, &path)?;
        let next = cursor.position() + track * 8;
        if next > bytes.len() as u64 {
            return Err(format!("{}: truncated point track", path.display()));
        }
        cursor.set_position(next);
    }
    Ok(points)
}

fn params_for_model(model: i32) -> Option<usize> {
    Some(match model {
        0 => 3,   // SIMPLE_PINHOLE
        1 => 4,   // PINHOLE
        2 => 4,   // SIMPLE_RADIAL
        3 => 5,   // RADIAL
        4 => 8,   // OPENCV
        5 => 8,   // OPENCV_FISHEYE
        6 => 12,  // FULL_OPENCV
        7 => 5,   // FOV
        8 => 4,   // SIMPLE_RADIAL_FISHEYE
        9 => 5,   // RADIAL_FISHEYE
        10 => 12, // THIN_PRISM_FISHEYE
        _ => return None,
    })
}

fn read_bytes<const N: usize>(cursor: &mut Cursor<&[u8]>, path: &Path) -> Result<[u8; N], String> {
    let mut bytes = [0u8; N];
    cursor
        .read_exact(&mut bytes)
        .map_err(|error| format!("{}: truncated ({error})", path.display()))?;
    Ok(bytes)
}

fn read_u64(cursor: &mut Cursor<&[u8]>, path: &Path) -> Result<u64, String> {
    Ok(u64::from_le_bytes(read_bytes(cursor, path)?))
}

fn read_i32(cursor: &mut Cursor<&[u8]>, path: &Path) -> Result<i32, String> {
    Ok(i32::from_le_bytes(read_bytes(cursor, path)?))
}

fn read_i64(cursor: &mut Cursor<&[u8]>, path: &Path) -> Result<i64, String> {
    Ok(i64::from_le_bytes(read_bytes(cursor, path)?))
}

fn read_f64(cursor: &mut Cursor<&[u8]>, path: &Path) -> Result<f64, String> {
    Ok(f64::from_le_bytes(read_bytes(cursor, path)?))
}

fn read_c_string(cursor: &mut Cursor<&[u8]>, path: &Path) -> Result<String, String> {
    let mut bytes = Vec::new();
    loop {
        let byte = read_bytes::<1>(cursor, path)?[0];
        if byte == 0 {
            break;
        }
        bytes.push(byte);
    }
    String::from_utf8(bytes)
        .map_err(|error| format!("{}: bad image name ({error})", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_quaternion_is_identity_rotation() {
        let r = quaternion_rotation([1.0, 0.0, 0.0, 0.0]);
        assert_eq!(r, [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]);
    }

    #[test]
    fn a_ninety_degree_yaw_has_the_expected_axes() {
        let s = std::f64::consts::FRAC_1_SQRT_2;
        let r = quaternion_rotation([s, 0.0, s, 0.0]);
        // +z maps to -x for this quaternion.
        assert!((r[2][0] + 1.0).abs() < 1.0e-9);
        assert!((r[2][2]).abs() < 1.0e-9);
    }

    #[test]
    fn camera_model_parameter_counts_cover_the_common_models() {
        assert_eq!(params_for_model(0), Some(3));
        assert_eq!(params_for_model(1), Some(4));
        assert_eq!(params_for_model(4), Some(8));
        assert_eq!(params_for_model(99), None);
    }
}
