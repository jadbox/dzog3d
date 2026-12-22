//! Observed-level fly-through, recorded from the production renderer.
//!
//! `q2_film -- [pak] [map] [frames] [out.mp4]`
//! `q2_film -- --doom3 [proc] [map] [frames] [out.mp4]`
//! `q2_film -- --terrain [hgt] [frames] [out.mp4]`

use std::collections::VecDeque;
use std::process::Command;

use rheo_dzog_render::doom3::{Doom3MapInfo, load_proc, parse_map_entities};
use rheo_dzog_render::level::{LevelAdapter, parse_lights};
use rheo_dzog_render::q2::Q2Level;
use rheo_dzog_render::room::{RoomCamera, RoomLight, RoomOptions, RoomRenderer, RoomScene, Sky};
use rheo_dzog_render::terrain::TerrainLevel;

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
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("q2_film"),
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits::default(),
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::Performance,
        trace: wgpu::Trace::Off,
    }))
    .map_err(|error| format!("no GPU device: {error}"))
}

fn main() -> Result<(), String> {
    let raw: Vec<String> = std::env::args().collect();
    let doom3_mode = raw.get(1).is_some_and(|arg| arg == "--doom3");
    let terrain_mode = raw.get(1).is_some_and(|arg| arg == "--terrain");
    let mut terrain_sampler = None;
    let (level, map_info, frames, out, source_label) = if terrain_mode {
        let path = raw
            .get(2)
            .cloned()
            .unwrap_or_else(|| "/mnt/storage/opencode/terrain/N46E007.hgt".into());
        let frames = raw
            .get(3)
            .and_then(|value| value.parse().ok())
            .unwrap_or(120);
        let out = raw
            .get(4)
            .cloned()
            .unwrap_or_else(|| "out/298_terrain_alps_fly.mp4".into());
        let bytes = std::fs::read(&path).map_err(|error| format!("read {path}: {error}"))?;
        let terrain = TerrainLevel::from_hgt(&bytes, "alps", 160, 16_000.0)?;
        terrain_sampler = Some(terrain.sampler);
        (
            terrain.level,
            Doom3MapInfo::default(),
            frames,
            out,
            "terrain",
        )
    } else if doom3_mode {
        let proc = raw.get(2).cloned().unwrap_or_else(|| {
            "/mnt/storage/opencode/doom3demo/unpack/data/maps/game/demo_mars_city1.proc".into()
        });
        let map = raw
            .get(3)
            .cloned()
            .unwrap_or_else(|| proc.replace(".proc", ".map"));
        let frames = raw
            .get(4)
            .and_then(|value| value.parse().ok())
            .unwrap_or(60);
        let out = raw
            .get(5)
            .cloned()
            .unwrap_or_else(|| "out/297_doom3_corridor_fly.mp4".into());
        let level = load_proc(&proc, "doom3")?;
        let info = std::fs::read_to_string(&map)
            .map(|text| parse_map_entities(&text))
            .unwrap_or_default();
        (level, info, frames, out, "doom3")
    } else {
        let pak = raw
            .get(1)
            .cloned()
            .unwrap_or_else(|| "/mnt/storage/opencode/q2demo/Install/Data/baseq2/pak0.pak".into());
        let map = raw.get(2).cloned().unwrap_or_else(|| "demo1".into());
        let frames = raw
            .get(3)
            .and_then(|value| value.parse().ok())
            .unwrap_or(120);
        let out = raw
            .get(4)
            .cloned()
            .unwrap_or_else(|| "out/296_q2_demo1_fly.mp4".into());
        let level = Q2Level::load_pak(&pak, &map)?;
        (level, Doom3MapInfo::default(), frames, out, "q2")
    };
    let mut adapter = LevelAdapter::new(level)?;
    let start = if terrain_mode {
        let sampler = terrain_sampler.as_ref().expect("terrain sampler");
        [
            sampler.min[0] + 1200.0,
            sampler.height_at(sampler.min[0] + 1200.0, sampler.min[1] + 1200.0) + 600.0,
            sampler.min[1] + 1200.0,
        ]
    } else if doom3_mode {
        map_info
            .player_start
            .map(|p| [p[0], p[1] + 64.0, p[2]])
            .unwrap_or([128.0, 32.0, 320.0])
    } else {
        [128.0, 32.0, 320.0]
    };
    let initial_yaw = if terrain_mode {
        let sampler = terrain_sampler.as_ref().expect("terrain sampler");
        let dx = sampler.min[0] + sampler.spacing * (sampler.dims as f32 - 1.0) - start[0];
        let dz = sampler.min[1] + sampler.spacing * (sampler.dims as f32 - 1.0) - start[2];
        dx.atan2(dz)
    } else if doom3_mode {
        map_info
            .player_angle
            .map(|angle| angle.to_radians())
            .unwrap_or(0.0)
    } else {
        (-135.0f32).to_radians()
    };
    let lights: Vec<RoomLight> = if terrain_mode {
        Vec::new()
    } else if doom3_mode {
        let mut source = map_info.lights.clone();
        source.sort_by(|a, b| {
            let da = (a.position[0] - start[0]).powi(2)
                + (a.position[1] - start[1]).powi(2)
                + (a.position[2] - start[2]).powi(2);
            let db = (b.position[0] - start[0]).powi(2)
                + (b.position[1] - start[1]).powi(2)
                + (b.position[2] - start[2]).powi(2);
            da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
        });
        let mut lights: Vec<RoomLight> = source
            .iter()
            .take(15)
            .map(|light| RoomLight {
                position: light.position,
                color: light.color,
                intensity: light.radius * light.radius * 0.6,
                radius: 8.0,
                direction: [0.0; 3],
                outer_cos: -1.0,
                inner_cos: -1.0,
                shadows: true,
                caustics: false,
                room: 0,
            })
            .collect();
        lights.push(RoomLight {
            position: [start[0], start[1] + 16.0, start[2]],
            color: [1.0, 0.92, 0.8],
            intensity: 50_000.0,
            radius: 8.0,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: true,
            caustics: false,
            room: 0,
        });
        lights
    } else {
        parse_lights(&adapter.level.entities, 16)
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
            .collect()
    };
    let mut scene = RoomScene {
        residual: None,
        observed: None,
        camera: RoomCamera {
            position: start,
            yaw: initial_yaw,
            pitch: 0.0,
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
        spheres: Vec::new(),
        capsules: Vec::new(),
        side_room: None,
        portal: None,
        sectors: Vec::new(),
        portals: Vec::new(),
        sky: terrain_mode.then_some(Sky {
            sun_direction: [0.0, 1.0, 0.0],
            sun_color: [1.0, 0.95, 0.86],
            sun_intensity: 10.0,
            horizon_color: [0.72, 0.82, 0.95],
            zenith_color: [0.18, 0.38, 0.72],
            ground_color: [0.22, 0.26, 0.20],
            haze: 0.00005,
            radiance_scale: 1.0,
        }),
        terrain: None,
        page_snapshot: None,
    };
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
        label: Some("q2_film output"),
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
    let padded = (WIDTH * 4).div_ceil(256) * 256;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("q2_film readback"),
        size: u64::from(padded * HEIGHT),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let path = if doom3_mode {
        free_path(&adapter, start, 256.0, Some(4096.0), true)
    } else {
        free_path(&adapter, start, 64.0, None, false)
    };
    if path.len() < 2 {
        return Err("no free camera path in the observed level".into());
    }
    if doom3_mode {
        eprintln!(
            "doom3 path {} cells, first {:?} second {:?} last {:?}",
            path.len(),
            path[0],
            path[1],
            path[path.len() - 1]
        );
    }
    let frame_dir = "/tmp/opencode/q2_film_frames";
    std::fs::create_dir_all(frame_dir).map_err(|error| format!("frames: {error}"))?;
    let mut times = Vec::with_capacity(frames);
    let mut last_report = None;
    let mut doom3_position = start;
    let mut doom3_yaw = initial_yaw;
    for frame_index in 0..frames {
        let (position, forward, pitch) = if terrain_mode {
            let sampler = terrain_sampler.as_ref().expect("terrain sampler");
            let t = frame_index as f32 / frames.max(1) as f32;
            let x = start[0]
                + (sampler.min[0] + sampler.spacing * (sampler.dims as f32 - 1.0)
                    - 1200.0
                    - start[0])
                    * t;
            let z = start[2]
                + (sampler.min[1] + sampler.spacing * (sampler.dims as f32 - 1.0)
                    - 1200.0
                    - start[2])
                    * t;
            let y = sampler.height_at(x, z) + 600.0;
            let next_x = x + 100.0;
            let next_z = z + 100.0;
            let dir = [
                100.0,
                sampler.height_at(next_x, next_z) - sampler.height_at(x, z),
                100.0,
            ];
            let len = (dir[0] * dir[0] + dir[2] * dir[2]).sqrt();
            (
                [x, y, z],
                [dir[0] / len, 0.0, dir[2] / len],
                (dir[1] / len).atan2(1.0),
            )
        } else if doom3_mode {
            if let Some((camera_view, target)) = map_info.camera_path {
                let t = frame_index as f32 / frames.max(1) as f32;
                let position = [
                    camera_view[0] + (target[0] - camera_view[0]) * t,
                    camera_view[1] + (target[1] - camera_view[1]) * t,
                    camera_view[2] + (target[2] - camera_view[2]) * t,
                ];
                let forward = [target[0] - camera_view[0], 0.0, target[2] - camera_view[2]];
                let len = (forward[0] * forward[0] + forward[2] * forward[2])
                    .sqrt()
                    .max(1.0e-6);
                (
                    position,
                    [forward[0] / len, 0.0, forward[2] / len],
                    (target[1] - camera_view[1]).atan2(len),
                )
            } else {
                let mut forward = [doom3_yaw.sin(), 0.0, doom3_yaw.cos()];
                let blocked = adapter.bvh.any_hit(
                    &adapter.level.triangles,
                    [doom3_position[0], doom3_position[1], doom3_position[2]],
                    forward,
                    40.0,
                );
                if blocked {
                    doom3_yaw += 0.035;
                    forward = [doom3_yaw.sin(), 0.0, doom3_yaw.cos()];
                } else {
                    doom3_position[0] += forward[0] * 4.0;
                    doom3_position[2] += forward[2] * 4.0;
                    doom3_position[0] =
                        doom3_position[0].clamp(adapter.gi_min[0] + 32.0, adapter.gi_max[0] - 32.0);
                    doom3_position[2] =
                        doom3_position[2].clamp(adapter.gi_min[2] + 32.0, adapter.gi_max[2] - 32.0);
                }
                (doom3_position, forward, 0.0)
            }
        } else {
            let cycle = frames.saturating_sub(1).max(1);
            let ping = if (frame_index / cycle) % 2 == 0 {
                frame_index % cycle
            } else {
                cycle - frame_index % cycle
            };
            let path_index = (ping as f32 / cycle as f32 * (path.len() - 1) as f32) as usize;
            let position = path[path_index];
            let next = path[(path_index + 1).min(path.len() - 1)];
            let mut forward = [next[0] - position[0], 0.0, next[2] - position[2]];
            if forward[0].abs() + forward[2].abs() < 1.0e-3 {
                forward = [0.0, 0.0, -1.0];
            }
            let len = (forward[0] * forward[0] + forward[2] * forward[2]).sqrt();
            forward[0] /= len;
            forward[2] /= len;
            (position, forward, (next[1] - position[1]).atan2(len))
        };
        scene.camera.position = position;
        scene.camera.yaw = forward[0].atan2(forward[2]);
        scene.camera.pitch = pitch;
        let forward = scene.camera.forward();
        if doom3_mode && let Some(headlamp) = scene.lights.last_mut() {
            headlamp.position = [
                position[0] + forward[0] * 24.0,
                position[1] + forward[1] * 24.0 + 16.0,
                position[2] + forward[2] * 24.0,
            ];
        }
        adapter.update(position, forward, 4096.0);
        adapter.flush();
        let frame = adapter.prepare(position);
        scene.observed = Some(adapter.observed_geometry(&frame));
        let started = std::time::Instant::now();
        renderer.update_with_frame(&queue, &scene, &frame.field)?;
        let report = renderer.render(&device, &queue, &view, WIDTH, HEIGHT, &scene)?;
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("q2_film copy"),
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
        image::save_buffer(
            format!("{frame_dir}/frame_{frame_index:04}.png"),
            &rgba,
            WIDTH,
            HEIGHT,
            image::ColorType::Rgba8,
        )
        .map_err(|error| format!("png: {error}"))?;
        times.push(started.elapsed().as_secs_f64() * 1000.0);
        last_report = Some((
            report,
            frame.field.resident_pages,
            frame.field.pending_pages,
            frame.field.stale_pages,
        ));
    }
    times.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let p95 = times[(times.len() * 95 / 100).min(times.len() - 1)];
    let (report, resident, pending, stale) = last_report.expect("frames");
    let status = Command::new("ffmpeg")
        .args([
            "-y",
            "-hide_banner",
            "-loglevel",
            "error",
            "-framerate",
            "30",
            "-i",
            &format!("{frame_dir}/frame_%04d.png"),
            "-c:v",
            "libsvtav1",
            "-preset",
            "8",
            "-crf",
            "34",
            "-pix_fmt",
            "yuv420p",
            &out,
        ])
        .status()
        .map_err(|error| format!("ffmpeg: {error}"))?;
    if !status.success() {
        return Err(format!("ffmpeg exited with {status}"));
    }
    println!(
        "q2_film: {} {} frames {}x{} pages {}/{}/{} bricks {}/{} observed {} tri {} nodes lm {} surfels {} | p95 {:.1} ms mp4 {}",
        format!("{} {}", source_label, adapter.level.name),
        frames,
        WIDTH,
        HEIGHT,
        resident,
        pending,
        stale,
        report.active_bricks,
        report.total_bricks,
        report.observed_triangles,
        report.observed_nodes,
        report.observed_lightmaps,
        adapter.surfels.len(),
        p95,
        out
    );
    Ok(())
}

fn free_path(
    adapter: &LevelAdapter,
    start: [f32; 3],
    step: f32,
    limit: Option<f32>,
    indoor: bool,
) -> Vec<[f32; 3]> {
    let min = if let Some(limit) = limit {
        [start[0] - limit, start[1] - limit, start[2] - limit]
    } else {
        adapter.gi_min
    };
    let max = if let Some(limit) = limit {
        [start[0] + limit, start[1] + limit, start[2] + limit]
    } else {
        adapter.gi_max
    };
    let dims = [
        ((max[0] - min[0]) / step).ceil() as i32,
        ((max[1] - min[1]) / step).ceil() as i32,
        ((max[2] - min[2]) / step).ceil() as i32,
    ];
    let index = |c: [i32; 3]| ((c[2] * dims[1] + c[1]) * dims[0] + c[0]) as usize;
    let cell = |c: [i32; 3]| {
        [
            min[0] + (c[0] as f32 + 0.5) * step,
            min[1] + (c[1] as f32 + 0.5) * step,
            min[2] + (c[2] as f32 + 0.5) * step,
        ]
    };
    let in_bounds = |c: [i32; 3]| {
        c[0] >= 0 && c[1] >= 0 && c[2] >= 0 && c[0] < dims[0] && c[1] < dims[1] && c[2] < dims[2]
    };
    let free = |c: [i32; 3]| {
        let p = cell(c);
        let horizontal = [
            ([1.0, 0.0, 0.0], step * 1.25),
            ([-1.0, 0.0, 0.0], step * 1.25),
            ([0.0, 0.0, 1.0], step * 1.25),
            ([0.0, 0.0, -1.0], step * 1.25),
        ];
        if horizontal.iter().any(|(dir, reach)| {
            adapter
                .bvh
                .any_hit(&adapter.level.triangles, p, *dir, *reach)
        }) {
            return false;
        }
        if indoor {
            let down = adapter
                .bvh
                .hit(&adapter.level.triangles, p, [0.0, -1.0, 0.0], 4096.0);
            let up = adapter
                .bvh
                .hit(&adapter.level.triangles, p, [0.0, 1.0, 0.0], 4096.0);
            if down.is_none() || up.is_none() {
                return false;
            }
            true
        } else {
            ![
                ([0.0, 1.0, 0.0], step * 0.55),
                ([0.0, -1.0, 0.0], step * 0.55),
            ]
            .iter()
            .any(|(dir, reach)| {
                adapter
                    .bvh
                    .any_hit(&adapter.level.triangles, p, *dir, *reach)
            })
        }
    };
    let start_cell = [
        ((start[0] - min[0]) / step).floor() as i32,
        ((start[1] - min[1]) / step).floor() as i32,
        ((start[2] - min[2]) / step).floor() as i32,
    ];
    let mut origin = start_cell;
    if !in_bounds(origin) || !free(origin) {
        let mut best = None;
        for z in 0..dims[2] {
            for y in 0..dims[1] {
                for x in 0..dims[0] {
                    let c = [x, y, z];
                    if free(c) {
                        let p = cell(c);
                        let d = (p[0] - start[0]).powi(2)
                            + (p[1] - start[1]).powi(2)
                            + (p[2] - start[2]).powi(2);
                        if best.is_none_or(|(best_d, _)| d < best_d) {
                            best = Some((d, c));
                        }
                    }
                }
            }
        }
        let Some((_, c)) = best else {
            return Vec::new();
        };
        origin = c;
    }
    let mut visited = vec![false; (dims[0] * dims[1] * dims[2]) as usize];
    let mut parent = vec![-1i32; visited.len()];
    let mut queue = VecDeque::new();
    let start_index = index(origin);
    visited[start_index] = true;
    queue.push_back(origin);
    let mut farthest = origin;
    let mut farthest_distance = 0i32;
    while let Some(c) = queue.pop_front() {
        let distance =
            (c[0] - origin[0]).abs() + (c[1] - origin[1]).abs() + (c[2] - origin[2]).abs();
        if distance > farthest_distance {
            farthest_distance = distance;
            farthest = c;
        }
        for delta in [
            [1, 0, 0],
            [-1, 0, 0],
            [0, 1, 0],
            [0, -1, 0],
            [0, 0, 1],
            [0, 0, -1],
        ] {
            let n = [c[0] + delta[0], c[1] + delta[1], c[2] + delta[2]];
            if !in_bounds(n) {
                continue;
            }
            let n_index = index(n);
            if visited[n_index] || !free(n) {
                continue;
            }
            visited[n_index] = true;
            parent[n_index] = index(c) as i32;
            queue.push_back(n);
        }
    }
    let target_cell = [
        ((0.0 - min[0]) / step).floor() as i32,
        ((100.0 - min[1]) / step).floor() as i32,
        ((0.0 - min[2]) / step).floor() as i32,
    ];
    let target_index = if in_bounds(target_cell) {
        index(target_cell)
    } else {
        usize::MAX
    };
    let end = if target_index != usize::MAX && visited[target_index] {
        target_index
    } else {
        index(farthest)
    };
    let mut path_cells = Vec::new();
    let mut current = end as i32;
    while current >= 0 {
        let c = current as usize;
        let x = (c % dims[0] as usize) as i32;
        let y = ((c / dims[0] as usize) % dims[1] as usize) as i32;
        let z = (c / (dims[0] * dims[1]) as usize) as i32;
        path_cells.push(cell([x, y, z]));
        current = parent[c];
    }
    path_cells.reverse();
    path_cells
}
