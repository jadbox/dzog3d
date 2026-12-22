//! WoW-like SRTM terrain through the shared observed-level renderer.
//!
//! `cargo run -p rheo-dzog-render --profile fast --example terrain_render -- [hgt] [out.png]`

use rheo_dzog_render::level::LevelAdapter;
use rheo_dzog_render::room::{RoomCamera, RoomOptions, RoomRenderer, RoomScene, Sky};
use rheo_dzog_render::terrain::TerrainLevel;

const WIDTH: u32 = 960;
const HEIGHT: u32 = 540;

fn main() -> Result<(), String> {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "/mnt/storage/opencode/terrain/N46E007.hgt".into());
    let out = std::env::args()
        .nth(2)
        .unwrap_or_else(|| "out/t3_34_terrain_alps.png".into());
    let bytes = std::fs::read(&path).map_err(|error| format!("read {path}: {error}"))?;
    let terrain = TerrainLevel::from_hgt(&bytes, "alps", 160, 16_000.0)?;
    let sampler = terrain.sampler.clone();
    let mut adapter = LevelAdapter::new(terrain.level)?;
    let center_x = 0.5 * (adapter.gi_min[0] + adapter.gi_max[0]);
    let center_z = 0.5 * (adapter.gi_min[2] + adapter.gi_max[2]);
    let start = [
        center_x - 2200.0,
        sampler.height_at(center_x - 2200.0, center_z + 2200.0) + 700.0,
        center_z + 2200.0,
    ];
    let yaw = (-135.0f32).to_radians();
    let forward = [yaw.sin(), -0.12, yaw.cos()];
    adapter.update(start, forward, 12_000.0);
    adapter.flush();
    let frame = adapter.prepare(start);
    let observed = adapter.observed_geometry(&frame);
    let sky = Sky {
        sun_direction: [0.0, 1.0, 0.0],
        sun_color: [1.0, 0.95, 0.86],
        sun_intensity: 10.0,
        horizon_color: [0.72, 0.82, 0.95],
        zenith_color: [0.18, 0.38, 0.72],
        ground_color: [0.22, 0.26, 0.20],
        haze: 0.00005,
        radiance_scale: 1.0,
    };
    let scene = RoomScene {
        residual: None,
        observed: Some(observed),
        camera: RoomCamera {
            position: start,
            yaw,
            pitch: -8.0f32.to_radians(),
            fov_deg: 70.0,
        },
        room_min: adapter.gi_min,
        room_max: adapter.gi_max,
        lights: Vec::new(),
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
        sky: Some(sky),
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
        label: Some("terrain_render output"),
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
        "terrain_render: {tri} triangles {surf} surfels pixels {pix} nodes {nodes} bricks {active}/{total} pages {resident}/{pending}/{stale} p95 {ms:.1} ms png {out}",
        tri = adapter.level.triangles.len(),
        surf = adapter.surfels.len(),
        pix = report.observed_triangles,
        nodes = report.observed_nodes,
        active = report.active_bricks,
        total = report.total_bricks,
        resident = frame.field.resident_pages,
        pending = frame.field.pending_pages,
        stale = frame.field.stale_pages,
        ms = started.elapsed().as_secs_f64() * 1000.0,
        out = out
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
        label: Some("terrain_render"),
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
        label: Some("terrain_render readback"),
        size: u64::from(padded * HEIGHT),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("terrain_render copy"),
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
