//! T3.31 fixed-camera dense/sparse GI parity fixture.
//!
//! `cargo run -p rheo-dzog-render --profile fast --example gi_parity`
//!
//! The same scene and page snapshot are rendered through the dense and sparse
//! room renderers at 320×180. The sparse atlas must match dense within a small
//! pixel tolerance, and the report must show the same scene counts.

use rheo_dzog::volumetric::ParticipatingMedium;
use rheo_dzog_render::level::{observe_scene, observe_scene_lod};
use rheo_dzog_render::pages::PageLod;
use rheo_dzog_render::room::{
    FieldChart, PageSnapshot, PageState, Panel, PanelKind, PhysicalMaterial, RoomCamera, RoomLight,
    RoomOptions, RoomRenderer, RoomScene, Sphere,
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
        label: Some("gi_parity"),
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits::default(),
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::Performance,
        trace: wgpu::Trace::Off,
    }))
    .map_err(|error| format!("no GPU device: {error}"))
}

fn scene() -> RoomScene {
    let pages = (0..2)
        .flat_map(|x| {
            (0..2).flat_map(move |y| {
                (0..3).map(move |z| ([x, y, z], PageState::Resident, PageLod::Near))
            })
        })
        .collect();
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
        panels: vec![
            Panel {
                min: [0.0, 0.0, 11.9],
                max: [8.0, 6.0, 12.0],
                kind: PanelKind::Plain,
                base: [0.10, 0.16, 0.30],
                accent: [0.10, 0.16, 0.30],
                bullseye: 0.0,
            },
            Panel {
                min: [0.0, 0.0, 4.0],
                max: [2.2, 3.0, 4.1],
                kind: PanelKind::Plain,
                base: [0.5, 0.2, 0.1],
                accent: [0.5, 0.2, 0.1],
                bullseye: 0.0,
            },
        ],
        optics: None,
        scatter: Some(ParticipatingMedium {
            density: 0.01,
            albedo: [0.8, 0.9, 1.0],
        }),
        local_scatter: None,
        field_charts: vec![FieldChart {
            min: [2.0, 1.0, 7.0],
            max: [6.0, 5.0, 11.0],
            sources: 1,
            priority: 1.0,
            medium_density: 0.04,
            medium_radius: 1.0,
            medium_albedo: [1.0; 3],
            gi_material: rheo_dzog_render::room::ChartMaterial::Record(rheo_dzog_render::level::SyntheticMaterial { base: [0.6; 3], ..Default::default() }),
        }],
        options: RoomOptions {
            fxaa: false,
            ..RoomOptions::default()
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
        page_snapshot: Some(PageSnapshot {
            frame: rheo_dzog_render::pages::FieldFrame::default(),
            page_size: 4.0,
            pages,
        }),
    }
}

fn render_image(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &mut RoomRenderer,
    scene: &RoomScene,
) -> Result<Vec<u8>, String> {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("gi_parity output"),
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
    renderer.update(queue, scene)?;
    let report = renderer.render(device, queue, &view, WIDTH, HEIGHT, scene)?;
    let geometry_ok = if scene.observed.is_some() {
        report.observed_triangles != 0
    } else {
        report.panels != 0
    };
    if !report.field_on || report.lights != 1 || !geometry_ok {
        return Err(format!("gi_parity report mismatch: {report:?}"));
    }
    let padded = (WIDTH * 4).div_ceil(256) * 256;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("gi_parity readback"),
        size: u64::from(padded * HEIGHT),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("gi_parity copy"),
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

fn main() -> Result<(), String> {
    let (device, queue) = headless_device()?;
    let authored = scene();
    let (scene, _frame) = observe_scene(&authored, 4.0, 24, GI_DIMS)?;
    let mut dense = RoomRenderer::new(
        &device,
        &queue,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        GI_DIMS,
        [4, 4, 4],
        [8, 8, 8],
        [4, 4, 4],
    )?;
    let mut sparse = RoomRenderer::new_sparse(
        &device,
        &queue,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        GI_DIMS,
        [4, 4, 4],
        [8, 8, 8],
        [4, 4, 4],
    )?;
    let dense_image = render_image(&device, &queue, &mut dense, &scene)?;
    let sparse_image = render_image(&device, &queue, &mut sparse, &scene)?;
    std::fs::create_dir_all("out").map_err(|error| format!("out dir: {error}"))?;
    image::save_buffer(
        "out/t3_31_gi_parity.png",
        &sparse_image,
        WIDTH,
        HEIGHT,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    let (mean, max, changed) = difference(&dense_image, &sparse_image);
    println!(
        "gi_parity: {WIDTH}x{HEIGHT} dense {} B sparse {} B mean {mean:.4} max {max} >6 px {changed} png out/t3_31_gi_parity.png",
        dense.gi_memory_bytes(),
        sparse.gi_memory_bytes()
    );
    if mean > 0.5 || max > 32 || changed > (WIDTH * HEIGHT) as usize / 100 {
        return Err(format!(
            "gi_parity diverged: mean {mean:.4} max {max} changed {changed}"
        ));
    }

    // The observed coarse-LOD control: every page is projected stale/far
    // through the same complex, so the coarse fallback is measured on the
    // production path rather than on the analytic room.
    let (lod_scene, _lod_frame) = observe_scene_lod(&authored, 4.0, 24, GI_DIMS)?;
    // Fresh renderers: a reused sparse renderer retains stale coarse GI after
    // the page state changes, which is a separate (recorded) residency bug.
    let mut dense_lod_renderer = RoomRenderer::new(
        &device,
        &queue,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        GI_DIMS,
        [4, 4, 4],
        [8, 8, 8],
        [4, 4, 4],
    )?;
    let mut sparse_lod_renderer = RoomRenderer::new_sparse(
        &device,
        &queue,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        GI_DIMS,
        [4, 4, 4],
        [8, 8, 8],
        [4, 4, 4],
    )?;
    let dense_lod = render_image(&device, &queue, &mut dense_lod_renderer, &lod_scene)?;
    let sparse_lod = render_image(&device, &queue, &mut sparse_lod_renderer, &lod_scene)?;
    image::save_buffer(
        "out/t3_31_gi_lod_dense.png",
        &dense_lod,
        WIDTH,
        HEIGHT,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    image::save_buffer(
        "out/t3_31_gi_lod.png",
        &sparse_lod,
        WIDTH,
        HEIGHT,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    let (lod_mean, lod_max, lod_changed) = difference(&dense_lod, &sparse_lod);
    println!(
        "gi_parity LOD: mean {lod_mean:.4} max {lod_max} >6 px {lod_changed} png out/t3_31_gi_lod.png"
    );
    if lod_mean > 4.0 || lod_max > 128 || sparse_lod.iter().all(|&value| value == 0) {
        return Err(format!(
            "gi_parity LOD diverged: mean {lod_mean:.4} max {lod_max} changed {lod_changed}"
        ));
    }
    Ok(())
}

fn difference(a: &[u8], b: &[u8]) -> (f64, u32, usize) {
    let mut sum = 0u64;
    let mut max = 0u32;
    let mut changed = 0usize;
    for (left, right) in a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0.iter()) {
        let mut pixel_changed = false;
        for channel in 0..3 {
            let diff = left[channel].abs_diff(right[channel]) as u32;
            sum += u64::from(diff);
            max = max.max(diff);
            pixel_changed |= diff > 6;
        }
        changed += usize::from(pixel_changed);
    }
    (sum as f64 / (WIDTH * HEIGHT * 3) as f64, max, changed)
}
