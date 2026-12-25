//! ZogCraft first viewport: a projection of the one field.
//!
//! Builds one `RoomScene` from the same game world and match state the
//! headless simulation uses: world members become solid panels, cut/collapsed
//! members disappear, units and debris become capsules, and the engine's
//! `RoomRenderer` renders the result. No scene pixels are authored here.

use crate::law::aabb_intersects;
use crate::process::{FORM_LOOM, process_set};
use crate::seed::{Faction, MaterialKind, World};
use crate::sim::{Command, Match};
use rheo_dzog::observed_world::ObjectAttachment;
use rheo_dzog::process::ProcessSet;
use rheo_dzog_render::field_scene::{
    FractureLawGpu, GpuFractureSection, ShardPoseGpu, ShardTemplateGpu, WaveSeedGpu,
};
use rheo_dzog_render::level::{FieldComplex, SyntheticMaterial};
use rheo_dzog_render::presentation_transport::PresentationRecord;
use rheo_dzog_render::room::{
    Capsule, Panel, PresentationUpload, RenderReport, RoomCamera, RoomLight, RoomOptions,
    RoomRenderer, RoomScene, Sky, TERRAIN_DIMS, Terrain, TerrainLayer,
};

fn unit_color(faction: Faction) -> [f32; 3] {
    match faction {
        Faction::Amber => [1.0, 0.58, 0.20],
        Faction::Cobalt => [0.30, 0.58, 1.0],
    }
}

/// Project one `ProcessSet` onto the renderer's dynamic capsule carrier:
/// humanoid silhouettes for free unit processes (gait phase from the one
/// process clock) and pulsing Loom excitation orbs for surface processes.
/// The renderer sees only capsules and material records.
pub fn capsules_from_processes(set: &ProcessSet) -> Vec<Capsule> {
    let mut out = Vec::new();
    for process in &set.processes {
        let state = set.clock.state_at(process);
        if !state.visible {
            continue;
        }
        let p = process.support_transform.translation;
        let extent = process.support_transform.scale;
        if process.attachment == ObjectAttachment::Free {
            let mat_idx = process.material;
            let faction = if mat_idx < 3 {
                Faction::Amber
            } else {
                Faction::Cobalt
            };
            let form_code = u32::from(mat_idx % 3);
            let base = unit_color(faction);
            let color = if form_code == 2 {
                [base[0] * 0.55, base[1] * 0.95, base[2] * 0.55]
            } else {
                base
            };
            let emission = process.emission;
            let s = (extent[1] * 2.0 / 1.36).clamp(0.4, 3.0);
            let phase = std::f32::consts::TAU * state.phase;
            let gait = phase.sin() * 0.07 * s;
            let up = |dx: f32, dy: f32, dz: f32| -> [f32; 3] {
                [
                    p[0] + dx * s,
                    p[1] + dy * s,
                    p[2] + dz * s,
                ]
            };
            let mut torso = Capsule::new(
                up(0.0, 0.42, 0.0),
                up(0.0, 0.98, 0.0),
                0.17 * s,
                color,
                emission * 0.55,
            );
            torso.radius_b = 0.15 * s;
            torso.material.roughness = 0.70;
            if form_code == 1 {
                torso.radius = 0.20 * s;
                torso.radius_b = 0.17 * s;
                torso.material.metallic = 0.45;
                torso.material.roughness = 0.35;
            }
            out.push(torso);
            let head = up(0.0, 1.17 + gait * 0.35, 0.0);
            out.push(Capsule::new(head, head, 0.115 * s, color, emission));
            let leg_l = Capsule::new(
                up(-0.09, 0.44, 0.0),
                up(-0.11, 0.05 + gait, 0.0),
                0.075 * s,
                [color[0] * 0.72, color[1] * 0.72, color[2] * 0.72],
                emission * 0.25,
            );
            let leg_r = Capsule::new(
                up(0.09, 0.44, 0.0),
                up(0.11, 0.05 - gait, 0.0),
                0.075 * s,
                [color[0] * 0.72, color[1] * 0.72, color[2] * 0.72],
                emission * 0.25,
            );
            out.push(leg_l);
            out.push(leg_r);
            let arm_l = Capsule::new(
                up(-0.20, 0.95, 0.0),
                up(-0.27, 0.62 - gait * 0.6, 0.04),
                0.06 * s,
                color,
                emission * 0.4,
            );
            let arm_r = Capsule::new(
                up(0.20, 0.95, 0.0),
                up(0.27, 0.62 + gait * 0.6, 0.04),
                0.06 * s,
                color,
                emission * 0.4,
            );
            out.push(arm_l);
            out.push(arm_r);
            match form_code {
                0 => {
                    let mut spear = Capsule::new(
                        up(0.25, 0.52, 0.04),
                        up(0.28, 1.58, 0.16),
                        0.032 * s,
                        [0.36, 0.26, 0.16],
                        0.0,
                    );
                    spear.material.metallic = 0.5;
                    out.push(spear);
                }
                1 => {
                    let mut maul = Capsule::new(
                        up(0.22, 0.52, 0.18),
                        up(0.30, 1.06, 0.34),
                        0.065 * s,
                        [0.30, 0.31, 0.35],
                        emission * 0.4,
                    );
                    maul.material.metallic = 0.7;
                    maul.material.roughness = 0.35;
                    out.push(maul);
                }
                2 => {
                    let mut staff = Capsule::new(
                        up(0.26, 0.08, 0.02),
                        up(0.26, 1.32, 0.06),
                        0.032 * s,
                        [0.28, 0.22, 0.14],
                        0.0,
                    );
                    staff.material.pattern = 0;
                    out.push(staff);
                    let orb = up(0.26, 1.40, 0.08);
                    out.push(Capsule::new(orb, orb, 0.09 * s, [0.35, 0.95, 0.55], 0.9));
                }
                _ => {}
            }
        } else if process.form == FORM_LOOM {
            let r = extent[0].max(0.12);
            let emission = process.emission * state.alpha;
            out.push(Capsule::new(p, p, r, [1.0, 0.72, 0.42], emission));
        }
    }
    out
}

/// Dynamic capsules for the current game state through the process projection.
pub fn dynamic_capsules(game: &Match) -> Vec<Capsule> {
    process_set(game)
        .map(|set| capsules_from_processes(&set))
        .unwrap_or_default()
}

/// Build the GPU fracture-wave debris section from the authoritative
/// `MatterField3D` bodies (poses) and the material palette's cleavage laws.
pub fn fracture_section(game: &Match, material_slots: &[usize]) -> Option<GpuFractureSection> {
    if game.bodies.is_empty() || game.debris_meta.len() < game.bodies.len() {
        return None;
    }
    let laws: Vec<FractureLawGpu> = MaterialKind::ALL
        .iter()
        .map(|kind| FractureLawGpu::from_material(&kind.section()))
        .collect();
    let waves: Vec<WaveSeedGpu> = if game.fracture_waves.is_empty() {
        vec![WaveSeedGpu {
            origin_energy: [0.0, game.world.ground_y, 0.0, 17.0],
            dir_t0: [0.0, 0.0, 1.0, 0.0],
            material_seed: [0.0, 0.0, 0.0, 0.0],
            params: [9.2, 9.81, game.world.ground_y, 0.0],
        }]
    } else {
        game.fracture_waves
            .iter()
            .map(|wave| WaveSeedGpu {
                origin_energy: [wave.origin[0], wave.origin[1], wave.origin[2], 17.0],
                dir_t0: [wave.direction[0], wave.direction[1], wave.direction[2], wave.t0],
                material_seed: [0.0, f32::from_bits(wave.seed), 0.0, 0.0],
                params: [wave.speed, 9.81, game.world.ground_y, 0.0],
            })
            .collect()
    };
    let clock_t = game.tick as f32 * game.dt;
    let max_wave = waves.len().saturating_sub(1) as u32;
    let mut shards = Vec::with_capacity(game.bodies.len());
    let mut poses = Vec::with_capacity(game.bodies.len());
    let mut active = false;
    for (index, body) in game.bodies.iter().enumerate() {
        let meta = &game.debris_meta[index];
        let kind = meta.kind;
        let slot = material_slots.get(kind.index()).copied().unwrap_or(0);
        let encoded = -2.0 - slot as f32;
        let law_index = kind.index() as f32;
        let wave_index = meta.wave_index.min(max_wave) as f32;
        let age_s = game.tick.saturating_sub(meta.spawn_tick) as f32 * game.dt;
        let moving = !body.sleeping;
        active |= moving;
        let emission = if moving {
            (0.14 * (1.0 - age_s * 2.8).clamp(0.0, 1.0)).max(0.0)
        } else {
            -1.0
        };
        // Wall-facing material faces follow the shard's thin axis (plane code
        // 0 = thin Z, 1 = thin X), so rest-anchored patterns stay on the big
        // exterior faces instead of turning into fresh-cut salmon slabs.
        let thin_x = body.half[0] < body.half[2] && body.half[0] < body.half[1] * 0.5;
        let plane_code = if thin_x { 1.0 } else { 0.0 };
        shards.push(ShardTemplateGpu {
            rest: [
                meta.spawn_center[0],
                meta.spawn_center[1],
                meta.spawn_center[2],
                game.world.ground_y,
            ],
            half: [body.half[0], body.half[1], body.half[2], plane_code],
            params: [encoded, f32::from_bits(meta.seed), wave_index, law_index],
            albedo: [meta.albedo[0], meta.albedo[1], meta.albedo[2], 0.0],
        });
        poses.push(ShardPoseGpu {
            pos_emission: [body.pos[0], body.pos[1], body.pos[2], emission],
            quat: body.quat,
        });
    }
    Some(GpuFractureSection {
        waves,
        shards,
        laws,
        poses,
        clock_t,
        active,
        generation: game.bodies.len() as u64 + 1,
    })
}

/// Default establishing camera: both keeps and the bridge in one view.
pub fn establishing_camera(world: &World) -> RoomCamera {
    let position = [0.0, world.ground_y + 9.5, world.bounds_min[2] + 1.5];
    let target = [0.0, world.ground_y + 2.2, 0.0];
    camera_looking_at(position, target, 54.0)
}

/// Build a camera from a position and look-at point.
pub fn camera_looking_at(position: [f32; 3], target: [f32; 3], fov_deg: f32) -> RoomCamera {
    let d = [
        target[0] - position[0],
        target[1] - position[1],
        target[2] - position[2],
    ];
    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1.0e-6);
    let f = [d[0] / len, d[1] / len, d[2] / len];
    let yaw = f[0].atan2(f[2]);
    let pitch = f[1].clamp(-1.0, 1.0).asin();
    RoomCamera {
        position,
        yaw,
        pitch,
        fov_deg,
    }
}

/// Deterministic valley surround: exact `ground_y` inside the playable valley
/// bounds so units and debris rest on a flat datum, rolling hills beyond the
/// bounds that rise into a soft horizon behind the keeps.
fn valley_height(x: f32, z: f32, ground_y: f32) -> f32 {
    let r = x.abs().max(z.abs());
    if r <= 24.5 {
        return ground_y;
    }
    let t = ((r - 24.5) / 52.0).clamp(0.0, 1.0);
    let s = t * t * (3.0 - 2.0 * t);
    let hills = 3.4
        + 2.3 * (x * 0.047 + 0.8).sin()
        + 1.9 * (z * 0.055 + 1.7).sin()
        + 1.2 * ((x + z) * 0.081).sin();
    let lift = s * hills.max(0.0) + t * 5.2;
    ground_y + lift
}

fn valley_layer(
    min: [f32; 3],
    max: [f32; 3],
    ground_y: f32,
    albedo: [f32; 3],
    roughness: f32,
) -> TerrainLayer {
    let [nx, nz] = TERRAIN_DIMS;
    let mut heights = vec![ground_y; nx * nz];
    for j in 0..nz {
        let z = min[2] + (j as f32 / (nz - 1) as f32) * (max[2] - min[2]);
        for i in 0..nx {
            let x = min[0] + (i as f32 / (nx - 1) as f32) * (max[0] - min[0]);
            heights[j * nx + i] = valley_height(x, z, ground_y);
        }
    }
    TerrainLayer {
        min,
        max,
        dims: TERRAIN_DIMS,
        heights,
        albedo,
        roughness,
    }
}

fn valley_terrain(ground_y: f32) -> Terrain {
    Terrain {
        far: valley_layer(
            [-150.0, -3.0, -150.0],
            [150.0, 18.0, 150.0],
            ground_y,
            [0.15, 0.25, 0.11],
            0.90,
        ),
        near: Some(valley_layer(
            [-52.0, -2.5, -52.0],
            [52.0, 14.0, 52.0],
            ground_y,
            [0.16, 0.27, 0.11],
            0.88,
        )),
    }
}

/// The first viewport projection of the game state through the engine renderer.
pub fn build_scene(game: &Match, camera: RoomCamera) -> RoomScene {
    let world = &game.world;
    let mut panels = Vec::new();
    for member in &world.members {
        if let Some(owner) = member.owner {
            if game.castle(owner).collapsed {
                continue;
            }
        }
        if game
            .voids
            .iter()
            .any(|&v| aabb_intersects((member.min, member.max), v))
        {
            continue;
        }
        panels.push(Panel {
            min: member.min,
            max: member.max,
            material: member.material,
            sample: None,
            solid: true,
        });
    }

    let mut lights = Vec::new();
    for faction in [Faction::Amber, Faction::Cobalt] {
        let castle = game.castle(faction);
        if castle.defeated {
            continue;
        }
        let Some(seed) = world.castle(faction) else {
            continue;
        };
        let loom_member = &world.members[seed.members.loom];
        let c = loom_member.center();
        lights.push(RoomLight {
            position: [c[0], loom_member.max[1] + 0.35, c[2]],
            color: [1.0, 0.72, 0.42],
            intensity: 22.0,
            radius: 0.22,
            direction: [0.0, 0.0, 0.0],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: true,
            caustics: false,
            room: 0,
        });
    }

    // Units and debris are one dynamic projection: unit actors through the
    // ProcessSet capsule carrier, debris through the GPU fracture section
    // authored per frame from the one MatterField3D bodies.
    let capsules = dynamic_capsules(game);

    RoomScene {
        residual: None,
        observed: None,
        camera,
        room_min: world.bounds_min,
        room_max: world.bounds_max,
        lights,
        panels,
        optics: None,
        scatter: None,
        local_scatter: None,
        field_charts: Vec::new(),
        options: RoomOptions {
            no_shell: true,
            sky_emitter: true,
            gi_moment: true,
            gi_threshold: 0.006,
            exposure: 0.95,
            field_gain: 1.02,
            bloom: true,
            ..RoomOptions::default()
        },
        spheres: Vec::new(),
        capsules,
        side_room: None,
        portal: None,
        sectors: Vec::new(),
        portals: Vec::new(),
        sky: Some(Sky {
            // Late-afternoon sun from the camera side: warm front light on the
            // south faces with long shadows behind the keeps and a cloud veil
            // through the one moment/grade-1 field path.
            sun_direction: [0.15, 0.44, -0.88],
            sun_color: [1.0, 0.74, 0.46],
            sun_intensity: 2.55,
            horizon_color: [0.60, 0.44, 0.33],
            zenith_color: [0.10, 0.22, 0.50],
            ground_color: [0.16, 0.18, 0.12],
            haze: 0.004,
            radiance_scale: 1.0,
        }),
        terrain: Some(valley_terrain(world.ground_y)),
        page_snapshot: None,
    }
}

/// A scene and its observed-geometry complex, ready for `update_with_frame`.
pub struct PreparedView {
    pub scene: RoomScene,
    pub complex: FieldComplex,
    /// Synthetic material slot per `MaterialKind::ALL` entry, for debris shards.
    pub material_slots: Vec<usize>,
}

/// Build the game projection and the one observed complex for it.
pub fn prepare_view(game: &Match, camera: RoomCamera) -> Result<PreparedView, String> {
    let mut scene = build_scene(game, camera);
    scene.validate()?;
    let mut complex = FieldComplex::from_scene_sections(&scene, 16.0, 12, [24, 10, 30])?;
    let mut material_slots = Vec::with_capacity(MaterialKind::ALL.len());
    for kind in MaterialKind::ALL {
        material_slots.push(
            complex.push_synthetic_material(SyntheticMaterial::from_section(&kind.section())),
        );
    }
    for _ in 0..4 {
        complex.update(camera.position, camera.forward(), 64.0);
    }
    let mut level_frame = complex.prepare_at(camera.position, None);
    let capsules = dynamic_capsules(game);
    complex.set_dynamic(&mut level_frame, &capsules);
    level_frame.field.gpu_fracture = fracture_section(game, &material_slots);
    level_frame.field.set_lights(&scene.lights, camera.position);
    let observed = complex.observed_geometry_pages(&level_frame);
    scene.observed = Some(observed);
    scene.panels.clear();
    scene.capsules.clear();
    scene.spheres.clear();
    scene.page_snapshot = None;
    Ok(PreparedView {
        scene,
        complex,
        material_slots,
    })
}

fn ray_aabb(origin: [f32; 3], dir: [f32; 3], min: [f32; 3], max: [f32; 3]) -> Option<f32> {
    let mut tmin = 0.0f32;
    let mut tmax = f32::INFINITY;
    for axis in 0..3 {
        if dir[axis].abs() < 1.0e-6 {
            if origin[axis] < min[axis] || origin[axis] > max[axis] {
                return None;
            }
            continue;
        }
        let inv = 1.0 / dir[axis];
        let mut t0 = (min[axis] - origin[axis]) * inv;
        let mut t1 = (max[axis] - origin[axis]) * inv;
        if t0 > t1 {
            std::mem::swap(&mut t0, &mut t1);
        }
        tmin = tmin.max(t0);
        tmax = tmax.min(t1);
        if tmin > tmax {
            return None;
        }
    }
    (tmax > 0.0).then_some(tmin.max(0.0))
}

/// Where the camera ray lands: the first solid member or the ground plane.
pub fn aim_point(game: &Match, camera: RoomCamera) -> [f32; 3] {
    let o = camera.position;
    let d = camera.forward();
    let mut best: Option<f32> = None;
    for member in &game.world.members {
        if member
            .owner
            .is_some_and(|faction| game.castle(faction).collapsed)
        {
            continue;
        }
        if let Some(t) = ray_aabb(o, d, member.min, member.max) {
            if t > 0.12 && best.is_none_or(|bt| t < bt) {
                best = Some(t);
            }
        }
    }
    let t = if let Some(t) = best {
        t
    } else if d[1] < -1.0e-4 {
        let t = (game.world.ground_y - o[1]) / d[1];
        t.max(1.0)
    } else {
        20.0
    };
    [o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t]
}

/// The player's two simple tools: `Strike` and `Mend`, both aimed by the
/// camera ray and both expressed as the same `Command` a script uses.
pub fn aim_strike(game: &Match, camera: RoomCamera) -> Command {
    Command::Strike {
        at: aim_point(game, camera),
        radius: 0.7,
    }
}

/// Mend fills a cut around the aim point through `Command::Reinforce`.
pub fn aim_reinforce(game: &Match, camera: RoomCamera) -> Command {
    let at = aim_point(game, camera);
    let radius = 1.5;
    Command::Reinforce {
        min: [at[0] - radius, at[1] - radius, at[2] - radius],
        max: [at[0] + radius, at[1] + radius, at[2] + radius],
        material: MaterialKind::Stone,
    }
}

fn headless_device() -> Result<(wgpu::Device, wgpu::Queue), String> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: None,
        force_fallback_adapter: false,
        apply_limit_buckets: false,
    }))
    .map_err(|error| format!("no GPU adapter: {error}"))?;
    let limits = adapter.limits();
    let mut features = wgpu::Features::empty();
    if adapter.features().contains(wgpu::Features::PIPELINE_CACHE) {
        features |= wgpu::Features::PIPELINE_CACHE;
    }
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("zogcraft headless view"),
        required_features: features,
        required_limits: limits,
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::Performance,
        trace: wgpu::Trace::Off,
    }))
    .map_err(|error| format!("no GPU device: {error}"))
}

/// Render one still of the game state through `RoomRenderer` to a PNG path.
pub fn render_still(
    game: &Match,
    camera: RoomCamera,
    width: u32,
    height: u32,
    path: &std::path::Path,
) -> Result<RenderReport, String> {
    let mut prepared = prepare_view(game, camera)?;
    let (device, queue) = headless_device()?;
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut renderer = RoomRenderer::new_sparse(
        &device,
        &queue,
        format,
        [24, 10, 30],
        [16, 8, 16],
        [24, 12, 24],
        [32, 32, 32],
    )?;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("zogcraft still"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let capsules = dynamic_capsules(game);
    let mut level_frame = prepared.complex.prepare_at(camera.position, None);
    prepared.complex.set_dynamic(&mut level_frame, &capsules);
    level_frame.field.gpu_fracture = fracture_section(game, &prepared.material_slots);
    level_frame.field.set_lights(&prepared.scene.lights, camera.position);
    renderer.update_with_frame(&queue, &prepared.scene, &level_frame.field)?;
    let report = renderer.render(&device, &queue, &view, width, height, &prepared.scene)?;

    let padded = (width * 4).div_ceil(256) * 256;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("zogcraft readback"),
        size: u64::from(padded * height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("zogcraft copy"),
    });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    queue.submit(Some(encoder.finish()));
    let slice = readback.slice(..);
    slice.map_async(wgpu::MapMode::Read, |_| {});
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|error| format!("GPU poll failed: {error}"))?;
    let mapped = slice
        .get_mapped_range()
        .map_err(|error| format!("GPU map failed: {error}"))?;
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for row in 0..height as usize {
        let start = row * padded as usize;
        rgba.extend_from_slice(&mapped[start..start + (width * 4) as usize]);
    }
    drop(mapped);
    readback.unmap();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("create {}: {e}", parent.display()))?;
    }
    image::save_buffer(path, &rgba, width, height, image::ColorType::Rgba8)
        .map_err(|e| format!("save {}: {e}", path.display()))?;
    Ok(report)
}

/// Reusable offscreen view target for repeated frame measurements.
pub struct ViewBench {
    prepared: PreparedView,
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: RoomRenderer,
    _texture: wgpu::Texture,
    view: wgpu::TextureView,
    width: u32,
    height: u32,
    capsules: Vec<Capsule>,
    fracture: Option<GpuFractureSection>,
}

impl ViewBench {
    pub fn new(game: &Match, camera: RoomCamera, width: u32, height: u32) -> Result<Self, String> {
        let prepared = prepare_view(game, camera)?;
        let capsules = dynamic_capsules(game);
        let fracture = fracture_section(game, &prepared.material_slots);
        let (device, queue) = headless_device()?;
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let renderer = RoomRenderer::new_sparse(
            &device,
            &queue,
            format,
            [24, 10, 30],
            [16, 8, 16],
            [24, 12, 24],
            [32, 32, 32],
        )?;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("zogcraft bench"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Ok(Self {
            prepared,
            device,
            queue,
            renderer,
            _texture: texture,
            view,
            width,
            height,
            capsules,
            fracture,
        })
    }

    pub fn render(&mut self, camera: RoomCamera) -> Result<RenderReport, String> {
        self.prepared.scene.camera = camera;
        let mut level_frame = self.prepared.complex.prepare_at(camera.position, None);
        self.prepared
            .complex
            .set_dynamic(&mut level_frame, &self.capsules);
        level_frame.field.gpu_fracture = self.fracture.clone();
        level_frame
            .field
            .set_lights(&self.prepared.scene.lights, camera.position);
        self.renderer
            .update_with_frame(&self.queue, &self.prepared.scene, &level_frame.field)?;
        self.renderer.render(
            &self.device,
            &self.queue,
            &self.view,
            self.width,
            self.height,
            &self.prepared.scene,
        )
    }
}

/// Smooth deterministic camera path for the living-war showcase: valley
/// approach → Amber keep front (earth/ornaments) → bridge and Cobalt keep →
/// collapse tableau pull-back.
pub fn showcase_camera(world: &World, u: f32) -> RoomCamera {
    let t = u.clamp(0.0, 1.0);
    let keys: [(f32, [f32; 3], [f32; 3], f32); 8] = [
        (0.00, [1.0, 6.5, -21.5], [-1.0, 2.4, 0.0], 52.0),
        (0.14, [-3.8, 4.6, -10.5], [-13.0, 2.8, 0.0], 48.0),
        (0.28, [0.5, 4.2, -11.0], [3.0, 1.8, -0.5], 52.0),
        (0.42, [6.2, 4.4, -9.6], [13.2, 2.6, 0.0], 46.0),
        (0.56, [2.0, 5.4, -12.5], [5.0, 2.0, 0.0], 50.0),
        (0.70, [5.5, 4.6, -9.0], [13.0, 1.6, 0.0], 50.0),
        (0.84, [0.5, 6.8, -15.0], [2.0, 1.3, 0.0], 52.0),
        (1.00, [0.0, 8.2, -20.0], [0.0, 1.5, 0.0], 50.0),
    ];
    let smooth = |x: f32| {
        let x = x.clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    };
    let lerp3 = |a: [f32; 3], b: [f32; 3], k: f32| {
        [
            a[0] + (b[0] - a[0]) * k,
            a[1] + (b[1] - a[1]) * k,
            a[2] + (b[2] - a[2]) * k,
        ]
    };
    let mut pos = keys[0].1;
    let mut look = keys[0].2;
    let mut fov = keys[0].3;
    for pair in keys.windows(2) {
        let (u0, p0, l0, f0) = pair[0];
        let (u1, p1, l1, f1) = pair[1];
        if t >= u0 && t <= u1 {
            let k = smooth((t - u0) / (u1 - u0).max(1.0e-6));
            pos = lerp3(p0, p1, k);
            look = lerp3(l0, l1, k);
            fov = f0 + (f1 - f0) * k;
            break;
        }
    }
    pos[1] = pos[1].max(world.ground_y + 0.4);
    camera_looking_at(pos, look, fov)
}

/// Reusable offscreen video renderer over the one field: rebuilds the static
/// observed complex only when the world revision changes, then prepares each
/// frame with live ProcessSet capsules and the GPU fracture section.
pub struct VideoView {
    prepared: PreparedView,
    last_revision: u64,
    last_layer_key: u64,
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: RoomRenderer,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    readback: wgpu::Buffer,
    width: u32,
    height: u32,
    padded: u32,
}

impl VideoView {
    pub fn new(game: &Match, camera: RoomCamera, width: u32, height: u32) -> Result<Self, String> {
        let prepared = prepare_view(game, camera)?;
        let (device, queue) = headless_device()?;
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let renderer = RoomRenderer::new_sparse(
            &device,
            &queue,
            format,
            [24, 10, 30],
            [16, 8, 16],
            [24, 12, 24],
            [32, 32, 32],
        )?;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("zogcraft video"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let padded = (width * 4).div_ceil(256) * 256;
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("zogcraft video readback"),
            size: u64::from(padded * height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Ok(Self {
            prepared,
            last_revision: game.world_revision,
            last_layer_key: 0,
            device,
            queue,
            renderer,
            texture,
            view,
            readback,
            width,
            height,
            padded,
        })
    }

    pub fn render_frame(
        &mut self,
        game: &Match,
        camera: RoomCamera,
        layers: Option<&[PresentationRecord]>,
        layer_key: u64,
    ) -> Result<Vec<u8>, String> {
        if game.world_revision != self.last_revision {
            self.last_revision = game.world_revision;
            self.prepared = prepare_view(game, camera)?;
        }
        self.prepared.scene.camera = camera;
        let capsules = dynamic_capsules(game);
        let mut level_frame = self.prepared.complex.prepare_at(camera.position, None);
        self.prepared
            .complex
            .set_dynamic(&mut level_frame, &capsules);
        level_frame.field.gpu_fracture =
            fracture_section(game, &self.prepared.material_slots);
        level_frame
            .field
            .set_lights(&self.prepared.scene.lights, camera.position);
        self.renderer
            .update_with_frame(&self.queue, &self.prepared.scene, &level_frame.field)?;
        if let Some(layers) = layers
            && layer_key != self.last_layer_key
        {
            self.renderer.set_presentation(
                &self.device,
                &self.queue,
                PresentationUpload {
                    billboards: None,
                    screen_layers: Some(layers),
                    process_metadata: None,
                },
            )?;
            self.last_layer_key = layer_key;
        }
        self.renderer.render(
            &self.device,
            &self.queue,
            &self.view,
            self.width,
            self.height,
            &self.prepared.scene,
        )?;
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("zogcraft video copy"),
            });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &self.readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.padded),
                    rows_per_image: Some(self.height),
                },
            },
            wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit(Some(encoder.finish()));
        let slice = self.readback.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("GPU poll failed: {error}"))?;
        let mapped = slice
            .get_mapped_range()
            .map_err(|error| format!("GPU map failed: {error}"))?;
        let mut rgba = Vec::with_capacity((self.width * self.height * 4) as usize);
        for row in 0..self.height as usize {
            let start = row * self.padded as usize;
            rgba.extend_from_slice(&mapped[start..start + (self.width * 4) as usize]);
        }
        drop(mapped);
        self.readback.unmap();
        Ok(rgba)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::seed::tests::two_keeps_seed;
    use crate::sim::{Script, ScheduledCommand, SCRIPT_SCHEMA, run_script};

    #[test]
    fn authored_scene_validates_and_has_both_keeps() {
        let game = Match::new(two_keeps_seed()).unwrap();
        let camera = establishing_camera(&game.world);
        let scene = build_scene(&game, camera);
        scene.validate().expect("first viewport scene validates");
        // World members only; the ground is the valley terrain heightfield.
        assert_eq!(scene.panels.len(), game.world.members.len());
        assert!(scene.terrain.is_some(), "valley terrain carries the ground");
        assert_eq!(scene.lights.len(), 2);
        assert!(scene.sky.is_some());
        assert!(
            scene.capsules.len() >= game.units.len() * 6,
            "each unit projects a humanoid capsule set: {} capsules for {} units",
            scene.capsules.len(),
            game.units.len()
        );
        assert!(scene.capsules.len() > game.units.len() * 6, "loom orbs project too");
    }

    #[test]
    fn fracture_section_projects_authoritative_matter_bodies_and_process_set_validates() {
        let seed = two_keeps_seed();
        let mut game = Match::new_with_rules(seed, crate::sim::MatchRules::war()).unwrap();
        let camera = establishing_camera(&game.world);
        let set = crate::process::process_set(&game).expect("process set");
        assert_eq!(set.processes.len(), game.units.len() + 2);
        let prepared = prepare_view(&game, camera).expect("prepared view");
        assert_eq!(prepared.material_slots.len(), MaterialKind::ALL.len());
        assert!(fracture_section(&game, &prepared.material_slots).is_none());

        // Cut the Amber keep footing: whole-collapse bodies spawn.
        game.apply_command(&Command::Cut {
            min: [-17.2, 0.0, 1.4],
            max: [-11.0, 2.0, 3.1],
        });
        assert!(!game.bodies.is_empty(), "collapse spawns debris bodies");
        let section = fracture_section(&game, &prepared.material_slots)
            .expect("fracture section for collapse bodies");
        assert_eq!(section.shards.len(), game.bodies.len());
        assert_eq!(section.poses.len(), game.bodies.len());
        assert_eq!(section.laws.len(), MaterialKind::ALL.len());
        assert!(section.active);
        // Every shard indexes a distinct synthetic material slot encoding.
        let encoded = section.shards[0].params[0];
        assert!(encoded <= -2.0);
        assert_eq!(
            ((-encoded - 2.0) as usize),
            prepared.material_slots[0]
        );
    }

    #[test]
    fn aim_mend_emits_the_reinforce_command() {
        let game = Match::new(two_keeps_seed()).unwrap();
        let camera = establishing_camera(&game.world);
        let mend = aim_reinforce(&game, camera);
        assert!(matches!(mend, crate::sim::Command::Reinforce { .. }));
        assert_ne!(aim_point(&game, camera)[0], f32::NAN);
    }

    #[test]
    fn aim_strike_projects_a_command_that_matches_script_replay() {
        let seed = two_keeps_seed();
        let mut game = Match::new(seed.clone()).unwrap();
        let camera = establishing_camera(&game.world);
        let command = aim_strike(&game, camera);
        assert!(matches!(command, crate::sim::Command::Strike { .. }));
        game.step(&[command.clone()]);
        let tool_events = game.events.clone();
        let tool_digest = game.state_digest();

        let script = Script {
            schema: SCRIPT_SCHEMA.to_string(),
            commands: vec![ScheduledCommand {
                at_tick: 0,
                command,
            }],
        };
        let manifest = run_script(seed, &script, 1).unwrap();
        assert_eq!(manifest.events, tool_events, "tool and script share one ledger");
        assert_eq!(manifest.replay.final_digest, tool_digest);
    }
}
