//! T3.31 fixed-camera renderer report fixture.
//!
//! `cargo run -p rheo-dzog-render --profile fast --example renderer_report`
//!
//! The scene is deliberately small and fixed. The report values must match the
//! scene, and update/render timings are reported separately.

use std::time::Instant;

use rheo_dzog_render::level::observe_scene;
use rheo_dzog_render::room::{
    FieldChart, Panel, PanelKind, PhysicalMaterial, RoomCamera, RoomLight, RoomRenderer, RoomScene,
    Sphere,
};

const WIDTH: u32 = 320;
const HEIGHT: u32 = 180;
const GI_DIMS: [usize; 3] = [16, 10, 20];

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
        label: Some("renderer_report"),
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits::default(),
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::Performance,
        trace: wgpu::Trace::Off,
    }))
    .map_err(|error| format!("no GPU device: {error}"))
}

fn scene() -> RoomScene {
    RoomScene {
        observed: None,
        camera: RoomCamera {
            position: [4.0, 3.0, 2.0],
            yaw: 0.0,
            pitch: 0.0,
            fov_deg: 55.0,
        },
        room_min: [0.0, 0.0, 0.0],
        room_max: [8.0, 6.0, 12.0],
        lights: vec![RoomLight {
            position: [4.0, 3.0, 9.0],
            color: [1.0, 0.72, 0.35],
            intensity: 6.0,
            radius: 0.15,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: true,
            caustics: false,
            room: 0,
        }],
        panels: vec![Panel {
            min: [0.0, 0.0, 11.9],
            max: [8.0, 6.0, 12.0],
            kind: PanelKind::Plain,
            base: [0.10, 0.16, 0.30],
            accent: [0.10, 0.16, 0.30],
            bullseye: 0.0,
        }],
        optics: None,
        scatter: None,
        local_scatter: None,
        field_charts: vec![FieldChart {
            min: [2.0, 1.0, 8.0],
            max: [6.0, 5.0, 11.0],
            sources: 1,
            priority: 1.0,
            medium_density: 0.02,
            medium_radius: 1.0,
            medium_albedo: [1.0; 3],
            gi_material: rheo_dzog_render::room::ChartMaterial::Record(rheo_dzog_render::level::SyntheticMaterial { base: [0.6; 3], ..Default::default() }),
        }],
        options: rheo_dzog_render::room::RoomOptions {
            fxaa: false,
            ..rheo_dzog_render::room::RoomOptions::default()
        },
        spheres: vec![Sphere {
            center: [4.0, 3.0, 9.0],
            radius: 0.25,
            material: PhysicalMaterial {
                albedo: [1.0, 0.72, 0.35],
                emission: 4.0,
                transmission: 0.0,
                ior: 1.0,
                metallic: 0.0,
                roughness: 0.0,
                absorption: [0.0; 3],
                density: 0.0,
                ..Default::default()
            },
            surface: None,
        }],
        capsules: Vec::new(),
        side_room: None,
        portal: None,
        sectors: vec![([0.0, 0.0, 0.0], [8.0, 6.0, 12.0])],
        portals: Vec::new(),
        sky: None,
        terrain: None,
        page_snapshot: None,
    }
}

fn main() -> Result<(), String> {
    let (device, queue) = headless_device()?;
    let (scene, _frame) = observe_scene(&scene(), 4.0, 16, GI_DIMS)?;
    let mut renderer = RoomRenderer::new(
        &device,
        &queue,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        GI_DIMS,
        [4, 4, 4],
        [4, 4, 4],
        [4, 4, 4],
    )?;
    let update_start = Instant::now();
    renderer.update(&queue, &scene)?;
    let update_ms = update_start.elapsed().as_secs_f64() * 1000.0;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("renderer_report output"),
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
    let mut report = renderer.render(&device, &queue, &view, WIDTH, HEIGHT, &scene)?;
    if !report.field_on
        || report.lights != 1
        || report.charts != 1
        || report.observed_triangles == 0
        || report.total_bricks == 0
    {
        return Err(format!(
            "renderer report disagrees with the scene: {report:?}"
        ));
    }
    for _ in 0..8 {
        report = renderer.render(&device, &queue, &view, WIDTH, HEIGHT, &scene)?;
    }
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|error| format!("GPU poll failed: {error}"))?;
    let mut samples = Vec::with_capacity(60);
    for _ in 0..60 {
        let start = Instant::now();
        report = renderer.render(&device, &queue, &view, WIDTH, HEIGHT, &scene)?;
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("GPU poll failed: {error}"))?;
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    samples.sort_by(f64::total_cmp);
    let p95 = samples[((samples.len() - 1) as f64 * 0.95).round() as usize];
    let padded = (WIDTH * 4).div_ceil(256) * 256;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("renderer_report readback"),
        size: u64::from(padded * HEIGHT),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("renderer_report copy"),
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
    std::fs::create_dir_all("out").map_err(|error| format!("out dir: {error}"))?;
    image::save_buffer(
        "out/t3_31_renderer_report.png",
        &rgba,
        WIDTH,
        HEIGHT,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    println!(
        "renderer_report: {WIDTH}x{HEIGHT} update {update_ms:.2} ms p95 {p95:.2} ms field {} sparse {} bricks {}/{} bounces {} residual {:.5} lights {} panels {} spheres {} charts {} bytes gi/coarse/terrain/page {}/{}/{}/{} png out/t3_31_renderer_report.png",
        report.field_on,
        report.sparse,
        report.active_bricks,
        report.total_bricks,
        report.gi_bounces,
        report.gi_residual,
        report.lights,
        report.panels,
        report.spheres,
        report.charts,
        report.gi_bytes,
        report.coarse_bytes,
        report.terrain_bytes,
        report.page_bytes
    );
    Ok(())
}
