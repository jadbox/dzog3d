//! Synthetic Wolf3D room and Quake-style rail probe (T3.7).
//!
//! The room is a sparse 8x8x8 brick field: perimeter walls, a dividing wall
//! with a doorway, and a square Wolf3D pillar. A rail is a first-hit ray
//! through the active bricks. Hits report `Inferred` provenance; rays that
//! leave the active support report `Unknown` rather than a fabricated hit.
//!
//! The same room feeds the T3.2 geometry, the T3.3 deferred frame, and the
//! T3.6 topology/assembly certificate, without any engine type.

use rheo_dzog::{
    AssemblyCertificate, Brick3Field, Brick3Key, Brick3State, Origin, Portal, ResponseAssembly,
    ResponseMode, Room, RoomPortalComplex, TopologySignature,
};

use crate::geometry::Aabb;
use crate::shade3d::gradient_normal;

#[derive(Clone, Debug)]
pub struct WolfRoom {
    pub field: Brick3Field,
    pub topology: RoomPortalComplex,
    pub signature: TopologySignature,
    pub spawn: [f32; 3],
    pub doorway: Aabb,
    pub pillar: Aabb,
    pub body: Aabb,
}

impl WolfRoom {
    /// Two rooms, one doorway, one closed breach, and a square pillar.
    pub fn synthetic() -> Result<Self, String> {
        let dims = [32, 32, 40];
        let mut values = vec![0.0f32; dims[0] * dims[1] * dims[2]];
        let mut set = |x: usize, y: usize, z: usize, value: f32| {
            values[(z * dims[1] + y) * dims[0] + x] = value;
        };
        for z in 0..dims[2] {
            for y in 0..dims[1] {
                for x in 0..dims[0] {
                    let shell = x == 0
                        || x + 1 == dims[0]
                        || y == 0
                        || y + 1 == dims[1]
                        || z == 0
                        || z + 1 == dims[2];
                    if shell {
                        set(x, y, z, 1.0);
                    }
                }
            }
        }
        for z in 18..20 {
            for y in 0..dims[1] {
                for x in 0..dims[0] {
                    let doorway = (12..20).contains(&x) && (0..16).contains(&y);
                    if !doorway {
                        set(x, y, z, 1.0);
                    }
                }
            }
        }
        for z in 28..32 {
            for y in 0..10 {
                for x in 24..28 {
                    set(x, y, z, 2.0);
                }
            }
        }
        let mut field = Brick3Field::new(dims, values)?;
        let bricks = field.table.bricks();
        for z in 0..bricks[2] {
            for y in 0..bricks[1] {
                for x in 0..bricks[0] {
                    let z0 = z * 8;
                    let y0 = y * 8;
                    let x0 = x * 8;
                    let occupied = (z0..(z0 + 8).min(dims[2])).any(|cell_z| {
                        (y0..(y0 + 8).min(dims[1])).any(|cell_y| {
                            (x0..(x0 + 8).min(dims[0])).any(|cell_x| {
                                field.values[(cell_z * dims[1] + cell_y) * dims[0] + cell_x] > 0.0
                            })
                        })
                    });
                    if occupied {
                        field.activate(
                            Brick3Key {
                                x: x as i32,
                                y: y as i32,
                                z: z as i32,
                            },
                            1.0,
                        )?;
                    }
                }
            }
        }
        let topology = RoomPortalComplex::new(
            vec![
                Room {
                    id: 0,
                    volume: 32.0 * 32.0 * 18.0,
                    provenance: Origin::Inferred,
                },
                Room {
                    id: 1,
                    volume: 32.0 * 32.0 * 20.0,
                    provenance: Origin::Inferred,
                },
            ],
            vec![
                Portal {
                    id: 10,
                    a: 0,
                    b: 1,
                    aperture: 8.0 * 16.0,
                    traversable: true,
                    provenance: Origin::Inferred,
                },
                Portal {
                    id: 11,
                    a: 0,
                    b: 1,
                    aperture: 4.0,
                    traversable: false,
                    provenance: Origin::Inferred,
                },
            ],
            1.0,
        )?;
        let signature = topology.signature()?;
        Ok(Self {
            field,
            topology,
            signature,
            spawn: [16.0, 6.0, 2.0],
            doorway: Aabb::new([12.0, 0.0, 18.0], [20.0, 16.0, 20.0])?,
            pillar: Aabb::new([24.0, 0.0, 28.0], [28.0, 10.0, 32.0])?,
            body: Aabb::new([14.5, 3.5, 28.5], [17.5, 8.5, 31.5])?,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RailProbe {
    pub origin: [f32; 3],
    pub direction: [f32; 3],
    pub max_distance: f32,
    pub step: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RailHit {
    pub distance: f32,
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub brick: Brick3Key,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RailSample {
    pub hit: Option<RailHit>,
    /// `Inferred` for a field hit, `Unknown` when the ray leaves support.
    pub origin: Origin,
    pub travelled: f32,
}

fn normalize(vector: [f32; 3], label: &str) -> Result<[f32; 3], String> {
    let length = (vector[0] * vector[0] + vector[1] * vector[1] + vector[2] * vector[2]).sqrt();
    if !length.is_finite() || length <= 1.0e-9 {
        return Err(format!("{label} must be finite and non-zero"));
    }
    Ok([vector[0] / length, vector[1] / length, vector[2] / length])
}

/// First-hit rail through the active brick set.
pub fn rail_cast(field: &Brick3Field, probe: &RailProbe) -> Result<RailSample, String> {
    if !probe.origin.iter().all(|value| value.is_finite()) {
        return Err("rail origin must be finite".into());
    }
    if !probe.max_distance.is_finite() || probe.max_distance <= 0.0 {
        return Err("rail distance must be positive and finite".into());
    }
    if !probe.step.is_finite() || probe.step <= 0.0 {
        return Err("rail step must be positive and finite".into());
    }
    let direction = normalize(probe.direction, "rail direction")?;
    let dims = field.table.cell_dims();
    let mut t = probe.step * 0.5;
    let mut entered = false;
    while t <= probe.max_distance {
        let point = [
            probe.origin[0] + direction[0] * t,
            probe.origin[1] + direction[1] * t,
            probe.origin[2] + direction[2] * t,
        ];
        let x = point[0].floor() as i32;
        let y = point[1].floor() as i32;
        let z = point[2].floor() as i32;
        if x < 0
            || y < 0
            || z < 0
            || x as usize >= dims[0]
            || y as usize >= dims[1]
            || z as usize >= dims[2]
        {
            if entered {
                break;
            }
            t += probe.step;
            continue;
        }
        entered = true;
        let brick = Brick3Key {
            x: x / 8,
            y: y / 8,
            z: z / 8,
        };
        let active = field
            .table
            .slot(brick)
            .is_some_and(|slot| slot.state == Brick3State::Active);
        if active && field.values[(z as usize * dims[1] + y as usize) * dims[0] + x as usize] > 0.5
        {
            return Ok(RailSample {
                hit: Some(RailHit {
                    distance: t,
                    position: point,
                    normal: gradient_normal(field, x, y, z, direction),
                    brick,
                }),
                origin: Origin::Inferred,
                travelled: t,
            });
        }
        t += probe.step;
    }
    Ok(RailSample {
        hit: None,
        origin: Origin::Unknown,
        travelled: t.min(probe.max_distance),
    })
}

/// Slab ray/AABB intersection. Returns the entry distance when positive.
pub fn ray_aabb(
    origin: [f32; 3],
    direction: [f32; 3],
    bounds: Aabb,
) -> Result<Option<f32>, String> {
    let direction = normalize(direction, "ray direction")?;
    let mut near = 0.0f32;
    let mut far = f32::INFINITY;
    for axis in 0..3 {
        if direction[axis].abs() <= 1.0e-9 {
            if origin[axis] < bounds.min[axis] || origin[axis] > bounds.max[axis] {
                return Ok(None);
            }
        } else {
            let inverse = 1.0 / direction[axis];
            let mut t0 = (bounds.min[axis] - origin[axis]) * inverse;
            let mut t1 = (bounds.max[axis] - origin[axis]) * inverse;
            if t0 > t1 {
                std::mem::swap(&mut t0, &mut t1);
            }
            near = near.max(t0);
            far = far.min(t1);
            if near > far {
                return Ok(None);
            }
        }
    }
    if far < 0.0 {
        return Ok(None);
    }
    Ok(Some(near))
}

/// Modal response certificate for the room's open topology.
pub fn room_certificate(
    room: &WolfRoom,
) -> Result<(ResponseAssembly, AssemblyCertificate), String> {
    let modes = [
        ResponseMode {
            room: 0,
            frequency: 80.0,
            damping: 3.0,
            amplitude: 1.0,
        },
        ResponseMode {
            room: 1,
            frequency: 120.0,
            damping: 4.0,
            amplitude: 0.7,
        },
    ];
    let assembly = ResponseAssembly::assemble(&room.signature, &modes, 1000.0, 0.05)?;
    let certificate = AssemblyCertificate::new(&assembly);
    certificate.verify_topology(&room.signature)?;
    certificate.verify_assembly(&assembly)?;
    certificate.verify_load(certificate.load_hash)?;
    Ok((assembly, certificate))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deferred::{DeferredGpu, DeferredParams, Light, deferred_shade_cpu};
    use crate::shade3d::{ShadeCamera, ShadeParams, gbuffer_cpu};

    fn view() -> ShadeParams {
        ShadeParams {
            width: 160,
            height: 90,
            camera: ShadeCamera {
                origin: [16.0, 6.0, 2.0],
                forward: [0.0, 0.0, 1.0],
                right: [1.0, 0.0, 0.0],
                up: [0.0, 1.0, 0.0],
                tan_half_fov: 0.8,
            },
            max_steps: 128,
            step: 0.5,
            density_scale: 1.0,
            light: [-0.4, 0.8, -0.2],
            background: [8, 12, 20, 255],
        }
    }

    fn lights() -> [Light; 1] {
        [Light::Directional {
            direction: [0.3, 0.5, 1.0],
            color: [1.0, 0.95, 0.85],
            intensity: 1.2,
        }]
    }

    fn base(width: usize, height: usize) -> Vec<[u8; 4]> {
        (0..width * height)
            .map(|index| {
                let x = (index % width) as u8;
                let y = (index / width) as u8;
                [16 + x / 8, 24 + y / 4, 40, 255]
            })
            .collect()
    }

    #[test]
    fn synthetic_room_is_sparse_with_two_rooms() {
        let room = WolfRoom::synthetic().unwrap();
        let total = room.field.table.slot_count();
        let active = room.field.table.active_count();
        assert!(active > 0 && active < total, "active {active} of {total}");
        assert_eq!(
            room.field
                .table
                .slot(Brick3Key { x: 1, y: 1, z: 1 })
                .unwrap()
                .state,
            Brick3State::Sleeping
        );
        assert_eq!(room.topology.betti().unwrap(), vec![1, 0]);
        assert_eq!(room.signature.betti, vec![1, 0]);
    }

    #[test]
    fn rail_crosses_the_doorway_and_matches_the_frame() {
        let room = WolfRoom::synthetic().unwrap();
        let probe = RailProbe {
            origin: room.spawn,
            direction: [0.0, 0.0, 1.0],
            max_distance: 64.0,
            step: 0.25,
        };
        let sample = rail_cast(&room.field, &probe).unwrap();
        let hit = sample.hit.expect("rail must reach the back room");
        assert_eq!(sample.origin, Origin::Inferred);
        assert!(hit.position[2] > 20.0, "rail stopped at the divider");
        assert!(hit.position[2] > 35.0, "rail should reach the far wall");
        assert!(hit.normal[2] < -0.5);

        let gbuffer = gbuffer_cpu(&room.field, &view()).unwrap();
        let center = 45 * 160 + 80;
        assert!(gbuffer.field_bit[center]);
        assert!((gbuffer.depth[center] - hit.distance).abs() < 0.75);
    }

    #[test]
    fn rail_on_wall_matches_analytic_aabb() {
        let room = WolfRoom::synthetic().unwrap();
        let probe = RailProbe {
            origin: [4.0, 6.0, 2.0],
            direction: [0.0, 0.0, 1.0],
            max_distance: 64.0,
            step: 0.25,
        };
        let sample = rail_cast(&room.field, &probe).unwrap();
        let hit = sample.hit.expect("rail must hit the divider");
        assert!(hit.position[2] >= 18.0 && hit.position[2] < 18.5);
        let analytic = ray_aabb(
            probe.origin,
            probe.direction,
            Aabb::new([0.0, 0.0, 18.0], [32.0, 16.0, 20.0]).unwrap(),
        )
        .unwrap()
        .unwrap();
        assert!(
            (hit.distance - analytic).abs() < 0.5,
            "{} vs {analytic}",
            hit.distance
        );
        assert!(hit.normal[2] < -0.5);
    }

    #[test]
    fn body_wins_before_the_world_wall() {
        let room = WolfRoom::synthetic().unwrap();
        let probe = RailProbe {
            origin: room.spawn,
            direction: [0.0, 0.0, 1.0],
            max_distance: 64.0,
            step: 0.25,
        };
        let world = rail_cast(&room.field, &probe).unwrap().hit.unwrap();
        let body = ray_aabb(probe.origin, probe.direction, room.body)
            .unwrap()
            .expect("body must be hit");
        assert!(
            body < world.distance,
            "body {body} vs world {}",
            world.distance
        );
        assert!((body - 26.5).abs() < 1.0e-4);
    }

    #[test]
    fn outside_support_is_unknown() {
        let room = WolfRoom::synthetic().unwrap();
        let outside = RailProbe {
            origin: [16.0, 6.0, -4.0],
            direction: [0.0, 0.0, -1.0],
            max_distance: 64.0,
            step: 0.25,
        };
        let sample = rail_cast(&room.field, &outside).unwrap();
        assert!(sample.hit.is_none());
        assert_eq!(sample.origin, Origin::Unknown);

        let beyond = RailProbe {
            origin: room.spawn,
            direction: [0.0, 0.0, 1.0],
            max_distance: 8.0,
            step: 0.25,
        };
        let sample = rail_cast(&room.field, &beyond).unwrap();
        assert!(sample.hit.is_none());
        assert_eq!(sample.origin, Origin::Unknown);
    }

    #[test]
    fn sleeping_support_is_unknown_not_invented() {
        let mut room = WolfRoom::synthetic().unwrap();
        for z in 4..5 {
            for y in 0..2 {
                for x in 0..4 {
                    room.field.sleep(Brick3Key { x, y, z }).unwrap();
                }
            }
        }
        let probe = RailProbe {
            origin: room.spawn,
            direction: [0.0, 0.0, 1.0],
            max_distance: 64.0,
            step: 0.25,
        };
        let sample = rail_cast(&room.field, &probe).unwrap();
        assert_eq!(sample.origin, Origin::Unknown);
        assert!(sample.hit.is_none());
    }

    #[test]
    fn frame_and_certificate_exercise_t3_3_and_t3_6() {
        let room = WolfRoom::synthetic().unwrap();
        let gbuffer = gbuffer_cpu(&room.field, &view()).unwrap();
        let base = base(160, 90);
        let frame =
            deferred_shade_cpu(&gbuffer, &lights(), &base, &DeferredParams::default()).unwrap();
        let center = 45 * 160 + 80;
        assert!(frame.field_bit[center]);
        assert!(frame.rgba.iter().zip(&base).any(|(a, b)| a != b));

        let (assembly, certificate) = room_certificate(&room).unwrap();
        certificate.verify_topology(&room.signature).unwrap();
        certificate.verify_assembly(&assembly).unwrap();

        let mut breached = room.topology.clone();
        breached.portals[1].traversable = true;
        let breached_signature = breached.signature().unwrap();
        assert_ne!(breached_signature.hash, room.signature.hash);
        assert!(assembly.patch(&breached_signature, &[]).is_err());
        assert!(certificate.verify_topology(&breached_signature).is_err());
    }

    #[test]
    fn gpu_matches_cpu_on_the_wolf_room() {
        let _gpu = crate::test_lock::gpu();
        let room = WolfRoom::synthetic().unwrap();
        let view = view();
        let base = base(160, 90);
        let lights = lights();
        let params = DeferredParams::default();
        let gbuffer = gbuffer_cpu(&room.field, &view).unwrap();
        let cpu = deferred_shade_cpu(&gbuffer, &lights, &base, &params).unwrap();
        let mut gpu = match DeferredGpu::new(160, 90, &room.field) {
            Ok(gpu) => gpu,
            Err(error) => {
                eprintln!("GPU Wolf room probe skipped: {error}");
                return;
            }
        };
        let gpu = gpu.shade(&view, &lights, &base, &params).unwrap();
        let bits = cpu
            .field_bit
            .iter()
            .zip(&gpu.field_bit)
            .filter(|(a, b)| a != b)
            .count();
        assert!(bits <= 4, "{bits} provenance bits disagree");
        let mut delta = 0u8;
        for index in 0..base.len() {
            if cpu.field_bit[index] != gpu.field_bit[index] {
                continue;
            }
            for channel in 0..4 {
                delta = delta.max(cpu.rgba[index][channel].abs_diff(gpu.rgba[index][channel]));
            }
        }
        assert!(delta <= 1, "Wolf room parity delta {delta}");
    }

    #[test]
    fn invalid_probes_and_rays_are_refused() {
        let room = WolfRoom::synthetic().unwrap();
        assert!(
            rail_cast(
                &room.field,
                &RailProbe {
                    origin: [f32::NAN, 0.0, 0.0],
                    direction: [0.0, 0.0, 1.0],
                    max_distance: 64.0,
                    step: 0.25,
                }
            )
            .is_err()
        );
        assert!(
            rail_cast(
                &room.field,
                &RailProbe {
                    origin: [0.0; 3],
                    direction: [0.0; 3],
                    max_distance: 64.0,
                    step: 0.25,
                }
            )
            .is_err()
        );
        assert!(
            rail_cast(
                &room.field,
                &RailProbe {
                    origin: [0.0; 3],
                    direction: [0.0, 0.0, 1.0],
                    max_distance: 0.0,
                    step: 0.25,
                }
            )
            .is_err()
        );
        assert!(ray_aabb([0.0; 3], [0.0; 3], room.body).is_err());
    }
}
