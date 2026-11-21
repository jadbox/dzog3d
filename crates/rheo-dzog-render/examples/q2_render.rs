//! Quake 2 observed geometry through the production room renderer.
//!
//! `cargo run -p rheo-dzog-render --profile fast --example q2_render -- [pak] [map] [out.png]`

use rheo_dzog::appearance::AppearanceLaw;
use rheo_dzog::heat::{Channel, ChannelField, ChannelLaws};
use rheo_dzog::transition::{self, TransitionLaw};
use rheo_dzog_render::level::{LevelAdapter, parse_lights};
use rheo_dzog_render::q2::Q2Level;
use rheo_dzog_render::room::{
    PhysicalMaterial, ResidualProjection, RoomCamera, RoomLight, RoomOptions, RoomRenderer,
    RoomScene, Sphere,
};

const WIDTH: u32 = 960;
const HEIGHT: u32 = 540;

fn headless_device() -> Result<(wgpu::Device, wgpu::Queue), String> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: None,
        force_fallback_adapter: false,
        apply_limit_buckets: false,
    }))
    .map_err(|error| format!("no GPU adapter: {error}"))?;
    // The one field binds every support its sections read at once; ask the
    // adapter for the limits it reports rather than the downlevel default.
    let limits = adapter.limits();
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("q2_render"),
        required_features: wgpu::Features::empty(),
        required_limits: limits,
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::Performance,
        trace: wgpu::Trace::Off,
    }))
    .map_err(|error| format!("no GPU device: {error}"))
}

fn main() -> Result<(), String> {
    let pak = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "/mnt/storage/opencode/q2demo/Install/Data/baseq2/pak0.pak".into());
    let map = std::env::args().nth(2).unwrap_or_else(|| "demo1".into());
    let out = std::env::args()
        .nth(3)
        .unwrap_or_else(|| "out/t3_34_q2_render.png".into());
    let level = Q2Level::load_pak(&pak, &map)?;
    let mut adapter = LevelAdapter::new(level)?;
    let mut camera_args = std::env::args().skip(4);
    let camera = [
        camera_args
            .next()
            .and_then(|v| v.parse().ok())
            .unwrap_or(128.0),
        camera_args
            .next()
            .and_then(|v| v.parse().ok())
            .unwrap_or(32.0),
        camera_args
            .next()
            .and_then(|v| v.parse().ok())
            .unwrap_or(320.0),
    ];
    let yaw = camera_args
        .next()
        .and_then(|v| v.parse::<f32>().ok())
        .unwrap_or(-135.0)
        .to_radians();
    let pitch = camera_args
        .next()
        .and_then(|v| v.parse::<f32>().ok())
        .unwrap_or(0.0)
        .to_radians();
    let forward = [
        yaw.sin() * pitch.cos(),
        pitch.sin(),
        yaw.cos() * pitch.cos(),
    ];
    for _ in 0..4 {
        adapter.update(camera, forward, 4096.0);
    }
    adapter.flush();
    let frame = adapter.prepare(camera);
    let mut observed = if std::env::var("Q2_PAGES").is_ok()
        || std::env::var("Q2_DESTROY").is_ok()
    {
        adapter.observed_geometry_pages(&frame)
    } else {
        adapter.observed_geometry(&frame)
    };
    let mut debris = Vec::new();
    if std::env::var("Q2_DESTROY").is_ok() {
        let hit = adapter
            .bvh
            .hit(&adapter.level.triangles, camera, forward, 4096.0);
        let point = hit
            .map(|hit| {
                [
                    camera[0] + forward[0] * hit.t,
                    camera[1] + forward[1] * hit.t,
                    camera[2] + forward[2] * hit.t,
                ]
            })
            .unwrap_or(camera);
        let mut active = frame.field.active.pages.clone();
        active.sort_unstable();
        let page_size = adapter.page_size.max(1.0e-3);
        let nearest = active
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                let center = |key: &[i32; 3]| {
                    [
                        (key[0] as f32 + 0.5) * page_size,
                        (key[1] as f32 + 0.5) * page_size,
                        (key[2] as f32 + 0.5) * page_size,
                    ]
                };
                let da = center(a);
                let db = center(b);
                let da = (da[0] - point[0]).powi(2)
                    + (da[1] - point[1]).powi(2)
                    + (da[2] - point[2]).powi(2);
                let db = (db[0] - point[0]).powi(2)
                    + (db[1] - point[1]).powi(2)
                    + (db[2] - point[2]).powi(2);
                da.total_cmp(&db)
            })
            .map(|(index, _)| index);
        let base = usize::from(observed.base_page);
        let target_key = adapter.scene.key_at(point);
        let position = active
            .iter()
            .position(|key| *key == target_key)
            .or(nearest);
        if let Some(position) = position {
            let page = base + position;
            if page < observed.page_roots.len() && page < observed.page_tri_count.len() {
                let tri_base = observed.page_tri_base[page] as usize;
                let tri_count = observed.page_tri_count[page] as usize;
                let root = observed.page_roots[page] as usize;
                let radius = 128.0f32;
                let mut kept = 0usize;
                let mut removed = 0usize;
                let triangles = std::sync::Arc::make_mut(&mut observed.triangles);
                for index in 0..tri_count {
                    let triangle = triangles[tri_base + index];
                    let center = [
                        (triangle.p0[0] + triangle.p1[0] + triangle.p2[0]) / 3.0,
                        (triangle.p0[1] + triangle.p1[1] + triangle.p2[1]) / 3.0,
                        (triangle.p0[2] + triangle.p1[2] + triangle.p2[2]) / 3.0,
                    ];
                    let delta = [
                        center[0] - point[0],
                        center[1] - point[1],
                        center[2] - point[2],
                    ];
                    if delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]
                        <= radius * radius
                    {
                        removed += 1;
                        continue;
                    }
                    triangles[tri_base + kept] = triangle;
                    kept += 1;
                }
                observed.page_tri_count[page] = kept as u32;
                let nodes = std::sync::Arc::make_mut(&mut observed.nodes);
                if root < nodes.len() {
                    // One leaf over the kept page triangles; the shader adds
                    // page_tri_base to this local first index.
                    nodes[root].first = 0;
                    nodes[root].count = kept as u32;
                    nodes[root].right = 0;
                }
                observed.generation = observed.generation.wrapping_add(1);
                observed.geometry_generation = observed.geometry_generation.wrapping_add(1);
                let key = active[position];
                println!(
                    "q2_destroy: page {:?} local hole at hit {:?}: removed {removed}/{tri_count} triangles, kept {kept}",
                    key, point
                );
                let material = PhysicalMaterial {
                    albedo: [0.24, 0.20, 0.16],
                    emission: 0.0,
                    transmission: 0.0,
                    ior: 1.5,
                    metallic: 0.0,
                    roughness: 0.85,
                    absorption: [0.0; 3],
                    density: 0.0,
                    ..Default::default()
                };
                for offset in [
                    [0.35, 0.0, 0.15],
                    [-0.25, 0.2, 0.4],
                    [0.1, -0.15, -0.35],
                    [0.55, 0.35, 0.05],
                ] {
                    debris.push(Sphere {
                        center: [
                            point[0] + offset[0],
                            point[1] + offset[1],
                            point[2] + offset[2],
                        ],
                        radius: 0.22 + offset[1].abs() * 0.3,
                        material,
                        surface: None,
                    });
                }
            }
        }
    }
    let lights: Vec<RoomLight> = parse_lights(&adapter.level.entities, 16)
        .into_iter()
        .map(|light| RoomLight {
            position: light.position,
            color: light.color,
            intensity: light.intensity * 250.0,
            radius: 8.0,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: true,
            caustics: false,
            room: 0,
        })
        .collect();
    let mut scene = RoomScene {
        residual: None,
        observed: Some(observed),
        camera: RoomCamera {
            position: camera,
            yaw,
            pitch,
            fov_deg: 75.0,
        },
        room_min: adapter.gi_min,
        room_max: adapter.gi_max,
        lights,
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
        spheres: debris,
        capsules: Vec::new(),
        side_room: None,
        portal: None,
        sectors: Vec::new(),
        portals: Vec::new(),
        sky: None,
        terrain: None,
        page_snapshot: None,
    };
    if std::env::var("Q2_FIRE").is_ok() {
        let dims = adapter.gi_dims;
        let min = adapter.gi_min;
        let max = adapter.gi_max;
        let cell = ((max[0] - min[0]) / dims[0] as f32
            + (max[1] - min[1]) / dims[1] as f32
            + (max[2] - min[2]) / dims[2] as f32)
            / 3.0;
        let mut field = ChannelField::new(dims, min, cell)?;
        let hit = adapter
            .bvh
            .hit(&adapter.level.triangles, camera, forward, 4096.0);
        let point = hit
            .map(|hit| {
                [
                    camera[0] + forward[0] * hit.t,
                    camera[1] + forward[1] * hit.t,
                    camera[2] + forward[2] * hit.t,
                ]
            })
            .unwrap_or([camera[0], camera[1], camera[2] - 100.0]);
        let cell_of = |p: [f32; 3]| {
            [
                (((p[0] - min[0]) / cell).floor() as isize).clamp(0, dims[0] as isize - 1)
                    as usize,
                (((p[1] - min[1]) / cell).floor() as isize).clamp(0, dims[1] as isize - 1)
                    as usize,
                (((p[2] - min[2]) / cell).floor() as isize).clamp(0, dims[2] as isize - 1)
                    as usize,
            ]
        };
        let at = cell_of(point);
        field.set(Channel::Heat, at, 1.0);
        field.set(Channel::Fuel, at, 1.0);
        let neighbors = [
            [at[0].saturating_sub(1), at[1], at[2]],
            [(at[0] + 1).min(dims[0] - 1), at[1], at[2]],
            [at[0], at[1], (at[2] + 1).min(dims[2] - 1)],
        ];
        for neighbor in neighbors {
            field.set(Channel::Fuel, neighbor, 0.8);
        }
        let laws = ChannelLaws::default();
        let tlaw = TransitionLaw::default();
        for _ in 0..240 {
            transition::step(&mut field, laws, tlaw, 1.0 / 60.0);
        }
        let appearance = AppearanceLaw::heat([3.2, 1.15, 0.35], [0.95, 0.9, 0.85]);
        let mut values = Vec::with_capacity(dims[0] * dims[1] * dims[2]);
        for z in 0..dims[2] {
            for y in 0..dims[1] {
                for x in 0..dims[0] {
                    values.push([
                        field.get(Channel::Heat, [x, y, z]),
                        field.get(Channel::Wetness, [x, y, z]),
                    ]);
                }
            }
        }
        println!(
            "q2_fire: cell {:?} heat {:.3} fuel {:.3}",
            at,
            field.get(Channel::Heat, at),
            field.get(Channel::Fuel, at)
        );
        scene.residual = Some(ResidualProjection {
            dims,
            min,
            max,
            values,
            heat_emission: appearance.emission,
            heat_floor: appearance.floor,
            heat_tint: appearance.tint,
            heat_gain: 1.0,
            wet_emission: [0.0, 0.0, 0.04],
            wet_floor: 0.05,
            wet_tint: [0.72, 0.80, 1.0],
            wet_gain: 1.0,
        });
    }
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
        label: Some("q2_render output"),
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
    let padded = (WIDTH * 4).div_ceil(256) * 256;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("q2_render readback"),
        size: u64::from(padded * HEIGHT),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("q2_render copy"),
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
    std::fs::create_dir_all("out").map_err(|error| format!("out: {error}"))?;
    image::save_buffer(&out, &rgba, WIDTH, HEIGHT, image::ColorType::Rgba8)
        .map_err(|error| format!("png: {error}"))?;
    println!(
        "q2_render: {} {}x{} observed {} nodes {} surfels {} | bricks {}/{} pages {}/{} {} | p95 {:.1} ms png {}",
        adapter.level.name,
        WIDTH,
        HEIGHT,
        report.observed_triangles,
        report.observed_nodes,
        adapter.surfels.len(),
        report.active_bricks,
        report.total_bricks,
        frame.field.resident_pages,
        frame.field.pending_pages,
        frame.field.stale_pages,
        started.elapsed().as_secs_f64() * 1000.0,
        out
    );
    Ok(())
}
