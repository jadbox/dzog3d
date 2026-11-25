//! Forced fallback tiers. A missing observed target must keep the last upload,
//! label it stale, and still return a frame. A renderer that never had an
//! observed target falls back to the analytic scene rather than failing.

use rheo_dzog_render::level::{LevelAdapter, cut_opening, merge_levels};
use rheo_dzog_render::q2::Q2Level;
use rheo_dzog_render::room::{
    RenderReport, RoomCamera, RoomLight, RoomOptions, RoomRenderer, RoomScene, Sky,
};
use rheo_dzog_render::terrain::TerrainLevel;

const WIDTH: u32 = 480;
const HEIGHT: u32 = 270;

fn main() -> Result<(), String> {
    let pak = "/mnt/storage/opencode/q2demo/Install/Data/baseq2/pak0.pak";
    let hgt = "/mnt/storage/opencode/terrain/N46E007.hgt";
    let q2 = Q2Level::load_pak(pak, "demo1")?;
    let q2 = cut_opening(q2, [1250.0, -400.0, -1800.0], [1500.0, 600.0, 800.0]);
    let bytes = std::fs::read(hgt).map_err(|error| format!("read {hgt}: {error}"))?;
    let terrain = TerrainLevel::from_hgt_chunked(&bytes, "alps", 81, 12_000.0, 8)?;
    let merged = merge_levels(q2, terrain.level, [-6050.0, -900.0, -8400.0], 0.15);
    let mut adapter = LevelAdapter::new_with_pages(merged, 1024.0, 20)?;
    let camera = [900.0, 32.0, 320.0];
    adapter.update(camera, [0.0, 0.0, 1.0], 2500.0);
    adapter.flush();
    let frame = adapter.prepare(camera);
    let observed = adapter.observed_geometry_pages(&frame);
    let retained = observed.clone();

    let scene = RoomScene {
        residual: None,
        observed: Some(observed),
        camera: RoomCamera {
            position: camera,
            yaw: 90.0f32.to_radians(),
            pitch: 0.0,
            fov_deg: 75.0,
        },
        room_min: adapter.gi_min,
        room_max: adapter.gi_max,
        lights: vec![RoomLight {
            position: [camera[0], camera[1] + 32.0, camera[2]],
            color: [1.0, 0.94, 0.84],
            intensity: 30_000.0,
            radius: 8.0,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: true,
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
        sky: Some(Sky {
            sun_direction: [0.35, 0.8, 0.4],
            sun_color: [1.0, 0.95, 0.86],
            sun_intensity: 5.0,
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
    let mut renderer = make_renderer(&device, &queue, adapter.gi_dims)?;
    let mut scene = scene;
    let (report, dark) = render_once(&device, &queue, &mut renderer, &scene, &frame.field)?;
    println!(
        "observed: stale {} tris {} dark {:.4}",
        report.observed_stale, report.observed_triangles, dark
    );
    if report.observed_stale || report.observed_triangles == 0 {
        return Err("observed tier did not upload geometry".into());
    }

    scene.observed = None;
    let (report, dark_stale) = render_once(&device, &queue, &mut renderer, &scene, &frame.field)?;
    println!(
        "missing target: stale {} tris {} dark {:.4}",
        report.observed_stale, report.observed_triangles, dark_stale
    );
    if !report.observed_stale {
        return Err("missing observed target was not labelled stale".into());
    }
    if (dark_stale - dark).abs() > 0.02 || dark_stale > 0.05 {
        return Err("stale fallback did not preserve the frame".into());
    }

    renderer.set_observed_caps(1, 1);
    scene.observed = Some(retained.clone());
    let (report, dark_overflow) =
        render_once(&device, &queue, &mut renderer, &scene, &frame.field)?;
    println!(
        "oversized target: stale {} overflow {} tris {} dark {:.4}",
        report.observed_stale, report.observed_overflow, report.observed_triangles, dark_overflow
    );
    if !report.observed_overflow || !report.observed_stale {
        return Err("oversized observed target was not labelled as a fallback".into());
    }
    if report.observed_triangles == 0 || dark_overflow > 0.05 {
        return Err("oversized fallback lost the frame".into());
    }

    let mut broken = retained.clone();
    broken.nodes = std::sync::Arc::new(Vec::new());
    broken.page_roots.clear();
    broken.page_tri_base.clear();
    broken.generation = retained.generation.wrapping_add(1);
    renderer.set_observed_caps(1_048_576, 2_097_152);
    scene.observed = Some(broken);
    let (report, dark_bvh) = render_once(&device, &queue, &mut renderer, &scene, &frame.field)?;
    println!(
        "invalid bvh: stale {} invalid {} tris {} dark {:.4}",
        report.observed_stale, report.observed_bvh_invalid, report.observed_triangles, dark_bvh
    );
    if !report.observed_bvh_invalid || !report.observed_stale {
        return Err("invalid observed BVH was not labelled".into());
    }
    if report.observed_triangles == 0 || dark_bvh > 0.05 {
        return Err("invalid-BVH fallback lost the frame".into());
    }

    scene.observed = None;
    let mut cold = make_renderer(&device, &queue, adapter.gi_dims)?;
    let (report, dark_cold) = render_once(&device, &queue, &mut cold, &scene, &frame.field)?;
    println!(
        "cold base: stale {} tris {} dark {:.4}",
        report.observed_stale, report.observed_triangles, dark_cold
    );
    if report.observed_stale || report.observed_triangles != 0 {
        return Err("cold fallback reported the wrong tier".into());
    }

    // Device loss: rebuild on a fresh device and render the retained frame.
    drop(cold);
    drop(renderer);
    device.destroy();
    let (device, queue) = headless_device()?;
    let mut recovered = make_renderer(&device, &queue, adapter.gi_dims)?;
    scene.observed = Some(retained.clone());
    let (report, dark_recovered) =
        render_once(&device, &queue, &mut recovered, &scene, &frame.field)?;
    println!(
        "device recreated: stale {} tris {} dark {:.4}",
        report.observed_stale, report.observed_triangles, dark_recovered
    );
    if report.observed_triangles == 0 || dark_recovered > 0.05 {
        return Err("device-loss recovery lost the frame".into());
    }
    Ok(())
}

fn make_renderer(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    gi_dims: [usize; 3],
) -> Result<RoomRenderer, String> {
    RoomRenderer::new(
        device,
        queue,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        gi_dims,
        [4, 4, 4],
        [8, 8, 8],
        [4, 4, 4],
    )
}

fn render_once(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &mut RoomRenderer,
    scene: &RoomScene,
    frame: &rheo_dzog_render::field_scene::PreparedFrame,
) -> Result<(RenderReport, f64), String> {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("fallback tier output"),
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
    renderer.update_with_frame(queue, scene, frame)?;
    let report = renderer.render(device, queue, &view, WIDTH, HEIGHT, scene)?;
    let padded = (WIDTH * 4).div_ceil(256) * 256;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("fallback tier readback"),
        size: u64::from(padded * HEIGHT),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("fallback tier copy"),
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
    let mut dark = 0usize;
    let mut total = 0usize;
    for row in 0..HEIGHT as usize {
        let start = row * padded as usize;
        for column in 0..WIDTH as usize {
            let pixel = start + column * 4;
            if mapped[pixel].max(mapped[pixel + 1]).max(mapped[pixel + 2]) < 6 {
                dark += 1;
            }
            total += 1;
        }
    }
    Ok((report, dark as f64 / total as f64))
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
        label: Some("fallback_tiers"),
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits::default(),
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::Performance,
        trace: wgpu::Trace::Off,
    }))
    .map_err(|error| format!("no GPU device: {error}"))
}
