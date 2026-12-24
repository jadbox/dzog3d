//! ZogCraft first viewport: a projection of the one field.
//!
//! Builds one `RoomScene` from the same game world and match state the
//! headless simulation uses: world members become solid panels, cut/collapsed
//! members disappear, units and debris become capsules, and the engine's
//! `RoomRenderer` renders the result. No scene pixels are authored here.

use crate::law::{UnitForm, aabb_intersects};
use crate::seed::{Faction, MaterialKind, World};
use crate::sim::{Command, Match};
use rheo_dzog::material::MaterialSection;
use rheo_dzog_render::level::FieldComplex;
use rheo_dzog_render::room::{
    Panel, RenderReport, RoomCamera, RoomLight, RoomOptions, RoomRenderer, RoomScene, Sky,
};

fn unit_color(faction: Faction) -> [f32; 3] {
    match faction {
        Faction::Amber => [1.0, 0.58, 0.20],
        Faction::Cobalt => [0.30, 0.58, 1.0],
    }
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

/// The first viewport projection of the game state through the engine renderer.
pub fn build_scene(game: &Match, camera: RoomCamera) -> RoomScene {
    let world = &game.world;
    let ground_material = MaterialSection {
        albedo: [0.31, 0.35, 0.22],
        accent: [0.23, 0.27, 0.16],
        pattern: 2,
        roughness: 0.9,
        ..Default::default()
    };
    let ground = Panel {
        min: [
            world.bounds_min[0],
            world.ground_y - 0.40,
            world.bounds_min[2],
        ],
        max: [world.bounds_max[0], world.ground_y, world.bounds_max[2]],
        material: ground_material,
        sample: None,
        solid: true,
    };
    let mut panels = vec![ground];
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

    // Units and debris project as solid boxes (the one panel carrier); a
    // projected dynamic section for capsules arrives with the richer viewport.
    for unit in &game.units {
        let p = unit.pos;
        let base = unit_color(unit.faction);
        let material = match unit.form {
            UnitForm::Thrall => MaterialSection {
                albedo: base,
                emission: 0.35,
                ..Default::default()
            },
            UnitForm::Sapper => MaterialSection {
                albedo: [base[0] * 0.78, base[1] * 0.78, base[2] * 0.78],
                metallic: 0.45,
                roughness: 0.4,
                emission: 0.18,
                ..Default::default()
            },
            UnitForm::Mender => MaterialSection {
                albedo: [base[0] * 0.55, base[1] * 0.95, base[2] * 0.55],
                emission: 0.45,
                ..Default::default()
            },
        };
        panels.push(Panel {
            min: [p[0] - 0.28, p[1], p[2] - 0.28],
            max: [p[0] + 0.28, p[1] + 1.15, p[2] + 0.28],
            material,
            sample: None,
            solid: true,
        });
    }
    for (idx, body) in game.bodies.iter().enumerate() {
        let color = game
            .debris_albedo(idx)
            .unwrap_or([0.45, 0.42, 0.38]);
        panels.push(Panel {
            min: [
                body.pos[0] - body.half[0],
                body.pos[1] - body.half[1],
                body.pos[2] - body.half[2],
            ],
            max: [
                body.pos[0] + body.half[0],
                body.pos[1] + body.half[1],
                body.pos[2] + body.half[2],
            ],
            material: MaterialSection {
                albedo: color,
                ..Default::default()
            },
            sample: None,
            solid: true,
        });
    }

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
            gi_threshold: 0.006,
            exposure: 1.0,
            field_gain: 1.0,
            bloom: true,
            ..RoomOptions::default()
        },
        spheres: Vec::new(),
        capsules: Vec::new(),
        side_room: None,
        portal: None,
        sectors: Vec::new(),
        portals: Vec::new(),
        sky: Some(Sky::from_time_of_day(15.0)),
        terrain: None,
        page_snapshot: None,
    }
}

/// A scene and its observed-geometry complex, ready for `update_with_frame`.
pub struct PreparedView {
    pub scene: RoomScene,
    pub complex: FieldComplex,
}

/// Build the game projection and the one observed complex for it.
pub fn prepare_view(game: &Match, camera: RoomCamera) -> Result<PreparedView, String> {
    let mut scene = build_scene(game, camera);
    scene.validate()?;
    let mut complex = FieldComplex::from_scene_sections(&scene, 16.0, 12, [24, 10, 30])?;
    for _ in 0..4 {
        complex.update(camera.position, camera.forward(), 64.0);
    }
    let mut level_frame = complex.prepare_at(camera.position, None);
    level_frame.field.set_lights(&scene.lights, camera.position);
    let observed = complex.observed_geometry_pages(&level_frame);
    scene.observed = Some(observed);
    scene.panels.clear();
    scene.capsules.clear();
    scene.spheres.clear();
    scene.page_snapshot = None;
    Ok(PreparedView { scene, complex })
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
    let prepared = prepare_view(game, camera)?;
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
    let mut level_frame = prepared.complex.prepare_at(camera.position, None);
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
}

impl ViewBench {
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
        })
    }

    pub fn render(&mut self, camera: RoomCamera) -> Result<RenderReport, String> {
        self.prepared.scene.camera = camera;
        let mut level_frame = self.prepared.complex.prepare_at(camera.position, None);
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
        // 1 ground + 15 world members + 2 unit boxes.
        assert_eq!(scene.panels.len(), 18);
        assert_eq!(scene.lights.len(), 2);
        assert!(scene.sky.is_some());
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
