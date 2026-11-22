//! U9: dynamic-light caustic sources and the Inferred label.
//!
//! The same warm light is rendered twice: with `caustics` off and on. Direct
//! lighting is identical, so every changed pixel is the charted focus. Those
//! pixels must carry the Inferred provenance bit, and the focus must be warm.

use rheo_dzog_render::level::LevelAdapter;
use rheo_dzog_render::q2::{LevelMaterial, LevelTriangle, Q2Level};
use rheo_dzog_render::room::{RoomCamera, RoomLight, RoomOptions, RoomRenderer, RoomScene};

const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;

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
        label: Some("caustic_lights"),
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits::default(),
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::Performance,
        trace: wgpu::Trace::Off,
    }))
    .map_err(|error| format!("no GPU device: {error}"))
}

fn quad(points: [[f32; 3]; 4], material: u32) -> [LevelTriangle; 2] {
    let normal = [0.0, 1.0, 0.0];
    [
        LevelTriangle {
            vertices: None,
            p: [points[0], points[1], points[2]],
            uv: [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]],
            normal,
            material,
            face: 0,
            lightmap: None,
            page: 0,
        },
        LevelTriangle {
            vertices: None,
            p: [points[0], points[2], points[3]],
            uv: [[0.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            normal,
            material,
            face: 0,
            lightmap: None,
            page: 0,
        },
    ]
}

fn level() -> Q2Level {
    let mut triangles = Vec::new();
    // Water at y = 0, floor at y = -3 beneath it.
    triangles.extend(quad(
        [
            [-8.0, 0.0, -8.0],
            [8.0, 0.0, -8.0],
            [8.0, 0.0, 8.0],
            [-8.0, 0.0, 8.0],
        ],
        0,
    ));
    triangles.extend(quad(
        [
            [-10.0, -3.0, -10.0],
            [10.0, -3.0, -10.0],
            [10.0, -3.0, 10.0],
            [-10.0, -3.0, 10.0],
        ],
        1,
    ));
    Q2Level {
        name: "caustic_lights".into(),
        triangles,
        materials: vec![
            LevelMaterial {
                texture: "water".into(),
                flags: 0,
                albedo: [0.04, 0.12, 0.18],
                watery: true,
                sky: false,
            },
            LevelMaterial {
                texture: "floor".into(),
                flags: 0,
                albedo: [0.8, 0.8, 0.8],
                watery: false,
                sky: false,
            },
        ],
        bounds_min: [-10.0, -3.0, -10.0],
        bounds_max: [10.0, 0.0, 10.0],
        lighting: Vec::new(),
        entities: String::new(),
        leafs: Vec::new(),
        textures: std::collections::BTreeMap::new(),
    }
}

fn render(
    renderer: &mut RoomRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    scene: &RoomScene,
) -> Result<(Vec<u8>, Vec<[u8; 4]>), String> {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("caustic_lights output"),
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
    renderer.render(device, queue, &view, WIDTH, HEIGHT, scene)?;
    let image = read_u8(device, queue, &texture, WIDTH, HEIGHT)?;
    let provenance = renderer
        .provenance_texture()
        .ok_or_else(|| "provenance target missing".to_string())?;
    let labels = read_u32(device, queue, provenance, WIDTH, HEIGHT)?;
    Ok((image, labels))
}

fn main() -> Result<(), String> {
    let level = level();
    let camera = [0.0f32, 5.0, 0.0];
    let pitch = -1.2f32;
    let yaw = 0.0f32;
    let forward = [
        yaw.sin() * pitch.cos(),
        pitch.sin(),
        yaw.cos() * pitch.cos(),
    ];
    let mut adapter = LevelAdapter::new_with_lod_window(
        level,
        None,
        16.0,
        16,
        Some(([-16.0, -8.0, -16.0], [16.0, 8.0, 16.0])),
        Some([32, 16, 32]),
    )?;
    for _ in 0..4 {
        adapter.update(camera, forward, 64.0);
    }
    adapter.flush();
    let mut frame = adapter.prepare(camera);
    let observed = adapter.observed_geometry_pages(&frame);
    if adapter.caustics.is_empty() {
        return Err("the water surface produced no caustic chart".into());
    }
    let mut scene = RoomScene {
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
            position: [0.0, 4.0, 0.0],
            color: [1.0, 0.5, 0.2],
            intensity: 400.0,
            radius: 1.0,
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
    frame.field.set_lights(&scene.lights, camera);
    let (device, queue) = headless_device()?;
    let mut renderer = RoomRenderer::new(
        &device,
        &queue,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        adapter.gi_dims,
        [4, 4, 4],
        [4, 4, 4],
        [4, 4, 4],
    )?;
    renderer.update_with_frame(&queue, &scene, &frame.field)?;
    let (base_image, _) = render(&mut renderer, &device, &queue, &scene)?;
    scene.lights[0].caustics = true;
    frame.field.set_lights(&scene.lights, camera);
    renderer.update_with_frame(&queue, &scene, &frame.field)?;
    let (lit_image, labels) = render(&mut renderer, &device, &queue, &scene)?;

    let mut changed = 0usize;
    let mut labelled = 0usize;
    let mut focus = [0.0f64; 3];
    let mut base_luma = 0.0f64;
    let mut lit_luma = 0.0f64;
    for index in 0..(WIDTH * HEIGHT) as usize {
        let a = &base_image[index * 4..index * 4 + 4];
        let b = &lit_image[index * 4..index * 4 + 4];
        let delta = (0..3)
            .map(|axis| i32::from(a[axis]) - i32::from(b[axis]))
            .map(i32::abs)
            .max()
            .unwrap_or(0);
        if delta > 1 {
            changed += 1;
            if labels[index][0] != 0 {
                labelled += 1;
            }
            for axis in 0..3 {
                focus[axis] += f64::from(b[axis]) - f64::from(a[axis]);
            }
            base_luma += f64::from(a[0]) + f64::from(a[1]) + f64::from(a[2]);
            lit_luma += f64::from(b[0]) + f64::from(b[1]) + f64::from(b[2]);
        }
    }
    let (base_mean, lit_mean) = if changed > 0 {
        (base_luma / changed as f64, lit_luma / changed as f64)
    } else {
        (0.0, 0.0)
    };
    let warm = focus[0] / focus[2].max(1.0e-9);
    println!(
        "caustic_lights: charts {} changed {changed} px labelled {labelled} ({:.1}%) focus R/B {warm:.3} delta {:?} base {base_mean:.1} lit {lit_mean:.1} charts_mask {}",
        adapter.caustics.len(),
        100.0 * labelled as f64 / changed.max(1) as f64,
        focus,
        adapter.caustics[0].source_mask,
    );
    if changed < 500 {
        return Err(format!("the caustic light changed only {changed} pixels"));
    }
    if labelled * 100 < changed * 99 {
        return Err(format!(
            "changed caustic pixels are not Inferred: {labelled} of {changed}"
        ));
    }
    if warm < 1.5 {
        return Err(format!("the focus is not warm: R/B {warm:.3}"));
    }
    Ok(())
}

fn read_u8(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, String> {
    let padded = (width * 4).div_ceil(256) * 256;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("caustic_lights image"),
        size: u64::from(padded * height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("caustic_lights image copy"),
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
        .map_err(|error| format!("map: {error}"))?;
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for row in 0..height as usize {
        let start = row * padded as usize;
        rgba.extend_from_slice(&mapped[start..start + (width * 4) as usize]);
    }
    drop(mapped);
    readback.unmap();
    Ok(rgba)
}

fn read_u32(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    width: u32,
    height: u32,
) -> Result<Vec<[u8; 4]>, String> {
    let pixels = read_u8(device, queue, texture, width, height)?;
    // The provenance target is Rgba8Uint, so the byte layout is already
    // one byte per channel; `read_u8` copies it unchanged.
    let mut values = Vec::with_capacity((width * height) as usize);
    for chunk in pixels.chunks_exact(4) {
        values.push([chunk[0], chunk[1], chunk[2], chunk[3]]);
    }
    Ok(values)
}
