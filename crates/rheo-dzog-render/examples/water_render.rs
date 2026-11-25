//! T3.33 controlled water boundary: a refractive surface over a floor,
//! rendered through the same observed-level renderer.

use rheo_dzog_render::level::LevelAdapter;
use rheo_dzog_render::q2::{LevelLeaf, LevelMaterial, LevelTriangle, Q2Level};
use rheo_dzog_render::room::{RoomCamera, RoomLight, RoomOptions, RoomRenderer, RoomScene, Sky};

const WIDTH: u32 = 960;
const HEIGHT: u32 = 540;

fn main() -> Result<(), String> {
    let out = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "out/t3_33_water_refraction.png".into());
    let level = fixture_level();
    let mut adapter = LevelAdapter::new(level)?;
    let camera = [0.0, 120.0, 180.0];
    let yaw = (-180.0f32).to_radians();
    let pitch = (-45.0f32).to_radians();
    let forward = [
        yaw.sin() * pitch.cos(),
        pitch.sin(),
        yaw.cos() * pitch.cos(),
    ];
    adapter.update(camera, forward, 2048.0);
    adapter.flush();
    let frame = adapter.prepare(camera);
    let observed = adapter.observed_geometry(&frame);
    let scene = RoomScene {
        residual: None,
        observed: Some(observed),
        camera: RoomCamera {
            position: camera,
            yaw,
            pitch,
            fov_deg: 70.0,
        },
        room_min: adapter.gi_min,
        room_max: adapter.gi_max,
        lights: vec![RoomLight {
            position: [0.0, 220.0, 40.0],
            color: [1.0, 0.94, 0.84],
            intensity: 30_000.0,
            radius: 8.0,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: false,
            caustics: true,
            room: 0,
        }],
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
        sky: Some(Sky {
            sun_direction: [0.35, 0.8, 0.4],
            sun_color: [1.0, 0.95, 0.86],
            sun_intensity: 2.0,
            horizon_color: [0.72, 0.82, 0.95],
            zenith_color: [0.18, 0.38, 0.72],
            ground_color: [0.22, 0.26, 0.20],
            haze: 0.0002,
            radiance_scale: 1.0,
        }),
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
        label: Some("water_render output"),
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
        "water_render: tri {tri} observed {pix} bricks {active}/{total} p95 {ms:.1} ms png {out}",
        tri = adapter.level.triangles.len(),
        pix = report.observed_triangles,
        active = report.active_bricks,
        total = report.total_bricks,
        ms = started.elapsed().as_secs_f64() * 1000.0,
        out = out
    );
    Ok(())
}

fn fixture_level() -> Q2Level {
    let materials = vec![
        material("water", true),
        material("floor_a", false),
        material("floor_b", false),
        material("wall", false),
    ];
    let water = 0u32;
    let floor_a = 1u32;
    let floor_b = 2u32;
    let wall = 3u32;
    let mut triangles = Vec::new();
    let quad = |a: [f32; 3],
                b: [f32; 3],
                c: [f32; 3],
                d: [f32; 3],
                material: u32,
                normal: [f32; 3],
                triangles: &mut Vec<LevelTriangle>| {
        for p in [[a, b, c], [a, c, d]] {
            triangles.push(LevelTriangle {
                vertices: None,
                p,
                uv: [[0.0; 2]; 3],
                normal,
                material,
                face: triangles.len() as u32,
                lightmap: None,
                page: 0,
            });
        }
    };
    // Water surface at y = 0.
    quad(
        [-220.0, 0.0, -220.0],
        [220.0, 0.0, -220.0],
        [220.0, 0.0, 220.0],
        [-220.0, 0.0, 220.0],
        water,
        [0.0, 1.0, 0.0],
        &mut triangles,
    );
    // Checkerboard floor 140 units below the water.
    let tiles = 8;
    let size = 440.0 / tiles as f32;
    for j in 0..tiles {
        for i in 0..tiles {
            let x0 = -220.0 + i as f32 * size;
            let z0 = -220.0 + j as f32 * size;
            let x1 = x0 + size;
            let z1 = z0 + size;
            let material = if (i + j) % 2 == 0 { floor_a } else { floor_b };
            quad(
                [x0, -140.0, z0],
                [x1, -140.0, z0],
                [x1, -140.0, z1],
                [x0, -140.0, z1],
                material,
                [0.0, 1.0, 0.0],
                &mut triangles,
            );
        }
    }
    // Four walls so the refracted ray has a closed fixture.
    quad(
        [-220.0, -140.0, -220.0],
        [-220.0, 80.0, -220.0],
        [220.0, 80.0, -220.0],
        [220.0, -140.0, -220.0],
        wall,
        [0.0, 0.0, 1.0],
        &mut triangles,
    );
    quad(
        [-220.0, -140.0, 220.0],
        [-220.0, 80.0, 220.0],
        [220.0, 80.0, 220.0],
        [220.0, -140.0, 220.0],
        wall,
        [0.0, 0.0, -1.0],
        &mut triangles,
    );
    quad(
        [-220.0, -140.0, -220.0],
        [-220.0, 80.0, -220.0],
        [-220.0, 80.0, 220.0],
        [-220.0, -140.0, 220.0],
        wall,
        [1.0, 0.0, 0.0],
        &mut triangles,
    );
    quad(
        [220.0, -140.0, -220.0],
        [220.0, 80.0, -220.0],
        [220.0, 80.0, 220.0],
        [220.0, -140.0, 220.0],
        wall,
        [-1.0, 0.0, 0.0],
        &mut triangles,
    );
    Q2Level {
        name: "water".into(),
        triangles,
        materials,
        bounds_min: [-220.0, -140.0, -220.0],
        bounds_max: [220.0, 80.0, 220.0],
        lighting: Vec::new(),
        entities: String::new(),
        leafs: Vec::<LevelLeaf>::new(),
        textures: std::collections::BTreeMap::new(),
    }
}

fn material(name: &str, watery: bool) -> LevelMaterial {
    LevelMaterial {
        texture: name.into(),
        flags: 0,
        albedo: if name == "water" {
            [0.08, 0.22, 0.26]
        } else if name == "floor_b" {
            [0.12, 0.20, 0.38]
        } else {
            [0.55, 0.46, 0.34]
        },
        watery,
        sky: false,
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
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("water_render"),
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
        label: Some("water_render readback"),
        size: u64::from(padded * HEIGHT),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("water_render copy"),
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
