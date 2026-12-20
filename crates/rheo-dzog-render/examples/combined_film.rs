//! Combined observed room + chunked outdoor terrain fly-through.
//!
//! `cargo run -p rheo-dzog-render --profile fast --example combined_film -- [pak] [hgt] [frames] [out.mp4]`

use std::process::Command;

use rheo_dzog_render::level::{LevelAdapter, cut_opening, merge_levels, transform_level};
use rheo_dzog_render::q2::Q2Level;
use rheo_dzog_render::room::{RoomCamera, RoomLight, RoomOptions, RoomRenderer, RoomScene, Sky};
use rheo_dzog_render::terrain::TerrainLevel;

fn main() -> Result<(), String> {
    let pak = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "/mnt/storage/opencode/q2demo/Install/Data/baseq2/pak0.pak".into());
    let hgt = std::env::args()
        .nth(2)
        .unwrap_or_else(|| "/mnt/storage/opencode/terrain/N46E007.hgt".into());
    let frames: usize = std::env::args()
        .nth(3)
        .and_then(|value| value.parse().ok())
        .unwrap_or(120);
    let out = std::env::args()
        .nth(4)
        .unwrap_or_else(|| "out/299_combined_room_outdoor_fly.mp4".into());
    let warmup: usize = rheo_env::var("FILM_WARMUP")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(8);
    let width: u32 = rheo_env::var("FILM_WIDTH")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(960);
    let height: u32 = rheo_env::var("FILM_HEIGHT")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(540);
    let env_f32 = |name: &str, default: f32| {
        rheo_env::var(name)
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(default)
    };
    let cam_start = [
        env_f32("CAM_X", 900.0),
        env_f32("CAM_Y", 250.0),
        env_f32("CAM_Z", -300.0),
    ];
    let cam_end = [
        env_f32("CAM_X1", cam_start[0] + 1500.0),
        env_f32("CAM_Y1", cam_start[1] + 100.0),
        env_f32("CAM_Z1", cam_start[2]),
    ];
    let cam_yaw = env_f32("CAM_YAW", 90.0).to_radians();
    let cam_pitch = env_f32("CAM_PITCH", -20.0).to_radians();
    let q2 = Q2Level::load_pak(&pak, "demo1")?;
    let q2 = cut_opening(q2, [1250.0, -400.0, -1800.0], [1500.0, 600.0, 800.0]);
    let bytes = std::fs::read(&hgt).map_err(|error| format!("read {hgt}: {error}"))?;
    let terrain_grid: usize = rheo_env::var("TERRAIN_GRID")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(161);
    let terrain = TerrainLevel::from_hgt_chunked(&bytes, "alps", terrain_grid, 12_000.0, 8)?;
    let merged = if let Ok(cells) = rheo_env::var("SYNTH_GRID") {
        let cells: usize = cells.parse().map_err(|_| "SYNTH_GRID".to_string())?;
        let grid = synthetic_grid(cells, 12_000.0, [-6000.0, -900.0, -6000.0])?;
        eprintln!("synthetic grid: {} triangles", grid.triangles.len());
        merge_levels(q2, grid, [0.0, 0.0, 0.0], 1.0)
    } else {
        merge_levels(q2, terrain.level, [-6050.0, -900.0, -8400.0], 0.15)
    };
    let page_budget: usize = rheo_env::var("PAGE_BUDGET")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(20);
    let gi_dims: [usize; 3] = rheo_env::var("GI_DIMS")
        .ok()
        .and_then(|value| {
            let parts: Vec<usize> = value
                .split(',')
                .filter_map(|part| part.trim().parse().ok())
                .collect();
            (parts.len() == 3).then(|| [parts[0], parts[1], parts[2]])
        })
        .unwrap_or([64, 32, 64]);
    let mut adapter = if rheo_env::var("COMBINED_LOD").is_ok() {
        let coarse_terrain = TerrainLevel::from_hgt_chunked(&bytes, "alps", 81, 12_000.0, 8)?;
        let coarse = transform_level(coarse_terrain.level, [-6050.0, -900.0, -8400.0], 0.15);
        let adapter = LevelAdapter::new_with_lod_window(
            merged,
            Some(coarse),
            1024.0,
            page_budget,
            Some(([-400.0, -600.0, -2200.0], [2400.0, 900.0, 1400.0])),
            Some(gi_dims),
        )?;
        adapter.validate_page_geometry()?;
        adapter
    } else {
        LevelAdapter::new_with_lod_window(
            merged,
            None,
            1024.0,
            page_budget,
            Some(([-400.0, -600.0, -2200.0], [2400.0, 900.0, 1400.0])),
            Some(gi_dims),
        )?
    };
    let caustic = (!adapter.caustics.is_empty()).then(|| {
        let mut total = 0.0f64;
        let mut worst = 0.0f32;
        let mut samples = 0usize;
        for chart in &adapter.caustics {
            let reference = chart.reference(chart.min[1] - 64.0, 256 * 256);
            let gain = (0.2126 * chart.sun_color[0]
                + 0.7152 * chart.sun_color[1]
                + 0.0722 * chart.sun_color[2])
                * rheo_dzog_render::caustic::SUN_CAUSTIC_GAIN;
            for (actual, expected) in chart.caustic.iter().zip(reference.iter()) {
                let luma = 0.2126 * actual[0] + 0.7152 * actual[1] + 0.0722 * actual[2];
                // The forward splat collapses to a delta on a degenerate chart;
                // the analytic relation is capped at 8, so the reference is too.
                let error = (luma / gain.max(1.0e-6) - expected.min(8.0)).abs();
                total += f64::from(error);
                worst = worst.max(error);
                samples += 1;
            }
        }
        let mean = if samples > 0 {
            total / samples as f64
        } else {
            0.0
        };
        (mean, worst)
    });

    // Q2 static emitters are baked into the observed lightmaps; re-evaluating
    // them as live lights would double count and force per-pixel shadow rays
    // for a frozen source. Only dynamic emitters are live.
    let mut lights: Vec<RoomLight> = Vec::new();
    lights.push(RoomLight {
        position: [900.0, 32.0, -300.0],
        color: [1.0, 0.94, 0.84],
        intensity: 30_000.0,
        radius: 8.0,
        direction: [0.0; 3],
        outer_cos: -1.0,
        inner_cos: -1.0,
        shadows: true,
        caustics: false,
        room: 0,
    });
    let mut scene = RoomScene {
        residual: None,
        observed: None,
        camera: RoomCamera {
            position: [900.0, 0.0, -300.0],
            yaw: 90.0f32.to_radians(),
            pitch: -8.0f32.to_radians(),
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
            structural_shadows: rheo_env::var("NO_SHADOWS").is_err(),
            metal_reflections: rheo_env::var("NO_REFLECT").is_err(),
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
    let moving_lights: usize = rheo_env::var("MOVING_LIGHTS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    let mut light_anchors = Vec::with_capacity(moving_lights);
    for index in 0..moving_lights {
        let x = 1000.0 + index as f32 * 38.0;
        let z = -500.0 + (index % 6) as f32 * 110.0;
        light_anchors.push([x, 260.0, z]);
        scene.lights.push(RoomLight {
            position: [x, 260.0, z],
            color: [1.0, 0.82, 0.62],
            intensity: 4.0,
            radius: 5.0,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            shadows: false,
            caustics: false,
            room: 0,
        });
    }
    let (device, queue) = headless_device()?;
    let mut renderer = if rheo_env::var("GI_SPARSE").is_ok() {
        RoomRenderer::new_sparse(
            &device,
            &queue,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            adapter.gi_dims,
            [4, 4, 4],
            [8, 8, 8],
            [4, 4, 4],
        )?
    } else {
        RoomRenderer::new(
            &device,
            &queue,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            adapter.gi_dims,
            [4, 4, 4],
            [8, 8, 8],
            [4, 4, 4],
        )?
    };
    renderer.set_gi_period(
        rheo_env::var("GI_PERIOD")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(16),
    );
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("combined_film output"),
        size: wgpu::Extent3d {
            width: width,
            height: height,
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
    let padded = (width * 4).div_ceil(256) * 256;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("combined_film readback"),
        size: u64::from(padded * height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let render_only = rheo_env::var("FILM_RENDER_ONLY").is_ok();
    let capture_frame: Option<usize> = rheo_env::var("FILM_CAPTURE_FRAME")
        .ok()
        .and_then(|value| value.parse().ok());
    let frame_dir = "/tmp/opencode/combined_film_frames";
    if !render_only {
        std::fs::create_dir_all(frame_dir).map_err(|error| format!("frames: {error}"))?;
    }
    let mut times = Vec::with_capacity(frames);
    let mut cpu_times = Vec::with_capacity(frames);
    let mut upload_times = Vec::with_capacity(frames);
    let mut render_times = Vec::with_capacity(frames);
    let mut read_times = Vec::with_capacity(frames);
    let mut gpu_times = Vec::with_capacity(frames);
    let mut gate_times = Vec::with_capacity(frames);
    let mut max_observed_bytes = 0usize;
    let mut min_active = usize::MAX;
    let mut max_active = 0usize;
    let mut dark = 0.0f64;
    let mut last_pages = (0usize, 0usize, 0usize);
    for frame_index in 0..frames {
        let t = frame_index as f32 / frames.max(1) as f32;
        let position = [
            cam_start[0] + (cam_end[0] - cam_start[0]) * t,
            cam_start[1] + (cam_end[1] - cam_start[1]) * t,
            cam_start[2] + (cam_end[2] - cam_start[2]) * t,
        ];
        let yaw = cam_yaw;
        let pitch = cam_pitch;
        scene.camera.position = position;
        scene.camera.yaw = yaw;
        scene.camera.pitch = pitch;
        let forward = [
            yaw.sin() * pitch.cos(),
            pitch.sin(),
            yaw.cos() * pitch.cos(),
        ];
        let cpu_start = std::time::Instant::now();
        let view_radius: f32 = rheo_env::var("VIEW_RADIUS")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(2500.0);
        adapter.update(position, forward, view_radius);
        adapter.flush();
        let mut frame = adapter.prepare(position);
        let observed = if rheo_env::var("COMBINED_ACTIVE").is_ok() {
            adapter.observed_geometry_active(&frame)
        } else {
            adapter.observed_geometry_pages(&frame)
        };
        if frame_index == 0 && rheo_env::var("LOD_DEBUG").is_ok() {
            let right = scene.camera.right();
            let up = scene.camera.up();
            let tan = (scene.camera.fov_deg.to_radians() * 0.5).tan();
            let aspect = width as f32 / height as f32;
            for (px, py) in [(480.0, 270.0), (700.0, 150.0), (700.0, 420.0)] {
                let nx = (px / width as f32 * 2.0 - 1.0) * tan * aspect;
                let ny = (1.0 - py / height as f32 * 2.0) * tan;
                let rd = [
                    forward[0] + right[0] * nx + up[0] * ny,
                    forward[1] + right[1] * nx + up[1] * ny,
                    forward[2] + right[2] * nx + up[2] * ny,
                ];
                let len = (rd[0] * rd[0] + rd[1] * rd[1] + rd[2] * rd[2]).sqrt();
                let rd = [rd[0] / len, rd[1] / len, rd[2] / len];
                let hit = adapter.observed_hit_cpu(&observed, position, rd, 1.0e6);
                let detail = hit.map(|(slot, index, t)| {
                    let tri = &observed.triangles[index as usize];
                    (slot, index, t, tri.albedo, tri.p1[3], tri.p2[3])
                });
                eprintln!("ray px {px},{py} hit {:?}", detail);
            }
        }
        if frame_index >= warmup {
            cpu_times.push(cpu_start.elapsed().as_secs_f64() * 1000.0);
        }
        max_observed_bytes = max_observed_bytes.max(
            observed.triangles.len() * 128
                + observed.nodes.len() * 48
                + observed.lightmaps.len() * 128 * 128 * 4,
        );
        min_active = min_active.min(observed.triangles.len());
        max_active = max_active.max(observed.triangles.len());
        last_pages = (
            frame.field.resident_pages,
            frame.field.pending_pages,
            frame.field.stale_pages,
        );
        if frame_index == 0 && rheo_env::var("LOD_DEBUG").is_ok() {
            let f = scene.camera.forward();
            eprintln!(
                "cpu hit {:?} roots {} coarse pages {}",
                adapter.observed_hit_cpu(&observed, position, f, 1.0e6),
                observed.page_roots.len(),
                adapter
                    .page_geometry
                    .iter()
                    .filter(|p| p.coarse.is_some())
                    .count()
            );
        }
        scene.observed = Some(observed);
        if let Some(headlamp) = scene.lights.first_mut() {
            headlamp.position = [position[0], position[1] + 32.0, position[2]];
        }
        if moving_lights > 0 {
            let phase = frame_index as f32 * 0.035;
            for (index, anchor) in light_anchors.iter().enumerate() {
                let light = &mut scene.lights[index + 1];
                light.position[0] = anchor[0] + 45.0 * (phase + index as f32).sin();
                light.position[2] = anchor[2] + 45.0 * (phase * 0.7 + index as f32).cos();
            }
        }
        frame.field.set_lights(&scene.lights, position);
        let started = std::time::Instant::now();
        let upload_start = std::time::Instant::now();
        renderer.update_with_frame(&queue, &scene, &frame.field)?;
        if frame_index >= warmup {
            let elapsed = upload_start.elapsed().as_secs_f64() * 1000.0;
            upload_times.push(elapsed);
        }
        let render_start = std::time::Instant::now();
        renderer.render(&device, &queue, &view, width, height, &scene)?;
        if frame_index >= warmup {
            render_times.push(render_start.elapsed().as_secs_f64() * 1000.0);
        }
        if render_only {
            device
                .poll(wgpu::PollType::wait_indefinitely())
                .map_err(|error| format!("GPU poll failed: {error}"))?;
            if frame_index >= warmup {
                let elapsed = started.elapsed().as_secs_f64() * 1000.0;
                gpu_times.push(elapsed);
                gate_times.push(elapsed);
                times.push(elapsed);
            }
            if capture_frame == Some(frame_index)
                && let Ok(path) = rheo_env::var("FILM_CAPTURE")
            {
                let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("combined_film frame capture"),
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
                image::save_buffer(&path, &rgba, width, height, image::ColorType::Rgba8)
                    .map_err(|error| format!("capture: {error}"))?;
            }
            continue;
        }
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("combined_film copy"),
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
                width: width,
                height: height,
                depth_or_array_layers: 1,
            },
        );
        queue.submit(Some(encoder.finish()));
        let gpu_start = std::time::Instant::now();
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("GPU poll failed: {error}"))?;
        if frame_index >= warmup {
            gpu_times.push(gpu_start.elapsed().as_secs_f64() * 1000.0);
            gate_times.push(started.elapsed().as_secs_f64() * 1000.0);
        }
        let read_start = std::time::Instant::now();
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
        if frame_index >= warmup {
            read_times.push(read_start.elapsed().as_secs_f64() * 1000.0);
        }
        if frame_index % 10 == 0 {
            let count = rgba
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|pixel| pixel[0].max(pixel[1]).max(pixel[2]) < 8)
                .count() as f64;
            dark += count / (width * height) as f64;
        }
        if frame_index >= warmup {
            times.push(started.elapsed().as_secs_f64() * 1000.0);
        }
        image::save_buffer(
            format!("{frame_dir}/frame_{frame_index:04}.png"),
            &rgba,
            width,
            height,
            image::ColorType::Rgba8,
        )
        .map_err(|error| format!("png: {error}"))?;
    }
    times.sort_by(|a, b| a.partial_cmp(b).unwrap());
    cpu_times.sort_by(|a, b| a.partial_cmp(b).unwrap());
    upload_times.sort_by(|a, b| a.partial_cmp(b).unwrap());
    render_times.sort_by(|a, b| a.partial_cmp(b).unwrap());
    read_times.sort_by(|a, b| a.partial_cmp(b).unwrap());
    gpu_times.sort_by(|a, b| a.partial_cmp(b).unwrap());
    gate_times.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let percentile = |values: &[f64]| {
        if values.is_empty() {
            0.0
        } else {
            values[(values.len() * 95 / 100).min(values.len() - 1)]
        }
    };
    let p95 = percentile(&times);
    if capture_frame.is_none()
        && let Ok(path) = rheo_env::var("FILM_CAPTURE")
    {
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("combined_film capture copy"),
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
        image::save_buffer(&path, &rgba, width, height, image::ColorType::Rgba8)
            .map_err(|error| format!("capture: {error}"))?;
    }

    if !render_only {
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
    }

    println!(
        "combined_film: {frames} frames {width}x{height} pages {res}/{pend}/{stale} observed {min_active}..{max_active} tri max_bytes {max_observed_bytes} dark {dark:.4} p95 {p95:.1} ms stage p95 cpu {cpu:.1} upload {upload:.1} render {render:.1} gpu {gpu:.1} gate {gate:.1} read {read:.1} ms caustic {caustic:?} gi_updates {gi_updates} dirty {dirty} lights {light_count} moving_lights {moving_lights} mp4 {out}",
        res = last_pages.0,
        pend = last_pages.1,
        stale = last_pages.2,
        cpu = percentile(&cpu_times),
        upload = percentile(&upload_times),
        render = percentile(&render_times),
        gpu = percentile(&gpu_times),
        gate = percentile(&gate_times),
        read = percentile(&read_times),
        caustic = caustic
            .map(|(mean, max)| format!("mean {mean:.4} max {max:.4}"))
            .unwrap_or_else(|| "none".into()),
        gi_updates = renderer.gi_updates(),
        dirty = renderer.gi_dirty_bricks(),
        light_count = scene.lights.len(),
    );

    Ok(())
}

/// A regular height grid at a chosen resolution. This is a scale fixture, not
/// a game format: it exercises the same observed/page path with ~2·cells²
/// triangles.
fn synthetic_grid(
    cells: usize,
    extent: f32,
    offset: [f32; 3],
) -> Result<rheo_dzog_render::q2::Q2Level, String> {
    if cells < 2 {
        return Err("SYNTH_GRID needs at least 2 cells".into());
    }
    let material = rheo_dzog_render::q2::LevelMaterial {
        texture: "synthetic".into(),
        flags: 0,
        albedo: [0.22, 0.30, 0.18],
        watery: false,
        sky: false,
    };
    let step = extent / cells as f32;
    let height = |x: usize, z: usize| {
        let fx = x as f32 * step;
        let fz = z as f32 * step;
        28.0 * (fx * 0.0016).sin() * (fz * 0.0011).cos()
    };
    let mut triangles = Vec::with_capacity(cells * cells * 2);
    for z in 0..cells {
        for x in 0..cells {
            let p00 = [
                x as f32 * step + offset[0],
                height(x, z) + offset[1],
                z as f32 * step + offset[2],
            ];
            let p10 = [
                (x + 1) as f32 * step + offset[0],
                height(x + 1, z) + offset[1],
                z as f32 * step + offset[2],
            ];
            let p01 = [
                x as f32 * step + offset[0],
                height(x, z + 1) + offset[1],
                (z + 1) as f32 * step + offset[2],
            ];
            let p11 = [
                (x + 1) as f32 * step + offset[0],
                height(x + 1, z + 1) + offset[1],
                (z + 1) as f32 * step + offset[2],
            ];
            for p in [[p00, p10, p01], [p10, p11, p01]] {
                triangles.push(rheo_dzog_render::q2::LevelTriangle {
                    vertices: None,
                    p,
                    uv: [[0.0; 2]; 3],
                    normal: [0.0, 1.0, 0.0],
                    material: 0,
                    face: triangles.len() as u32,
                    lightmap: None,
                    page: 0,
                });
            }
        }
    }
    Ok(rheo_dzog_render::q2::Q2Level {
        name: "synthetic".into(),
        triangles,
        materials: vec![material],
        bounds_min: [offset[0], offset[1] - 40.0, offset[2]],
        bounds_max: [offset[0] + extent, offset[1] + 40.0, offset[2] + extent],
        lighting: Vec::new(),
        entities: String::new(),
        leafs: Vec::new(),
        textures: std::collections::BTreeMap::new(),
    })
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
        label: Some("combined_film"),
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits::default(),
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::Performance,
        trace: wgpu::Trace::Off,
    }))
    .map_err(|error| format!("no GPU device: {error}"))
}
