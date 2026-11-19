//! Archery-range scene built from engine primitives.

use rheo_dzog::FieldFrame;
use rheo_dzog::UniaxialState;
use rheo_dzog::gi::flicker;
use rheo_dzog::material::{MaterialDamage, MaterialSection};
use rheo_dzog::optics::{OpticalField, WAVE_AXIS};
use rheo_dzog::projectile::{CoherentMode, ContactTarget, ProjectileSection};
use rheo_dzog::projection::{FieldProjections, FieldSupport, Projection, SimClock};
use rheo_dzog::shell::Shell;
use rheo_dzog::volumetric::ParticipatingMedium;
use rheo_dzog_render::field_scene::{FieldView, ViewSet};
use rheo_dzog_render::level::{FieldComplex, SyntheticMaterial};
use rheo_dzog_render::room::{
    Capsule, FieldChart, LocalScatter, MAX_CAPSULES, Panel, PanelKind,
    PhysicalMaterial, Portal, RoomCamera, RoomLight, RoomOptions, RoomScene,
    Sky, Sphere, SurfaceDetail, Terrain, TerrainLayer,
};

pub const ROOM_MIN: [f32; 3] = [-8.0, 0.0, -2.0];
pub const ROOM_MAX: [f32; 3] = [8.0, 5.0, 24.0];
pub const SIDE_MIN: [f32; 3] = [-8.0, 0.0, 20.0];
pub const SIDE_MAX: [f32; 3] = [8.0, 5.0, 24.0];
pub const PORTAL_MIN: [f32; 3] = [4.8, 0.0, 20.0];
pub const PORTAL_MAX: [f32; 3] = [7.2, 2.8, 20.0];
pub const OUTDOOR_PORTAL_MIN: [f32; 3] = [5.0, 0.0, 24.0];
pub const OUTDOOR_PORTAL_MAX: [f32; 3] = [7.0, 2.6, 24.0];
pub const SIDE_DOOR_MIN: [f32; 3] = [8.0, 0.0, 14.0];
pub const SIDE_DOOR_MAX: [f32; 3] = [8.0, 2.6, 17.0];
pub const TERRACE_MIN: [f32; 3] = [-2000.0, -4.0, 0.0];
pub const TERRACE_MAX: [f32; 3] = [2000.0, 30.0, 4096.0];
pub const CLOTH_MIN: [f32; 3] = [1.0, 1.2, 19.2];
pub const CLOTH_MAX: [f32; 3] = [4.5, 4.2, 19.2];
/// The cloth's quadrature: one sample grid over the same 3D section.
pub const CLOTH_GRID: [usize; 2] = [48, 42];
pub const WOOD_MIN: [f32; 3] = [-4.5, 1.0, 19.5];
pub const WOOD_MAX: [f32; 3] = [-0.5, 3.8, 19.5];
pub const WOOD_CENTER: [f32; 3] = [-2.5, 2.4, 19.5];
pub const ARROW_SPEED: f32 = 26.0;
/// The heavy alt-fire section: more coherent mass, lower speed.
pub const CANNON_SPEED: f32 = 17.0;
pub const GI_DIMS: [usize; 3] = [24, 10, 30];
pub const OPTICS_MIN: [f32; 3] = [0.0, 1.4, 16.4];
pub const OPTICS_MAX: [f32; 3] = [2.0, 3.2, 18.4];
pub const OPTICS_DIMS: [usize; 3] = [24, 24, 24];
pub const SCATTER_DIMS: [usize; 3] = [48, 24, 48];
pub const LOCAL_SCATTER_DIMS: [usize; 3] = [64, 64, 64];
pub const SCATTER_DENSITY: f32 = 0.035;
pub const SPHERE_CENTER: [f32; 3] = [1.0, 2.3, 17.4];
pub const SPHERE_RADIUS: f32 = 0.7;

#[derive(Clone, Copy, Debug)]
pub struct Flying {
    pub previous: [f32; 3],
    pub position: [f32; 3],
    pub direction: [f32; 3],
    /// The projectile's speed is the coherent section's momentum speed after
    /// every contact; it is not a second kinematic constant.
    pub speed: f32,
    /// Set on the first frame the shaft meets the cloth.
    pub contacted: bool,
    /// True when the heavy section is in flight.
    pub heavy: bool,
}

#[derive(Clone, Debug)]
pub struct Lamp {
    pub post: [f32; 2],
    pub light: RoomLight,
    pub base_intensity: f32,
    pub seed: f32,
}

#[derive(Clone, Debug)]
pub struct Pyramid {
    pub center: [f32; 3],
    pub base_radius: f32,
    pub height: f32,
    pub phase: f32,
}

impl Pyramid {
    pub fn edges_at(&self, phase: f32) -> Vec<Capsule> {
        let [cx, cy, cz] = self.center;
        let mut base = [[0.0f32; 3]; 4];
        for (index, corner) in base.iter_mut().enumerate() {
            let angle = phase + index as f32 * std::f32::consts::FRAC_PI_2;
            *corner = [
                cx + self.base_radius * angle.cos(),
                cy,
                cz + self.base_radius * angle.sin(),
            ];
        }
        let apex = [cx, cy + self.height, cz];
        let color = [0.20, 0.21, 0.23];
        let mut edges = Vec::with_capacity(8);
        for index in 0..4 {
            edges.push(Capsule {
                a: base[index],
                b: base[(index + 1) % 4],
                radius: 0.03,
                color,
                emission: 0.0,
            });
            edges.push(Capsule {
                a: base[index],
                b: apex,
                radius: 0.03,
                color,
                emission: 0.0,
            });
        }
        edges
    }

    pub fn edges(&self) -> Vec<Capsule> {
        self.edges_at(self.phase)
    }
}

pub struct Scene {
    pub camera: RoomCamera,
    pub sky: Sky,
    pub terrain: Terrain,
    pub complex: Option<FieldComplex>,
    pub views: Option<ViewSet>,
    pub outdoor_open: bool,
    stale_door: bool,
    /// One material process: bulk, shell, and projectile share this set's
    /// support, clock, and provenance. The cloth is the shell projection.
    pub projections: FieldProjections,
    /// The observed BVH slots this section's intact and debris materials
    /// occupy.
    cloth_material: usize,
    debris_material: usize,
    pub optics: OpticalField,
    pub scatter: ParticipatingMedium,
    pub local_scatter: LocalScatter,
    pub field_charts: Vec<FieldChart>,
    pub spheres: Vec<Sphere>,
    pub lamps: Vec<Lamp>,
    pub candles: Vec<Lamp>,
    pub spot: RoomLight,
    pub spot_base_intensity: f32,
    pub posts: Vec<Capsule>,
    pub pyramid: Pyramid,
    pub pyramid_edges: Vec<Capsule>,
    pub arrows: Vec<Capsule>,
    pub flying: Option<Flying>,
    pub wood_hits: u32,
    pub cannon_hits: u32,
    matter: MatterPanel,
    pub wood_material: usize,
    pub cloth_hits: u32,
    pub stuck_arrows: u32,
    pub time: f32,
}

/// One clamped membrane record. Bulk, shell, and contact read the same fields;
/// the numbers below are the section's material, not a cloth type.
fn cloth_material() -> MaterialSection {
    MaterialSection {
        albedo: [0.78, 0.80, 0.72],
        // Areal density ~0.55 kg/m²: a light fabric that answers an arrow
        // instead of behaving like a plate. Damping is the material's, read by
        // the shell; it is air/fiber loss, not a solver constant.
        density: 25.0,
        stiffness: 0.5e9,
        damping: 0.9,
        damage: MaterialDamage {
            shear: 0.2e9,
            yield_strain: 0.02,
            hardening: 1.0e7,
            fracture_energy: 2.0e5,
            ..Default::default()
        },
        ..Default::default()
    }
}

/// The projectile projection: a relaxed 2D saturable soliton whose mass is the
/// field's own `rho * norm * thickness`. The same section answers every shot.
fn arrow_section() -> Result<ProjectileSection, String> {
    let material = MaterialSection {
        albedo: [0.16, 0.1, 0.06],
        density: 700.0,
        // The arrow's own boundary record. The pair projection with the
        // target's record yields the contact restitution; no argument.
        restitution: 0.2,
        ..Default::default()
    };
    let mode = CoherentMode::relaxed(
        [32, 32, 1],
        [0.5, 0.5, 0.5],
        0.02,
        1.0,
        1.0,
        [8.0, 8.0, 0.0],
        2.0,
        0.5,
        20.0,
        1200,
    )?;
    let target = ContactTarget {
        mass: 1.0,
        // The section owns no second target; the cloth contact calls
        // `contact_with` with the patch mass.
        position: [1.0e9, 0.0, 0.0],
        velocity: [0.0; 3],
        material: MaterialSection::default(),
    };
    Ok(ProjectileSection::new(
        material,
        mode,
        [0.0; 3],
        ARROW_SPEED,
        0.004,
        target,
    ))
}

/// The alt-fire section. Same `ProjectileSection`, contact, material, and
/// support as the arrow; a larger coherent mode and slab make the momentum.
fn cannon_section() -> Result<ProjectileSection, String> {
    let material = MaterialSection {
        albedo: [0.12, 0.11, 0.10],
        density: 2400.0,
        restitution: 0.05,
        ..Default::default()
    };
    let mode = CoherentMode::relaxed(
        [24, 24, 1],
        [0.5, 0.5, 0.5],
        0.02,
        1.0,
        1.0,
        [12.0, 12.0, 0.0],
        2.0,
        0.5,
        30.0,
        1200,
    )?;
    let target = ContactTarget {
        mass: 1.0,
        position: [1.0e9, 0.0, 0.0],
        velocity: [0.0; 3],
        material: MaterialSection::default(),
    };
    Ok(ProjectileSection::new(
        material,
        mode,
        [0.0; 3],
        CANNON_SPEED,
        0.02,
        target,
    ))
}

impl Scene {
    pub fn new() -> Result<Self, String> {
        Self::build(false)
    }

    /// The same room, material, support, and clock with the cloth clamped on
    /// its columns: the 2D `d_z = 0` banner section.
    pub fn new_banner() -> Result<Self, String> {
        Self::build(true)
    }

    fn build(banner: bool) -> Result<Self, String> {
        let specs = [
            ([-6.8, 18.6], [1.0, 0.55, 0.22], 10.0),
            ([6.8, 18.6], [1.0, 0.55, 0.22], 15.0),
            ([-6.8, 12.0], [1.0, 0.70, 0.35], 14.0),
            ([6.8, 12.0], [1.0, 0.70, 0.35], 14.0),
            ([-6.8, 5.0], [0.45, 0.70, 1.0], 13.0),
            ([6.8, 5.0], [0.45, 0.70, 1.0], 13.0),
            ([5.6, 14.0], [1.0, 0.66, 0.30], 24.0),
        ];
        let lamps: Vec<Lamp> = specs
            .iter()
            .enumerate()
            .map(|(index, (post, color, intensity))| Lamp {
                post: *post,
                light: RoomLight {
                    position: [post[0], 2.88, post[1]],
                    color: *color,
                    intensity: *intensity,
                    radius: 0.40,
                    direction: [0.0; 3],
                    outer_cos: -1.0,
                    inner_cos: -1.0,
                    shadows: true,
                    caustics: true,
                    room: 0,
                },
                base_intensity: *intensity,
                seed: index as f32 * 2.37 + 0.5,
            })
            .collect();
        let candle_specs = [
            ([-7.0, 21.2], [1.0, 0.55, 0.20], 12.0),
            ([7.0, 21.2], [1.0, 0.52, 0.18], 12.8),
            ([-7.0, 23.2], [1.0, 0.60, 0.24], 14.0),
            ([7.0, 23.2], [1.0, 0.58, 0.22], 14.4),
            ([-3.5, 22.0], [1.0, 0.62, 0.25], 16.0),
            ([3.5, 22.0], [1.0, 0.60, 0.22], 16.8),
            ([-3.5, 23.2], [1.0, 0.55, 0.20], 12.0),
            ([3.5, 23.2], [1.0, 0.58, 0.24], 12.8),
        ];
        let candles: Vec<Lamp> = candle_specs
            .iter()
            .enumerate()
            .map(|(index, (post, color, intensity))| Lamp {
                post: *post,
                light: RoomLight {
                    position: [post[0], 0.44, post[1]],
                    color: *color,
                    intensity: *intensity,
                    radius: 0.10,
                    direction: [0.0; 3],
                    outer_cos: -1.0,
                    inner_cos: -1.0,
                    shadows: true,
                    caustics: false,
                    room: 1,
                },
                base_intensity: *intensity,
                seed: 20.0 + index as f32 * 3.11,
            })
            .collect();
        let mut posts: Vec<Capsule> = Vec::with_capacity(lamps.len() * 3 + candles.len() * 2 + 4);
        for lamp in &lamps {
            let [x, z] = lamp.post;
            posts.push(Capsule {
                a: [x, 0.0, z],
                b: [x, 0.12, z],
                radius: 0.24,
                color: [0.08, 0.075, 0.07],
                emission: 0.0,
            });
            posts.push(Capsule {
                a: [x, 0.12, z],
                b: [x, 2.58, z],
                radius: 0.055,
                color: [0.10, 0.095, 0.09],
                emission: 0.0,
            });
            posts.push(Capsule {
                a: [x, 2.58, z],
                b: [x, 2.72, z],
                radius: 0.10,
                color: [0.22, 0.18, 0.12],
                emission: 0.0,
            });
        }
        for candle in &candles {
            let [x, z] = candle.post;
            posts.push(Capsule {
                a: [x, 0.0, z],
                b: [x, 0.10, z],
                radius: 0.12,
                color: [0.12, 0.10, 0.08],
                emission: 0.0,
            });
            posts.push(Capsule {
                a: [x, 0.10, z],
                b: [x, 0.34, z],
                radius: 0.035,
                color: [0.22, 0.18, 0.12],
                emission: 0.0,
            });
        }
        posts.push(Capsule {
            a: [SPHERE_CENTER[0], 0.0, SPHERE_CENTER[2]],
            b: [SPHERE_CENTER[0], 1.6, SPHERE_CENTER[2]],
            radius: 0.09,
            color: [0.16, 0.14, 0.12],
            emission: 0.0,
        });
        posts.push(Capsule {
            a: [-2.6, 0.0, 14.0],
            b: [-2.6, 0.12, 14.0],
            radius: 0.24,
            color: [0.10, 0.10, 0.11],
            emission: 0.0,
        });
        posts.push(Capsule {
            a: [-2.6, 0.12, 14.0],
            b: [-2.6, 1.30, 14.0],
            radius: 0.06,
            color: [0.18, 0.19, 0.21],
            emission: 0.0,
        });
        posts.push(Capsule {
            a: [0.0, 0.0, 12.8],
            b: [0.0, 0.12, 12.8],
            radius: 0.20,
            color: [0.10, 0.10, 0.11],
            emission: 0.0,
        });
        posts.push(Capsule {
            a: [0.0, 0.12, 12.8],
            b: [0.0, 1.50, 12.8],
            radius: 0.055,
            color: [0.18, 0.19, 0.21],
            emission: 0.0,
        });
        let pyramid = Pyramid {
            center: [2.2, 1.25, 15.8],
            base_radius: 0.36,
            height: 0.65,
            phase: 0.0,
        };
        let pyramid_edges = pyramid.edges();
        posts.push(Capsule {
            a: [2.2, 0.0, 15.8],
            b: [2.2, 0.12, 15.8],
            radius: 0.16,
            color: [0.10, 0.10, 0.11],
            emission: 0.0,
        });
        posts.push(Capsule {
            a: [2.2, 0.12, 15.8],
            b: [2.2, 1.25, 15.8],
            radius: 0.045,
            color: [0.18, 0.19, 0.21],
            emission: 0.0,
        });
        posts.push(Capsule {
            a: [0.0, 4.77, 11.5],
            b: [0.0, 4.97, 11.5],
            radius: 0.12,
            color: [0.08, 0.08, 0.09],
            emission: 0.0,
        });
        let spot_target = [2.2, 1.5, 15.8];
        let spot_offset: [f32; 3] = [
            spot_target[0] - 0.0,
            spot_target[1] - 4.65,
            spot_target[2] - 11.5,
        ];
        let spot_length: f32 = (spot_offset[0] * spot_offset[0]
            + spot_offset[1] * spot_offset[1]
            + spot_offset[2] * spot_offset[2])
            .sqrt();
        let spot = RoomLight {
            position: [0.0, 4.65, 11.5],
            color: [1.0, 0.85, 0.65],
            intensity: 200.0,
            radius: 0.20,
            direction: [
                spot_offset[0] / spot_length,
                spot_offset[1] / spot_length,
                spot_offset[2] / spot_length,
            ],
            outer_cos: 14.0f32.to_radians().cos(),
            inner_cos: 7.0f32.to_radians().cos(),
            shadows: true,
            caustics: true,
            room: 0,
        };
        let spot_base_intensity = spot.intensity;
        let mut field_charts = Vec::with_capacity(lamps.len() + candles.len() + 2);
        for (index, bulb) in lamps
            .iter()
            .chain(&candles)
            .map(|lamp| lamp.light.position)
            .chain(std::iter::once(spot.position))
            .enumerate()
        {
            let extent = 0.65;
            let mut min = [0.0; 3];
            let mut max = [0.0; 3];
            for axis in 0..3 {
                min[axis] = (bulb[axis] - extent).max(ROOM_MIN[axis]);
                max[axis] = (bulb[axis] + extent).min(ROOM_MAX[axis]);
            }
            field_charts.push(FieldChart {
                min,
                max,
                sources: 1u32 << index,
                priority: 1.0,
                medium_density: if index < lamps.len() + candles.len() {
                    0.18
                } else {
                    0.0
                },
                medium_radius: extent,
                medium_albedo: [1.0; 3],
                gi_material: rheo_dzog_render::room::ChartMaterial::Record(rheo_dzog_render::level::SyntheticMaterial { base: [0.6; 3], ..Default::default() }),
            });
        }
        // A low-priority duplicate exercises the bounded atlas: the active set
        // keeps the 16 source charts and evicts this one to the global field.
        let mut auxiliary = field_charts[0];
        auxiliary.priority = 0.25;
        field_charts.push(auxiliary);

        let mut spheres = vec![
            Sphere {
                center: SPHERE_CENTER,
                radius: SPHERE_RADIUS,
                material: PhysicalMaterial {
                    albedo: [0.35, 0.55, 0.45],
                    emission: 0.0,
                    transmission: 1.0,
                    ior: 1.42,
                    metallic: 0.0,
                    roughness: 0.0,
                    absorption: [1.6, 0.28, 0.50],
                    density: 1.0,
                    ..Default::default()
                },
                surface: Some(SurfaceDetail {
                    axis: WAVE_AXIS,
                    amplitude: 0.03,
                    frequency: 6.0,
                    phase: 0.0,
                }),
            },
            Sphere {
                center: [-2.6, 1.85, 14.0],
                radius: 0.55,
                material: PhysicalMaterial {
                    albedo: [0.56, 0.58, 0.62],
                    emission: 0.0,
                    transmission: 0.0,
                    ior: 2.5,
                    metallic: 1.0,
                    roughness: 0.04,
                    absorption: [0.0; 3],
                    density: 0.0,
                    ..Default::default()
                },
                surface: None,
            },
        ];
        for lamp in &lamps {
            spheres.push(Sphere {
                center: lamp.light.position,
                radius: 0.16,
                material: PhysicalMaterial {
                    albedo: lamp.light.color,
                    emission: 0.8,
                    transmission: 0.0,
                    ior: 1.0,
                    metallic: 0.0,
                    roughness: 0.0,
                    absorption: [0.0; 3],
                    density: 0.0,
                    ..Default::default()
                },
                surface: None,
            });
        }
        for candle in &candles {
            spheres.push(Sphere {
                center: candle.light.position,
                radius: 0.07,
                material: PhysicalMaterial {
                    albedo: candle.light.color,
                    emission: 0.85,
                    transmission: 0.0,
                    ior: 1.0,
                    metallic: 0.0,
                    roughness: 0.0,
                    absorption: [0.0; 3],
                    density: 0.0,
                    ..Default::default()
                },
                surface: None,
            });
        }
        spheres.push(Sphere {
            center: [0.0, 4.65, 11.5],
            radius: 0.12,
            material: PhysicalMaterial {
                albedo: spot.color,
                emission: 1.0,
                transmission: 0.0,
                ior: 1.0,
                metallic: 0.0,
                roughness: 0.0,
                absorption: [0.0; 3],
                density: 0.0,
                ..Default::default()
            },
            surface: None,
        });
        let mut optics = OpticalField::new(OPTICS_MIN, OPTICS_MAX, OPTICS_DIMS)?;
        for sphere in &spheres {
            sphere.stamp_medium(&mut optics)?;
        }
        // One material process: the cloth is the shell projection of the same
        // clamped material record. Its support, clock, and provenance are the
        // frame's; it is not a heightfield with a private solver.
        let mut cloth = Shell::hanging_rect(
            cloth_material(),
            CLOTH_GRID,
            [CLOTH_MAX[0] - CLOTH_MIN[0], CLOTH_MAX[1] - CLOTH_MIN[1]],
        );
        if banner {
            // A banner hangs from its columns, not its top edge. Same section,
            // same material, same shell; only the boundary changes.
            cloth.clamped.fill(false);
            cloth.clamp_columns();
        }
        // One support for the scene, at physics resolution: the room boundary
        // and the wood panel are blocked cells; the projectile reads the same
        // cells as the bulk/shell projections.
        let physics_dims = [
            ((ROOM_MAX[0] - ROOM_MIN[0]) / 0.2) as usize,
            ((ROOM_MAX[1] - ROOM_MIN[1]) / 0.2) as usize,
            ((ROOM_MAX[2] - ROOM_MIN[2]) / 0.2) as usize,
        ];
        let sectors = [
            (ROOM_MIN, [ROOM_MAX[0], ROOM_MAX[1], SIDE_MIN[2]]),
            (SIDE_MIN, SIDE_MAX),
        ];
        let (cells, _) = rheo_dzog_render::room::build_gi_support(
            rheo_dzog_render::room::SupportSpec {
                room_min: ROOM_MIN,
                room_max: ROOM_MAX,
                sectors: &sectors,
                portals: &[],
                side_room: Some((SIDE_MIN, SIDE_MAX)),
                legacy_portal: None,
                dims: physics_dims,
                enabled: true,
                aperture: true,
            },
        );
        let mut support = FieldSupport::new(physics_dims, ROOM_MIN, 0.2)?;
        support.cells = cells;
        // The wood target is a solid section of the one support.
        for z in 0..physics_dims[2] {
            for y in 0..physics_dims[1] {
                for x in 0..physics_dims[0] {
                    let center = [
                        ROOM_MIN[0] + (x as f32 + 0.5) * 0.2,
                        ROOM_MIN[1] + (y as f32 + 0.5) * 0.2,
                        ROOM_MIN[2] + (z as f32 + 0.5) * 0.2,
                    ];
                    if center[0] >= WOOD_MIN[0]
                        && center[0] <= WOOD_MAX[0]
                        && center[1] >= WOOD_MIN[1]
                        && center[1] <= WOOD_MAX[1]
                        && (center[2] - WOOD_MIN[2]).abs() <= 0.1
                    {
                        support.set_blocked([x, y, z], true);
                    }
                }
            }
        }
        let clock = SimClock::new(FieldFrame::identity(3)?, 1.0 / 120.0)?;
        let mut projections = FieldProjections::new(support, clock, [0.0, -9.81, 0.0]);
        projections.add_shell(cloth);
        // The arrow is the coherent projectile projection: one relaxed mode,
        // reused per shot, its velocity set by the contact outcome.
        projections.add_projectile(arrow_section()?);
        projections.add_projectile(cannon_section()?);
        // Settle the hanging section before the first frame so the cloth starts
        // in its rest configuration, as the observed scene shows it.
        for _ in 0..240 {
            projections.step()?;
        }
        let scatter = ParticipatingMedium {
            density: SCATTER_DENSITY,
            albedo: [1.0; 3],
        };
        let local_scatter = LocalScatter {
            min: [1.7, 1.0, 15.3],
            max: [2.7, 2.0, 16.3],
        };

        Ok(Self {
            camera: RoomCamera {
                position: [0.0, 1.7, 2.0],
                yaw: 0.0,
                pitch: 0.0,
                fov_deg: 70.0,
            },
            sky: outdoor_sky(),
            terrain: outdoor_terrain(),
            complex: None,
            views: None,
            outdoor_open: true,
            stale_door: false,
            projections,
            cloth_material: usize::MAX,
            debris_material: usize::MAX,
            optics,
            scatter,
            local_scatter,
            field_charts,
            spheres,
            lamps,
            candles,
            spot,
            spot_base_intensity,
            posts,
            pyramid,
            pyramid_edges,
            arrows: Vec::new(),
            flying: None,
            wood_hits: 0,
            cannon_hits: 0,
            matter: MatterPanel::new(wood_section(), WOOD_MIN, WOOD_MAX, [24, 20]),
            wood_material: usize::MAX,
            cloth_hits: 0,
            stuck_arrows: 0,
            time: 0.0,
        })
    }

    pub fn shoot(&mut self) {
        self.fire(false);
    }

    /// Alt-fire: the heavier coherent section, same contact law.
    pub fn shoot_heavy(&mut self) {
        self.fire(true);
    }

    fn fire(&mut self, heavy: bool) {
        if self.flying.is_some() {
            return;
        }
        let forward = self.camera.forward();
        let origin = [
            self.camera.position[0] + forward[0] * 0.5,
            self.camera.position[1] + forward[1] * 0.5,
            self.camera.position[2] + forward[2] * 0.5,
        ];
        let speed = if heavy { CANNON_SPEED } else { ARROW_SPEED };
        self.projectile_at_mut(heavy).set_speed(speed);
        self.flying = Some(Flying {
            previous: origin,
            position: origin,
            direction: forward,
            speed,
            contacted: false,
            heavy,
        });
    }

    /// The wood's accumulated dent depth, in world units.
    pub fn dent(&self) -> f32 {
        self.matter.dent
    }

    /// The wood's section pieces: intact components plus detached debris.
    pub fn wood_pieces(&self) -> usize {
        self.matter.pieces(self.wood_material).len()
    }

    /// The failed wood cells: the fracture's debris area.
    pub fn wood_debris(&self) -> usize {
        self.matter.failed_anchors().len()
    }

    /// The heavy section's presentation radius, for the report.
    pub fn cannon_radius(&self) -> f32 {
        self.projectile_at(true).rigid_radius().clamp(0.05, 0.16)
    }

    /// Bounds of the released wood debris, if any.
    pub fn debris_bounds(&self) -> Option<([f32; 3], [f32; 3])> {
        if self.wood_material == usize::MAX {
            return None;
        }
        self.matter
            .pieces(self.wood_material)
            .into_iter()
            .filter(|piece| piece.bounds_min[2] < WOOD_MIN[2] - 0.1)
            .fold(None, |acc, piece| {
                Some(match acc {
                    None => (piece.bounds_min, piece.bounds_max),
                    Some((mut min, mut max)) => {
                        for axis in 0..3 {
                            min[axis] = min[axis].min(piece.bounds_min[axis]);
                            max[axis] = max[axis].max(piece.bounds_max[axis]);
                        }
                        (min, max)
                    }
                })
            })
    }

    /// Triangles the wood contributes to the one dynamic section.
    pub fn wood_triangles(&self) -> usize {
        if self.wood_material == usize::MAX {
            return 0;
        }
        self.matter
            .pieces(self.wood_material)
            .iter()
            .map(|piece| piece.triangles.len())
            .sum()
    }

    /// The one shell projection.
    pub fn cloth(&self) -> &Shell {
        self.projections
            .projections
            .iter()
            .find_map(|projection| match projection {
                Projection::Shell(shell) => Some(shell),
                _ => None,
            })
            .expect("the scene carries one shell projection")
    }

    fn cloth_mut(&mut self) -> &mut Shell {
        self.projections
            .projections
            .iter_mut()
            .find_map(|projection| match projection {
                Projection::Shell(shell) => Some(shell),
                _ => None,
            })
            .expect("the scene carries one shell projection")
    }

    fn projectile(&self) -> &ProjectileSection {
        self.projectile_at(false)
    }

    fn projectile_mut(&mut self) -> &mut ProjectileSection {
        self.projectile_at_mut(false)
    }

    /// Index 0 is the arrow, index 1 the cannon. Both are the same projection
    /// type and share the one clock and support.
    fn projectile_at(&self, heavy: bool) -> &ProjectileSection {
        self.projections
            .projections
            .iter()
            .filter_map(|projection| match projection {
                Projection::Projectile(section) => Some(section),
                _ => None,
            })
            .nth(usize::from(heavy))
            .expect("the scene carries both projectile sections")
    }

    fn projectile_at_mut(&mut self, heavy: bool) -> &mut ProjectileSection {
        self.projections
            .projections
            .iter_mut()
            .filter_map(|projection| match projection {
                Projection::Projectile(section) => Some(section),
                _ => None,
            })
            .nth(usize::from(heavy))
            .expect("the scene carries both projectile sections")
    }

    /// The contact footprint's mass: the same material record and thickness the
    /// shell carries. Not a tuned projectile constant.
    fn cloth_patch_mass(&self, radius: f32) -> f32 {
        let cloth = self.cloth();
        cloth.material.density * std::f32::consts::PI * radius * radius * cloth.thickness
    }

    /// The shell's faces as observed triangles in the world frame: the intact
    /// surface and the tear's detached faces (its debris), each with its own
    /// material slot in the one dynamic page.
    fn cloth_mesh(
        &self,
    ) -> Option<(
        Vec<rheo_dzog_render::field_scene::DynamicPiece>,
        usize,
        usize,
    )> {
        let material = self.cloth_material;
        if material == usize::MAX || self.debris_material == usize::MAX {
            return None;
        }
        let cloth = self.cloth();
        let (fragments, _) = {
            let (_, fragments) = cloth.surface_and_fragments();
            (fragments, ())
        };
        let generation = self.projections.clock.step;
        let build = |corners: &[[[f32; 3]; 3]], material_index: usize| {
            let mut triangles = Vec::with_capacity(corners.len());
            let mut min = [f32::INFINITY; 3];
            let mut max = [f32::NEG_INFINITY; 3];
            for corners in corners {
                let p = corners.map(|local| {
                    let world = [
                        CLOTH_MIN[0] + local[0],
                        CLOTH_MIN[1] + local[1],
                        CLOTH_MIN[2] + local[2],
                    ];
                    for axis in 0..3 {
                        min[axis] = min[axis].min(world[axis]);
                        max[axis] = max[axis].max(world[axis]);
                    }
                    world
                });
                let e1 = [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]];
                let e2 = [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]];
                let n = [
                    e1[1] * e2[2] - e1[2] * e2[1],
                    e1[2] * e2[0] - e1[0] * e2[2],
                    e1[0] * e2[1] - e1[1] * e2[0],
                ];
                let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1.0e-9);
                let uv = corners.map(|local| {
                    [
                        local[0] / (CLOTH_MAX[0] - CLOTH_MIN[0]).max(1.0e-6),
                        local[1] / (CLOTH_MAX[1] - CLOTH_MIN[1]).max(1.0e-6),
                    ]
                });
                triangles.push(rheo_dzog_render::room::ObservedTriangle {
                    p0: [p[0][0], p[0][1], p[0][2], 0.0],
                    p1: [p[1][0], p[1][1], p[1][2], 0.0],
                    p2: [p[2][0], p[2][1], p[2][2], -1.0],
                    normal: [
                        n[0] / length,
                        n[1] / length,
                        n[2] / length,
                        -2.0 - material_index as f32,
                    ],
                    albedo: [
                        cloth.material.albedo[0],
                        cloth.material.albedo[1],
                        cloth.material.albedo[2],
                        0.0,
                    ],
                    uv0: [0.0, 0.0, uv[0][0], uv[0][1]],
                    uv1: [0.0, 0.0, uv[1][0], uv[1][1]],
                    uv2: [0.0, 0.0, uv[2][0], uv[2][1]],
                    corner_normals: [[0.0; 4]; 3],
                });
            }
            (triangles, min, max)
        };
        let mut pieces = Vec::new();
        let mut intact_faces = 0usize;
        for (triangles, (min, max)) in cloth.piece_tris() {
            intact_faces += triangles.len();
            let (emitted, min, max) = build(&triangles, material);
            if emitted.is_empty() {
                continue;
            }
            pieces.push(rheo_dzog_render::field_scene::DynamicPiece {
                triangles: emitted,
                bounds_min: min,
                bounds_max: max,
                generation,
            });
        }
        if !fragments.is_empty() {
            let (emitted, min, max) = build(&fragments, self.debris_material);
            if !emitted.is_empty() {
                pieces.push(rheo_dzog_render::field_scene::DynamicPiece {
                    triangles: emitted,
                    bounds_min: min,
                    bounds_max: max,
                    generation,
                });
            }
        }
        if pieces.is_empty() {
            return None;
        }
        Some((pieces, intact_faces, fragments.len()))
    }

    /// (intact faces, debris faces) of the shell section.
    pub fn cloth_counts(&self) -> (usize, usize) {
        let (intact, fragments) = self.cloth().surface_and_fragments();
        (intact.len(), fragments.len())
    }

    pub fn step(&mut self, dt: f32) -> Result<(), String> {
        if (dt - self.projections.clock.dt).abs() > 1.0e-6 {
            return Err("the scene advances on one fixed clock".into());
        }
        self.time += dt;
        self.update_lamps();
        self.update_optics()?;
        self.pyramid.phase += 0.9 * dt;
        self.pyramid_edges = self.pyramid.edges();
        let Some(mut flying) = self.flying else {
            // One clock: the shell and the projectile's coherent mode advance
            // together even with no arrow in flight.
            self.projections.step()?;
            self.matter.advance(dt, self.projections.gravity);
            return Ok(());
        };
        let previous = flying.position;
        let speed = flying.speed;
        let position = [
            previous[0] + flying.direction[0] * speed * dt,
            previous[1] + flying.direction[1] * speed * dt,
            previous[2] + flying.direction[2] * speed * dt,
        ];
        flying.previous = previous;
        flying.position = position;
        let mut stopped = false;

        // The shaft's body overlaps the cloth for the time its length takes to
        // cross the plane; the contact stays live until it clears, so the
        // fabric keeps receiving momentum instead of one instantaneous tap.
        let near_cloth = (position[2] - CLOTH_MIN[2]).abs() <= 0.25
            || crossing(previous[2], position[2], CLOTH_MIN[2]);
        if near_cloth {
            let t = plane_t(previous, position, CLOTH_MIN[2])
                .unwrap_or(1.0)
                .clamp(0.0, 1.0);
            let hit = [
                previous[0] + (position[0] - previous[0]) * t,
                previous[1] + (position[1] - previous[1]) * t,
                CLOTH_MIN[2],
            ];
            if in_rect(hit, CLOTH_MIN, CLOTH_MAX) {
                // Two scales, both the section's own: the shaft's
                // cross-section displaces fibers by its presentation radius,
                // and the momentum lives in the fiber patch it meets. A
                // cannonball is wide on both, so it tears a ball-sized hole.
                let section_radius = self
                    .projectile_at(flying.heavy)
                    .rigid_radius()
                    .clamp(0.02, 0.2);
                // The shaft's mouth is its own size; only the heavy section has
                // a ball-sized contact. The arrow keeps its thin shaft.
                let shaft = if flying.heavy { section_radius } else { 0.02 };
                let patch_radius = if flying.heavy {
                    section_radius.max(0.12)
                } else {
                    0.12
                };
                let patch = self.cloth_patch_mass(patch_radius);
                let section = self.projectile_at_mut(flying.heavy);
                section.set_speed(speed);
                let contact = section.contact_with(patch, 0.0);
                flying.speed = contact.projectile_after.max(0.0);
                let reaction = [
                    flying.direction[0] * contact.target_after,
                    flying.direction[1] * contact.target_after,
                    flying.direction[2] * contact.target_after,
                ];
                // The shell's samples are the section's local quadrature; the
                // contact segment is the same segment in that frame.
                let local = |world: [f32; 3]| {
                    [
                        world[0] - CLOTH_MIN[0],
                        world[1] - CLOTH_MIN[1],
                        world[2] - CLOTH_MIN[2],
                    ]
                };
                self.cloth_mut().contact_capsule(
                    local(previous),
                    local(position),
                    shaft,
                    patch_radius,
                    reaction,
                    dt,
                );
                if !flying.contacted {
                    flying.contacted = true;
                    self.cloth_hits += 1;
                }
                if flying.speed < 2.0 {
                    if flying.heavy {
                        let radius = self.projectile_at(true).rigid_radius().clamp(0.05, 0.16);
                        self.arrows.push(Capsule {
                            a: position,
                            b: position,
                            radius,
                            color: [0.12, 0.11, 0.10],
                            emission: 0.0,
                        });
                    } else {
                        self.push_arrow_at(position, flying.direction);
                    }
                    stopped = true;
                }
            }
        }
        // The projectile reads the one support: a blocked cell embeds it.
        let heavy = flying.heavy;
        self.projectile_at_mut(heavy).position = position;
        self.projections.step()?;
        if self.projectile_at(heavy).embedded {
            // The support is the one boundary method: the wood is a blocked
            // region of it, so the counter is a classification, not a plane
            // test.
            if in_rect([position[0], position[1], WOOD_MIN[2]], WOOD_MIN, WOOD_MAX) {
                // The same UniaxialState the cloth reads: the impact energy
                // density is the strain, the dent is the plastic response.
                let section = self.projectile_at(heavy);
                let energy = 0.5 * section.coherent_mass() * flying.speed * flying.speed;
                let radius = section.rigid_radius().clamp(0.02, 0.2);
                self.matter.impact(position, energy, radius);
                release_failed_support(&self.matter, &mut self.projections.support);
                if heavy {
                    self.cannon_hits += 1;
                } else {
                    self.wood_hits += 1;
                }
            }
            if heavy {
                let radius = self.projectile_at(true).rigid_radius().clamp(0.05, 0.16);
                self.arrows.push(Capsule {
                    a: position,
                    b: position,
                    radius,
                    color: [0.12, 0.11, 0.10],
                    emission: 0.0,
                });
            } else {
                self.push_arrow_at(position, flying.direction);
            }
            stopped = true;
        }
        self.flying = if stopped { None } else { Some(flying) };
        Ok(())
    }

    fn update_lamps(&mut self) {
        for lamp in &mut self.lamps {
            lamp.light.intensity = lamp.base_intensity * flicker(lamp.seed, self.time);
        }
        for candle in &mut self.candles {
            candle.light.intensity = candle.base_intensity * flicker(candle.seed, self.time);
        }
        self.spot.intensity = self.spot_base_intensity * flicker(7.3, self.time);
    }

    fn update_optics(&mut self) -> Result<(), String> {
        for sphere in &mut self.spheres {
            if let Some(surface) = &mut sphere.surface {
                surface.phase = self.time * 0.55;
            }
        }
        self.optics.clear();
        for sphere in &self.spheres {
            sphere.stamp_medium(&mut self.optics)?;
        }
        Ok(())
    }

    fn push_arrow_at(&mut self, hit: [f32; 3], direction: [f32; 3]) {
        let length = 0.5;
        let magnitude = (direction[0] * direction[0]
            + direction[1] * direction[1]
            + direction[2] * direction[2])
            .sqrt()
            .max(1.0e-6);
        let unit = [
            direction[0] / magnitude,
            direction[1] / magnitude,
            direction[2] / magnitude,
        ];
        let tip = [
            hit[0] - unit[0] * 0.03,
            hit[1] - unit[1] * 0.03,
            hit[2] - unit[2] * 0.03,
        ];
        let back = [
            tip[0] - unit[0] * length,
            tip[1] - unit[1] * length,
            tip[2] - unit[2] * length,
        ];
        let head_start = [
            tip[0] - unit[0] * 0.12,
            tip[1] - unit[1] * 0.12,
            tip[2] - unit[2] * 0.12,
        ];
        let fletch_back = [
            back[0] - unit[0] * 0.04,
            back[1] - unit[1] * 0.04,
            back[2] - unit[2] * 0.04,
        ];
        let fletch_tip = [
            back[0] + unit[0] * 0.16,
            back[1] + unit[1] * 0.16,
            back[2] + unit[2] * 0.16,
        ];
        self.arrows.push(Capsule {
            a: back,
            b: tip,
            radius: 0.035,
            color: [0.82, 0.68, 0.42],
            emission: 0.0,
        });
        self.arrows.push(Capsule {
            a: head_start,
            b: tip,
            radius: 0.09,
            color: [0.03, 0.03, 0.03],
            emission: 0.0,
        });
        self.arrows.push(Capsule {
            a: fletch_back,
            b: fletch_tip,
            radius: 0.08,
            color: [0.85, 0.12, 0.08],
            emission: 0.0,
        });
        self.stuck_arrows += 1;
    }

    pub fn update_pages(&mut self) {
        if let Some(complex) = &mut self.complex {
            complex.update(self.camera.position, self.camera.forward(), 48.0);
        }
    }

    pub fn resident_count(&self) -> usize {
        self.complex
            .as_ref()
            .map(|complex| complex.scene.resident_count())
            .unwrap_or(0)
    }

    pub fn pending_count(&self) -> usize {
        self.complex
            .as_ref()
            .map(|complex| complex.scene.pending_count())
            .unwrap_or(0)
    }

    pub fn stream_latency(&self) -> u8 {
        self.complex
            .as_ref()
            .map(|complex| complex.scene.stream_latency())
            .unwrap_or(0)
    }

    pub fn stale_count(&self) -> usize {
        self.complex
            .as_ref()
            .map(|complex| complex.scene.stale_count())
            .unwrap_or(0)
    }

    pub fn page_key(&self, p: [f32; 3]) -> [i32; 3] {
        self.complex
            .as_ref()
            .map(|complex| complex.scene.key_at(p))
            .unwrap_or([0; 3])
    }

    pub fn page_provenance(&self, key: [i32; 3]) -> rheo_dzog_render::pages::PageProvenance {
        self.complex
            .as_ref()
            .map(|complex| complex.scene.provenance(key))
            .unwrap_or(rheo_dzog_render::pages::PageProvenance::Unknown)
    }

    pub fn toggle_outdoor(&mut self) {
        self.complex = None;
        self.stale_door = true;
        self.outdoor_open = !self.outdoor_open;
    }

    /// Build or reuse the one structural complex, advance its active set, and
    /// return the observed scene plus its prepared frame. The authored arrays
    /// are not a renderer registry: panels/static capsules are projected, glass
    /// spheres are the complex's transmissive section, and only dynamic arrows
    /// remain per-frame capsules.
    pub fn prepare_room(
        &mut self,
    ) -> Result<(RoomScene, rheo_dzog_render::level::LevelFrame), String> {
        let authored = self.room_scene();
        let dynamic_capsules = self.dynamic_capsules();
        let freshly_built = self.complex.is_none();
        if freshly_built {
            let mut complex = FieldComplex::from_scene_sections(&authored, 16.0, 12, GI_DIMS)?;
            complex.scene.set_stream_latency(3);
            // The cloth's material joins the same synthetic table as the
            // observed rooms; its index is the dynamic section's material.
            let albedo = self.cloth().material.albedo;
            self.cloth_material = complex.push_synthetic_material(SyntheticMaterial {
                base: albedo,
                accent: [0.68, 0.08, 0.06],
                kind: 8,
                // The archery range's cloth target carries the same ring
                // motif as the wood; the weave is the base, the rings the
                // target.
                bullseye: 3.0,
                transmission: 0.0,
                ior: 1.0,
                density: 0.0,
                absorption: [0.0; 3],
                metallic: 0.0,
                roughness: 0.0,
            });
            // The torn faces are the same section's debris: a darker weave.
            self.wood_material = complex.push_synthetic_material(SyntheticMaterial {
                base: [0.36, 0.21, 0.10],
                accent: [0.68, 0.08, 0.06],
                kind: 8,
                bullseye: 3.0,
                transmission: 0.0,
                ior: 1.0,
                density: 0.0,
                absorption: [0.0; 3],
                metallic: 0.0,
                roughness: 0.0,
            });
            self.debris_material = complex.push_synthetic_material(SyntheticMaterial {
                base: [albedo[0] * 0.55, albedo[1] * 0.55, albedo[2] * 0.55],
                accent: [0.4, 0.05, 0.04],
                kind: 8,
                bullseye: 0.0,
                transmission: 0.0,
                ior: 1.0,
                density: 0.0,
                absorption: [0.0; 3],
                metallic: 0.0,
                roughness: 0.0,
            });
            self.complex = Some(complex);
        }
        // The cloth's intact surface is the frame's dynamic mesh: one page of
        // the observed BVH whose generation is the one clock's step. It is read
        // before the complex is borrowed.
        let cloth_mesh = self.cloth_mesh();
        let complex = self.complex.as_mut().expect("complex");
        if let Some(views) = &self.views {
            // One simulation active set for every view; the views only add
            // selection rays. Fill the latency window once on a fresh complex.
            let passes = if freshly_built { 4 } else { 1 };
            for _ in 0..passes {
                complex.scene.update_views(&views.views);
            }
        } else if freshly_built {
            // Fill the stream-latency window once when the complex is built;
            // later frames keep the normal residency cadence.
            for _ in 0..4 {
                complex.update(self.camera.position, self.camera.forward(), 48.0);
            }
        } else {
            complex.update(self.camera.position, self.camera.forward(), 48.0);
        }
        if self.stale_door {
            let key = complex.scene.key_at([6.0, 0.0, 24.0]);
            complex.scene.pages.mark_stale(key);
            self.stale_door = false;
        }
        let mut level_frame = complex.prepare(self.camera.position);
        level_frame
            .field
            .set_lights(&authored.lights, self.camera.position);
        if let Some(optics) = &authored.optics {
            level_frame.field.set_medium(
                std::sync::Arc::new(optics.clone()),
                complex.page_size,
                rheo_dzog_render::field_scene::MediumProvenance::Observed,
            );
        }
        complex.set_dynamic(&mut level_frame, &dynamic_capsules);
        // The wood is a matter section with the same damage law as the cloth;
        // its dent is a refit of this dynamic range, not a rebuild.
        let mut pieces = cloth_mesh.map(|(pieces, ..)| pieces).unwrap_or_default();
        if self.wood_material != usize::MAX {
            pieces.extend(self.matter.pieces(self.wood_material));
        }
        if !pieces.is_empty() {
            level_frame.field.set_dynamic_pieces(pieces)?;
        }
        let observed = complex.observed_geometry_pages(&level_frame);
        let glass = complex.transmissive_spheres().to_vec();
        let mut room = authored;
        room.observed = Some(observed);
        // The complex's charts carry the registered material indices, not the
        // authored records.
        room.field_charts = complex.field_charts.clone();
        room.spheres = glass;
        room.panels.clear();
        room.capsules.clear();
        room.page_snapshot = None;
        Ok((room, level_frame))
    }

    pub fn set_views(&mut self, views: ViewSet) {
        self.views = Some(views);
    }

    pub fn view_pages(&self, view: FieldView) -> Vec<[i32; 3]> {
        self.complex
            .as_ref()
            .map(|complex| complex.scene.view_residency(view))
            .unwrap_or_default()
    }

    fn dynamic_capsules(&self) -> Vec<Capsule> {
        // The rotating pyramid is an animating asset: it is a boundary of the
        // dynamic section, not baked into the static observed complex. The
        // lamp posts stay observed; they do not move.
        let budget = MAX_CAPSULES.saturating_sub(self.pyramid_edges.len());
        let start = self.arrows.len().saturating_sub(budget);
        let mut capsules = self.arrows[start..].to_vec();
        if let Some(flying) = self.flying_arrow()
            && capsules.len() < MAX_CAPSULES
        {
            capsules.push(flying);
        }
        capsules.extend_from_slice(&self.pyramid_edges);
        capsules
    }

    pub fn room_scene(&self) -> RoomScene {
        let capsules = self.posts.clone();
        RoomScene {
            observed: None,
            camera: self.camera,
            room_min: ROOM_MIN,
            room_max: ROOM_MAX,
            lights: self
                .lamps
                .iter()
                .chain(&self.candles)
                .map(|lamp| lamp.light)
                .chain(std::iter::once(self.spot))
                .collect(),
            panels: panels()[1..].to_vec(),
            optics: Some(self.optics.clone()),
            scatter: Some(self.scatter),
            local_scatter: Some(self.local_scatter),
            field_charts: self.field_charts.clone(),
            options: RoomOptions::default(),
            spheres: self.spheres.clone(),
            capsules,
            side_room: Some((SIDE_MIN, SIDE_MAX)),
            portal: Some((PORTAL_MIN, PORTAL_MAX)),
            sectors: vec![
                (ROOM_MIN, [ROOM_MAX[0], ROOM_MAX[1], SIDE_MIN[2]]),
                (SIDE_MIN, SIDE_MAX),
            ],
            portals: vec![
                Portal {
                    min: PORTAL_MIN,
                    max: PORTAL_MAX,
                    openness: 1.0,
                    axis: rheo_dzog_render::room::PortalAxis::Z,
                },
                Portal {
                    min: OUTDOOR_PORTAL_MIN,
                    max: OUTDOOR_PORTAL_MAX,
                    openness: if self.outdoor_open { 1.0 } else { 0.0 },
                    axis: rheo_dzog_render::room::PortalAxis::Z,
                },
                Portal {
                    min: SIDE_DOOR_MIN,
                    max: SIDE_DOOR_MAX,
                    openness: 1.0,
                    axis: rheo_dzog_render::room::PortalAxis::X,
                },
            ],
            sky: Some(self.sky),
            terrain: Some(self.terrain.clone()),
            page_snapshot: None,
        }
    }

    /// The bot's A/B control: the same scene without optical transport. The
    /// dynamic GI/scatter compute uses the same room and the disabled optics.
    pub fn optics_control(&self) -> Result<RoomScene, String> {
        let mut room = self.room_scene();
        room.optics = None;
        room.options.caustics = false;
        Ok(room)
    }

    pub fn check_optics(&self) -> Result<[f32; 3], String> {
        if self.optics.energy() <= 0.0 {
            return Err("optical medium is empty".into());
        }
        let sphere = self
            .spheres
            .iter()
            .find(|sphere| sphere.material.transmission > 0.0)
            .ok_or("no transmissive sphere")?;
        let from = [
            sphere.center[0] - sphere.radius - 0.7,
            sphere.center[1],
            sphere.center[2],
        ];
        let to = [
            sphere.center[0] + sphere.radius + 0.7,
            sphere.center[1],
            sphere.center[2],
        ];
        let t = self.optics.transmittance(from, to, 64);
        if t[0] > 0.35 || t[1] < 0.3 || t[2] < 0.2 {
            return Err(format!("sphere medium does not tint transport: {t:?}"));
        }
        Ok(t)
    }

    pub fn bot_shoot(&mut self) -> Result<(), String> {
        // Alt-fire first: the heavy section must reach the same wood target
        // through the one support and contact law.
        look_at(&mut self.camera, WOOD_CENTER);
        self.shoot_heavy();
        for _ in 0..240 {
            self.step(1.0 / 120.0)?;
        }
        if self.cannon_hits == 0 {
            return Err("cannon missed the wood target".into());
        }
        for target in [WOOD_CENTER, [-2.0, 2.8, 19.5]] {
            look_at(&mut self.camera, target);
            self.shoot();
            for _ in 0..100 {
                self.step(1.0 / 120.0)?;
            }
        }
        look_at(&mut self.camera, [3.4, 2.2, 19.2]);
        self.shoot();
        for _ in 0..120 {
            self.step(1.0 / 120.0)?;
        }
        // Every surface is a boundary: floor and side wall embed the arrow,
        // and the next shot is then possible.
        for target in [[0.0, 0.05, 12.0], [-7.8, 1.5, 12.0]] {
            look_at(&mut self.camera, target);
            self.shoot();
            for _ in 0..120 {
                self.step(1.0 / 120.0)?;
            }
            if self.flying.is_some() {
                return Err(format!("arrow did not embed at {target:?}"));
            }
        }
        self.camera.position = [0.0, 2.0, 10.5];
        look_at(&mut self.camera, [1.6, 2.4, 19.0]);
        if self.cloth_hits == 0 {
            return Err("bot missed the cloth".into());
        }
        if self.wood_hits < 2 {
            return Err("bot missed the wood target".into());
        }
        if self.cloth().failed_links() == 0 {
            return Err("cloth has no failed links".into());
        }
        Ok(())
    }

    /// A play probe: aim at the cloth, shoot, and advance a few frames so the
    /// captured frame shows the live arrow, the fresh hole, and the ripple.
    /// Aim at a world point; the caller shoots and advances the one clock.
    pub fn aim(&mut self, target: [f32; 3]) {
        look_at(&mut self.camera, target);
    }

    /// Aim at the cloth and release one arrow; the caller advances the one
    /// clock and renders.
    pub fn cloth_shot(&mut self) {
        self.camera.position = [1.4, 2.1, 10.5];
        look_at(&mut self.camera, [3.4, 2.2, 19.2]);
        self.shoot();
    }

    pub fn cloth_probe(&mut self) -> Result<(), String> {
        self.camera.position = [1.4, 2.1, 10.5];
        look_at(&mut self.camera, [3.4, 2.2, 19.2]);
        self.shoot();
        // The cloth is 8.2 m downrange at 26 m/s: 38 frames to the plane, then
        // a few frames of visible ripple and hole growth.
        for _ in 0..44 {
            self.step(1.0 / 120.0)?;
        }
        Ok(())
    }

    pub fn bot_settle(&mut self) -> Result<(), String> {
        for _ in 0..600 {
            self.step(1.0 / 120.0)?;
        }
        let speed = self.cloth().max_speed(self.projections.clock.dt);
        if speed > 0.02 {
            return Err(format!("shell did not settle: max |v| {speed:.4}"));
        }
        Ok(())
    }

    pub fn flying_arrow(&self) -> Option<Capsule> {
        self.flying.map(|flying| {
            if flying.heavy {
                // The heavy section is a ball, not a shaft: its presentation
                // radius is the section's own equal-mass sphere.
                let radius = self.projectile_at(true).rigid_radius().clamp(0.05, 0.16);
                return Capsule {
                    a: flying.position,
                    b: flying.position,
                    radius,
                    color: [0.12, 0.11, 0.10],
                    emission: 0.0,
                };
            }
            let back = [
                flying.position[0] - flying.direction[0] * 0.45,
                flying.position[1] - flying.direction[1] * 0.45,
                flying.position[2] - flying.direction[2] * 0.45,
            ];
            Capsule {
                a: back,
                b: flying.position,
                radius: 0.02,
                color: [0.16, 0.1, 0.06],
                emission: 0.0,
            }
        })
    }
}

/// The wood boundary record. The cloth, the wood, and the projectile share the
/// same `MaterialSection.damage` law; the wood is a matter section, not a
/// decorative panel.
fn wood_section() -> MaterialSection {
    MaterialSection {
        albedo: [0.36, 0.21, 0.10],
        density: 700.0,
        stiffness: 1.0e10,
        damping: 0.2,
        damage: MaterialDamage {
            shear: 4.0e9,
            yield_strain: 0.02,
            hardening: 2.0e8,
            fracture_energy: 6.0e5,
            ..Default::default()
        },
        ..Default::default()
    }
}

/// One released wood fragment. It is a body under the scene's clock and
/// gravity with an angular state; the section refits its range each step, so a
/// tumble is one refit, not a rebuild.
struct DebrisBody {
    /// The stable key: the released cell's index.
    key: usize,
    /// The fragment's own four world vertices. They are integrated as a rigid
    /// set, so the piece's shape and pose are the vertex state, not an offset.
    verts: [[f32; 3]; 4],
    velocity: [f32; 3],
    spin: [f32; 3],
}

fn body_bounds(verts: &[[f32; 3]; 4]) -> ([f32; 3], [f32; 3]) {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for point in verts {
        for axis in 0..3 {
            min[axis] = min[axis].min(point[axis]);
            max[axis] = max[axis].max(point[axis]);
        }
    }
    (min, max)
}

fn body_center(verts: &[[f32; 3]; 4]) -> [f32; 3] {
    let mut center = [0.0f32; 3];
    for point in verts {
        for axis in 0..3 {
            center[axis] += point[axis] * 0.25;
        }
    }
    center
}

/// Rotate `point` about `pivot` by the body's three Euler angles.
fn rotated(point: [f32; 3], pivot: [f32; 3], angle: [f32; 3]) -> [f32; 3] {
    let (sx, cx) = angle[0].sin_cos();
    let (sy, cy) = angle[1].sin_cos();
    let (sz, cz) = angle[2].sin_cos();
    let p = [
        point[0] - pivot[0],
        point[1] - pivot[1],
        point[2] - pivot[2],
    ];
    let y = p[1] * cx - p[2] * sx;
    let z = p[1] * sx + p[2] * cx;
    let x = p[0] * cy + z * sy;
    let z = -p[0] * sy + z * cy;
    [
        pivot[0] + x * cz - y * sz,
        pivot[1] + x * sz + y * cz,
        pivot[2] + z,
    ]
}

const DEBRIS_FLOOR: f32 = 0.15;

/// A static boundary with one `UniaxialState` per cell. An impact writes
/// strain into the contacted cell and displaces its vertices; the geometry is
/// a section range, so a dent is a refit, not a rebuild.
struct MatterPanel {
    material: MaterialSection,
    min: [f32; 3],
    max: [f32; 3],
    cols: usize,
    rows: usize,
    rest: Vec<[f32; 3]>,
    positions: Vec<[f32; 3]>,
    states: Vec<UniaxialState>,
    bodies: Vec<DebrisBody>,
    last_impact: [f32; 3],
    generation: u64,
    pub dent: f32,
}

impl MatterPanel {
    fn new(material: MaterialSection, min: [f32; 3], max: [f32; 3], grid: [usize; 2]) -> Self {
        let cols = grid[0].max(2);
        let rows = grid[1].max(2);
        let mut rest = Vec::with_capacity(cols * rows);
        for row in 0..rows {
            for column in 0..cols {
                rest.push([
                    min[0] + (max[0] - min[0]) * column as f32 / (cols - 1) as f32,
                    min[1] + (max[1] - min[1]) * row as f32 / (rows - 1) as f32,
                    min[2],
                ]);
            }
        }
        Self {
            material,
            min,
            max,
            cols,
            rows,
            positions: rest.clone(),
            rest,
            states: vec![UniaxialState::default(); cols * rows],
            bodies: Vec::new(),
            last_impact: [
                min[0] + (max[0] - min[0]) * 0.5,
                min[1] + (max[1] - min[1]) * 0.5,
                min[2],
            ],
            generation: 0,
            dent: 0.0,
        }
    }

    /// One impact at `point` with the projectile's kinetic energy and contact
    /// radius. The strain is the patch's energy density (`2E / Y * patch
    /// volume`), stepped into every corner the patch covers, so a bigger
    /// projectile fails a wider region; it is the same `UniaxialState` the
    /// cloth reads. Returns the strain actually stepped.
    fn impact(&mut self, point: [f32; 3], energy: f32, radius: f32) -> f32 {
        let radius = radius.max(0.01);
        let patch = std::f32::consts::PI * radius * radius;
        let volume = (patch * 0.15).max(1.0e-6);
        let youngs = self.material.youngs_modulus().max(1.0);
        let strain = (2.0 * energy.max(0.0) / (youngs * volume))
            .sqrt()
            .clamp(0.0, 1.0);
        // Every corner inside the contact patch takes the patch strain. An
        // arrow's small radius covers one corner; a cannonball covers more.
        let mut covered: Vec<usize> = (0..self.states.len())
            .filter(|&index| {
                let corner = self.rest[index];
                (corner[0] - point[0]).powi(2) + (corner[1] - point[1]).powi(2)
                    <= radius * radius
            })
            .collect();
        if covered.is_empty() {
            let mut nearest = 0usize;
            let mut best = f32::INFINITY;
            for (index, corner) in self.rest.iter().enumerate() {
                let d = (corner[0] - point[0]).powi(2) + (corner[1] - point[1]).powi(2);
                if d < best {
                    best = d;
                    nearest = index;
                }
            }
            covered.push(nearest);
        }
        let cell_y = (self.max[1] - self.min[1]).max(1.0e-6) / (self.rows - 1) as f32;
        for &index in &covered {
            self.states[index].step(&self.material, strain);
            let dent = (self.states[index].plastic_strain * cell_y * 2.0).clamp(0.0, 0.35);
            self.dent = self.dent.max(dent);
            let row = index / self.cols;
            let column = index % self.cols;
            for dr in 0..=1 {
                let r = (row + dr).min(self.rows - 1);
                for dc in 0..=1 {
                    let c = (column + dc).min(self.cols - 1);
                    self.positions[r * self.cols + c][2] = self.rest[r * self.cols + c][2] + dent;
                }
            }
        }
        self.last_impact = point;
        self.generation = self.generation.wrapping_add(1);
        self.sync_bodies();
        strain
    }

    fn cell_failed(&self, row: usize, column: usize) -> bool {
        (0..2).any(|dr| {
            (0..2).any(|dc| self.states[(row + dr) * self.cols + column + dc].failed)
        })
    }

    /// Cells partitioned by shared edges: intact regions, and the failed
    /// regions that became debris. A fracture is this partition, not a flag.
    fn cell_regions(&self) -> Vec<(Vec<(usize, usize)>, bool, usize)> {
        let rows = self.rows - 1;
        let columns = self.cols - 1;
        let mut visited = vec![false; rows * columns];
        let mut regions = Vec::new();
        for row in 0..rows {
            for column in 0..columns {
                if visited[row * columns + column] {
                    continue;
                }
                let failed = self.cell_failed(row, column);
                visited[row * columns + column] = true;
                let mut cells = Vec::new();
                let mut stack = vec![(row as isize, column as isize)];
                while let Some((r, c)) = stack.pop() {
                    cells.push((r as usize, c as usize));
                    for (nr, nc) in [(r - 1, c), (r + 1, c), (r, c - 1), (r, c + 1)] {
                        if nr < 0 || nc < 0 || nr >= rows as isize || nc >= columns as isize {
                            continue;
                        }
                        let (nr, nc) = (nr as usize, nc as usize);
                        if visited[nr * columns + nc] || self.cell_failed(nr, nc) != failed {
                            continue;
                        }
                        visited[nr * columns + nc] = true;
                        stack.push((nr as isize, nc as isize));
                    }
                }
                let key = cells
                    .iter()
                    .map(|(row, column)| row * (self.cols - 1) + column)
                    .min()
                    .unwrap_or(usize::MAX);
                regions.push((cells, failed, key));
            }
        }
        regions
    }

    fn cell_uv(&self, index: usize) -> [f32; 2] {
        [
            (self.rest[index][0] - self.min[0]) / (self.max[0] - self.min[0]).max(1.0e-6),
            (self.rest[index][1] - self.min[1]) / (self.max[1] - self.min[1]).max(1.0e-6),
        ]
    }

    fn push_cell_triangle(
        &self,
        triangles: &mut Vec<rheo_dzog_render::room::ObservedTriangle>,
        min: &mut [f32; 3],
        max: &mut [f32; 3],
        corners: [usize; 3],
        point: impl Fn([f32; 3]) -> [f32; 3],
        material_index: usize,
    ) {
        let p = corners.map(|index| {
            let world = point(self.positions[index]);
            for axis in 0..3 {
                min[axis] = min[axis].min(world[axis]);
                max[axis] = max[axis].max(world[axis]);
            }
            world
        });
        let uv = |index: usize| self.cell_uv(index);
        triangles.push(rheo_dzog_render::room::ObservedTriangle {
            p0: [p[0][0], p[0][1], p[0][2], 0.0],
            p1: [p[1][0], p[1][1], p[1][2], 0.0],
            p2: [p[2][0], p[2][1], p[2][2], -1.0],
            normal: [0.0, 0.0, -1.0, -2.0 - material_index as f32],
            albedo: [
                self.material.albedo[0],
                self.material.albedo[1],
                self.material.albedo[2],
                0.0,
            ],
            uv0: [0.0, 0.0, uv(corners[0])[0], uv(corners[0])[1]],
            uv1: [0.0, 0.0, uv(corners[1])[0], uv(corners[1])[1]],
            uv2: [0.0, 0.0, uv(corners[2])[0], uv(corners[2])[1]],
            corner_normals: [[0.0; 4]; 3],
        });
    }

    /// One intact region's triangles. Released cells are fragments, not part of
    /// the intact surface.
    fn region_mesh(
        &self,
        cells: &[(usize, usize)],
        material_index: usize,
    ) -> (
        Vec<rheo_dzog_render::room::ObservedTriangle>,
        [f32; 3],
        [f32; 3],
    ) {
        let mut triangles = Vec::with_capacity(cells.len() * 2);
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        for &(row, column) in cells {
            let a = row * self.cols + column;
            let b = a + 1;
            let c = a + self.cols;
            let d = c + 1;
            for corners in [[a, c, b], [b, c, d]] {
                self.push_cell_triangle(&mut triangles, &mut min, &mut max, corners, |p| p, material_index);
            }
        }
        (triangles, min, max)
    }

    /// One released cell's triangles from its body's own world vertices.
    fn fragment_mesh(
        &self,
        key: usize,
        _row: usize,
        _column: usize,
        material_index: usize,
    ) -> (
        Vec<rheo_dzog_render::room::ObservedTriangle>,
        [f32; 3],
        [f32; 3],
    ) {
        let Some(body) = self.bodies.iter().find(|body| body.key == key) else {
            return (Vec::new(), [f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        };
        let verts = body.verts;
        let mut triangles = Vec::with_capacity(2);
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        // The cell's corners are [a, b, c, d]; the two faces keep their
        // winding: [a, c, b] and [b, c, d].
        for corners in [[0usize, 2, 1], [1, 2, 3]] {
            let p = corners.map(|index| {
                let world = verts[index];
                for axis in 0..3 {
                    min[axis] = min[axis].min(world[axis]);
                    max[axis] = max[axis].max(world[axis]);
                }
                world
            });
            let a = corners[0] * 0; // no-op: keeps corner indexing explicit
            let _ = a;
            let uv = |slot: usize| {
                let index = match corners[slot] {
                    0 => _row * self.cols + _column,
                    1 => _row * self.cols + _column + 1,
                    2 => (_row + 1) * self.cols + _column,
                    _ => (_row + 1) * self.cols + _column + 1,
                };
                self.cell_uv(index)
            };
            triangles.push(rheo_dzog_render::room::ObservedTriangle {
                p0: [p[0][0], p[0][1], p[0][2], 0.0],
                p1: [p[1][0], p[1][1], p[1][2], 0.0],
                p2: [p[2][0], p[2][1], p[2][2], -1.0],
                normal: [0.0, 0.0, -1.0, -2.0 - material_index as f32],
                albedo: [
                    self.material.albedo[0],
                    self.material.albedo[1],
                    self.material.albedo[2],
                    0.0,
                ],
                uv0: [0.0, 0.0, uv(0)[0], uv(0)[1]],
                uv1: [0.0, 0.0, uv(1)[0], uv(1)[1]],
                uv2: [0.0, 0.0, uv(2)[0], uv(2)[1]],
                corner_normals: [[0.0; 4]; 3],
            });
        }
        (triangles, min, max)
    }

    /// One body per released cell. A new fracture starts at its spall offset
    /// with zero velocity and a tumble about the lever from the impact.
    fn sync_bodies(&mut self) {
        let cells: Vec<(usize, usize, usize)> = self
            .cell_regions()
            .into_iter()
            .filter(|(_, failed, _)| *failed)
            .flat_map(|(cells, _, _)| cells)
            .map(|(row, column)| (row, column, row * (self.cols - 1) + column))
            .collect();
        for (row, column, key) in cells {
            if self.bodies.iter().any(|body| body.key == key) {
                continue;
            }
            let a = row * self.cols + column;
            let mut verts = [
                self.positions[a],
                self.positions[a + 1],
                self.positions[a + self.cols],
                self.positions[a + self.cols + 1],
            ];
            // The spall: the fragment leaves the wall toward the room.
            for point in &mut verts {
                point[1] -= 0.18;
                point[2] -= 0.30;
            }
            let center = body_center(&verts);
            // The impact's in-plane lever gives the fragment its tumble: the
            // section's angular response, not a random spin.
            let lever = [
                center[0] - self.last_impact[0],
                center[1] - self.last_impact[1],
            ];
            let sign = if lever[0] + lever[1] >= 0.0 { 1.0 } else { -1.0 };
            self.bodies.push(DebrisBody {
                key,
                verts,
                velocity: [0.0; 3],
                spin: [lever[1] * 4.0, -lever[0] * 4.0, sign * 5.0],
            });
        }
    }

    /// Advance every released fragment under the one gravity and its own
    /// angular state, as a rigid set of its own vertices. The floor and the
    /// wall clamp the vertices, and neighbour fragments separate before they
    /// can occupy the same volume. A moving body advances the section
    /// generation, so the renderer refits its range on the next frame.
    fn advance(&mut self, dt: f32, gravity: [f32; 3]) {
        self.sync_bodies();
        let mut moved = false;
        for body in &mut self.bodies {
            let center = body_center(&body.verts);
            body.velocity[0] += gravity[0] * dt;
            body.velocity[1] += gravity[1] * dt;
            body.velocity[2] += gravity[2] * dt;
            let step = [
                body.velocity[0] * dt,
                body.velocity[1] * dt,
                body.velocity[2] * dt,
            ];
            let dangle = [
                body.spin[0] * dt,
                body.spin[1] * dt,
                body.spin[2] * dt,
            ];
            for point in &mut body.verts {
                let rel = [
                    point[0] - center[0],
                    point[1] - center[1],
                    point[2] - center[2],
                ];
                let rotated = rotated(rel, [0.0; 3], dangle);
                point[0] = center[0] + step[0] + rotated[0];
                point[1] = center[1] + step[1] + rotated[1];
                point[2] = center[2] + step[2] + rotated[2];
            }
            // The floor is one boundary: lift the whole rigid set by its
            // deepest vertex, and let the impact die there.
            let (_, max) = body_bounds(&body.verts);
            let _ = max;
            let low = body_bounds(&body.verts).0[1];
            if low < DEBRIS_FLOOR {
                let lift = DEBRIS_FLOOR - low;
                for point in &mut body.verts {
                    point[1] += lift;
                }
                if body.velocity[1] < 0.0 {
                    body.velocity[1] = 0.0;
                }
                for spin in &mut body.spin {
                    *spin *= 0.82;
                }
            }
            // The wall the fragment came from is the other boundary; it may
            // not pass back through it.
            let high = body_bounds(&body.verts).1[2];
            if high > WOOD_MIN[2] - 0.02 {
                let push = high - (WOOD_MIN[2] - 0.02);
                for point in &mut body.verts {
                    point[2] -= push;
                }
                if body.velocity[2] > 0.0 {
                    body.velocity[2] = 0.0;
                }
            }
            moved = true;
        }
        // Fragment-fragment separation: AABB overlap along its shallowest
        // axis pushes the pair apart. Adjacent cells touch at a shared edge
        // (zero overlap) and do not interact.
        let count = self.bodies.len();
        let mut shifts = vec![[0.0f32; 3]; count];
        for left in 0..count {
            let (min_a, max_a) = body_bounds(&self.bodies[left].verts);
            for right in left + 1..count {
                let (min_b, max_b) = body_bounds(&self.bodies[right].verts);
                let mut overlap = [0.0f32; 3];
                let mut axis = 0usize;
                let mut shallow = f32::INFINITY;
                let mut separated = false;
                for a in 0..3 {
                    overlap[a] =
                        (max_a[a] - min_b[a]).min(max_b[a] - min_a[a]).min(f32::MAX);
                    if overlap[a] <= 1.0e-5 {
                        separated = true;
                        break;
                    }
                    if overlap[a] < shallow {
                        shallow = overlap[a];
                        axis = a;
                    }
                }
                if separated {
                    continue;
                }
                let push = shallow * 0.5 + 1.0e-4;
                let center_a = body_center(&self.bodies[left].verts);
                let center_b = body_center(&self.bodies[right].verts);
                if center_a[axis] <= center_b[axis] {
                    shifts[left][axis] -= push;
                    shifts[right][axis] += push;
                } else {
                    shifts[left][axis] += push;
                    shifts[right][axis] -= push;
                }
            }
        }
        let mut settled = true;
        for (body, shift) in self.bodies.iter_mut().zip(shifts) {
            for point in &mut body.verts {
                for axis in 0..3 {
                    point[axis] += shift[axis];
                }
            }
            let low = body_bounds(&body.verts).0[1];
            if low < DEBRIS_FLOOR {
                for point in &mut body.verts {
                    point[1] += DEBRIS_FLOOR - low;
                }
                body.velocity[1] = 0.0;
            }
            if body.spin.iter().any(|spin| spin.abs() > 0.05)
                || body.velocity[1] < -0.02
            {
                settled = false;
            }
        }
        if !settled && moved {
            self.generation = self.generation.wrapping_add(1);
        }
    }

    /// The wood's section pieces: one per intact region, one per released
    /// fragment. Each becomes a `DynamicPiece` and so a group-1
    /// `SectionInstance`.
    fn pieces(&self, material_index: usize) -> Vec<rheo_dzog_render::field_scene::DynamicPiece> {
        let mut pieces = Vec::new();
        for (cells, failed, key) in self.cell_regions() {
            if failed {
                for (row, column) in cells {
                    let cell = row * (self.cols - 1) + column;
                    let (triangles, bounds_min, bounds_max) =
                        self.fragment_mesh(cell, row, column, material_index);
                    if triangles.is_empty() {
                        continue;
                    }
                    pieces.push(rheo_dzog_render::field_scene::DynamicPiece {
                        triangles,
                        bounds_min,
                        bounds_max,
                        generation: self.generation,
                    });
                }
                continue;
            }
            let (triangles, bounds_min, bounds_max) = self.region_mesh(&cells, material_index);
            if triangles.is_empty() {
                continue;
            }
            pieces.push(rheo_dzog_render::field_scene::DynamicPiece {
                triangles,
                bounds_min,
                bounds_max,
                generation: self.generation,
            });
            let _ = key;
        }
        pieces
    }

    /// The world anchors of failed corners, for releasing the one support.
    fn failed_anchors(&self) -> Vec<[f32; 3]> {
        self.states
            .iter()
            .zip(&self.rest)
            .filter_map(|(state, point)| state.failed.then_some(*point))
            .collect()
    }
}

/// The failed wood corners stop being support: the same fracture that releases
/// the debris opens the hole the next projectile passes through.
fn release_failed_support(matter: &MatterPanel, support: &mut FieldSupport) {
    let cell = 0.2;
    let layer = ((WOOD_MIN[2] - ROOM_MIN[2]) / cell).round() as isize;
    for anchor in matter.failed_anchors() {
        let x = ((anchor[0] - ROOM_MIN[0]) / cell).floor() as isize;
        let y = ((anchor[1] - ROOM_MIN[1]) / cell).floor() as isize;
        for dx in 0..2 {
            for dy in 0..2 {
                support.set_blocked(
                    [(x + dx).max(0) as usize, (y + dy).max(0) as usize, layer.max(0) as usize],
                    false,
                );
            }
        }
    }
}

fn panels() -> [Panel; 4] {
    let brick = [0.42, 0.24, 0.16];
    [
        // The cloth target is the SheetField section, not a flat panel: a
        // panel at the same plane would hide the deforming fabric and its
        // holes.
        Panel {
            min: WOOD_MIN,
            max: WOOD_MAX,
            kind: PanelKind::Wood,
            base: [0.36, 0.21, 0.10],
            accent: [0.68, 0.08, 0.06],
            bullseye: 3.0,
        },
        Panel {
            min: [-8.0, 0.0, 19.96],
            max: [4.8, 5.0, 20.04],
            kind: PanelKind::Brick,
            base: brick,
            accent: brick,
            bullseye: 0.0,
        },
        Panel {
            min: [4.8, 2.8, 19.96],
            max: [7.2, 5.0, 20.04],
            kind: PanelKind::Brick,
            base: brick,
            accent: brick,
            bullseye: 0.0,
        },
        Panel {
            min: [7.2, 0.0, 19.96],
            max: [8.0, 5.0, 20.04],
            kind: PanelKind::Brick,
            base: brick,
            accent: brick,
            bullseye: 0.0,
        },
    ]
}

fn outdoor_sky() -> Sky {
    Sky {
        sun_direction: [0.32, 0.58, 0.75],
        sun_color: [1.0, 0.82, 0.56],
        sun_intensity: 2.6,
        haze: 0.0022,
        ..Sky::default()
    }
}

fn terrain_height_at(x: f32, z: f32) -> f32 {
    if z < 24.0 {
        return -0.2;
    }
    let t = ((z - 24.0) / 1200.0).clamp(0.0, 1.0);
    let ridge = 20.0 * t * t
        + 3.5 * (x * 0.045).sin() * (z * 0.035).cos() * t
        + 1.6 * (x * 0.11 + z * 0.07).sin() * t;
    let terrace = 0.02 * (x * 0.8).sin() * (z * 0.8).cos();
    ridge + terrace
}

fn terrain_layer(min: [f32; 3], max: [f32; 3]) -> TerrainLayer {
    let [nx, nz] = [256usize, 256usize];
    let mut heights = vec![0.0f32; nx * nz];
    for j in 0..nz {
        let z = min[2] + (j as f32 / (nz - 1) as f32) * (max[2] - min[2]);
        for i in 0..nx {
            let x = min[0] + (i as f32 / (nx - 1) as f32) * (max[0] - min[0]);
            heights[j * nx + i] = terrain_height_at(x, z);
        }
    }
    TerrainLayer {
        min,
        max,
        dims: [nx, nz],
        heights,
        albedo: [0.22, 0.30, 0.16],
        roughness: 0.8,
    }
}

fn outdoor_terrain() -> Terrain {
    Terrain {
        far: terrain_layer(TERRACE_MIN, TERRACE_MAX),
        near: Some(terrain_layer(
            [-400.0, -4.0, TERRACE_MIN[2]],
            [400.0, 30.0, 280.0],
        )),
    }
}

pub fn move_camera(camera: &mut RoomCamera, forward: f32, strafe: f32, speed: f32, dt: f32) {
    let direction = camera.forward();
    let right = camera.right();
    camera.position[0] += (direction[0] * forward + right[0] * strafe) * speed * dt;
    camera.position[2] += (direction[2] * forward + right[2] * strafe) * speed * dt;
    let in_back_door =
        camera.position[0] >= OUTDOOR_PORTAL_MIN[0] && camera.position[0] <= OUTDOOR_PORTAL_MAX[0];
    let in_side_door =
        camera.position[2] >= SIDE_DOOR_MIN[2] && camera.position[2] <= SIDE_DOOR_MAX[2];
    if camera.position[0] > ROOM_MAX[0] {
        if in_side_door || camera.position[0] > ROOM_MAX[0] + 0.5 {
            camera.position[0] = camera.position[0].clamp(ROOM_MAX[0] + 0.2, 40.0);
            camera.position[2] = camera.position[2].clamp(0.4, 120.0);
            return;
        }
        camera.position[0] = ROOM_MAX[0] - 0.4;
    }
    if camera.position[0] > ROOM_MAX[0] - 0.4 && !in_side_door {
        camera.position[0] = ROOM_MAX[0] - 0.4;
    }
    if camera.position[2] < SIDE_MAX[2] {
        camera.position[0] = camera.position[0].clamp(ROOM_MIN[0] + 0.4, ROOM_MAX[0] - 0.4);
        if camera.position[2] > SIDE_MAX[2] - 0.4 && !in_back_door {
            camera.position[2] = SIDE_MAX[2] - 0.4;
        }
    } else {
        camera.position[0] = camera.position[0].clamp(-40.0, 40.0);
        camera.position[2] = camera.position[2].clamp(SIDE_MAX[2] + 0.2, 3800.0);
    }
}

fn look_at(camera: &mut RoomCamera, target: [f32; 3]) {
    let offset = [
        target[0] - camera.position[0],
        target[1] - camera.position[1],
        target[2] - camera.position[2],
    ];
    camera.yaw = offset[0].atan2(offset[2]);
    let horizontal = (offset[0] * offset[0] + offset[2] * offset[2]).sqrt();
    camera.pitch = offset[1].atan2(horizontal).clamp(-1.35, 1.35);
}

fn crossing(a: f32, b: f32, plane: f32) -> bool {
    (a < plane && b >= plane) || (a > plane && b <= plane)
}

fn plane_t(a: [f32; 3], b: [f32; 3], plane: f32) -> Option<f32> {
    let delta = b[2] - a[2];
    if delta.abs() <= 1.0e-9 {
        return None;
    }
    let t = (plane - a[2]) / delta;
    (0.0..=1.0).contains(&t).then_some(t)
}

fn in_rect(point: [f32; 3], min: [f32; 3], max: [f32; 3]) -> bool {
    point[0] >= min[0] && point[0] <= max[0] && point[1] >= min[1] && point[1] <= max[1]

}

#[cfg(test)]
mod matter_tests {
    use super::*;

    #[test]
    fn wall_dent_accumulates_like_a_cloth_link() {
        let material = wood_section();
        let mut panel = MatterPanel::new(material, WOOD_MIN, WOOD_MAX, [12, 10]);
        // Increasing loads: the same plastic law accumulates only when the
        // next strain exceeds the strain already carried.
        let first_strain = panel.impact(WOOD_CENTER, 1.0e4, 0.02);
        let first = panel.dent;
        let second_strain = panel.impact(WOOD_CENTER, 2.0e5, 0.02);
        let second = panel.dent;
        assert!(
            second > first,
            "the dent did not accumulate: {first:.5} -> {second:.5}"
        );
        let mut state = UniaxialState::default();
        state.step(&material, first_strain);
        state.step(&material, second_strain);
        let index = panel
            .states
            .iter()
            .enumerate()
            .max_by(|left, right| left.1.plastic_strain.total_cmp(&right.1.plastic_strain))
            .map(|(index, _)| index)
            .expect("a stepped corner");
        assert!(
            (panel.states[index].plastic_strain - state.plastic_strain).abs() < 1.0e-6,
            "the wall state differs from the cloth law"
        );
        assert!(first_strain > 0.0 && second_strain > 0.0);
    }

    #[test]
    fn cannon_fracture_releases_a_piece_and_opens_the_hole() {
        let mut panel = MatterPanel::new(wood_section(), WOOD_MIN, WOOD_MAX, [12, 10]);
        // Cannon-scale energy at the centre: the same strain path as the bot.
        let energy = 2.0e5;
        let strain = panel.impact(WOOD_CENTER, energy, 0.16);
        let state = panel.states.iter().find(|state| state.failed);
        assert!(
            state.is_some(),
            "no wood cell failed at strain {strain} (dent {:.4})",
            panel.dent
        );
        assert!(panel.failed_anchors().len() >= 1);
        let regions = panel.cell_regions();
        let debris: Vec<_> = regions.iter().filter(|(_, failed, _)| *failed).collect();
        let intact: Vec<_> = regions.iter().filter(|(_, failed, _)| !*failed).collect();
        assert_eq!(debris.len(), 1, "one debris cluster expected");
        assert_eq!(intact.len(), 1, "the intact ring is one piece");
        // The debris leaves the intact bounds: it is detached, not a hole flag.
        let pieces = panel.pieces(7);
        // The intact ring plus one piece per released cell: a fracture
        // releases fragments, not a single rigid chip.
        assert_eq!(pieces.len(), 5, "one ring + four cell fragments");
        assert_eq!(
            pieces
                .iter()
                .filter(|piece| piece.bounds_min[2] < WOOD_MIN[2] - 0.1)
                .count(),
            4
        );
        // The hole is real: the support cell under the failed corner is free.
        let mut support = FieldSupport::new([80, 25, 130], ROOM_MIN, 0.2).unwrap();
        let layer = ((WOOD_MIN[2] - ROOM_MIN[2]) / 0.2).round() as usize;
        let anchor = panel.failed_anchors()[0];
        let x = ((anchor[0] - ROOM_MIN[0]) / 0.2).floor() as usize;
        let y = ((anchor[1] - ROOM_MIN[1]) / 0.2).floor() as usize;
        for dx in 0..2 {
            for dy in 0..2 {
                support.set_blocked([x + dx, y + dy, layer], true);
            }
        }
        release_failed_support(&panel, &mut support);
        for dx in 0..2 {
            for dy in 0..2 {
                assert!(!support.blocked([(x + dx) as i32, (y + dy) as i32, layer as i32]));
            }
        }
    }

    fn debris_bounds(panel: &MatterPanel) -> (([f32; 3], [f32; 3]), ([f32; 3], [f32; 3])) {
        let mut ring = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        let mut chip = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for piece in panel.pieces(7) {
            let target = if piece.bounds_min[2] < WOOD_MIN[2] - 0.1 {
                &mut chip
            } else {
                &mut ring
            };
            for axis in 0..3 {
                target.0[axis] = target.0[axis].min(piece.bounds_min[axis]);
                target.1[axis] = target.1[axis].max(piece.bounds_max[axis]);
            }
        }
        (ring, chip)
    }

    #[test]
    fn released_debris_falls_under_the_one_gravity_while_the_ring_stays() {
        let mut panel = MatterPanel::new(wood_section(), WOOD_MIN, WOOD_MAX, [12, 10]);
        panel.impact(WOOD_CENTER, 2.0e5, 0.16);
        assert!(!panel.bodies.is_empty(), "the fracture released no body");
        let (ring_before, chip_before) = debris_bounds(&panel);
        let generation = panel.generation;
        for _ in 0..30 {
            panel.advance(1.0 / 120.0, [0.0, -9.81, 0.0]);
        }
        let (ring_after, chip_after) = debris_bounds(&panel);
        assert!(
            chip_after.0[1] < chip_before.0[1] - 0.05,
            "the chip did not fall: {:.4} -> {:.4}",
            chip_before.0[1],
            chip_after.0[1]
        );
        assert_eq!(ring_after, ring_before, "the intact ring moved");
        assert!(
            panel.generation > generation,
            "the falling body did not advance the section generation"
        );
        assert!(panel.bodies.iter().all(|body| body.velocity[1] <= 0.0));
    }

    #[test]
    fn released_debris_tumbles_while_the_ring_stays() {
        let mut panel = MatterPanel::new(wood_section(), WOOD_MIN, WOOD_MAX, [12, 10]);
        panel.impact(WOOD_CENTER, 2.0e5, 0.16);
        assert!(panel.bodies.len() >= 1, "no fragment was released");
        // One fragment's own bounds before and after the tumble.
        let first = panel.bodies[0].key;
        let bounds_of = |panel: &MatterPanel, key: usize| {
            let (row, column) = (key / (panel.cols - 1), key % (panel.cols - 1));
            let (_, min, max) = panel.fragment_mesh(key, row, column, 7);
            (min, max)
        };
        let (min_before, max_before) = bounds_of(&panel, first);
        let (ring_before, _) = debris_bounds(&panel);
        for _ in 0..24 {
            panel.advance(1.0 / 120.0, [0.0, -9.81, 0.0]);
        }
        let (min_after, max_after) = bounds_of(&panel, first);
        let (ring_after, _) = debris_bounds(&panel);
        let span = |min: [f32; 3], max: [f32; 3]| (max[0] - min[0], max[1] - min[1]);
        let (before_w, before_h) = span(min_before, max_before);
        let (after_w, after_h) = span(min_after, max_after);
        assert!(
            (after_w - before_w).abs() > 1.0e-3 || (after_h - before_h).abs() > 1.0e-3,
            "the fragment did not rotate: {before_w:.4}x{before_h:.4} -> {after_w:.4}x{after_h:.4}"
        );
        assert!(
            panel
                .bodies
                .iter()
                .any(|body| body.spin.iter().any(|spin| spin.abs() > 0.05)),
            "no angular state was integrated"
        );
        assert_eq!(ring_after, ring_before, "the intact ring moved");
    }

    #[test]
    fn the_hole_follows_the_projectile_footprint() {
        let mut arrow = MatterPanel::new(wood_section(), WOOD_MIN, WOOD_MAX, [24, 20]);
        arrow.impact(WOOD_CENTER, 1.0e5, 0.02);
        let mut ball = MatterPanel::new(wood_section(), WOOD_MIN, WOOD_MAX, [24, 20]);
        ball.impact(WOOD_CENTER, 1.0e5, 0.16);
        assert!(
            ball.failed_anchors().len() > arrow.failed_anchors().len(),
            "the ball failed {} corners, the arrow {}",
            ball.failed_anchors().len(),
            arrow.failed_anchors().len()
        );
        assert!(
            ball.pieces(7).len() > arrow.pieces(7).len(),
            "the ball released {} pieces, the arrow {}",
            ball.pieces(7).len(),
            arrow.pieces(7).len()
        );
    }

    #[test]
    fn fragments_settle_without_overlapping() {
        let mut panel = MatterPanel::new(wood_section(), WOOD_MIN, WOOD_MAX, [24, 20]);
        panel.impact(WOOD_CENTER, 2.0e5, 0.16);
        assert!(panel.bodies.len() > 1, "the ball released no fragments");
        for _ in 0..480 {
            panel.advance(1.0 / 120.0, [0.0, -9.81, 0.0]);
        }
        let pieces: Vec<_> = panel
            .pieces(7)
            .into_iter()
            .filter(|piece| piece.bounds_min[2] < WOOD_MIN[2] - 0.1)
            .collect();
        assert!(pieces.len() > 1, "no fragments to separate");
        for left in 0..pieces.len() {
            for right in left + 1..pieces.len() {
                let a = &pieces[left];
                let b = &pieces[right];
                let mut separated = false;
                for axis in 0..3 {
                    if a.bounds_max[axis] <= b.bounds_min[axis] + 1.0e-3
                        || b.bounds_max[axis] <= a.bounds_min[axis] + 1.0e-3
                    {
                        separated = true;
                    }
                }
                assert!(
                    separated,
                    "fragments {left}/{right} still overlap: {:?}..{:?} vs {:?}..{:?}",
                    a.bounds_min, a.bounds_max, b.bounds_min, b.bounds_max
                );
            }
        }
        let floor = DEBRIS_FLOOR;
        assert!(
            pieces
                .iter()
                .all(|piece| piece.bounds_max[1] >= floor - 1.0e-2),
            "a fragment sank through the floor"
        );
        assert!(
            pieces
                .iter()
                .any(|piece| (piece.bounds_min[1] - floor).abs() < 2.0e-2),
            "no fragment came to rest on the floor"
        );
    }

    fn tear_width(scene: &Scene) -> f32 {
        let mut min = f32::INFINITY;
        let mut max = f32::NEG_INFINITY;
        for link in &scene.cloth().links {
            if !link.failed {
                continue;
            }
            let a = scene.cloth().positions[link.a];
            let b = scene.cloth().positions[link.b];
            // The flight is along +z, so the hole's width across the shot is y.
            let y = (a[1] + b[1]) * 0.5;
            min = min.min(y);
            max = max.max(y);
        }
        max - min
    }

    #[test]
    fn a_cannonball_tears_a_wider_cloth_hole_than_an_arrow() {
        let shoot = |heavy: bool| {
            let mut scene = Scene::new().expect("scene");
            scene.camera.position = [1.4, 2.1, 10.5];
            scene.aim([3.4, 2.2, 19.2]);
            if heavy {
                scene.shoot_heavy();
            } else {
                scene.shoot();
            }
            for _ in 0..160 {
                scene.step(1.0 / 120.0).expect("step");
            }
            (tear_width(&scene), scene.cloth().failed_links())
        };
        let (arrow_width, arrow_failed) = shoot(false);
        let (ball_width, ball_failed) = shoot(true);
        assert!(arrow_failed > 0, "the arrow did not mark the cloth");
        assert!(ball_failed > 0, "the cannonball did not mark the cloth");
        assert!(
            ball_width > arrow_width * 1.3,
            "ball tear {ball_width:.3} is not wider than arrow {arrow_width:.3}"
        );
        assert!(
            ball_failed > arrow_failed * 3 / 2,
            "ball failed {ball_failed} links, arrow {arrow_failed}"
        );
    }
}
