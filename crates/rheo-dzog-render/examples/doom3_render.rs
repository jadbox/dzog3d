//! Doom 3 `.proc` corridor through the shared observed-level renderer.
//!
//! `cargo run -p rheo-dzog-render --profile fast --example doom3_render -- [proc] [map] [out.png]`

use rheo_dzog_render::doom3::{load_proc, parse_map_entities};
use rheo_dzog_render::level::LevelAdapter;
use rheo_dzog_render::room::{RoomCamera, RoomLight, RoomOptions, RoomRenderer, RoomScene};

const WIDTH: u32 = 960;
const HEIGHT: u32 = 540;

fn main() -> Result<(), String> {
    let proc = std::env::args().nth(1).unwrap_or_else(|| {
        "/mnt/storage/opencode/doom3demo/unpack/data/maps/game/demo_mars_city1.proc".into()
    });
    let map = std::env::args()
        .nth(2)
        .unwrap_or_else(|| proc.replace(".proc", ".map"));
    let out = std::env::args()
        .nth(3)
        .unwrap_or_else(|| "out/t3_34_doom3_corridor.png".into());
    let level = load_proc(&proc, "doom3")?;
    let info = std::fs::read_to_string(&map)
        .map(|text| parse_map_entities(&text))
        .unwrap_or_default();
    let mut adapter = LevelAdapter::new(level)?;
    let start = info
        .player_start
        .map(|p| [p[0], p[1] + 64.0, p[2]])
        .unwrap_or([
            adapter.gi_min[0] + 128.0,
            adapter.gi_min[1] + 128.0,
            adapter.gi_min[2] + 128.0,
        ]);
    let yaw = info
        .player_angle
        .map(|angle| angle.to_radians())
        .unwrap_or(0.0);
    adapter.update(start, [yaw.sin(), 0.0, yaw.cos()], 4096.0);
    adapter.flush();
    let frame = adapter.prepare(start);
    let observed = adapter.observed_geometry(&frame);
    let mut source_lights = info.lights.clone();
    source_lights.sort_by(|a, b| {
        let da = (a.position[0] - start[0]).powi(2)
            + (a.position[1] - start[1]).powi(2)
            + (a.position[2] - start[2]).powi(2);
        let db = (b.position[0] - start[0]).powi(2)
            + (b.position[1] - start[1]).powi(2)
            + (b.position[2] - start[2]).powi(2);
        da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut lights: Vec<RoomLight> = source_lights
        .iter()
        .take(15)
        .map(|light| RoomLight {
            position: light.position,
            color: light.color,
            intensity: light.radius * light.radius * 0.6,
            radius: 8.0,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: true,
            caustics: false,
            room: 0,
        })
        .collect();
    lights.push(RoomLight {
        position: [start[0], start[1] + 16.0, start[2]],
        color: [1.0, 0.92, 0.8],
        intensity: 50_000.0,
        radius: 8.0,
        direction: [0.0; 3],
        outer_cos: -1.0,
        inner_cos: -1.0,
        shadows: true,
        caustics: false,
        room: 0,
    });
    let scene = RoomScene {
        residual: None,
        observed: Some(observed),
        camera: RoomCamera {
            position: start,
            yaw,
            pitch: 0.0,
            fov_deg: 75.0,
        },
        room_min: adapter.gi_min,
        room_max: adapter.gi_max,
        lights,
        panels: Vec::new(),
        optics: None,
        scatter: None,
        local_scatter: None,
        field_charts: Vec::new(),
        options: RoomOptions {
            fxaa: false,
            gi_albedo: 0.45,
            gi_threshold: 0.004,
            ..RoomOptions::default()
        },
        spheres: Vec::new(),
        capsules: Vec::new(),
        side_room: None,
        portal: None,
        sectors: Vec::new(),
        portals: Vec::new(),
        sky: None,
        terrain: None,
        page_snapshot: None,
    };
    let (device, queue) = headless_device()?;
    let mut renderer = RoomRenderer::new(
        &device,
        &queue,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        adapter.gi_dims,
        [4, 4, 4],
        [8, 8, 8],
        [4, 4, 4],
    )?;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("doom3_render output"),
        size: wgpu::Extent3d {
            width: WIDTH,
            height: HEIGHT,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: renderer.format(),
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let started = std::time::Instant::now();
    renderer.update_with_frame(&queue, &scene, &frame.field)?;
    let report = renderer.render(&device, &queue, &view, WIDTH, HEIGHT, &scene)?;
    let rgba = read_rgba(&device, &queue, &texture)?;
    std::fs::create_dir_all("out").map_err(|error| format!("out: {error}"))?;
    image::save_buffer(&out, &rgba, WIDTH, HEIGHT, image::ColorType::Rgba8)
        .map_err(|error| format!("png: {error}"))?;
    println!(
        "doom3_render: {tri} triangles {surf} surfels {mat} materials {pix} pixels p95 {ms:.1} ms png {out}",
        tri = adapter.level.triangles.len(),
        surf = adapter.surfels.len(),
        mat = adapter.level.materials.len(),
        pix = report.observed_triangles,
        ms = started.elapsed().as_secs_f64() * 1000.0,
        out = out
    );
    println!(
        "  pixels {pix} nodes {nodes} bricks {active}/{total} pages {resident}/{pending}/{stale}",
        pix = report.observed_triangles,
        nodes = report.observed_nodes,
        active = report.active_bricks,
        total = report.total_bricks,
        resident = frame.field.resident_pages,
        pending = frame.field.pending_pages,
        stale = frame.field.stale_pages
    );
    Ok(())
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
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("doom3_render"),
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits::default(),
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::Performance,
        trace: wgpu::Trace::Off,
    }))
    .map_err(|error| format!("no GPU device: {error}"))
}

fn read_rgba(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
) -> Result<Vec<u8>, String> {
    let padded = (WIDTH * 4).div_ceil(256) * 256;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("doom3_render readback"),
        size: u64::from(padded * HEIGHT),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("doom3_render copy"),
    });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: Some(HEIGHT),
            },
        },
        wgpu::Extent3d {
            width: WIDTH,
            height: HEIGHT,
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
    let mut rgba = Vec::with_capacity((WIDTH * HEIGHT * 4) as usize);
    for row in 0..HEIGHT as usize {
        let start = row * padded as usize;
        rgba.extend_from_slice(&mapped[start..start + (WIDTH * 4) as usize]);
    }
    drop(mapped);
    readback.unmap();
    Ok(rgba)
}
