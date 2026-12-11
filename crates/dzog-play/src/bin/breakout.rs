//! Breakout as a Bevy window over the dzog field renderer.
//!
//! `cargo run -p dzog-play --bin rheo-breakout`
//! `cargo run -p dzog-play --bin rheo-breakout -- --bot --capture out/breakout_bevy.png`
//!
//! The game law lives in `rheo_dzog::breakout`; `rheo_dzog_render` owns the GI,
//! lighting, scatter, and shading. Bevy owns the window, input, HUD, and the
//! RGBA presentation. There is no second renderer.

use std::time::Instant;

use bevy::asset::RenderAssetUsages;
use bevy::image::ImageSampler;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::window::{PresentMode, WindowPlugin};
use rheo_dzog::breakout::{
    BRICK_COLS, Breakout, DT, PADDLE_W, PADDLE_Y, PaddleInput, Phase, WORLD_H, WORLD_W, bot_input,
};
use rheo_dzog::volumetric::ParticipatingMedium;
use rheo_dzog_render::field_scene::{FieldView, ViewSet};
use rheo_dzog_render::level::FieldComplex;
use rheo_dzog_render::room::{
    Capsule, FieldChart, Panel, PanelKind, PhysicalMaterial, RenderReport, RoomCamera, RoomLight,
    RoomOptions, RoomRenderer, RoomScene, Sphere,
};

const WIDTH: u32 = 1280;
const HEIGHT: u32 = 720;
const GI_DIMS: [usize; 3] = [24, 18, 36];
const OPTICS_DIMS: [usize; 3] = [4, 4, 4];
const SCATTER_DIMS: [usize; 3] = [32, 24, 32];
const LOCAL_DIMS: [usize; 3] = [4, 4, 4];

const ROW_COLORS: [[f32; 3]; 5] = [
    [0.15, 0.85, 1.0],
    [0.20, 1.0, 0.50],
    [1.0, 0.90, 0.20],
    [1.0, 0.50, 0.15],
    [1.0, 0.20, 0.60],
];

#[derive(Clone)]
struct Options {
    bot: bool,
    capture: Option<String>,
    record: Option<String>,
    frames: u32,
    width: u32,
    height: u32,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            bot: false,
            capture: None,
            record: None,
            frames: 0,
            width: WIDTH,
            height: HEIGHT,
        }
    }
}

#[derive(Resource)]
struct FrameImage(Handle<Image>);

#[derive(Resource)]
struct BreakoutState {
    game: Breakout,
    renderer: RoomRenderer,
    device: wgpu::Device,
    queue: wgpu::Queue,
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    readback: wgpu::Buffer,
    accumulator: f32,
    flash: f32,
    flash_pos: [f32; 2],
    trail: Vec<[f32; 2]>,
    frames: u32,
    bot: bool,
    capture: Option<String>,
    record: Option<String>,
    capture_frames: u32,
    exit_frames: Option<u32>,
    finished_frames: u32,
    width: u32,
    height: u32,
    samples: Vec<f64>,
    last_report: Option<RenderReport>,
    last_error: Option<String>,
    // `FieldComplex` holds a `RefCell` frame cache, so it is Send but not
    // Sync; the Bevy resource needs both. One mutex, no contention (the main
    // thread is the only writer).
    cached:
        std::sync::Mutex<Option<(FieldComplex, rheo_dzog_render::level::LevelFrame, RoomScene)>>,
    cached_key: Option<u64>,
}

#[derive(Component)]
struct HudText;

fn headless_device() -> Result<(wgpu::Device, wgpu::Queue), String> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: None,
        force_fallback_adapter: false,
        apply_limit_buckets: false,
    }))
    .map_err(|error| format!("no GPU adapter: {error}"))?;
    // The room renderer's content-addressed pipeline cache needs this; without
    // it every pipeline is recompiled in every process.
    let features = if adapter.features().contains(wgpu::Features::PIPELINE_CACHE) {
        wgpu::Features::PIPELINE_CACHE
    } else {
        wgpu::Features::empty()
    };
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("rheo-breakout"),
        required_features: features,
        // The room renderer needs 17 sampled textures in one stage; the
        // default limits expose 16. Ask for what the adapter actually reports.
        required_limits: adapter.limits(),
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::Performance,
        trace: wgpu::Trace::Off,
    }))
    .map_err(|error| format!("no GPU device: {error}"))
}

fn new_state(options: &Options) -> Result<BreakoutState, String> {
    let game = Breakout::new()?;
    let width = options.width;
    let height = options.height;
    let (device, queue) = headless_device()?;
    // Product path: the deferred set only; diagnostics are opt-in.
    let renderer = RoomRenderer::new_sparse(
        &device,
        &queue,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        GI_DIMS,
        OPTICS_DIMS,
        SCATTER_DIMS,
        LOCAL_DIMS,
    )?;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("rheo-breakout output"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let padded = (width * 4).div_ceil(256) * 256;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("rheo-breakout readback"),
        size: u64::from(padded * height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    Ok(BreakoutState {
        game,
        renderer,
        device,
        queue,
        texture,
        view,
        readback,
        accumulator: 0.0,
        flash: 0.0,
        flash_pos: [WORLD_W / 2.0, 5.0],
        trail: Vec::new(),
        frames: 0,
        bot: options.bot,
        capture: options.capture.clone(),
        record: options.record.clone(),
        capture_frames: if options.frames == 0 {
            300
        } else {
            options.frames
        },
        exit_frames: (options.frames > 0).then_some(options.frames),
        finished_frames: 0,
        width,
        height,
        samples: Vec::new(),
        last_report: None,
        last_error: None,
        cached: std::sync::Mutex::new(None),
        cached_key: None,
    })
}

fn world_y(y: f32) -> f32 {
    WORLD_H - y
}

fn room_scene(game: &Breakout, flash: f32, flash_pos: [f32; 2], trail: &[[f32; 2]]) -> RoomScene {
    let mut panels = Vec::with_capacity(game.bricks.len() + 1);
    for (index, brick) in game.bricks.iter().enumerate() {
        if !brick.alive {
            continue;
        }
        let color = ROW_COLORS[(index / BRICK_COLS).min(ROW_COLORS.len() - 1)];
        panels.push(Panel::new(
            [brick.min[0], world_y(brick.max[1]), 19.97],
            [brick.max[0], world_y(brick.min[1]), 20.03],
            PanelKind::Plain,
            color,
            color,
            0.0,
        ));
    }
    // Dark board behind the bricks so the field lighting reads.
    panels.push(Panel::new(
        [0.0, 0.0, 23.9],
        [WORLD_W, WORLD_H, 24.0],
        PanelKind::Plain,
        [0.04, 0.06, 0.14],
        [0.04, 0.06, 0.14],
        0.0,
    ));

    let ball = [game.ball[0], world_y(game.ball[1])];
    let paddle_center = game.paddle_x + PADDLE_W / 2.0;
    let paddle_y = world_y(PADDLE_Y);
    let mut lights = vec![
        RoomLight {
            position: [ball[0], ball[1], 19.0],
            color: [0.35, 0.82, 1.0],
            intensity: 20.0,
            radius: 0.16,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: true,
            caustics: false,
            room: 0,
        },
        RoomLight {
            position: [paddle_center, paddle_y - 0.2, 19.0],
            color: [1.0, 0.55, 0.22],
            intensity: 10.0,
            radius: 0.2,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: true,
            caustics: false,
            room: 0,
        },
        RoomLight {
            position: [WORLD_W / 2.0, 9.0, 15.0],
            color: [0.62, 0.76, 1.0],
            intensity: 40.0,
            radius: 0.4,
            direction: [0.0, 0.0, 1.0],
            outer_cos: 0.35,
            inner_cos: 0.85,
            shadows: true,
            caustics: false,
            room: 0,
        },
        RoomLight {
            position: [WORLD_W / 2.0, WORLD_H / 2.0, 10.0],
            color: [0.35, 0.48, 0.85],
            intensity: 40.0,
            radius: 0.8,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: false,
            caustics: false,
            room: 0,
        },
    ];
    let mut charts = vec![
        FieldChart {
            min: [ball[0] - 1.6, ball[1] - 1.6, 18.4],
            max: [ball[0] + 1.6, ball[1] + 1.6, 21.6],
            sources: 1,
            priority: 1.5,
            medium_density: 0.10,
            medium_radius: 0.8,
            medium_albedo: [0.9, 0.95, 1.0],
            medium_extinction: 0.0,
            medium_form: true,
            gi_albedo: [0.75; 3],
        },
        FieldChart {
            min: [game.paddle_x - 2.0, paddle_y - 1.2, 18.4],
            max: [game.paddle_x + PADDLE_W + 2.0, paddle_y + 1.2, 21.6],
            sources: 2,
            priority: 1.2,
            medium_density: 0.04,
            medium_radius: 0.8,
            medium_albedo: [1.0, 0.8, 0.6],
            medium_extinction: 0.0,
            medium_form: true,
            gi_albedo: [0.6; 3],
        },
        FieldChart {
            min: [2.0, 2.0, 18.4],
            max: [WORLD_W - 2.0, WORLD_H - 2.0, 24.0],
            sources: 12,
            priority: 0.8,
            medium_density: 0.01,
            medium_radius: 1.0,
            medium_albedo: [0.8, 0.9, 1.0],
            medium_extinction: 0.0,
            medium_form: true,
            gi_albedo: [0.6; 3],
        },
    ];
    // The trail is one tapering capsule chain, not a row of sub-pixel
    // spheres: consecutive positions are joined, so the streak stays smooth at
    // any resolution instead of breaking into blocky dots.
    let mut capsules = vec![Capsule::new(
        [game.paddle_x, paddle_y, 19.7],
        [game.paddle_x + PADDLE_W, paddle_y, 19.7],
        0.18,
        [0.2, 0.65, 1.0],
        0.0,
    )];
    for (index, pair) in trail.windows(2).enumerate() {
        let fade = (index + 1) as f32 / trail.len().max(2) as f32;
        capsules.push(Capsule::new(
            [pair[0][0], world_y(pair[0][1]), 19.45],
            [pair[1][0], world_y(pair[1][1]), 19.45],
            0.012 + 0.05 * fade,
            [0.3, 0.75, 1.0],
            if EMIT.load(std::sync::atomic::Ordering::Relaxed) {
                4.0 * fade * fade
            } else {
                0.0
            },
        ));
    }
    let mut spheres = Vec::with_capacity(2);
    spheres.push(Sphere {
        center: [ball[0], ball[1], 19.55],
        radius: 0.16,
        material: PhysicalMaterial {
            albedo: [0.75, 0.92, 1.0],
            emission: if EMIT.load(std::sync::atomic::Ordering::Relaxed) {
                4.0
            } else {
                0.0
            },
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
    if flash > 0.01 {
        let [fx, fy] = flash_pos;
        let fy = world_y(fy);
        lights.push(RoomLight {
            position: [fx, fy, 19.0],
            color: [1.0, 0.75, 0.25],
            intensity: 18.0 * flash,
            radius: 0.25,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: false,
            caustics: false,
            room: 0,
        });
        charts.push(FieldChart {
            min: [fx - 2.0, fy - 2.0, 18.0],
            max: [fx + 2.0, fy + 2.0, 22.0],
            sources: 16,
            priority: 2.0,
            medium_density: 0.12,
            medium_radius: 1.0,
            medium_albedo: [1.0, 0.8, 0.4],
            medium_extinction: 0.0,
            medium_form: true,
            gi_albedo: [0.6; 3],
        });
        spheres.push(Sphere {
            center: [fx, fy, 19.4],
            radius: 0.22,
            material: PhysicalMaterial {
                albedo: [1.0, 0.75, 0.25],
                emission: 8.0 * flash,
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
    RoomScene {
        residual: None,
        observed: None,
        camera: RoomCamera {
            position: [WORLD_W / 2.0, WORLD_H / 2.0, 7.0],
            yaw: 0.0,
            pitch: 0.0,
            fov_deg: 50.0,
        },
        room_min: [0.0, 0.0, 0.0],
        room_max: [WORLD_W, WORLD_H, 24.0],
        lights,
        panels,
        optics: None,
        scatter: Some(ParticipatingMedium {
            density: 0.012,
            albedo: [0.8, 0.9, 1.0],
        }),
        local_scatter: None,
        field_charts: charts,
        options: RoomOptions {
            gi_albedo: 0.7,
            gi_threshold: 0.002,
            fxaa: true,
            ..RoomOptions::default()
        },
        spheres,
        capsules,
        side_room: None,
        portal: None,
        sectors: vec![([0.0, 0.0, 0.0], [WORLD_W, WORLD_H, 24.0])],
        portals: Vec::new(),
        sky: None,
        terrain: None,
        page_snapshot: None,
    }
}

fn static_geometry_hash(scene: &RoomScene) -> u64 {
    let mut hash = 1469598103934665603u64;
    let mut mix = |value: u64| {
        hash ^= value;
        hash = hash.wrapping_mul(1099511628211);
    };
    for panel in &scene.panels {
        for axis in 0..3 {
            mix(panel.min[axis].to_bits() as u64);
            mix(panel.max[axis].to_bits() as u64);
        }
    }
    // Field charts are a dynamic emitter/medium relation (the score flash
    // appears and fades). They must not rebuild the static complex; the chart
    // table is updated on the cached complex each frame.
    mix(scene.panels.len() as u64);
    hash
}

fn dynamic_capsules(scene: &RoomScene) -> Vec<Capsule> {
    let mut capsules = scene.capsules.clone();
    for sphere in &scene.spheres {
        capsules.push(Capsule::new(
            sphere.center,
            sphere.center,
            sphere.radius,
            sphere.material.albedo,
            sphere.material.emission,
        ));
    }
    capsules
}

fn build_complex(
    authored: &RoomScene,
) -> Result<(FieldComplex, rheo_dzog_render::level::LevelFrame, RoomScene), String> {
    // One structural complex: panels, spheres, and capsules become observed
    // sections. The scene arrays are authoring input, not a renderer registry.
    let mut complex = FieldComplex::from_scene_sections(authored, 16.0, 24, GI_DIMS)?;
    complex.update(authored.camera.position, authored.camera.forward(), 64.0);
    complex.flush();
    let level_frame = complex.prepare(authored.camera.position);
    let observed = complex.observed_geometry_pages(&level_frame);
    let mut scene = authored.clone();
    scene.observed = Some(observed);
    scene.field_charts = complex.field_charts.clone();
    scene.panels.clear();
    scene.spheres.clear();
    scene.capsules.clear();
    Ok((complex, level_frame, scene))
}

fn render_frame(state: &mut BreakoutState) -> Result<(Vec<u8>, RenderReport), String> {
    let width = state.width;
    let height = state.height;
    let phases = std::env::var("BREAKOUT_PHASES").is_ok();
    let started = Instant::now();
    let authored = room_scene(&state.game, state.flash, state.flash_pos, &state.trail);
    // The static complex is the shell and the block layout; the ball, trail,
    // flash, and paddle are one dynamic capsule section. Rebuild only when the
    // static layout changes (a brick removed, the flash chart appears).
    let key = static_geometry_hash(&authored);
    if state.cached_key != Some(key) {
        let mut static_scene = authored.clone();
        static_scene.spheres.clear();
        static_scene.capsules.clear();
        *state.cached.lock().map_err(|_| "breakout cache poisoned")? =
            Some(build_complex(&static_scene)?);
        state.cached_key = Some(key);
    }
    let dynamic = dynamic_capsules(&authored);
    let (queue, renderer) = (&state.queue, &mut state.renderer);
    let mut cached = state.cached.lock().map_err(|_| "breakout cache poisoned")?;
    let Some((complex, level_frame, scene)) = cached.as_mut() else {
        return Err("breakout cache missing".into());
    };
    scene.lights = authored.lights;
    scene.field_charts = authored.field_charts.clone();
    // Update the one chart table on the cached complex, then prepare the frame.
    // This is the same relation demo3d uses; it replaces the static rebuild
    // that the score flash used to trigger.
    complex.set_field_charts(authored.field_charts.clone());
    *level_frame = complex.prepare(authored.camera.position);
    complex.set_dynamic(level_frame, &dynamic);
    level_frame
        .field
        .set_lights(&scene.lights, scene.camera.position);
    let prepared = started.elapsed().as_secs_f64() * 1000.0;
    let upload_start = Instant::now();
    renderer.update_with_frame(queue, scene, &level_frame.field)?;
    let upload = upload_start.elapsed().as_secs_f64() * 1000.0;
    let render_start = Instant::now();
    let report = state.renderer.render(
        &state.device,
        &state.queue,
        &state.view,
        width,
        height,
        scene,
    )?;
    let render = render_start.elapsed().as_secs_f64() * 1000.0;
    if std::env::var("BREAKOUT_NO_READBACK").is_ok() {
        // Product shape: present waits for the GPU, the harness does not copy
        // 8 MB to the CPU. Black is checked by a separate short capture run.
        state
            .device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("GPU poll failed: {error}"))?;
        if phases {
            eprintln!(
                "breakout phases: prepare {prepared:.2} upload {upload:.2} render {render:.2} gpu {:.2} total {:.2}",
                render_start.elapsed().as_secs_f64() * 1000.0,
                started.elapsed().as_secs_f64() * 1000.0,
            );
        }
        return Ok((Vec::new(), report));
    }
    let read_start = Instant::now();
    let padded = (width * 4).div_ceil(256) * 256;
    let mut encoder = state
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("rheo-breakout copy"),
        });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &state.texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &state.readback,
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
    state.queue.submit(Some(encoder.finish()));
    let slice = state.readback.slice(..);
    slice.map_async(wgpu::MapMode::Read, |_| {});
    state
        .device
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
    state.readback.unmap();
    if phases {
        eprintln!(
            "breakout phases: prepare {prepared:.2} upload {upload:.2} render {render:.2} read {:.2} total {:.2}",
            read_start.elapsed().as_secs_f64() * 1000.0,
            started.elapsed().as_secs_f64() * 1000.0,
        );
    }
    Ok((rgba, report))
}

fn setup(mut commands: Commands, mut images: ResMut<Assets<Image>>, state: Res<BreakoutState>) {
    let mut image = Image::new_fill(
        Extent3d {
            width: state.width,
            height: state.height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[0, 0, 0, 255],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::linear();
    let handle = images.add(image);
    commands.insert_resource(FrameImage(handle.clone()));
    commands.spawn((Camera2d, Msaa::Off));
    commands.spawn((Sprite::from_image(handle), Transform::default()));
    commands.spawn((
        Text::new(""),
        TextFont {
            font_size: bevy::text::FontSize::Px(18.0),
            ..default()
        },
        TextColor(Color::srgb(0.96, 0.98, 1.0)),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(14.0),
            bottom: Val::Px(12.0),
            ..default()
        },
        HudText,
    ));
}

fn update_breakout(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut state: ResMut<BreakoutState>,
    frame: Res<FrameImage>,
    mut images: ResMut<Assets<Image>>,
    mut hud: Query<&mut Text, With<HudText>>,
    mut exit: MessageWriter<AppExit>,
) {
    if keys.just_pressed(KeyCode::Escape) {
        exit.write(AppExit::Success);
        return;
    }
    if keys.just_pressed(KeyCode::KeyR) {
        if let Ok(game) = Breakout::new() {
            state.game = game;
            state.accumulator = 0.0;
            state.flash = 0.0;
        }
    }
    let direction = if keys.pressed(KeyCode::ArrowLeft) || keys.pressed(KeyCode::KeyA) {
        -1.0
    } else if keys.pressed(KeyCode::ArrowRight) || keys.pressed(KeyCode::KeyD) {
        1.0
    } else {
        0.0
    };
    let launch = keys.pressed(KeyCode::Space);
    state.accumulator += time.delta_secs().min(0.1);
    let before = state.game.score;
    while state.accumulator >= DT {
        let input = if state.bot {
            bot_input(&state.game)
        } else {
            PaddleInput { direction, launch }
        };
        if let Err(error) = state.game.step(input) {
            state.last_error = Some(error);
            break;
        }
        state.accumulator -= DT;
    }
    if state.game.score > before {
        state.flash = 1.0;
        state.flash_pos = state.game.ball;
    }
    state.flash = (state.flash - time.delta_secs() * 4.0).max(0.0);
    if state.game.phase == Phase::Playing {
        let ball = state.game.ball;
        state.trail.push(ball);
        if state.trail.len() > 9 {
            state.trail.remove(0);
        }
    } else {
        state.trail.clear();
    }

    let start = Instant::now();
    match render_frame(&mut state) {
        Ok((rgba, report)) => {
            state.last_report = Some(report);
            state.samples.push(start.elapsed().as_secs_f64() * 1000.0);
            if let Some(mut image) = images.get_mut(&frame.0)
                && let Some(data) = image.data.as_mut()
                && data.len() == rgba.len()
            {
                data.copy_from_slice(&rgba);
            }
            if let Some(dir) = state.record.as_ref() {
                let _ = std::fs::create_dir_all(dir);
                let path = format!("{dir}/frame_{:04}.png", state.frames);
                if let Err(error) = ::image::save_buffer(
                    &path,
                    &rgba,
                    state.width,
                    state.height,
                    ::image::ColorType::Rgba8,
                ) {
                    eprintln!("breakout record: {error}");
                }
            }
            if let Some(path) = state.capture.clone()
                && state.frames + 1 >= state.capture_frames
            {
                let _ = std::fs::create_dir_all(
                    std::path::Path::new(&path)
                        .parent()
                        .unwrap_or(std::path::Path::new(".")),
                );
                if let Err(error) = ::image::save_buffer(
                    &path,
                    &rgba,
                    state.width,
                    state.height,
                    ::image::ColorType::Rgba8,
                ) {
                    eprintln!("breakout capture: {error}");
                }
                if std::env::var("BREAKOUT_AB_NEAR").is_ok() {
                    // Park the ball beside a brick row so the same-frame A/B
                    // measures a close emitter, not a distant one.
                    state.game.ball = [4.0, 19.0];
                }
                if std::env::var("BREAKOUT_AB").is_ok() {
                    EMIT.store(false, std::sync::atomic::Ordering::Relaxed);
                    if let Ok((no_emit, _)) = render_frame(&mut *state) {
                        let alt = path.replace(".png", "_noemit.png");
                        let _ = ::image::save_buffer(
                            &alt,
                            &no_emit,
                            state.width,
                            state.height,
                            ::image::ColorType::Rgba8,
                        );
                        let w = state.width as usize;
                        let h = state.height as usize;
                        let mut stats = |x0: usize, x1: usize, y0: usize, y1: usize| {
                            let mut sum = 0.0f64;
                            let mut strong = 0usize;
                            let mut count = 0usize;
                            for y in y0..y1 {
                                for x in x0..x1 {
                                    let i = (y * w + x) * 4;
                                    let d = (rgba[i + 2] as f64 - no_emit[i + 2] as f64).abs();
                                    sum += d;
                                    strong += usize::from(d > 2.0);
                                    count += 1;
                                }
                            }
                            (sum / count.max(1) as f64, strong, count)
                        };
                        let left = stats(0, w / 6, 0, h);
                        let right = stats(w * 5 / 6, w, 0, h);
                        let top = stats(0, w, 0, h / 4);
                        println!(
                            "breakout ab: left {:.3}/{} px, right {:.3}/{} px, top bricks {:.3}/{} px (mean |dB| / >2 counts)",
                            left.0, left.1, right.0, right.1, top.0, top.1
                        );
                    }
                    EMIT.store(true, std::sync::atomic::Ordering::Relaxed);
                }
            }
        }
        Err(error) => state.last_error = Some(error),
    }
    state.frames += 1;
    if let Ok(mut text) = hud.single_mut() {
        text.0 = format!(
            "SCORE {}   LIVES {}   {:?}   {:.1} fps   SPACE launch · A/D move · R reset",
            state.game.score,
            state.game.lives,
            state.game.phase,
            1.0 / time.delta_secs().max(1.0e-4),
        );
    }
    // A demo run ends on its own: an explicit `--frames` budget, a recorder
    // budget, or a finished game held long enough to read. No window that
    // only closes by hand.
    const FINAL_HOLD_FRAMES: u32 = 120;
    let finished = matches!(state.game.phase, Phase::Won | Phase::Lost);
    state.finished_frames = if finished {
        state.finished_frames + 1
    } else {
        0
    };
    let budget = if state.capture.is_some() || state.record.is_some() {
        Some(state.capture_frames)
    } else {
        state.exit_frames
    };
    let over_budget = budget.is_some_and(|budget| state.frames >= budget);
    let held_final = finished && state.finished_frames >= FINAL_HOLD_FRAMES;
    if over_budget || held_final {
        state.samples.sort_by(f64::total_cmp);
        let p95 = state
            .samples
            .get(((state.samples.len().saturating_sub(1)) as f64 * 0.95).round() as usize)
            .copied()
            .unwrap_or(0.0);
        if let Some(report) = &state.last_report {
            println!(
                "breakout report: {}x{} field {} sparse {} bricks {}/{} probes_dropped {} bounces {} residual {:.5} lights {} sections {}/{} dropped {} materials_dropped {} materials_resident {} materials_evicted {} capsule_uploads {} dynamic {:?} panels {} spheres {} charts {} bytes gi/coarse/terrain/page {}/{}/{}/{}",
                report.width,
                report.height,
                report.field_on,
                report.sparse,
                report.active_bricks,
                report.total_bricks,
                report.gi_dropped_bricks,
                report.gi_bounces,
                report.gi_residual,
                report.lights,
                report.section_templates,
                report.section_instances,
                report.section_dropped,
                report.materials_dropped,
                report.materials_resident,
                report.materials_evicted,
                report.capsule_uploads,
                report.dynamic_stability,
                report.panels,
                report.spheres,
                report.charts,
                report.gi_bytes,
                report.coarse_bytes,
                report.terrain_bytes,
                report.page_bytes,
            );
        }
        println!(
            "breakout bevy: score {}/{} lives {} phase {:?} frames {} p95 {p95:.2} ms capture {:?} record {:?}",
            state.game.score,
            state.game.bricks.len(),
            state.game.lives,
            state.game.phase,
            state.frames,
            state.capture,
            state.record
        );
        if let Some(error) = &state.last_error {
            eprintln!("breakout bevy: {error}");
        }
        exit.write(AppExit::Success);
    }
}

fn run_split() -> Result<(), String> {
    let game = Breakout::new()?;
    let authored = room_scene(&game, 0.0, [WORLD_W / 2.0, 5.0], &[]);
    let cameras = [
        RoomCamera {
            position: [WORLD_W / 2.0, WORLD_H / 2.0, 7.0],
            yaw: -0.24,
            pitch: 0.0,
            fov_deg: 50.0,
        },
        RoomCamera {
            position: [WORLD_W / 2.0, WORLD_H / 2.0, 7.0],
            yaw: 0.24,
            pitch: 0.0,
            fov_deg: 50.0,
        },
    ];
    let views = ViewSet::new(
        cameras
            .iter()
            .map(|camera| FieldView {
                position: camera.position,
                forward: camera.forward(),
                radius: 64.0,
            })
            .collect(),
    );
    let mut complex = FieldComplex::from_scene_sections(&authored, 16.0, 24, GI_DIMS)?;
    complex.scene.update_views(&views.views);
    complex.flush();
    let mut level_frame = complex.prepare(authored.camera.position);
    let observed = complex.observed_geometry_pages(&level_frame);
    let mut scene = authored;
    scene.observed = Some(observed);
    scene.panels.clear();
    scene.spheres.clear();
    scene.capsules.clear();
    level_frame
        .field
        .set_lights(&scene.lights, scene.camera.position);
    let (device, queue) = headless_device()?;
    let mut renderer = RoomRenderer::new(
        &device,
        &queue,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        GI_DIMS,
        OPTICS_DIMS,
        SCATTER_DIMS,
        LOCAL_DIMS,
    )?;
    renderer.update_with_frame(&queue, &scene, &level_frame.field)?;
    let (half_w, half_h) = (960u32, 1080u32);
    let mut split = vec![0u8; (1920 * 1080 * 4) as usize];
    let mut report = None;
    for (index, camera) in cameras.iter().enumerate() {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("breakout split half"),
            size: wgpu::Extent3d {
                width: half_w,
                height: half_h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut view_scene = scene.clone();
        view_scene.camera = *camera;
        report = Some(renderer.render(&device, &queue, &view, half_w, half_h, &view_scene)?);
        let padded = (half_w * 4).div_ceil(256) * 256;
        let readback = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("breakout split readback"),
            size: u64::from(padded * half_h),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("breakout split copy"),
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
                    rows_per_image: Some(half_h),
                },
            },
            wgpu::Extent3d {
                width: half_w,
                height: half_h,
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
        for row in 0..half_h as usize {
            let src = row * padded as usize;
            let dst = (row * 1920 + index * half_w as usize) * 4;
            split[dst..dst + (half_w * 4) as usize]
                .copy_from_slice(&mapped[src..src + (half_w * 4) as usize]);
        }
        drop(mapped);
        readback.unmap();
    }
    std::fs::create_dir_all("out").map_err(|error| format!("out dir: {error}"))?;
    image::save_buffer(
        "out/296_breakout_split.png",
        &split,
        1920,
        1080,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    let residency: Vec<usize> = views
        .views
        .iter()
        .map(|view| complex.scene.view_residency(*view).len())
        .collect();
    let report = report.ok_or_else(|| "split render report missing".to_string())?;
    // Render-only split cost: two view renders per sample, no readback.
    let bench_texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("breakout split bench"),
        size: wgpu::Extent3d {
            width: half_w,
            height: half_h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let bench_view = bench_texture.create_view(&wgpu::TextureViewDescriptor::default());
    let mut view_scenes: Vec<RoomScene> = cameras
        .iter()
        .map(|camera| {
            let mut view_scene = scene.clone();
            view_scene.camera = *camera;
            view_scene
        })
        .collect();
    for _ in 0..8 {
        for view_scene in &mut view_scenes {
            renderer.render(&device, &queue, &bench_view, half_w, half_h, view_scene)?;
        }
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("GPU poll failed: {error}"))?;
    }
    let mut samples = Vec::with_capacity(60);
    for _ in 0..60 {
        let start = Instant::now();
        for view_scene in &mut view_scenes {
            renderer.render(&device, &queue, &bench_view, half_w, half_h, view_scene)?;
        }
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("GPU poll failed: {error}"))?;
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    samples.sort_by(f64::total_cmp);
    let p95 = samples[((samples.len() - 1) as f64 * 0.95).round() as usize];
    println!(
        "breakout split: views {} active pages {} residency {}/{} lights {} sections {}/{} dropped {} p95 {p95:.2} ms",
        views.views.len(),
        level_frame.field.active.pages.len(),
        residency.first().copied().unwrap_or(0),
        residency.get(1).copied().unwrap_or(0),
        report.lights,
        report.section_templates,
        report.section_instances,
        report.section_dropped,
    );
    Ok(())
}

static EMIT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Deterministic QA/record path: the same game law and renderer as the Bevy
/// window, without a compositor. `--bot --headless --record <dir>` writes one
/// PNG per simulation frame; encode them to MP4 outside the loop.
fn run_headless(options: &Options) -> Result<(), String> {
    let mut state = new_state(options)?;
    let frames = if options.frames > 0 {
        options.frames
    } else {
        300
    };
    let mut samples = Vec::with_capacity(frames as usize);
    for index in 0..frames {
        let before = state.game.score;
        let input = if state.bot {
            bot_input(&state.game)
        } else {
            PaddleInput {
                direction: 0.0,
                launch: true,
            }
        };
        if let Err(error) = state.game.step(input) {
            state.last_error = Some(error);
            break;
        }
        if state.game.score > before {
            state.flash = 1.0;
            state.flash_pos = state.game.ball;
        }
        state.flash = (state.flash - DT * 4.0).max(0.0);
        if state.game.phase == Phase::Playing {
            state.trail.push(state.game.ball);
            if state.trail.len() > 9 {
                state.trail.remove(0);
            }
        } else {
            state.trail.clear();
        }
        state.frames = index;
        let started = Instant::now();
        let (rgba, report) = render_frame(&mut state)?;
        samples.push(started.elapsed().as_secs_f64() * 1000.0);
        state.last_report = Some(report);
        if let Some(dir) = state.record.as_ref() {
            std::fs::create_dir_all(dir).map_err(|error| format!("record dir: {error}"))?;
            let path = format!("{dir}/frame_{index:04}.png");
            ::image::save_buffer(
                &path,
                &rgba,
                state.width,
                state.height,
                ::image::ColorType::Rgba8,
            )
            .map_err(|error| format!("record png: {error}"))?;
        }
        if let Some(path) = state.capture.as_ref()
            && index + 1 == frames
        {
            if let Some(parent) = std::path::Path::new(path).parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            ::image::save_buffer(
                path,
                &rgba,
                state.width,
                state.height,
                ::image::ColorType::Rgba8,
            )
            .map_err(|error| format!("capture png: {error}"))?;
        }
    }
    samples.sort_by(f64::total_cmp);
    let p95 = samples
        .get(((samples.len().saturating_sub(1)) as f64 * 0.95).round() as usize)
        .copied()
        .unwrap_or(0.0);
    let live = state.game.bricks.iter().filter(|brick| brick.alive).count();
    println!(
        "breakout headless: frames {} score {} lives {} bricks {} phase {:?} bounces {} p95 {p95:.2} ms {}x{}",
        state.frames + 1,
        state.game.score,
        state.game.lives,
        live,
        state.game.phase,
        state.game.bounces,
        state.width,
        state.height,
    );
    if let Some(error) = state.last_error {
        return Err(error);
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|arg| arg == "--split") {
        if let Err(error) = run_split() {
            eprintln!("breakout split: {error}");
        }
        return;
    }
    let mut options = Options::default();
    options.bot = args.iter().any(|arg| arg == "--bot");
    options.capture = args
        .iter()
        .position(|arg| arg == "--capture")
        .and_then(|index| args.get(index + 1))
        .cloned();
    options.record = args
        .iter()
        .position(|arg| arg == "--record")
        .and_then(|index| args.get(index + 1))
        .cloned();
    if args.iter().any(|arg| arg == "--1080p") {
        options.width = 1920;
        options.height = 1080;
    }
    options.frames = args
        .iter()
        .position(|arg| arg == "--frames")
        .and_then(|index| args.get(index + 1))
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(0);
    if args.iter().any(|arg| arg == "--headless") {
        match run_headless(&options) {
            Ok(()) => {}
            Err(error) => eprintln!("breakout headless: {error}"),
        }
        return;
    }
    let state = match new_state(&options) {
        Ok(state) => state,
        Err(error) => {
            eprintln!("breakout bevy: {error}");
            return;
        }
    };
    App::new()
        .insert_resource(state)
        .insert_resource(ClearColor(Color::BLACK))
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "dzog Breakout — Bevy + field GI".into(),
                resolution: (options.width, options.height).into(),
                resizable: false,
                present_mode: PresentMode::AutoNoVsync,
                ..default()
            }),
            ..default()
        }))
        .add_systems(Startup, setup)
        .add_systems(Update, update_breakout)
        .run();
}
