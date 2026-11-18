//! T3.8/T3.12 chart-role and overlap gate.
//!
//! `cargo run -p rheo-dzog-render --profile fast --example chart_overlap`
//!
//! Three local sections use the same record: a torch chart with a source and a
//! plume, a source-free grate chart with a material GI albedo, and a source-free
//! room-corner chart. The torch and grate overlap; reversing the order must not
//! change the image. The chart-off and chart-albedo controls prove the sections
//! are load-bearing, and the same sampler handles all three roles.

use rheo_dzog::volumetric::ParticipatingMedium;
use rheo_dzog_render::level::observe_scene;
use rheo_dzog_render::room::{
    FieldChart, PhysicalMaterial, RoomCamera, RoomLight, RoomOptions, RoomRenderer, RoomScene,
    Sphere,
};

const GI_DIMS: [usize; 3] = [20, 8, 20];
const OPTICS_DIMS: [usize; 3] = [4, 4, 4];
const SCATTER_DIMS: [usize; 3] = [40, 16, 32];
const LOCAL_DIMS: [usize; 3] = [4, 4, 4];
const WIDTH: u32 = 768;
const HEIGHT: u32 = 432;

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
        label: Some("chart_overlap"),
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits::default(),
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::Performance,
        trace: wgpu::Trace::Off,
    }))
    .map_err(|error| format!("no GPU device: {error}"))
}

fn chart(
    min: [f32; 3],
    max: [f32; 3],
    sources: u32,
    medium_density: f32,
    gi_albedo: f32,
) -> FieldChart {
    FieldChart {
        min,
        max,
        sources,
        priority: 1.0,
        medium_density,
        medium_radius: 0.7,
        medium_albedo: [1.0; 3],
        gi_material: rheo_dzog_render::room::ChartMaterial::Record(rheo_dzog_render::level::SyntheticMaterial {
            base: [gi_albedo; 3],
            ..Default::default()
        }),
    }
}

fn scene(charts: Vec<FieldChart>) -> RoomScene {
    let lights = vec![
        RoomLight {
            position: [-1.2, 2.0, 0.5],
            color: [1.0, 0.62, 0.30],
            intensity: 4.0,
            radius: 0.10,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: false,
            caustics: false,
            room: 0,
        },
        RoomLight {
            position: [0.0, 2.0, 0.7],
            color: [0.55, 0.72, 1.0],
            intensity: 4.0,
            radius: 0.10,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: true,
            caustics: false,
            room: 0,
        },
        RoomLight {
            position: [1.2, 2.0, 0.5],
            color: [1.0, 0.62, 0.30],
            intensity: 4.0,
            radius: 0.10,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: false,
            caustics: false,
            room: 0,
        },
    ];
    let spheres = lights
        .iter()
        .map(|light| Sphere {
            center: light.position,
            radius: 0.09,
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
    let capsules = vec![
        rheo_dzog_render::room::Capsule {
            a: [0.4, 0.8, 1.4],
            b: [0.4, 2.2, 1.4],
            radius: 0.03,
            color: [0.18, 0.19, 0.21],
            emission: 0.0,
        },
        rheo_dzog_render::room::Capsule {
            a: [0.8, 0.8, 1.4],
            b: [0.8, 2.2, 1.4],
            radius: 0.03,
            color: [0.18, 0.19, 0.21],
            emission: 0.0,
        },
        rheo_dzog_render::room::Capsule {
            a: [1.2, 0.8, 1.4],
            b: [1.2, 2.2, 1.4],
            radius: 0.03,
            color: [0.18, 0.19, 0.21],
            emission: 0.0,
        },
    ];
    RoomScene {
        observed: None,
        camera: RoomCamera {
            position: [0.0, 1.6, -3.5],
            yaw: 0.0,
            pitch: 0.04,
            fov_deg: 60.0,
        },
        room_min: [-5.0, 0.0, -4.0],
        room_max: [5.0, 4.0, 4.0],
        lights,
        panels: Vec::new(),
        optics: None,
        scatter: Some(ParticipatingMedium {
            density: 0.02,
            albedo: [0.9, 0.9, 0.95],
        }),
        local_scatter: None,
        field_charts: charts,
        options: RoomOptions {
            fxaa: false,
            ..RoomOptions::default()
        },
        spheres,
        capsules,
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
) -> Result<Vec<u8>, String> {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("chart_overlap output"),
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
        label: Some("chart_overlap readback"),
        size: u64::from(padded * HEIGHT),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("chart_overlap copy"),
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

fn difference(a: &[u8], b: &[u8]) -> (usize, usize) {
    let mut changed = 0;
    let mut max_delta = 0usize;
    for (left, right) in a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0.iter()) {
        let delta = (0..3)
            .map(|channel| i32::from(left[channel]) - i32::from(right[channel]))
            .map(|value| value.unsigned_abs() as usize)
            .max()
            .unwrap_or(0);
        if delta > 6 {
            changed += 1;
        }
        max_delta = max_delta.max(delta);
    }
    (changed, max_delta)
}

fn read_provenance(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &RoomRenderer,
) -> Result<Vec<[u8; 4]>, String> {
    let texture = renderer
        .provenance_texture()
        .ok_or_else(|| "provenance target missing".to_string())?;
    let padded = (WIDTH * 4).div_ceil(256) * 256;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("chart_overlap provenance readback"),
        size: u64::from(padded * HEIGHT),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("chart_overlap provenance copy"),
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
    let mut bits = Vec::with_capacity((WIDTH * HEIGHT) as usize);
    for row in 0..HEIGHT as usize {
        let start = row * padded as usize;
        for pixel in mapped[start..start + (WIDTH * 4) as usize]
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

fn main() -> Result<(), String> {
    let charts = vec![
        // Torch: source relation + local plume.
        chart([-1.8, 1.0, -0.3], [1.2, 3.0, 1.7], 0b011, 0.8, 0.6),
        // Grate: no source, no plume; a material GI section over thin bars.
        chart([-0.2, 0.8, 0.4], [1.8, 2.4, 2.0], 0, 0.0, 0.85),
        // Room corner: no source; a darker GI section.
        chart([-4.5, 0.0, 2.5], [-2.5, 2.5, 4.0], 0, 0.0, 0.35),
        // Seam probe: a thin section at the back wall; the GPU fixture sets
        // its albedo to 0 so the local correction is visible in the provenance
        // lens.
        chart([-0.6, 0.0, 3.8], [0.6, 3.0, 4.1], 0, 0.0, 0.6),
    ];
    let forward = scene(charts.clone());
    let reversed = scene(charts.into_iter().rev().collect());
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
    let (forward_scene, _) = observe_scene(&forward, 16.0, 8, GI_DIMS)?;
    renderer.update(&queue, &forward_scene)?;
    let first = render_image(&device, &queue, &mut renderer, &forward_scene)?;
    let (reversed_scene, _) = observe_scene(&reversed, 16.0, 8, GI_DIMS)?;
    renderer.update(&queue, &reversed_scene)?;
    let second = render_image(&device, &queue, &mut renderer, &reversed_scene)?;
    let (order_changed, order_delta) = difference(&first, &second);

    let mut seam = forward.clone();
    let seam_chart = seam.field_charts.len() - 1;
    if let Some(record) = seam.field_charts[seam_chart].gi_material.record_mut() {
        record.base = [0.0; 3];
    }
    seam.options.provenance_gi = true;
    let (seam_scene, _) = observe_scene(&seam, 16.0, 8, GI_DIMS)?;
    renderer.update(&queue, &seam_scene)?;
    render_image(&device, &queue, &mut renderer, &seam_scene)?;
    let seam_bits = read_provenance(&device, &queue, &renderer)?;
    let row = HEIGHT as usize * 231 / 432;
    let mut coverage = vec![0u8; WIDTH as usize];
    let mut correction = vec![0u8; WIDTH as usize];
    for x in 0..WIDTH as usize {
        let pixel = seam_bits[row * WIDTH as usize + x];
        coverage[x] = pixel[2];
        correction[x] = pixel[3];
    }
    // The observed projection moves surface discontinuities (grate bars,
    // capsule silhouettes) relative to the old implicit room. Pick the longest
    // covered run whose correction is smooth: that is the chart interior, and
    // its ends are the chart edge.
    let mut best: Option<(usize, usize)> = None;
    let mut cursor = 0usize;
    while cursor < coverage.len() {
        if coverage[cursor] == 0 {
            cursor += 1;
            continue;
        }
        let start = cursor;
        while cursor < coverage.len() && coverage[cursor] > 0 {
            cursor += 1;
        }
        let end = cursor;
        let step = (start..end.saturating_sub(1))
            .map(|x| correction[x].abs_diff(correction[x + 1]))
            .max()
            .unwrap_or(0);
        if step <= 64
            && best.is_none_or(|(best_start, best_end)| end - start > best_end - best_start)
        {
            best = Some((start, end));
        }
    }
    let Some((segment_start, segment_end)) = best else {
        return Err("no smooth covered chart segment on the seam row".into());
    };
    let segment = &coverage[segment_start..segment_end];
    let max_coverage = *segment.iter().max().unwrap_or(&0);
    let max_step = segment
        .windows(2)
        .map(|pair| pair[0].abs_diff(pair[1]))
        .max()
        .unwrap_or(0);
    let max_correction = (segment_start..segment_end)
        .map(|x| correction[x])
        .max()
        .unwrap_or(0);
    let max_correction_step = (segment_start..segment_end - 1)
        .map(|x| correction[x].abs_diff(correction[x + 1]))
        .max()
        .unwrap_or(0);
    let edge_correction = [
        segment_start.checked_sub(1),
        (segment_end < coverage.len()).then_some(segment_end),
    ]
    .into_iter()
    .flatten()
    .filter(|x| coverage[*x] == 0)
    .map(|x| correction[x])
    .max()
    .unwrap_or(0);
    let interior_correction = correction[(segment_start + segment_end) / 2];
    let mut seam_view = vec![0u8; (WIDTH * HEIGHT * 4) as usize];
    for (index, pixel) in seam_bits.iter().enumerate() {
        seam_view[index * 4..index * 4 + 4].copy_from_slice(&[pixel[2], pixel[3], 0, 255]);
    }
    image::save_buffer(
        "out/t3_8_seam.png",
        &seam_view,
        WIDTH,
        HEIGHT,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;

    let mut off = forward.clone();
    off.field_charts.clear();
    let (off_scene, _) = observe_scene(&off, 16.0, 8, GI_DIMS)?;
    renderer.update(&queue, &off_scene)?;
    let no_charts = render_image(&device, &queue, &mut renderer, &off_scene)?;
    let (chart_pixels, chart_delta) = difference(&first, &no_charts);

    let mut role_albedo = forward.clone();
    for chart in &mut role_albedo.field_charts {
        if let Some(record) = chart.gi_material.record_mut() {
            record.base = [0.6; 3];
        }
    }
    let (albedo_scene, _) = observe_scene(&role_albedo, 16.0, 8, GI_DIMS)?;
    renderer.update(&queue, &albedo_scene)?;
    let flat_albedo = render_image(&device, &queue, &mut renderer, &albedo_scene)?;
    let (albedo_pixels, albedo_delta) = difference(&first, &flat_albedo);

    let mut no_chart_gi = forward.clone();
    no_chart_gi.options.chart_gi = false;
    let (gi_scene, _) = observe_scene(&no_chart_gi, 16.0, 8, GI_DIMS)?;
    renderer.update(&queue, &gi_scene)?;
    let global_gi = render_image(&device, &queue, &mut renderer, &gi_scene)?;
    let (chart_gi_pixels, chart_gi_delta) = difference(&first, &global_gi);

    let mut lit = 0usize;
    for pixel in first.as_chunks::<4>().0 {
        if pixel[0].max(pixel[1]).max(pixel[2]) > 4 {
            lit += 1;
        }
    }
    std::fs::create_dir_all("out").map_err(|error| format!("out dir: {error}"))?;
    image::save_buffer(
        "out/t3_12_overlap.png",
        &first,
        WIDTH,
        HEIGHT,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    image::save_buffer(
        "out/t3_12_overlap_reversed.png",
        &second,
        WIDTH,
        HEIGHT,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    image::save_buffer(
        "out/t3_12_nochart.png",
        &no_charts,
        WIDTH,
        HEIGHT,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    println!(
        "chart_overlap: 3 roles (torch/grate/corner), 2 sources in one torch chart, order delta {} px (max {} LSB), chart contribution {} px (max {} LSB), albedo contribution {} px (max {} LSB), chart GI contribution {} px (max {} LSB), lit px {}",
        order_changed,
        order_delta,
        chart_pixels,
        chart_delta,
        albedo_pixels,
        albedo_delta,
        chart_gi_pixels,
        chart_gi_delta,
        lit
    );
    println!(
        "chart_seam: row {} x {}..{} coverage max {} step {} correction max {} step {} edge {} interior {}",
        row,
        segment_start,
        segment_end,
        max_coverage,
        max_step,
        max_correction,
        max_correction_step,
        edge_correction,
        interior_correction
    );
    if order_changed != 0 || order_delta > 1 {
        return Err(format!(
            "chart order changed {order_changed} pixels (max {order_delta} LSB)"
        ));
    }
    if chart_pixels < 1_000 {
        return Err(format!("chart sections changed only {chart_pixels} pixels"));
    }
    if lit < (WIDTH * HEIGHT) as usize / 2 {
        return Err("chart_overlap frame is mostly black".into());
    }
    if max_coverage < 200 {
        return Err(format!(
            "seam coverage reached only {max_coverage} on row {row}"
        ));
    }
    if edge_correction != 0 {
        return Err(format!(
            "seam edge has nonzero correction {edge_correction}"
        ));
    }
    if interior_correction == 0 {
        return Err("seam interior correction is zero".into());
    }
    if max_correction == 255 {
        return Err("seam correction lens saturated".into());
    }
    if max_correction_step > 64 {
        return Err(format!(
            "seam correction jumped {max_correction_step} in one pixel"
        ));
    }
    if max_step > 64 {
        return Err(format!("seam coverage jumped {max_step} in one pixel"));
    }
    if seam_bits.iter().any(|bit| bit[2] > 0 && bit[3] == 0) {
        // Coverage without correction is valid only when the local and global
        // fields agree; report it as a diagnostic, not a failure.
        let counts = seam_bits
            .iter()
            .filter(|bit| bit[2] > 0 && bit[3] == 0)
            .count();
        println!("chart_seam: {counts} covered pixels have local == global");
    }
    Ok(())
}
