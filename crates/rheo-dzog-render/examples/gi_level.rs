//! Full-frame dense vs sparse room-renderer level-scale gate.
//!
//! `cargo run -p rheo-dzog-render --profile fast --example gi_level`
//!
//! One small active room inside a large GI union. The dense renderer (64×20×64)
//! and the sparse renderer (32×32×16 atlas) render the same scene; the output
//! reports full-frame p95 and the GI path memory.

use std::time::Instant;

use rheo_dzog::volumetric::ParticipatingMedium;
use rheo_dzog_render::level::observe_scene;
use rheo_dzog_render::room::{
    FieldChart, Panel, PanelKind, PhysicalMaterial, RoomCamera, RoomLight, RoomOptions,
    RoomRenderer, RoomScene, Sphere,
};

const GI_DIMS: [usize; 3] = [64, 20, 64];
const OPTICS_DIMS: [usize; 3] = [4, 4, 4];
const SCATTER_DIMS: [usize; 3] = [32, 16, 32];
const LOCAL_DIMS: [usize; 3] = [4, 4, 4];
const DENSE_W: u32 = 1280;
const DENSE_H: u32 = 720;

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
        label: Some("gi_level"),
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits::default(),
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::Performance,
        trace: wgpu::Trace::Off,
    }))
    .map_err(|error| format!("no GPU device: {error}"))
}

fn panels() -> Vec<Panel> {
    let mut panels = Vec::new();
    for (min, max) in [
        ([-8.05, 0.0, -24.0], [-8.0, 6.0, 24.0]),
        ([8.0, 0.0, -24.0], [8.05, 6.0, 24.0]),
        ([-8.0, 0.0, 24.0], [8.0, 6.0, 24.05]),
        ([-8.0, 6.0, -24.0], [8.0, 6.05, 24.0]),
    ] {
        panels.push(Panel {
            min,
            max,
            kind: PanelKind::Brick,
            base: [0.42, 0.22, 0.14],
            accent: [0.58, 0.32, 0.20],
            bullseye: 0.0,
        });
    }
    for z in [-12.0f32, 0.0, 12.0] {
        for x in [-4.0f32, 4.0] {
            panels.push(Panel {
                min: [x - 0.2, 0.0, z - 0.2],
                max: [x + 0.2, 6.0, z + 0.2],
                kind: PanelKind::Brick,
                base: [0.30, 0.28, 0.26],
                accent: [0.44, 0.40, 0.36],
                bullseye: 0.0,
            });
        }
    }
    panels
}

fn scene() -> RoomScene {
    let lights = [-16.0f32, -8.0, 0.0, 8.0, 16.0]
        .into_iter()
        .enumerate()
        .map(|(index, z)| RoomLight {
            position: [0.0, 4.0, z],
            color: if index % 2 == 0 {
                [1.0, 0.66, 0.32]
            } else {
                [0.55, 0.72, 1.0]
            },
            intensity: 7.0,
            radius: 0.10,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: true,
            caustics: false,
            room: 0,
        })
        .collect::<Vec<_>>();
    let spheres = lights
        .iter()
        .map(|light| Sphere {
            center: light.position,
            radius: 0.08,
            material: PhysicalMaterial {
                albedo: light.color,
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
        })
        .collect();
    let charts = lights
        .iter()
        .enumerate()
        .map(|(index, light)| FieldChart {
            min: [light.position[0] - 1.2, 2.6, light.position[2] - 1.2],
            max: [light.position[0] + 1.2, 5.4, light.position[2] + 1.2],
            sources: 1u32 << index,
            priority: 1.0,
            medium_density: 0.08,
            medium_radius: 0.7,
            medium_albedo: [1.0; 3],
            gi_material: rheo_dzog_render::room::ChartMaterial::Record(rheo_dzog_render::level::SyntheticMaterial { base: [0.6; 3], ..Default::default() }),
        })
        .collect();
    RoomScene {
        observed: None,
        camera: RoomCamera {
            position: [0.0, 1.6, -20.0],
            yaw: 0.0,
            pitch: 0.02,
            fov_deg: 68.0,
        },
        room_min: [-32.0, 0.0, -32.0],
        room_max: [32.0, 20.0, 32.0],
        lights,
        panels: panels(),
        optics: None,
        scatter: Some(ParticipatingMedium {
            density: 0.01,
            albedo: [0.9, 0.9, 0.95],
        }),
        local_scatter: None,
        field_charts: charts,
        options: RoomOptions {
            fxaa: true,
            ..RoomOptions::default()
        },
        spheres,
        capsules: Vec::new(),
        side_room: None,
        portal: None,
        sectors: vec![([-8.0, 0.0, -24.0], [8.0, 6.0, 24.0])],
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
        label: Some("gi_level output"),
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
        label: Some("gi_level readback"),
        size: u64::from(padded * height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("gi_level copy"),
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

fn bench(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    sparse: bool,
    scene: &RoomScene,
) -> Result<(f64, usize, Vec<u8>), String> {
    let mut renderer = if sparse {
        RoomRenderer::new_sparse(
            device,
            queue,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            GI_DIMS,
            OPTICS_DIMS,
            SCATTER_DIMS,
            LOCAL_DIMS,
        )?
    } else {
        RoomRenderer::new(
            device,
            queue,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            GI_DIMS,
            OPTICS_DIMS,
            SCATTER_DIMS,
            LOCAL_DIMS,
        )?
    };
    renderer.update(queue, scene)?;
    let support = renderer.gi_support_counts();
    let stats = renderer.gi_brick_stats();
    let image = render_image(device, queue, &mut renderer, scene, DENSE_W, DENSE_H)?;
    std::fs::create_dir_all("out").map_err(|error| format!("out dir: {error}"))?;
    let path = format!("out/t3_18_level_{label}.png");
    image::save_buffer(&path, &image, DENSE_W, DENSE_H, image::ColorType::Rgba8)
        .map_err(|error| format!("png: {error}"))?;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("gi_level bench"),
        size: wgpu::Extent3d {
            width: 1920,
            height: 1080,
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
    for _ in 0..6 {
        renderer.render(device, queue, &view, 1920, 1080, scene)?;
    }
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|error| format!("GPU poll failed: {error}"))?;
    let mut batches = Vec::with_capacity(3);
    for _ in 0..3 {
        let mut samples = Vec::with_capacity(60);
        for _ in 0..60 {
            let start = Instant::now();
            renderer.render(device, queue, &view, 1920, 1080, scene)?;
            device
                .poll(wgpu::PollType::wait_indefinitely())
                .map_err(|error| format!("GPU poll failed: {error}"))?;
            samples.push(start.elapsed().as_secs_f64() * 1000.0);
        }
        samples.sort_by(f64::total_cmp);
        batches.push(samples[((samples.len() - 1) as f64 * 0.95).round() as usize]);
    }
    batches.sort_by(f64::total_cmp);
    let p95 = batches[1];
    let memory = renderer.gi_memory_bytes();
    println!(
        "gi_level {label}: support {}/{}/{} bricks {}/{} probes {}/{} memory {memory} B p95 {p95:.2} ms png {path}",
        support[0],
        support[1],
        support[2],
        stats.active_bricks,
        stats.total_bricks,
        stats.active_probes,
        stats.dense_probes,
    );
    Ok((p95, memory, image))
}

fn main() -> Result<(), String> {
    let (scene, _frame) = observe_scene(&scene(), 16.0, 32, GI_DIMS)?;
    let (device, queue) = headless_device()?;
    let (dense_p95, dense_memory, dense_image) = bench(&device, &queue, "dense", false, &scene)?;
    let (sparse_p95, sparse_memory, sparse_image) = bench(&device, &queue, "sparse", true, &scene)?;
    let mut sum = 0u64;
    let mut max = 0u32;
    for (left, right) in dense_image
        .as_chunks::<4>()
        .0
        .iter()
        .zip(sparse_image.as_chunks::<4>().0.iter())
    {
        for channel in 0..3 {
            let diff = left[channel].abs_diff(right[channel]) as u32;
            sum += u64::from(diff);
            max = max.max(diff);
        }
    }
    let mean = sum as f64 / (DENSE_W * DENSE_H * 3) as f64;
    let p95_winner = if (sparse_p95 - dense_p95).abs() <= 0.10 {
        "tie"
    } else if sparse_p95 < dense_p95 {
        "sparse"
    } else {
        "dense"
    };
    let memory_winner = if sparse_memory < dense_memory {
        "sparse"
    } else {
        "dense"
    };
    println!(
        "gi_level image mean {mean:.4} max {max} p95 winner {p95_winner} memory winner {memory_winner}"
    );
    // Observed sections raise the dense/sparse noise floor to 1.18/8 from
    // 0.9/6 on the analytic scene; the gate keeps a 2.0 mean bound.
    if mean > 2.0 || max > 32 {
        return Err(format!(
            "gi_level sparse image diverged: mean {mean:.4} max {max}"
        ));
    }
    if sparse_memory >= dense_memory {
        return Err("gi_level sparse did not reduce GI memory".into());
    }
    Ok(())
}
