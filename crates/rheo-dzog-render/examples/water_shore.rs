//! Water-shore Q2 level diagnostic: a watery Q2 material, bed, quay and far
//! bank at the inferred lake camera. Uses the product `new_sparse` renderer;
//! the dense constructor hangs on pipeline creation (>5 min, 18 GB RSS) and
//! must not be used for this fixture.
//! T3.33 controlled water boundary: a refractive surface over a floor,
//! rendered through the same observed-level renderer.

use rheo_dzog_render::level::{FieldComplex, LevelAdapter};
use rheo_dzog_render::q2::{LevelLeaf, LevelMaterial, LevelTriangle, Q2Level};
use rheo_dzog_render::room::{Panel, RoomCamera, RoomLight, RoomOptions, RoomRenderer, RoomScene, Sky};

const WIDTH: u32 = 1280;
const HEIGHT: u32 = 720;

fn main() -> Result<(), String> {
    let out = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "out/t3_33_water_refraction.png".into());
    let level = fixture_level();
    let t0 = std::time::Instant::now();
    let mut adapter = LevelAdapter::new(level)?;
    eprintln!("adapter {:?} dims {:?} bounds {:?}..{:?}", t0.elapsed(), adapter.gi_dims, adapter.gi_min, adapter.gi_max);
    let camera = [0.8, 0.6, -24.5];
    let yaw: f32 = std::f32::consts::PI - 0.35;
    let pitch: f32 = -0.08;
    let forward = [
        yaw.sin() * pitch.cos(),
        pitch.sin(),
        yaw.cos() * pitch.cos(),
    ];
    adapter.update(camera, forward, 2048.0);
    adapter.flush();
    let frame = adapter.prepare(camera);
    let observed = adapter.observed_geometry_pages(&frame);
    if rheo_env::var_os("RHEO_GLASS_DEBUG").is_some() {
        eprintln!(
            "probe: tris {} pages {} synthetic {}",
            observed.triangles.len(),
            observed.page_tri_base.len(),
            observed.synthetic.len()
        );
        if let Some(t) = observed.triangles.iter().find(|t| t.p0[3] > 0.5) {
            let slot = (-t.normal[3] - 2.0) as usize;
            eprintln!(
                "probe water: p0 {:.2} p2 {:.3} normal.w {:.2} slot {} medium {:.2} kind/pattern {}",
                t.p0[3],
                t.p2[3],
                t.normal[3],
                slot,
                observed.synthetic.get(slot).map_or(-1.0, |m| m.transmission),
                observed.synthetic.get(slot).map_or(-1, |m| m.kind as i32)
            );
            eprintln!(
                "probe level water geom: uv0 {:?} corner0 {:?} lm {:?} p2/page {:?}",
                t.uv0, t.corner_normals[0], t.p2, t.normal
            );
        } else {
            eprintln!("probe: no water triangle p0>0.5");
        }
    }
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
            position: [2.0, 2.5, -25.0],
            color: [1.0, 0.94, 0.84],
            intensity: 40.0,
            radius: 7.0,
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
            textures: true,
            surface_relief: true,
            ..RoomOptions::default()
        },
        spheres: Vec::new(),
        capsules: Vec::new(),
        side_room: None,
        portal: None,
        sectors: Vec::new(),
        portals: Vec::new(),
        sky: Some(Sky {
            sun_direction: [0.23, 0.62, -0.75],
            sun_color: [1.0, 0.86, 0.62],
            sun_intensity: 2.4,
            horizon_color: [0.75, 0.78, 0.80],
            zenith_color: [0.45, 0.55, 0.65],
            ground_color: [0.20, 0.22, 0.18],
            haze: 0.004,
            radiance_scale: 1.0,
        }),
        terrain: None,
        page_snapshot: None,
    };
    if rheo_env::var_os("RHEO_GLASS_DEBUG").is_some() {
        let water_mat = material("water", true).section();
        let bed_mat = material("bed", false).section();
        let mut field_scene = scene.clone();
        field_scene.observed = None;
        field_scene.panels = vec![
            Panel {
                min: [4.5, -1.75, -36.8],
                max: [14.8, -1.73, -22.4],
                material: water_mat,
                sample: None,
                solid: false,
            },
            Panel {
                min: [4.5, -3.0, -36.8],
                max: [14.8, -3.0, -22.4],
                material: bed_mat,
                sample: None,
                solid: false,
            },
        ];
        field_scene.room_min = [-4.0, -3.0, -36.8];
        field_scene.room_max = [16.0, 0.2, -22.4];
        if let Ok(mut complex) =
            FieldComplex::from_scene_sections(&field_scene, 16.0, 24, [16, 16, 16])
        {
            complex.update(camera, forward, 64.0);
            complex.flush();
            let frame = complex.prepare(camera);
            let obs = complex.observed_geometry_pages(&frame);
            eprintln!(
                "probe field: tris {} synthetic {}",
                obs.triangles.len(),
                obs.synthetic.len()
            );
            if let Some(t) = obs.triangles.iter().find(|t| t.p0[3] > 0.5) {
                let slot = (-t.normal[3] - 2.0) as usize;
                eprintln!(
                    "probe field water: p0 {:.2} p2 {:.3} nw {:.2} slot {} medium {:.2} kind {} uv0 {:?} corner0 {:?}",
                    t.p0[3],
                    t.p2[3],
                    t.normal[3],
                    slot,
                    obs.synthetic.get(slot).map_or(-1.0, |m| m.transmission),
                    obs.synthetic.get(slot).map_or(-1, |m| m.kind as i32),
                    t.uv0,
                    t.corner_normals[0]
                );
            }
        } else {
            eprintln!("probe field: FieldComplex build failed");
        }
    }
    let t1 = std::time::Instant::now();
    let (device, queue) = headless_device()?;
    eprintln!("device {:?}", t1.elapsed());
    let t2 = std::time::Instant::now();
    let mut renderer = RoomRenderer::new_sparse(
        &device,
        &queue,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        adapter.gi_dims,
        [4, 4, 4],
        [8, 8, 8],
        [4, 4, 4],
    )?;
    eprintln!("renderer {:?}", t2.elapsed());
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
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|error| format!("GPU poll: {error}"))?;
    let first = started.elapsed().as_secs_f64() * 1000.0;
    // Second frame: the chart, pipelines and static uploads are warm; this is
    // the steady frame cost, not the first-frame JIT/build.
    let warm_started = std::time::Instant::now();
    // Force a non-static frame so the renderer runs the full pass; a repeat of
    // the identical scene early-returns and times a no-op.
    let mut warm_scene = scene.clone();
    warm_scene.camera.yaw += 0.05;
    renderer.update_with_frame(&queue, &warm_scene, &frame.field)?;
    renderer.render(&device, &queue, &view, WIDTH, HEIGHT, &warm_scene)?;
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|error| format!("GPU poll: {error}"))?;
    let warm = warm_started.elapsed().as_secs_f64() * 1000.0;
    let rgba = read_rgba(&device, &queue, &texture)?;
    std::fs::create_dir_all("out").map_err(|error| format!("out: {error}"))?;
    image::save_buffer(&out, &rgba, WIDTH, HEIGHT, image::ColorType::Rgba8)
        .map_err(|error| format!("png: {error}"))?;
    println!(
        "water_render: tri {tri} observed {pix} bricks {active}/{total} first {first:.1} ms warm {warm:.1} ms png {out}",
        tri = adapter.level.triangles.len(),
        pix = report.observed_triangles,
        active = report.active_bricks,
        total = report.total_bricks,
        first = first,
        warm = warm,
        out = out
    );
    Ok(())
}

fn fixture_level() -> Q2Level {
    let materials = vec![
        material("stone", false),
        material("water", true),
        material("bed", false),
        material("bank", false),
    ];
    let stone = 0u32; let water = 1u32; let bed = 2u32; let bank = 3u32;
    let mut triangles = Vec::new();
    let quad = |a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3], material: u32, normal: [f32; 3], triangles: &mut Vec<LevelTriangle>| {
        let uv = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        for (p, t) in [([a, b, c], [0usize, 1, 2]), ([a, c, d], [0, 2, 3])] {
            triangles.push(LevelTriangle {
                vertices: None,
                p,
                uv: [uv[t[0]], uv[t[1]], uv[t[2]]],
                normal,
                material,
                face: triangles.len() as u32,
                lightmap: None,
                page: 0,
            });
        }
    };
    quad([4.5,-1.73,-36.8],[14.8,-1.73,-36.8],[14.8,-1.73,-22.4],[4.5,-1.73,-22.4], water, [0.0,1.0,0.0], &mut triangles);
    quad([4.5,-1.75,-36.8],[14.8,-1.75,-36.8],[14.8,-1.75,-22.4],[4.5,-1.75,-22.4], water, [0.0,-1.0,0.0], &mut triangles);
    // Close the water volume: the FieldComplex panel water is a box, and the
    // open top/bottom slab is the remaining difference in the comparison.
    quad([4.5,-1.73,-36.8],[4.5,-1.75,-36.8],[4.5,-1.75,-22.4],[4.5,-1.73,-22.4], water, [-1.0,0.0,0.0], &mut triangles);
    quad([14.8,-1.73,-36.8],[14.8,-1.75,-36.8],[14.8,-1.75,-22.4],[14.8,-1.73,-22.4], water, [1.0,0.0,0.0], &mut triangles);
    quad([4.5,-1.73,-36.8],[14.8,-1.73,-36.8],[14.8,-1.75,-36.8],[4.5,-1.75,-36.8], water, [0.0,0.0,-1.0], &mut triangles);
    quad([4.5,-1.73,-22.4],[14.8,-1.73,-22.4],[14.8,-1.75,-22.4],[4.5,-1.75,-22.4], water, [0.0,0.0,1.0], &mut triangles);
    quad([4.5,-3.0,-36.8],[14.8,-3.0,-36.8],[14.8,-3.0,-22.4],[4.5,-3.0,-22.4], bed, [0.0,1.0,0.0], &mut triangles);
    quad([14.8,-3.0,-36.8],[14.8,0.2,-36.8],[14.8,0.2,-22.4],[14.8,-3.0,-22.4], bank, [-1.0,0.0,0.0], &mut triangles);
    quad([14.8,0.2,-36.8],[16.0,0.2,-36.8],[16.0,0.2,-22.4],[14.8,0.2,-22.4], bank, [0.0,1.0,0.0], &mut triangles);
    quad([4.5,-1.73,-36.8],[4.5,-1.33,-36.8],[4.5,-1.33,-22.4],[4.5,-1.73,-22.4], stone, [-1.0,0.0,0.0], &mut triangles);
    quad([-4.0,-1.33,-36.8],[4.5,-1.33,-36.8],[4.5,-1.33,-22.4],[-4.0,-1.33,-22.4], stone, [0.0,1.0,0.0], &mut triangles);
    Q2Level { name: "water_shore".into(), triangles, materials, bounds_min: [-4.0,-3.0,-36.8], bounds_max: [16.0,0.2,-22.4], lighting: Vec::new(), entities: String::new(), leafs: Vec::<LevelLeaf>::new(), textures: std::collections::BTreeMap::new() }
}

fn material(name: &str, watery: bool) -> LevelMaterial {
    LevelMaterial {
        texture: name.into(),
        flags: 0,
        albedo: if name == "water" {
            [0.08, 0.20, 0.24]
        } else if name == "bed" {
            [0.05, 0.10, 0.08]
        } else if name == "bank" {
            [0.18, 0.25, 0.16]
        } else {
            [0.35, 0.33, 0.29]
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
        required_features: wgpu::Features::PIPELINE_CACHE,
        required_limits: adapter.limits(),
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
