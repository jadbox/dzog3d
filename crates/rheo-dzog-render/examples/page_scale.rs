//! U5 scale fixture: 500k+ observed triangles through the page BVH at 1080p.
//! The static geometry uploads once; the steady-state frame is the gate.

use std::time::Instant;

use rheo_dzog_render::level::LevelAdapter;
use rheo_dzog_render::q2::{LevelMaterial, LevelTriangle, Q2Level};
use rheo_dzog_render::room::{RoomCamera, RoomLight, RoomOptions, RoomRenderer, RoomScene};

const QUADS: usize = 512; // 512 x 512 quads = 524,288 triangles
const WIDTH: u32 = 1920;
const HEIGHT: u32 = 1080;

fn device() -> Result<(wgpu::Device, wgpu::Queue), String> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: None,
        force_fallback_adapter: false,
        apply_limit_buckets: false,
    }))
    .map_err(|error| format!("no GPU adapter: {error}"))?;
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("page_scale"),
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits::default(),
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::Performance,
        trace: wgpu::Trace::Off,
    }))
    .map_err(|error| format!("no GPU device: {error}"))
}

fn percentile(values: &[f64]) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    sorted[(((sorted.len() - 1) as f64) * 0.95).round() as usize]
}

fn main() -> Result<(), String> {
    let half = QUADS as f32 * 0.5;
    let mut triangles = Vec::with_capacity(QUADS * QUADS * 2);
    for z in 0..QUADS {
        for x in 0..QUADS {
            let x0 = x as f32 - half;
            let z0 = z as f32 - half;
            let p = [
                [x0, 0.0, z0],
                [x0 + 1.0, 0.0, z0],
                [x0 + 1.0, 0.0, z0 + 1.0],
            ];
            let q = [
                [x0, 0.0, z0],
                [x0 + 1.0, 0.0, z0 + 1.0],
                [x0, 0.0, z0 + 1.0],
            ];
            for points in [p, q] {
                triangles.push(LevelTriangle {
                    vertices: None,
                    p: points,
                    uv: [[0.0; 2]; 3],
                    normal: [0.0, 1.0, 0.0],
                    material: 0,
                    face: 0,
                    lightmap: None,
                    page: 0,
                });
            }
        }
    }
    let level = Q2Level {
        name: "page_scale".into(),
        triangles,
        materials: vec![LevelMaterial {
            texture: "scale".into(),
            flags: 0,
            albedo: [0.45, 0.5, 0.55],
            watery: false,
            sky: false,
        }],
        bounds_min: [-half, -1.0, -half],
        bounds_max: [half, 1.0, half],
        lighting: Vec::new(),
        entities: String::new(),
        leafs: Vec::new(),
        textures: std::collections::BTreeMap::new(),
    };
    let triangle_count = level.triangles.len();
    let mut adapter = LevelAdapter::new_with_lod_window(
        level,
        None,
        32.0,
        96,
        Some(([-half, -1.0, -half], [half, 1.0, half])),
        Some([48, 8, 48]),
    )?;
    adapter.validate_page_geometry()?;
    let camera = [0.0, 64.0, 0.0];
    let forward = [0.0, -1.0, 0.0];
    for _ in 0..4 {
        adapter.update(camera, forward, 6000.0);
    }
    adapter.flush();
    let frame = adapter.prepare(camera);
    let observed = adapter.observed_geometry_pages(&frame);
    let observed_triangles = observed.triangles.len();
    let bytes = observed_triangles * 128
        + observed.nodes.len() * 48
        + observed.lightmaps.len() * 128 * 128 * 4;
    let scene = RoomScene {
        residual: None,
        observed: Some(observed),
        camera: RoomCamera {
            position: camera,
            yaw: 0.0,
            pitch: -std::f32::consts::FRAC_PI_2,
            fov_deg: 75.0,
        },
        room_min: adapter.gi_min,
        room_max: adapter.gi_max,
        lights: vec![RoomLight {
            position: [0.0, 96.0, 0.0],
            color: [1.0, 0.98, 0.95],
            intensity: 4.0e5,
            radius: 16.0,
            direction: [0.0, -1.0, 0.0],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: false,
            caustics: false,
            room: 0,
        }],
        panels: Vec::new(),
        optics: None,
        scatter: None,
        local_scatter: None,
        field_charts: Vec::new(),
        options: RoomOptions {
            fxaa: false,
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
    let (device, queue) = device()?;
    let mut renderer = RoomRenderer::new(
        &device,
        &queue,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        adapter.gi_dims,
        [4, 4, 4],
        [4, 4, 4],
        [4, 4, 4],
    )?;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("page_scale output"),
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
    let upload = {
        let start = Instant::now();
        renderer.update_with_frame(&queue, &scene, &frame.field)?;
        start.elapsed().as_secs_f64() * 1000.0
    };
    for _ in 0..8 {
        renderer.render(&device, &queue, &view, WIDTH, HEIGHT, &scene)?;
    }
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|error| format!("GPU poll failed: {error}"))?;
    let mut samples = Vec::with_capacity(60);
    for _ in 0..60 {
        let start = Instant::now();
        renderer.render(&device, &queue, &view, WIDTH, HEIGHT, &scene)?;
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("GPU poll failed: {error}"))?;
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    let p95 = percentile(&samples);
    // Center pixel: a rendered frame is not black.
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("page_scale pixel"),
        size: 256,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("page_scale pixel copy"),
    });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d {
                x: WIDTH / 2 - 32,
                y: HEIGHT / 2,
                z: 0,
            },
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(256),
                rows_per_image: Some(1),
            },
        },
        wgpu::Extent3d {
            width: 64,
            height: 1,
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
        .map_err(|error| format!("map: {error}"))?;
    let at = 32 * 4;
    let center = [mapped[at], mapped[at + 1], mapped[at + 2]];
    drop(mapped);
    readback.unmap();
    println!(
        "page_scale: tri {triangle_count} observed {observed_triangles} nodes {} bytes {bytes} pages {} upload {upload:.2} ms p95 {p95:.2} ms center {center:?}",
        observed_nodes(&frame),
        frame.field.active.pages.len()
    );
    if center[0].max(center[1]).max(center[2]) < 8 {
        return Err("center pixel is black".into());
    }
    if observed_triangles < 500_000 {
        return Err("fixture did not reach 500k observed triangles".into());
    }
    Ok(())
}

fn observed_nodes(frame: &rheo_dzog_render::level::LevelFrame) -> usize {
    frame.active_triangles.len()
}
