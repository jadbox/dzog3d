//! B4 GPU cascade parity: render a fixed small GI fixture through
//! `RoomRenderer::read_gi` and compare every supported cell against the CPU
//! Neumann cascade on the same support, aperture, albedo and light set.
//!
//! `cargo run -p rheo-dzog-render --profile fast --example gpu_cascade_parity -- [--json]`

use rheo_dzog_render::level::observe_scene;
use rheo_dzog_render::room::{
    aperture_transmission_between, build_gi_support_mask, expand_aperture_sub, Panel, PanelKind,
    RoomCamera, RoomLight, RoomOptions, RoomRenderer, RoomScene, APERTURE_SUB, GI_SCALE,
};

const GI_DIMS: [usize; 3] = [16, 10, 20];
const ROOM_MIN: [f32; 3] = [0.0, 0.0, 0.0];
const ROOM_MAX: [f32; 3] = [8.0, 6.0, 12.0];
const WIDTH: u32 = 160;
const HEIGHT: u32 = 90;
const RELATIVE_TOLERANCE: f32 = 0.02;
const MAX_ABS_TOLERANCE: f32 = 0.25;

fn headless_device() -> Result<(wgpu::Device, wgpu::Queue), String> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: None,
        force_fallback_adapter: false,
        apply_limit_buckets: false,
    }))
    .map_err(|error| format!("no GPU adapter: {error}"))?;
    let features = if adapter.features().contains(wgpu::Features::PIPELINE_CACHE) {
        wgpu::Features::PIPELINE_CACHE
    } else {
        wgpu::Features::empty()
    };
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("gpu_cascade_parity"),
        required_features: features,
        required_limits: adapter.limits(),
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::Performance,
        trace: wgpu::Trace::Off,
    }))
    .map_err(|error| format!("no GPU device: {error}"))
}

fn panel(min: [f32; 3], max: [f32; 3], color: [f32; 3]) -> Panel {
    Panel::new(min, max, PanelKind::Plain, color, color, 0.0)
}

fn scene() -> RoomScene {
    RoomScene {
        residual: None,
        observed: None,
        camera: RoomCamera {
            position: [4.0, 3.0, 2.0],
            yaw: 0.0,
            pitch: 0.0,
            fov_deg: 55.0,
        },
        room_min: ROOM_MIN,
        room_max: ROOM_MAX,
        lights: vec![RoomLight {
            position: [4.0, 3.2, 8.0],
            color: [1.0, 0.72, 0.35],
            intensity: 6.0,
            radius: 0.15,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
            // Direct-only GPU transport: no shadow/spot/optic factor, so the
            // CPU reference tests the cascade itself, not a second shadow rig.
            shadows: false,
            caustics: false,
            room: 0,
        }],
        panels: vec![
            // Floor, ceiling, back/front and side walls: one observed shell.
            panel([0.0, 0.0, 0.0], [8.0, 0.06, 12.0], [0.55, 0.55, 0.55]),
            panel([0.0, 5.94, 0.0], [8.0, 6.0, 12.0], [0.62, 0.62, 0.62]),
            panel([0.0, 0.0, 11.94], [8.0, 6.0, 12.0], [0.58, 0.58, 0.58]),
            panel([0.0, 0.0, 0.0], [8.0, 6.0, 0.06], [0.58, 0.58, 0.58]),
            panel([0.0, 0.0, 0.0], [0.06, 6.0, 12.0], [0.60, 0.60, 0.60]),
            panel([7.94, 0.0, 0.0], [8.0, 6.0, 12.0], [0.60, 0.60, 0.60]),
            // One red back baffle gives the cascade a chromatic bounce form.
            panel([1.5, 1.0, 5.0], [3.0, 3.5, 5.06], [0.85, 0.10, 0.08]),
        ],
        optics: None,
        scatter: None,
        local_scatter: None,
        field_charts: Vec::new(),
        options: RoomOptions {
            fxaa: false,
            gi_threshold: 0.002,
            ..RoomOptions::default()
        },
        spheres: Vec::new(),
        capsules: Vec::new(),
        side_room: None,
        portal: None,
        sectors: vec![(ROOM_MIN, ROOM_MAX)],
        portals: Vec::new(),
        sky: None,
        terrain: None,
        page_snapshot: None,
    }
}

fn store_f16(value: f32) -> f32 {
    half::f16::from_f32((value / GI_SCALE).max(0.0)).to_f32() * GI_SCALE
}

fn spot_factor(light: &RoomLight, p: [f32; 3]) -> f32 {
    if light.outer_cos <= -0.999 {
        return 1.0;
    }
    let direction = light.direction;
    let length = (direction[0] * direction[0]
        + direction[1] * direction[1]
        + direction[2] * direction[2])
        .sqrt()
        .max(1.0e-6);
    let axis = [
        direction[0] / length,
        direction[1] / length,
        direction[2] / length,
    ];
    let to_surface = [
        light.position[0] - p[0],
        light.position[1] - p[1],
        light.position[2] - p[2],
    ];
    let cosine = (to_surface[0] * axis[0] + to_surface[1] * axis[1] + to_surface[2] * axis[2])
        / (to_surface[0] * to_surface[0]
            + to_surface[1] * to_surface[1]
            + to_surface[2] * to_surface[2])
            .sqrt()
            .max(1.0e-6);
    let inner = light.inner_cos.max(light.outer_cos + 1.0e-4);
    let t = ((cosine - light.outer_cos) / (inner - light.outer_cos)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn main() -> Result<(), String> {
    let json_output = std::env::args().any(|arg| arg == "--json");
    let authored = scene();
    let (scene, frame) = observe_scene(&authored, 4.0, 24, GI_DIMS)?;
    let (device, queue) = headless_device()?;
    let mut renderer = RoomRenderer::new_reference(
        &device,
        &queue,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        GI_DIMS,
        [4, 4, 4],
        [4, 4, 4],
        [4, 4, 4],
    )?;
    renderer.update_with_frame(&queue, &scene, &frame.field)?;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("gpu_cascade_parity output"),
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
    renderer.render(&device, &queue, &view, WIDTH, HEIGHT, &scene)?;
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|error| format!("GPU poll failed: {error}"))?;
    let readback = renderer.read_gi(&device, &queue, scene.room_min, scene.room_max)?;

    let dims = GI_DIMS;
    let cells = dims[0] * dims[1] * dims[2];
    let support_mask = build_gi_support_mask(&frame.field.support, dims);
    if support_mask.len() != cells {
        return Err(format!(
            "support mask length {} does not match cells {cells}",
            support_mask.len()
        ));
    }
    let aperture: Vec<f32> = if frame.field.aperture.len() == cells {
        frame.field.aperture.clone()
    } else {
        frame
            .field
            .support
            .iter()
            .map(|value| if *value == 0 { 0.0 } else { 1.0 })
            .collect()
    };
    let aperture_sub = expand_aperture_sub(
        &frame.field.support,
        &aperture,
        dims,
        APERTURE_SUB,
    );
    let mut albedo = vec![[0.0f32; 3]; cells];
    for z in 0..dims[2] {
        for y in 0..dims[1] {
            for x in 0..dims[0] {
                let linear = (z * dims[1] + y) * dims[0] + x;
                albedo[linear] =
                    renderer.gi_albedo_probe([x, y, z]).unwrap_or([0.0; 3]);
            }
        }
    }
    let mut direct = vec![[0.0f32; 3]; cells];
    for z in 0..dims[2] {
        for y in 0..dims[1] {
            for x in 0..dims[0] {
                let linear = (z * dims[1] + y) * dims[0] + x;
                let p = [
                    scene.room_min[0]
                        + (x as f32 + 0.5) / dims[0] as f32 * (scene.room_max[0] - scene.room_min[0]),
                    scene.room_min[1]
                        + (y as f32 + 0.5) / dims[1] as f32 * (scene.room_max[1] - scene.room_min[1]),
                    scene.room_min[2]
                        + (z as f32 + 0.5) / dims[2] as f32 * (scene.room_max[2] - scene.room_min[2]),
                ];
                let mut value = [0.0f32; 3];
                for light in &scene.lights {
                    let offset = [
                        light.position[0] - p[0],
                        light.position[1] - p[1],
                        light.position[2] - p[2],
                    ];
                    let d2 = (offset[0] * offset[0]
                        + offset[1] * offset[1]
                        + offset[2] * offset[2])
                        .max(0.25);
                    let spot = spot_factor(light, p);
                    for axis in 0..3 {
                        value[axis] +=
                            light.color[axis] * light.intensity / (0.6 + d2) * spot;
                    }
                }
                direct[linear] = [store_f16(value[0]), store_f16(value[1]), store_f16(value[2])];
            }
        }
    }
    let bounces = renderer.gi_bounces();
    // Dense GPU: L_0 = direct, then gi_bounce_count passes of
    // L_{n+1} = direct + A(x) * G(L_n) with the 27-neighbour support mask.
    let mut previous = direct.clone();
    for _ in 0..bounces {
        let mut next = vec![[0.0f32; 3]; cells];
        for z in 0..dims[2] {
            for y in 0..dims[1] {
                for x in 0..dims[0] {
                    let linear = (z * dims[1] + y) * dims[0] + x;
                    if support_mask[linear] & (1u32 << 27) == 0 {
                        continue;
                    }
                    let center = previous[linear];
                    let mut sum = [0.0f32; 3];
                    let mut weight = 0.0f32;
                    for dz in -1i32..=1 {
                        for dy in -1i32..=1 {
                            for dx in -1i32..=1 {
                                let nx = x as i32 + dx;
                                let ny = y as i32 + dy;
                                let nz = z as i32 + dz;
                                if nx < 0
                                    || ny < 0
                                    || nz < 0
                                    || nx >= dims[0] as i32
                                    || ny >= dims[1] as i32
                                    || nz >= dims[2] as i32
                                {
                                    continue;
                                }
                                let nlinear =
                                    (nz as usize * dims[1] + ny as usize) * dims[0] + nx as usize;
                                let bit = (dz + 1) as u32 * 9u32
                                    + (dy + 1) as u32 * 3u32
                                    + (dx + 1) as u32;
                                if support_mask[linear] & (1u32 << bit) == 0 {
                                    continue;
                                }
                                let transmission = aperture_transmission_between(
                                    &aperture_sub,
                                    dims,
                                    APERTURE_SUB,
                                    [x, y, z],
                                    [dx, dy, dz],
                                );
                                if transmission <= 0.0 {
                                    continue;
                                }
                                for axis in 0..3 {
                                    sum[axis] += previous[nlinear][axis] * transmission;
                                }
                                weight += 1.0;
                            }
                        }
                    }
                    let gather_scale = 0.55 + 0.45 / weight.max(1.0);
                    for axis in 0..3 {
                        let gather =
                            center[axis] * 0.55 + (sum[axis] / weight.max(1.0)) * 0.45;
                        let _ = gather_scale;
                        next[linear][axis] = store_f16(
                            direct[linear][axis] + albedo[linear][axis] * gather,
                        );
                    }
                }
            }
        }
        previous = next;
    }
    let mut compared = 0usize;
    let mut sum_abs = 0.0f64;
    let mut max_abs = 0.0f64;
    let mut ref_sum = 0.0f64;
    for z in 0..dims[2] {
        for y in 0..dims[1] {
            for x in 0..dims[0] {
                let linear = (z * dims[1] + y) * dims[0] + x;
                if support_mask[linear] & (1u32 << 27) == 0 {
                    continue;
                }
                let Some(gpu) = readback.probe([x as i32, y as i32, z as i32]) else {
                    return Err(format!("GPU GI missing supported cell [{x},{y},{z}]"));
                };
                compared += 1;
                for axis in 0..3 {
                    let reference = previous[linear][axis];
                    let gpu_value = gpu[axis];
                    if !gpu_value.is_finite() || !reference.is_finite() {
                        return Err(format!("non-finite GI value at [{x},{y},{z}]"));
                    }
                    let diff = (gpu_value - reference).abs() as f64;
                    sum_abs += diff;
                    max_abs = max_abs.max(diff);
                    ref_sum += reference.abs() as f64;
                }
            }
        }
    }
    if compared == 0 {
        return Err("GPU cascade parity compared no supported cells".into());
    }
    let mean_abs = sum_abs / (compared * 3) as f64;
    let relative_error = sum_abs / ref_sum.max(1.0e-6);
    let pass = relative_error <= RELATIVE_TOLERANCE as f64
        && max_abs <= MAX_ABS_TOLERANCE as f64;
    let report = serde_json::json!({
        "fixture": "gpu_cascade_small_room",
        "dims": dims,
        "bounces": bounces,
        "cells": cells,
        "compared_cells": compared,
        "mean_abs": mean_abs,
        "max_abs": max_abs,
        "relative_error": relative_error,
        "tolerance": RELATIVE_TOLERANCE,
        "max_abs_tolerance": MAX_ABS_TOLERANCE,
        "pass": pass,
    });
    if json_output {
        println!("{}", serde_json::to_string(&report).map_err(|e| e.to_string())?);
    } else {
        println!(
            "gpu_cascade_parity: fixture gpu_cascade_small_room dims {dims:?} bounces {bounces} cells {compared}/{cells} mean_abs {mean_abs:.6} max_abs {max_abs:.6} relative {relative_error:.6} tol {RELATIVE_TOLERANCE:.3} max_tol {MAX_ABS_TOLERANCE:.3} {}",
            if pass { "PASS" } else { "FAIL" }
        );
    }
    if !pass {
        return Err(format!(
            "GPU cascade parity exceeded tolerance: relative {relative_error:.6}, max {max_abs:.6}"
        ));
    }
    Ok(())
}
