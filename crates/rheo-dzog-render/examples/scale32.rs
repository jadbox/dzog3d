//! 32-emitter field scale probe.
//!
//! `cargo run -p rheo-dzog-render --profile fast --example scale32`
//!
//! One room, 32 emitters, 32 source charts, 16 atlas slots. The lowest-priority
//! charts are evicted to the global field and carry the stale provenance label.
//! The gate is: no crash, no black frame, a labelled degraded region, and the
//! same 1080p budget as the 16-emitter scene.

use std::time::Instant;

use rheo_dzog::volumetric::ParticipatingMedium;
use rheo_dzog_render::level::observe_scene;
use rheo_dzog_render::room::{
    FieldChart, PhysicalMaterial, RoomCamera, RoomLight, RoomOptions, RoomRenderer, RoomScene,
    Sphere, field_chart_order,
};

const GI_DIMS: [usize; 3] = [24, 10, 24];
const OPTICS_DIMS: [usize; 3] = [4, 4, 4];
const SCATTER_DIMS: [usize; 3] = [32, 16, 32];
const LOCAL_DIMS: [usize; 3] = [4, 4, 4];
const WIDTH: u32 = 1920;
const HEIGHT: u32 = 1080;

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
        label: Some("scale32"),
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits::default(),
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::Performance,
        trace: wgpu::Trace::Off,
    }))
    .map_err(|error| format!("no GPU device: {error}"))
}

fn chart(min: [f32; 3], max: [f32; 3], index: usize, priority: f32) -> FieldChart {
    FieldChart {
        min,
        max,
        sources: 1u32 << index,
        priority,
        medium_density: 0.05,
        medium_radius: 0.55,
        medium_albedo: [1.0; 3],
        gi_material: rheo_dzog_render::room::ChartMaterial::Record(rheo_dzog_render::level::SyntheticMaterial { base: [0.6; 3], ..Default::default() }),
    }
}

fn scene() -> RoomScene {
    let room_min = [-8.0, 0.0, -8.0];
    let room_max = [8.0, 5.0, 8.0];
    let mut lights = Vec::with_capacity(32);
    let mut spheres = Vec::with_capacity(32);
    let mut field_charts = Vec::with_capacity(32);
    let mut index = 0usize;
    for zi in 0..8 {
        let z = -6.0 + zi as f32 * 2.0;
        for xi in 0..4 {
            let x = -6.0 + xi as f32 * 4.0;
            let color = if (zi + xi) % 2 == 0 {
                [1.0, 0.66, 0.32]
            } else {
                [0.55, 0.72, 1.0]
            };
            let position = [x, 2.8, z];
            lights.push(RoomLight {
                position,
                color,
                intensity: 1.2,
                radius: 0.10,
                direction: [0.0; 3],
                outer_cos: -1.0,
                inner_cos: -1.0,
                shadows: true,
                caustics: false,
                room: 0,
            });
            spheres.push(Sphere {
                center: position,
                radius: 0.09,
                material: PhysicalMaterial {
                    albedo: color,
                    emission: 3.0,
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
            field_charts.push(chart(
                [x - 0.55, 2.25, z - 0.55],
                [x + 0.55, 3.35, z + 0.55],
                index,
                (32 - index) as f32,
            ));
            index += 1;
        }
    }
    RoomScene {
        observed: None,
        camera: RoomCamera {
            position: [0.0, 1.7, -7.4],
            yaw: 0.0,
            pitch: 0.06,
            fov_deg: 70.0,
        },
        room_min,
        room_max,
        lights,
        panels: Vec::new(),
        optics: None,
        scatter: Some(ParticipatingMedium {
            density: 0.02,
            albedo: [0.9, 0.9, 0.95],
        }),
        local_scatter: None,
        field_charts,
        options: RoomOptions {
            fxaa: true,
            ..RoomOptions::default()
        },
        spheres,
        capsules: Vec::new(),
        side_room: None,
        portal: None,
        sectors: Vec::new(),
        portals: Vec::new(),
        sky: None,
        terrain: None,
        page_snapshot: None,
    }
}

fn render_image(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &mut RoomRenderer,
    scene: &RoomScene,
    width: u32,
    height: u32,
) -> Result<Vec<u8>, String> {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("scale32 output"),
        size: wgpu::Extent3d {
            width,
            height,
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
    renderer.render(device, queue, &view, width, height, scene)?;
    let padded = (width * 4).div_ceil(256) * 256;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("scale32 readback"),
        size: u64::from(padded * height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("scale32 copy"),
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
    Ok(rgba)
}

fn read_provenance(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &RoomRenderer,
    width: u32,
    height: u32,
) -> Result<Vec<[u8; 4]>, String> {
    let texture = renderer
        .provenance_texture()
        .ok_or_else(|| "provenance target missing".to_string())?;
    let padded = (width * 4).div_ceil(256) * 256;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("scale32 provenance readback"),
        size: u64::from(padded * height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("scale32 provenance copy"),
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
        .map_err(|error| format!("GPU map failed: {error}"))?;
    let mut bits = Vec::with_capacity((width * height) as usize);
    for row in 0..height as usize {
        let start = row * padded as usize;
        for pixel in mapped[start..start + (width * 4) as usize]
            .as_chunks::<4>()
            .0
        {
            bits.push([pixel[0], pixel[1], pixel[2], pixel[3]]);
        }
    }
    drop(mapped);
    readback.unmap();
    Ok(bits)
}

fn animate_lights(scene: &mut RoomScene, frame: u32) {
    let phase = frame as f32 * 0.045;
    for (index, light) in scene.lights.iter_mut().enumerate() {
        let base_x = -6.0 + (index % 4) as f32 * 4.0;
        let base_z = -6.0 + (index / 4) as f32 * 2.0;
        light.position[0] = base_x + 0.35 * (phase + index as f32).sin();
        light.position[2] = base_z + 0.35 * (phase * 0.7 + index as f32).cos();
        if let Some(sphere) = scene.spheres.get_mut(index) {
            sphere.center = light.position;
        }
    }
}

fn count_changed(a: &[u8], b: &[u8], threshold: u8) -> usize {
    a.chunks_exact(4)
        .zip(b.chunks_exact(4))
        .filter(|(left, right)| {
            (0..3).any(|channel| left[channel].abs_diff(right[channel]) > threshold)
        })
        .count()
}

fn main() -> Result<(), String> {
    let moving = std::env::var("MOVING_LIGHTS").is_ok();
    let authored = scene();
    let active = field_chart_order(&authored.field_charts).len();
    // One complex: the shell is observed geometry. The 32 lamp markers are an
    // implicit sphere section of the same frame, so a moving light moves its
    // boundary instead of forcing a scene rebuild.
    let lamps = authored.spheres.clone();
    let mut meshed = authored.clone();
    meshed.spheres.clear();
    let (mut scene, frame) = observe_scene(&meshed, 4.0, 48, GI_DIMS)?;
    scene.spheres = lamps;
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
    let mut frame = frame;
    frame.field.set_lights(&scene.lights, scene.camera.position);
    renderer.update_with_frame(&queue, &scene, &frame.field)?;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("scale32 bench"),
        size: wgpu::Extent3d {
            width: WIDTH,
            height: HEIGHT,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: renderer.format(),
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    for frame_index in 0..8u32 {
        if moving {
            animate_lights(&mut scene, frame_index);
            frame.field.set_lights(&scene.lights, scene.camera.position);
            renderer.update_with_frame(&queue, &scene, &frame.field)?;
        }
        renderer.render(&device, &queue, &view, WIDTH, HEIGHT, &scene)?;
    }
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|error| format!("GPU poll failed: {error}"))?;
    let frames = 120u32;
    let start = Instant::now();
    for frame_index in 0..frames {
        if moving {
            animate_lights(&mut scene, 8 + frame_index);
            frame.field.set_lights(&scene.lights, scene.camera.position);
            renderer.update_with_frame(&queue, &scene, &frame.field)?;
        }
        renderer.render(&device, &queue, &view, WIDTH, HEIGHT, &scene)?;
    }
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|error| format!("GPU poll failed: {error}"))?;
    let ms = start.elapsed().as_secs_f64() * 1000.0 / f64::from(frames);
    let mut samples = Vec::with_capacity(60);
    for frame_index in 0..60u32 {
        let frame_start = Instant::now();
        if moving {
            animate_lights(&mut scene, 128 + frame_index);
            frame.field.set_lights(&scene.lights, scene.camera.position);
            renderer.update_with_frame(&queue, &scene, &frame.field)?;
        }
        renderer.render(&device, &queue, &view, WIDTH, HEIGHT, &scene)?;
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("GPU poll failed: {error}"))?;
        samples.push(frame_start.elapsed().as_secs_f64() * 1000.0);
    }
    samples.sort_by(f64::total_cmp);
    let p95 = samples[((samples.len() - 1) as f64 * 0.95).round() as usize];

    let width = 1280u32;
    let height = 720u32;
    let mut evidence_room = scene.clone();
    evidence_room.options.fxaa = false;
    frame
        .field
        .set_lights(&evidence_room.lights, evidence_room.camera.position);
    renderer.update_with_frame(&queue, &evidence_room, &frame.field)?;
    let rgba = render_image(
        &device,
        &queue,
        &mut renderer,
        &evidence_room,
        width,
        height,
    )?;
    // The sphere section is the only thing that draws a lamp boundary. Render
    // the same observed shell without it: every changed pixel is lamp
    // geometry, so a silently dropped marker cannot pass on shell pixels.
    let mut no_lamps = evidence_room.clone();
    no_lamps.spheres.clear();
    renderer.update_with_frame(&queue, &no_lamps, &frame.field)?;
    let shell_only = render_image(
        &device,
        &queue,
        &mut renderer,
        &no_lamps,
        width,
        height,
    )?;
    let lamp_pixels = count_changed(&rgba, &shell_only, 6);
    let bright = rgba
        .chunks_exact(4)
        .filter(|pixel| pixel[0].max(pixel[1]).max(pixel[2]) > 200)
        .count();
    renderer.update_with_frame(&queue, &evidence_room, &frame.field)?;
    let bits = read_provenance(&device, &queue, &renderer, width, height)?;
    let mut stale = 0usize;
    let mut field = 0usize;
    let mut lit = 0usize;
    let mut provenance_view = vec![0u8; (width * height * 4) as usize];
    for (index, (pixel, bit)) in rgba.as_chunks::<4>().0.iter().zip(bits.iter()).enumerate() {
        if pixel[0].max(pixel[1]).max(pixel[2]) > 4 {
            lit += 1;
        }
        if bit[0] != 0 {
            field += 1;
        }
        if bit[1] != 0 {
            stale += 1;
        }
        let color: [u8; 4] = if bit[1] != 0 {
            [255, 180, 0, 255]
        } else if bit[0] != 0 {
            [255, 0, 255, 255]
        } else {
            [0, 0, 0, 255]
        };
        provenance_view[index * 4..index * 4 + 4].copy_from_slice(&color);
    }
    std::fs::create_dir_all("out").map_err(|error| format!("out dir: {error}"))?;
    image::save_buffer(
        "out/scale32.png",
        &rgba,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    image::save_buffer(
        "out/scale32_provenance.png",
        &provenance_view,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    println!(
        "scale32: moving {moving} lights {} charts {}/{} evicted {} lamp px {} bright {} 1080p {:.2} ms p95 {:.2} ms lit px {} field px {} stale px {} png out/scale32.png",
        scene.lights.len(),
        active,
        scene.field_charts.len(),
        scene.field_charts.len() - active,
        lamp_pixels,
        bright,
        ms,
        p95,
        lit,
        field,
        stale
    );
    if active != 16 || scene.field_charts.len() <= 16 {
        return Err("scale32 expected 16 active of 32 charts".into());
    }
    if stale == 0 {
        return Err("scale32 evicted charts were not labelled stale".into());
    }
    if lamp_pixels < 512 {
        return Err(format!(
            "scale32 sphere section drew {lamp_pixels} px; the lamp markers are missing"
        ));
    }
    if bright < 256 {
        return Err(format!(
            "scale32 has {bright} bright px; the emissive lamps are not lit"
        ));
    }
    if lit < (width * height) as usize / 2 {
        return Err("scale32 frame is mostly black".into());
    }
    Ok(())
}
