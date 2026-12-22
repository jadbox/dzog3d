//! Synthetic contact-field coherence sandbox.
//!
//! One irregular contact field unfolds into observed and free-roam viewpoints.
//! Verifies §15.10 direction: regions carry measured p-set invariants, sparse
//! contacts carry measured motor transforms, locally-connected unfold recovers
//! exact geometry/order, free-roam views are as coherent as recorded views,
//! generic/shuffled controls fail, and dense/enfolded contact refuses explicate
//! fabrication (implicate horizon) while the dual inverse restores the chart.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use rheo_holomovement::{
    BoundaryLink, ChartGeometry, Complex, ComplexMatrix, ContactChartError, ContactMatrix,
    DualTransform, OrderHierarchy, PSet, PreSpaceComplex, Provenance, RegionChart, RegionId,
    chart_geometry, local_chart,
};
use sha2::{Digest, Sha256};

const ROOMS: usize = 8;
const CHANNELS: usize = 4;
const MAX_NEIGHBORS: usize = 3;
const W: usize = 48;
const H: usize = 36;

#[derive(Clone)]
struct Room {
    center: [f64; 3],
    yaw: f64,
    half: [f64; 3],
    pset: [f64; CHANNELS],
    observed: bool,
}

#[derive(Clone, Copy)]
struct Motor {
    translation: [f64; 3],
    yaw: f64,
}

struct ContactField {
    rooms: Vec<Room>,
    contact: ContactMatrix,
    motors: BTreeMap<(u64, u64), Motor>,
    max_neighbors: usize,
}

#[derive(Clone, Copy)]
struct Camera {
    position: [f64; 3],
    yaw: f64,
}

fn rotate_y(yaw: f64, v: [f64; 3]) -> [f64; 3] {
    let (s, c) = yaw.sin_cos();
    [c * v[0] + s * v[2], v[1], -s * v[0] + c * v[2]]
}

fn wrap_angle(angle: f64) -> f64 {
    (angle + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU)
        - std::f64::consts::PI
}

fn motor_between(a: &Room, b: &Room) -> Motor {
    let delta = [
        b.center[0] - a.center[0],
        b.center[1] - a.center[1],
        b.center[2] - a.center[2],
    ];
    Motor {
        translation: rotate_y(-a.yaw, delta),
        yaw: wrap_angle(b.yaw - a.yaw),
    }
}

fn inverse_motor(motor: Motor) -> Motor {
    Motor {
        translation: rotate_y(
            -motor.yaw,
            [
                -motor.translation[0],
                -motor.translation[1],
                -motor.translation[2],
            ],
        ),
        yaw: wrap_angle(-motor.yaw),
    }
}

fn compose(center: [f64; 3], yaw: f64, motor: Motor) -> ([f64; 3], f64) {
    let delta = rotate_y(yaw, motor.translation);
    (
        [
            center[0] + delta[0],
            center[1] + delta[1],
            center[2] + delta[2],
        ],
        wrap_angle(yaw + motor.yaw),
    )
}

fn grid_index(index: usize) -> (usize, usize, usize) {
    (index & 1, (index >> 2) & 1, (index >> 1) & 1)
}

fn build_truth() -> Result<ContactField, String> {
    let offsets = [
        [0.00, 0.00, 0.00],
        [0.55, -0.18, 0.35],
        [0.22, 0.28, -0.42],
        [0.62, -0.05, 0.18],
        [0.10, 0.42, 0.24],
        [0.48, -0.15, -0.30],
        [0.25, -0.25, -0.18],
        [0.58, 0.16, 0.40],
    ];
    let yaws = [0.0, 0.35, -0.42, 0.12, -0.25, 0.55, -0.15, 0.30];
    let halves = [
        [1.8, 1.5, 2.3],
        [1.9, 1.5, 2.1],
        [1.7, 1.6, 2.5],
        [2.0, 1.4, 2.2],
        [1.8, 1.6, 2.4],
        [1.9, 1.5, 2.2],
        [1.7, 1.5, 2.3],
        [2.0, 1.5, 2.4],
    ];
    let mut rooms = Vec::new();
    for index in 0..ROOMS {
        let (ix, iy, iz) = grid_index(index);
        let base = [ix as f64 * 4.0, iy as f64 * 3.2, iz as f64 * 5.2];
        let center = [
            base[0] + offsets[index][0],
            base[1] + offsets[index][1],
            base[2] + offsets[index][2],
        ];
        let pset = [
            0.2 + 0.07 * index as f64,
            0.45 + 0.05 * ((index * 3) % 5) as f64,
            0.3 + 0.04 * ((index * 5) % 7) as f64,
            if index % 2 == 0 { 0.8 } else { 0.25 },
        ];
        rooms.push(Room {
            center,
            yaw: yaws[index],
            half: halves[index],
            pset,
            observed: index < 2,
        });
    }
    let mut edges = Vec::new();
    for index in 0..ROOMS {
        let (ix, iy, iz) = grid_index(index);
        if ix == 0 {
            edges.push((index, index + 1));
        }
        if iy == 0 {
            edges.push((index, index + 4));
        }
        if iz == 0 {
            edges.push((index, index + 2));
        }
    }
    let mut contact = ContactMatrix::new();
    let mut motors = BTreeMap::new();
    for (a, b) in edges {
        contact.set(RegionId(a as u64), RegionId(b as u64), Complex::ONE)?;
        contact.set(RegionId(b as u64), RegionId(a as u64), Complex::ONE)?;
        let forward = motor_between(&rooms[a], &rooms[b]);
        motors.insert((a as u64, b as u64), forward);
        motors.insert((b as u64, a as u64), inverse_motor(forward));
    }
    Ok(ContactField {
        rooms,
        contact,
        motors,
        max_neighbors: MAX_NEIGHBORS,
    })
}

fn psets(field: &ContactField) -> Result<PSet, String> {
    let mut p_sets = PSet::new(CHANNELS)?;
    for (index, room) in field.rooms.iter().enumerate() {
        p_sets.set(
            RegionId(index as u64),
            room.pset
                .iter()
                .map(|value| Complex::new(*value, 0.0))
                .collect(),
        )?;
    }
    Ok(p_sets)
}

fn pre_space_complex(field: &ContactField, p_sets: &PSet) -> Result<PreSpaceComplex, String> {
    let mut regions = Vec::new();
    for (index, room) in field.rooms.iter().enumerate() {
        let id = RegionId(index as u64);
        let boundary = field
            .contact
            .neighbors(id)
            .into_iter()
            .map(|neighbor| BoundaryLink {
                neighbor,
                orientation: 1,
                measure: 1.0,
            })
            .collect();
        regions.push(RegionChart {
            id,
            scale: 0,
            rank: 3,
            measure: 8.0 * room.half[0] * room.half[1] * room.half[2],
            boundary,
            provenance: if room.observed {
                Provenance::Observed
            } else {
                Provenance::Inferred
            },
            uncertainty: 0.0,
        });
    }
    let orders = vec![OrderHierarchy::from_samples(&[0.0, 1.0, 2.0, 3.0], 2)?];
    PreSpaceComplex::new(regions, p_sets.clone(), field.contact.clone(), orders)
}

fn unfold_rooms(
    field: &ContactField,
    start: RegionId,
    tolerance: f64,
) -> Result<BTreeMap<u64, ([f64; 3], f64)>, String> {
    if !field.contact.locally_connected(field.max_neighbors) {
        return Err(format!(
            "implicate_horizon:not_locally_connected max_degree={}",
            field.contact.max_degree()
        ));
    }
    let start_index = start.0 as usize;
    if start_index >= field.rooms.len() {
        return Err("start region out of bounds".into());
    }
    let room = &field.rooms[start_index];
    let mut poses = BTreeMap::new();
    poses.insert(start.0, (room.center, room.yaw));
    let mut queue = VecDeque::from([start]);
    while let Some(region) = queue.pop_front() {
        let (center, yaw) = poses[&region.0];
        let neighbors: BTreeSet<u64> = field
            .contact
            .entries()
            .iter()
            .filter(|entry| entry.from == region)
            .map(|entry| entry.to.0)
            .collect();
        for neighbor in neighbors {
            let Some(&motor) = field.motors.get(&(region.0, neighbor)) else {
                return Err(format!(
                    "implicate_horizon:missing_motor {}->{}",
                    region.0, neighbor
                ));
            };
            let (next_center, next_yaw) = compose(center, yaw, motor);
            if let Some((existing_center, existing_yaw)) = poses.get(&neighbor) {
                let error = ((existing_center[0] - next_center[0]).powi(2)
                    + (existing_center[1] - next_center[1]).powi(2)
                    + (existing_center[2] - next_center[2]).powi(2))
                .sqrt();
                let yaw_error = wrap_angle(existing_yaw - next_yaw).abs();
                if error > tolerance || yaw_error > tolerance * 0.25 {
                    return Err(format!(
                        "closure_mismatch:{}->{} center={error:.4} yaw={yaw_error:.4}",
                        region.0, neighbor
                    ));
                }
            } else {
                poses.insert(neighbor, (next_center, next_yaw));
                queue.push_back(RegionId(neighbor));
            }
        }
    }
    if poses.len() != field.rooms.len() {
        return Err("implicate_horizon:disconnected_contact".into());
    }
    Ok(poses)
}

fn jitter_field(base: &ContactField, amount: f64) -> Result<ContactField, String> {
    let mut field = ContactField {
        rooms: base.rooms.clone(),
        contact: base.contact.clone(),
        motors: BTreeMap::new(),
        max_neighbors: base.max_neighbors,
    };
    for (index, (key, motor)) in base.motors.iter().enumerate() {
        let phase = index as f64 * 1.7 + 0.3;
        field.motors.insert(
            *key,
            Motor {
                translation: [
                    motor.translation[0] + amount * phase.sin(),
                    motor.translation[1] + amount * 0.5 * (phase * 1.3).cos(),
                    motor.translation[2] + amount * (phase * 0.7).cos(),
                ],
                yaw: wrap_angle(motor.yaw + amount * 0.25 * (phase * 0.9).sin()),
            },
        );
    }
    Ok(field)
}

fn coherent_noise_field(base: &ContactField, amount: f64) -> Result<ContactField, String> {
    let mut rooms = base.rooms.clone();
    for (index, room) in rooms.iter_mut().enumerate() {
        if index == 0 {
            continue;
        }
        let phase = index as f64 * 1.31 + 0.7;
        room.center[0] += amount * phase.sin();
        room.center[1] += amount * 0.5 * (phase * 1.7).cos();
        room.center[2] += amount * (phase * 0.9).cos();
        room.yaw = wrap_angle(room.yaw + amount * 0.5 * (phase * 0.8).sin());
    }
    let mut field = ContactField {
        rooms: rooms.clone(),
        contact: base.contact.clone(),
        motors: BTreeMap::new(),
        max_neighbors: base.max_neighbors,
    };
    for (a, b) in base.motors.keys().copied().collect::<Vec<_>>() {
        let motor = motor_between(&rooms[a as usize], &rooms[b as usize]);
        field.motors.insert((a, b), motor);
    }
    Ok(field)
}

fn shuffled_motors(base: &ContactField) -> Result<ContactField, String> {
    let keys: Vec<(u64, u64)> = base.motors.keys().copied().collect();
    let values: Vec<Motor> = base.motors.values().copied().collect();
    let mut field = ContactField {
        rooms: base.rooms.clone(),
        contact: base.contact.clone(),
        motors: BTreeMap::new(),
        max_neighbors: base.max_neighbors,
    };
    for (index, key) in keys.iter().enumerate() {
        field.motors.insert(*key, values[(index + 5) % values.len()]);
    }
    Ok(field)
}

fn room_errors(field: &ContactField, poses: &BTreeMap<u64, ([f64; 3], f64)>) -> (f64, f64, f64) {
    let mut center_sq = 0.0;
    let mut center_max = 0.0f64;
    let mut yaw_sq = 0.0;
    for (index, room) in field.rooms.iter().enumerate() {
        let Some((center, yaw)) = poses.get(&(index as u64)) else {
            return (f64::INFINITY, f64::INFINITY, f64::INFINITY);
        };
        let error = ((center[0] - room.center[0]).powi(2)
            + (center[1] - room.center[1]).powi(2)
            + (center[2] - room.center[2]).powi(2))
        .sqrt();
        center_sq += error * error;
        center_max = center_max.max(error);
        yaw_sq += wrap_angle(*yaw - room.yaw).powi(2);
    }
    (
        (center_sq / field.rooms.len() as f64).sqrt(),
        center_max,
        (yaw_sq / field.rooms.len() as f64).sqrt(),
    )
}

fn pset_error(field: &ContactField, p_sets: &PSet) -> Result<f64, String> {
    let mut total = 0.0;
    for (index, room) in field.rooms.iter().enumerate() {
        let values = p_sets
            .values(RegionId(index as u64))
            .ok_or("p-set missing room")?;
        for (channel, expected) in room.pset.iter().enumerate() {
            total += (values[channel].re - expected).abs();
        }
    }
    Ok(total / (field.rooms.len() * CHANNELS) as f64)
}

fn generic_room_box_baseline(field: &ContactField) -> (BTreeMap<u64, ([f64; 3], f64)>, PSet) {
    let anchor = &field.rooms[0];
    let mut poses = BTreeMap::new();
    let mut p_sets = PSet::new(CHANNELS).expect("channels");
    for index in 0..field.rooms.len() {
        let (ix, iy, iz) = grid_index(index);
        let local = [ix as f64 * 4.0, iy as f64 * 3.2, iz as f64 * 5.2];
        let delta = rotate_y(anchor.yaw, local);
        poses.insert(
            index as u64,
            (
                [
                    anchor.center[0] + delta[0],
                    anchor.center[1] + delta[1],
                    anchor.center[2] + delta[2],
                ],
                anchor.yaw,
            ),
        );
        p_sets
            .set(
                RegionId(index as u64),
                anchor
                    .pset
                    .iter()
                    .map(|value| Complex::new(*value, 0.0))
                    .collect(),
            )
            .expect("pset");
    }
    (poses, p_sets)
}

fn dense_contact(field: &ContactField) -> Result<ContactMatrix, String> {
    let ids: Vec<RegionId> = (0..field.rooms.len() as u64).map(RegionId).collect();
    let mut dense = ContactMatrix::new();
    for a in &ids {
        for b in &ids {
            if a != b {
                dense.set(*a, *b, Complex::ONE)?;
            }
        }
    }
    Ok(dense)
}

fn enfold_matrix(n: usize) -> Result<ComplexMatrix, String> {
    let mut rows = Vec::with_capacity(n);
    for row in 0..n {
        let mut values = Vec::with_capacity(n);
        for col in 0..n {
            let value = if row == col {
                1.0
            } else {
                (((row * 7 + col * 5) % 11) as f64 - 5.0) * 0.015 + 0.01
            };
            values.push(Complex::new(value, 0.0));
        }
        rows.push(values);
    }
    ComplexMatrix::from_rows(&rows)
}

fn render_view(
    poses: &BTreeMap<u64, ([f64; 3], f64)>,
    psets: &BTreeMap<u64, [f64; CHANNELS]>,
    halves: &BTreeMap<u64, [f64; 3]>,
    camera: Camera,
) -> Vec<[f64; 3]> {
    let mut pixels = vec![[0.015, 0.018, 0.025]; W * H];
    let mut containing: Option<(u64, [f64; 3], f64, [f64; 3])> = None;
    for (&id, &(center, yaw)) in poses {
        let rel = [
            camera.position[0] - center[0],
            camera.position[1] - center[1],
            camera.position[2] - center[2],
        ];
        let local = rotate_y(-yaw, rel);
        if let Some(&half) = halves.get(&id) {
            if local.iter().zip(half.iter()).all(|(value, extent)| value.abs() < *extent) {
                containing = Some((id, local, yaw, half));
                break;
            }
        }
    }
    let Some((room_id, local_camera, room_yaw, half)) = containing else {
        return pixels;
    };
    let Some(pset) = psets.get(&room_id) else {
        return pixels;
    };
    let tan_half = 0.72;
    let aspect = W as f64 / H as f64;
    for py in 0..H {
        for px in 0..W {
            let u = ((px as f64 + 0.5) / W as f64 * 2.0 - 1.0) * tan_half * aspect;
            let v = (1.0 - (py as f64 + 0.5) / H as f64 * 2.0) * tan_half;
            let world_dir = rotate_y(camera.yaw, [u, v, 1.0]);
            let dir = rotate_y(-room_yaw, world_dir);
            let len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
            let dir = [dir[0] / len, dir[1] / len, dir[2] / len];
            let mut best_t = f64::INFINITY;
            let mut wall = 0usize;
            for axis in 0..3 {
                if dir[axis].abs() < 1.0e-9 {
                    continue;
                }
                let wall_coord = if dir[axis] > 0.0 {
                    half[axis]
                } else {
                    -half[axis]
                };
                let t = (wall_coord - local_camera[axis]) / dir[axis];
                if t > 1.0e-4 && t < best_t {
                    best_t = t;
                    wall = axis * 2 + usize::from(dir[axis] > 0.0);
                }
            }
            let hit = [
                local_camera[0] + dir[0] * best_t,
                local_camera[1] + dir[1] * best_t,
                local_camera[2] + dir[2] * best_t,
            ];
            let wall_shift = (wall as f64) * 0.37;
            let panel = 0.62
                + 0.24 * ((hit[0] * 1.7 + hit[1] * 1.1 + hit[2] * 1.3 + wall_shift).sin() * 0.5 + 0.5);
            let stripe = 0.82
                + 0.18 * ((hit[2] * 4.0 + hit[0] * 3.0 + pset[3] * 5.0).sin() * 0.5 + 0.5);
            let base = [
                0.18 + 0.62 * pset[0],
                0.14 + 0.55 * pset[1],
                0.12 + 0.68 * pset[2],
            ];
            let glow = if wall == 0 || wall == 5 {
                0.10 * pset[3] * panel
            } else {
                0.0
            };
            let gain = panel * stripe;
            pixels[py * W + px] = [
                (base[0] * gain + glow).clamp(0.0, 1.0),
                (base[1] * gain + glow * 0.6).clamp(0.0, 1.0),
                (base[2] * gain + glow * 0.3).clamp(0.0, 1.0),
            ];
        }
    }
    pixels
}

fn edge_mask(pixels: &[[f64; 3]]) -> Vec<bool> {
    let luma: Vec<f64> = pixels
        .iter()
        .map(|pixel| 0.2126 * pixel[0] + 0.7152 * pixel[1] + 0.0722 * pixel[2])
        .collect();
    let mut edges = vec![false; W * H];
    for y in 1..H - 1 {
        for x in 1..W - 1 {
            let gx = luma[y * W + x + 1] - luma[y * W + x - 1];
            let gy = luma[(y + 1) * W + x] - luma[(y - 1) * W + x];
            edges[y * W + x] = gx.abs() + gy.abs() > 0.08;
        }
    }
    edges
}

fn compare(truth: &[[f64; 3]], generated: &[[f64; 3]]) -> (f64, f64) {
    let mae = truth
        .iter()
        .zip(generated)
        .map(|(a, b)| {
            (a[0] - b[0]).abs() + (a[1] - b[1]).abs() + (a[2] - b[2]).abs()
        })
        .sum::<f64>()
        / (truth.len() * 3) as f64;
    let ta = edge_mask(truth);
    let ga = edge_mask(generated);
    let inter = ta.iter().zip(&ga).filter(|(a, b)| **a && **b).count();
    let union = ta.iter().zip(&ga).filter(|(a, b)| **a || **b).count();
    let iou = if union == 0 {
        1.0
    } else {
        inter as f64 / union as f64
    };
    (mae, iou)
}

fn view_coherence(
    truth_poses: &BTreeMap<u64, ([f64; 3], f64)>,
    truth_psets: &BTreeMap<u64, [f64; CHANNELS]>,
    generated_poses: &BTreeMap<u64, ([f64; 3], f64)>,
    generated_psets: &BTreeMap<u64, [f64; CHANNELS]>,
    halves: &BTreeMap<u64, [f64; 3]>,
    cameras: &[Camera],
) -> (f64, f64, f64, f64) {
    let mut mae = Vec::new();
    let mut iou = Vec::new();
    for &camera in cameras {
        let truth = render_view(truth_poses, truth_psets, halves, camera);
        let generated = render_view(generated_poses, generated_psets, halves, camera);
        let (m, i) = compare(&truth, &generated);
        mae.push(m);
        iou.push(i);
    }
    let mean_mae = mae.iter().sum::<f64>() / mae.len().max(1) as f64;
    let max_mae = mae.iter().copied().fold(0.0f64, f64::max);
    let mean_iou = iou.iter().sum::<f64>() / iou.len().max(1) as f64;
    let min_iou = iou.iter().copied().fold(1.0f64, f64::min);
    (mean_mae, max_mae, mean_iou, min_iou)
}

fn pset_map(p_sets: &PSet) -> BTreeMap<u64, [f64; CHANNELS]> {
    let mut out = BTreeMap::new();
    for (region, values) in &p_sets.values {
        let mut row = [0.0; CHANNELS];
        for (index, value) in values.iter().enumerate() {
            row[index] = value.re;
        }
        out.insert(region.0, row);
    }
    out
}

fn pose_map(poses: &BTreeMap<u64, ([f64; 3], f64)>) -> BTreeMap<u64, ([f64; 3], f64)> {
    poses.clone()
}

fn digest(payload: &serde_json::Value) -> String {
    let mut hasher = Sha256::new();
    hasher.update(serde_json::to_vec(payload).expect("serialize"));
    format!("{:x}", hasher.finalize())[..12].to_string()
}

fn main() -> Result<(), String> {
    let truth = build_truth()?;
    let truth_psets = psets(&truth)?;
    let complex = pre_space_complex(&truth, &truth_psets)?;
    complex.validate()?;
    let ids: Vec<RegionId> = (0..ROOMS as u64).map(RegionId).collect();
    let chart = local_chart(&truth.contact, &ids, MAX_NEIGHBORS).map_err(|error| format!("{error:?}"))?;
    let geometry: ChartGeometry =
        chart_geometry(&truth.contact, &ids, MAX_NEIGHBORS).map_err(|error| format!("{error:?}"))?;

    let exact_poses = unfold_rooms(&truth, RegionId(0), 1.0e-6)?;
    let (exact_center_rmse, exact_center_max, exact_yaw_rmse) = room_errors(&truth, &exact_poses);
    let exact_pset_error = pset_error(&truth, &truth_psets)?;

    let jitter = jitter_field(&truth, 0.02)?;
    let (jitter_pass, jitter_metrics) = match unfold_rooms(&jitter, RegionId(0), 0.25) {
        Ok(poses) => {
            let (rmse, max, yaw) = room_errors(&truth, &poses);
            (
                rmse <= 0.08 && max <= 0.20 && yaw <= 0.08,
                serde_json::json!({"rmse": rmse, "max": max, "yaw_rmse": yaw}),
            )
        }
        Err(error) => (false, serde_json::json!({"error": error})),
    };

    let coherent = coherent_noise_field(&truth, 0.01)?;
    let coherent_poses = unfold_rooms(&coherent, RegionId(0), 2.0)?;
    let (coherent_rmse, coherent_max, coherent_yaw) = room_errors(&truth, &coherent_poses);
    let coherent_coherence_ok = coherent_rmse <= 0.08 && coherent_max <= 0.20 && coherent_yaw <= 0.08;

    let shuffled = shuffled_motors(&truth)?;
    let (shuffled_rejected, shuffled_metrics) = match unfold_rooms(&shuffled, RegionId(0), 0.25) {
        Ok(poses) => {
            let (rmse, max, yaw) = room_errors(&truth, &poses);
            (
                rmse > 0.25 || max > 0.5 || yaw > 0.2,
                serde_json::json!({"unfolded": true, "rmse": rmse, "max": max, "yaw_rmse": yaw}),
            )
        }
        Err(error) => (true, serde_json::json!({"unfolded": false, "error": error})),
    };

    let (generic_poses, generic_psets) = generic_room_box_baseline(&truth);
    let (generic_center_rmse, generic_center_max, generic_yaw_rmse) =
        room_errors(&truth, &generic_poses);
    let generic_pset_error = pset_error(&truth, &generic_psets)?;
    let generic_control_fails = generic_center_rmse > 0.25
        || generic_yaw_rmse > 0.20
        || generic_pset_error > 0.20;

    let dense = dense_contact(&truth)?;
    let dense_refused = unfold_rooms(
        &ContactField {
            rooms: truth.rooms.clone(),
            contact: dense.clone(),
            motors: truth.motors.clone(),
            max_neighbors: MAX_NEIGHBORS,
        },
        RegionId(0),
        0.25,
    )
    .is_err();
    let dense_chart_refused = matches!(
        local_chart(&dense, &ids, MAX_NEIGHBORS),
        Err(ContactChartError::NotLocallyConnected { .. })
    );

    let alpha = ComplexMatrix::identity(CHANNELS)?;
    let transform = DualTransform::new(alpha, enfold_matrix(ROOMS)?)?;
    let inverse = transform.inverse()?;
    let enfolded = transform.apply_to_contact(&truth.contact, &ids)?;
    let restored = inverse.apply_to_contact(&enfolded, &ids)?;
    let mut contact_roundtrip_error = 0.0f64;
    for a in &ids {
        for b in &ids {
            contact_roundtrip_error = contact_roundtrip_error
                .max((truth.contact.get(*a, *b) - restored.get(*a, *b)).norm());
        }
    }
    let transformed_psets = transform.apply_to_pset(&truth_psets, &ids)?;
    let restored_psets = inverse.apply_to_pset(&transformed_psets, &ids)?;
    let pset_roundtrip_error = pset_error(&truth, &restored_psets)?;
    let enfolded_refused = matches!(
        local_chart(&enfolded, &ids, MAX_NEIGHBORS),
        Err(ContactChartError::NotLocallyConnected { .. })
    );
    let restored_chart = local_chart(&restored, &ids, MAX_NEIGHBORS).map_err(|error| format!("{error:?}"))?;
    let restored_contact = restored.entries().len() == truth.contact.entries().len()
        && contact_roundtrip_error <= 1.0e-9;
    let transformed_dense = enfolded.max_degree() > MAX_NEIGHBORS;

    let truth_pose_map = truth
        .rooms
        .iter()
        .enumerate()
        .map(|(index, room)| (index as u64, (room.center, room.yaw)))
        .collect::<BTreeMap<_, _>>();
    let truth_pset_map = pset_map(&truth_psets);
    let half_map = truth
        .rooms
        .iter()
        .enumerate()
        .map(|(index, room)| (index as u64, room.half))
        .collect::<BTreeMap<_, _>>();
    let exact_pset_map = pset_map(&truth_psets);
    let generated_pose_map = pose_map(&exact_poses);

    let mut recorded_cameras = Vec::new();
    for room_index in 0..2usize {
        let room = &truth.rooms[room_index];
        for (dx, dz, yaw_offset) in [(0.35, 0.2, 0.15), (-0.3, -0.25, -0.35)] {
            let offset = rotate_y(room.yaw, [dx, 0.15, dz]);
            recorded_cameras.push(Camera {
                position: [
                    room.center[0] + offset[0],
                    room.center[1] + offset[1],
                    room.center[2] + offset[2],
                ],
                yaw: wrap_angle(room.yaw + yaw_offset),
            });
        }
    }
    let mut free_roam_cameras = Vec::new();
    for room_index in 2..ROOMS {
        let room = &truth.rooms[room_index];
        let dx = if room_index % 2 == 0 { 0.25 } else { -0.25 };
        let offset = rotate_y(room.yaw, [dx, 0.12, 0.35]);
        free_roam_cameras.push(Camera {
            position: [
                room.center[0] + offset[0],
                room.center[1] + offset[1],
                room.center[2] + offset[2],
            ],
            yaw: wrap_angle(room.yaw + 0.25 + 0.11 * room_index as f64),
        });
    }
    let observed_cameras_truth = view_coherence(
        &truth_pose_map,
        &truth_pset_map,
        &truth_pose_map,
        &truth_pset_map,
        &half_map,
        &recorded_cameras,
    );
    let free_cameras_truth = view_coherence(
        &truth_pose_map,
        &truth_pset_map,
        &truth_pose_map,
        &truth_pset_map,
        &half_map,
        &free_roam_cameras,
    );
    let recorded_exact = view_coherence(
        &truth_pose_map,
        &truth_pset_map,
        &generated_pose_map,
        &exact_pset_map,
        &half_map,
        &recorded_cameras,
    );
    let free_exact = view_coherence(
        &truth_pose_map,
        &truth_pset_map,
        &generated_pose_map,
        &exact_pset_map,
        &half_map,
        &free_roam_cameras,
    );
    let coherent_pset_map = pset_map(&psets(&coherent)?);
    let recorded_coherent = view_coherence(
        &truth_pose_map,
        &truth_pset_map,
        &coherent_poses,
        &coherent_pset_map,
        &half_map,
        &recorded_cameras,
    );
    let free_coherent = view_coherence(
        &truth_pose_map,
        &truth_pset_map,
        &coherent_poses,
        &coherent_pset_map,
        &half_map,
        &free_roam_cameras,
    );
    let generic_pset_map = pset_map(&generic_psets);
    let recorded_generic = view_coherence(
        &truth_pose_map,
        &truth_pset_map,
        &generic_poses,
        &generic_pset_map,
        &half_map,
        &recorded_cameras,
    );
    let free_generic = view_coherence(
        &truth_pose_map,
        &truth_pset_map,
        &generic_poses,
        &generic_pset_map,
        &half_map,
        &free_roam_cameras,
    );
    let observed_only_poses: BTreeMap<u64, ([f64; 3], f64)> = generated_pose_map
        .iter()
        .filter(|(id, _)| **id < 2)
        .map(|(id, pose)| (*id, *pose))
        .collect();
    let observed_only_psets: BTreeMap<u64, [f64; CHANNELS]> = exact_pset_map
        .iter()
        .filter(|(id, _)| **id < 2)
        .map(|(id, pset)| (*id, *pset))
        .collect();
    let recorded_observed_only = view_coherence(
        &truth_pose_map,
        &truth_pset_map,
        &observed_only_poses,
        &observed_only_psets,
        &half_map,
        &recorded_cameras,
    );
    let free_observed_only = view_coherence(
        &truth_pose_map,
        &truth_pset_map,
        &observed_only_poses,
        &observed_only_psets,
        &half_map,
        &free_roam_cameras,
    );

    let exact_roam_equal = free_exact.0 <= recorded_exact.0 + 1.0e-9
        && free_exact.1 <= recorded_exact.1 + 1.0e-9
        && free_exact.2 >= recorded_exact.2 - 1.0e-9
        && free_exact.3 >= recorded_exact.3 - 1.0e-9
        && free_exact.0 <= 1.0e-9
        && free_exact.2 >= 1.0 - 1.0e-9;
    let coherent_roam_ok = coherent_coherence_ok
        && free_coherent.0 <= recorded_coherent.0 + 0.005
        && free_coherent.1 <= recorded_coherent.1 + 0.01
        && free_coherent.2 >= recorded_coherent.2 - 0.12
        && free_coherent.0 <= 0.03
        && free_coherent.2 >= 0.70;
    let generic_fails = free_generic.0 > free_exact.0 + 0.04
        && free_generic.2 < 0.25
        && recorded_generic.0 > 0.02;
    let observed_only_replay_fails = free_observed_only.0 > free_exact.0 + 0.10
        && free_observed_only.2 < 0.40
        && free_observed_only.0 > recorded_observed_only.0;

    let checks = vec![
        serde_json::json!({
            "label": "contact-field exact irregular unfold matches ground truth",
            "ok": exact_center_rmse <= 1.0e-9
                && exact_center_max <= 1.0e-9
                && exact_yaw_rmse <= 1.0e-9
                && exact_pset_error <= 1.0e-9
                && chart.dimension == 3
                && geometry.dimension == 3
                && geometry.metric_positive_definite,
            "metrics": {
                "center_rmse": exact_center_rmse,
                "center_max": exact_center_max,
                "yaw_rmse": exact_yaw_rmse,
                "pset_error": exact_pset_error,
                "rooms": exact_poses.len(),
                "chart_dimension": chart.dimension,
                "affine_dimension": geometry.affine_dimension,
                "metric_positive_definite": geometry.metric_positive_definite,
                "neighbor_distance_cv": chart.neighbor_distance_cv
            }
        }),
        serde_json::json!({
            "label": "jittered measured motors stay within tolerance",
            "ok": jitter_pass,
            "metrics": jitter_metrics
        }),
        serde_json::json!({
            "label": "procedural free-roam views are as coherent as recorded views",
            "ok": exact_roam_equal,
            "metrics": {
                "recorded_mae": recorded_exact.0,
                "recorded_max_mae": recorded_exact.1,
                "recorded_edge_iou": recorded_exact.2,
                "recorded_min_edge_iou": recorded_exact.3,
                "free_mae": free_exact.0,
                "free_max_mae": free_exact.1,
                "free_edge_iou": free_exact.2,
                "free_min_edge_iou": free_exact.3,
                "free_roam_cameras": free_roam_cameras.len(),
                "recorded_cameras": recorded_cameras.len(),
                "inferred_rooms_unfolded": exact_poses.len().saturating_sub(2),
                "truth_camera_self_check": {
                    "recorded_mae": observed_cameras_truth.0,
                    "free_mae": free_cameras_truth.0
                }
            }
        }),
        serde_json::json!({
            "label": "coherent measured-noise field preserves free-roam coherence",
            "ok": coherent_roam_ok,
            "metrics": {
                "coherent_center_rmse": coherent_rmse,
                "coherent_center_max": coherent_max,
                "coherent_yaw_rmse": coherent_yaw,
                "recorded_mae": recorded_coherent.0,
                "recorded_max_mae": recorded_coherent.1,
                "recorded_edge_iou": recorded_coherent.2,
                "free_mae": free_coherent.0,
                "free_max_mae": free_coherent.1,
                "free_edge_iou": free_coherent.2,
                "free_min_edge_iou": free_coherent.3
            }
        }),
        serde_json::json!({
            "label": "generic room-box fallback fails irregular truth control",
            "ok": generic_control_fails && generic_fails,
            "metrics": {
                "center_rmse": generic_center_rmse,
                "center_max": generic_center_max,
                "yaw_rmse": generic_yaw_rmse,
                "pset_error": generic_pset_error,
                "recorded_mae": recorded_generic.0,
                "recorded_edge_iou": recorded_generic.2,
                "free_mae": free_generic.0,
                "free_edge_iou": free_generic.2,
                "generic_rooms": generic_poses.len()
            }
        }),
        serde_json::json!({
            "label": "observed-only replay fails free-roam coherence control",
            "ok": observed_only_replay_fails,
            "metrics": {
                "recorded_mae": recorded_observed_only.0,
                "recorded_edge_iou": recorded_observed_only.2,
                "free_mae": free_observed_only.0,
                "free_edge_iou": free_observed_only.2,
                "observed_only_rooms": observed_only_poses.len()
            }
        }),
        serde_json::json!({
            "label": "shuffled contact motors fail closure control",
            "ok": shuffled_rejected,
            "metrics": shuffled_metrics
        }),
        serde_json::json!({
            "label": "nonlocal/over-connected contact becomes implicate horizon",
            "ok": dense_refused && dense_chart_refused && transformed_dense && enfolded_refused,
            "metrics": {
                "dense_max_degree": dense.max_degree(),
                "dense_unfold_refused": dense_refused,
                "dense_chart_refused": dense_chart_refused,
                "enfolded_max_degree": enfolded.max_degree(),
                "enfolded_refused": enfolded_refused
            }
        }),
        serde_json::json!({
            "label": "dual field/region transform round-trips contact and p-set",
            "ok": restored_contact && pset_roundtrip_error <= 1.0e-9 && restored_chart.dimension == chart.dimension,
            "metrics": {
                "contact_roundtrip_error": contact_roundtrip_error,
                "pset_roundtrip_error": pset_roundtrip_error,
                "restored_dimension": restored_chart.dimension,
                "restored_entries": restored.entries().len(),
                "truth_entries": truth.contact.entries().len()
            }
        }),
    ];
    let pass = checks
        .iter()
        .all(|check| check["ok"].as_bool() == Some(true));
    let mut report = serde_json::json!({
        "schema": "rheo-contact-field-unfold-sandbox/1",
        "pass": pass,
        "checks": checks,
        "comparison": {
            "contact_field_exact_center_rmse": exact_center_rmse,
            "contact_field_jitter_center_rmse": jitter_metrics.get("rmse").and_then(|value| value.as_f64()),
            "generic_fallback_center_rmse": generic_center_rmse,
            "generic_fallback_yaw_rmse": generic_yaw_rmse,
            "generic_fallback_pset_error": generic_pset_error,
            "contact_field_exact_pset_error": exact_pset_error,
            "recorded_view_mae": recorded_exact.0,
            "free_roam_view_mae": free_exact.0,
            "generic_free_roam_view_mae": free_generic.0
        }
    });
    let payload_digest = digest(&report);
    report["digest"] = serde_json::json!(payload_digest);
    println!(
        "{}",
        serde_json::to_string_pretty(&report).map_err(|error| error.to_string())?
    );
    if pass {
        Ok(())
    } else {
        Err("contact field unfold sandbox failed".into())
    }
}
