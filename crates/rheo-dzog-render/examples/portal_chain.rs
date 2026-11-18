//! Four-room / three-portal chain for the sector-less GI gate.
//!
//! `cargo run -p rheo-dzog-render --profile fast --example portal_chain`
//!
//! The room AABB is one long volume. Four sector AABBs and three z-plane
//! portals produce the support field; the GI cascade has no room-id branch.
//! The wall panels are visible geometry; the portals are open apertures.

use std::time::Instant;

use rheo_dzog::volumetric::ParticipatingMedium;
use rheo_dzog_render::level::observe_scene;
use rheo_dzog_render::room::{
    FieldChart, Panel, PanelKind, PhysicalMaterial, Portal, RoomCamera, RoomLight, RoomOptions,
    RoomRenderer, RoomScene, Sphere,
};

const GI_DIMS: [usize; 3] = [24, 10, 40];
const OPTICS_DIMS: [usize; 3] = [4, 4, 4];
const SCATTER_DIMS: [usize; 3] = [32, 16, 48];
const LOCAL_DIMS: [usize; 3] = [4, 4, 4];
const WIDTH: u32 = 1280;
const HEIGHT: u32 = 720;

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
        label: Some("portal_chain"),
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
    for z in [4.0f32, 8.0, 12.0] {
        for (min, max) in [
            ([-4.0, 0.0, z - 0.05], [-1.2, 5.0, z + 0.05]),
            ([1.2, 0.0, z - 0.05], [4.0, 5.0, z + 0.05]),
            ([-1.2, 3.0, z - 0.05], [1.2, 5.0, z + 0.05]),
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
    }
    panels
}

fn scene() -> RoomScene {
    let sectors = vec![
        ([-4.0, 0.0, -2.0], [4.0, 5.0, 4.0]),
        ([-4.0, 0.0, 4.0], [4.0, 5.0, 8.0]),
        ([-4.0, 0.0, 8.0], [4.0, 5.0, 12.0]),
        ([-4.0, 0.0, 12.0], [4.0, 5.0, 18.0]),
    ];
    let mut portals = [4.0f32, 8.0, 12.0]
        .into_iter()
        .map(|z| Portal {
            min: [-1.2, 0.0, z],
            max: [1.2, 3.0, z],
            openness: 1.0,
            axis: rheo_dzog_render::room::PortalAxis::Z,
        })
        .collect::<Vec<_>>();
    // A closed wall segment in the z = 8 wall; the breach fixture opens it and
    // removes the visible panel.
    portals.push(Portal {
        min: [0.6, 0.0, 8.0],
        max: [3.0, 3.0, 8.0],
        openness: 0.0,
        axis: rheo_dzog_render::room::PortalAxis::Z,
    });
    let mut lights = Vec::new();
    let mut spheres = Vec::new();
    let mut charts = Vec::new();
    for (index, z) in [1.0f32, 6.0, 10.0, 15.0].into_iter().enumerate() {
        let color = if index % 2 == 0 {
            [1.0, 0.66, 0.32]
        } else {
            [0.55, 0.72, 1.0]
        };
        lights.push(RoomLight {
            position: [0.0, 2.5, z],
            color,
            intensity: if index == 3 { 8.0 } else { 2.5 },
            radius: 0.10,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: true,
            caustics: false,
            room: index as u32,
        });
        spheres.push(Sphere {
            center: [0.0, 2.5, z],
            radius: 0.08,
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
        charts.push(FieldChart {
            min: [-0.7, 1.8, z - 0.7],
            max: [0.7, 3.2, z + 0.7],
            sources: 1u32 << index,
            priority: 1.0,
            medium_density: 0.08,
            medium_radius: 0.7,
            medium_albedo: [1.0; 3],
            gi_material: rheo_dzog_render::room::ChartMaterial::Record(rheo_dzog_render::level::SyntheticMaterial { base: [0.6; 3], ..Default::default() }),
        });
    }
    // Local sections around the apertures: no source, no plume; the local GI
    // channel refines the coarse support field at the doorway.
    for portal in &portals {
        charts.push(FieldChart {
            min: [portal.min[0] - 0.5, 0.0, portal.min[2] - 0.5],
            max: [portal.max[0] + 0.5, 3.2, portal.min[2] + 0.5],
            sources: 0,
            priority: 1.5,
            medium_density: 0.0,
            medium_radius: 0.7,
            medium_albedo: [1.0; 3],
            gi_material: rheo_dzog_render::room::ChartMaterial::Record(rheo_dzog_render::level::SyntheticMaterial { base: [0.7; 3], ..Default::default() }),
        });
    }
    RoomScene {
        observed: None,
        camera: RoomCamera {
            position: [0.0, 1.6, -1.2],
            yaw: 0.0,
            pitch: 0.04,
            fov_deg: 65.0,
        },
        room_min: [-4.0, 0.0, -2.0],
        room_max: [4.0, 5.0, 18.0],
        lights,
        panels: panels(),
        optics: None,
        scatter: Some(ParticipatingMedium {
            density: 0.012,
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
        sectors,
        portals,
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
) -> Result<Vec<u8>, String> {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("portal_chain output"),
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
    let padded = (WIDTH * 4).div_ceil(256) * 256;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("portal_chain readback"),
        size: u64::from(padded * HEIGHT),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("portal_chain copy"),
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
    Ok(rgba)
}

fn difference(a: &[u8], b: &[u8]) -> usize {
    a.as_chunks::<4>()
        .0
        .iter()
        .zip(b.as_chunks::<4>().0.iter())
        .filter(|(left, right)| {
            (0..3).any(|channel| i32::from(left[channel]).abs_diff(i32::from(right[channel])) > 6)
        })
        .count()
}

fn main() -> Result<(), String> {
    let (scene, _frame) = observe_scene(&scene(), 4.0, 16, GI_DIMS)?;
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
    renderer.update(&queue, &scene)?;
    let support = renderer.gi_support_counts();
    let bricks = renderer.gi_brick_stats();
    let brick_table = renderer.gi_brick_table().len();
    let image = render_image(&device, &queue, &mut renderer, &scene)?;
    std::fs::create_dir_all("out").map_err(|error| format!("out dir: {error}"))?;
    image::save_buffer(
        "out/t3_18_chain.png",
        &image,
        WIDTH,
        HEIGHT,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;

    let mut no_support = scene.clone();
    no_support.options.gi_support = false;
    renderer.update(&queue, &no_support)?;
    let all_free = render_image(&device, &queue, &mut renderer, &no_support)?;
    let support_pixels = difference(&image, &all_free);

    let mut closed = scene.clone();
    closed.portals[1].openness = 0.0;
    renderer.update(&queue, &closed)?;
    let closed_image = render_image(&device, &queue, &mut renderer, &closed)?;
    let aperture_pixels = difference(&image, &closed_image);

    let mut half = scene.clone();
    half.portals[1].openness = 0.5;
    renderer.update(&queue, &half)?;
    let half_image = render_image(&device, &queue, &mut renderer, &half)?;
    let half_support = renderer.gi_support_counts();
    let half_pixels = difference(&image, &half_image);
    let half_to_closed = difference(&half_image, &closed_image);

    let mut sweep = Vec::new();
    let mut previous: Option<Vec<u8>> = None;
    for openness in [0.0f32, 0.25, 0.5, 0.75, 1.0] {
        let mut door = scene.clone();
        door.portals[1].openness = openness;
        renderer.update(&queue, &door)?;
        let frame = render_image(&device, &queue, &mut renderer, &door)?;
        if let Some(previous) = &previous {
            sweep.push(difference(&frame, previous));
        }
        previous = Some(frame);
    }

    let mut no_chart_gi = scene.clone();
    no_chart_gi.options.chart_gi = false;
    renderer.update(&queue, &no_chart_gi)?;
    let global_gi = render_image(&device, &queue, &mut renderer, &no_chart_gi)?;
    let chart_gi_pixels = difference(&image, &global_gi);

    // A higher-resolution solve of the same support field is the convergence
    // reference, not a second transport law.
    let mut reference = RoomRenderer::new(
        &device,
        &queue,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        [48, 20, 60],
        OPTICS_DIMS,
        SCATTER_DIMS,
        LOCAL_DIMS,
    )?;
    reference.update(&queue, &scene)?;
    let reference_image = render_image(&device, &queue, &mut reference, &scene)?;
    let reference_pixels = difference(&image, &reference_image);
    let reference_support = reference.gi_support_counts();

    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("portal_chain bench"),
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
    for _ in 0..8 {
        renderer.render(&device, &queue, &view, 1920, 1080, &scene)?;
    }
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|error| format!("GPU poll failed: {error}"))?;
    let frames = 120u32;
    let start = Instant::now();
    for _ in 0..frames {
        renderer.render(&device, &queue, &view, 1920, 1080, &scene)?;
    }
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|error| format!("GPU poll failed: {error}"))?;
    let ms = start.elapsed().as_secs_f64() * 1000.0 / f64::from(frames);
    let mut samples = Vec::with_capacity(60);
    for _ in 0..60 {
        let frame_start = Instant::now();
        renderer.render(&device, &queue, &view, 1920, 1080, &scene)?;
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("GPU poll failed: {error}"))?;
        samples.push(frame_start.elapsed().as_secs_f64() * 1000.0);
    }
    samples.sort_by(f64::total_cmp);
    let p95 = samples[((samples.len() - 1) as f64 * 0.95).round() as usize];

    // Full-frame dense-vs-sparse room-renderer gate on the same 4-room chain.
    let mut sparse = RoomRenderer::new_sparse(
        &device,
        &queue,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        GI_DIMS,
        OPTICS_DIMS,
        SCATTER_DIMS,
        LOCAL_DIMS,
    )?;
    sparse.update(&queue, &scene)?;
    let sparse_image = render_image(&device, &queue, &mut sparse, &scene)?;
    image::save_buffer(
        "out/t3_18_chain_sparse.png",
        &sparse_image,
        WIDTH,
        HEIGHT,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("sparse png: {error}"))?;
    let sparse_difference = difference(&image, &sparse_image);
    let sparse_support = sparse.gi_support_counts();
    let sparse_bricks = sparse.gi_brick_stats();
    let sparse_memory = sparse.gi_memory_bytes();
    for _ in 0..8 {
        sparse.render(&device, &queue, &view, 1920, 1080, &scene)?;
    }
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|error| format!("GPU poll failed: {error}"))?;
    let mut sparse_samples = Vec::with_capacity(60);
    for _ in 0..60 {
        let frame_start = Instant::now();
        sparse.render(&device, &queue, &view, 1920, 1080, &scene)?;
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("GPU poll failed: {error}"))?;
        sparse_samples.push(frame_start.elapsed().as_secs_f64() * 1000.0);
    }
    sparse_samples.sort_by(f64::total_cmp);
    let sparse_p95 = sparse_samples[((sparse_samples.len() - 1) as f64 * 0.95).round() as usize];

    let mut breach = scene.clone();
    breach.portals[3].openness = 1.0;
    breach
        .panels
        .retain(|panel| !(panel.min[2] > 7.9 && panel.max[2] < 8.1 && panel.min[0] > 1.0));
    renderer.update(&queue, &breach)?;
    let breach_image = render_image(&device, &queue, &mut renderer, &breach)?;
    let breach_support = renderer.gi_support_counts();
    let breach_pixels = difference(&image, &breach_image);
    if breach_pixels < 100 {
        return Err(format!("breach changed only {breach_pixels} pixels"));
    }

    println!(
        "portal_chain: sectors {} portals {} charts {} support {}/{}/{} bricks {}/{} probes {}/{} bytes {}/{} support px {} aperture px {} half {}/{}/{} half px {} half-closed px {} sweep {:?} breach {}/{}/{} px {} chart gi px {} reference {}/{}/{} px {} 1080p {ms:.2} ms p95 {p95:.2} ms png out/t3_18_chain.png",
        scene.sectors.len(),
        scene.portals.len(),
        scene.field_charts.len(),
        support[0],
        support[1],
        support[2],
        bricks.active_bricks,
        bricks.total_bricks,
        bricks.active_probes,
        bricks.dense_probes,
        bricks.dense_bytes,
        bricks.sparse_bytes,
        support_pixels,
        aperture_pixels,
        half_support[0],
        half_support[1],
        half_support[2],
        half_pixels,
        half_to_closed,
        sweep,
        breach_support[0],
        breach_support[1],
        breach_support[2],
        breach_pixels,
        chart_gi_pixels,
        reference_support[0],
        reference_support[1],
        reference_support[2],
        reference_pixels
    );
    let memory_winner = if sparse_memory < bricks.dense_bytes {
        "sparse"
    } else {
        "dense"
    };
    let p95_winner = if (sparse_p95 - p95).abs() <= 0.15 {
        "tie"
    } else if sparse_p95 < p95 {
        "sparse"
    } else {
        "dense"
    };
    println!(
        "portal_chain sparse: support {}/{}/{} bricks {}/{} active {} resident {} bytes {}/{} 1080p p95 {sparse_p95:.2}/{p95:.2} ms diff px {} winner memory {memory_winner} p95 {p95_winner} png out/t3_18_chain_sparse.png",
        sparse_support[0],
        sparse_support[1],
        sparse_support[2],
        sparse_bricks.active_bricks,
        sparse_bricks.total_bricks,
        sparse_bricks.active_probes,
        sparse.gi_brick_table().len(),
        sparse_memory,
        bricks.dense_bytes,
        sparse_difference
    );
    if sparse_difference > (WIDTH * HEIGHT) as usize / 100 {
        return Err(format!(
            "portal_chain sparse changed {sparse_difference} pixels"
        ));
    }
    if support[0] == 0 || support[1] == 0 || support[2] == 0 {
        return Err("portal_chain support is missing a role".into());
    }
    if bricks.active_bricks == 0 || bricks.active_probes == 0 {
        return Err("portal_chain active brick table is empty".into());
    }
    if brick_table != bricks.active_bricks {
        return Err("portal_chain brick table is not compacted".into());
    }
    if support_pixels < 500 {
        return Err(format!(
            "support field changed only {support_pixels} pixels"
        ));
    }
    if aperture_pixels < 100 {
        return Err(format!("middle door changed only {aperture_pixels} pixels"));
    }
    if half_pixels < 100 || half_to_closed < 100 {
        return Err(format!(
            "half-open door did not change the frame: {half_pixels}/{half_to_closed}"
        ));
    }
    if sweep.len() != 4 || sweep.contains(&0) {
        return Err(format!("door sweep did not change every step: {sweep:?}"));
    }

    if chart_gi_pixels < 100 {
        return Err(format!(
            "portal chart GI changed only {chart_gi_pixels} pixels"
        ));
    }
    if reference_pixels < 100 {
        return Err(format!(
            "high-resolution reference changed only {reference_pixels} pixels"
        ));
    }
    if p95 > 16.7 {
        return Err(format!("portal_chain p95 {p95:.2} over budget"));
    }
    if image.iter().all(|&value| value == 0) {
        return Err("portal_chain frame is black".into());
    }
    Ok(())
}
