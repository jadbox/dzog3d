//! U6 texture streaming: more observed textures than the atlas holds.
//!
//! Two walls carry 160 distinct materials each (320 textures, atlas 256
//! tiles). The camera looks at one wall, then the other; the second view
//! evicts the first wall's tiles and uploads its own. The frame's
//! material -> tile map is the only thing that moves: no page is re-encoded.

use std::collections::BTreeMap;
use std::time::Instant;

use rheo_dzog_render::level::LevelAdapter;
use rheo_dzog_render::q2::{LevelMaterial, LevelTriangle, Q2Level, WalTexture};
use rheo_dzog_render::room::{
    RenderReport, RoomCamera, RoomLight, RoomOptions, RoomRenderer, RoomScene,
};

const PER_WALL: usize = 160;
const WIDTH: u32 = 1920;
const HEIGHT: u32 = 1080;
const PAGE: f32 = 32.0;
const RADIUS: f32 = 64.0;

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
        label: Some("texture_pages"),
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

/// A four-corner quad, wound so the normal faces the camera.
fn quad(
    origin: [f32; 3],
    du: [f32; 3],
    dv: [f32; 3],
    material: u32,
    page: u32,
) -> [LevelTriangle; 2] {
    let point = |u: f32, v: f32| {
        [
            origin[0] + du[0] * u + dv[0] * v,
            origin[1] + du[1] * u + dv[1] * v,
            origin[2] + du[2] * u + dv[2] * v,
        ]
    };
    let corners = |indices: [([f32; 3], [f32; 2]); 3]| LevelTriangle {
        vertices: None,
        p: [indices[0].0, indices[1].0, indices[2].0],
        uv: [indices[0].1, indices[1].1, indices[2].1],
        normal: [0.0, 0.0, 0.0],
        material,
        face: 0,
        lightmap: None,
        page,
    };
    [
        corners([
            (point(0.0, 0.0), [0.0, 0.0]),
            (point(1.0, 0.0), [1.0, 0.0]),
            (point(1.0, 1.0), [1.0, 1.0]),
        ]),
        corners([
            (point(0.0, 0.0), [0.0, 0.0]),
            (point(1.0, 1.0), [1.0, 1.0]),
            (point(0.0, 1.0), [0.0, 1.0]),
        ]),
    ]
}

fn texture(index: usize) -> WalTexture {
    // A bright/dark checker with a per-material hue keeps every texture
    // distinct, so a stale tile is visible as the wrong colour.
    let hue = index as f32 / (PER_WALL * 2) as f32;
    let base = [
        (0.35 + 0.65 * (hue * 6.283).cos()).clamp(0.0, 1.0),
        (0.35 + 0.65 * (hue * 6.283 + 2.09).cos()).clamp(0.0, 1.0),
        (0.35 + 0.65 * (hue * 6.283 + 4.19).cos()).clamp(0.0, 1.0),
    ];
    let mut rgba = Vec::with_capacity(8 * 8 * 4);
    for y in 0..8 {
        for x in 0..8 {
            let level = if (x / 2 + y / 2) % 2 == 0 { 1.0 } else { 0.45 };
            for channel in base {
                rgba.push((channel * level * 255.0) as u8);
            }
            rgba.push(255);
        }
    }
    WalTexture {
        width: 8,
        height: 8,
        rgba,
    }
}

fn level() -> Q2Level {
    let mut triangles = Vec::new();
    for wall in 0..2 {
        let x = if wall == 0 { -64.0 } else { 64.0 };
        for column in 0..16 {
            for row in 0..10 {
                let index = wall * PER_WALL + column * 10 + row;
                let z = -16.0 + column as f32 * 2.0;
                let y = 8.0 + row as f32 * 2.0;
                let material = index as u32;
                triangles.extend(quad(
                    [x, y, z],
                    [0.0, 0.0, 2.0],
                    [0.0, 2.0, 0.0],
                    material,
                    0,
                ));
            }
        }
    }
    let mut textures = BTreeMap::new();
    let materials = (0..PER_WALL * 2)
        .map(|index| {
            let name = format!("wall{index}");
            textures.insert(name.clone(), texture(index));
            LevelMaterial {
                texture: name,
                flags: 0,
                albedo: [0.5, 0.5, 0.5],
                watery: false,
                sky: false,
            }
        })
        .collect();
    Q2Level {
        name: "texture_pages".into(),
        triangles,
        materials,
        bounds_min: [-66.0, 6.0, -18.0],
        bounds_max: [66.0, 30.0, 18.0],
        lighting: Vec::new(),
        entities: String::new(),
        leafs: Vec::new(),
        textures,
    }
}

fn main() -> Result<(), String> {
    let level = level();
    let triangle_count = level.triangles.len();
    let texture_count = level.textures.len();
    let mut adapter = LevelAdapter::new_with_lod_window(
        level,
        None,
        PAGE,
        64,
        Some(([-66.0, 6.0, -18.0], [66.0, 30.0, 18.0])),
        Some([48, 8, 48]),
    )?;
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
    let output = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("texture_pages output"),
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
    let view = output.create_view(&wgpu::TextureViewDescriptor::default());
    let mut views = Vec::new();
    for wall in 0..2 {
        let camera = if wall == 0 {
            [-48.0, 18.0, 0.0]
        } else {
            [48.0, 18.0, 0.0]
        };
        let yaw = if wall == 0 { -90.0f32 } else { 90.0 };
        let yaw = yaw.to_radians();
        let forward = [yaw.sin(), 0.0, yaw.cos()];
        for _ in 0..4 {
            adapter.update(camera, forward, RADIUS);
        }
        adapter.flush();
        let frame = adapter.prepare(camera);
        let observed = adapter.observed_geometry_pages(&frame);
        let observed_triangles = observed.triangles.len();
        let scene = RoomScene {
            residual: None,
            observed: Some(observed),
            camera: RoomCamera {
                position: camera,
                yaw,
                pitch: 0.0,
                fov_deg: 75.0,
            },
            room_min: adapter.gi_min,
            room_max: adapter.gi_max,
            lights: vec![RoomLight {
                position: camera,
                color: [1.0, 0.97, 0.92],
                intensity: 4.0e5,
                radius: 24.0,
                direction: [0.0, 0.0, 0.0],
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
        let upload = {
            let start = Instant::now();
            renderer.update_with_frame(&queue, &scene, &frame.field)?;
            start.elapsed().as_secs_f64() * 1000.0
        };
        for _ in 0..4 {
            renderer.render(&device, &queue, &view, WIDTH, HEIGHT, &scene)?;
        }
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("GPU poll failed: {error}"))?;
        let center = read_center(&device, &queue, &output)?;
        let mut samples = Vec::new();
        let mut report = RenderReport::default();
        for _ in 0..30 {
            let start = Instant::now();
            report = renderer.render(&device, &queue, &view, WIDTH, HEIGHT, &scene)?;
            device
                .poll(wgpu::PollType::wait_indefinitely())
                .map_err(|error| format!("GPU poll failed: {error}"))?;
            samples.push(start.elapsed().as_secs_f64() * 1000.0);
        }
        views.push((
            observed_triangles,
            upload,
            percentile(&samples),
            center,
            report,
        ));
    }
    let (left, right) = (&views[0], &views[1]);
    println!(
        "texture_pages: tri {triangle_count} textures {texture_count} tiles {} left {{obs {} upload {:.2} p95 {:.2} center {:?}}} right {{obs {} upload {:.2} p95 {:.2} center {:?}}} active {} evicted {} uploaded {} materials_dropped {}",
        rheo_dzog_render::room::OBSERVED_ATLAS_TILES * rheo_dzog_render::room::OBSERVED_ATLAS_TILES,
        left.0,
        left.1,
        left.2,
        left.3,
        right.0,
        right.1,
        right.2,
        right.3,
        right.4.textures_active,
        right.4.textures_evicted,
        renderer.textures_uploaded(),
        right.4.materials_dropped,
    );
    if right.4.textures_evicted == 0 {
        return Err("the second view did not evict any tile".into());
    }
    if left.3.iter().chain(right.3.iter()).all(|value| *value < 8) {
        return Err("both views are black".into());
    }
    if left.3 == right.3 {
        return Err("both views sampled the same texture".into());
    }
    if right.4.textures_active != 256 {
        return Err("the atlas is not full at its declared budget".into());
    }
    Ok(())
}

fn read_center(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
) -> Result<[u8; 3], String> {
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("texture_pages pixel"),
        size: 256,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("texture_pages pixel copy"),
    });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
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
    Ok(center)
}
