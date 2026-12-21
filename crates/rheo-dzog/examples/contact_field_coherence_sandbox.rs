//! Synthetic production contact-field coherence sandbox.
//!
//! Builds one irregular 8-region synthetic seed, compiles it through the
//! production `rheo_dzog::contact_field::compile_contact_field` and unfolds it
//! through `ContactField::unfold_measured_geometry`; then measures rendered
//! coherence from multiple recorded and free-roam camera positions against
//! ground truth. Controls: missing motors become horizon, an inconsistent
//! motor cycle is measured, observed-only replay and generic room-box baseline
//! fail, coherent measured noise stays coherent, and dense contacts refuse the
//! local chart.

use std::collections::BTreeMap;

use rheo_dzog::contact_field::{CONTACT_FIELD_CHANNELS, ContactField, compile_contact_field};
use rheo_dzog::implicate::{
    BiomeContact, BiomeContactDetail, BiomeFrame, BiomeRegion, BiomeRegionDetail,
    BiomeTransitionMotor, ImplicateSeed, SeedAtom, SeedBiome, SeedBounds, SeedHeat, SeedMaterial,
    SeedPlane,
};
use rheo_dzog::observed_world::MeasuredSupportFrame;
use rheo_dzog::provenance::{Origin, ProducerRelation, ProvenanceRecord};
use rheo_holomovement::{
    Complex, ContactChartError, ContactMatrix, RegionId, chart_geometry, local_chart,
};
use sha2::{Digest, Sha256};

const ROOMS: usize = 8;
const W: usize = 48;
const H: usize = 36;
const MAX_NEIGHBORS: usize = 3;

#[derive(Clone)]
struct Room {
    center: [f64; 3],
    yaw: f64,
    half: [f64; 3],
    pset: [f64; 4],
    observed: bool,
}

#[derive(Clone, Copy)]
struct Camera {
    position: [f64; 3],
    yaw: f64,
}

#[derive(Clone, Copy)]
enum MotorMode {
    Measured,
    Missing,
    DropIncident(u16),
    Perturb { a: u16, b: u16, delta: [f32; 3] },
    Jitter { amount: f32 },
}

fn rotate_y(yaw: f64, v: [f64; 3]) -> [f64; 3] {
    let (s, c) = yaw.sin_cos();
    [c * v[0] + s * v[2], v[1], -s * v[0] + c * v[2]]
}

fn wrap_angle(angle: f64) -> f64 {
    (angle + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU)
        - std::f64::consts::PI
}

fn grid_index(index: usize) -> (usize, usize, usize) {
    (index & 1, (index >> 2) & 1, (index >> 1) & 1)
}

fn grid_edges() -> Vec<(usize, usize)> {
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
    edges
}

fn build_rooms() -> Vec<Room> {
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
    (0..ROOMS)
        .map(|index| {
            let (ix, iy, iz) = grid_index(index);
            let base = [ix as f64 * 4.0, iy as f64 * 3.2, iz as f64 * 5.2];
            Room {
                center: [
                    base[0] + offsets[index][0],
                    base[1] + offsets[index][1],
                    base[2] + offsets[index][2],
                ],
                yaw: yaws[index],
                half: halves[index],
                pset: [
                    0.2 + 0.07 * index as f64,
                    0.45 + 0.05 * ((index * 3) % 5) as f64,
                    0.3 + 0.04 * ((index * 5) % 7) as f64,
                    if index % 2 == 0 { 0.8 } else { 0.25 },
                ],
                observed: index < 2,
            }
        })
        .collect()
}

fn provenance() -> ProvenanceRecord {
    ProvenanceRecord::new(Origin::Observed, ProducerRelation::ObservedEvidence, 0)
}

fn region_detail(
    materials: [u16; 4],
    support_frames: [Option<MeasuredSupportFrame>; 3],
    feature_emission: f32,
) -> BiomeRegionDetail {
    BiomeRegionDetail {
        openness: 0.2,
        ceiling_openness: 0.0,
        sky_openness: 0.0,
        portal_width: 0.2,
        portal_height: 0.3,
        portal_offset: 0.0,
        aspect: 1.0,
        confidence: 0.9,
        support_count: 4,
        contact_weights: [0.25; 4],
        forms: [0; 4],
        support_materials: [materials[2], materials[0], materials[3]],
        floor_level: None,
        ceiling_level: None,
        measured_light: [feature_emission, 1.0],
        features_by_support: [0; 3],
        max_feature_emission: feature_emission,
        plane_family: [0.0, 0.0, 1.0],
        provenance: provenance(),
        support_radiance: [None; 3],
        support_spatial: [None; 3],
        support_frames,
    }
}

fn build_seed(
    rooms: &[Room],
    edges: &[(usize, usize)],
    mode: MotorMode,
    frame: Option<BiomeFrame>,
) -> Result<ImplicateSeed, String> {
    let mut seed = ImplicateSeed::new(
        0.25,
        SeedBounds::new([-32.0; 3], [32.0; 3])?,
        2,
        [5u8; 32],
    )?;
    let mut region_materials = Vec::with_capacity(ROOMS);
    for room in rooms {
        // Encode the 4 measured p-set channels into measured material albedos
        // so the production ContactField channels recover them losslessly.
        let wall = seed.push_material(SeedMaterial {
            albedo: [room.pset[0] as f32; 3],
            roughness: 0.6,
            form: 1,
            weight: 1.0,
        })?;
        let accent = seed.push_material(SeedMaterial {
            albedo: [1.0, (1.0 - room.pset[2]) as f32, (1.0 - room.pset[2]) as f32],
            roughness: 0.6,
            form: 2,
            weight: 1.0,
        })?;
        let floor = seed.push_material(SeedMaterial {
            albedo: [room.pset[1] as f32; 3],
            roughness: 0.6,
            form: 3,
            weight: 1.0,
        })?;
        region_materials.push([wall, accent, floor, floor]);
    }
    let mut regions = Vec::with_capacity(ROOMS);
    for (index, room) in rooms.iter().enumerate() {
        let mut contact = [u16::MAX; 4];
        let mut slot = 0usize;
        for &(a, b) in edges {
            let neighbor = if a == index {
                Some(b)
            } else if b == index {
                Some(a)
            } else {
                None
            };
            if let Some(neighbor) = neighbor {
                if slot >= contact.len() {
                    return Err("synthetic region degree exceeds the contact slots".into());
                }
                contact[slot] = neighbor as u16;
                slot += 1;
            }
        }
        let normal = rotate_y(room.yaw, [0.0, 0.0, 1.0]);
        let wall_normal = [normal[0] as f32, normal[1] as f32, normal[2] as f32];
        let support_frames = [
            Some(MeasuredSupportFrame {
                center: [
                    room.center[0] as f32,
                    (room.center[1] - room.half[1]) as f32,
                    room.center[2] as f32,
                ],
                normal: [0.0, 1.0, 0.0],
                extent: [room.half[0] as f32, room.half[2] as f32],
                material: region_materials[index][2],
            }),
            Some(MeasuredSupportFrame {
                center: [
                    (room.center[0] + normal[0] * room.half[2]) as f32,
                    room.center[1] as f32,
                    (room.center[2] + normal[2] * room.half[2]) as f32,
                ],
                normal: wall_normal,
                extent: [room.half[0] as f32, room.half[1] as f32],
                material: region_materials[index][0],
            }),
            Some(MeasuredSupportFrame {
                center: [
                    room.center[0] as f32,
                    (room.center[1] + room.half[1]) as f32,
                    room.center[2] as f32,
                ],
                normal: [0.0, -1.0, 0.0],
                extent: [room.half[0] as f32, room.half[2] as f32],
                material: region_materials[index][2],
            }),
        ];
        regions.push(BiomeRegion {
            id: index as u16,
            materials: region_materials[index],
            plane_family: wall_normal,
            extent: [
                (2.0 * room.half[0]) as f32,
                (2.0 * room.half[1]) as f32,
                (2.0 * room.half[2]) as f32,
            ],
            contact,
            form: 0,
            aperture: 0.2,
            light: [room.pset[3] as f32, 1.0],
            weight: 1.0,
            provenance: if room.observed {
                Origin::Observed
            } else {
                Origin::Inferred
            },
            detail: Some(region_detail(
                region_materials[index],
                support_frames,
                room.pset[3] as f32,
            )),
        });
    }
    let mut contacts = Vec::with_capacity(edges.len());
    for (motor_index, &(a, b)) in edges.iter().enumerate() {
        let (delta, motor_yaw) = {
            let delta = [
                rooms[b].center[0] - rooms[a].center[0],
                rooms[b].center[1] - rooms[a].center[1],
                rooms[b].center[2] - rooms[a].center[2],
            ];
            (rotate_y(-rooms[a].yaw, delta), wrap_angle(rooms[b].yaw - rooms[a].yaw))
        };
        let mut translation = [delta[0] as f32, delta[1] as f32, delta[2] as f32];
        let mut yaw = motor_yaw as f32;
        let mut present = true;
        match mode {
            MotorMode::Measured => {}
            MotorMode::Missing => present = false,
            MotorMode::DropIncident(region) => {
                if a as u16 == region || b as u16 == region {
                    present = false;
                }
            }
            MotorMode::Perturb { a: pa, b: pb, delta } => {
                if (a as u16 == pa && b as u16 == pb) || (a as u16 == pb && b as u16 == pa) {
                    for axis in 0..3 {
                        translation[axis] += delta[axis];
                    }
                }
            }
            MotorMode::Jitter { amount } => {
                let phase = motor_index as f32 * 1.7 + 0.3;
                translation[0] += amount * phase.sin();
                translation[1] += amount * 0.5 * (phase * 1.3).cos();
                translation[2] += amount * (phase * 0.7).cos();
                yaw += amount * 0.25 * (phase * 0.9).sin();
            }
        }
        let motor = present.then_some(BiomeTransitionMotor {
            rotor: [0.0, (yaw * 0.5).sin(), 0.0, (yaw * 0.5).cos()],
            translation,
            scale: 1.0,
        });
        contacts.push(BiomeContact {
            a: a as u16,
            b: b as u16,
            aperture: 0.2,
            transmission: 0.8,
            weight: 1.0,
            provenance: Origin::Observed,
            detail: Some(BiomeContactDetail {
                transitions: 1,
                measured_weight: 1.0,
                confidence: 1.0,
                portal_width: 0.2,
                portal_height: 0.3,
                portal_offset: 0.0,
                open_sky_share: 0.0,
                dihedral: Some(0.0),
                level_delta: Some(translation[1]),
                motor,
                provenance: provenance(),
            }),
        });
    }
    let biome = SeedBiome {
        source_digest: [5u8; 32],
        observer_digest: [6u8; 32],
        regions,
        contacts,
        motors: Vec::new(),
        objects: Vec::new(),
        world_merge: None,
        frame,
    };
    for (index, room) in rooms.iter().enumerate() {
        let normal = rotate_y(room.yaw, [0.0, 0.0, 1.0]);
        let wall_normal = [normal[0] as f32, normal[1] as f32, normal[2] as f32];
        let wall_center = [
            (room.center[0] + normal[0] * room.half[2]) as f32,
            room.center[1] as f32,
            (room.center[2] + normal[2] * room.half[2]) as f32,
        ];
        let offset = -(wall_normal[0] * wall_center[0]
            + wall_normal[1] * wall_center[1]
            + wall_normal[2] * wall_center[2]);
        let (tu, tv) = MeasuredSupportFrame::tangent_basis(wall_normal);
        for (u, v) in [(-0.25f32, 0.2f32), (0.3, -0.15), (0.0, 0.3), (-0.1, -0.25)] {
            let position = [
                wall_center[0] + tu[0] * u + tv[0] * v,
                wall_center[1] + tu[1] * u + tv[1] * v,
                wall_center[2] + tu[2] * u + tv[2] * v,
            ];
            seed.push_atom(SeedAtom {
                position,
                plane: SeedPlane::new(wall_normal, offset, 1.0, 0.0)?,
                distinction: [1.0, 1.0, 0.0, 1.0],
                heat: SeedHeat::new(0.1, 0.1, 0.1, 0.1)?,
                scale: 0,
                material: region_materials[index][0],
                provenance: Origin::Observed,
                observations: 1,
                residual: 0.01,
            })?;
        }
    }
    seed.biome = Some(biome);
    seed.validate()?;
    Ok(seed)
}

fn compile(
    rooms: &[Room],
    edges: &[(usize, usize)],
    mode: MotorMode,
    frame: Option<BiomeFrame>,
) -> Result<ContactField, String> {
    let seed = build_seed(rooms, edges, mode, frame)?;
    compile_contact_field(&seed)
}

fn pose_map(field: &ContactField) -> (BTreeMap<u64, ([f64; 3], f64)>, rheo_dzog::contact_field::MeasuredUnfold) {
    let unfolded = field.unfold_measured_geometry(0);
    let poses = unfolded
        .poses
        .iter()
        .map(|(region, (center, yaw))| {
            (
                u64::from(*region),
                (
                    [center[0] as f64, center[1] as f64, center[2] as f64],
                    *yaw as f64,
                ),
            )
        })
        .collect();
    (poses, unfolded)
}

fn truth_pose_map(rooms: &[Room]) -> BTreeMap<u64, ([f64; 3], f64)> {
    rooms
        .iter()
        .enumerate()
        .map(|(index, room)| (index as u64, (room.center, room.yaw)))
        .collect()
}

fn truth_pset_map(rooms: &[Room]) -> BTreeMap<u64, [f64; 4]> {
    rooms
        .iter()
        .enumerate()
        .map(|(index, room)| (index as u64, room.pset))
        .collect()
}

fn field_pset_map(field: &ContactField) -> Result<BTreeMap<u64, [f64; 4]>, String> {
    let mut out = BTreeMap::new();
    for index in 0..field.regions.len() {
        let values = field
            .complex
            .p_sets
            .values(RegionId(index as u64))
            .ok_or("region p-set missing from field")?;
        if values.len() != CONTACT_FIELD_CHANNELS {
            return Err("region p-set channel count mismatch".into());
        }
        out.insert(
            index as u64,
            [
                values[12].re,
                values[13].re,
                values[14].re,
                values[15].re,
            ],
        );
    }
    Ok(out)
}

fn half_map(rooms: &[Room]) -> BTreeMap<u64, [f64; 3]> {
    rooms
        .iter()
        .enumerate()
        .map(|(index, room)| (index as u64, room.half))
        .collect()
}

fn pose_errors(rooms: &[Room], poses: &BTreeMap<u64, ([f64; 3], f64)>) -> (f64, f64, f64) {
    let mut center_sq = 0.0;
    let mut center_max = 0.0f64;
    let mut yaw_sq = 0.0;
    for (index, room) in rooms.iter().enumerate() {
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
        (center_sq / rooms.len() as f64).sqrt(),
        center_max,
        (yaw_sq / rooms.len() as f64).sqrt(),
    )
}

fn pset_error(rooms: &[Room], psets: &BTreeMap<u64, [f64; 4]>) -> f64 {
    let mut total = 0.0;
    for (index, room) in rooms.iter().enumerate() {
        let Some(values) = psets.get(&(index as u64)) else {
            return f64::INFINITY;
        };
        for channel in 0..4 {
            total += (values[channel] - room.pset[channel]).abs();
        }
    }
    total / (rooms.len() * 4) as f64
}

fn render_view(
    poses: &BTreeMap<u64, ([f64; 3], f64)>,
    psets: &BTreeMap<u64, [f64; 4]>,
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
            if local
                .iter()
                .zip(half.iter())
                .all(|(value, extent)| value.abs() < *extent)
            {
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
                + 0.24
                    * ((hit[0] * 1.7 + hit[1] * 1.1 + hit[2] * 1.3 + wall_shift).sin() * 0.5 + 0.5);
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
        .map(|(a, b)| (a[0] - b[0]).abs() + (a[1] - b[1]).abs() + (a[2] - b[2]).abs())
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
    truth_psets: &BTreeMap<u64, [f64; 4]>,
    generated_poses: &BTreeMap<u64, ([f64; 3], f64)>,
    generated_psets: &BTreeMap<u64, [f64; 4]>,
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

fn coherent_noise_rooms(base: &[Room], amount: f64) -> Vec<Room> {
    let mut rooms = base.to_vec();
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
    rooms
}

fn generic_room_box(
    rooms: &[Room],
) -> (BTreeMap<u64, ([f64; 3], f64)>, BTreeMap<u64, [f64; 4]>) {
    let anchor = &rooms[0];
    let mut poses = BTreeMap::new();
    let mut psets = BTreeMap::new();
    for index in 0..rooms.len() {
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
        psets.insert(index as u64, anchor.pset);
    }
    (poses, psets)
}

fn digest(payload: &serde_json::Value) -> String {
    let mut hasher = Sha256::new();
    hasher.update(serde_json::to_vec(payload).expect("serialize"));
    format!("{:x}", hasher.finalize())[..12].to_string()
}

fn write_ppm(path: &std::path::Path, pixels: &[[f64; 3]]) -> Result<(), String> {
    let mut raw = Vec::with_capacity(W * H * 3 + 32);
    raw.extend_from_slice(format!("P6\n{W} {H}\n255\n").as_bytes());
    for pixel in pixels {
        for channel in pixel {
            raw.push((channel.clamp(0.0, 1.0) * 255.0).round() as u8);
        }
    }
    std::fs::write(path, raw).map_err(|error| format!("{}: {error}", path.display()))
}

fn main() -> Result<(), String> {
    let rooms = build_rooms();
    let edges = grid_edges();
    let truth_poses = truth_pose_map(&rooms);
    let truth_psets = truth_pset_map(&rooms);
    let halves = half_map(&rooms);

    let field = compile(&rooms, &edges, MotorMode::Measured, None)?;
    let base_frame_count = field.support_frames.iter().flatten().count();
    let summary = field.summary();
    let ids: Vec<RegionId> = (0..ROOMS as u64).map(RegionId).collect();
    let chart = local_chart(&field.complex.contact, &ids, MAX_NEIGHBORS)
        .map_err(|error| format!("{error:?}"))?;
    let geometry = chart_geometry(&field.complex.contact, &ids, MAX_NEIGHBORS)
        .map_err(|error| format!("{error:?}"))?;
    let (exact_poses, exact_unfold) = pose_map(&field);
    let (exact_center_rmse, exact_center_max, exact_yaw_rmse) =
        pose_errors(&rooms, &exact_poses);
    let exact_psets = field_pset_map(&field)?;
    let exact_pset_error = pset_error(&rooms, &exact_psets);

    let gauge = BiomeFrame {
        origin: [0.25, -0.5, 0.75],
        rotation: [[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]],
        scale: 0.5,
    };
    let gauged = compile(&rooms, &edges, MotorMode::Measured, Some(gauge))?;
    let (gauged_poses, gauged_unfold) = pose_map(&gauged);
    let mut gauged_center_max = 0.0f64;
    let mut gauged_yaw_max = 0.0f64;
    for (index, room) in rooms.iter().enumerate() {
        let relative = [
            (room.center[0] - rooms[0].center[0]) as f32,
            (room.center[1] - rooms[0].center[1]) as f32,
            (room.center[2] - rooms[0].center[2]) as f32,
        ];
        let expected = gauge.to_scene_translation(relative);
        let Some((center, yaw)) = gauged_poses.get(&(index as u64)) else {
            gauged_center_max = f64::INFINITY;
            continue;
        };
        let error = ((center[0] - f64::from(expected[0])).powi(2)
            + (center[1] - f64::from(expected[1])).powi(2)
            + (center[2] - f64::from(expected[2])).powi(2))
        .sqrt();
        gauged_center_max = gauged_center_max.max(error);
        let expected_yaw = wrap_angle(room.yaw - rooms[0].yaw);
        gauged_yaw_max = gauged_yaw_max.max(wrap_angle(*yaw - expected_yaw).abs());
    }
    let mut gauged_frame_center_error = 0.0f64;
    let mut gauged_frame_normal_error = 0.0f64;
    let mut gauged_frame_material_ok = true;
    for (index, frames) in field.support_frames.iter().enumerate() {
        for (slot, raw) in frames.iter().enumerate() {
            let Some(raw) = raw else {
                continue;
            };
            let Some(transformed) = gauged
                .support_frames
                .get(index)
                .and_then(|region_frames| region_frames[slot])
            else {
                gauged_frame_center_error = f64::INFINITY;
                continue;
            };
            let expected_center = gauge.to_scene_point(raw.center);
            let expected_normal = gauge.to_scene_direction(raw.normal);
            let expected_extent = gauge.to_scene_extent(raw.extent);
            for axis in 0..3 {
                gauged_frame_center_error = gauged_frame_center_error
                    .max((transformed.center[axis] - expected_center[axis]).abs() as f64);
                gauged_frame_normal_error = gauged_frame_normal_error
                    .max((transformed.normal[axis] - expected_normal[axis]).abs() as f64);
            }
            for axis in 0..2 {
                gauged_frame_center_error = gauged_frame_center_error
                    .max((transformed.extent[axis] - expected_extent[axis]).abs() as f64);
            }
            gauged_frame_material_ok &= transformed.material == raw.material;
        }
    }
    let gauge_ok = base_frame_count == ROOMS * 3
        && gauged_unfold.reached_regions == ROOMS
        && gauged_unfold.horizon_edges == 0
        && gauged_unfold.cycle_center_error_max <= 1.0e-5
        && gauged_center_max <= 1.0e-4
        && gauged_yaw_max <= 1.0e-5
        && gauged_frame_center_error <= 1.0e-4
        && gauged_frame_normal_error <= 1.0e-3
        && gauged_frame_material_ok;
    let alignment = &field.shell_alignment;
    let alignment_ok = alignment.atoms == ROOMS * 4
        && alignment.matched == alignment.atoms
        && alignment.unmatched == 0
        && alignment.material_matched == alignment.atoms
        && alignment.plane_distance_max <= 1.0e-4
        && alignment.normal_angle_max <= 1.0e-4
        && alignment.region_atoms.iter().all(|&atoms| atoms == 4);

    let jitter = compile(&rooms, &edges, MotorMode::Jitter { amount: 0.02 }, None)?;
    let (jitter_poses, _) = pose_map(&jitter);
    let (jitter_rmse, jitter_max, jitter_yaw) = pose_errors(&rooms, &jitter_poses);
    let jitter_ok = jitter_rmse <= 0.08 && jitter_max <= 0.20 && jitter_yaw <= 0.08;

    let noisy_rooms = coherent_noise_rooms(&rooms, 0.01);
    let coherent = compile(&noisy_rooms, &edges, MotorMode::Measured, None)?;
    let (coherent_poses, coherent_unfold) = pose_map(&coherent);
    let (coherent_rmse, coherent_max, coherent_yaw) =
        pose_errors(&rooms, &coherent_poses);
    let coherent_psets = field_pset_map(&coherent)?;
    let coherent_coherence_ok =
        coherent_rmse <= 0.08 && coherent_max <= 0.20 && coherent_yaw <= 0.08;

    let observed_only = compile(&rooms, &edges, MotorMode::Missing, None)?;
    let (observed_only_poses, observed_only_unfold) = pose_map(&observed_only);
    let observed_only_psets = field_pset_map(&observed_only)?;
    let observed_only_horizon =
        observed_only_unfold.reached_regions == 1 && observed_only_unfold.horizon_edges >= 3;

    let dropped = compile(&rooms, &edges, MotorMode::DropIncident(5), None)?;
    let (dropped_poses, dropped_unfold) = pose_map(&dropped);
    let dropped_horizon = dropped_unfold.reached_regions == ROOMS - 1
        && dropped_unfold.horizon_edges >= 3
        && !dropped_poses.contains_key(&5);

    let inconsistent = compile(
        &rooms,
        &edges,
        MotorMode::Perturb {
            a: 0,
            b: 1,
            delta: [0.0, 0.0, 0.5],
        },
        None,
    )?;
    let (inconsistent_poses, inconsistent_unfold) = pose_map(&inconsistent);
    let inconsistent_cycle_ok = inconsistent_unfold.cycle_edges >= 1
        && inconsistent_unfold.cycle_center_error_max > 0.1;
    let (inconsistent_rmse, _, _) = pose_errors(&rooms, &inconsistent_poses);

    let (generic_poses, generic_psets) = generic_room_box(&rooms);
    let (generic_center_rmse, _, generic_yaw_rmse) =
        pose_errors(&rooms, &generic_poses);
    let generic_pset_error = pset_error(&rooms, &generic_psets);
    let generic_control_fails =
        generic_center_rmse > 0.25 || generic_yaw_rmse > 0.20 || generic_pset_error > 0.20;

    let dense_ids = ids.clone();
    let mut dense = ContactMatrix::new();
    for a in &dense_ids {
        for b in &dense_ids {
            if a != b {
                dense.set(*a, *b, Complex::ONE)?;
            }
        }
    }
    let dense_refused = matches!(
        local_chart(&dense, &dense_ids, MAX_NEIGHBORS),
        Err(ContactChartError::NotLocallyConnected { .. })
    ) && dense.max_degree() > MAX_NEIGHBORS;

    let mut recorded_cameras = Vec::new();
    for room_index in 0..2usize {
        let room = &rooms[room_index];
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
        let room = &rooms[room_index];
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

    let recorded_exact = view_coherence(
        &truth_poses,
        &truth_psets,
        &exact_poses,
        &exact_psets,
        &halves,
        &recorded_cameras,
    );
    let free_exact = view_coherence(
        &truth_poses,
        &truth_psets,
        &exact_poses,
        &exact_psets,
        &halves,
        &free_roam_cameras,
    );
    let recorded_coherent = view_coherence(
        &truth_poses,
        &truth_psets,
        &coherent_poses,
        &coherent_psets,
        &halves,
        &recorded_cameras,
    );
    let free_coherent = view_coherence(
        &truth_poses,
        &truth_psets,
        &coherent_poses,
        &coherent_psets,
        &halves,
        &free_roam_cameras,
    );
    let recorded_generic = view_coherence(
        &truth_poses,
        &truth_psets,
        &generic_poses,
        &generic_psets,
        &halves,
        &recorded_cameras,
    );
    let free_generic = view_coherence(
        &truth_poses,
        &truth_psets,
        &generic_poses,
        &generic_psets,
        &halves,
        &free_roam_cameras,
    );
    let recorded_observed_only = view_coherence(
        &truth_poses,
        &truth_psets,
        &observed_only_poses,
        &observed_only_psets,
        &halves,
        &recorded_cameras,
    );
    let free_observed_only = view_coherence(
        &truth_poses,
        &truth_psets,
        &observed_only_poses,
        &observed_only_psets,
        &halves,
        &free_roam_cameras,
    );

    if let Ok(dir) = std::env::var("CONTACT_FIELD_RENDER_DIR") {
        let dir = std::path::Path::new(&dir);
        std::fs::create_dir_all(dir).map_err(|error| error.to_string())?;
        let mut manifest = Vec::new();
        for (group, cameras) in [
            ("recorded", recorded_cameras.as_slice()),
            ("free_roam", free_roam_cameras.as_slice()),
        ] {
            for (index, camera) in cameras.iter().enumerate() {
                let truth = render_view(&truth_poses, &truth_psets, &halves, *camera);
                let exact = render_view(&exact_poses, &exact_psets, &halves, *camera);
                let coherent = render_view(&coherent_poses, &coherent_psets, &halves, *camera);
                let prefix = format!("{group}_{index}");
                write_ppm(&dir.join(format!("{prefix}_truth.ppm")), &truth)?;
                write_ppm(&dir.join(format!("{prefix}_field.ppm")), &exact)?;
                write_ppm(&dir.join(format!("{prefix}_coherent.ppm")), &coherent)?;
                manifest.push(serde_json::json!({
                    "group": group,
                    "index": index,
                    "prefix": prefix,
                    "yaw": camera.yaw
                }));
            }
        }
        let manifest_path = dir.join("manifest.json");
        std::fs::write(
            manifest_path,
            serde_json::to_string_pretty(&manifest).map_err(|error| error.to_string())?,
        )
        .map_err(|error| error.to_string())?;
    }

    let exact_roam_equal = free_exact.0 <= recorded_exact.0 + 1.0e-6
        && free_exact.2 >= recorded_exact.2 - 1.0e-6;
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
            "label": "production ContactField compiles the sparse synthetic field",
            "ok": summary.regions == ROOMS
                && summary.contacts == edges.len()
                && summary.max_degree == MAX_NEIGHBORS
                && summary.locally_connected
                && field.complex.validate().is_ok()
                && chart.dimension == 3
                && geometry.dimension == 3,
            "metrics": {
                "regions": summary.regions,
                "contacts": summary.contacts,
                "max_degree": summary.max_degree,
                "locally_connected": summary.locally_connected,
                "chart_dimension": chart.dimension,
                "geometry_dimension": geometry.dimension,
                "observed_regions": summary.observed_regions,
                "inferred_regions": summary.inferred_regions
            }
        }),
        serde_json::json!({
            "label": "measured support frames and scene gauge carry coherently through production",
            "ok": gauge_ok,
            "metrics": {
                "support_frames": base_frame_count,
                "reached_regions": gauged_unfold.reached_regions,
                "horizon_edges": gauged_unfold.horizon_edges,
                "cycle_center_error_max": gauged_unfold.cycle_center_error_max,
                "center_max": gauged_center_max,
                "yaw_max": gauged_yaw_max,
                "frame_center_extent_error": gauged_frame_center_error,
                "frame_normal_error": gauged_frame_normal_error,
                "frame_material_ok": gauged_frame_material_ok
            }
        }),
        serde_json::json!({
            "label": "observed shell aligns to measured support frames",
            "ok": alignment_ok,
            "metrics": {
                "atoms": alignment.atoms,
                "matched": alignment.matched,
                "unmatched": alignment.unmatched,
                "plane_distance_max": alignment.plane_distance_max,
                "normal_angle_max": alignment.normal_angle_max,
                "region_atoms": alignment.region_atoms
            }
        }),
        serde_json::json!({
            "label": "production unfold recovers exact irregular geometry and measured p-sets",
            "ok": exact_unfold.reached_regions == ROOMS
                && exact_unfold.horizon_edges == 0
                && exact_unfold.cycle_edges >= ROOMS - 1
                && exact_unfold.cycle_center_error_max <= 1.0e-5
                && exact_unfold.cycle_yaw_error_max <= 1.0e-5
                && exact_center_rmse <= 1.0e-5
                && exact_center_max <= 1.0e-4
                && exact_yaw_rmse <= 1.0e-5
                && exact_pset_error <= 1.0e-6,
            "metrics": {
                "reached_regions": exact_unfold.reached_regions,
                "horizon_edges": exact_unfold.horizon_edges,
                "cycle_edges": exact_unfold.cycle_edges,
                "cycle_center_error_max": exact_unfold.cycle_center_error_max,
                "cycle_yaw_error_max": exact_unfold.cycle_yaw_error_max,
                "center_rmse": exact_center_rmse,
                "center_max": exact_center_max,
                "yaw_rmse": exact_yaw_rmse,
                "pset_error": exact_pset_error
            }
        }),
        serde_json::json!({
            "label": "measured jitter stays coherent through the production unfold",
            "ok": jitter_ok,
            "metrics": {
                "center_rmse": jitter_rmse,
                "center_max": jitter_max,
                "yaw_rmse": jitter_yaw
            }
        }),
        serde_json::json!({
            "label": "coherent measured noise free-roam views match recorded coherence",
            "ok": coherent_roam_ok
                && coherent_unfold.cycle_center_error_max <= 1.0e-5,
            "metrics": {
                "recorded_mae": recorded_coherent.0,
                "recorded_max_mae": recorded_coherent.1,
                "recorded_edge_iou": recorded_coherent.2,
                "recorded_min_edge_iou": recorded_coherent.3,
                "free_mae": free_coherent.0,
                "free_max_mae": free_coherent.1,
                "free_edge_iou": free_coherent.2,
                "free_min_edge_iou": free_coherent.3,
                "center_rmse": coherent_rmse,
                "center_max": coherent_max,
                "yaw_rmse": coherent_yaw
            }
        }),
        serde_json::json!({
            "label": "exact production field free-roam views equal recorded views",
            "ok": exact_roam_equal
                && recorded_exact.0 <= 1.0e-4
                && free_exact.0 <= 1.0e-4
                && recorded_exact.2 >= 0.999
                && free_exact.2 >= 0.999,
            "metrics": {
                "recorded_mae": recorded_exact.0,
                "recorded_max_mae": recorded_exact.1,
                "recorded_edge_iou": recorded_exact.2,
                "recorded_min_edge_iou": recorded_exact.3,
                "free_mae": free_exact.0,
                "free_max_mae": free_exact.1,
                "free_edge_iou": free_exact.2,
                "free_min_edge_iou": free_exact.3,
                "recorded_cameras": recorded_cameras.len(),
                "free_roam_cameras": free_roam_cameras.len()
            }
        }),
        serde_json::json!({
            "label": "generic room-box fallback fails irregular truth control",
            "ok": generic_control_fails && generic_fails,
            "metrics": {
                "center_rmse": generic_center_rmse,
                "yaw_rmse": generic_yaw_rmse,
                "pset_error": generic_pset_error,
                "recorded_mae": recorded_generic.0,
                "recorded_edge_iou": recorded_generic.2,
                "free_mae": free_generic.0,
                "free_edge_iou": free_generic.2
            }
        }),
        serde_json::json!({
            "label": "observed-only replay fails free-roam coherence control",
            "ok": observed_only_horizon && observed_only_replay_fails,
            "metrics": {
                "recorded_mae": recorded_observed_only.0,
                "recorded_edge_iou": recorded_observed_only.2,
                "free_mae": free_observed_only.0,
                "free_edge_iou": free_observed_only.2,
                "reached_regions": observed_only_unfold.reached_regions,
                "horizon_edges": observed_only_unfold.horizon_edges
            }
        }),
        serde_json::json!({
            "label": "missing incident motors become labelled implicate horizon",
            "ok": dropped_horizon,
            "metrics": {
                "reached_regions": dropped_unfold.reached_regions,
                "total_regions": dropped_unfold.total_regions,
                "horizon_edges": dropped_unfold.horizon_edges
            }
        }),
        serde_json::json!({
            "label": "inconsistent measured motor cycle is measured, not hidden",
            "ok": inconsistent_cycle_ok && inconsistent_rmse > 0.05,
            "metrics": {
                "cycle_edges": inconsistent_unfold.cycle_edges,
                "cycle_center_error_max": inconsistent_unfold.cycle_center_error_max,
                "cycle_yaw_error_max": inconsistent_unfold.cycle_yaw_error_max,
                "center_rmse": inconsistent_rmse
            }
        }),
        serde_json::json!({
            "label": "dense over-connected contact refuses local explicate chart",
            "ok": dense_refused,
            "metrics": {
                "dense_max_degree": dense.max_degree(),
                "bound": MAX_NEIGHBORS
            }
        }),
    ];
    let pass = checks
        .iter()
        .all(|check| check["ok"].as_bool() == Some(true));
    let mut report = serde_json::json!({
        "schema": "rheo-contact-field-coherence-sandbox/1",
        "pass": pass,
        "checks": checks,
        "comparison": {
            "exact_center_rmse": exact_center_rmse,
            "jitter_center_rmse": jitter_rmse,
            "generic_fallback_center_rmse": generic_center_rmse,
            "generic_fallback_yaw_rmse": generic_yaw_rmse,
            "generic_fallback_pset_error": generic_pset_error,
            "exact_pset_error": exact_pset_error,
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
        Err("production contact-field coherence sandbox failed".into())
    }
}
