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

    /// Pin-hole intrinsics for projection. The common COLMAP models use
    /// `(f,cx,cy)` or `(fx,fy,cx,cy)`; the distortion terms are not applied
    /// here because evidence is already in the undistorted dense frame.
    pub fn intrinsics(&self) -> (f64, f64, f64, f64) {
        let p = &self.params;
        match self.model {
            0 | 2 | 3 | 7 | 8 | 9 => (p[0], p[0], p[1], p[2]),
            1 | 4 | 5 | 6 | 10 | 11 => (p[0], p[1], p[2], p[3]),
            _ => (self.focal(), self.focal(), 0.0, 0.0),
        }
    }
}

impl ColmapImage {
    /// The camera centre in world coordinates. COLMAP stores world-to-camera,
    /// so the centre is `-R^T t`; one definition for every consumer.
    pub fn center(&self) -> [f64; 3] {
        let rotation = quaternion_rotation(self.qvec);
        let t = self.tvec;
        [
            -(rotation[0][0] * t[0] + rotation[1][0] * t[1] + rotation[2][0] * t[2]),
            -(rotation[0][1] * t[0] + rotation[1][1] * t[1] + rotation[2][1] * t[2]),
            -(rotation[0][2] * t[0] + rotation[1][2] * t[1] + rotation[2][2] * t[2]),
        ]
    }
}

/// One 2D observation of a 3-D point in a registered image.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColmapObservation {
    pub point: i64,
    pub x: f64,
    pub y: f64,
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
    /// Point observations in this image.
    pub observations: Vec<ColmapObservation>,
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
        let mut observations = Vec::with_capacity(points as usize);
        for _ in 0..points {
            let x = read_f64(&mut cursor, path)?;
            let y = read_f64(&mut cursor, path)?;
            let point = read_i64(&mut cursor, path)?;
            if point > 0 {
                observations.push(ColmapObservation { point, x, y });
            }
        }
        images.push(ColmapImage {
            id,
            qvec,
            tvec,
            camera_id,
            name,
            observations,
        });
    }
    Ok(images)
}

/// One sparse COLMAP point with its track and observed colour.
#[derive(Clone, Debug, PartialEq)]
pub struct ColmapPoint {
    pub id: i64,
    pub xyz: [f64; 3],
    pub rgb: [u8; 3],
    pub error: f64,
    /// `(image_id, point2D_idx)` pairs.
    pub track: Vec<(i32, i32)>,
}

/// Read sparse points with tracks, colours and reprojection error.
pub fn read_points_detailed(dir: &Path) -> Result<Vec<ColmapPoint>, String> {
    let path = dir.join("points3D.bin");
    let bytes = std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let mut cursor = Cursor::new(bytes.as_slice());
    let count = read_u64(&mut cursor, &path)?;
    let mut points = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let id = read_i64(&mut cursor, &path)?;
        let x = read_f64(&mut cursor, &path)?;
        let y = read_f64(&mut cursor, &path)?;
        let z = read_f64(&mut cursor, &path)?;
        let rgb = read_bytes::<3>(&mut cursor, &path)?;
        let error = read_f64(&mut cursor, &path)?;
        let track_len = read_u64(&mut cursor, &path)?;
        let mut track = Vec::with_capacity(track_len as usize);
        for _ in 0..track_len {
            let image_id = read_i32(&mut cursor, &path)?;
            let point2d_idx = read_i32(&mut cursor, &path)?;
            track.push((image_id, point2d_idx));
        }
        points.push(ColmapPoint {
            id,
            xyz: [x, y, z],
            rgb,
            error,
            track,
        });
    }
    Ok(points)
}

/// Write a COLMAP model restricted to `keep`, returning `[cameras, images, points]`.
///
/// A dense stage pays per image, and COLMAP's workspace contract requires the
/// image list, the undistorted images and the sparse model to agree. Naming a
/// subset without subsetting the model breaks that contract (measured: COLMAP
/// aborts), so this is the one writer that makes them agree. Each image's 2-D
/// list is compacted, and every point's track is rebuilt from the compacted
/// indices, so nothing dangles.
pub fn write_subset(
    dir: &Path,
    model: &ColmapModel,
    points: &[ColmapPoint],
    keep: &std::collections::HashSet<String>,
) -> Result<[usize; 3], String> {
    let images: Vec<&ColmapImage> = model
        .images
        .iter()
        .filter(|image| keep.contains(&image.name))
        .collect();
    if images.is_empty() {
        return Err("subset: no images selected".into());
    }
    let by_id: std::collections::HashMap<i64, &ColmapPoint> =
        points.iter().map(|point| (point.id, point)).collect();
    let mut observed: std::collections::HashSet<i64> = Default::default();
    for image in &images {
        for observation in &image.observations {
            observed.insert(observation.point);
        }
    }
    let mut compacted: Vec<Vec<(f64, f64, i64)>> = Vec::with_capacity(images.len());
    let mut camera_ids: std::collections::BTreeSet<i32> = Default::default();
    for image in &images {
        camera_ids.insert(image.camera_id);
        let mut rows = Vec::new();
        for observation in &image.observations {
            if observed.contains(&observation.point) && by_id.contains_key(&observation.point) {
                rows.push((observation.x, observation.y, observation.point));
            }
        }
        compacted.push(rows);
    }
    let mut tracks: std::collections::BTreeMap<i64, Vec<(i32, i32)>> = Default::default();
    for (index, image) in images.iter().enumerate() {
        for (point_index, (_, _, point)) in compacted[index].iter().enumerate() {
            tracks
                .entry(*point)
                .or_default()
                .push((image.id, point_index as i32));
        }
    }
    std::fs::create_dir_all(dir).map_err(|error| format!("{}: {error}", dir.display()))?;

    let mut bytes = Vec::new();
    write_u64(&mut bytes, camera_ids.len() as u64);
    for id in &camera_ids {
        let camera = model
            .cameras
            .get(id)
            .ok_or_else(|| format!("subset: camera {id} is missing"))?;
        write_i32(&mut bytes, camera.id);
        write_i32(&mut bytes, camera.model);
        write_u64(&mut bytes, camera.width);
        write_u64(&mut bytes, camera.height);
        for value in &camera.params {
            write_f64(&mut bytes, *value);
        }
    }
    write_bin(&dir.join("cameras.bin"), &bytes)?;

    let mut bytes = Vec::new();
    write_u64(&mut bytes, images.len() as u64);
    for (index, image) in images.iter().enumerate() {
        write_i32(&mut bytes, image.id);
        for value in image.qvec {
            write_f64(&mut bytes, value);
        }
        for value in image.tvec {
            write_f64(&mut bytes, value);
        }
        write_i32(&mut bytes, image.camera_id);
        write_c_string(&mut bytes, &image.name);
        write_u64(&mut bytes, compacted[index].len() as u64);
        for (x, y, point) in &compacted[index] {
            write_f64(&mut bytes, *x);
            write_f64(&mut bytes, *y);
            write_i64(&mut bytes, *point);
        }
    }
    write_bin(&dir.join("images.bin"), &bytes)?;

    let mut bytes = Vec::new();
    write_u64(&mut bytes, tracks.len() as u64);
    for (id, track) in &tracks {
        let point = by_id[id];
        write_i64(&mut bytes, point.id);
        for value in point.xyz {
            write_f64(&mut bytes, value);
        }
        bytes.extend_from_slice(&point.rgb);
        write_f64(&mut bytes, point.error);
        write_u64(&mut bytes, track.len() as u64);
        for (image_id, point2d) in track {
            write_i32(&mut bytes, *image_id);
            write_i32(&mut bytes, *point2d);
        }
    }
    write_bin(&dir.join("points3D.bin"), &bytes)?;
    Ok([camera_ids.len(), images.len(), tracks.len()])
}

fn write_bin(path: &Path, bytes: &[u8]) -> Result<(), String> {
    std::fs::write(path, bytes).map_err(|error| format!("{}: {error}", path.display()))
}

fn write_u64(bytes: &mut Vec<u8>, value: u64) {
    bytes.extend_from_slice(&value.to_le_bytes());
}
fn write_i32(bytes: &mut Vec<u8>, value: i32) {
    bytes.extend_from_slice(&value.to_le_bytes());
}
fn write_i64(bytes: &mut Vec<u8>, value: i64) {
    bytes.extend_from_slice(&value.to_le_bytes());
}
fn write_f64(bytes: &mut Vec<u8>, value: f64) {
    bytes.extend_from_slice(&value.to_le_bytes());
}
fn write_c_string(bytes: &mut Vec<u8>, value: &str) {
    bytes.extend_from_slice(value.as_bytes());
    bytes.push(0);
}

/// Read only sparse 3-D positions. Kept for gauge and lightweight probes.
pub fn read_points(dir: &Path) -> Result<Vec<[f64; 3]>, String> {
    Ok(read_points_detailed(dir)?
        .into_iter()
        .map(|point| point.xyz)
        .collect())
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
    fn a_subset_round_trips_and_keeps_track_indices_valid() {
        use std::collections::{BTreeMap, HashSet};
        let mut cameras = BTreeMap::new();
        cameras.insert(
            1,
            Camera {
                id: 1,
                model: 0,
                width: 64,
                height: 48,
                params: vec![50.0, 32.0, 24.0],
            },
        );
        let image = |id: i32, name: &str, points: Vec<(f64, f64, i64)>| ColmapImage {
            id,
            qvec: [1.0, 0.0, 0.0, 0.0],
            tvec: [0.0; 3],
            camera_id: 1,
            name: name.into(),
            observations: points
                .into_iter()
                .map(|(x, y, point)| ColmapObservation { point, x, y })
                .collect(),
        };
        let model = ColmapModel {
            cameras,
            images: vec![
                image(1, "a.png", vec![(1.0, 2.0, 10), (3.0, 4.0, 11)]),
                image(2, "b.png", vec![(5.0, 6.0, 11), (7.0, 8.0, 12)]),
            ],
        };
        let points = vec![
            ColmapPoint { id: 10, xyz: [0.0; 3], rgb: [1, 2, 3], error: 0.5, track: vec![] },
            ColmapPoint { id: 11, xyz: [1.0; 3], rgb: [4, 5, 6], error: 0.6, track: vec![] },
            ColmapPoint { id: 12, xyz: [2.0; 3], rgb: [7, 8, 9], error: 0.7, track: vec![] },
        ];
        let dir = std::env::temp_dir().join("rheo_colmap_subset_test");
        let _ = std::fs::remove_dir_all(&dir);
        let keep: HashSet<String> = ["b.png".to_string()].into_iter().collect();
        let stats = write_subset(&dir, &model, &points, &keep).unwrap();
        assert_eq!(stats, [1, 1, 2], "one camera, one image, its two points");
        let read = ColmapModel::read(&dir).unwrap();
        assert_eq!(read.images.len(), 1);
        assert_eq!(read.images[0].name, "b.png");
        let read_points = read_points_detailed(&dir).unwrap();
        assert_eq!(read_points.len(), 2);
        let track_of = |id: i64| {
            read_points
                .iter()
                .find(|point| point.id == id)
                .unwrap()
                .track
                .clone()
        };
        assert_eq!(track_of(11), vec![(2, 0)], "the first compacted observation");
        assert_eq!(track_of(12), vec![(2, 1)], "the second compacted observation");
        // Point 10 was only seen by the dropped image, so it is gone.
        assert!(read_points.iter().all(|point| point.id != 10));
        let _ = std::fs::remove_dir_all(&dir);
    }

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
