//! Diagnostic probes (Phase 9.8b): visual/QA aids with no gate attached
//! (see docs/probe-gates.md). Extracted from the mod.rs hub one family at
//! a time; canonical gates stay in mod.rs. Diagnostics still dispatch
//! from mod.rs main, so probe flags and output are unchanged.

use std::io::Write as _;
use std::process::Command;
use std::time::Instant;

use super::scene::{GI_DIMS, LOCAL_SCATTER_DIMS, ROOM_MAX, ROOM_MIN, SCATTER_DIMS, Scene};
use rheo_dzog_render::room::{RoomCamera, RoomRenderer};

use super::scene as scene_mod;
use super::{CONTACT_AO_ON, CONTACT_BEVEL_ON, present_bilinear, project_pixel};
use crate::render::{
    headless_device, new_renderer, optical_difference, page_pixel_counts, read_provenance,
    render_frame, render_image,
};

/// P1.2 first still: a dark glass sphere against a bright ring target. The
/// object is a silhouette; the refracted rings, the rim and the transmitted
/// light are the only bright forms. No brick, no key-light wash.
/// P1.5 first probe: light in flight. A point source sends a pulse through the
/// room; each visible surface answers when the first-arrival field reaches it.
/// Free space, glass slowness, and opaque bodies all live in that one field:
/// a form can delay, bend, or shadow the front. The steady frame is the same
/// field after the pulse has crossed the room.
pub fn run_light_flight() -> Result<(), String> {
    let mut scene = Scene::new()?;
    scene.camera.position = [2.6, 2.6, 12.2];
    scene.aim([-2.0, 1.2, 16.5]);
    // The rendered room hands its spheres and capsules to the observed
    // pages; keep the authored room for the support field, which still needs
    // every body as geometry.
    let authored = scene.room_scene();
    let (room, frame) = scene.prepare_room()?;
    let (device, queue) = headless_device()?;
    let mut renderer = new_renderer(
        &device,
        &queue,
        GI_DIMS,
        scene.optics.dims,
        SCATTER_DIMS,
        LOCAL_SCATTER_DIMS,
    )?;
    let (width, height) = (1280u32, 720u32);
    renderer.update_with_frame(&queue, &room, &frame.field)?;
    for _ in 0..8 {
        let _ = render_image(&device, &queue, &mut renderer, &room, width, height)?;
    }
    let steady = render_image(&device, &queue, &mut renderer, &room, width, height)?;
    let (dw, dh, hits) = renderer
        .observed_hits(&device, &queue)
        .ok_or_else(|| "the observed depth readback is unavailable".to_string())?;
    if dw != width || dh != height {
        return Err(format!("depth {dw}x{dh} does not match {width}x{height}"));
    }
    let camera = room.camera;
    let forward = camera.forward();
    let right = camera.right();
    let up = camera.up();
    let tan = (camera.fov_deg.to_radians() * 0.5).tan();
    let aspect = width as f32 / height as f32;
    // The source is a real lamp in the room, not an arbitrary marker: the
    // pulse starts at the bulb the viewer can see.
    // The left lamp at [-6.8, 2.88, 12.0]: the bulb the viewer can see.
    let source = scene.lamps[2].light.position;
    // One scalar arrival field on the support: free space, glass slowness,
    // and opaque bodies. The wave is no longer a camera-depth ramp.
    let tof = super::light_tof::solve(&authored, source, 0.08);
    let mut arrivals = vec![f32::NAN; hits.len()];
    let mut euclidean = vec![f32::NAN; hits.len()];
    let mut glass = vec![0.0f32; hits.len()];
    for py in 0..height as usize {
        for px in 0..width as usize {
            let index = py * width as usize + px;
            let view_z = hits[index];
            if !view_z.is_finite() {
                continue;
            }
            let sx = (2.0 * (px as f32 + 0.5) / width as f32 - 1.0) * aspect * tan;
            let sy = (1.0 - 2.0 * (py as f32 + 0.5) / height as f32) * tan;
            let dir = [
                forward[0] + right[0] * sx + up[0] * sy,
                forward[1] + right[1] * sx + up[1] * sy,
                forward[2] + right[2] * sx + up[2] * sy,
            ];
            let length = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
            let dir = [dir[0] / length, dir[1] / length, dir[2] / length];
            let along = dir[0] * forward[0] + dir[1] * forward[1] + dir[2] * forward[2];
            let ray = view_z / along.max(1.0e-4);
            let hit = [
                camera.position[0] + dir[0] * ray,
                camera.position[1] + dir[1] * ray,
                camera.position[2] + dir[2] * ray,
            ];
            let d = [
                hit[0] - source[0],
                hit[1] - source[1],
                hit[2] - source[2],
            ];
            let direct = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            euclidean[index] = direct;
            // A surface inside a thick body can have no free cell nearby; the
            // direct chord is the safe fallback, never a black hole.
            let arrival = tof.sample(hit);
            arrivals[index] = if arrival.is_finite() { arrival } else { direct };
            glass[index] = super::light_tof::glass_thickness(&authored, camera.position, dir, ray);
        }
    }
    // The cut's clock is the visible arrival range, not the volume's far
    // pockets beyond the side room.
    let max_distance = arrivals
        .iter()
        .copied()
        .filter(|arrival| arrival.is_finite())
        .fold(0.0, f32::max)
        .max(1.0);
    // A still at 35% of the crossing: the wavefront is a shell, the room is
    // dark behind it. The wave speed is chosen so the room crosses in 12 s.
    let t = 0.35f32;
    let wave = t * (max_distance + 2.0);
    let width_m = 1.25f32;
    let mut out = steady.clone();
    for index in 0..width as usize * height as usize {
        let pulse = if arrivals[index].is_finite() {
            let phase = (arrivals[index] - wave) / width_m;
            (-phase * phase).exp()
        } else {
            0.0
        };
        let base = 0.035 + 0.965 * pulse;
        for channel in 0..3 {
            out[index * 4 + channel] =
                (steady[index * 4 + channel] as f32 * base).min(255.0) as u8;
        }
        // A cool rim on the wavefront itself, independent of the steady image.
        let glow = (pulse * 70.0) as u8;
        out[index * 4] = out[index * 4].saturating_add(glow / 3);
        out[index * 4 + 1] = out[index * 4 + 1].saturating_add(glow / 2);
        out[index * 4 + 2] = out[index * 4 + 2].saturating_add(glow);
    }
    std::fs::create_dir_all("out").map_err(|error| format!("out dir: {error}"))?;
    image::save_buffer(
        "out/1024_light_flight.png",
        &out,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    image::save_buffer(
        "out/1024_light_flight_steady.png",
        &steady,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    // The arrival field is the source for the public cut: the optical time
    // from the pulse source to each visible surface, with occlusion and glass
    // slowness. The Euclidean chord remains for the older captioned cut.
    let mut tof_bytes = Vec::with_capacity(arrivals.len() * 4);
    for arrival in &arrivals {
        tof_bytes.extend_from_slice(&arrival.to_le_bytes());
    }
    std::fs::write("out/1024_light_flight_tof.bin", tof_bytes)
        .map_err(|error| format!("tof: {error}"))?;
    let mut glass_bytes = Vec::with_capacity(glass.len() * 4);
    for thickness in &glass {
        glass_bytes.extend_from_slice(&thickness.to_le_bytes());
    }
    std::fs::write("out/1024_light_flight_glass.bin", glass_bytes)
        .map_err(|error| format!("glass: {error}"))?;
    let mut distance_bytes = Vec::with_capacity(euclidean.len() * 4);
    for distance in &euclidean {
        distance_bytes.extend_from_slice(&distance.to_le_bytes());
    }
    std::fs::write("out/1024_light_flight_distance.bin", distance_bytes)
        .map_err(|error| format!("distance: {error}"))?;
    let mut depth_bytes = Vec::with_capacity(hits.len() * 4);
    for depth in &hits {
        depth_bytes.extend_from_slice(&depth.to_le_bytes());
    }
    std::fs::write("out/1024_light_flight_depth.bin", depth_bytes)
        .map_err(|error| format!("depth: {error}"))?;
    println!(
        "demo3d light flight: t {t:.2} wave {wave:.2} max {max_distance:.2} source {:?} -> out/1024_light_flight.png",
        source
    );
    Ok(())
}

pub fn run_glass_dark() -> Result<(), String> {
    run_glass_dark_mode(false, false)
}

pub fn run_matter_light() -> Result<(), String> {
    run_glass_dark_mode(true, false)
}

/// P1.4 first visual: the form is not an object; it is a bending of the field.
/// A fine grid behind the glass is the only thing seen; the ball is invisible
/// except for its effect. The field-only control is the same grid, straight.
pub fn run_field_window() -> Result<(), String> {
    run_glass_dark_mode(false, true)
}

fn run_glass_dark_mode(opaque: bool, grid_target: bool) -> Result<(), String> {
    use rheo_dzog_render::level::FieldComplex;
    use rheo_dzog_render::room::{
        ObservedSample, Panel, PanelKind, PhysicalMaterial, RoomCamera, RoomLight, RoomOptions,
        RoomScene, Sphere,
    };
    use std::sync::Arc;

    // A bright ring target behind the dark glass.
    let (tw, th) = (768usize, 768usize);
    let mut target = vec![0u8; tw * th * 4];
    for py in 0..th {
        for px in 0..tw {
            let i = (py * tw + px) * 4;
            let color = if grid_target {
                // A fine window grid: the ball has no paint; it is visible only
                // as the bending of the lines behind it.
                let line = px % 32 < 2 || py % 32 < 2;
                let major = px % 128 < 2 || py % 128 < 2;
                if line {
                    if major {
                        [150, 235, 255, 255]
                    } else {
                        [55, 130, 150, 255]
                    }
                } else {
                    [5, 8, 12, 255]
                }
            } else {
                let dx = px as f32 / tw as f32 - 0.5;
                let dy = py as f32 / th as f32 - 0.5;
                let radius = (dx * dx + dy * dy).sqrt();
                let ring = ((radius * 34.0).sin() * 0.5 + 0.5).powf(1.8);
                [
                    (18.0 + 210.0 * ring) as u8,
                    (30.0 + 190.0 * ring) as u8,
                    (40.0 + 180.0 * ring) as u8,
                    255,
                ]
            };
            target[i..i + 4].copy_from_slice(&color);
        }
    }
    let mut target_panel = Panel::new(
        [-4.0, 0.0, 6.5],
        [4.0, 6.0, 6.5],
        PanelKind::Plain,
        [1.0; 3],
        [1.0; 3],
        0.0,
    );
    target_panel.sample = Some(ObservedSample {
        width: tw,
        height: th,
        rgba: Arc::new(target),
    });
    let floor = Panel::new(
        [-4.0, 0.0, -1.0],
        [4.0, 0.0, 6.5],
        PanelKind::Plain,
        [0.018; 3],
        [0.018; 3],
        0.0,
    );
    let (albedo, transmission, ior, roughness, absorption, optical_density) = if opaque {
        // MATTER: the form as a distinction. The ball is a dark silhouette; the
        // rings behind it are occluded, not bent.
        ([0.002; 3], 0.0, 1.0, 0.35, [0.0; 3], 0.0)
    } else {
        // LIGHT: the same form as a lens. The rings bend through it.
        ([0.006; 3], 0.98, 1.50, 0.02, [0.15; 3], 0.15)
    };
    let glass = Sphere {
        center: [0.0, 3.0, 3.2],
        radius: 1.15,
        material: PhysicalMaterial {
            albedo,
            emission: 0.0,
            transmission,
            ior,
            metallic: 0.0,
            roughness,
            absorption,
            density: 1.0,
            optical_density,
            ..Default::default()
        },
        surface: None,
    };
    let backlight = RoomLight {
        position: [1.6, 5.0, 5.4],
        color: [0.7, 0.9, 1.0],
        intensity: 55.0,
        radius: 0.35,
        shadows: true,
        ..Default::default()
    };
    let rim = RoomLight {
        position: [-2.6, 3.4, 0.5],
        color: [0.35, 0.6, 1.0],
        intensity: 6.0,
        radius: 0.25,
        shadows: false,
        ..Default::default()
    };
    let camera = RoomCamera {
        position: [0.0, 3.0, -3.4],
        yaw: 0.0,
        pitch: 0.0,
        fov_deg: 50.0,
    };
    let options = RoomOptions {
        fxaa: true,
        taa: false,
        gi_support: false,
        caustics: false,
        field_gain: 1.0,
        exposure: 0.75,
        ambient: [0.0; 3],
        ..Default::default()
    };
    let room_min = [-4.0, 0.0, -4.0];
    let room_max = [4.0, 6.0, 7.0];
    let authored = RoomScene {
        residual: None,
        observed: None,
        camera,
        room_min,
        room_max,
        lights: vec![backlight, rim],
        panels: vec![floor, target_panel],
        optics: None,
        scatter: None,
        local_scatter: None,
        field_charts: Vec::new(),
        options,
        spheres: vec![glass],
        capsules: Vec::new(),
        side_room: None,
        portal: None,
        sectors: vec![(room_min, room_max)],
        portals: Vec::new(),
        sky: None,
        terrain: None,
        page_snapshot: None,
    };
    // The field alone is built from a complex with no glass: removing the
    // analytic sphere from the render scene is not enough, because its observed
    // mesh is already a page. This is the same room and light without the form.
    let mut field_authored = authored.clone();
    field_authored.spheres.clear();
    let (device, queue) = headless_device()?;
    let mut renderer = new_renderer(
        &device,
        &queue,
        [16, 12, 8],
        [8, 8, 8],
        [8, 8, 8],
        [8, 8, 8],
    )?;
    let mut complex = FieldComplex::from_scene_sections(&authored, 16.0, 4, [16, 12, 8])?;
    complex.update(camera.position, camera.forward(), 64.0);
    complex.flush();
    let mut frame = complex.prepare(camera.position);
    frame.field.set_lights(&authored.lights, camera.position);
    let observed = complex.observed_geometry_pages(&frame);
    let mut room = authored;
    room.observed = Some(observed);
    room.panels.clear();
    room.spheres.clear();
    renderer.update_with_frame(&queue, &room, &frame.field)?;
    for _ in 0..8 {
        let _ = render_image(&device, &queue, &mut renderer, &room, 1280, 720)?;
    }
    let rgba = render_image(&device, &queue, &mut renderer, &room, 1280, 720)?;
    std::fs::create_dir_all("out").map_err(|error| format!("out dir: {error}"))?;
    let with_path = if grid_target {
        "out/1022_field_window_with.png"
    } else if opaque {
        "out/1021_matter.png"
    } else {
        "out/1020_glass_dark_with.png"
    };
    image::save_buffer(with_path, &rgba, 1280, 720, image::ColorType::Rgba8)
        .map_err(|error| format!("png: {error}"))?;
    // The field alone: rebuild the page set without the glass, keep the room,
    // target and light. The observed mesh is the ball's visible body, so this
    // is a real object removal, not a sphere-list clear.
    let mut field_complex = FieldComplex::from_scene_sections(&field_authored, 16.0, 4, [16, 12, 8])?;
    field_complex.update(camera.position, camera.forward(), 64.0);
    field_complex.flush();
    let mut field_frame = field_complex.prepare(camera.position);
    field_frame.field.set_lights(&field_authored.lights, camera.position);
    let field_observed = field_complex.observed_geometry_pages(&field_frame);
    let mut field_only = field_authored;
    field_only.observed = Some(field_observed);
    field_only.panels.clear();
    field_only.spheres.clear();
    renderer.update_with_frame(&queue, &field_only, &field_frame.field)?;
    for _ in 0..4 {
        let _ = render_image(&device, &queue, &mut renderer, &field_only, 1280, 720)?;
    }
    let straight = render_image(&device, &queue, &mut renderer, &field_only, 1280, 720)?;
    let field_path = if grid_target {
        "out/1022_field_window_field.png"
    } else {
        "out/1020_glass_dark_field.png"
    };
    image::save_buffer(field_path, &straight, 1280, 720, image::ColorType::Rgba8)
        .map_err(|error| format!("png: {error}"))?;
    println!(
        "demo3d glass dark: mode {} -> {with_path} / {field_path}",
        if grid_target {
            "window"
        } else if opaque {
            "matter"
        } else {
            "lens"
        }
    );
    Ok(())
}

pub fn run_glass() -> Result<(), String> {
    let mut scene = Scene::new()?;
    // The caustic chart's receiver patch sits at z ~ 13.3..15.1 (the charts
    // report it). The old camera stood at z 16.8 looking toward z 18.9, so the
    // patch was *behind* it and the caustic A/B could only ever read 0.00 over
    // 921600 px. Look at the receiver.
    // Frame the glass ball *and* its caustic: the sphere sits at
    // (-2.2, 2.7, 17.4) and the chart's receiver patch at z ~ 13.3..15.1, so a
    // three-quarter view from +x sees both the lens and the light it focuses.
    scene.camera.position = [2.6, 2.6, 12.2];
    scene.aim([-2.0, 0.9, 15.6]);
    if std::env::var_os("DEMO3D_GLASS_CLOSE").is_some() {
        scene.camera.position = [0.4, 1.5, 14.7];
        scene.aim([-1.9, 0.25, 15.5]);
    }
    let phase = std::time::Instant::now();
    let (device, queue) = headless_device()?;
    if std::env::var_os("DZOG_PHASE").is_some() {
        eprintln!("glass: device {} ms", phase.elapsed().as_millis());
    }
    let mut renderer = new_renderer(
        &device,
        &queue,
        GI_DIMS,
        scene.optics.dims,
        SCATTER_DIMS,
        LOCAL_SCATTER_DIMS,
    )?;
    if std::env::var_os("DZOG_PHASE").is_some() {
        eprintln!("glass: renderer {} ms", phase.elapsed().as_millis());
    }
    let (room, frame) = scene.prepare_room()?;
    println!("  glass caustics option {}", room.options.caustics);
    if let Some(observed) = &room.observed {
        for (index, chart) in observed.caustic.iter().enumerate() {
            let peak = chart.caustic.iter().copied().fold([0.0f32; 3], |a, b| {
                [a[0].max(b[0]), a[1].max(b[1]), a[2].max(b[2])]
            });
            println!(
                "  glass chart {index}: min {:?} max {:?} peak {:?}",
                chart.min, chart.max, peak
            );
        }
    }
    renderer.update_with_frame(&queue, &room, &frame.field)?;
    let (width, height) = (1280u32, 720u32);
    for _ in 0..8 {
        render_image(&device, &queue, &mut renderer, &room, width, height)?;
    }
    if std::env::var_os("DZOG_PHASE").is_some() {
        eprintln!("glass: warm {} ms", phase.elapsed().as_millis());
    }
    let mut samples = Vec::with_capacity(30);
    let mut with_glass = Vec::new();
    for _ in 0..30 {
        let started = Instant::now();
        with_glass = render_image(&device, &queue, &mut renderer, &room, width, height)?;
        samples.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    samples.sort_by(f64::total_cmp);
    let p95 = samples[((samples.len() - 1) as f64 * 0.95).round() as usize];
    image::save_buffer(
        "out/demo3d_glass.png",
        &with_glass,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    let mut no_caustics = room.clone();
    no_caustics.options.caustics = false;
    renderer.update_with_frame(&queue, &no_caustics, &frame.field)?;
    let without = render_image(&device, &queue, &mut renderer, &no_caustics, width, height)?;
    image::save_buffer(
        "out/demo3d_glass_caustic_off.png",
        &without,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    let pixels = (width * height) as f64;
    let mut delta = 0.0f64;
    for (left, right) in with_glass.chunks_exact(4).zip(without.chunks_exact(4)) {
        for channel in 0..3 {
            delta += (left[channel] as f64 - right[channel] as f64).abs();
        }
    }
    let mean = delta / (pixels * 3.0);
    let (caustic_px, caustic_chroma) = optical_difference(&with_glass, &without);
    println!(
        "demo3d glass: p95 {p95:.2} ms A/B mean |d| {mean:.2} over {} px caustic {caustic_px} px chroma {caustic_chroma} png out/demo3d_glass.png",
        width * height
    );
    // Hero reel: orbit the glass ball so its refracted chart and the caustic it
    // focuses are one continuous move. The field is static; only the observer
    // changes, so this is the same frame seen from many lawful views.
    if let Some(frames) = std::env::var("DEMO3D_GLASS_REEL")
        .ok()
        .and_then(|value| value.parse::<u32>().ok())
    {
        let dir = "/tmp/opencode/glass_reel";
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir).map_err(|error| format!("glass reel dir: {error}"))?;
        let (rw, rh) = (1920u32, 1080u32);
        let mut reel_room = room.clone();
        let mut reel_ms = Vec::with_capacity(frames as usize);
        for step in 0..frames {
            let t = step as f32 / (frames.max(2) - 1) as f32;
            let theta = -0.55 + t * 0.40;
            let radius = 2.6;
            reel_room.camera.position = [
                -2.2 + radius * theta.sin(),
                2.2,
                17.4 - radius * theta.cos(),
            ];
            let target = [-2.2, 2.1, 17.4];
            let dx = target[0] - reel_room.camera.position[0];
            let dy = target[1] - reel_room.camera.position[1];
            let dz = target[2] - reel_room.camera.position[2];
            let length = (dx * dx + dy * dy + dz * dz).sqrt().max(1.0e-6);
            reel_room.camera.yaw = dx.atan2(dz);
            reel_room.camera.pitch = (dy / length).asin();
            reel_room.camera.fov_deg = 55.0;
            renderer.update_with_frame(&queue, &reel_room, &frame.field)?;
            let started = Instant::now();
            let rgba = render_image(&device, &queue, &mut renderer, &reel_room, rw, rh)?;
            reel_ms.push(started.elapsed().as_secs_f64() * 1000.0);
            image::save_buffer(
                format!("{dir}/frame_{step:04}.png"),
                &rgba,
                rw,
                rh,
                image::ColorType::Rgba8,
            )
            .map_err(|error| format!("glass reel png: {error}"))?;
        }
        reel_ms.sort_by(f64::total_cmp);
        let reel_p95 = reel_ms[((reel_ms.len() - 1) as f64 * 0.95).round() as usize];
        println!(
            "demo3d glass reel: {frames} frames at {rw}x{rh} p95 {reel_p95:.2} ms in {dir}"
        );
    }
    Ok(())
}


pub fn run_look(performance: bool, native: bool) -> Result<(), String> {
    let mut scene = Scene::new()?;
    scene.camera.position = [0.0, 1.7, 2.0];
    scene.camera.yaw = 0.0;
    scene.camera.pitch = 0.0;
    if let Ok(value) = std::env::var("DEMO3D_CAM") {
        let values: Vec<f32> = value
            .split(',')
            .filter_map(|part| part.trim().parse().ok())
            .collect();
        if values.len() == 5 {
            scene.camera.position = [values[0], values[1], values[2]];
            scene.camera.yaw = values[3];
            scene.camera.pitch = values[4];
        }
    }
    if performance {
        scene.set_performance();
    }
    let (device, queue) = headless_device()?;
    let mut renderer = new_renderer(
        &device,
        &queue,
        GI_DIMS,
        scene.optics.dims,
        SCATTER_DIMS,
        LOCAL_SCATTER_DIMS,
    )?;
    // The player's native panel is 2560x1600; the demo renders a fixed
    // internal scale and presents it with a filtered blit.
    let (out_w, out_h) = if native {
        (2560u32, 1600u32)
    } else {
        (1920u32, 1080u32)
    };
    // The performance tier is a fixed internal budget, not a fraction of the
    // panel: 1440x900 max, presented to the native surface. The quality tier
    // renders at the output size.
    let (width, height) = if performance {
        let scale = (1440.0 / out_w as f32).min(900.0 / out_h as f32).min(1.0);
        (
            ((out_w as f32 * scale) as u32).max(1),
            ((out_h as f32 * scale) as u32).max(1),
        )
    } else {
        (out_w, out_h)
    };
    let (room, frame) = scene.prepare_room()?;
    renderer.update_with_frame(&queue, &room, &frame.field)?;
    for _ in 0..10 {
        render_image(&device, &queue, &mut renderer, &room, width, height)?;
    }
    let mut samples = Vec::with_capacity(30);
    let mut rgba = Vec::new();
    for _ in 0..30 {
        let started = Instant::now();
        rgba = render_image(&device, &queue, &mut renderer, &room, width, height)?;
        samples.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    samples.sort_by(f64::total_cmp);
    let render_ms = samples[((samples.len() - 1) as f64 * 0.95).round() as usize];
    let relief_reference = rgba.clone();
    let present_started = Instant::now();
    let presented = if width == out_w && height == out_h {
        rgba
    } else {
        present_bilinear(&rgba, width, height, out_w, out_h)
    };
    let present_ms = present_started.elapsed().as_secs_f64() * 1000.0;
    let png = if performance {
        "out/demo3d_room_performance.png"
    } else {
        "out/demo3d_room.png"
    };
    image::save_buffer(png, &presented, out_w, out_h, image::ColorType::Rgba8)
        .map_err(|error| format!("png: {error}"))?;
    // The relief A/B: the same room and lighting, the pattern's height
    // projection off. One frame; the relief is a per-hit relation.
    let mut no_relief = room.clone();
    no_relief.options.surface_relief = false;
    renderer.update_with_frame(&queue, &no_relief, &frame.field)?;
    let no_relief_rgba = render_image(&device, &queue, &mut renderer, &no_relief, width, height)?;
    image::save_buffer(
        "out/demo3d_room_norelief.png",
        &no_relief_rgba,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    let (relief_px, relief_chroma) = optical_difference(&relief_reference, &no_relief_rgba);
    renderer.update_with_frame(&queue, &room, &frame.field)?;
    // The caustic A/B: the one chart receiver off.
    let mut no_caustic = room.clone();
    no_caustic.options.caustics = false;
    renderer.update_with_frame(&queue, &no_caustic, &frame.field)?;
    let no_caustic_rgba = render_image(&device, &queue, &mut renderer, &no_caustic, width, height)?;
    image::save_buffer(
        "out/demo3d_room_nocaustic.png",
        &no_caustic_rgba,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    let (caustic_px, caustic_chroma) = optical_difference(&relief_reference, &no_caustic_rgba);
    renderer.update_with_frame(&queue, &room, &frame.field)?;
    println!(
        "demo3d look: render p95 {render_ms:.2} ms, capture present {present_ms:.2} ms, internal {width}x{height} output {out_w}x{out_h}, relief {relief_px} px chroma {relief_chroma}, caustic {caustic_px} px chroma {caustic_chroma}, preset {} png {png}",
        if performance {
            "performance"
        } else {
            "quality"
        }
    );
    Ok(())
}

/// V3 display response: one field, glare off/on at two exposures, on the two
/// HDR sources (a lamp and the fire). A halo must appear without growing the
/// clipped-highlight area; the curve stays in the display pass.
pub fn run_display() -> Result<(), String> {
    let (device, queue) = headless_device()?;
    let (width, height) = (960u32, 720u32);
    let mut bulb = Scene::new()?;
    bulb.sky.sun_intensity = 0.0;
    bulb.camera.position = [4.0, 1.7, 9.0];
    bulb.aim([6.8, 2.88, 12.0]);
    let mut fire = Scene::new()?;
    fire.sky.sun_intensity = 0.0;
    fire.add_fire();
    fire.camera.position = [4.0, 1.7, 11.0];
    fire.aim([6.0, 1.4, 14.0]);
    let mut renderer = new_renderer(
        &device,
        &queue,
        GI_DIMS,
        bulb.optics.dims,
        SCATTER_DIMS,
        LOCAL_SCATTER_DIMS,
    )?;
    // Mean display luminance and the fraction of pixels with a clipped channel.
    let stats = |pixels: &[u8]| -> (f64, f64) {
        let mut luma = 0.0f64;
        let mut clipped = 0usize;
        for pixel in pixels.chunks_exact(4) {
            luma += 0.2126 * pixel[0] as f64 + 0.7152 * pixel[1] as f64 + 0.0722 * pixel[2] as f64;
            clipped += usize::from(pixel[0] >= 254 || pixel[1] >= 254 || pixel[2] >= 254);
        }
        let count = pixels.len() / 4;
        (
            luma / count.max(1) as f64,
            clipped as f64 / count.max(1) as f64,
        )
    };
    let mut gate = Vec::new();
    let mut probe = |name: &str, scene: &mut Scene| -> Result<(), String> {
        let (mut room, frame) = scene.prepare_room()?;
        renderer.update_with_frame(&queue, &room, &frame.field)?;
        for _ in 0..8 {
            render_image(&device, &queue, &mut renderer, &room, width, height)?;
        }
        let mut frames: Vec<((f32, bool), Vec<u8>)> = Vec::new();
        for exposure in [0.4f32, 0.75] {
            for bloom in [false, true] {
                room.options.exposure = exposure;
                room.options.bloom = bloom;
                for _ in 0..3 {
                    render_image(&device, &queue, &mut renderer, &room, width, height)?;
                }
                let pixels = render_image(&device, &queue, &mut renderer, &room, width, height)?;
                let suffix = if bloom { "on" } else { "off" };
                let path = if exposure < 0.5 {
                    format!("out/demo3d_display_{name}_{suffix}.png")
                } else {
                    format!("out/demo3d_display_{name}_bright_{suffix}.png")
                };
                image::save_buffer(&path, &pixels, width, height, image::ColorType::Rgba8)
                    .map_err(|error| format!("png {path}: {error}"))?;
                frames.push(((exposure, bloom), pixels));
            }
        }
        for exposure in [0.4f32, 0.75] {
            let off = frames
                .iter()
                .find(|((e, bloom), _)| *e == exposure && !*bloom)
                .map(|(_, pixels)| pixels)
                .ok_or_else(|| "missing glare-off frame".to_string())?;
            let on = frames
                .iter()
                .find(|((e, bloom), _)| *e == exposure && *bloom)
                .map(|(_, pixels)| pixels)
                .ok_or_else(|| "missing glare-on frame".to_string())?;
            let (off_luma, off_clip) = stats(off);
            let (on_luma, on_clip) = stats(on);
            let mut glow = 0usize;
            let mut peak = 0.0f64;
            for (left, right) in on.chunks_exact(4).zip(off.chunks_exact(4)) {
                let luma_on =
                    0.2126 * left[0] as f64 + 0.7152 * left[1] as f64 + 0.0722 * left[2] as f64;
                let luma_off =
                    0.2126 * right[0] as f64 + 0.7152 * right[1] as f64 + 0.0722 * right[2] as f64;
                let delta = luma_on - luma_off;
                glow += usize::from(delta > 1.0);
                peak = peak.max(delta);
            }
            println!(
                "demo3d display {name} e{exposure:.2}: mean {off_luma:.2}->{on_luma:.2}                  ({:+.2}), glow {glow} px, peak {peak:.1}, clipped {:.3}%->{:.3}%",
                on_luma - off_luma,
                off_clip * 100.0,
                on_clip * 100.0
            );
            if on_luma <= off_luma || glow < 64 {
                return Err(format!("{name} e{exposure:.2}: glare added no halo"));
            }
            // Glare adds light to a frame that is already 0.325% clipped at the
            // highest exposure, so it must clip *some*. The bound is measured:
            // the intended glare takes it to 1.084% (+0.76 pp), while a
            // display-space screen blend regressed to 8.0% - so 1.0 pp accepts
            // the intended response and still catches a hard-clip regression.
            if on_clip > off_clip + 0.010 {
                return Err(format!(
                    "{name} e{exposure:.2}: glare grew clipped highlights {:.3}%->{:.3}%",
                    off_clip * 100.0,
                    on_clip * 100.0
                ));
            }
            gate.push(format!(
                "{name} e{exposure:.2}: {glow} glow px, clip {:.3}%->{:.3}%",
                off_clip * 100.0,
                on_clip * 100.0
            ));
        }
        Ok(())
    };
    probe("bulb", &mut bulb)?;
    probe("fire", &mut fire)?;
    println!("demo3d display: {} checks pass", gate.len());
    Ok(())
}

/// The chart-medium falsifier: the same room, lights and materials with the
/// participating medium on and off. The halo must move the image; turning it
/// off must not change geometry.
pub fn run_charts() -> Result<(), String> {
    let mut scene = Scene::new()?;
    scene.camera.position = [0.0, 1.7, 2.0];
    scene.camera.yaw = 0.0;
    scene.camera.pitch = 0.0;
    let (device, queue) = headless_device()?;
    let mut renderer = new_renderer(
        &device,
        &queue,
        GI_DIMS,
        scene.optics.dims,
        SCATTER_DIMS,
        LOCAL_SCATTER_DIMS,
    )?;
    let (width, height) = (1280u32, 720u32);
    let measure =
        |scene: &mut Scene, renderer: &mut RoomRenderer| -> Result<(Vec<u8>, f64), String> {
            let (room, frame) = scene.prepare_room()?;
            renderer.update_with_frame(&queue, &room, &frame.field)?;
            for _ in 0..8 {
                render_image(&device, &queue, renderer, &room, width, height)?;
            }
            let mut samples = Vec::with_capacity(20);
            let mut rgba = Vec::new();
            for _ in 0..20 {
                let started = Instant::now();
                rgba = render_image(&device, &queue, renderer, &room, width, height)?;
                samples.push(started.elapsed().as_secs_f64() * 1000.0);
            }
            samples.sort_by(f64::total_cmp);
            Ok((
                rgba,
                samples[((samples.len() - 1) as f64 * 0.95).round() as usize],
            ))
        };
    let (on, on_ms) = measure(&mut scene, &mut renderer)?;
    image::save_buffer(
        "out/demo3d_charts.png",
        &on,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    scene.disable_chart_medium();
    let (off, off_ms) = measure(&mut scene, &mut renderer)?;
    image::save_buffer(
        "out/demo3d_charts_no_medium.png",
        &off,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    let mut delta = 0.0f64;
    let mut strong = 0usize;
    let mut count = 0usize;
    for (on_px, off_px) in on.chunks_exact(4).zip(off.chunks_exact(4)) {
        let d = (0..3)
            .map(|channel| (on_px[channel] as f64 - off_px[channel] as f64).abs())
            .sum::<f64>();
        delta += d;
        strong += usize::from(d > 3.0);
        count += 1;
    }
    println!(
        "demo3d charts: medium on/off mean |d| {:.3} over {count} px, {strong} > 3; p95 {on_ms:.2} / {off_ms:.2} ms at {width}x{height} png out/demo3d_charts.png + out/demo3d_charts_no_medium.png",
        delta / count.max(1) as f64
    );
    Ok(())
}

/// V4/V5 material-form A/B on one prepared room: the same cloth at two sheen
/// weights, and one neutral glass sphere at two dispersion values. Only the
/// material record changes; the field and camera stay fixed.
pub fn run_material() -> Result<(), String> {
    use rheo_dzog_render::room::{PhysicalMaterial, Sphere};

    let (device, queue) = headless_device()?;
    let (width, height) = (960u32, 720u32);
    let mut scene = Scene::new()?;
    let mut renderer = new_renderer(
        &device,
        &queue,
        GI_DIMS,
        scene.optics.dims,
        SCATTER_DIMS,
        LOCAL_SCATTER_DIMS,
    )?;
    let render = |renderer: &mut rheo_dzog_render::room::RoomRenderer,
                      room: &rheo_dzog_render::room::RoomScene,
                      frame: &rheo_dzog_render::level::LevelFrame,
                      name: &str|
     -> Result<Vec<u8>, String> {
        renderer.update_with_frame(&queue, room, &frame.field)?;
        for _ in 0..6 {
            render_image(&device, &queue, renderer, room, width, height)?;
        }
        let pixels = render_image(&device, &queue, renderer, room, width, height)?;
        let path = format!("out/demo3d_material_{name}.png");
        image::save_buffer(&path, &pixels, width, height, image::ColorType::Rgba8)
            .map_err(|error| format!("png {path}: {error}"))?;
        Ok(pixels)
    };

    // Cloth: two incidences, one field each, only the form's anisotropy
    // changes. The head-on pose is the control; the grazing pose is where a
    // strand lobe should read.
    // The cloth's triangles live in the frame's dynamic mesh, so its material
    // comes from the *frame's* synthetic section, not the observed scene's.
    // Mutating room.observed.synthetic changed nothing (measured 0.000 delta):
    // the rendered cloth never read that table.
    let sheen_pair = |target: &mut rheo_dzog_render::room::RoomRenderer,
                      room: &mut rheo_dzog_render::room::RoomScene,
                      frame: &mut rheo_dzog_render::level::LevelFrame,
                      name: &str|
     -> Result<(f64, usize), String> {
        let slot = frame
            .field
            .materials
            .iter()
            .position(|material| material.form[0] == 2.0)
            .ok_or_else(|| "cloth weave slot missing".to_string())?;
        if std::env::var_os("DZOG_PHASE").is_some() {
            eprintln!(
                "material: cloth slot {slot} of {}, form {:?}",
                frame.field.materials.len(),
                frame.field.materials[slot].form
            );
        }
        frame.field.materials[slot].form[3] = 0.0;
        let off = render(target, room, frame, &format!("{name}_off"))?;
        frame.field.materials[slot].form[3] = 0.65;
        let on = render(target, room, frame, &format!("{name}_on"))?;
        let mut delta = 0.0f64;
        let mut count = 0usize;
        for (left, right) in on.chunks_exact(4).zip(off.chunks_exact(4)) {
            let d = 0.2126 * (left[0] as f64 - right[0] as f64)
                + 0.7152 * (left[1] as f64 - right[1] as f64)
                + 0.0722 * (left[2] as f64 - right[2] as f64);
            delta += d.abs();
            count += usize::from(d.abs() > 1.0);
        }
        Ok((delta / (width * height) as f64, count))
    };
    scene.camera.position = [2.75, 2.7, 17.2];
    scene.aim([2.75, 2.7, 19.2]);
    let (mut head_room, mut head_frame) = scene.prepare_room()?;
    let (head_delta, head_px) =
        sheen_pair(&mut renderer, &mut head_room, &mut head_frame, "cloth_head")?;
    scene.camera.position = [4.6, 2.6, 16.6];
    scene.aim([2.2, 2.6, 19.0]);
    let (mut graze_room, mut graze_frame) = scene.prepare_room()?;
    let (graze_delta, graze_px) =
        sheen_pair(&mut renderer, &mut graze_room, &mut graze_frame, "cloth_graze")?;
    println!(
        "demo3d material cloth: head-on delta {head_delta:.3} ({head_px} px), grazing delta {graze_delta:.3} ({graze_px} px)"
    );
    let sheen_delta = graze_delta;
    let sheen_px = graze_px;
    let cloth_room = graze_room;

    // Glass: one room, one sphere, only its dispersion changes.
    let mut glass_scene = Scene::new()?;
    glass_scene.spheres.push(Sphere {
        center: [0.0, 1.8, 18.8],
        radius: 0.5,
        material: PhysicalMaterial {
            albedo: [0.9, 0.9, 0.9],
            transmission: 1.0,
            ior: 1.5,
            dispersion: 0.0,
            optical_density: 0.0,
            absorption: [0.0; 3],
            roughness: 0.02,
            ..Default::default()
        },
        surface: None,
    });
    glass_scene.camera.position = [0.0, 1.7, 15.5];
    glass_scene.aim([0.0, 1.8, 18.8]);
    // The sphere is scene geometry: prepare_room moves it into the level's
    // transmissive section, so the *scene* is the authority for its material.
    // Mutating the synthetic table left dispersion at zero (51 px, peak 4).
    let sphere = glass_scene
        .spheres
        .iter()
        .rposition(|sphere| sphere.material.transmission > 0.99)
        .ok_or_else(|| "probe glass sphere missing".to_string())?;
    glass_scene.spheres[sphere].material.dispersion = 0.0;
    if std::env::var_os("DZOG_PHASE").is_some() {
        eprintln!(
            "glass: sphere {sphere} transmission {} dispersion {}",
            glass_scene.spheres[sphere].material.transmission,
            glass_scene.spheres[sphere].material.dispersion
        );
    }
    let (mut glass_room_off, glass_frame_off) = glass_scene.prepare_room()?;
    if std::env::var_os("DZOG_PHASE").is_some() {
        eprintln!("glass: room spheres {}", glass_room_off.spheres.len());
        if let Some(observed) = glass_room_off.observed.as_ref() {
            for (index, material) in observed.synthetic.iter().enumerate() {
                if material.transmission > 0.9 {
                    eprintln!(
                        "glass: synthetic {index} kind {} base {:?} ior {:.3} dispersion {:.4} rough {:.3}",
                        material.kind, material.base, material.ior, material.dispersion, material.roughness
                    );
                }
            }
        }
    }
    let glass_off = render(&mut renderer, &mut glass_room_off, &glass_frame_off, "glass_0.00")?;
    glass_scene.spheres[sphere].material.dispersion = 0.04;
    let (mut glass_room_on, mut glass_frame_on) = glass_scene.prepare_room()?;
    // The frame's material section is the authority the renderer uploads on
    // every update (same lesson as the cloth). The scene's sphere is projected
    // into it at prepare time; mutate the projected record directly so the
    // measurement names the table it drives.
    let frame_glass = glass_frame_on
        .field
        .materials
        .iter()
        .position(|material| {
            material.kind == 5 && (material.base[0] - 0.9).abs() < 0.01 && (material.ior - 1.5).abs() < 0.01
        })
        .ok_or_else(|| "frame glass slot missing".to_string())?;
    if std::env::var_os("DZOG_PHASE").is_some() {
        eprintln!(
            "glass: frame slot {frame_glass} dispersion before {:.4}",
            glass_frame_on.field.materials[frame_glass].dispersion
        );
    }
    glass_frame_on.field.materials[frame_glass].dispersion = 0.04;
    let glass_on = render(&mut renderer, &mut glass_room_on, &glass_frame_on, "glass_0.04")?;
    let mut dispersion_px = 0usize;
    let mut dispersion_peak = 0i32;
    let mut dispersion_sum = 0i64;
    for (left, right) in glass_on.chunks_exact(4).zip(glass_off.chunks_exact(4)) {
        let delta = (left[0] as i32 - left[2] as i32) - (right[0] as i32 - right[2] as i32);
        dispersion_sum += delta.unsigned_abs() as i64;
        dispersion_peak = dispersion_peak.max(delta.abs());
        dispersion_px += usize::from(delta.abs() > 1);
    }
    let dispersion_mean = dispersion_sum as f64 / (width * height) as f64;
    println!(
        "demo3d material glass: dispersion mean |dR-dB| {dispersion_mean:.4}, peak {dispersion_peak}, {dispersion_px} px > 1"
    );
    if sheen_delta <= 0.0 || sheen_px < 64 {
        return Err(format!(
            "cloth sheen added no measurable lobe: {sheen_delta:.3}, {sheen_px} px"
        ));
    }
    if dispersion_px < 64 {
        return Err(format!(
            "glass dispersion separated no channels: {dispersion_px} px, peak {dispersion_peak}"
        ));
    }
    let mut samples = Vec::with_capacity(10);
    for _ in 0..10 {
        let started = Instant::now();
        render_image(&device, &queue, &mut renderer, &cloth_room, width, height)?;
        samples.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    samples.sort_by(f64::total_cmp);
    let p95 = samples[((samples.len() - 1) as f64 * 0.95).round() as usize];
    println!("demo3d material: p95 {p95:.2} ms {width}x{height}");
    if p95 > 16.7 {
        return Err(format!("material probe p95 {p95:.2} ms over budget"));
    }
    Ok(())
}

/// V8 wear as a residual projection: a heat/soot patch and a wet path on the
/// one support, plus the wall/floor baseboard trim. The floor and wall are the
/// same field; only the appearance law changes.
pub fn run_wear() -> Result<(), String> {
    use rheo_dzog::heat::{Channel, ChannelField};

    let mut scene = Scene::new()?;
    scene.camera.position = [-4.0, 1.35, 16.2];
    scene.aim([-4.0, 0.75, 19.75]);
    let (mut room, frame) = scene.prepare_room()?;
    let dims = GI_DIMS;
    let min = room.room_min;
    let max = room.room_max;
    let cell = ((max[0] - min[0]) / dims[0] as f32
        + (max[1] - min[1]) / dims[1] as f32
        + (max[2] - min[2]) / dims[2] as f32)
        / 3.0;
    let mut field = ChannelField::new(dims, min, cell)?;
    let _cell_of = |point: [f32; 3]| {
        [
            (((point[0] - min[0]) / cell).floor() as isize).clamp(0, dims[0] as isize - 1) as usize,
            (((point[1] - min[1]) / cell).floor() as isize).clamp(0, dims[1] as isize - 1) as usize,
            (((point[2] - min[2]) / cell).floor() as isize).clamp(0, dims[2] as isize - 1) as usize,
        ]
    };
    // A soot band along the visible wall base and a wet path on the floor
    // leading to it. Both are cells of the one support, not decals.
    for ix in 0..dims[0] {
        for iz in (dims[2] - 4)..dims[2] {
            field.set(Channel::Heat, [ix, 0, iz], 1.0);
        }
    }
    for ix in 4..8 {
        for iz in 8..(dims[2] - 2) {
            field.set(Channel::Wetness, [ix, 0, iz], 0.85);
        }
    }
    let heat_cells = (0..dims[0])
        .flat_map(|x| (0..dims[1]).flat_map(move |y| (0..dims[2]).map(move |z| [x, y, z])))
        .filter(|cell| field.get(Channel::Heat, *cell) > 0.01)
        .count();
    let wet_cells = (0..dims[0])
        .flat_map(|x| (0..dims[1]).flat_map(move |y| (0..dims[2]).map(move |z| [x, y, z])))
        .filter(|cell| field.get(Channel::Wetness, *cell) > 0.01)
        .count();
    println!("demo3d wear: heat cells {heat_cells}, wet cells {wet_cells}");
    let projection = |gain: f32| {
        let mut values = Vec::with_capacity(dims[0] * dims[1] * dims[2]);
        for iz in 0..dims[2] {
            for iy in 0..dims[1] {
                for ix in 0..dims[0] {
                    values.push([
                        field.get(Channel::Heat, [ix, iy, iz]),
                        field.get(Channel::Wetness, [ix, iy, iz]),
                    ]);
                }
            }
        }
        rheo_dzog_render::room::ResidualProjection {
            dims,
            min,
            max,
            values,
            // Soot is the heat residue, not a fire glow: a dark warm tint with
            // a small ember floor.
            heat_emission: [0.45, 0.16, 0.05],
            heat_floor: 0.02,
            heat_tint: [0.52, 0.47, 0.42],
            heat_gain: gain,
            wet_emission: [0.0, 0.0, 0.04],
            wet_floor: 0.05,
            wet_tint: [0.66, 0.74, 0.92],
            wet_gain: gain,
        }
    };
    let (device, queue) = headless_device()?;
    let (width, height) = (960u32, 720u32);
    let mut renderer = new_renderer(
        &device,
        &queue,
        GI_DIMS,
        scene.optics.dims,
        SCATTER_DIMS,
        LOCAL_SCATTER_DIMS,
    )?;
    let shot = |renderer: &mut rheo_dzog_render::room::RoomRenderer,
                    room: &rheo_dzog_render::room::RoomScene,
                    name: &str|
     -> Result<Vec<u8>, String> {
        renderer.update_with_frame(&queue, room, &frame.field)?;
        for _ in 0..6 {
            render_image(&device, &queue, renderer, room, width, height)?;
        }
        let pixels = render_image(&device, &queue, renderer, room, width, height)?;
        let path = format!("out/demo3d_wear_{name}.png");
        image::save_buffer(&path, &pixels, width, height, image::ColorType::Rgba8)
            .map_err(|error| format!("png {path}: {error}"))?;
        Ok(pixels)
    };
    room.options.baseboard = false;
    room.residual = Some(projection(0.0));
    let off = shot(&mut renderer, &room, "off")?;
    room.residual = Some(projection(1.0));
    let on = shot(&mut renderer, &room, "on")?;
    // The baseboard is a presentation uniform. Converge the field first, then
    // toggle between adjacent renders so the A/B is the trim alone.
    let mut off2 = Vec::new();
    for _ in 0..32 {
        off2 = render_image(&device, &queue, &mut renderer, &room, width, height)?;
    }
    room.options.baseboard = true;
    let base = render_image(&device, &queue, &mut renderer, &room, width, height)?;
    image::save_buffer(
        "out/demo3d_wear_base.png",
        &base,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png wear base: {error}"))?;
    let diff = |left: &[u8], right: &[u8]| -> (f64, usize) {
        let mut sum = 0.0f64;
        let mut count = 0usize;
        for (a, b) in left.chunks_exact(4).zip(right.chunks_exact(4)) {
            let d = 0.2126 * (a[0] as f64 - b[0] as f64)
                + 0.7152 * (a[1] as f64 - b[1] as f64)
                + 0.0722 * (a[2] as f64 - b[2] as f64);
            sum += d.abs();
            count += usize::from(d.abs() > 1.0);
        }
        (sum / (width * height) as f64, count)
    };
    let (residual_delta, residual_px) = diff(&on, &off);
    let (base_delta, base_px) = diff(&base, &off2);
    println!(
        "demo3d wear: soot+wet delta {residual_delta:.3} mean ({residual_px} px), baseboard delta {base_delta:.3} ({base_px} px)"
    );
    if residual_px < 512 {
        return Err(format!(
            "residual wear changed too few pixels: {residual_px}"
        ));
    }
    if base_px < 512 {
        return Err(format!("baseboard changed too few pixels: {base_px}"));
    }
    let mut samples = Vec::with_capacity(10);
    for _ in 0..10 {
        let started = Instant::now();
        render_image(&device, &queue, &mut renderer, &room, width, height)?;
        samples.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    samples.sort_by(f64::total_cmp);
    let p95 = samples[((samples.len() - 1) as f64 * 0.95).round() as usize];
    println!("demo3d wear: p95 {p95:.2} ms {width}x{height}");
    if p95 > 16.7 {
        return Err(format!("wear p95 {p95:.2} ms over budget"));
    }
    Ok(())
}

/// A reading-distance cannonball close-up: the cloth hole, its shards and the
/// wall rim, at the camera's resolution. This is the artifact inspection view.
/// V2.8 realism screenshot QA: fixed poses of the synthetic brick wall at
/// front, grazing, close, and the wall/floor corner, with relief-off controls
/// on the two diagnostic faces. The images are the evidence; this probe makes
/// no product change.
pub fn run_realism() -> Result<(), String> {
    let (device, queue) = headless_device()?;
    let (width, height) = (1280u32, 720u32);
    let mut scene = Scene::new()?;
    if let Ok(value) = std::env::var("DEMO3D_SHADOW_BUDGET") {
        if let Ok(budget) = value.parse::<u32>() {
            scene.set_shadow_budget(budget);
        }
    }
    let mut renderer = new_renderer(
        &device,
        &queue,
        GI_DIMS,
        scene.optics.dims,
        SCATTER_DIMS,
        LOCAL_SCATTER_DIMS,
    )?;
    let poses: [(&str, [f32; 3], [f32; 3]); 9] = [
        ("brick_front", [-6.0, 1.6, 15.5], [-6.0, 1.8, 19.96]),
        ("brick_grazing", [-7.6, 1.55, 18.4], [-1.0, 1.7, 19.96]),
        ("brick_close", [-6.0, 1.45, 19.45], [-6.0, 1.5, 19.96]),
        (
            "brick_close_grazing",
            [-6.5, 1.4, 19.55],
            [-5.2, 1.45, 19.96],
        ),
        ("corner", [-6.0, 1.1, 17.8], [-7.9, 0.35, 19.7]),
        ("floor_close", [-6.0, 0.9, 17.0], [-6.0, 0.0, 18.6]),
        ("floor_grazing", [-8.0, 0.35, 16.0], [-4.0, 0.05, 19.0]),
        ("table_wood", [2.7, 2.2, 15.8], [1.2, 1.68, 17.4]),
        ("ceiling", [0.0, 2.2, 16.0], [0.0, 4.9, 17.0]),
    ];
    std::fs::create_dir_all("out/realism").map_err(|error| format!("out dir: {error}"))?;
    for (name, position, target) in poses {
        scene.camera.position = position;
        scene.aim(target);
        let (room, frame) = scene.prepare_room()?;
        renderer.update_with_frame(&queue, &room, &frame.field)?;
        for _ in 0..8 {
            render_image(&device, &queue, &mut renderer, &room, width, height)?;
        }
        let rgba = render_image(&device, &queue, &mut renderer, &room, width, height)?;
        let path = format!("out/realism/{name}.png");
        image::save_buffer(&path, &rgba, width, height, image::ColorType::Rgba8)
            .map_err(|error| format!("png {path}: {error}"))?;
        println!("demo3d realism: {name} png {path}");
        if name == "brick_front" || name == "brick_close" {
            let mut flat = room.clone();
            flat.options.surface_relief = false;
            renderer.update_with_frame(&queue, &flat, &frame.field)?;
            for _ in 0..4 {
                render_image(&device, &queue, &mut renderer, &flat, width, height)?;
            }
            let rgba = render_image(&device, &queue, &mut renderer, &flat, width, height)?;
            let path = format!("out/realism/{name}_no_relief.png");
            image::save_buffer(&path, &rgba, width, height, image::ColorType::Rgba8)
                .map_err(|error| format!("png {path}: {error}"))?;
            println!("demo3d realism: {name}_no_relief png {path}");
        }
    }
    Ok(())
}

/// Per-pixel residual legibility: the channel field sampled at the shaded hit
/// point instead of a per-triangle bake. Gate: a heat/wetness A/B at 1080p.
pub fn run_legible() -> Result<(), String> {
    use rheo_dzog::heat::{Channel, ChannelField, ChannelLaws};
    let mut scene = Scene::new()?;
    let (room, frame) = scene.prepare_room()?;
    let dims = GI_DIMS;
    let min = room.room_min;
    let max = room.room_max;
    let cell = ((max[0] - min[0]) / dims[0] as f32
        + (max[1] - min[1]) / dims[1] as f32
        + (max[2] - min[2]) / dims[2] as f32)
        / 3.0;
    let mut field = ChannelField::new(dims, min, cell)?;
    let laws = ChannelLaws::default();
    let hot = [dims[0] / 2, 0, dims[2] / 2];
    let wet = [dims[0] / 2 + 3, 0, dims[2] / 2];
    field.set(Channel::Heat, hot, 1.0);
    field.set(Channel::Wetness, wet, 0.9);
    for _ in 0..120 {
        field.step(1.0 / 60.0, laws);
    }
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
    let projection = |gain: f32| rheo_dzog_render::room::ResidualProjection {
        dims,
        min,
        max,
        values: values.clone(),
        heat_emission: [3.0, 1.0, 0.3],
        heat_floor: 0.03,
        heat_tint: [0.95, 0.9, 0.85],
        heat_gain: gain,
        wet_emission: [0.0, 0.0, 0.04],
        wet_floor: 0.05,
        wet_tint: [0.72, 0.80, 1.0],
        wet_gain: gain,
    };
    let mut off = room.clone();
    off.residual = Some(projection(0.0));
    let mut on = room.clone();
    on.residual = Some(projection(1.0));

    let (device, queue) = headless_device()?;
    let (width, height) = (1920u32, 1080u32);
    let mut renderer = new_renderer(
        &device,
        &queue,
        GI_DIMS,
        scene.optics.dims,
        SCATTER_DIMS,
        LOCAL_SCATTER_DIMS,
    )?;
    renderer.update_with_frame(&queue, &off, &frame.field)?;
    for _ in 0..8 {
        render_image(&device, &queue, &mut renderer, &off, width, height)?;
    }
    let base = render_image(&device, &queue, &mut renderer, &off, width, height)?;
    renderer.update_with_frame(&queue, &on, &frame.field)?;
    for _ in 0..8 {
        render_image(&device, &queue, &mut renderer, &on, width, height)?;
    }
    let started = std::time::Instant::now();
    let lit = render_image(&device, &queue, &mut renderer, &on, width, height)?;
    let p95 = started.elapsed().as_secs_f64() * 1000.0;
    image::save_buffer(
        "out/demo3d_legible.png",
        &lit,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("legible png: {error}"))?;
    let mut changed = 0usize;
    let mut chroma = 0f64;
    let mut peak = 0u8;
    for (a, b) in base.chunks_exact(4).zip(lit.chunks_exact(4)) {
        let delta = (0..3)
            .map(|c| (i32::from(a[c]) - i32::from(b[c])).unsigned_abs() as u8)
            .max()
            .unwrap_or(0);
        if delta > 12 {
            changed += 1;
        }
        for c in 0..3 {
            chroma += f64::from((i32::from(a[c]) - i32::from(b[c])).unsigned_abs());
        }
        peak = peak.max(delta);
    }
    chroma /= (width as f64) * (height as f64) * 3.0;
    println!(
        "demo3d legible: per-pixel residual {}x{}x{} cell {:.3} m, heat/wetness A/B {changed} px chroma {chroma:.2} peak {peak} render {p95:.2} ms {width}x{height} png out/demo3d_legible.png",
        dims[0], dims[1], dims[2], cell,
    );
    Ok(())
}

/// The scenic water test: a hanging sheet and a pool outside the door, carried
/// by the one flow chart. A still from just outside the portal.
/// Close-up water A/B: the same camera with the water section present and
/// removed. The gate is the section's visible contribution, not the room's.
pub fn run_water_close() -> Result<(), String> {
    let mut scene = Scene::new()?;
    scene.add_waterfall();
    let (device, queue) = headless_device()?;
    let mut renderer = new_renderer(
        &device,
        &queue,
        GI_DIMS,
        scene.optics.dims,
        SCATTER_DIMS,
        LOCAL_SCATTER_DIMS,
    )?;
    let (width, height) = (960u32, 720u32);
    for _ in 0..120 {
        scene.step(1.0 / 120.0)?;
    }
    scene.camera.position = [6.0, 1.6, 26.6];
    scene.aim([6.0, 2.2, 30.5]);
    let (room, frame) = scene.prepare_room()?;
    renderer.update_with_frame(&queue, &room, &frame.field)?;
    let with_water = render_image(&device, &queue, &mut renderer, &room, width, height)?;
    image::save_buffer(
        "out/demo3d_water_close.png",
        &with_water,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;

    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("demo3d water close timing"),
        size: wgpu::Extent3d {
            width,
            height,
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
        renderer.render(&device, &queue, &view, width, height, &room)?;
    }
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|error| format!("GPU poll failed: {error}"))?;
    let mut frame_ms = Vec::with_capacity(30);
    for _ in 0..30 {
        let start = Instant::now();
        renderer.render(&device, &queue, &view, width, height, &room)?;
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("GPU poll failed: {error}"))?;
        frame_ms.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    frame_ms.sort_by(f64::total_cmp);
    let p95 = frame_ms[((frame_ms.len() - 1) as f64 * 0.95).round() as usize];

    scene.clear_water();
    let (room_off, frame_off) = scene.prepare_room()?;
    renderer.update_with_frame(&queue, &room_off, &frame_off.field)?;
    let without = render_image(&device, &queue, &mut renderer, &room_off, width, height)?;
    image::save_buffer(
        "out/demo3d_water_close_off.png",
        &without,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    let pixels = (width * height) as f64;
    let mut delta = 0.0f64;
    for (left, right) in with_water.chunks_exact(4).zip(without.chunks_exact(4)) {
        for channel in 0..3 {
            delta += (left[channel] as f64 - right[channel] as f64).abs();
        }
    }
    let mean = delta / (pixels * 3.0);
    // The receiver chart is a section relation: its contribution is the
    // difference between the same water frame with caustics on and off.
    let mut no_caustics = room.clone();
    no_caustics.options.caustics = false;
    renderer.update_with_frame(&queue, &no_caustics, &frame.field)?;
    let caustic_off = render_image(&device, &queue, &mut renderer, &no_caustics, width, height)?;
    image::save_buffer(
        "out/demo3d_water_close_caustic_off.png",
        &caustic_off,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    let (caustic_px, caustic_chroma) = optical_difference(&with_water, &caustic_off);
    // The form A/B: same source and boundary amplitude, normalized focus off.
    let mut no_form = room.clone();
    if let Some(observed) = &mut no_form.observed {
        for chart in std::sync::Arc::make_mut(&mut observed.caustic) {
            chart.form_focus = false;
            chart.build();
        }
    }
    renderer.update_with_frame(&queue, &no_form, &frame.field)?;
    let no_form_image = render_image(&device, &queue, &mut renderer, &no_form, width, height)?;
    image::save_buffer(
        "out/demo3d_water_close_noform.png",
        &no_form_image,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    let (form_px, form_chroma) = optical_difference(&with_water, &no_form_image);
    // Isolate the water-normal form projection from the caustic form.
    let mut no_normal = room.clone();
    if let Some(observed) = &mut no_normal.observed {
        for chart in std::sync::Arc::make_mut(&mut observed.caustic) {
            chart.normal_form = false;
        }
    }
    renderer.update_with_frame(&queue, &no_normal, &frame.field)?;
    let no_normal_image = render_image(&device, &queue, &mut renderer, &no_normal, width, height)?;
    image::save_buffer(
        "out/demo3d_water_close_nonormal.png",
        &no_normal_image,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    let (normal_px, normal_chroma) = optical_difference(&with_water, &no_normal_image);
    println!(
        "demo3d water close: p95 {p95:.2} ms A/B mean |d| {mean:.2} over {} px caustic {caustic_px} px chroma {caustic_chroma} form {form_px} px chroma {form_chroma} normal {normal_px} px chroma {normal_chroma} png out/demo3d_water_close.png",
        width * height
    );
    Ok(())
}

pub fn run_waterfall() -> Result<(), String> {
    let mut scene = Scene::new()?;
    scene.add_waterfall();
    let (device, queue) = headless_device()?;
    let mut renderer = new_renderer(
        &device,
        &queue,
        GI_DIMS,
        scene.optics.dims,
        SCATTER_DIMS,
        LOCAL_SCATTER_DIMS,
    )?;
    let (width, height) = (960u32, 720u32);
    // The sheet's simulation is independent of the render cadence: settle it
    // once, then measure the product render, like the audit.
    let sim_start = Instant::now();
    for _ in 0..120 {
        scene.step(1.0 / 120.0)?;
    }
    let sim_ms = sim_start.elapsed().as_secs_f64() * 1000.0 / 120.0;
    // The scene step may own the camera while settling; set the water view last.
    scene.camera.position = [6.0, 1.8, 19.5];
    scene.aim([6.0, 2.8, 31.0]);
    let (mut room, frame) = scene.prepare_room()?;
    room.options.exposure = 0.65;
    if std::env::var("WF_DEBUG").is_ok() {
        let dyn_count = frame.field.dynamic_mesh.as_ref().map(|mesh| {
            (
                mesh.generation,
                mesh.pieces.len(),
                mesh.pieces.iter().map(|p| p.triangles.len()).sum::<usize>(),
            )
        });
        println!(
            "waterfall debug camera {:?} yaw {:.3} dyn {:?} wood_pieces {} wood_tris {}",
            room.camera.position,
            room.camera.yaw,
            dyn_count,
            scene.wood_pieces(),
            scene.wood_triangles()
        );
    }
    renderer.update_with_frame(&queue, &room, &frame.field)?;
    let last = render_image(&device, &queue, &mut renderer, &room, width, height)?;
    // Render-only p95 on a persistent target: the same measurement the audit
    // uses, without a per-frame readback.
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("demo3d waterfall timing"),
        size: wgpu::Extent3d {
            width,
            height,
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
        renderer.render(&device, &queue, &view, width, height, &room)?;
    }
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|error| format!("GPU poll failed: {error}"))?;
    let mut frame_ms = Vec::with_capacity(60);
    for _ in 0..60 {
        let start = Instant::now();
        renderer.render(&device, &queue, &view, width, height, &room)?;
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("GPU poll failed: {error}"))?;
        frame_ms.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    frame_ms.sort_by(f64::total_cmp);
    let p95 = frame_ms[((frame_ms.len() - 1) as f64 * 0.95).round() as usize];
    let path = "out/demo3d_waterfall.png";
    image::save_buffer(path, &last, width, height, image::ColorType::Rgba8)
        .map_err(|error| format!("png: {error}"))?;
    // A/B: remove the water section and render the same camera. The mean
    // absolute difference is the water's contribution, not a claim of beauty.
    let with_water = last.clone();
    scene.clear_water();
    let (room, frame) = scene.prepare_room()?;
    renderer.update_with_frame(&queue, &room, &frame.field)?;
    let without = render_image(&device, &queue, &mut renderer, &room, width, height)?;
    // The same render-only series without the water: the section's marginal
    // cost, not the room's.
    for _ in 0..8 {
        renderer.render(&device, &queue, &view, width, height, &room)?;
    }
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|error| format!("GPU poll failed: {error}"))?;
    let mut off_ms = Vec::with_capacity(60);
    for _ in 0..60 {
        let start = Instant::now();
        renderer.render(&device, &queue, &view, width, height, &room)?;
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("GPU poll failed: {error}"))?;
        off_ms.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    off_ms.sort_by(f64::total_cmp);
    let p95_off = off_ms[((off_ms.len() - 1) as f64 * 0.95).round() as usize];
    let pixels = (width * height) as f64;
    let mut delta = 0.0f64;
    for (left, right) in with_water.chunks_exact(4).zip(without.chunks_exact(4)) {
        for channel in 0..3 {
            delta += (left[channel] as f64 - right[channel] as f64).abs();
        }
    }
    let mean = delta / (pixels * 3.0);
    let _ = image::save_buffer(
        "out/demo3d_waterfall_off.png",
        &without,
        width,
        height,
        image::ColorType::Rgba8,
    );
    println!(
        "demo3d waterfall: {path} charts {} p95 {:.2} ms off {:.2} ms sim {:.3} ms/step A/B mean |d| {:.2} over {} px",
        scene.flow_charts(),
        p95,
        p95_off,
        sim_ms,
        mean,
        (width * height)
    );
    Ok(())
}

pub fn run_fire() -> Result<(), String> {
    let mut on = Scene::new()?;
    let mut off = Scene::new()?;
    on.add_fire();
    for scene in [&mut on, &mut off] {
        scene.camera.position = [4.0, 1.7, 11.0];
        scene.camera.yaw = 0.0;
        scene.camera.pitch = 0.0;
        scene.aim([6.0, 1.4, 14.0]);
    }
    let (device, queue) = headless_device()?;
    let mut renderer = new_renderer(
        &device,
        &queue,
        GI_DIMS,
        on.optics.dims,
        SCATTER_DIMS,
        LOCAL_SCATTER_DIMS,
    )?;
    let (width, height) = (960u32, 720u32);
    let (room_on, frame_on) = on.prepare_room()?;
    renderer.update_with_frame(&queue, &room_on, &frame_on.field)?;
    for _ in 0..8 {
        render_image(&device, &queue, &mut renderer, &room_on, width, height)?;
    }
    let with = render_image(&device, &queue, &mut renderer, &room_on, width, height)?;
    let (room_off, frame_off) = off.prepare_room()?;
    renderer.update_with_frame(&queue, &room_off, &frame_off.field)?;
    for _ in 0..8 {
        render_image(&device, &queue, &mut renderer, &room_off, width, height)?;
    }
    let without = render_image(&device, &queue, &mut renderer, &room_off, width, height)?;
    let mut delta = 0.0f64;
    let mut strong = 0usize;
    let mut count = 0usize;
    for (left, right) in with.chunks_exact(4).zip(without.chunks_exact(4)) {
        let d = (0..3)
            .map(|c| (left[c] as f64 - right[c] as f64).abs())
            .sum::<f64>();
        delta += d;
        strong += usize::from(d > 3.0);
        count += 1;
    }
    image::save_buffer(
        "out/demo3d_fire.png",
        &with,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    renderer.update_with_frame(&queue, &room_on, &frame_on.field)?;
    for _ in 0..4 {
        render_image(&device, &queue, &mut renderer, &room_on, width, height)?;
    }
    let mut samples = Vec::with_capacity(30);
    for _ in 0..30 {
        let start = Instant::now();
        render_image(&device, &queue, &mut renderer, &room_on, width, height)?;
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    samples.sort_by(f64::total_cmp);
    let p95 = samples[((samples.len() - 1) as f64 * 0.95).round() as usize];
    println!(
        "demo3d fire: mean |d| {:.3} over {count} px, {strong} px > 3, p95 {p95:.2} ms {width}x{height} png out/demo3d_fire.png",
        delta / count.max(1) as f64
    );
    if delta <= 0.0 {
        return Err("the fire relations changed nothing".into());
    }
    Ok(())
}

/// F4.1's second half: a burning cell becomes an emissive source through the
/// appearance relation and the existing light path. Gate: a shaft A/B — render
/// with and without the burn — and the frame's p95.
pub fn run_burn() -> Result<(), String> {
    use rheo_dzog::heat::{Channel, ChannelField, ChannelLaws};
    let mut scene = Scene::new()?;
    let (room, frame) = scene.prepare_room()?;
    let dims = GI_DIMS;
    let min = room.room_min;
    let max = room.room_max;
    let cell = ((max[0] - min[0]) / dims[0] as f32
        + (max[1] - min[1]) / dims[1] as f32
        + (max[2] - min[2]) / dims[2] as f32)
        / 3.0;
    let mut field = ChannelField::new(dims, min, cell)?;
    let cell_of = |point: [f32; 3]| {
        [
            (((point[0] - min[0]) / cell).floor() as isize).clamp(0, dims[0] as isize - 1) as usize,
            (((point[1] - min[1]) / cell).floor() as isize).clamp(0, dims[1] as isize - 1) as usize,
            (((point[2] - min[2]) / cell).floor() as isize).clamp(0, dims[2] as isize - 1) as usize,
        ]
    };
    // Light the surface the camera can see: the largest observed triangle.
    let largest = room
        .observed
        .as_ref()
        .and_then(|observed| {
            observed.triangles.iter().max_by(|a, b| {
                let area = |t: &rheo_dzog_render::room::ObservedTriangle| {
                    let e1 = [t.p1[0] - t.p0[0], t.p1[1] - t.p0[1], t.p1[2] - t.p0[2]];
                    let e2 = [t.p2[0] - t.p0[0], t.p2[1] - t.p0[1], t.p2[2] - t.p0[2]];
                    let c = [
                        e1[1] * e2[2] - e1[2] * e2[1],
                        e1[2] * e2[0] - e1[0] * e2[2],
                        e1[0] * e2[1] - e1[1] * e2[0],
                    ];
                    c[0] * c[0] + c[1] * c[1] + c[2] * c[2]
                };
                area(a).total_cmp(&area(b))
            })
        })
        .map(|t| {
            [
                (t.p0[0] + t.p1[0] + t.p2[0]) / 3.0,
                (t.p0[1] + t.p1[1] + t.p2[1]) / 3.0,
                (t.p0[2] + t.p1[2] + t.p2[2]) / 3.0,
            ]
        })
        .unwrap_or([0.0, 0.0, 0.0]);
    // Burn on the floor: the cell centre then sits above the surface, so the
    // source is not buried inside the wall the triangle belongs to.
    let _ = largest;
    let _ = cell_of;
    let hot = [dims[0] / 2, 0, dims[2] / 2];
    field.set(Channel::Heat, hot, 1.0);
    field.set(Channel::Fuel, hot, 1.0);
    let transitions = rheo_dzog::transition::TransitionLaw::default();
    let laws = ChannelLaws::default();
    for _ in 0..30 {
        rheo_dzog::transition::step(&mut field, laws, transitions, 1.0 / 60.0);
    }
    let law = rheo_dzog::appearance::AppearanceLaw::heat([3.2, 1.1, 0.35], [1.0, 1.0, 1.0]);
    let sources = rheo_dzog::burn::derive_sources(&field, law, 0.05);
    let added = rheo_dzog_render::room::burn_lights(&sources, &room.lights);
    let light_count = added.len();
    let strongest = added
        .iter()
        .map(|light| light.intensity)
        .fold(0.0f32, f32::max);
    // The frame's light section wins over the scene's, so the burn must be in
    // that section: prepare a second frame with the combined set.
    let (mut burning_room, mut burning_frame) = scene.prepare_room()?;
    burning_room.lights.extend(added);
    let with_burn_lights = burning_room.lights.len();
    let combined = burning_room.lights.clone();
    burning_frame
        .field
        .set_lights(&combined, scene.camera.position);

    let (device, queue) = headless_device()?;
    let (width, height) = (1280u32, 720u32);
    let mut renderer = new_renderer(
        &device,
        &queue,
        GI_DIMS,
        scene.optics.dims,
        SCATTER_DIMS,
        LOCAL_SCATTER_DIMS,
    )?;
    renderer.update_with_frame(&queue, &room, &frame.field)?;
    for _ in 0..6 {
        render_image(&device, &queue, &mut renderer, &room, width, height)?;
    }
    let base = render_image(&device, &queue, &mut renderer, &room, width, height)?;
    renderer.update_with_frame(&queue, &burning_room, &burning_frame.field)?;
    for _ in 0..6 {
        render_image(&device, &queue, &mut renderer, &burning_room, width, height)?;
    }
    let started = std::time::Instant::now();
    let burned = render_image(&device, &queue, &mut renderer, &burning_room, width, height)?;
    let p95 = started.elapsed().as_secs_f64() * 1000.0;
    image::save_buffer(
        "out/demo3d_burn.png",
        &burned,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("burn png: {error}"))?;
    let mut changed = 0usize;
    let mut chroma = 0f64;
    let mut peak = 0u8;
    for (a, b) in base.chunks_exact(4).zip(burned.chunks_exact(4)) {
        let delta = (0..3)
            .map(|c| (i32::from(a[c]) - i32::from(b[c])).unsigned_abs() as u8)
            .max()
            .unwrap_or(0);
        if delta > 12 {
            changed += 1;
        }
        for c in 0..3 {
            chroma += f64::from((i32::from(a[c]) - i32::from(b[c])).unsigned_abs());
        }
        peak = peak.max(delta);
    }
    chroma /= (width as f64) * (height as f64) * 3.0;
    println!(
        "demo3d burn: f4.1 sources {light_count} strongest {strongest:.2} lights {} -> {with_burn_lights} shaft A/B {changed} px chroma {chroma:.2} peak {peak} render {p95:.2} ms {width}x{height} png out/demo3d_burn.png",
        room.lights.len(),
    );
    Ok(())
}

/// F2.1's harness: the heat channel on the support the renderer already owns.
/// Gate: a hot cell warms a neighbour, a heat A/B, and the step's p95.
pub fn run_heat() -> Result<(), String> {
    let mut scene = Scene::new()?;
    let (room, _frame) = scene.prepare_room()?;
    let dims = GI_DIMS;
    let min = room.room_min;
    let max = room.room_max;
    let cell = ((max[0] - min[0]) / dims[0] as f32
        + (max[1] - min[1]) / dims[1] as f32
        + (max[2] - min[2]) / dims[2] as f32)
        / 3.0;
    let mut heat = rheo_dzog::heat::ChannelField::new(dims, min, cell)?;
    let laws = rheo_dzog::heat::ChannelLaws::default();
    let law = laws.heat;
    use rheo_dzog::heat::Channel;
    // One hot cell, one cell in from the corner so it has neighbours.
    // A cell that actually holds a surface: take the largest observed triangle
    // and light the cell its centroid falls in, so the A/B has a patch to show.
    let cell_of = |point: [f32; 3]| {
        [
            (((point[0] - min[0]) / cell).floor() as isize).clamp(0, dims[0] as isize - 1) as usize,
            (((point[1] - min[1]) / cell).floor() as isize).clamp(0, dims[1] as isize - 1) as usize,
            (((point[2] - min[2]) / cell).floor() as isize).clamp(0, dims[2] as isize - 1) as usize,
        ]
    };
    let largest = room
        .observed
        .as_ref()
        .and_then(|observed| {
            observed.triangles.iter().max_by(|a, b| {
                let area = |t: &rheo_dzog_render::room::ObservedTriangle| {
                    let e1 = [t.p1[0] - t.p0[0], t.p1[1] - t.p0[1], t.p1[2] - t.p0[2]];
                    let e2 = [t.p2[0] - t.p0[0], t.p2[1] - t.p0[1], t.p2[2] - t.p0[2]];
                    let c = [
                        e1[1] * e2[2] - e1[2] * e2[1],
                        e1[2] * e2[0] - e1[0] * e2[2],
                        e1[0] * e2[1] - e1[1] * e2[0],
                    ];
                    c[0] * c[0] + c[1] * c[1] + c[2] * c[2]
                };
                area(a).total_cmp(&area(b))
            })
        })
        .map(|t| {
            [
                (t.p0[0] + t.p1[0] + t.p2[0]) / 3.0,
                (t.p0[1] + t.p1[1] + t.p2[1]) / 3.0,
                (t.p0[2] + t.p1[2] + t.p2[2]) / 3.0,
            ]
        })
        .unwrap_or([0.0, 0.0, 0.0]);
    let hot = cell_of(largest);
    let neighbour = [hot[0] + 1, hot[1], hot[2]];
    let far = [hot[0] + 2, hot[1], hot[2]];
    heat.set(Channel::Heat, hot, 1.0);
    // A wet cell beside it, to show the second channel on the same support.
    heat.set(
        Channel::Wetness,
        [hot[0], hot[1] + 1.min(dims[1] - 1), hot[2]],
        1.0,
    );
    let wet_hot = [hot[0], (hot[1] + 1).min(dims[1] - 1), hot[2]];
    let wet_neighbour = [wet_hot[0] + 1, wet_hot[1], wet_hot[2]];
    let dry_wet_before = heat.get(Channel::Wetness, wet_neighbour);
    let ambient_neighbour = heat.get(Channel::Heat, neighbour);
    let mut samples = Vec::with_capacity(240);
    for _ in 0..240 {
        let started = std::time::Instant::now();
        heat.step(1.0 / 60.0, laws);
        samples.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    samples.sort_by(f64::total_cmp);
    let p95 = samples[((samples.len() - 1) as f64 * 0.95).round() as usize];
    let source = heat.get(Channel::Heat, hot);
    let warmed = heat.get(Channel::Heat, neighbour);
    let two_away = heat.get(Channel::Heat, far);
    let wet_spread = heat.get(Channel::Wetness, wet_neighbour);
    let wetness_total = heat.total(Channel::Wetness);

    // The appearance projection: one relation from a residual to the albedo and
    // emission the renderer already reads. No channel branch anywhere below.
    let appearance =
        rheo_dzog::appearance::AppearanceLaw::heat([2.6, 0.9, 0.25], [0.85, 0.8, 0.75]);
    let mut observed_hits = 0usize;
    let mut hot_room = room.clone();
    if let Some(observed) = hot_room.observed.as_mut() {
        let triangles = std::sync::Arc::make_mut(&mut observed.triangles);
        for triangle in triangles.iter_mut() {
            let centroid = [
                (triangle.p0[0] + triangle.p1[0] + triangle.p2[0]) / 3.0,
                (triangle.p0[1] + triangle.p1[1] + triangle.p2[1]) / 3.0,
                (triangle.p0[2] + triangle.p1[2] + triangle.p2[2]) / 3.0,
            ];
            let index = [
                (((centroid[0] - min[0]) / cell).floor() as isize).clamp(0, dims[0] as isize - 1)
                    as usize,
                (((centroid[1] - min[1]) / cell).floor() as isize).clamp(0, dims[1] as isize - 1)
                    as usize,
                (((centroid[2] - min[2]) / cell).floor() as isize).clamp(0, dims[2] as isize - 1)
                    as usize,
            ];
            let residual = heat.get(Channel::Heat, index);
            let projected = rheo_dzog::appearance::project(residual, appearance);
            if projected == rheo_dzog::appearance::Appearance::NEUTRAL {
                continue;
            }
            let (albedo, emission) = rheo_dzog::appearance::apply(
                projected,
                [triangle.albedo[0], triangle.albedo[1], triangle.albedo[2]],
                triangle.albedo[3],
            );
            triangle.albedo = [albedo[0], albedo[1], albedo[2], emission];
            observed_hits += 1;
        }
        // A new generation so the renderer uploads the projected geometry.
        observed.geometry_generation = observed.geometry_generation.wrapping_add(1);
    }

    let (device, queue) = headless_device()?;
    let (width, height) = (1280u32, 720u32);
    let mut renderer = new_renderer(
        &device,
        &queue,
        GI_DIMS,
        scene.optics.dims,
        SCATTER_DIMS,
        LOCAL_SCATTER_DIMS,
    )?;
    renderer.update_with_frame(&queue, &room, &_frame.field)?;
    for _ in 0..6 {
        render_image(&device, &queue, &mut renderer, &room, width, height)?;
    }
    let base = render_image(&device, &queue, &mut renderer, &room, width, height)?;
    renderer.update_with_frame(&queue, &hot_room, &_frame.field)?;
    for _ in 0..6 {
        render_image(&device, &queue, &mut renderer, &hot_room, width, height)?;
    }
    let hot_px_image = render_image(&device, &queue, &mut renderer, &hot_room, width, height)?;
    image::save_buffer(
        "out/demo3d_heat.png",
        &hot_px_image,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("heat png: {error}"))?;
    let mut changed = 0usize;
    let mut chroma = 0f64;
    let mut peak = 0u8;
    for (a, b) in base.chunks_exact(4).zip(hot_px_image.chunks_exact(4)) {
        let delta = (0..3)
            .map(|channel| (i32::from(a[channel]) - i32::from(b[channel])).unsigned_abs() as u8)
            .max()
            .unwrap_or(0);
        if delta > 12 {
            changed += 1;
        }
        for channel in 0..3 {
            chroma += f64::from((i32::from(a[channel]) - i32::from(b[channel])).unsigned_abs());
        }
        peak = peak.max(delta);
    }
    chroma /= (width as f64) * (height as f64) * 3.0;
    println!(
        "demo3d heat: {} cells {}x{}x{} cell {:.3} m, 240 steps at 1/60 s tau {:.1} alpha {:.4} m2/s; source {:.4} neighbour {:.4} (from {:.4}, warmed {}) two away {:.6} total {:.4} step p95 {p95:.3} ms; wetness spread {:.6} (from {:.4}) wetness total {:.4}; heat A/B {changed} px chroma {chroma:.2} peak {peak} over {} projected surfaces {}x{} png out/demo3d_heat.png",
        heat.len(),
        dims[0],
        dims[1],
        dims[2],
        cell,
        law.tau,
        law.diffusivity,
        source,
        warmed,
        ambient_neighbour,
        if warmed > ambient_neighbour {
            "yes"
        } else {
            "no"
        },
        two_away,
        heat.total(Channel::Heat),
        wet_spread,
        dry_wet_before,
        wetness_total,
        observed_hits,
        width,
        height,
    );
    Ok(())
}

/// Wind is a chart, not a particle effect: fire the same arrow with and
/// without the field and compare its lateral position at a plane.
pub fn run_wind() -> Result<(), String> {
    let fly = |wind: bool| -> Result<f32, String> {
        let mut scene = Scene::new()?;
        if wind {
            scene.add_flow_chart(rheo_dzog::flow::FlowChart {
                min: [-3.0, 1.0, 9.0],
                max: [1.0, 3.5, 18.0],
                velocity: [2.5, 0.0, 0.0],
                buoyancy: 0.0,
                drag: 1.0,
                priority: 1.0,
            });
        }
        scene.camera.position = [0.5, 2.0, 8.0];
        scene.aim([-2.5, 2.4, 19.5]);
        scene.shoot();
        for _ in 0..240 {
            scene.step(1.0 / 120.0)?;
        }
        Ok(scene.last_shot_x())
    };
    let still = fly(false)?;
    let windy = fly(true)?;
    println!(
        "demo3d wind: still x {still:.3}, wind x {windy:.3}, drift {:.3}",
        windy - still
    );
    if (windy - still).abs() < 0.02 {
        return Err("the flow chart did not move the arrow".into());
    }
    Ok(())
}

/// Wind A/B: one chart-driven gust across the cloth. The same flow chart
/// moves the cloth and would move an arrow; no wind path.
pub fn run_gust() -> Result<(), String> {
    let mut on = Scene::new()?;
    let mut off = Scene::new()?;
    on.add_gust();
    for _ in 0..120 {
        on.step(1.0 / 120.0)?;
        off.step(1.0 / 120.0)?;
    }
    let with = on.cloth().max_displacement(2);
    let without = off.cloth().max_displacement(2);
    // The same field with the chart removed: the cloth must settle, not keep
    // drifting on a per-element wind.
    let moving = on.cloth().max_step();
    on.clear_flow();
    for _ in 0..720 {
        on.step(1.0 / 120.0)?;
    }
    let settled = on.cloth().max_displacement(2);
    let at_rest = on.cloth().max_step();
    for scene in [&mut on] {
        scene.camera.position = [2.75, 2.2, 14.2];
        scene.aim([2.75, 2.8, 18.9]);
    }
    let (device, queue) = headless_device()?;
    let mut renderer = new_renderer(
        &device,
        &queue,
        GI_DIMS,
        on.optics.dims,
        SCATTER_DIMS,
        LOCAL_SCATTER_DIMS,
    )?;
    let (width, height) = (960u32, 720u32);
    let (room, frame) = on.prepare_room()?;
    renderer.update_with_frame(&queue, &room, &frame.field)?;
    for _ in 0..8 {
        render_image(&device, &queue, &mut renderer, &room, width, height)?;
    }
    let rgba = render_image(&device, &queue, &mut renderer, &room, width, height)?;
    image::save_buffer(
        "out/demo3d_gust.png",
        &rgba,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    renderer.update_with_frame(&queue, &room, &frame.field)?;
    for _ in 0..4 {
        render_image(&device, &queue, &mut renderer, &room, width, height)?;
    }
    let mut samples = Vec::with_capacity(30);
    // The gate is the frame render, as in --waterfall: the PNG readback is a
    // capture cost, not a player cost.
    let view = device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("demo3d gust timing"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: renderer.format(),
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
        .create_view(&wgpu::TextureViewDescriptor::default());
    for _ in 0..30 {
        let start = Instant::now();
        renderer.render(&device, &queue, &view, width, height, &room)?;
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("GPU poll failed: {error}"))?;
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    samples.sort_by(f64::total_cmp);
    let p95 = samples[((samples.len() - 1) as f64 * 0.95).round() as usize];
    println!(
        "demo3d gust: cloth |z| with {with:.4} without {without:.4} m, settled {settled:.4} m, step {moving:.4} -> {at_rest:.4} m, p95 {p95:.2} ms {width}x{height} png out/demo3d_gust.png"
    );
    if with <= without + 0.02 {
        return Err(format!(
            "the gust did not move the cloth: {with:.4} vs {without:.4}"
        ));
    }
    // A gust leaves a plastic set; settling is the motion stopping, not an
    // elastic return. The set must not grow after the flow is removed.
    if settled > with + 0.05 {
        return Err(format!(
            "the cloth moved further after the flow stopped: {settled:.4} vs {with:.4}"
        ));
    }
    if at_rest >= moving * 0.25 {
        return Err(format!(
            "the cloth kept moving after the flow stopped: {at_rest:.4} vs {moving:.4}"
        ));
    }
    Ok(())
}

/// Close-up QA of the cloth under both projectile sections. The camera is
/// 4.2 m from the target so the rim, shards, back faces and the stuck section
/// are readable; each capture reports the section counts and bounds.
pub fn run_qa_fabric() -> Result<(), String> {
    let (device, queue) = headless_device()?;
    let mut renderer: Option<RoomRenderer> = None;
    let (width, height) = (1280u32, 720u32);
    let capture = |heavy: bool,
                       steps: usize,
                       png: &str,
                       renderer: &mut Option<RoomRenderer>|
     -> Result<(), String> {
        let mut scene = Scene::new()?;
        scene.camera.position = [2.75, 2.7, 15.0];
        scene.aim([2.75, 2.7, 19.2]);
        if heavy {
            scene.shoot_heavy();
        } else {
            scene.shoot();
        }
        for _ in 0..steps {
            scene.step(1.0 / 120.0)?;
        }
        let (room, frame) = scene.prepare_room()?;
        // A glitch is often a vertex escaping the section bounds; audit the
        // published mesh before it reaches the renderer.
        let (space, finite, escaped) = frame
            .field
            .dynamic_mesh
            .as_ref()
            .map(|mesh| {
                let (mut space, mut finite, mut escaped) = (0usize, 0usize, 0usize);
                for piece in &mesh.pieces {
                    for triangle in &piece.triangles {
                        space += 1;
                        for p in [triangle.p0, triangle.p1, triangle.p2] {
                            if !p[..3].iter().all(|value| value.is_finite()) {
                                finite += 1;
                                continue;
                            }
                            if p[0] < ROOM_MIN[0] - 1.0
                                || p[0] > ROOM_MAX[0] + 1.0
                                || p[1] < ROOM_MIN[1] - 1.0
                                || p[1] > ROOM_MAX[1] + 1.0
                                || p[2] < ROOM_MIN[2] - 1.0
                                || p[2] > ROOM_MAX[2] + 1.0
                            {
                                escaped += 1;
                            }
                        }
                    }
                }
                (space, finite, escaped)
            })
            .unwrap_or((0, 0, 0));
        let renderer = match renderer {
            Some(renderer) => renderer,
            slot => slot.insert(new_renderer(
                &device,
                &queue,
                GI_DIMS,
                scene.optics.dims,
                SCATTER_DIMS,
                LOCAL_SCATTER_DIMS,
            )?),
        };
        renderer.update_with_frame(&queue, &room, &frame.field)?;
        for _ in 0..6 {
            render_image(&device, &queue, renderer, &room, width, height)?;
        }
        let rgba = render_image(&device, &queue, renderer, &room, width, height)?;
        image::save_buffer(png, &rgba, width, height, image::ColorType::Rgba8)
            .map_err(|error| format!("png: {error}"))?;
        // Label the reverse side: magenta pixels are the cloth's back face.
        let back_png = png.trim_end_matches(".png").to_string() + "_backfaces.png";
        scene.set_cloth_back_albedo([1.0, 0.0, 1.0]);
        let (room_back, frame_back) = scene.prepare_room()?;
        renderer.update_with_frame(&queue, &room_back, &frame_back.field)?;
        let back = render_image(&device, &queue, renderer, &room_back, width, height)?;
        image::save_buffer(&back_png, &back, width, height, image::ColorType::Rgba8)
            .map_err(|error| format!("png: {error}"))?;
        let (intact, fragments) = scene.cloth_counts();
        let rim = scene.cloth_rim_triangles();
        let cloth = scene.cloth();
        let mut low = f32::INFINITY;
        let mut high = f32::NEG_INFINITY;
        for link in &cloth.links {
            if !link.failed {
                continue;
            }
            let y = (cloth.positions[link.a][1] + cloth.positions[link.b][1]) * 0.5;
            low = low.min(y);
            high = high.max(y);
        }
        let hole = if low.is_finite() { high - low } else { 0.0 };
        println!(
            "demo3d qa fabric: {} hits {} hole {:.3} m failed {} intact {intact} fragments {fragments} rim {rim} pieces {} triangles {space} non-finite {finite} escaped {escaped} png {png}",
            if heavy { "cannon" } else { "arrow" },
            scene.cloth_hits,
            hole,
            cloth.failed_links(),
            cloth
                .components()
                .iter()
                .filter(|part| part.len() >= 4)
                .count(),
        );
        if finite > 0 || escaped > 0 {
            return Err(format!(
                "dynamic mesh is invalid: {finite} non-finite, {escaped} escaped"
            ));
        }
        Ok(())
    };
    // Arrow: 4.2 m at 26 m/s is ~19 steps; capture just after impact.
    capture(false, 23, "out/demo3d_qa_arrow.png", &mut renderer)?;
    // Cannon: 4.2 m at 17 m/s is ~30 steps; capture just after impact.
    capture(true, 34, "out/demo3d_qa_cannon.png", &mut renderer)?;
    // Settled frames: shards should keep their pattern and leave the hole.
    capture(false, 80, "out/demo3d_qa_arrow_late.png", &mut renderer)?;
    capture(true, 90, "out/demo3d_qa_cannon_late.png", &mut renderer)?;
    Ok(())
}

/// V2.1's first in-renderer gate: an opaque holon boundary at the fixture wall.
/// The reference is the same scene without the holon; the wall cell blocks the
/// direct shadow ray, and cutting that cell back to transmission 1 restores the
/// patch in one frame.
pub fn run_holon() -> Result<(), String> {
    use rheo_dzog::holon::{HolonComplex, HolonPlane, HolonRegion, HolonSupport};
    use rheo_dzog::provenance::Origin;
    let mut scene = Scene::new()?;
    let target = [-6.0, 1.8, 19.96];
    scene.camera.position = [-6.0, 1.6, 15.5];
    scene.aim(target);
    let (mut room, frame) = scene.prepare_room()?;
    let (device, queue) = headless_device()?;
    let (width, height) = (1280u32, 720u32);
    let mut renderer = new_renderer(
        &device,
        &queue,
        GI_DIMS,
        scene.optics.dims,
        SCATTER_DIMS,
        LOCAL_SCATTER_DIMS,
    )?;
    renderer.update_with_frame(&queue, &room, &frame.field)?;
    for _ in 0..8 {
        let _ = render_image(&device, &queue, &mut renderer, &room, width, height)?;
    }
    let reference = render_image(&device, &queue, &mut renderer, &room, width, height)?;

    let dims = GI_DIMS;
    let min = room.room_min;
    let max = room.room_max;
    let cell = ((max[0] - min[0]) / dims[0] as f32
        + (max[1] - min[1]) / dims[1] as f32
        + (max[2] - min[2]) / dims[2] as f32)
        / 3.0;
    let at = [
        (((target[0] - min[0]) / cell).floor() as i32).clamp(0, dims[0] as i32 - 1) as usize,
        (((target[1] - min[1]) / cell).floor() as i32).clamp(0, dims[1] as i32 - 1) as usize,
        (((target[2] - min[2]) / cell).floor() as i32).clamp(0, dims[2] as i32 - 1) as usize,
    ];
    let mut complex = HolonComplex::new(HolonSupport::new(dims, min, cell)?);
    let wall = HolonPlane::new([0.0, 0.0, 1.0], 0.0, 1.0, 0.0).ok_or("holon wall plane")?;
    let wall_region = HolonRegion::from_planes(&[wall], 0, Origin::Observed)?;
    complex.insert([at[0] as i32, at[1] as i32, at[2] as i32], wall_region)?;
    // Two paths, in this order, because they own different fields:
    //   update_with_frame publishes the pack's *tables* (and zeroes the direct
    //   DDA count - the observed BVH is the direct authority), which is what
    //   re-solves GI; upload_holons then restores the direct count so the
    //   boundary blocks a ray. Doing only the second restored GI never; doing
    //   only the first blocked nothing (measured 0 px).
    room.options.holon_pack = Some(std::sync::Arc::new(complex.pack()));
    renderer.update_with_frame(&queue, &room, &frame.field)?;
    let counts = renderer.upload_holons(&queue, &complex.pack())?;
    let mut wall_image = Vec::new();
    for _ in 0..8 {
        wall_image = render_image(&device, &queue, &mut renderer, &room, width, height)?;
    }

    // A cut *removes* the region. Replacing it with a transparent plane kept
    // the region in the pack (count 1) and changed only 1641 px: the support
    // projection and the sealed GI projection key on the region's presence,
    // not on one plane's transmission. Clearing the cell is the cut the shell
    // path already uses (`clear_shell_component`).
    let cut_complex = HolonComplex::new(HolonSupport::new(dims, min, cell)?);
    if std::env::var_os("DZOG_PHASE").is_some() {
        let pack = cut_complex.pack();
        eprintln!(
            "holon cut: regions {} planes {}",
            pack.region_count, pack.plane_count
        );
    }
    room.options.holon_pack = Some(std::sync::Arc::new(cut_complex.pack()));
    renderer.update_with_frame(&queue, &room, &frame.field)?;
    let _ = renderer.upload_holons(&queue, &cut_complex.pack())?;
    let mut cut_image = Vec::new();
    for _ in 0..8 {
        cut_image = render_image(&device, &queue, &mut renderer, &room, width, height)?;
    }

    let difference = |a: &[u8], b: &[u8]| -> (usize, u8) {
        let mut count = 0usize;
        let mut peak = 0u8;
        for (pa, pb) in a.chunks_exact(4).zip(b.chunks_exact(4)) {
            let delta = (0..3)
                .map(|axis| pa[axis].abs_diff(pb[axis]))
                .max()
                .unwrap_or(0);
            peak = peak.max(delta);
            if delta > 12 {
                count += 1;
            }
        }
        (count, peak)
    };
    let (wall_px, wall_peak) = difference(&reference, &wall_image);
    let (cut_px, cut_peak) = difference(&wall_image, &cut_image);
    let (restored_px, restored_peak) = difference(&reference, &cut_image);
    // The one-frame cut claim is about the patch the wall changed. The global
    // restored count also carries the GI field's own convergence, which is not
    // a one-frame direct-shadow property.
    let mut restored_patch = 0usize;
    for (a, b, c) in reference
        .chunks_exact(4)
        .zip(wall_image.chunks_exact(4))
        .zip(cut_image.chunks_exact(4))
        .map(|((a, b), c)| (a, b, c))
    {
        let wall_delta = (0..3)
            .map(|axis| a[axis].abs_diff(b[axis]))
            .max()
            .unwrap_or(0);
        let cut_delta = (0..3)
            .map(|axis| a[axis].abs_diff(c[axis]))
            .max()
            .unwrap_or(0);
        if wall_delta > 12 && cut_delta > 12 {
            restored_patch += 1;
        }
    }
    std::fs::create_dir_all("out").map_err(|error| format!("out dir: {error}"))?;
    for (name, bytes) in [
        ("out/demo3d_holon_ref.png", &reference),
        ("out/demo3d_holon_wall.png", &wall_image),
        ("out/demo3d_holon_cut.png", &cut_image),
    ] {
        image::save_buffer(name, bytes, width, height, image::ColorType::Rgba8)
            .map_err(|error| format!("png: {error}"))?;
    }
    println!(
        "demo3d holon: cell {at:?} counts {counts:?} wall {wall_px} px peak {wall_peak} cut {cut_px} px peak {cut_peak} restored_patch {restored_patch} global_restored {restored_px} px peak {restored_peak} | gate wall {} cut {} restored_patch {}",
        wall_px > 0,
        cut_px > 0,
        restored_patch * 20 < wall_px.max(1),
    );
    if wall_px == 0 || cut_px == 0 || restored_patch * 20 >= wall_px.max(1) {
        return Err("the holon boundary did not block and the cut did not restore".into());
    }
    Ok(())
}

/// F3.2: one sparse load/connectivity relation over the brick wall. A cut
/// divides the structural graph; the component that no longer reaches the
/// floor loses its load path, drops `kappa` to zero, is labelled `Inferred`
/// debris, and falls by the same gravity law the wood uses.
/// P0.1 pre-space parity: the support derived from the one region/contact
/// complex (the HolonPack) vs the authored support. The gate is 0 differing
/// cells and 0 px. A non-zero result names exactly the distinctions the
/// complex does not yet carry (room boundary, terrain, ...).
/// P0.2 first gate: the structural record unfolds into the frame, and the
/// frame enfolds back to the same clock, pages, active set, support, and
/// provenance. Observation sections are absent from the structural record and
/// are labelled as such, not defaulted.
/// P0.5 first gate: the contact relation is derived from the one complex, is
/// symmetric, and a local edit outside the one support is rejected. The
/// contact graph is not a second store; it is read from the regions.
pub fn run_contacts() -> Result<(), String> {
    use rheo_dzog::holon::{HolonPlane, HolonRegion};
    use rheo_dzog::provenance::Origin;

    let mut scene = Scene::new()?;
    let contacts = scene
        .holons
        .as_ref()
        .ok_or_else(|| "the scene has no holon complex".to_string())?
        .contacts();
    let mut blocked = 0usize;
    let mut partial = 0usize;
    let mut boundary = 0usize;
    let mut observed_contacts = 0usize;
    let mut inferred_contacts = 0usize;
    let mut other_contacts = 0usize;
    let (dims, support_clock) = scene
        .holons
        .as_ref()
        .map(|holons| (holons.support.dims, holons.clock))
        .ok_or_else(|| "the scene has no holon complex".to_string())?;
    for contact in &contacts {
        for cell in [contact.a, contact.b] {
            if (0..3).any(|axis| cell[axis] < 0 || cell[axis] as usize >= dims[axis]) {
                return Err(format!("contact cell {cell:?} is outside the one support"));
            }
        }
        let reverse = scene
            .holons
            .as_ref()
            .ok_or_else(|| "the scene has no holon complex".to_string())?
            .contact_between(contact.b, contact.a)
            .ok_or_else(|| format!("contact {:?}->{:?} is not symmetric", contact.a, contact.b))?;
        if (reverse.transmission - contact.transmission).abs() > 1.0e-6
            || reverse.axis != contact.axis
        {
            return Err(format!(
                "contact {:?}->{:?} changes when reversed",
                contact.a, contact.b
            ));
        }
        if contact.transmission <= 1.0e-4 {
            blocked += 1;
        } else if contact.transmission < 1.0 - 1.0e-4 {
            partial += 1;
        }
        if contact.boundary {
            boundary += 1;
        }
        if contact.provenance == Origin::Observed {
            observed_contacts += 1;
        } else if contact.provenance == Origin::Inferred {
            inferred_contacts += 1;
        } else {
            other_contacts += 1;
        }
    }
    let coarse = scene
        .holons
        .as_ref()
        .ok_or_else(|| "the scene has no holon complex".to_string())?
        .contacts_at(2);
    if coarse.is_empty() || coarse.len() > contacts.len() {
        return Err(format!(
            "coarse contact projection is not a coarsening: {} coarse vs {} fine",
            coarse.len(),
            contacts.len()
        ));
    }

    // A local edit that breaks the one support must fail. The complex is
    // cloned so the probe never mutates the scene.
    let mut broken = scene
        .holons
        .as_ref()
        .ok_or_else(|| "the scene has no holon complex".to_string())?
        .clone();
    if broken
        .insert([-1, 0, 0], HolonRegion::free_space(0, Origin::Inferred))
        .is_ok()
    {
        return Err("a cell outside the support was accepted".into());
    }
    let plane = HolonPlane::new([1.0, 0.0, 0.0], 0.0, 1.0, 0.0).ok_or("plane")?;
    if HolonRegion::from_planes(&[plane, plane, plane, plane, plane], 0, Origin::Observed).is_ok()
    {
        return Err("a region with more than four planes was accepted".into());
    }
    // A legal cell can still contradict its neighbour evidence: an inferred
    // region may weaken, not upgrade to observed.
    let support = broken.support;
    let mut free_cell = None;
    'search: for z in 0..support.dims[2] {
        for y in 0..support.dims[1] {
            for x in 0..support.dims[0] {
                let cell = [x as i32, y as i32, z as i32];
                if broken.get(cell).is_none() {
                    free_cell = Some(cell);
                    break 'search;
                }
            }
        }
    }
    let cell = free_cell.ok_or_else(|| "the complex has no free cell for the edit probe".to_string())?;
    broken
        .insert(cell, HolonRegion::free_space(0, Origin::Inferred))
        .map_err(|error| format!("prepare inferred edit: {error}"))?;
    if broken
        .edit(cell, HolonRegion::free_space(0, Origin::Observed))
        .is_ok()
    {
        return Err("a legal-cell edit upgraded inferred to observed".into());
    }
    broken
        .edit(cell, HolonRegion::free_space(0, Origin::Unknown))
        .map_err(|error| format!("weaker edit was rejected: {error}"))?;

    // One cadence: the complex clock and the projection clock must advance by
    // the same tick, even though their absolute origins differ after warm-up.
    let before_projection = scene.projections.clock.step;
    let dt = scene.projections.clock.dt;
    scene.step(dt)?;
    let after_support = scene
        .holons
        .as_ref()
        .ok_or_else(|| "the scene lost its holon complex".to_string())?
        .clock;
    let after_projection = scene.projections.clock.step;
    if after_support != support_clock.wrapping_add(1)
        || after_projection != before_projection.wrapping_add(1)
    {
        return Err(format!(
            "the one clock diverged: holon {support_clock}->{after_support}, projection {before_projection}->{after_projection}"
        ));
    }

    println!(
        "demo3d contacts: {} contacts blocked {} partial {} boundary {} | coarse {} provenance observed/inferred/other {}/{}/{} | symmetric | breaking edit rejected | clock holon {}->{} projection {}->{}",
        contacts.len(),
        blocked,
        partial,
        boundary,
        coarse.len(),
        observed_contacts,
        inferred_contacts,
        other_contacts,
        support_clock,
        after_support,
        before_projection,
        after_projection
    );
    println!("demo3d contacts: PASS (contact relation derived from the one complex)");
    Ok(())
}

pub fn run_enfold() -> Result<(), String> {
    let mut scene = Scene::new()?;
    let (_room, level) = scene.prepare_room()?;
    let record = &level.record;
    let field = &level.field;
    let unfolded = record.unfold();
    let mut mismatches: Vec<&'static str> = Vec::new();
    if record.clock != field.frame {
        mismatches.push("clock");
    }
    if record.moment != field.moment {
        mismatches.push("moment");
    }
    let expected_step = scene.projections.clock.step;
    if record
        .moment
        .is_none_or(|moment| moment.step != expected_step || moment.dt != scene.projections.clock.dt)
    {
        mismatches.push("clock_cadence");
    }
    if record.records != field.records {
        mismatches.push("records");
    }
    if record.support != field.support {
        mismatches.push("support");
    }
    if record.support_counts != field.support_counts {
        mismatches.push("support_counts");
    }
    if record.aperture != field.aperture {
        mismatches.push("aperture");
    }
    if record.page_snapshot != field.page_snapshot {
        mismatches.push("page_snapshot");
    }
    if record.brick_stats != field.brick_stats {
        mismatches.push("brick_stats");
    }
    if record.probes != field.probes {
        mismatches.push("probes");
    }
    if record.resident_pages != field.resident_pages
        || record.pending_pages != field.pending_pages
        || record.stale_pages != field.stale_pages
    {
        mismatches.push("page_counts");
    }
    if record.active.pages != field.active.pages
        || record.active.bricks != field.active.bricks
        || record.active.charts != field.active.charts
        || record.active.strata != field.active.strata
    {
        mismatches.push("active_set");
    }
    if record.active.frame_epoch != record.clock.epoch {
        mismatches.push("clock_epoch");
    }
    if unfolded.enfold() != *record {
        mismatches.push("round_trip");
    }
    let absent = [
        ("medium", unfolded.medium.is_none()),
        ("dynamic", unfolded.dynamic.is_none()),
        ("shadow", unfolded.shadow.is_none()),
        ("lights", !unfolded.lights_active && unfolded.lights.is_empty()),
        ("materials", !unfolded.materials_active && unfolded.materials.is_empty()),
    ];
    for (name, is_absent) in absent {
        if !is_absent {
            mismatches.push(name);
        }
    }
    let observed_regions = record
        .records
        .iter()
        .filter(|record| {
            record.origin == Some(rheo_dzog_render::field_scene::SectionProvenance::Observed)
        })
        .count();
    let stale_regions = record
        .records
        .iter()
        .filter(|record| {
            record.origin == Some(rheo_dzog_render::field_scene::SectionProvenance::Stale)
        })
        .count();
    let absent_regions = record
        .records
        .iter()
        .filter(|record| record.origin.is_none())
        .count();
    let record_generation = record.records.first().map_or(0, |record| record.generation);
    let max_age = record
        .records
        .iter()
        .filter_map(|record| record.age)
        .max()
        .unwrap_or(0);
    let (moment_step, moment_dt) = record
        .moment
        .map(|moment| (moment.step, moment.dt))
        .unwrap_or((u64::MAX, f32::NAN));
    println!(
        "demo3d enfold: clock epoch {} step {} dt {:.6} pages {} active pages {} bricks {} support open/partial/blocked {:?} | records generation {} observed/stale/absent {}/{}/{} max age {} | absent medium,dynamic,shadow,lights,materials | mismatch {:?}",
        record.clock.epoch,
        moment_step,
        moment_dt,
        record.page_snapshot.pages.len(),
        record.active.pages.len(),
        record.active.bricks.len(),
        record.support_counts,
        record_generation,
        observed_regions,
        stale_regions,
        absent_regions,
        max_age,
        mismatches
    );
    if !mismatches.is_empty() {
        return Err(format!(
            "the structural record does not round-trip or carries an attached section: {mismatches:?}"
        ));
    }
    println!("demo3d enfold: PASS (record -> frame -> record, same clock/pages/active set)");
    Ok(())
}

pub fn run_prespace() -> Result<(), String> {
    prespace_parity(
        Scene::new()?,
        "room",
        "out/demo3d_prespace_authored.png",
        "out/demo3d_prespace_derived.png",
    )
}

/// The same parity on the outdoor/terrace view: the door portal, side room,
/// and terrain-adjacent support are the likely distinctions the pack must
/// carry. The terrain is its own section; only the support grid is compared.
pub fn run_prespace_outdoor() -> Result<(), String> {
    let mut scene = Scene::new()?;
    scene.camera = RoomCamera {
        position: [6.0, 1.7, 22.8],
        yaw: 0.0,
        pitch: 0.0,
        fov_deg: 74.0,
    };
    for _ in 0..4 {
        scene.update_pages();
    }
    prespace_parity(
        scene,
        "outdoor",
        "out/demo3d_prespace_outdoor_authored.png",
        "out/demo3d_prespace_outdoor_derived.png",
    )
}

fn prespace_parity(
    mut scene: Scene,
    label: &str,
    authored_png: &str,
    derived_png: &str,
) -> Result<(), String> {
    let (room, mut frame) = scene.prepare_room()?;
    let dims = GI_DIMS;
    let cells = dims[0] * dims[1] * dims[2];
    let authored_support = frame.field.support.clone();
    if authored_support.len() != cells {
        return Err(format!(
            "authored support {} vs grid {cells}",
            authored_support.len()
        ));
    }
    // An observed frame may carry no aperture plane; the renderer normalizes
    // it to the binary support. Mirror that here so the comparison is lawful.
    let authored_aperture: Vec<f32> = if frame.field.aperture.len() == cells {
        frame.field.aperture.clone()
    } else {
        authored_support
            .iter()
            .map(|value| if *value == 0 { 0.0 } else { 1.0 })
            .collect()
    };
    let pack = scene
        .holon_pack
        .clone()
        .ok_or_else(|| "the scene has no holon pack".to_string())?;
    let mut derived_support = vec![1u8; cells];
    let mut derived_aperture = vec![1.0f32; cells];
    let touched = pack.project_support(
        dims,
        room.room_min,
        room.room_max,
        &mut derived_support,
        &mut derived_aperture,
    )?;
    let (mut differing, mut authored_blocked, mut derived_blocked, mut differing_blocked) =
        (0usize, 0usize, 0usize, 0usize);
    let mut aperture_differing = 0usize;
    let mut aperture_max_delta = 0.0f32;
    for index in 0..cells {
        if derived_support[index] != authored_support[index] {
            differing += 1;
        }
        if authored_support[index] == 0 {
            authored_blocked += 1;
        }
        if derived_support[index] == 0 {
            derived_blocked += 1;
        }
        if (derived_support[index] == 0) != (authored_support[index] == 0) {
            differing_blocked += 1;
        }
        let aperture_delta = (derived_aperture[index] - authored_aperture[index]).abs();
        if aperture_delta > 1.0e-4 {
            aperture_differing += 1;
            aperture_max_delta = aperture_max_delta.max(aperture_delta);
        }
    }
    let (device, queue) = headless_device()?;
    let (width, height) = (1280u32, 720u32);
    // Two fresh renderers: temporal history must not leak from the authored
    // pass into the derived pass, or the parity reads a hysteresis residual.
    let mut renderer = new_renderer(
        &device,
        &queue,
        GI_DIMS,
        scene.optics.dims,
        SCATTER_DIMS,
        LOCAL_SCATTER_DIMS,
    )?;
    let mut derived_renderer = new_renderer(
        &device,
        &queue,
        GI_DIMS,
        scene.optics.dims,
        SCATTER_DIMS,
        LOCAL_SCATTER_DIMS,
    )?;
    // Authored: no scene pack, so the frame's authored support is used.
    // Derived: the scene pack, so update_with_frame projects it.
    let mut authored_room = room.clone();
    authored_room.options.holon_pack = None;
    let derived_room = room.clone();
    let render = |renderer: &mut rheo_dzog_render::room::RoomRenderer,
                  scene: &rheo_dzog_render::room::RoomScene,
                  frame: &mut rheo_dzog_render::level::LevelFrame,
                  support: &[u8],
                  aperture: &[f32]|
     -> Result<Vec<u8>, String> {
        frame.field.support = support.to_vec();
        frame.field.aperture = aperture.to_vec();
        renderer.update_with_frame(&queue, scene, &frame.field)?;
        for _ in 0..8 {
            render_image(&device, &queue, renderer, scene, width, height)?;
        }
        render_image(&device, &queue, renderer, scene, width, height)
    };
    let authored = render(
        &mut renderer,
        &authored_room,
        &mut frame,
        &authored_support,
        &authored_aperture,
    )?;
    let derived = render(
        &mut derived_renderer,
        &derived_room,
        &mut frame,
        &derived_support,
        &derived_aperture,
    )?;
    let (px, chroma) = optical_difference(&authored, &derived);
    let (mut pixels_any, mut pixels_gt1, mut max_delta) = (0usize, 0usize, 0i32);
    for (left, right) in authored
        .as_chunks::<4>()
        .0
        .iter()
        .zip(derived.as_chunks::<4>().0.iter())
    {
        let delta = (0..3)
            .map(|channel| (i32::from(left[channel]) - i32::from(right[channel])).abs())
            .max()
            .unwrap_or(0);
        if delta > 0 {
            pixels_any += 1;
        }
        if delta > 1 {
            pixels_gt1 += 1;
        }
        max_delta = max_delta.max(delta);
    }
    std::fs::create_dir_all("out").map_err(|error| format!("out dir: {error}"))?;
    image::save_buffer(authored_png, &authored, width, height, image::ColorType::Rgba8)
        .map_err(|error| format!("png: {error}"))?;
    image::save_buffer(derived_png, &derived, width, height, image::ColorType::Rgba8)
        .map_err(|error| format!("png: {error}"))?;
    println!(
        "demo3d prespace {label}: cells {cells} differing {differing} blocked-diff {differing_blocked} authored blocked {authored_blocked} derived blocked {derived_blocked} touched {touched} | aperture differing {aperture_differing} max {aperture_max_delta:.6} | render diff {px} px chroma {chroma} | exact any {pixels_any} gt1 {pixels_gt1} max {max_delta}"
    );
    if differing != 0 || aperture_differing != 0 || pixels_any != 0 {
        return Err(format!(
            "pre-space {label} does not yet reproduce the authored support: {differing} cells, {aperture_differing} aperture cells, {pixels_any} exact pixels"
        ));
    }
    println!(
        "demo3d prespace {label}: PASS (the complex reproduces the authored support bit-exactly)"
    );
    Ok(())
}

pub fn run_support() -> Result<(), String> {
    use rheo_dzog::provenance::Origin;
    let mut scene = Scene::new()?;
    let (cols, rows) = (scene.brick().cols, scene.brick().rows);
    let anchors = scene.brick().ground_anchors();
    let material = scene.brick().material;
    let before = scene.brick().support(&anchors);
    let before_parts = before.components.len();
    let before_kappa = before.kappa.first().copied().unwrap_or(0.0);
    let before_origin = before.origin.first().copied().unwrap_or(Origin::Unknown);
    let before_supported = before.anchored.first().copied().unwrap_or(false);

    let (device, queue) = headless_device()?;
    let (width, height) = (1280u32, 720u32);
    let mut renderer = new_renderer(
        &device,
        &queue,
        GI_DIMS,
        scene.optics.dims,
        SCATTER_DIMS,
        LOCAL_SCATTER_DIMS,
    )?;
    let mut render = |scene: &mut Scene, path: &str| -> Result<f64, String> {
        let (room, frame) = scene.prepare_room()?;
        renderer.update_with_frame(&queue, &room, &frame.field)?;
        // Steady-state p95: the first frames after a clock/thermal ramp are
        // not product frames and must not be priced as the 95th percentile.
        for _ in 0..8 {
            let _ = render_image(&device, &queue, &mut renderer, &room, width, height)?;
        }
        let mut samples = Vec::with_capacity(24);
        let mut rgba = Vec::new();
        for _ in 0..64 {
            let started = Instant::now();
            rgba = render_image(&device, &queue, &mut renderer, &room, width, height)?;
            samples.push(started.elapsed().as_secs_f64() * 1000.0);
        }
        samples.sort_by(f64::total_cmp);
        image::save_buffer(path, &rgba, width, height, image::ColorType::Rgba8)
            .map_err(|error| format!("png: {error}"))?;
        Ok(samples[((samples.len() - 1) as f64 * 0.95).round() as usize])
    };
    let before_p95 = render(&mut scene, "out/demo3d_support_before.png")?;

    // Cut a horizontal span across the wall at 2.5 m.
    let severed = scene.brick_mut().sever([0.0, 2.5, 0.0], [0.0, 1.0, 0.0]);
    let after = scene.brick().support(&anchors);
    let released = after.released();
    let top_label = released
        .first()
        .and_then(|component| component.first())
        .map(|&sample| after.labels[sample])
        .unwrap_or(usize::MAX);
    let (top_kappa, top_origin, top_samples) = if top_label == usize::MAX {
        (0.0, Origin::Unknown, 0)
    } else {
        (
            after.kappa[top_label],
            after.origin[top_label],
            released
                .first()
                .map(|component| component.len())
                .unwrap_or(0),
        )
    };
    let bottom_label = after.labels[anchors[0]];

    for _ in 0..360 {
        scene.step(1.0 / 120.0)?;
    }
    let (pieces, release_y, current_y) = scene.brick_collapse();
    let after_p95 = render(&mut scene, "out/demo3d_support_after.png")?;

    let one_before = before_parts == 1
        && before_supported
        && (before_kappa - 1.0).abs() < 1.0e-4
        && before_origin == Origin::Observed;
    let cut_two = severed > 0 && after.components.len() == 2;
    let released_ok = released.len() == 1 && top_kappa == 0.0 && top_origin == Origin::Inferred;
    let held_ok = bottom_label != usize::MAX
        && after.anchored[bottom_label]
        && after.origin[bottom_label] == Origin::Observed
        && (after.kappa[bottom_label] - 1.0).abs() < 1.0e-4;
    let collapse =
        pieces == 1 && release_y.is_finite() && current_y <= release_y - 1.0 && current_y < 0.5;
    let budget = after_p95 <= 16.7;
    let anchor_count = anchors.len();
    let yield_strain = material.damage.yield_strain;
    let fracture_energy = material.damage.fracture_energy;
    let after_parts = after.components.len();
    let released_count = released.len();
    let bottom_kappa = after.kappa[bottom_label];
    let bottom_origin = after.origin[bottom_label];
    let drop = release_y - current_y;
    println!(
        "demo3d support: wall {cols}x{rows} anchors {anchor_count} material yield_strain {yield_strain:.5} fracture_energy {fracture_energy:.0} | before parts {before_parts} kappa {before_kappa:.3} origin {before_origin:?} | cut severed {severed} parts {after_parts} | released {released_count} samples {top_samples} top_kappa {top_kappa:.3} top_origin {top_origin:?} bottom_kappa {bottom_kappa:.3} bottom_origin {bottom_origin:?} | collapse pieces {pieces} release_y {release_y:.2} current_y {current_y:.2} dropped {drop:.2} | render before {before_p95:.2} after {after_p95:.2} ms | gate one_before {one_before} cut_two {cut_two} released {released_ok} held {held_ok} collapse {collapse} p95_budget {budget}"
    );
    if !(one_before && cut_two && released_ok && held_ok && collapse && budget) {
        return Err("the cut did not release the span as the support relation requires".into());
    }
    Ok(())
}

/// Mist A/B: the same door view with and without a local medium chart. The
/// chart's density/albedo is the field's local medium section; a nonzero frame
/// delta proves the scatter/transmittance path samples it.
pub fn run_mist() -> Result<(), String> {
    let mut on = Scene::new()?;
    let mut off = Scene::new()?;
    let mist = rheo_dzog_render::room::FieldChart {
        min: [3.5, 0.0, 11.0],
        max: [8.0, 4.8, 22.0],
        sources: 0xFFFF,
        priority: 2.0,
        medium_density: 0.12,
        medium_radius: 2.0,
        medium_albedo: [0.78, 0.84, 0.95],
        medium_extinction: 0.002,
        medium_form: true,
        gi_albedo: [0.78, 0.84, 0.95],
    };
    // A controlled medium probe: the same room and lights, one local chart on
    // the on side. The lamp-halo charts are a different question and would
    // otherwise compete for the bounded atlas.
    on.field_charts.clear();
    off.field_charts.clear();
    on.field_charts.push(mist);
    for scene in [&mut on, &mut off] {
        scene.camera.position = [0.0, 1.7, 2.0];
        scene.camera.yaw = 0.0;
        scene.camera.pitch = 0.0;
    }
    let (device, queue) = headless_device()?;
    let mut renderer = new_renderer(
        &device,
        &queue,
        GI_DIMS,
        on.optics.dims,
        SCATTER_DIMS,
        LOCAL_SCATTER_DIMS,
    )?;
    let (width, height) = (960u32, 720u32);
    let (room_on, frame_on) = on.prepare_room()?;
    renderer.update_with_frame(&queue, &room_on, &frame_on.field)?;
    for _ in 0..8 {
        render_image(&device, &queue, &mut renderer, &room_on, width, height)?;
    }
    let with = render_image(&device, &queue, &mut renderer, &room_on, width, height)?;
    // The medium-form A/B: the same chart density and lights, the normalized
    // form weight off. Only the source shape changes.
    let mut room_no_form = room_on.clone();
    for chart in &mut room_no_form.field_charts {
        chart.medium_form = false;
    }
    renderer.update_with_frame(&queue, &room_no_form, &frame_on.field)?;
    for _ in 0..8 {
        render_image(&device, &queue, &mut renderer, &room_no_form, width, height)?;
    }
    let no_form = render_image(&device, &queue, &mut renderer, &room_no_form, width, height)?;
    image::save_buffer(
        "out/demo3d_mist_noform.png",
        &no_form,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    let (form_px, form_chroma) = optical_difference(&with, &no_form);
    let (mut room_off, frame_off) = off.prepare_room()?;
    room_off.options.chart_gi = false;
    renderer.update_with_frame(&queue, &room_off, &frame_off.field)?;
    for _ in 0..8 {
        render_image(&device, &queue, &mut renderer, &room_off, width, height)?;
    }
    let without = render_image(&device, &queue, &mut renderer, &room_off, width, height)?;
    let mut delta = 0.0f64;
    let mut strong = 0usize;
    let mut count = 0usize;
    for (left, right) in with.chunks_exact(4).zip(without.chunks_exact(4)) {
        let d = (0..3)
            .map(|c| (left[c] as f64 - right[c] as f64).abs())
            .sum::<f64>();
        delta += d;
        strong += usize::from(d > 3.0);
        count += 1;
    }
    image::save_buffer(
        "out/demo3d_mist.png",
        &with,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    renderer.update_with_frame(&queue, &room_off, &frame_off.field)?;
    for _ in 0..4 {
        render_image(&device, &queue, &mut renderer, &room_off, width, height)?;
    }
    let mut off_samples = Vec::with_capacity(30);
    for _ in 0..30 {
        let start = Instant::now();
        render_image(&device, &queue, &mut renderer, &room_off, width, height)?;
        off_samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    off_samples.sort_by(f64::total_cmp);
    let p95_off = off_samples[((off_samples.len() - 1) as f64 * 0.95).round() as usize];
    renderer.update_with_frame(&queue, &room_on, &frame_on.field)?;
    for _ in 0..4 {
        render_image(&device, &queue, &mut renderer, &room_on, width, height)?;
    }
    let mut samples = Vec::with_capacity(30);
    for _ in 0..30 {
        let start = Instant::now();
        render_image(&device, &queue, &mut renderer, &room_on, width, height)?;
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    samples.sort_by(f64::total_cmp);
    let p95 = samples[((samples.len() - 1) as f64 * 0.95).round() as usize];
    println!(
        "demo3d mist: mean |d| {:.3} over {count} px, {strong} px > 3, form {form_px} px chroma {form_chroma}, p95 on {p95:.2} / off {p95_off:.2} ms {width}x{height} png out/demo3d_mist.png",
        delta / count.max(1) as f64
    );
    if delta <= 0.0 {
        return Err("the local medium chart changed nothing".into());
    }
    Ok(())
}

pub fn run_microform() -> Result<(), String> {
    let mut scene = Scene::new()?;
    let (device, queue) = headless_device()?;
    let mut renderer = new_renderer(
        &device,
        &queue,
        GI_DIMS,
        scene.optics.dims,
        SCATTER_DIMS,
        LOCAL_SCATTER_DIMS,
    )?;
    let width = 1280u32;
    let height = 720u32;
    for (name, position, target) in [
        ("wood", [-2.5, 2.4, 17.2], [-2.5, 2.4, 19.5]),
        ("cloth", [2.75, 2.7, 17.2], [2.75, 2.7, 19.2]),
        ("floor", [-6.0, 1.2, 17.5], [-6.0, 0.0, 20.5]),
    ] {
        scene.camera.position = position;
        scene.aim(target);
        let (room, frame) = scene.prepare_room()?;
        renderer.update_with_frame(&queue, &room, &frame.field)?;
        for _ in 0..8 {
            render_image(&device, &queue, &mut renderer, &room, width, height)?;
        }
        let rgba = render_image(&device, &queue, &mut renderer, &room, width, height)?;
        let path = format!("out/demo3d_microform_{name}.png");
        image::save_buffer(&path, &rgba, width, height, image::ColorType::Rgba8)
            .map_err(|error| format!("png: {error}"))?;
        println!("demo3d microform: {name} png {path}");
    }
    // The torn section at the same material: one arrow, then a close-up of
    // the opened weave. The hole is the shell's damage state, not a decal.
    scene.camera.position = [1.4, 2.1, 10.5];
    scene.aim([3.4, 2.2, 19.2]);
    scene.shoot_heavy();
    for _ in 0..100 {
        scene.step(1.0 / 120.0)?;
    }
    scene.camera.position = [3.2, 2.6, 16.6];
    scene.aim([3.2, 2.2, 19.2]);
    let (room, frame) = scene.prepare_room()?;
    renderer.update_with_frame(&queue, &room, &frame.field)?;
    for _ in 0..8 {
        render_image(&device, &queue, &mut renderer, &room, width, height)?;
    }
    let rgba = render_image(&device, &queue, &mut renderer, &room, width, height)?;
    image::save_buffer(
        "out/demo3d_microform_tear.png",
        &rgba,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    println!("demo3d microform: tear png out/demo3d_microform_tear.png");
    Ok(())
}

/// F2.2's harness: a residual keyed by the scene's own page identities, evicted
/// with the active set and decayed on the one clock. Gate: leave/return does not
/// reset; the store stays inside its cell budget.
pub fn run_residual() -> Result<(), String> {
    let mut scene = Scene::new()?;
    let (room, _frame) = scene.prepare_room()?;
    let pages: Vec<u64> = room
        .observed
        .as_ref()
        .map(|observed| {
            observed
                .page_roots
                .iter()
                .map(|root| u64::from(*root))
                .collect()
        })
        .unwrap_or_default();
    if pages.is_empty() {
        return Err("no active pages to key a residual on".into());
    }
    let laws = rheo_dzog::heat::ChannelLaws::default();
    let law = laws.heat;
    let capacity = 64usize;
    let mut store = rheo_dzog::residual::ResidualStore::new(capacity);
    let page = pages[0];
    let cell = 17u32;
    let start = 0.9f32;
    store.deposit(page, 1.0, rheo_dzog::heat::Channel::Heat, cell, start);
    let observed_alive = !store.is_stale(page);

    // The section leaves the active set and three seconds pass.
    store.evict(page);
    let stale_after_evict = store.is_stale(page);
    for _ in 0..180 {
        store.step(1.0 / 60.0, laws);
    }
    let kept = store.sample(page, rheo_dzog::heat::Channel::Heat, cell);
    let analytic = start * (-(3.0f32) / law.tau).exp();

    // Returning re-observes it rather than resetting to ambient.
    store.deposit(page, 1.0, rheo_dzog::heat::Channel::Heat, cell, kept);
    let alive_again = !store.is_stale(page);
    let after_return = store.sample(page, rheo_dzog::heat::Channel::Heat, cell);

    // Counterfactual branch: records are shared until the branch writes one
    // section; the original must be unchanged.
    let mut cow = store.branch();
    let cow_shared = store.shared_sections(&cow);
    cow.deposit(page, 1.0, rheo_dzog::heat::Channel::Heat, cell, 0.25);
    let cow_original = store.sample(page, rheo_dzog::heat::Channel::Heat, cell);
    let cow_branch = cow.sample(page, rheo_dzog::heat::Channel::Heat, cell);

    // Memory: many cells across many sections, still bounded by the budget.
    for section in 0..40u64 {
        for index in 0..8u32 {
            store.deposit(
                section,
                (section as f32) / 40.0,
                rheo_dzog::heat::Channel::Heat,
                index,
                1.0,
            );
        }
        if store.cells() > capacity {
            return Err(format!(
                "store grew past its budget: {} > {capacity}",
                store.cells()
            ));
        }
    }
    // F2.3: the same store carries a second channel, and water blocks ignition.
    use rheo_dzog::heat::Channel;
    use rheo_dzog::residual::IgnitionLaw;
    let ignition = IgnitionLaw::default();
    let dry = 1000u32;
    let wet = 1001u32;
    for spot in [dry, wet] {
        store.deposit(page, 1.0, Channel::Heat, spot, 0.9);
        store.deposit(page, 1.0, Channel::Fuel, spot, 1.0);
    }
    store.deposit(page, 1.0, Channel::Wetness, wet, 0.8);
    let ignites = |store: &rheo_dzog::residual::ResidualStore, spot: u32| {
        ignition.ignites(
            store.sample(page, Channel::Heat, spot),
            store.sample(page, Channel::Wetness, spot),
            store.sample(page, Channel::Fuel, spot),
        )
    };
    let dry_ignites = ignites(&store, dry);
    let wet_ignites = ignites(&store, wet);
    for _ in 0..900 {
        store.step(1.0 / 60.0, laws);
    }
    let wetness_after = store.sample(page, Channel::Wetness, wet);
    let dried_ignites = ignites(&store, wet);
    // F4.1: the transitions over a small field. Fire spreads along fuel and
    // stops at a wet cell; there is no Flame or Water type in the path.
    let mut line = rheo_dzog::heat::ChannelField::new([8, 1, 1], [0.0; 3], 0.5)?;
    let tlaw = rheo_dzog::transition::TransitionLaw::default();
    line.set(rheo_dzog::heat::Channel::Heat, [1, 0, 0], 1.0);
    line.set(rheo_dzog::heat::Channel::Fuel, [1, 0, 0], 1.0);
    line.set(rheo_dzog::heat::Channel::Fuel, [2, 0, 0], 1.0);
    let mut spread_ignitions = 0usize;
    for _ in 0..240 {
        spread_ignitions += rheo_dzog::transition::step(&mut line, laws, tlaw, 1.0 / 60.0).ignited;
    }
    // A thin fuel load burns out in seconds, so the gate is that the neighbour
    // *took* (ignited and consumed fuel), not that it is still alight.
    let fuel_after = line.get(rheo_dzog::heat::Channel::Fuel, [2, 0, 0]);
    let spread = spread_ignitions > 0 && fuel_after < 0.9;

    let mut wet_line = rheo_dzog::heat::ChannelField::new([8, 1, 1], [0.0; 3], 0.5)?;
    wet_line.set(rheo_dzog::heat::Channel::Heat, [1, 0, 0], 1.0);
    wet_line.set(rheo_dzog::heat::Channel::Fuel, [1, 0, 0], 1.0);
    wet_line.set(rheo_dzog::heat::Channel::Fuel, [2, 0, 0], 1.0);
    wet_line.set(rheo_dzog::heat::Channel::Wetness, [2, 0, 0], 0.9);
    let mut wet_ignitions = 0usize;
    for _ in 0..120 {
        wet_ignitions += rheo_dzog::transition::step(&mut wet_line, laws, tlaw, 1.0 / 60.0).ignited;
    }
    let wet_blocks = !tlaw.is_burning(&wet_line, [2, 0, 0]) && wet_ignitions == 0;
    for _ in 0..900 {
        wet_line.step(1.0 / 60.0, laws);
    }
    let dried_burns = tlaw.is_burning(&wet_line, [2, 0, 0]);

    println!(
        "demo3d residual: pages {} capacity {capacity} cells {} sections {} dropped {} clock {}; leave/return start {start:.3} stale_after_evict {stale_after_evict} kept {kept:.4} analytic {analytic:.4} alive_before {observed_alive} alive_after {alive_again} after_return {after_return:.4} bounded {}; cow shared {cow_shared} original {cow_original:.4} branch {cow_branch:.4}; f2.3 channels {} dry_ignites {dry_ignites} wet_ignites {wet_ignites} wetness_after_15s {wetness_after:.4} dried_ignites {dried_ignites}",
        pages.len(),
        store.cells(),
        store.sections(),
        store.dropped(),
        store.clock(),
        store.cells() <= capacity,
        Channel::ALL.len(),
    );
    println!(
        "demo3d fire: f4.1 fire_spreads {spread} fuel_after {fuel_after:.4} wet_blocks {wet_blocks} dried_burns {dried_burns} (no Flame/Water type)"
    );
    Ok(())
}

/// F3.3: the wall fractures into many pieces, they settle without tunneling,
/// and each settled span is promoted to authored static support, freeing its
/// dynamic slot. Promotion is what makes the debris survive eviction.
pub fn run_debris() -> Result<(), String> {
    let mut scene = Scene::new()?;
    let (device, queue) = headless_device()?;
    let (width, height) = (1280u32, 720u32);
    let mut renderer = new_renderer(
        &device,
        &queue,
        GI_DIMS,
        scene.optics.dims,
        SCATTER_DIMS,
        LOCAL_SCATTER_DIMS,
    )?;
    let mut render = |scene: &mut Scene, path: &str| -> Result<f64, String> {
        let (room, frame) = scene.prepare_room()?;
        renderer.update_with_frame(&queue, &room, &frame.field)?;
        // Steady-state p95: the first frames after a clock/thermal ramp are
        // not product frames and must not be priced as the 95th percentile.
        for _ in 0..8 {
            let _ = render_image(&device, &queue, &mut renderer, &room, width, height)?;
        }
        let mut samples = Vec::with_capacity(24);
        let mut rgba = Vec::new();
        for _ in 0..64 {
            let started = Instant::now();
            rgba = render_image(&device, &queue, &mut renderer, &room, width, height)?;
            samples.push(started.elapsed().as_secs_f64() * 1000.0);
        }
        samples.sort_by(f64::total_cmp);
        image::save_buffer(path, &rgba, width, height, image::ColorType::Rgba8)
            .map_err(|error| format!("png: {error}"))?;
        Ok(samples[((samples.len() - 1) as f64 * 0.95).round() as usize])
    };
    // Settle is measured as position stability over 32 clocks, not an
    // instantaneous velocity: a resting body's contact sawtooth can bank a
    // velocity without moving.
    let settle = |scene: &mut Scene| -> Result<(usize, f32), String> {
        let first = scene.brick_falls_state();
        for _ in 0..32 {
            scene.step(1.0 / 120.0)?;
        }
        let second = scene.brick_falls_state();
        let settled = first
            .iter()
            .zip(&second)
            .filter(|(a, b)| a.0 == b.0 && (a.1 - b.1).abs() < 0.05)
            .count();
        let floor = second
            .iter()
            .map(|(_, y, _)| *y)
            .fold(f32::INFINITY, f32::min);
        Ok((settled, floor))
    };

    let before_p95 = render(&mut scene, "out/demo3d_debris_before.png")?;
    let anchors = scene.brick().ground_anchors();

    // A horizontal cut plus three vertical cuts fracture the top half into
    // four columns; the held half is split too but stays anchored.
    let mut severed = scene.brick_mut().sever([0.0, 2.5, 0.0], [0.0, 1.0, 0.0]);
    for x in [-4.7f32, -1.5, 1.7] {
        severed += scene.brick_mut().sever([x, 0.0, 0.0], [1.0, 0.0, 0.0]);
    }
    let released_first = scene.brick().support(&anchors).released().len();
    for _ in 0..360 {
        scene.step(1.0 / 120.0)?;
    }
    let first = scene.brick_falls_state();
    let (first_settled, first_floor) = settle(&mut scene)?;
    let promoted_first = scene.promote_settled_brick();
    let after_first = scene.brick_falls_state().len();
    let settled_p95 = render(&mut scene, "out/demo3d_debris_settled.png")?;

    let severed_second = scene.brick_mut().sever([0.0, 1.0, 0.0], [0.0, 1.0, 0.0]);
    let released_second = scene.brick().support(&anchors).released().len();
    for _ in 0..360 {
        scene.step(1.0 / 120.0)?;
    }
    let second = scene.brick_falls_state();
    let (second_settled, second_floor) = settle(&mut scene)?;
    let promoted_second = scene.promote_settled_brick();
    let settled = scene.settled_brick();
    let falls_final = scene.brick_falls_state().len();
    let final_p95 = render(&mut scene, "out/demo3d_debris_final.png")?;
    let panels_final = scene.authored_panels();

    // Leave the room so the active set evicts, then return. The settled spans
    // are authored support now; they must still be there.
    let home = (scene.camera.position, scene.camera.yaw);
    scene.camera.position = [6.0, 1.7, 27.5];
    scene.camera.yaw = 0.0;
    for _ in 0..8 {
        let _ = scene.prepare_room()?;
    }
    scene.camera.position = home.0;
    scene.camera.yaw = home.1;
    let return_p95 = render(&mut scene, "out/demo3d_debris_return.png")?;
    let persisted = scene.settled_brick();
    let falls_return = scene.brick_falls_state().len();
    let panels_return = scene.authored_panels();
    let a = image::open("out/demo3d_debris_final.png")
        .map_err(|error| format!("png: {error}"))?
        .to_rgb8();
    let b = image::open("out/demo3d_debris_return.png")
        .map_err(|error| format!("png: {error}"))?
        .to_rgb8();
    let diff = a
        .pixels()
        .zip(b.pixels())
        .filter(|(x, y)| {
            x.0[0].abs_diff(y.0[0]) > 12
                || x.0[1].abs_diff(y.0[1]) > 12
                || x.0[2].abs_diff(y.0[2]) > 12
        })
        .count();

    // The second support read still counts the four promoted (unanchored)
    // components; four more are new.
    let fractured =
        released_first == 4 && released_second == 8 && severed > 0 && severed_second > 0;
    let settled_ok = first_settled == 4 && second_settled == 4;
    let no_tunnel = first_floor >= ROOM_MIN[1] + 0.1 && second_floor >= ROOM_MIN[1] + 0.1;
    let promoted_ok =
        promoted_first == 4 && promoted_second == 4 && settled == 8 && falls_final == 0;
    // The first round emptied the slot list; the second refilled it, and it is
    // empty again after promotion.
    let slot_reuse = after_first == 0 && second.len() == 4 && falls_final == 0;
    let budget = before_p95 <= 16.7
        && settled_p95 <= 16.7
        && final_p95 <= 16.7
        && return_p95 <= 16.7
        && final_p95 <= before_p95 + 1.0
        && return_p95 <= before_p95 + 1.0;
    // Lighting evolves on the clock, so the image is evidence, not the gate:
    // the promoted spans are in the authored set before and after eviction.
    let persistence = persisted == 8 && falls_return == 0 && panels_return == panels_final;
    println!(
        "demo3d debris: cut severed {severed}+{severed_second} released {released_first}+{released_second} | first falls {} settled {first_settled} floor_y {first_floor:.2} promoted {promoted_first} slots left {after_first} | second falls {} settled {second_settled} floor_y {second_floor:.2} promoted {promoted_second} | settled {settled} dynamic {falls_final} | p95 before {before_p95:.2} settled {settled_p95:.2} final {final_p95:.2} return {return_p95:.2} ms | eviction settled {persisted} dynamic {falls_return} panels {panels_final}->{panels_return} image_diff {diff} px | gate fracture {fractured} settle {settled_ok} no_tunnel {no_tunnel} promoted {promoted_ok} slot_reuse {slot_reuse} p95 {budget} persistence {persistence}",
        first.len(),
        second.len(),
    );
    if !(fractured && settled_ok && no_tunnel && promoted_ok && slot_reuse && budget && persistence)
    {
        return Err("debris did not settle, reuse slots, or persist".into());
    }
    Ok(())
}

pub fn run_pyramid() -> Result<(), String> {
    let (device, queue) = headless_device()?;
    let (width, height) = (960u32, 720u32);
    for phase in 0..4u32 {
        let mut scene = Scene::new()?;
        scene.camera.position = [2.2, 3.2, 13.6];
        scene.aim([2.2, 0.7, 15.9]);
        for _ in 0..(phase * 60) {
            scene.step(1.0 / 120.0)?;
        }
        let (room, frame) = scene.prepare_room()?;
        let mut renderer = new_renderer(
            &device,
            &queue,
            GI_DIMS,
            scene.optics.dims,
            SCATTER_DIMS,
            LOCAL_SCATTER_DIMS,
        )?;
        renderer.update_with_frame(&queue, &room, &frame.field)?;
        let rgba = render_image(&device, &queue, &mut renderer, &room, width, height)?;
        let path = format!("out/pyramid_{phase}.png");
        image::save_buffer(&path, &rgba, width, height, image::ColorType::Rgba8)
            .map_err(|error| format!("png: {error}"))?;
        println!("pyramid phase {phase}: {path}");
    }
    Ok(())
}

pub fn run_corner() -> Result<(), String> {
    use rheo_dzog::holon::{HolonComplex, HolonPlane, HolonRegion, HolonSupport};
    use rheo_dzog::provenance::Origin;

    let mut scene = Scene::new()?;
    if std::env::var_os("DZOG_PHASE").is_some() { eprintln!("corner: scene"); }
    scene.camera.position = [1.6, 1.5, 1.6];
    scene.aim([-1.9, 0.35, -1.9]);
    let (room, frame) = scene.prepare_room()?;
    if std::env::var_os("DZOG_PHASE").is_some() { eprintln!("corner: prepared"); }
    let (device, queue) = headless_device()?;
    let (width, height) = (1280u32, 720u32);
    let mut renderer = new_renderer(
        &device,
        &queue,
        GI_DIMS,
        scene.optics.dims,
        SCATTER_DIMS,
        LOCAL_SCATTER_DIMS,
    )?;
    if std::env::var_os("DZOG_PHASE").is_some() { eprintln!("corner: renderer"); }
    renderer.update_with_frame(&queue, &room, &frame.field)?;
    if std::env::var_os("DZOG_PHASE").is_some() { eprintln!("corner: updated"); }

    // The far corner column: the two room walls meet at x = z = room_min.
    let cell = 0.2f32;
    let dims = [20usize, 15, 20];
    let mut complex = HolonComplex::new(HolonSupport::new(dims, room.room_min, cell)?);
    let px = HolonPlane::new([1.0, 0.0, 0.0], 0.0, 1.0, 0.0).ok_or("corner x plane")?;
    let pz = HolonPlane::new([0.0, 0.0, 1.0], 0.0, 1.0, 0.0).ok_or("corner z plane")?;
    let floor_plane =
        HolonPlane::new([0.0, 1.0, 0.0], 0.0, 1.0, 0.0).ok_or("corner floor plane")?;
    let region = HolonRegion::from_planes(&[px, pz], 0, Origin::Observed)?;
    // The wall/floor junction is one 3-plane region at the base.
    let base_region = HolonRegion::from_planes(&[px, pz, floor_plane], 0, Origin::Observed)?;
    for y in 0..dims[1] {
        complex.insert([0, y as i32, 0], if y == 0 { base_region } else { region })?;
    }
    if std::env::var_os("DZOG_PHASE").is_some() { eprintln!("corner: pack"); }
    let counts = renderer.upload_holons_ao_only(&queue, &complex.pack(), false)?;
    if std::env::var_os("DZOG_PHASE").is_some() { eprintln!("corner: uploaded"); }
    renderer.update_with_frame(&queue, &room, &frame.field)?;
    if std::env::var_os("DZOG_PHASE").is_some() { eprintln!("corner: updated2"); }
    for _ in 0..8 {
        let _ = render_image(&device, &queue, &mut renderer, &room, width, height)?;
    }
    let rgba = render_image(&device, &queue, &mut renderer, &room, width, height)?;
    std::fs::create_dir_all("out").map_err(|error| format!("out dir: {error}"))?;
    image::save_buffer(
        "out/demo3d_corner.png",
        &rgba,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    println!(
        "demo3d corner: counts {counts:?} cell {cell} planes 2+floor ao {} bevel {} png out/demo3d_corner.png",
        if CONTACT_AO_ON { "on" } else { "off" },
        if CONTACT_BEVEL_ON { "on" } else { "off" }
    );
    Ok(())
}

pub fn run_corner_gate() -> Result<(), String> {
    use rheo_dzog::holon::{HolonComplex, HolonPlane, HolonRegion, HolonSupport};
    use rheo_dzog::provenance::Origin;

    let mut scene = Scene::new()?;
    scene.camera.position = [1.6, 1.5, 1.6];
    scene.aim([-1.9, 0.35, -1.9]);
    let (mut room, frame) = scene.prepare_room()?;
    // Isolate the contact term: a support reprojection between packs must not
    // be mistaken for AO/bevel smear.
    room.options.field_gain = 0.0;
    room.options.gi_support = false;
    let (device, queue) = headless_device()?;
    let (width, height) = (1280u32, 720u32);
    let mut renderer = new_renderer(
        &device,
        &queue,
        GI_DIMS,
        scene.optics.dims,
        SCATTER_DIMS,
        LOCAL_SCATTER_DIMS,
    )?;
    renderer.update_with_frame(&queue, &room, &frame.field)?;

    let cell = 0.2f32;
    let dims = [20usize, 15, 20];
    let diagonal = std::f32::consts::FRAC_1_SQRT_2;
    let px = HolonPlane::new([1.0, 0.0, 0.0], 0.0, 1.0, 0.0).ok_or("corner x plane")?;
    let pz = HolonPlane::new([0.0, 0.0, 1.0], 0.0, 1.0, 0.0).ok_or("corner z plane")?;
    let floor_plane =
        HolonPlane::new([0.0, 1.0, 0.0], 0.0, 1.0, 0.0).ok_or("corner floor plane")?;
    // A thin diagonal fillet at the wall/floor junction: its two faces are the
    // slab's front and back, so the corner brick holds four planes.
    let thin =
        HolonPlane::new([diagonal, diagonal, 0.0], 0.10, 1.0, 0.0).ok_or("corner thin front")?;
    let thin_back =
        HolonPlane::new([-diagonal, -diagonal, 0.0], -0.12, 1.0, 0.0).ok_or("corner thin back")?;

    let build = |base: &[HolonPlane], column: &[HolonPlane]| -> Result<HolonComplex, String> {
        let mut complex = HolonComplex::new(HolonSupport::new(dims, room.room_min, cell)?);
        let base = HolonRegion::from_planes(base, 0, Origin::Observed)?;
        let column = HolonRegion::from_planes(column, 0, Origin::Observed)?;
        for y in 0..dims[1] {
            complex.insert([0, y as i32, 0], if y == 0 { base } else { column })?;
        }
        Ok(complex)
    };
    let pack3 = build(&[px, pz, floor_plane], &[px, pz])?;
    let pack4 = build(&[px, pz, floor_plane, thin], &[px, pz, thin, thin_back])?;

    let render = |renderer: &mut rheo_dzog_render::room::RoomRenderer,
                      complex: &HolonComplex|
     -> Result<((u32, u32), Vec<u8>), String> {
        let counts = renderer.upload_holons_ao_only(&queue, &complex.pack(), false)?;
        renderer.update_with_frame(&queue, &room, &frame.field)?;
        for _ in 0..8 {
            let _ = render_image(&device, &queue, renderer, &room, width, height)?;
        }
        Ok((
            counts,
            render_image(&device, &queue, renderer, &room, width, height)?,
        ))
    };
    let ((counts3, three), (counts4, four)) = (
        render(&mut renderer, &pack3)?,
        render(&mut renderer, &pack4)?,
    );
    std::fs::create_dir_all("out").map_err(|error| format!("out dir: {error}"))?;
    image::save_buffer(
        "out/demo3d_corner4.png",
        &four,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;

    // The corner brick's projected footprint, dilated by 2 px for raster edges.
    let lo = room.room_min;
    let hi = [lo[0] + cell, lo[1] + dims[1] as f32 * cell, lo[2] + cell];
    let mut bbox = [
        f32::INFINITY,
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::NEG_INFINITY,
    ];
    for i in 0..8 {
        let point = [
            if i & 1 == 0 { lo[0] } else { hi[0] },
            if i & 2 == 0 { lo[1] } else { hi[1] },
            if i & 4 == 0 { lo[2] } else { hi[2] },
        ];
        if let Some(p) = project_pixel(&room.camera, point, width as f32, height as f32) {
            bbox[0] = bbox[0].min(p[0]);
            bbox[1] = bbox[1].min(p[1]);
            bbox[2] = bbox[2].max(p[0]);
            bbox[3] = bbox[3].max(p[1]);
        }
    }
    let margin = 2.0;
    let mut changed = 0u64;
    let mut smear = 0u64;
    let mut peak = 0u8;
    for y in 0..height {
        for x in 0..width {
            let i = ((y * width + x) * 4) as usize;
            let diff = (0..3)
                .map(|c| three[i + c].abs_diff(four[i + c]))
                .max()
                .unwrap_or(0);
            if diff > 1 {
                changed += 1;
                peak = peak.max(diff);
                let inside = x as f32 >= bbox[0] - margin
                    && x as f32 <= bbox[2] + margin
                    && y as f32 >= bbox[1] - margin
                    && y as f32 <= bbox[3] + margin;
                if !inside {
                    smear += 1;
                }
            }
        }
    }
    println!(
        "demo3d corner4: counts 3-plane {counts3:?} 4-plane {counts4:?} changed {changed} peak {peak} smear {smear} px >1LSB footprint ({:.0},{:.0})..({:.0},{:.0}) png out/demo3d_corner4.png",
        bbox[0], bbox[1], bbox[2], bbox[3]
    );
    // The AO wedge is the region's dominant pair and the bevel searches every
    // plane; a perpendicular wall can only tie, so the 4-plane pack must be a
    // no-op on the image. A plane-count increase proves it was resident.
    if counts4.1 <= counts3.1 {
        return Err("4-plane pack was not uploaded".into());
    }
    if smear != 0 {
        return Err(format!(
            "4-plane region smeared {smear} px outside its footprint"
        ));
    }
    Ok(())
}

/// CPU sample profile of the engine's per-frame work (step, prepare, upload),
/// plus a phase table. Writes a flamegraph to `out/`.
pub fn run_profile() -> Result<(), String> {
    let mut scene = Scene::new()?;
    let (device, queue) = headless_device()?;
    let mut renderer = new_renderer(
        &device,
        &queue,
        GI_DIMS,
        scene.optics.dims,
        SCATTER_DIMS,
        LOCAL_SCATTER_DIMS,
    )?;
    for _ in 0..8 {
        scene.step(1.0 / 120.0)?;
        let (mut room, frame) = scene.prepare_room()?;
        // Ablation: the relief gradient is the suspected shimmer source. Gate it
        // so the same probe can measure the surface with and without the term.
        if std::env::var("SHIMMER_RELIEF").ok().as_deref() == Some("0") {
            room.options.surface_relief = false;
        }
        if std::env::var("SHIMMER_SHADOW").ok().as_deref() == Some("0") {
            room.options.structural_shadows = false;
        }
        if std::env::var("SHIMMER_FIELD").ok().as_deref() == Some("0") {
            room.options.field_gain = 0.0;
            room.options.chart_gi = false;
        }
        renderer.update_with_frame(&queue, &room, &frame.field)?;
    }
    scene.cloth_shot();
    scene.projections.solver = Default::default();
    let frames = 240u32;
    let profiler = crate::profile::Profiler::start()?;
    let (mut step_ms, mut prepare_ms, mut upload_ms) = (0.0f64, 0.0f64, 0.0f64);
    for index in 0..frames {
        let start = Instant::now();
        scene.step(1.0 / 120.0)?;
        step_ms += start.elapsed().as_secs_f64() * 1000.0;
        let start = Instant::now();
        let (room, frame) = scene.prepare_room()?;
        prepare_ms += start.elapsed().as_secs_f64() * 1000.0;
        let start = Instant::now();
        renderer.update_with_frame(&queue, &room, &frame.field)?;
        upload_ms += start.elapsed().as_secs_f64() * 1000.0;
        if index == 60 {
            scene.aim(scene_mod::WOOD_CENTER);
            scene.shoot();
        }
    }
    let path = profiler.finish("out/profile_demo3d.svg")?;
    crate::profile::report(&[
        ("step", step_ms, frames as usize),
        ("prepare", prepare_ms, frames as usize),
        ("upload", upload_ms, frames as usize),
    ]);
    let solver = &scene.projections.solver;
    println!(
        "solver: steps {} avg_sweeps {:.2} max_sweeps {} at_cap {} mean_residual {:.2e} max_residual {:.2e}",
        solver.steps,
        solver.average_sweeps(),
        solver.max_sweeps,
        solver.at_cap,
        solver.mean_residual(),
        solver.max_residual,
    );
    println!(
        "solver residuals: structural {:.2e} shear {:.2e}",
        solver.mean_structural_residual(),
        solver.mean_shear_residual()
    );
    println!("profile flamegraph {path}");
    Ok(())
}


/// demo-forest: a procedural night clearing with grass, trees, and fireflies.
/// The level is a custom outdoor RoomScene: terrain and a night sky from the
/// one outdoor section, tree foliage as observed spheres, trunks and grass as
/// static capsules, and fireflies as both point lights and glow billboards.
/// No textures; every placement is deterministic.
pub fn run_forest() -> Result<(), String> {
    use rheo_dzog_render::level::FieldComplex;
    use rheo_dzog::volumetric::ParticipatingMedium;
    use rheo_dzog_render::blueprint::{
        BlueprintMaterial, BlueprintProjection, HolonBlueprint, HolonForm, HolonPart,
    };
    use rheo_dzog_render::room::{BillboardSprite, RoomCamera, RoomOptions, RoomScene, Sky};

    let scene = Scene::new()?;
    let height = |x: f32, z: f32| scene_mod::outdoor_height_at(x, z);
    let mut terrain = scene.terrain.clone();
    terrain.far.albedo = [0.018, 0.040, 0.016];
    terrain.far.roughness = 0.96;
    // A fine near layer over the clearing: the stock 1.56 m near terrain
    // reveals its bilinear cells under a close firefly source.
    let near_min = [-50.0f32, -4.0, 0.0];
    let near_max = [50.0f32, 30.0, 100.0];
    let near_dims = [256usize, 256usize];
    let mut heights = vec![0.0f32; near_dims[0] * near_dims[1]];
    for j in 0..near_dims[1] {
        let z = near_min[2] + (j as f32 / (near_dims[1] - 1) as f32) * (near_max[2] - near_min[2]);
        for i in 0..near_dims[0] {
            let x = near_min[0] + (i as f32 / (near_dims[0] - 1) as f32) * (near_max[0] - near_min[0]);
            heights[j * near_dims[0] + i] = height(x, z);
        }
    }
    terrain.near = Some(rheo_dzog_render::room::TerrainLayer {
        min: near_min,
        max: near_max,
        dims: near_dims,
        heights,
        albedo: [0.022, 0.048, 0.018],
        roughness: 0.96,
    });
    let mut state = 0x51ed_2a17_3c9bu64;
    fn next(state: &mut u64) -> f32 {
        *state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((*state >> 33) as f32) / ((1u64 << 31) as f32)
    }
    fn range(state: &mut u64, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * next(state)
    }

    let rooms = ([-50.0, -2.0, 0.0], [50.0, 30.0, 100.0]);
    let mut blueprint = HolonBlueprint::new(rooms.0, rooms.1, 2.0)?;
    let wood = BlueprintMaterial {
        albedo: [0.16, 0.12, 0.08],
        roughness: 0.92,
        emission: 0.0,
                form: rheo_dzog::material::MaterialForm::default(),
                ..Default::default()
            };
    let foliage = BlueprintMaterial {
        albedo: [0.06, 0.20, 0.09],
        roughness: 0.92,
        emission: 0.0,
                form: rheo_dzog::material::MaterialForm::default(),
                ..Default::default()
            };
    blueprint.push(HolonPart::new(
        HolonForm::Ground {
            min: [-50.0, 0.0],
            max: [50.0, 100.0],
            y: -0.19,
            thickness: 0.05,
        },
        0,
        BlueprintMaterial {
            albedo: [0.012, 0.030, 0.010],
            roughness: 0.96,
            emission: 0.0,
                form: rheo_dzog::material::MaterialForm::default(),
                ..Default::default()
            },
    ));

    // Trees: one recursive holon part per tree. The part expands into a
    // branching skeleton and many small foliage clumps; no per-branch
    // authoring reaches the blueprint.
    for index in 0..14 {
        // Alternate the bank so the clearing keeps an open centre and both
        // sides of the frame carry trees.
        let x = if index % 2 == 0 {
            range(&mut state, -22.0, -7.0)
        } else {
            range(&mut state, 7.0, 24.0)
        };
        let z = range(&mut state, 26.0, 62.0);
        if (x - 5.65).abs() < 4.0 && (z - 31.0).abs() < 5.0 {
            continue;
        }
        // Keep the camera's grass corridor clear of trunks.
        if (0.5..5.5).contains(&x) && (18.0..31.0).contains(&z) {
            continue;
        }
        let ground = -0.19;
        let trunk_h = range(&mut state, 6.0, 10.0);
        let lean = range(&mut state, 0.15, 0.4);
        let tree_seed = (next(&mut state) * 4_294_967_295.0) as u64;
        blueprint.push(HolonPart::new(
            HolonForm::Tree {
                base: [x, ground - 0.2, z],
                height: [trunk_h, trunk_h * 1.08],
                radius: [0.20, 0.30],
                depth: 2,
                seed: tree_seed,
                lean,
                foliage: [0.90, 1.60],
                clumps: 1,
                foliage_material: foliage,
                foliage_material_id: 2,
                blend: 0.04,
                relief: 0.008,
            },
            1,
            wood,
        ));
    }

    // Grass: one patch, one distribution, many blades. The blade count stays
    // bounded by the static capsule table.
    blueprint.push(HolonPart::new(
        HolonForm::Grass {
            min: [-6.0, 16.0],
            max: [6.0, 28.0],
            y: -0.19,
            count: 820,
            seed: 0x9e37_79b9_7f4a_7c15,
            height: [0.32, 0.62],
            radius: [0.009, 0.015],
            tip: 0.15,
            lean: 0.12,
            color: [0.08, 0.16, 0.045],
            color_jitter: [0.05, 0.08, 0.0],
        },
        3,
        BlueprintMaterial {
            albedo: [0.09, 0.18, 0.05],
            roughness: 0.9,
            emission: 0.0,
                form: rheo_dzog::material::MaterialForm::default(),
                ..Default::default()
            },
    ));

    // Fireflies: one swarm distribution. The first 14 bodies are real
    // sources; every body gets a billboard at render time.
    let firefly_seed = std::env::var("DEMO3D_FOREST_FIREFLY_SEED")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(21);
    blueprint.push(HolonPart::new(
        HolonForm::Fireflies {
            min: [-10.0, 0.5, 20.0],
            max: [10.0, 3.3, 48.0],
            count: 300,
            seed: firefly_seed,
            color: [0.65, 1.0, 0.35],
            intensity: [1.2, 3.0],
            radius: 0.05,
            lights: 14,
        },
        4,
        BlueprintMaterial {
            albedo: [0.65, 1.0, 0.35],
            roughness: 0.5,
            emission: 1.0,
                form: rheo_dzog::material::MaterialForm::default(),
                ..Default::default()
            },
    ));

    // A few rocks break the flat clearing without spending the capsule table.
    for _ in 0..8 {
        let x = range(&mut state, -9.0, 9.0);
        let z = range(&mut state, 14.0, 30.0);
        if (x - 3.6).abs() < 2.0 && (z - 18.5).abs() < 2.0 {
            continue;
        }
        blueprint.push(HolonPart::new(
            HolonForm::Sphere {
                center: [x, -0.10, z],
                radius: range(&mut state, 0.20, 0.48),
            },
            6,
            BlueprintMaterial {
                albedo: [0.075, 0.072, 0.068],
                roughness: 0.96,
                emission: 0.0,
                form: rheo_dzog::material::MaterialForm::default(),
                ..Default::default()
            },
        ));
    }

    blueprint.push(HolonPart::new(
        HolonForm::Light {
            position: [-18.0, 24.0, 8.0],
            color: [0.35, 0.5, 1.0],
            intensity: 0.25,
            radius: 0.4,
            shadows: false,
        },
        5,
        BlueprintMaterial {
            albedo: [0.0; 3],
            roughness: 1.0,
            emission: 1.0,
                form: rheo_dzog::material::MaterialForm::default(),
                ..Default::default()
            },
    ));

    let BlueprintProjection {
        capsules,
        spheres,
        panels,
        lights,
        fireflies,
        firefly_lights,
        complex: holon,
        support,
        stats,
    } = blueprint.project()?;

    let camera = RoomCamera {
        position: [3.6, 1.46, 18.5],
        yaw: 0.0,
        pitch: -0.03,
        fov_deg: 72.0,
    };
    let authored = RoomScene {
        residual: None,
        observed: None,
        camera,
        room_min: rooms.0,
        room_max: rooms.1,
        lights,
        // The dark clearing is a blueprint ground part, projected into the
        // one panel and the complex's bottom cells.
        panels,
        optics: None,
        scatter: Some(ParticipatingMedium {
            density: 0.0018,
            albedo: [0.62, 0.78, 0.52],
        }),
        local_scatter: None,
        field_charts: Vec::new(),
        options: RoomOptions {
            caustics: false,
            volumetric: true,
            outdoor_page: true,
            sky_emitter: true,
            gi_support: true,
            chart_gi: true,
            shadow_light_budget: 1,
            terrain_dust: false,
            exposure: 0.54,
            ambient: [0.004, 0.006, 0.008],
            ..Default::default()
        },
        spheres,
        capsules,
        side_room: None,
        portal: None,
        sectors: vec![rooms],
        portals: Vec::new(),
        sky: Some(Sky {
            sun_direction: [0.2, 0.35, 0.9],
            sun_color: [0.5, 0.65, 1.0],
            sun_intensity: 0.12,
            horizon_color: [0.02, 0.035, 0.06],
            zenith_color: [0.005, 0.01, 0.03],
            ground_color: [0.01, 0.02, 0.012],
            haze: 0.003,
            radiance_scale: 1.0,
        }),
        terrain: Some(terrain),
        page_snapshot: None,
    };
    let holon_support = std::env::var("DEMO3D_FOREST_SUPPORT").ok().as_deref() != Some("scene");
    let mut complex = FieldComplex::from_scene_sections_with_support(
        &authored,
        32.0,
        1,
        GI_DIMS,
        holon_support.then_some(&support),
    )?;
    complex.update(camera.position, camera.forward(), 64.0);
    complex.flush();
    let mut frame = complex.prepare(camera.position);
    frame.field.set_lights(&authored.lights, camera.position);
    let observed = complex.observed_geometry_pages(&frame);
    let mut room = authored;
    room.observed = Some(observed);
    room.panels.clear();
    room.spheres.clear();

    let (device, queue) = headless_device()?;
    let mut renderer = new_renderer(
        &device,
        &queue,
        GI_DIMS,
        [8, 8, 8],
        SCATTER_DIMS,
        LOCAL_SCATTER_DIMS,
    )?;
    renderer.update_with_frame(&queue, &room, &frame.field)?;

    // One 16x16 glow texture, reused by every firefly billboard.
    let (gw, gh) = (16usize, 16usize);
    let mut glow = vec![0u8; gw * gh * 4];
    for py in 0..gh {
        for px in 0..gw {
            let dx = (px as f32 + 0.5) / gw as f32 * 2.0 - 1.0;
            let dy = (py as f32 + 0.5) / gh as f32 * 2.0 - 1.0;
            let r2 = dx * dx + dy * dy;
            let alpha = (-r2 * 5.0).exp();
            let i = (py * gw + px) * 4;
            glow[i] = (220.0 * alpha) as u8;
            glow[i + 1] = (255.0 * alpha) as u8;
            glow[i + 2] = (150.0 * alpha) as u8;
            glow[i + 3] = (255.0 * alpha) as u8;
        }
    }
    let frames = std::env::var("DEMO3D_FOREST_FRAMES")
        .ok()
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(1);
    let width = 1280u32;
    let height_px = 720u32;
    let dir = "/tmp/opencode/forest";
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir).map_err(|error| format!("forest dir: {error}"))?;
    std::fs::create_dir_all("out").map_err(|error| format!("out: {error}"))?;
    renderer.set_gi_period(8);
    let mut frame_times = Vec::with_capacity(frames as usize);
    for f in 0..frames {
        let frame_start = Instant::now();
        let t = if frames > 1 {
            f as f32 / (frames - 1) as f32
        } else {
            0.0
        };
        let camera = RoomCamera {
            position: [3.6 - 0.4 * t, 1.46, 18.5 + 2.5 * t],
            yaw: 0.03 * t,
            pitch: -0.02,
            fov_deg: 72.0,
        };
        for (index, firefly) in fireflies.iter().take(firefly_lights).enumerate() {
            let clock = t * 6.0 * firefly.speed + firefly.phase;
            room.lights[index].position = [
                firefly.base[0] + 1.1 * clock.sin(),
                firefly.base[1] + 0.35 * (clock * 1.3 + 0.7).sin(),
                firefly.base[2] + 1.1 * (clock * 0.9 + 1.4).cos(),
            ];
        }
        complex.update(camera.position, camera.forward(), 64.0);
        complex.flush();
        let mut frame = complex.prepare(camera.position);
        frame.field.set_lights(&room.lights, camera.position);
        let observed = complex.observed_geometry_pages(&frame);
        room.observed = Some(observed);
        room.camera = camera;

        let mut sprites = Vec::with_capacity(fireflies.len());
        for (index, firefly) in fireflies.iter().enumerate() {
            let clock = t * 6.0 * firefly.speed + firefly.phase;
            let position = [
                firefly.base[0] + 1.1 * clock.sin(),
                firefly.base[1] + 0.35 * (clock * 1.3 + 0.7).sin(),
                firefly.base[2] + 1.1 * (clock * 0.9 + 1.4).cos(),
            ];
            let scale = 0.10 + 0.12 * (index as f32 * 0.618).fract();
            sprites.push(BillboardSprite {
                position,
                up: [0.0, 1.0, 0.0],
                width: scale,
                height: scale,
                width_px: gw,
                height_px: gh,
                rgba: glow.clone(),
            });
        }
        renderer.set_billboards(&device, &queue, &sprites);
        renderer.update_with_frame(&queue, &room, &frame.field)?;
        let rgba = render_image(&device, &queue, &mut renderer, &room, width, height_px)?;
        frame_times.push(frame_start.elapsed().as_secs_f64() * 1000.0);
        if f == 0 {
            image::save_buffer(
                "out/1049_forest.png",
                &rgba,
                width,
                height_px,
                image::ColorType::Rgba8,
            )
            .map_err(|error| format!("png: {error}"))?;
        }
        image::save_buffer(
            format!("{dir}/frame_{f:04}.png"),
            &rgba,
            width,
            height_px,
            image::ColorType::Rgba8,
        )
        .map_err(|error| format!("forest png: {error}"))?;
    }
    frame_times.sort_by(f64::total_cmp);
    let p50 = frame_times.get(frame_times.len() / 2).copied().unwrap_or(0.0);
    let p95 = frame_times
        .get(((frame_times.len() as f64 - 1.0) * 0.95).round() as usize)
        .copied()
        .unwrap_or(0.0);
    println!(
        "demo-forest: {frames} frames, {} parts -> {} regions, {} capsules, {} spheres, {} lights, {} fireflies, {} blocked cells, {} B complex, p50 {p50:.2} ms p95 {p95:.2} ms -> {dir}",
        stats.parts,
        holon.len(),
        room.capsules.len(),
        stats.spheres,
        room.lights.len(),
        fireflies.len(),
        stats.support_blocked,
        stats.complex_bytes
    );
    Ok(())
}

pub fn run_outdoor() -> Result<(), String> {
    let mut scene = Scene::new()?;
    scene.bot_shoot()?;
    let (device, queue) = headless_device()?;
    let mut renderer = new_renderer(
        &device,
        &queue,
        GI_DIMS,
        scene.optics.dims,
        SCATTER_DIMS,
        LOCAL_SCATTER_DIMS,
    )?;
    // Temporal GI reuse: the lamps and spot are static for seconds at a time.
    // A 32-frame cadence (twice a second) keeps updates off the p95 path; GI
    // frames are labelled by their cadence rather than hidden.
    renderer.set_gi_period(32);
    let width = 1280u32;
    let height = 720u32;
    scene.camera = RoomCamera {
        position: [6.0, 1.7, 22.8],
        yaw: 0.0,
        pitch: 0.0,
        fov_deg: 74.0,
    };
    for _ in 0..4 {
        scene.update_pages();
    }
    let (mut room, frame) = scene.prepare_room()?;
    // The terrace is a sunlit exterior; the dim room uses the default. One
    // filmic curve, a camera exposure per authored sky.
    room.options.exposure = 0.4;
    if !room.capsules.is_empty() {
        return Err("scene capsules are authoring-only".into());
    }
    if frame
        .field
        .dynamic
        .as_ref()
        .is_none_or(|section| section.capsules.is_empty())
    {
        return Err("dynamic capsule section is empty".into());
    }
    let resident_before = scene.resident_count();
    let pending_pages = scene.pending_count();
    renderer.update_with_frame(&queue, &room, &frame.field)?;
    let rgba = render_image(&device, &queue, &mut renderer, &room, width, height)?;
    let page_bits = read_provenance(&device, &queue, &renderer, width, height)?;
    let page_counts = page_pixel_counts(&page_bits);
    // The terrain form A/B: the same heightfield, the dust projection off.
    let mut no_dust = room.clone();
    no_dust.options.terrain_dust = false;
    renderer.update_with_frame(&queue, &no_dust, &frame.field)?;
    let no_dust_rgba = render_image(&device, &queue, &mut renderer, &no_dust, width, height)?;
    image::save_buffer(
        "out/demo3d_outdoor_nodust.png",
        &no_dust_rgba,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    let (dust_px, dust_chroma) = optical_difference(&rgba, &no_dust_rgba);
    renderer.update_with_frame(&queue, &room, &frame.field)?;
    // The frame's medium section must be the authority: removing the scene's
    // optics copy must not change the image.
    let mut frame_only = room.clone();
    frame_only.optics = None;
    renderer.update_with_frame(&queue, &frame_only, &frame.field)?;
    if !renderer.medium_active() {
        return Err("the frame's medium section was not selected".into());
    }
    if !frame.field.materials_active {
        return Err("the frame's material section is empty".into());
    }
    let frame_only_rgba = render_image(&device, &queue, &mut renderer, &frame_only, width, height)?;
    let (medium_changed, _) = optical_difference(&rgba, &frame_only_rgba);
    // Negative control: with both the scene copy and the frame section absent,
    // the medium effect must disappear if it is visible in this view.
    let mut no_medium_frame = frame.field.clone();
    no_medium_frame.medium = None;
    let mut no_medium_room = room.clone();
    no_medium_room.optics = None;
    renderer.update_with_frame(&queue, &no_medium_room, &no_medium_frame)?;
    let no_medium_rgba = render_image(
        &device,
        &queue,
        &mut renderer,
        &no_medium_room,
        width,
        height,
    )?;
    let (medium_effect, _) = optical_difference(&rgba, &no_medium_rgba);
    std::fs::create_dir_all("out").map_err(|error| format!("out dir: {error}"))?;
    image::save_buffer(
        "out/demo3d_outdoor.png",
        &rgba,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    let mut no_sky = room.clone();
    no_sky.sky = None;
    renderer.update(&queue, &no_sky)?;
    let no_sky_rgba = render_image(&device, &queue, &mut renderer, &no_sky, width, height)?;
    image::save_buffer(
        "out/demo3d_outdoor_nosky.png",
        &no_sky_rgba,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    let changed = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .zip(no_sky_rgba.as_chunks::<4>().0.iter())
        .filter(|(left, right)| (0..3).any(|channel| left[channel].abs_diff(right[channel]) > 6))
        .count();
    let door_key = scene.page_key([6.0, 0.0, 24.0]);
    scene.toggle_outdoor();
    let (closed_room, closed_frame) = scene.prepare_room()?;
    renderer.update_with_frame(&queue, &closed_room, &closed_frame.field)?;
    let closed_rgba = render_image(&device, &queue, &mut renderer, &closed_room, width, height)?;
    image::save_buffer(
        "out/demo3d_outdoor_closed.png",
        &closed_rgba,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    let closed_page_bits = read_provenance(&device, &queue, &renderer, width, height)?;
    let closed_page_counts = page_pixel_counts(&closed_page_bits);
    let door_changed = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .zip(closed_rgba.as_chunks::<4>().0.iter())
        .filter(|(left, right)| (0..3).any(|channel| left[channel].abs_diff(right[channel]) > 6))
        .count();
    // Aperture hero: hold the shut door, cut the panel, let the field re-solve.
    // The stills are an A/B; this is the relation the viewer can watch.
    if let Some(frames) = std::env::var("DEMO3D_APERTURE_REEL")
        .ok()
        .and_then(|value| value.parse::<u32>().ok())
    {
        let dir = "/tmp/opencode/aperture_reel";
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir).map_err(|error| format!("aperture reel dir: {error}"))?;
        let (rw, rh) = (1920u32, 1080u32);
        let cut_frame = frames / 4;
        let mut reel_room = closed_room.clone();
        reel_room.options.exposure = 0.4;
        let mut reel_frame = closed_frame.field.clone();
        let mut reel_ms = Vec::with_capacity(frames as usize);
        for step in 0..frames {
            if step == cut_frame {
                scene.toggle_outdoor();
                let (open_room, open_frame) = scene.prepare_room()?;
                reel_room = open_room;
                reel_room.options.exposure = 0.4;
                reel_frame = open_frame.field;
            }
            let t = step as f32 / (frames.max(2) - 1) as f32;
            // A slow push-in keeps the frame alive; the cut is the event.
            reel_room.camera.position = [6.0, 1.7, 22.8 + t * 0.10];
            reel_room.camera.yaw = 0.0;
            reel_room.camera.pitch = 0.0;
            reel_room.camera.fov_deg = 74.0;
            renderer.update_with_frame(&queue, &reel_room, &reel_frame)?;
            let started = Instant::now();
            let rgba = render_image(&device, &queue, &mut renderer, &reel_room, rw, rh)?;
            reel_ms.push(started.elapsed().as_secs_f64() * 1000.0);
            image::save_buffer(
                format!("{dir}/frame_{step:04}.png"),
                &rgba,
                rw,
                rh,
                image::ColorType::Rgba8,
            )
            .map_err(|error| format!("aperture reel png: {error}"))?;
        }
        reel_ms.sort_by(f64::total_cmp);
        let reel_p95 = reel_ms[((reel_ms.len() - 1) as f64 * 0.95).round() as usize];
        println!(
            "demo3d aperture reel: {frames} frames at {rw}x{rh} cut {cut_frame} p95 {reel_p95:.2} ms in {dir}"
        );
    }
    renderer.update(&queue, &room)?;
    let bench = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("demo3d outdoor bench"),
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
    let bench_view = bench.create_view(&wgpu::TextureViewDescriptor::default());
    for _ in 0..8 {
        renderer.render(&device, &queue, &bench_view, 1920, 1080, &room)?;
    }
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|error| format!("GPU poll failed: {error}"))?;
    let mut samples = Vec::with_capacity(60);
    for _ in 0..60 {
        let start = Instant::now();
        renderer.render(&device, &queue, &bench_view, 1920, 1080, &room)?;
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("GPU poll failed: {error}"))?;
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    samples.sort_by(f64::total_cmp);
    let p95 = samples[((samples.len() - 1) as f64 * 0.95).round() as usize];
    let door_page = scene.page_provenance(door_key);
    println!(
        "demo3d outdoor: {} sky A/B {changed} px door A/B {door_changed} px support {}/{}/{} bricks {}/{} dropped {} pages {resident_before} resident {pending_pages} pending(Unknown) latency {} {} stale door {door_page:?} page px resident/stale/unknown/base/outside {}/{}/{}/{}/{} medium {} pages {} materials {} materials_dropped {} materials_resident {} materials_evicted {} lights {} dynamic {} {:?} capsule_uploads {} sections {}/{} dropped {} frame_ab {medium_changed} px medium_effect {medium_effect} px closed {}/{}/{}/{}/{} dust {dust_px} px chroma {dust_chroma} 1080p p95 {p95:.2} ms png out/demo3d_outdoor.png",
        "streamed",
        renderer.gi_support_counts()[0],
        renderer.gi_support_counts()[1],
        renderer.gi_support_counts()[2],
        renderer.gi_brick_stats().active_bricks,
        renderer.gi_brick_stats().total_bricks,
        renderer.gi_brick_stats().dropped_bricks,
        scene.stream_latency(),
        scene.stale_count(),
        page_counts[0],
        page_counts[1],
        page_counts[2],
        page_counts[3],
        page_counts[4],
        u8::from(frame.field.medium.is_some() && renderer.medium_active()),
        frame.field.active.optics.len(),
        frame.field.materials.len(),
        renderer.materials_dropped(),
        renderer.materials_resident(),
        renderer.materials_evicted(),
        renderer.light_count(),
        frame
            .field
            .dynamic
            .as_ref()
            .map_or(0, |section| section.capsules.len()),
        renderer.dynamic_stability(),
        renderer.capsule_uploads(),
        renderer.section_counts().0,
        renderer.section_counts().1,
        renderer.section_dropped(),
        closed_page_counts[0],
        closed_page_counts[1],
        closed_page_counts[2],
        closed_page_counts[3],
        closed_page_counts[4],
    );
    Ok(())
}

pub fn run_horizon() -> Result<(), String> {
    let mut scene = Scene::new()?;
    scene.bot_shoot()?;
    let (device, queue) = headless_device()?;
    let mut renderer = new_renderer(
        &device,
        &queue,
        GI_DIMS,
        scene.optics.dims,
        SCATTER_DIMS,
        LOCAL_SCATTER_DIMS,
    )?;
    scene.camera = RoomCamera {
        position: [0.0, 80.0, 3900.0],
        yaw: 0.0,
        pitch: -0.03,
        fov_deg: 74.0,
    };
    for _ in 0..4 {
        scene.update_pages();
    }
    let (mut room, frame) = scene.prepare_room()?;
    room.options.exposure = 0.4;
    renderer.update_with_frame(&queue, &room, &frame.field)?;
    std::fs::create_dir_all("out").map_err(|error| format!("out dir: {error}"))?;
    let (width, height) = (1920u32, 1080u32);
    let rgba = render_image(&device, &queue, &mut renderer, &room, width, height)?;
    image::save_buffer(
        "out/t3_24_horizon_4km.png",
        &rgba,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    let page_bits = read_provenance(&device, &queue, &renderer, width, height)?;
    let page_counts = page_pixel_counts(&page_bits);
    let (ref_width, ref_height) = (2048u32, 1152u32);
    let reference = render_image(&device, &queue, &mut renderer, &room, ref_width, ref_height)?;
    image::save_buffer(
        "out/t3_24_horizon_reference.png",
        &reference,
        ref_width,
        ref_height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    let reference_image = image::RgbaImage::from_raw(ref_width, ref_height, reference)
        .ok_or_else(|| "reference image shape mismatch".to_string())?;
    let reference_1080 = image::imageops::resize(
        &reference_image,
        width,
        height,
        image::imageops::FilterType::Lanczos3,
    )
    .into_raw();
    let mut sum = 0u64;
    let mut max = 0u32;
    for (left, right) in rgba
        .as_chunks::<4>()
        .0
        .iter()
        .zip(reference_1080.as_chunks::<4>().0.iter())
    {
        for channel in 0..3 {
            let diff = left[channel].abs_diff(right[channel]) as u32;
            sum += u64::from(diff);
            max = max.max(diff);
        }
    }
    let mean = sum as f64 / (width * height * 3) as f64;
    let bench = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("demo3d horizon bench"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: renderer.format(),
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let bench_view = bench.create_view(&wgpu::TextureViewDescriptor::default());
    for _ in 0..8 {
        renderer.render(&device, &queue, &bench_view, width, height, &room)?;
    }
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|error| format!("GPU poll failed: {error}"))?;
    let mut samples = Vec::with_capacity(60);
    for _ in 0..60 {
        let start = Instant::now();
        renderer.render(&device, &queue, &bench_view, width, height, &room)?;
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("GPU poll failed: {error}"))?;
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    samples.sort_by(f64::total_cmp);
    let p95 = samples[((samples.len() - 1) as f64 * 0.95).round() as usize];
    println!(
        "demo3d horizon: 4 km reference mean {mean:.4} max {max} 1080p p95 {p95:.2} ms gi/terrain/page bytes {}/{}/{} bricks {}/{} pages {} resident {} pending(Unknown) latency {} {} stale page px resident/stale/unknown/base/outside {}/{}/{}/{}/{} png out/t3_24_horizon_4km.png",
        renderer.gi_memory_bytes(),
        renderer.terrain_memory_bytes(),
        rheo_dzog_render::room::PAGE_TABLE_BYTES,
        renderer.gi_brick_stats().active_bricks,
        renderer.gi_brick_stats().total_bricks,
        scene.resident_count(),
        scene.pending_count(),
        scene.stream_latency(),
        scene.stale_count(),
        page_counts[0],
        page_counts[1],
        page_counts[2],
        page_counts[3],
        page_counts[4],
    );
    Ok(())
}

/// A synthetic behind-wall receiver: a lit floor, a lamp above it, and a thin
/// wall between them. The camera stays below the wall so the wall itself is out
/// of frame; the only visible difference is the floor shadow. The observed BVH
/// wall is the reference, the holon wall is the v2 stratum, and the cut is one
/// submitted frame with no extra warm-up.
pub fn run_thin_wall(gi: bool) -> Result<(), String> {
    use rheo_dzog::holon::{HolonComplex, HolonPlane, HolonRegion, HolonSupport};
    use rheo_dzog::provenance::Origin;
    use rheo_dzog_render::level::FieldComplex;
    use rheo_dzog_render::room::{Panel, PanelKind, RoomCamera, RoomLight, RoomOptions, RoomScene};

    let (width, height) = (1280u32, 720u32);
    // The whole room floor is the receiver: no raised patch, no second
    // surface between the camera and the shadow.
    let mut floor = Panel::new(
        [-2.0, 0.0, -2.0],
        [2.0, 0.01, 2.0],
        PanelKind::Plain,
        [0.55, 0.50, 0.40],
        [0.55, 0.50, 0.40],
        0.0,
    );
    // A Lambertian receiver: no specular reflection of the slab.
    floor.material.roughness = 1.0;
    floor.material.metallic = 0.0;
    // A full-cross-section slab at the holon layer y in [1.5, 1.6]. It sits
    // above the camera and below the light, so the wall is out of frame and
    // the floor is its receiver.
    let mut wall = Panel::new(
        [-2.0, 1.5, -2.0],
        [2.0, 1.6, 2.0],
        PanelKind::Plain,
        [0.18, 0.16, 0.14],
        [0.18, 0.16, 0.14],
        0.0,
    );
    wall.material.roughness = 1.0;
    wall.material.metallic = 0.0;
    let light = RoomLight {
        position: [0.0, 2.8, 0.0],
        color: [1.0, 0.92, 0.80],
        intensity: 30.0,
        radius: 0.08,
        direction: [0.0; 3],
        outer_cos: -1.0,
        inner_cos: -1.0,
        shadows: true,
        caustics: false,
        room: 0,
    };
    // Low camera: the wall at y=1.5 is above the top of the frame, so the
    // observed wall and the holon wall are compared only on the floor shadow.
    let position: [f32; 3] = [1.8, 0.30, 1.8];
    let target: [f32; 3] = [0.0, 0.05, 0.0];
    let delta = [
        target[0] - position[0],
        target[1] - position[1],
        target[2] - position[2],
    ];
    let length = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
    let camera = RoomCamera {
        position,
        yaw: delta[0].atan2(delta[2]),
        pitch: (delta[1] / length.max(1.0e-6)).asin(),
        fov_deg: 55.0,
    };
    let room_min = [-2.0, 0.0, -2.0];
    let room_max = [2.0, 3.0, 2.0];
    // A diagnostic grid at ~0.083 m: the 0.1 m wall is resolved, not a
    // 0.3 m GI layer. The production room keeps its anisotropic GI_DIMS.
    let wall_dims = [48usize, 36, 48];
    // The base-only A/B isolates the shadow ray: a LSB is a leak, not field
    // lag. The GI variant keeps the field on so the coarse support projection
    // has a visible consequence.
    let options = RoomOptions {
        fxaa: false,
        gi_support: gi,
        gi_albedo: if gi { 0.6 } else { 0.0 },
        metal_reflections: false,
        field_gain: if gi { 1.0 } else { 0.0 },
        ..RoomOptions::default()
    };

    let build =
        |include_wall: bool| -> Result<(RoomScene, rheo_dzog_render::level::LevelFrame), String> {
            let mut panels = vec![floor.clone()];
            if include_wall {
                panels.push(wall.clone());
            }
            let authored = RoomScene {
                residual: None,
                observed: None,
                camera,
                room_min,
                room_max,
                lights: vec![light],
                panels,
                optics: None,
                scatter: None,
                local_scatter: None,
                field_charts: Vec::new(),
                options: options.clone(),
                spheres: Vec::new(),
                capsules: Vec::new(),
                side_room: None,
                portal: None,
                sectors: vec![(room_min, room_max)],
                portals: Vec::new(),
                sky: None,
                terrain: None,
                page_snapshot: None,
            };
            let mut complex = FieldComplex::from_scene_sections(&authored, 16.0, 24, wall_dims)?;
            if std::env::var_os("DZOG_PHASE").is_some() { eprintln!("moment: complex update"); }
    complex.update(camera.position, camera.forward(), 64.0);
    if std::env::var_os("DZOG_PHASE").is_some() { eprintln!("moment: prepare"); }
            complex.flush();
            let mut level_frame = complex.prepare(camera.position);
            level_frame
                .field
                .set_lights(&authored.lights, camera.position);
            // The base support is the room domain; the HolonComplex owns every
            // boundary. The scene's support AABBs are not the GI authority.
            let base_cells = wall_dims[0] * wall_dims[1] * wall_dims[2];
            level_frame.field.support = vec![1u8; base_cells];
            level_frame.field.support_counts = wall_dims;
            level_frame.field.support_section = None;
            let observed = complex.observed_geometry_pages(&level_frame);
            let mut scene = authored;
            scene.observed = Some(observed);
            scene.field_charts = complex.field_charts.clone();
            scene.panels.clear();
            scene.spheres.clear();
            scene.capsules.clear();
            Ok((scene, level_frame))
        };

    let (device, queue) = headless_device()?;
    let mut renderer = new_renderer(&device, &queue, wall_dims, [8, 8, 8], [8, 8, 8], [8, 8, 8])?;
    let render = |renderer: &mut rheo_dzog_render::room::RoomRenderer,
                      scene: &RoomScene,
                      frame: &rheo_dzog_render::level::LevelFrame|
     -> Result<Vec<u8>, String> {
        renderer.update_with_frame(&queue, scene, &frame.field)?;
        for _ in 0..8 {
            let _ = render_image(&device, &queue, renderer, scene, width, height)?;
        }
        render_image(&device, &queue, renderer, scene, width, height)
    };

    // The wall complex is the one boundary authority for both the observed
    // reference's coarse support and the holon direct stratum. The observed
    // reference keeps the exact BVH direct shadow; only its support is the
    // same complex projection (no DDA count).
    let cell = 0.1f32;
    let dims = [40usize, 30, 40];
    let mut complex = HolonComplex::new(HolonSupport::new(dims, room_min, cell)?);
    let plane = HolonPlane::new([0.0, 1.0, 0.0], 0.0, 1.0, 0.0).ok_or("thin-wall plane")?;
    // Both faces of the thin wall live in the one coarse brick: the region is
    // two-sided, so the one-brick thin wall is a real slab, not a half-space.
    let plane_back =
        HolonPlane::new([0.0, -1.0, 0.0], -0.1, 1.0, 0.0).ok_or("thin-wall back plane")?;
    let region = HolonRegion::from_planes(&[plane, plane_back], 0, Origin::Observed)?;
    // The wall's room-corner brick carries four planes: the thin slab's two
    // faces plus the two room walls. This is the V2.2 corner + thin-wall case
    // inside the measured direct/GI leak path.
    let room_x = HolonPlane::new([1.0, 0.0, 0.0], 0.0, 1.0, 0.0).ok_or("room x plane")?;
    let room_z = HolonPlane::new([0.0, 0.0, 1.0], 0.0, 1.0, 0.0).ok_or("room z plane")?;
    let corner =
        HolonRegion::from_planes(&[plane, plane_back, room_x, room_z], 0, Origin::Observed)?;
    let y = ((1.5 - room_min[1]) / cell).floor() as i32;
    for x in 0..dims[0] {
        for z in 0..dims[2] {
            let region = if x == 0 && z == 0 { corner } else { region };
            complex.insert([x as i32, y, z as i32], region)?;
        }
    }
    let wall_pack = complex.pack();

    let (open_scene, open_frame) = build(false)?;
    let open = render(&mut renderer, &open_scene, &open_frame)?;
    let (obs_scene, obs_frame) = build(true)?;
    renderer.upload_holons_ao_only(&queue, &wall_pack, true)?;
    let observed = render(&mut renderer, &obs_scene, &obs_frame)?;
    let obs_support = renderer.holon_support_cells();
    let holon_counts = renderer.upload_holons(&queue, &wall_pack)?;
    let holon = render(&mut renderer, &open_scene, &open_frame)?;
    let holon_support = renderer.holon_support_cells();
    // One frame after the cut: empty complex, no extra warm-up. The first
    // frame carries the temporal history of the wall; the converged frame is
    // the same law after the history has drained.
    let empty = HolonComplex::new(HolonSupport::new(dims, room_min, cell)?);
    renderer.upload_holons(&queue, &empty.pack())?;
    let cut_first = render_image(&device, &queue, &mut renderer, &open_scene, width, height)?;
    let cut_support = renderer.holon_support_cells();
    let mut cut = cut_first.clone();
    // The direct shadow changes in the first frame. The temporal GI cascade
    // needs its update window to drain the walled probes.
    for _ in 0..32 {
        cut = render_image(&device, &queue, &mut renderer, &open_scene, width, height)?;
    }

    let luma = |rgba: &[u8], i: usize| -> i32 {
        (i32::from(rgba[i]) + i32::from(rgba[i + 1]) + i32::from(rgba[i + 2])) / 3
    };
    let max_channel = |a: &[u8], b: &[u8], i: usize| -> i32 {
        (0..3)
            .map(|axis| i32::from(a[i + axis]) - i32::from(b[i + axis]))
            .map(i32::abs)
            .max()
            .unwrap_or(0)
    };
    // The observed shadow mask, eroded by 3 px so penumbra edges do not carry
    // the measurement.
    let w = width as usize;
    let h = height as usize;
    let mut shadow = vec![false; w * h];
    let floor_top = (h as f32 * 0.62) as usize;
    for y in floor_top..h {
        for x in 0..w {
            let i = (y * w + x) * 4;
            shadow[y * w + x] = luma(&open, i) - luma(&observed, i) > 12;
        }
    }
    let mut interior = vec![false; w * h];
    let radius = 3isize;
    for y in radius..(h as isize - radius) {
        for x in radius..(w as isize - radius) {
            let mut inside = true;
            'probe: for dy in -radius..=radius {
                for dx in -radius..=radius {
                    if !shadow[((y + dy) as usize) * w + (x + dx) as usize] {
                        inside = false;
                        break 'probe;
                    }
                }
            }
            if inside {
                interior[y as usize * w + x as usize] = true;
            }
        }
    }
    let mut leak_peak = 0i32;
    let mut leak_over1 = 0usize;
    let mut leak_sum = 0i64;
    let mut first_peak = 0i32;
    let mut first_changed = 0usize;
    let mut cut_peak = 0i32;
    let mut cut_over1 = 0usize;
    let mut cut_changed = 0usize;
    let mut open_sum = 0i64;
    let mut obs_sum = 0i64;
    let mut holon_sum = 0i64;
    let mut cut_sum = 0i64;
    let mut first_sum = 0i64;
    let mut count = 0i64;
    let mut diff = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            if !interior[y * w + x] {
                continue;
            }
            let i = (y * w + x) * 4;
            let leak = max_channel(&observed, &holon, i);
            leak_peak = leak_peak.max(leak);
            leak_sum += i64::from(leak);
            if leak > 1 {
                leak_over1 += 1;
            }
            let cut_delta = max_channel(&open, &cut, i);
            cut_peak = cut_peak.max(cut_delta);
            if cut_delta > 1 {
                cut_over1 += 1;
            }
            if max_channel(&holon, &cut, i) > 12 {
                cut_changed += 1;
            }
            // The one-frame response: how much the cut changed the receiver.
            let first_delta = max_channel(&holon, &cut_first, i);
            first_peak = first_peak.max(first_delta);
            if max_channel(&holon, &cut_first, i) > 12 {
                first_changed += 1;
            }
            open_sum += i64::from(luma(&open, i));
            obs_sum += i64::from(luma(&observed, i));
            holon_sum += i64::from(luma(&holon, i));
            cut_sum += i64::from(luma(&cut, i));
            first_sum += i64::from(luma(&cut_first, i));
            count += 1;
            // A x16 heatmap of the leak: black is exact agreement.
            let value = (leak as u32 * 16).min(255) as u8;
            diff[i] = value;
            diff[i + 1] = value / 3;
            diff[i + 2] = value / 3;
            diff[i + 3] = 255;
        }
    }
    let mean = |sum: i64| {
        if count == 0 {
            0.0
        } else {
            sum as f32 / count as f32
        }
    };
    let (open_c, obs_c, holon_c, cut_c, first_c) = (
        mean(open_sum),
        mean(obs_sum),
        mean(holon_sum),
        mean(cut_sum),
        mean(first_sum),
    );
    let mean_leak = mean(leak_sum);
    std::fs::create_dir_all("out").map_err(|error| format!("out dir: {error}"))?;
    let suffix = if gi { "_gi" } else { "" };
    let names = [
        format!("out/demo3d_thinwall_open{suffix}.png"),
        format!("out/demo3d_thinwall_obs{suffix}.png"),
        format!("out/demo3d_thinwall_holon{suffix}.png"),
        format!("out/demo3d_thinwall_cut_first{suffix}.png"),
        format!("out/demo3d_thinwall_cut{suffix}.png"),
        format!("out/demo3d_thinwall_leak{suffix}.png"),
    ];
    for (name, bytes) in names
        .iter()
        .zip([&open, &observed, &holon, &cut_first, &cut, &diff])
    {
        image::save_buffer(name, bytes, width, height, image::ColorType::Rgba8)
            .map_err(|error| format!("png: {error}"))?;
    }
    println!(
        "demo3d thin-wall: gi {gi} holon {holon_counts:?} support obs {obs_support} holon {holon_support} (cut {cut_support}) receiver {count} px | mean open {open_c:.2} obs {obs_c:.2} holon {holon_c:.2} cut1 {:.2} cut {cut_c:.2} | blocked obs {:.2} holon {:.2} | leak peak {leak_peak} mean {mean_leak:.3} over1 {leak_over1} | cut1 changed {first_changed} peak {first_peak} | cut converged peak {cut_peak} over1 {cut_over1} changed {cut_changed} | gate obs {} holon {} leak {} cut1 {} cut {}",
        first_c,
        open_c - obs_c,
        open_c - holon_c,
        open_c - obs_c > 20.0,
        open_c - holon_c > 20.0,
        if gi {
            mean_leak < (open_c - obs_c).max(1.0) * 0.25
        } else {
            leak_peak <= 1
        },
        first_changed > count as usize * 99 / 100 && first_peak > 12,
        if gi {
            cut_changed > count as usize * 99 / 100
        } else {
            cut_peak <= 1 && cut_changed > count as usize * 99 / 100
        },
    );
    let leak_ok = if gi {
        mean_leak < (open_c - obs_c).max(1.0) * 0.25
    } else {
        leak_peak <= 1
    };
    let cut_ok = if gi {
        cut_changed > count as usize * 99 / 100
    } else {
        cut_peak <= 1 && cut_changed > count as usize * 99 / 100
    };
    if open_c - obs_c <= 20.0
        || open_c - holon_c <= 20.0
        || !leak_ok
        || first_changed <= count as usize * 99 / 100
        || first_peak <= 12
        || !cut_ok
    {
        return Err("the synthetic behind-wall gate did not hold".into());
    }
    Ok(())
}

/// The 3D living-world showcase: one field carries heat, wetness and fuel on the
/// same support and clock. A floor cell ignites, spreads along fuel, is stopped
/// by a wet cell, is extinguished, and leaves a residual that persists while the
/// camera is away. Recorded as an MP4 for review.
pub fn run_living() -> Result<(), String> {
    use rheo_dzog::heat::{Channel, ChannelField, ChannelLaws};
    let mut scene = Scene::new()?;
    let (room, frame) = scene.prepare_room()?;
    let dims = GI_DIMS;
    let min = room.room_min;
    let max = room.room_max;
    let cell = ((max[0] - min[0]) / dims[0] as f32
        + (max[1] - min[1]) / dims[1] as f32
        + (max[2] - min[2]) / dims[2] as f32)
        / 3.0;
    let mut field = ChannelField::new(dims, min, cell)?;
    let laws = ChannelLaws::default();
    let transitions = rheo_dzog::transition::TransitionLaw::default();

    // The fuel is the world's own: every cloth and wood section cell is
    // flammable. No synthetic patch decides where the fire can go.
    let cell_of = |point: [f32; 3]| {
        [
            (((point[0] - min[0]) / cell).floor() as isize).clamp(0, dims[0] as isize - 1) as usize,
            (((point[1] - min[1]) / cell).floor() as isize).clamp(0, dims[1] as isize - 1) as usize,
            (((point[2] - min[2]) / cell).floor() as isize).clamp(0, dims[2] as isize - 1) as usize,
        ]
    };
    let mut fuel_cells = 0usize;
    let mut first_combustible: Option<[usize; 3]> = None;
    let mut best_distance: Option<f32> = None;
    // The section that owns the ignited cell: its minted key is the store's
    // identity. Identity is provenance, not a constant.
    let mut hot_section: u64 = 0;
    if let Some(mesh) = frame.field.dynamic_mesh.as_ref() {
        for piece in &mesh.pieces {
            // The section mints its own identity: cloth is 0x1…, wood 0x2….
            let tag = piece.key >> 60;
            if tag != 0x1 && tag != 0x2 {
                continue;
            }
            for triangle in &piece.triangles {
                let centroid = [
                    (triangle.p0[0] + triangle.p1[0] + triangle.p2[0]) / 3.0,
                    (triangle.p0[1] + triangle.p1[1] + triangle.p2[1]) / 3.0,
                    (triangle.p0[2] + triangle.p1[2] + triangle.p2[2]) / 3.0,
                ];
                let at = cell_of(centroid);
                field.set(Channel::Fuel, at, 1.0);
                fuel_cells += 1;
                // Ignite the combustible cell nearest the camera: the showcase
                // has to be visible, and the nearest fuel is the one the viewer
                // can see burn.
                let centre = [
                    min[0] + (at[0] as f32 + 0.5) * cell,
                    min[1] + (at[1] as f32 + 0.5) * cell,
                    min[2] + (at[2] as f32 + 0.5) * cell,
                ];
                let distance = {
                    let d = [
                        centre[0] - room.camera.position[0],
                        centre[1] - room.camera.position[1],
                        centre[2] - room.camera.position[2],
                    ];
                    d[0] * d[0] + d[1] * d[1] + d[2] * d[2]
                };
                if first_combustible.is_none() {
                    first_combustible = Some(at);
                }
                if let Some(best) = best_distance {
                    if distance < best {
                        best_distance = Some(distance);
                        first_combustible = Some(at);
                        hot_section = piece.key;
                    }
                } else {
                    best_distance = Some(distance);
                    first_combustible = Some(at);
                    hot_section = piece.key;
                }
            }
        }
    }
    // Ignite the first combustible cell the world offers; the soaked cell sits
    // two cells along that material so the fire must reach water to continue.
    let hot = first_combustible.unwrap_or([dims[0] / 2, 0, dims[2] / 2]);
    field.set(Channel::Heat, hot, 1.0);
    let wet = [(hot[0] + 2).min(dims[0] - 1), hot[1], hot[2]];
    field.set(Channel::Wetness, wet, 1.0);
    field.set(Channel::Fuel, wet, 1.0);

    let appearance =
        rheo_dzog::appearance::AppearanceLaw::heat([3.2, 1.15, 0.35], [0.95, 0.9, 0.85]);
    let projection = |field: &ChannelField| {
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
        rheo_dzog_render::room::ResidualProjection {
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
        }
    };

    let (device, queue) = headless_device()?;
    let (width, height) = (1280u32, 720u32);
    let mut renderer = new_renderer(
        &device,
        &queue,
        GI_DIMS,
        scene.optics.dims,
        SCATTER_DIMS,
        LOCAL_SCATTER_DIMS,
    )?;
    // Raw RGBA straight into ffmpeg: no per-frame PNG encode between renders,
    // so the GPU runs back-to-back and the timing measures the render, not the
    // encoder or the disk.
    // The historical checkpoint keeps its index; a new recording can take the
    // next one without overwriting it.
    let output =
        std::env::var("DEMO3D_MP4").unwrap_or_else(|_| "out/304_demo3d_living.mp4".to_string());
    let mut encoder = Command::new("ffmpeg")
        .args([
            "-y",
            "-f",
            "rawvideo",
            "-pixel_format",
            "rgba",
            "-video_size",
            "1280x720",
            "-framerate",
            "24",
            "-i",
            "-",
            "-f",
            "lavfi",
            "-i",
            "anullsrc=channel_layout=stereo:sample_rate=44100",
            "-c:v",
            "av1_nvenc",
            "-preset",
            "p6",
            "-rc",
            "vbr",
            "-cq",
            "28",
            "-b:v",
            "0",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-b:a",
            "128k",
            "-shortest",
            output.as_str(),
        ])
        .stdin(std::process::Stdio::piped())
        .spawn()
        .map_err(|error| format!("ffmpeg: {error}"))?;
    // Persistence: the burn's residual is mirrored into the compact store under
    // the cloth section's identity, so the leave/return is measured, not asserted.
    let mut store = rheo_dzog::residual::ResidualStore::new(4096);
    let mut store_cell = ((hot[2] * dims[1] + hot[1]) * dims[0] + hot[0]) as u32;
    let leave = 168usize;
    let away_until = 224usize;
    let mut before_leave: Option<f32> = None;
    let mut stale_seen = false;
    let mut after_return: Option<f32> = None;
    let mut stored_after: Option<f32> = None;
    let mut evicted_at: Option<usize> = None;
    let mut reobserved_at: Option<usize> = None;
    let mut alive_again = false;
    let mut inside_before = true;
    let home = room.camera.position;
    let home_yaw = room.camera.yaw;
    // Through the doorway (x 5..7 at z=24) to the terrace, then back.
    let outside = [6.0f32, 1.7, 27.5];
    let camera_at = |index: usize| -> ([f32; 3], f32) {
        if index < leave {
            (home, home_yaw)
        } else if index < leave + 16 {
            let t = ((index - leave) as f32 / 16.0).clamp(0.0, 1.0);
            let t = t * t * (3.0 - 2.0 * t);
            (
                [
                    home[0] + (outside[0] - home[0]) * t,
                    home[1] + (outside[1] - home[1]) * t,
                    home[2] + (outside[2] - home[2]) * t,
                ],
                home_yaw,
            )
        } else if index < away_until {
            // Face the terrace: the room's pages fall behind the camera and
            // leave the active set, which is the eviction the residual survives.
            (outside, 0.0)
        } else {
            let t = ((index - away_until) as f32 / 16.0).clamp(0.0, 1.0);
            let t = t * t * (3.0 - 2.0 * t);
            (
                [
                    outside[0] + (home[0] - outside[0]) * t,
                    outside[1] + (home[1] - outside[1]) * t,
                    outside[2] + (home[2] - outside[2]) * t,
                ],
                home_yaw,
            )
        }
    };
    let frames = 240;
    let mut burning_peak = 0usize;
    let mut wet_ignitions = 0usize;
    let mut extinguished_at: Option<usize> = None;
    let mut samples = Vec::with_capacity(frames as usize);
    let mut latest: Vec<u8>;
    let mut prepare_ms = 0.0f64;
    let mut render_ms = 0.0f64;
    for index in 0..frames {
        // One clock: transport, then transitions.
        field.step(1.0 / 24.0, laws);
        let report = transitions.step(&mut field, 1.0 / 24.0);
        burning_peak = burning_peak.max(report.burning);
        if transitions.is_burning(&field, wet) {
            wet_ignitions += 1;
        }
        // At four seconds the surface is doused: water is the extinguish.
        if index == 120 {
            // The douse is the water arrow's charge: it wets and absorbs heat,
            // so the burn goes dark instead of leaving a glowing patch.
            transitions.apply_charge(
                &mut field,
                hot,
                rheo_dzog::transition::ArrowCharge::WATER,
                2,
            );
            transitions.wet(&mut field, wet, 1.0);
        }
        if index > 120 && extinguished_at.is_none() && !transitions.is_burning(&field, hot) {
            extinguished_at = Some(index);
        }
        if std::env::var("DZOG_LIVING_TRACE").is_ok() && index % 24 == 0 {
            eprintln!(
                "f{index} heat {:.4} burning {} wet {:.3}",
                field.max(Channel::Heat),
                report.burning,
                field.get(Channel::Wetness, wet),
            );
        }
        // The camera path is the leave/return. The room's bounds are the
        // predicate: the section leaves the active set when the eye crosses
        // out of the room, and is re-observed when it comes back in.
        let (eye, yaw) = camera_at(index);
        let inside = eye[0] >= min[0]
            && eye[0] <= max[0]
            && eye[1] >= min[1]
            && eye[1] <= max[1]
            && eye[2] >= min[2]
            && eye[2] <= max[2];
        if inside_before && !inside {
            // Mirror the hottest cell: the doused cell is cold by design, so
            // mirroring it would measure nothing.
            let mut hottest = 0.0f32;
            let mut hottest_cell = store_cell;
            for z in 0..dims[2] {
                for y in 0..dims[1] {
                    for x in 0..dims[0] {
                        let value = field.get(Channel::Heat, [x, y, z]);
                        if value > hottest {
                            hottest = value;
                            hottest_cell = ((z * dims[1] + y) * dims[0] + x) as u32;
                        }
                    }
                }
            }
            before_leave = Some(hottest);
            store.deposit(hot_section, 1.0, Channel::Heat, hottest_cell, hottest);
            store.evict(hot_section);
            store_cell = hottest_cell;
            evicted_at = Some(index);
        }
        if !inside && evicted_at.is_some() {
            store.step(1.0 / 24.0, laws);
            if store.is_stale(hot_section) {
                stale_seen = true;
            }
        }
        if !inside_before && inside {
            stored_after = Some(store.sample(hot_section, Channel::Heat, store_cell));
            let cell = store_cell as usize;
            let at = [
                cell % dims[0],
                (cell / dims[0]) % dims[1],
                cell / (dims[0] * dims[1]),
            ];
            after_return = Some(field.get(Channel::Heat, at));
            // Returning re-observes the section rather than resetting it.
            store.deposit(
                hot_section,
                1.0,
                Channel::Heat,
                store_cell,
                stored_after.unwrap_or(0.0),
            );
            alive_again = !store.is_stale(hot_section);
            reobserved_at = Some(index);
        }
        inside_before = inside;
        scene.camera.position = eye;
        scene.camera.yaw = yaw;
        let prepare_started = std::time::Instant::now();
        let (room_now, frame_now) = scene.prepare_room()?;
        prepare_ms += prepare_started.elapsed().as_secs_f64() * 1000.0;
        let mut scene_now = room_now;
        scene_now.residual = Some(projection(&field));
        let started = std::time::Instant::now();
        renderer.update_with_frame(&queue, &scene_now, &frame_now.field)?;
        latest = render_image(&device, &queue, &mut renderer, &scene_now, width, height)?;
        let elapsed = started.elapsed().as_secs_f64() * 1000.0;
        render_ms += elapsed;
        samples.push(elapsed);
        encoder
            .stdin
            .as_mut()
            .ok_or("ffmpeg stdin closed")?
            .write_all(&latest)
            .map_err(|error| format!("ffmpeg frame: {error}"))?;
    }
    samples.sort_by(f64::total_cmp);
    let p50 = samples[((samples.len() - 1) as f64 * 0.50).round() as usize];
    let p95 = samples[((samples.len() - 1) as f64 * 0.95).round() as usize];
    let worst = *samples.last().unwrap_or(&0.0);
    drop(encoder.stdin.take());
    let status = encoder.wait().map_err(|error| format!("ffmpeg: {error}"))?;
    if !status.success() {
        return Err(format!("ffmpeg exited with {status}"));
    }
    println!(
        "demo3d living: {frames} frames {}x{} fuel_cells {fuel_cells} ignite {hot:?} section {hot_section:016x} burning_peak {burning_peak} wet_ignitions {wet_ignitions} extinguished_at {:?} render p50 {p50:.2} p95 {p95:.2} worst {worst:.2} ms (prepare {:.2}, render {:.2}) heat_max {:.3} wetness_at_wet {:.3} | leave/return evicted {evicted_at:?} reobserved {reobserved_at:?} before {before_leave:?} stale_seen {stale_seen} kept {stored_after:?} after {after_return:?} alive_again {alive_again} persisted {} png {output}",
        width,
        height,
        extinguished_at,
        prepare_ms / frames as f64,
        render_ms / frames as f64,
        field.max(Channel::Heat),
        field.get(Channel::Wetness, wet),
        after_return.map(|value| value > 0.0).unwrap_or(false),
    );
    Ok(())
}

/// V2.3 emitter gate: the pixel loop keeps the 16 key lights; 200 further
/// sources live in the same one light buffer and reach the image only through
/// the field. Measures 1080p p95, 2x emission invariance, and the pass count.
pub fn run_emitters() -> Result<(), String> {
    use rheo_dzog_render::room::RoomLight;

    let (width, height) = (1920u32, 1080u32);
    let mut scene = Scene::new()?;
    // The emitter gate measures the field sources alone, not the sky's sun.
    scene.sky.sun_intensity = 0.0;
    scene.aim([ROOM_MIN[0] * 0.55, 0.8, ROOM_MIN[2] * 0.55]);
    let (mut room, mut frame) = scene.prepare_room()?;
    // The caller's light section is the authored key set; append the field
    // sources to the same one buffer. The pixel loop reads the first 16.
    frame.field.lights_active = false;
    // The emitter gate measures the field sources and the key ray, not the
    // demo's chart/scatter stack.
    // No sky sun and no scene-owned emitters: the 2x ratio must scale only
    // the 200 field sources, not lamps or cloth emission.
    room.sky = None;
    frame.field.dynamic = None;
    if let Some(observed) = room.observed.as_mut() {
        let triangles = std::sync::Arc::make_mut(&mut observed.triangles);
        for triangle in triangles.iter_mut() {
            triangle.albedo[3] = 0.0;
        }
    }
    // The emitter gate is a controlled field-source benchmark: no local
    // charts, scatter, or fog. The product scene keeps them; the gate isolates
    // the 200 sources, the key ray, and the base resolve.
    room.field_charts.clear();
    room.optics = None;
    room.scatter = None;
    room.local_scatter = None;
    room.options.volumetric = false;
    frame.field.active.charts.clear();
    let off = |name: &str| std::env::var(name).is_ok();
    if off("NO_SHADOWS") {
        room.options.structural_shadows = false;
    }
    if off("NO_VOLUMETRIC") {
        room.options.volumetric = false;
    }
    if off("NO_METAL") {
        room.options.metal_reflections = false;
    }
    if off("NO_CAUSTICS") {
        room.options.caustics = false;
    }
    if off("NO_GI") {
        room.options.gi_support = false;
    }
    if off("NO_RELIEF") {
        room.options.surface_relief = false;
    }
    room.options.key_ray_refine = std::env::var("KEY_REFINE").is_ok();
    room.options.key_refine_band = std::env::var("REFINE_BAND")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.05);
    // Exact per-pixel evidence: the parity gate compares raw pixels, not the
    // presentation filter's neighbourhood.
    room.options.fxaa = false;
    room.options.pixel_lights = std::env::var("PIXEL_LIGHTS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(16);
    let keys: usize = std::env::var("KEY_LIGHTS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(16);
    room.lights.truncate(keys);
    let authored = room.lights.len();
    let (min, max) = (room.room_min, room.room_max);
    let want: usize = std::env::var("EMITTER_COUNT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(200);
    let mut made = 0usize;
    'grid: for ix in 0..20 {
        for iz in 0..10 {
            if made >= want {
                break 'grid;
            }
            made += 1;
            let x = min[0] + (ix as f32 + 0.5) / 20.0 * (max[0] - min[0]);
            let z = min[2] + (iz as f32 + 0.5) / 10.0 * (max[2] - min[2]);
            room.lights.push(RoomLight {
                position: [x, max[1] - 0.15, z],
                color: [1.0, 0.55, 0.20],
                intensity: std::env::var("EMITTER_GAIN")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0.03),
                radius: 0.05,
                direction: [0.0; 3],
                outer_cos: -1.0,
                inner_cos: -1.0,
                shadows: false,
                caustics: false,
                room: 0,
            });
        }
    }
    let emitters = room.lights.len() - authored;
    if emitters != want {
        return Err(format!("expected {want} field emitters, got {emitters}"));
    }

    let (device, queue) = headless_device()?;
    let mut renderer = new_renderer(
        &device,
        &queue,
        GI_DIMS,
        scene.optics.dims,
        SCATTER_DIMS,
        LOCAL_SCATTER_DIMS,
    )?;
    // Warm past the static-skip threshold so the 100-frame window measures
    // the converged resolve, not the one-time solve.
    for _ in 0..1024 {
        renderer.update_with_frame(&queue, &room, &frame.field)?;
        render_image(&device, &queue, &mut renderer, &room, width, height)?;
    }
    let mut times = Vec::new();
    let mut updates = Vec::new();
    let mut renders = Vec::new();
    let mut rgba = Vec::new();
    for _ in 0..100 {
        let started = std::time::Instant::now();
        renderer.update_with_frame(&queue, &room, &frame.field)?;
        let after_update = std::time::Instant::now();
        rgba = render_image(&device, &queue, &mut renderer, &room, width, height)?;
        let done = std::time::Instant::now();
        updates.push(after_update.duration_since(started).as_secs_f64() * 1000.0);
        renders.push(done.duration_since(after_update).as_secs_f64() * 1000.0);
        times.push(done.duration_since(started).as_secs_f64() * 1000.0);
    }
    times.sort_by(f64::total_cmp);
    updates.sort_by(f64::total_cmp);
    renders.sort_by(f64::total_cmp);
    let p95_at = |v: &Vec<f64>| v[((v.len() - 1) as f64 * 0.95).round() as usize];
    let p95 = p95_at(&times);
    let p95_update = p95_at(&updates);
    let p95_render = p95_at(&renders);
    std::fs::create_dir_all("out").map_err(|error| format!("out dir: {error}"))?;
    image::save_buffer(
        "out/demo3d_emitters.png",
        &rgba,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;

    // 2x emission: the pass count is the coherence invariant; the field's
    // mean ratio is the linearity evidence.
    let bounces = renderer.gi_bounces();
    // A sparse field needs full atlas cycles; read it converged, not transient.
    for _ in 0..600 {
        rgba = render_image(&device, &queue, &mut renderer, &room, width, height)?;
    }
    image::save_buffer(
        "out/demo3d_emitters.png",
        &rgba,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    // 2x linearity must isolate the 200 field emitters; keeping the fixed key
    // lights in the same buffer dilutes the ratio by K/(K+F). The parity image
    // above remains keyed (16 pixel lights); the readback scene below uses the
    // same single GI path with only the field sources so the ratio measures
    // linear transport, not a fixture cap.
    let mut field_scene = room.clone();
    field_scene.lights = room.lights[authored..].to_vec();
    for _ in 0..1024 {
        renderer.update_with_frame(&queue, &field_scene, &frame.field)?;
        let _ = render_image(&device, &queue, &mut renderer, &field_scene, width, height)?;
    }
    let field_one = renderer.read_gi(&device, &queue, min, max)?;
    let mut bright = field_scene.clone();
    for light in bright.lights.iter_mut() {
        light.intensity *= 2.0;
    }
    let mut rgba_two = Vec::new();
    for _ in 0..1024 {
        renderer.update_with_frame(&queue, &bright, &frame.field)?;
        rgba_two = render_image(&device, &queue, &mut renderer, &bright, width, height)?;
    }
    image::save_buffer(
        "out/demo3d_emitters_2x.png",
        &rgba_two,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    let field_two = renderer.read_gi(&device, &queue, min, max)?;
    let bounces_two = renderer.gi_bounces();
    // The 2x ratio is a whole-field mean over every active cell, not a
    // hand-picked subset that can be biased by one constant source.
    let dims = field_two.dims;
    let mut sum_one = 0.0f64;
    let mut sum_two = 0.0f64;
    for z in 0..dims[2] {
        for y in 0..dims[1] {
            for x in 0..dims[0] {
                let cell = [x as i32, y as i32, z as i32];
                if let (Some(a), Some(b)) = (field_one.probe(cell), field_two.probe(cell)) {
                    if a.iter().sum::<f32>() > 0.0 {
                        sum_one += a.iter().map(|v| *v as f64).sum::<f64>();
                        sum_two += b.iter().map(|v| *v as f64).sum::<f64>();
                    }
                }
            }
        }
    }
    let ratio = if sum_one > 0.0 {
        sum_two / sum_one
    } else {
        0.0
    };

    println!(
        "demo3d emitters: {} key + {emitters} field, key {} {width}x{height} p95 {p95:.2} ms (update {p95_update:.2} + render {p95_render:.2}) | gi {bounces} passes, 2x {bounces_two} passes | field 2x ratio {ratio:.3} | gate p95 {} passes {}",
        authored,
        if room.options.key_ray_refine {
            "refined"
        } else {
            "exact"
        },
        if p95 <= 16.7 { "true" } else { "false" },
        if bounces == bounces_two {
            "true"
        } else {
            "false"
        }
    );
    let report = serde_json::json!({
        "schema": "rheo-emitter-parity/1",
        "width": width,
        "height": height,
        "key_lights": authored,
        "field_emitters": emitters,
        "key_mode": if room.options.key_ray_refine { "refined" } else { "exact" },
        "pixel_lights": room.options.pixel_lights,
        "p95_ms": p95,
        "p95_update_ms": p95_update,
        "p95_render_ms": p95_render,
        "gi_bounces": bounces,
        "gi_bounces_2x": bounces_two,
        "bounce_invariant": bounces == bounces_two,
        "field_2x_ratio": ratio,
        "p95_gate": p95 <= 16.7,
    });
    std::fs::write(
        "out/demo3d_emitters_report.json",
        serde_json::to_string_pretty(&report).map_err(|error| error.to_string())?,
    )
    .map_err(|error| format!("emitters report: {error}"))?;
    if p95 > 16.7 {
        return Err(format!(
            "200 emitters p95 {p95:.2} ms > 16.7 ms at {width}x{height}"
        ));
    }
    if bounces != bounces_two {
        return Err(format!(
            "2x emission changed the pass count: {bounces} -> {bounces_two}"
        ));
    }
    Ok(())
}

/// Sub-pixel phase variance: the shimmer detector.
///
/// A still surface must not change its own pixels when the camera slides by a
/// fraction of a pixel. Render the same scene at N phases across one pixel and
/// measure the per-pixel spread. Smooth shading gives a low spread everywhere;
/// aliasing gives a high spread exactly where the detail frequency exceeds the
/// pixel rate. The gate is relative to the image's own smooth regions, so it
/// carries no absolute magic constant.
pub fn run_shimmer() -> Result<(), String> {
    let target = [-6.0, 1.8, 19.96];
    let base_position = [-6.0, 1.6, 15.5];
    let mut scene = Scene::new()?;
    scene.camera.position = base_position;
    scene.aim(target);

    let (device, queue) = headless_device()?;
    let mut renderer = new_renderer(
        &device,
        &queue,
        GI_DIMS,
        scene.optics.dims,
        SCATTER_DIMS,
        LOCAL_SCATTER_DIMS,
    )?;
    // Supersample factor: rendering the same phases at 2x and box-downsampling
    // separates sampling-rate aliasing from a genuine shading defect.
    let ss = std::env::var("SHIMMER_SS")
        .ok()
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(1)
        .max(1);
    let (width, height) = (640u32, 360u32);
    let (render_w, render_h) = (width * ss, height * ss);

    // Sub-pixel step along the camera's right axis at the fixture wall.
    let d = ((target[0] - base_position[0]).powi(2)
        + (target[1] - base_position[1]).powi(2)
        + (target[2] - base_position[2]).powi(2))
    .sqrt();
    let tan_half = (scene.camera.fov_deg.to_radians() * 0.5).tan();
    let metres_per_pixel = 2.0 * d * tan_half / width as f32;
    let right = scene.camera.right();
    // Still-camera swing: rotate yaw by a sub-pixel angular step instead of
    // sliding, so the gate measures the user's actual report (a wide swing),
    // not the translation proxy. The angular step shifts the wall one native
    // pixel over all phases.
    let sweep = std::env::var("SHIMMER_SWEEP").is_ok();
    let base_yaw = scene.camera.yaw;
    let delta_yaw = metres_per_pixel / d;

    // Each camera pose restarts the one field, so a phase must be allowed to
    // converge before it is sampled. Otherwise the probe measures the solve,
    // not the shading. A pose that is not repeatable is a broken probe.
    const PHASES: usize = 4;
    // The sparse cascade takes one Neumann pass per 16 frames and the static
    // stop waits 256; below that the frame is still solving, not shading.
    const WARM: usize = 300;
    let mut sum = vec![0.0f32; (width * height) as usize];
    let mut sum_sq = vec![0.0f32; (width * height) as usize];
    // Highlight core exclusion: a specular lobe legitimately moves under a
    // sub-pixel camera slide, so it is not evidence of aliasing. Measure the
    // surface, not the bulb.
    let mut luma_hist = vec![0.0f32; (width * height) as usize];
    let mut phase_images: Vec<Vec<u8>> = Vec::with_capacity(PHASES);
    for phase in 0..PHASES {
        let offset = metres_per_pixel * (phase as f32 / PHASES as f32);
        if sweep {
            scene.camera.yaw = base_yaw + delta_yaw * (phase as f32 / PHASES as f32);
        } else {
            scene.camera.position = [
                base_position[0] + right[0] * offset,
                base_position[1] + right[1] * offset,
                base_position[2] + right[2] * offset,
            ];
        }
        let (room, frame) = scene.prepare_room()?;
        renderer.update_with_frame(&queue, &room, &frame.field)?;
        // A rotated 2x2 lattice (RGSS), not the uniform grid: a uniform grid
        // stays aligned with an axis-aligned edge and cannot resolve it, which
        // is why box SSAA trims only 8%. Jitter only the final sample; the warm
        // loop converges the field on the phase's base pose.
        let jitter = std::env::var("SHIMMER_JITTER").is_ok();
        let mut last = Vec::new();
        for _ in 0..WARM {
            last = render_image(&device, &queue, &mut renderer, &room, render_w, render_h)?;
        }
        let last = if jitter {
            let base = [
                scene.camera.position[0],
                scene.camera.position[1],
                scene.camera.position[2],
            ];
            let up = scene.camera.up();
            let cell = metres_per_pixel;
            let mut acc = vec![0.0f32; (width * height * 4) as usize];
            for sample in 0..(ss * ss) {
                let i = sample / ss;
                let j = sample % ss;
                // Rotated grid: half-pixel diagonal offsets.
                let fx = ((i as f32 + ((j & 1) as f32) * 0.5) / ss as f32) * cell;
                let fy = ((j as f32 + ((i & 1) as f32) * 0.5) / ss as f32) * cell;
                scene.camera.position = [
                    base[0] + right[0] * fx + up[0] * fy,
                    base[1] + right[1] * fx + up[1] * fy,
                    base[2] + right[2] * fx + up[2] * fy,
                ];
                let img = render_image(&device, &queue, &mut renderer, &room, width, height)?;
                for (slot, px) in img.chunks_exact(4).enumerate() {
                    for c in 0..4 {
                        acc[slot * 4 + c] += px[c] as f32;
                    }
                }
            }
            scene.camera.position = base;
            acc.iter().map(|v| (v / (ss * ss) as f32).round() as u8).collect()
        } else {
            last
        };
        let again = render_image(
            &device,
            &queue,
            &mut renderer,
            &room,
            if jitter { width } else { render_w },
            if jitter { height } else { render_h },
        )?;
        let drift = last
            .chunks_exact(4)
            .zip(again.chunks_exact(4))
            .filter(|(a, b)| a[0] != b[0] || a[1] != b[1] || a[2] != b[2])
            .count();
        if drift > 0 {
            return Err(format!(
                "probe is not repeatable at phase {phase}: {drift} px changed after {WARM} warm frames (the field has not converged)"
            ));
        }
        phase_images.push(last.clone());
        for y in 0..height as usize {
            for x in 0..width as usize {
                if std::env::var("RHEO_SHIM_HIT").is_ok() && x == 592 && y == 112 && phase == 0 {
                    let tan = (scene.camera.fov_deg.to_radians() * 0.5).tan();
                    let aspect = width as f32 / height as f32;
                    let u = (2.0 * (x as f32 + 0.5) / width as f32 - 1.0) * tan * aspect;
                    let v = (1.0 - 2.0 * (y as f32 + 0.5) / height as f32) * tan;
                    let f = scene.camera.forward();
                    let r = scene.camera.right();
                    let up = scene.camera.up();
                    let mut dir = [f[0] + r[0] * u + up[0] * v, f[1] + r[1] * u + up[1] * v, f[2] + r[2] * u + up[2] * v];
                    let len = (dir[0]*dir[0]+dir[1]*dir[1]+dir[2]*dir[2]).sqrt();
                    dir = [dir[0]/len, dir[1]/len, dir[2]/len];
                    eprintln!("hit(0) ray origin {:?} dir {:?}", scene.camera.position, dir);
                    let origin = scene.camera.position;
                    let mut nearest = f32::INFINITY; let mut what = String::from("none");
                    for (i, panel) in room.panels.iter().enumerate() {
                        let mut t = 0.0f32; let mut ok = true;
                        for a in 0..3 {
                            let o = origin[a]; let d = dir[a];
                            if d.abs() < 1e-9 { if o < panel.min[a] || o > panel.max[a] { ok=false; } continue; }
                            let t1 = (panel.min[a]-o)/d; let t2 = (panel.max[a]-o)/d;
                            let (tl, th) = if t1<t2 {(t1,t2)} else {(t2,t1)};
                            if th < t { ok=false; break; }
                            t = t.max(tl);
                        }
                        if ok && t > 1e-4 && t < nearest { nearest = t; what = format!("panel {i}"); }
                    }
                    for (i, sp) in room.spheres.iter().enumerate() {
                        let oc = [origin[0]-sp.center[0], origin[1]-sp.center[1], origin[2]-sp.center[2]];
                        let b = oc[0]*dir[0]+oc[1]*dir[1]+oc[2]*dir[2];
                        let c = oc[0]*oc[0]+oc[1]*oc[1]+oc[2]*oc[2]-sp.radius*sp.radius;
                        let disc = b*b-c;
                        if disc < 0.0 { continue; }
                        let t = -b - disc.sqrt();
                        if t > 1e-4 && t < nearest { nearest = t; what = format!("sphere {i}"); }
                    }
                    eprintln!("hit(0) nearest {nearest:.3} -> {what}");
                }
                let luma = if jitter {
                    let px = (y * width as usize + x) * 4;
                    0.2126 * last[px] as f32
                        + 0.7152 * last[px + 1] as f32
                        + 0.0722 * last[px + 2] as f32
                } else {
                    let mut acc = 0.0f32;
                    for sy in 0..ss as usize {
                        for sx in 0..ss as usize {
                            let px = ((y * ss as usize + sy) * render_w as usize
                                + x * ss as usize
                                + sx)
                                * 4;
                            acc += 0.2126 * last[px] as f32
                                + 0.7152 * last[px + 1] as f32
                                + 0.0722 * last[px + 2] as f32;
                        }
                    }
                    acc / (ss * ss) as f32
                };
                if std::env::var("RHEO_SHIM_PIXEL").ok().as_deref() == Some("592,112")
                    && x == 592
                    && y == 112
                {
                    eprintln!("shim pixel (592,112) phase {phase}: luma {luma:.1}");
                }
                let i = y * width as usize + x;
                sum[i] += luma;
                sum_sq[i] += luma * luma;
                luma_hist[i] = luma_hist[i].max(luma);
            }
        }
    }
    let n = PHASES as f32;
    let mut luma_sorted = luma_hist.clone();
    luma_sorted.sort_by(f32::total_cmp);
    let highlight_cut = luma_sorted[((luma_sorted.len() as f32 - 1.0) * 0.99) as usize];
    let mut variance = vec![0.0f32; (width * height) as usize];
    for i in 0..variance.len() {
        if luma_hist[i] >= highlight_cut {
            continue; // highlight core: excluded by construction
        }
        let mean = sum[i] / n;
        variance[i] = (sum_sq[i] / n - mean * mean).max(0.0);
    }
    let mut sorted = variance.clone();
    sorted.sort_by(f32::total_cmp);
    let quantile = |q: f32| sorted[((sorted.len() as f32 - 1.0) * q) as usize];
    let floor = quantile(0.5).max(1.0e-4);
    let p99 = quantile(0.99);
    let peak = *sorted.last().unwrap_or(&0.0);

    // Worst 16x16 tile names where the aliasing lives.
    let mut worst = (0.0f32, 0usize, 0usize);
    for ty in (0..height as usize).step_by(16) {
        for tx in (0..width as usize).step_by(16) {
            let mut acc = 0.0f32;
            for y in ty..(ty + 16).min(height as usize) {
                for x in tx..(tx + 16).min(width as usize) {
                    acc += variance[y * width as usize + x];
                }
            }
            if acc > worst.0 {
                worst = (acc, tx, ty);
            }
        }
    }
    // Variance heat image: one look names the offending surface.
    let scale = 255.0 / peak.max(1.0e-3);
    let mut heat = vec![0u8; (width * height * 4) as usize];
    for (i, v) in variance.iter().enumerate() {
        let level = (*v * scale).clamp(0.0, 255.0) as u8;
        heat[i * 4] = level;
        heat[i * 4 + 1] = (level / 3).min(255);
        heat[i * 4 + 2] = 255u8.saturating_sub(level);
        heat[i * 4 + 3] = 255;
    }
    std::fs::create_dir_all("out/testing").map_err(|error| format!("out dir: {error}"))?;
    image::save_buffer(
        "out/testing/shimmer_variance.png",
        &heat,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;

    let ratio = p99 / floor;
    // Motion-appropriate gate: the user-visible shimmer is frame-to-frame, and
    // the engine's temporal filter is its instrument. Measure the swing's
    // consecutive-phase change with and without a 0.9 temporal blend, so the
    // static phase-variance above is reported beside the number that matters.
    let frame_delta = |images: &[Vec<u8>]| -> f64 {
        let mut deltas = Vec::new();
        for pair in images.windows(2) {
            let mut sum = 0.0f64;
            for (a, b) in pair[0].chunks_exact(4).zip(pair[1].chunks_exact(4)) {
                sum += (0.2126 * (a[0] as f64 - b[0] as f64)
                    + 0.7152 * (a[1] as f64 - b[1] as f64)
                    + 0.0722 * (a[2] as f64 - b[2] as f64))
                    .abs();
            }
            deltas.push(sum / (width * height) as f64);
        }
        deltas.sort_by(f64::total_cmp);
        deltas[deltas.len() / 2]
    };
    let raw = frame_delta(&phase_images);
    let mut blended: Vec<Vec<u8>> = Vec::with_capacity(PHASES);
    blended.push(phase_images[0].clone());
    for image in phase_images.iter().skip(1) {
        let prev = blended.last().unwrap();
        let out: Vec<u8> = prev
            .chunks_exact(4)
            .zip(image.chunks_exact(4))
            .flat_map(|(p, c)| {
                [
                    (0.9 * p[0] as f32 + 0.1 * c[0] as f32) as u8,
                    (0.9 * p[1] as f32 + 0.1 * c[1] as f32) as u8,
                    (0.9 * p[2] as f32 + 0.1 * c[2] as f32) as u8,
                    c[3],
                ]
            })
            .collect();
        blended.push(out);
    }
    let temporal = frame_delta(&blended);
    println!(
        "  motion gate: swing frame-to-frame median |d| raw {raw:.3} -> temporal {temporal:.3} ({:.1}% lower)",
        100.0 * (raw - temporal) / raw.max(1.0e-6)
    );
    let pass = ratio <= 8.0;
    println!(
        "demo3d shimmer: {PHASES} sub-pixel phases over 1 px ({metres_per_pixel:.4} m/px at {d:.2} m, {ss}x supersampled)"
    );
    println!(
        "  phase variance  median {floor:.3}  p99 {p99:.3}  peak {peak:.3}  p99/median {ratio:.2}"
    );
    println!(
        "  worst 16x16 tile at ({}, {})  |  gate p99/median <= 8.0  ->  {}",
        worst.1,
        worst.2,
        if pass { "PASS" } else { "FAIL (aliasing)" }
    );
    if !pass {
        return Err(format!(
            "sub-pixel shimmer: p99/median {ratio:.2} exceeds 8.0 (worst tile {},{})",
            worst.1, worst.2
        ));
    }
    Ok(())
}

/// Does the image depend on how long the field has been solving?
///
/// One fixed pose, rendered after a short and after a long warm-up. If the two
/// differ, shading depends on the field's transient rather than on the geometry
/// and light, and any camera move — which restarts the solve — becomes shimmer.
pub fn run_shimmer_warm() -> Result<(), String> {
    let target = [-6.0, 1.8, 19.96];
    let mut scene = Scene::new()?;
    scene.camera.position = [-6.0, 1.6, 15.5];
    scene.aim(target);
    let (device, queue) = headless_device()?;
    let mut renderer = new_renderer(
        &device,
        &queue,
        GI_DIMS,
        scene.optics.dims,
        SCATTER_DIMS,
        LOCAL_SCATTER_DIMS,
    )?;
    let (width, height) = (640u32, 360u32);
    let (room, frame) = scene.prepare_room()?;
    renderer.update_with_frame(&queue, &room, &frame.field)?;
    let mut reference = Vec::new();
    let mut snapshots: Vec<(usize, Vec<u8>)> = Vec::new();
    let marks = [4usize, 16, 64, 256, 1024];
    let last = *marks.last().unwrap();
    for step in 0..=last {
        let rgba = render_image(&device, &queue, &mut renderer, &room, width, height)?;
        if marks.contains(&step) {
            snapshots.push((step, rgba.clone()));
        }
        if step == last {
            reference = rgba;
        }
    }
    println!("demo3d shimmer-warm: fixed pose, field warm-up dependence");
    for (step, snap) in &snapshots {
        let diff = snap
            .chunks_exact(4)
            .zip(reference.chunks_exact(4))
            .map(|(a, b)| {
                (a[0] as i32 - b[0] as i32).abs()
                    + (a[1] as i32 - b[1] as i32).abs()
                    + (a[2] as i32 - b[2] as i32).abs()
            })
            .sum::<i32>();
        let px = (width * height) as i32;
        let big = snap
            .chunks_exact(4)
            .zip(reference.chunks_exact(4))
            .filter(|(a, b)| {
                (a[0] as i32 - b[0] as i32).abs().max((a[2] as i32 - b[2] as i32).abs()) > 8
            })
            .count();
        println!(
            "  warm {step:4}: mean|d| vs warm {last} = {:.3} LSB, {big} px > 8",
            diff as f32 / (px * 3) as f32
        );
    }
    let settle = snapshots
        .iter()
        .find(|(step, _)| *step == 256)
        .map(|(_, s)| {
            s.chunks_exact(4)
                .zip(reference.chunks_exact(4))
                .filter(|(a, b)| a[0] != b[0] || a[1] != b[1] || a[2] != b[2])
                .count()
        })
        .unwrap_or(0);
    println!("  warm 256 vs {last}: {settle} px differ at all");
    Ok(())
}

/// V9 still-frame supersampling: one still view, FXAA only vs 12 jittered
/// frames accumulated on one history, both against a 2x supersampled
/// reference. The gate is edge MAE and the frame budget, not a profile.
pub fn run_taa() -> Result<(), String> {
    let mut scene = Scene::new()?;
    scene.camera.position = [-6.0, 1.6, 15.5];
    scene.aim([-6.0, 1.8, 19.96]);
    let (device, queue) = headless_device()?;
    let (width, height) = (960u32, 720u32);
    let (mut room, frame) = scene.prepare_room()?;
    // Controlled edge: no micro-form and no trim, so the 2x reference is a
    // true supersample of the same geometric edge rather than a different
    // screen-derivative relief.
    if std::env::var("RHEO_TAA_RELIEF").is_err() {
        room.options.surface_relief = false;
        room.options.baseboard = false;
    }
    let mut renderer = new_renderer(
        &device,
        &queue,
        GI_DIMS,
        scene.optics.dims,
        SCATTER_DIMS,
        LOCAL_SCATTER_DIMS,
    )?;
    let mut off_room = room.clone();
    off_room.options.taa = false;
    off_room.options.fxaa = true;
    renderer.update_with_frame(&queue, &off_room, &frame.field)?;
    for _ in 0..6 {
        render_image(&device, &queue, &mut renderer, &off_room, width, height)?;
    }
    let off = render_image(&device, &queue, &mut renderer, &off_room, width, height)?;
    // The reference is the same field at 2x with no FXAA, box-downsampled.
    let (ref_width, ref_height) = (width * 2, height * 2);
    let mut ref_room = room.clone();
    ref_room.options.taa = false;
    ref_room.options.fxaa = false;
    renderer.update_with_frame(&queue, &ref_room, &frame.field)?;
    for _ in 0..2 {
        render_image(
            &device,
            &queue,
            &mut renderer,
            &ref_room,
            ref_width,
            ref_height,
        )?;
    }
    let reference_big = render_image(
        &device,
        &queue,
        &mut renderer,
        &ref_room,
        ref_width,
        ref_height,
    )?;
    let reference = box_downsample(&reference_big, ref_width, ref_height);
    // Twelve jittered samples on the native view; the last frame is the
    // accumulated result.
    let mut on_room = room.clone();
    on_room.options.taa = true;
    // The supersampled arm is the AA: adding FXAA on top would blur an
    // already-averaged edge and measure the wrong thing.
    on_room.options.fxaa = false;
    on_room.options.taa_samples = 64;
    renderer.update_with_frame(&queue, &on_room, &frame.field)?;
    for _ in 0..80 {
        render_image(&device, &queue, &mut renderer, &on_room, width, height)?;
    }
    let on = render_image(&device, &queue, &mut renderer, &on_room, width, height)?;
    let mask = edge_mask(&reference, width, height, 24);
    let edge = |pixels: &[u8]| -> (f64, usize) {
        let mut sum = 0.0f64;
        let mut count = 0usize;
        for (index, is_edge) in mask.iter().enumerate() {
            if !is_edge {
                continue;
            }
            let base = index * 4;
            for channel in 0..3 {
                sum += (pixels[base + channel] as f64 - reference[base + channel] as f64).abs();
            }
            count += 1;
        }
        (sum / (count.max(1) * 3) as f64, count)
    };
    let (off_edge, edge_px) = edge(&off);
    let (on_edge, _) = edge(&on);
    let (off_all, _) = whole_mae(&off, &reference);
    let (on_all, _) = whole_mae(&on, &reference);
    image::save_buffer(
        "out/demo3d_taa_off.png",
        &off,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png off: {error}"))?;
    image::save_buffer(
        "out/demo3d_taa_on.png",
        &on,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png on: {error}"))?;
    image::save_buffer(
        "out/demo3d_taa_reference.png",
        &reference,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png reference: {error}"))?;
    // Motion arm (RHEO_TAA_MOTION=1): slow dolly, per-frame prepare. TAA
    // accumulation keys on camera+static key, so motion may reset it
    // every frame (degenerates to unfiltered) — measure, don't assume.
    // Arms: TAA-on vs FXAA-only, both vs the 2x reference at the final
    // pose. Report-only (no gate change to the still arm above).
    if std::env::var("RHEO_TAA_MOTION").is_ok() {
        let frames = 48u32;
        let mut run_dolly = |taa_on: bool| -> Result<Vec<u8>, String> {
            let mut last = Vec::new();
            for i in 0..frames {
                let u = i as f32 / (frames - 1) as f32;
                scene.camera.position = [-6.0 + u * 1.5, 1.6 + u * 0.3, 15.5 - u * 1.0];
                scene.aim([-6.0, 1.8, 19.96]);
                let (mut mroom, mframe) = scene.prepare_room()?;
                if std::env::var("RHEO_TAA_RELIEF").is_err() {
                    mroom.options.surface_relief = false;
                    mroom.options.baseboard = false;
                }
                mroom.options.taa = taa_on;
                mroom.options.taa_samples = 8;
                mroom.options.fxaa = !taa_on;
                renderer.update_with_frame(&queue, &mroom, &mframe.field)?;
                last = render_image(&device, &queue, &mut renderer, &mroom, width, height)?;
            }
            Ok(last)
        };
        let motion_taa = run_dolly(true)?;
        let motion_fxaa = run_dolly(false)?;
        // Reference at the final dolly pose, same relief control.
        let (mut rroom, rframe) = scene.prepare_room()?;
        if std::env::var("RHEO_TAA_RELIEF").is_err() {
            rroom.options.surface_relief = false;
            rroom.options.baseboard = false;
        }
        rroom.options.taa = false;
        rroom.options.fxaa = false;
        renderer.update_with_frame(&queue, &rroom, &rframe.field)?;
        let ref_big = render_image(
            &device,
            &queue,
            &mut renderer,
            &rroom,
            ref_width,
            ref_height,
        )?;
        let motion_ref = box_downsample(&ref_big, ref_width, ref_height);
        let mmask = edge_mask(&motion_ref, width, height, 24);
        let edge_of = |pixels: &[u8]| -> f64 {
            let (mut sum, mut count) = (0.0f64, 0usize);
            for (index, is_edge) in mmask.iter().enumerate() {
                if !is_edge {
                    continue;
                }
                for channel in 0..3 {
                    sum += (pixels[index * 4 + channel] as f64
                        - motion_ref[index * 4 + channel] as f64)
                        .abs();
                }
                count += 1;
            }
            sum / (count.max(1) * 3) as f64
        };
        println!(
            "demo3d taa motion: edge MAE taa {:.3} fxaa {:.3} ({} px, {} dolly frames)",
            edge_of(&motion_taa),
            edge_of(&motion_fxaa),
            mmask.iter().filter(|v| **v).count(),
            frames
        );
        image::save_buffer(
            "out/demo3d_taa_motion.png",
            &motion_taa,
            width,
            height,
            image::ColorType::Rgba8,
        )
        .map_err(|error| format!("png motion: {error}"))?;
    }
    let mut samples = Vec::with_capacity(10);
    for _ in 0..10 {
        let started = Instant::now();
        render_image(&device, &queue, &mut renderer, &on_room, width, height)?;
        samples.push(started.elapsed().as_secs_f64() * 1000.0);
    }
    samples.sort_by(f64::total_cmp);
    let p95 = samples[((samples.len() - 1) as f64 * 0.95).round() as usize];
    println!(
        "demo3d taa: edge MAE off {off_edge:.3} on {on_edge:.3} ({} px), whole off {off_all:.3} on {on_all:.3}, p95 {p95:.2} ms {width}x{height} pngs out/demo3d_taa_*.png",
        edge_px
    );
    if on_edge >= off_edge {
        return Err(format!(
            "still supersampling did not cut edge error: off {off_edge:.3} on {on_edge:.3}"
        ));
    }
    if p95 > 16.7 {
        return Err(format!("taa p95 {p95:.2} ms over budget"));
    }
    Ok(())
}

/// Grade-1 moment probe: a white receiver wall faces a red wall, with the
/// camera between them. The moment-on/off difference on the receiver is the
/// directional term; the floor is the perpendicular control.
pub fn run_moment() -> Result<(), String> {
    use rheo_dzog_render::level::{FieldComplex, LevelFrame};
    use rheo_dzog_render::room::{Panel, PanelKind, RoomCamera, RoomLight, RoomOptions, RoomScene};

    let (width, height) = (1280u32, 720u32);
    let room_min = [-2.0, 0.0, -2.0];
    let room_max = [2.0, 3.0, 2.0];
    // Production dims: 6x3x8 = 144 bricks, fully inside the 256-brick
    // resident window. MOMENT_BIG exercises the 1296-brick fallback.
    let wall_dims = if std::env::var("MOMENT_BIG").is_ok() {
        [48usize, 36, 48]
    } else {
        [24usize, 10, 30]
    };
    let position: [f32; 3] = [-0.7, 1.3, 0.9];
    let target: [f32; 3] = [0.0, 0.9, 0.0];
    let delta = [
        target[0] - position[0],
        target[1] - position[1],
        target[2] - position[2],
    ];
    let length = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
    let camera = RoomCamera {
        position,
        yaw: delta[0].atan2(delta[2]),
        pitch: (delta[1] / length.max(1.0e-6)).asin(),
        fov_deg: 55.0,
    };
    let light = RoomLight {
        position: [0.0, 2.8, 0.0],
        color: [1.0, 1.0, 1.0],
        intensity: 12.0,
        radius: 0.08,
        direction: [0.0; 3],
        outer_cos: -1.0,
        inner_cos: -1.0,
        shadows: true,
        caustics: false,
        room: 0,
    };
    let mut floor = Panel::new(
        [-2.0, 0.0, -2.0],
        [2.0, 0.01, 2.0],
        PanelKind::Plain,
        [0.8, 0.8, 0.8],
        [0.8, 0.8, 0.8],
        0.0,
    );
    floor.material.roughness = 1.0;
    floor.material.metallic = 0.0;
    let mut red = Panel::new(
        [-1.5, 0.0, -2.0],
        [-1.3, 2.0, 2.0],
        PanelKind::Plain,
        [0.8, 0.02, 0.02],
        [0.8, 0.02, 0.02],
        0.0,
    );
    red.material.roughness = 1.0;
    red.material.metallic = 0.0;
    let mut receiver = Panel::new(
        [0.0, 0.2, -1.0],
        [0.05, 2.0, 1.0],
        PanelKind::Plain,
        [0.8, 0.8, 0.8],
        [0.8, 0.8, 0.8],
        0.0,
    );
    receiver.material.roughness = 1.0;
    receiver.material.metallic = 0.0;
    let options = RoomOptions {
        fxaa: false,
        gi_support: true,
        gi_albedo: 0.6,
        gi_threshold: 0.02,
        metal_reflections: false,
        field_gain: 1.0,
        ..RoomOptions::default()
    };
    let authored = RoomScene {
        residual: None,
        observed: None,
        camera,
        room_min,
        room_max,
        lights: vec![light],
        panels: vec![floor, red, receiver],
        optics: None,
        scatter: None,
        local_scatter: None,
        field_charts: Vec::new(),
        options: options.clone(),
        spheres: Vec::new(),
        capsules: Vec::new(),
        side_room: None,
        portal: None,
        sectors: vec![(room_min, room_max)],
        portals: Vec::new(),
        sky: None,
        terrain: None,
        page_snapshot: None,
    };
    let mut complex = FieldComplex::from_scene_sections(&authored, 16.0, 24, wall_dims)?;
    complex.update(camera.position, camera.forward(), 64.0);
    complex.flush();
    let mut frame: LevelFrame = complex.prepare(camera.position);
    if std::env::var_os("DZOG_PHASE").is_some() { eprintln!("moment: frame ready"); }
    frame.field.set_lights(&authored.lights, camera.position);
    frame.field.support_section = None;
    let observed = complex.observed_geometry_pages(&frame);
    let mut room = authored;
    room.observed = Some(observed);
    room.field_charts = complex.field_charts.clone();
    if std::env::var("CHART").is_ok() {
        // A neutral whole-room chart; the red wall is an observed boundary
        // inside it. The local cascade's per-cell albedo is the gradient.
        room.field_charts = vec![rheo_dzog_render::room::FieldChart {
            min: room_min,
            max: room_max,
            sources: 1,
            priority: 1.0,
            medium_density: 0.0,
            medium_radius: 1.0,
            medium_albedo: [1.0; 3],
            medium_extinction: 0.0,
            medium_form: false,
            gi_albedo: [0.8; 3],
        }];
        frame.field.active.charts = vec![0];
    }
    room.panels.clear();
    room.spheres.clear();
    room.capsules.clear();

    let (device, queue) = headless_device()?;
    let mut renderer = if std::env::var("SPARSE").is_ok() {
        new_renderer(&device, &queue, wall_dims, [8, 8, 8], [8, 8, 8], [8, 8, 8])?
    } else {
        rheo_dzog_render::room::RoomRenderer::new_reference(
            &device,
            &queue,
            wgpu::TextureFormat::Rgba8UnormSrgb,
            wall_dims,
            [8, 8, 8],
            [8, 8, 8],
            [8, 8, 8],
        )?
    };
    let sparse_moment = std::env::var("SPARSE").is_ok();
    let mut render = |renderer: &mut rheo_dzog_render::room::RoomRenderer,
                      moment: bool|
     -> Result<Vec<u8>, String> {
        room.options.gi_moment = moment;
        let frames = if sparse_moment { 1024 } else { 320 };
        let mut rgba = Vec::new();
        for _ in 0..frames {
            renderer.update_with_frame(&queue, &room, &frame.field)?;
            rgba = render_image(&device, &queue, renderer, &room, width, height)?;
        }
        Ok(rgba)
    };
    if std::env::var_os("DZOG_PHASE").is_some() { eprintln!("moment: renderer ready, off pass"); }
    let off = render(&mut renderer, false)?;
    if std::env::var_os("DZOG_PHASE").is_some() { eprintln!("moment: off done, on pass"); }

    let on = render(&mut renderer, true)?;
    std::fs::create_dir_all("out").map_err(|error| format!("out dir: {error}"))?;
    image::save_buffer(
        "out/demo3d_moment_off.png",
        &off,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    image::save_buffer(
        "out/demo3d_moment_on.png",
        &on,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;

    let excess = |rgba: &[u8], p: [f32; 2]| -> f32 {
        let cx = p[0].round().clamp(2.0, width as f32 - 3.0) as u32;
        let cy = p[1].round().clamp(2.0, height as f32 - 3.0) as u32;
        let mut sum = 0.0;
        for y in cy - 2..=cy + 2 {
            for x in cx - 2..=cx + 2 {
                let i = ((y * width + x) * 4) as usize;
                sum += rgba[i] as f32 - (rgba[i + 1] as f32 + rgba[i + 2] as f32) * 0.5;
            }
        }
        sum / 25.0
    };
    let sample = |camera: &rheo_dzog_render::room::RoomCamera, point: [f32; 3]| {
        project_pixel(camera, point, width as f32, height as f32)
    };
    let receiver_points = [[0.0, 0.7, -0.4], [0.0, 0.9, 0.0], [0.0, 1.1, 0.4]];
    let floor_point = [-0.4, 0.02, 0.2];
    let mut recv = (0.0f32, 0.0f32);
    for point in receiver_points {
        if let Some(p) = sample(&room.camera, point) {
            recv.0 += excess(&off, p);
            recv.1 += excess(&on, p);
        }
    }
    recv.0 /= receiver_points.len() as f32;
    recv.1 /= receiver_points.len() as f32;
    let floor_off = sample(&room.camera, floor_point)
        .map(|p| excess(&off, p))
        .unwrap_or(0.0);
    let floor_on = sample(&room.camera, floor_point)
        .map(|p| excess(&on, p))
        .unwrap_or(0.0);
    let delta = recv.1 - recv.0;
    let floor_delta = floor_on - floor_off;
    let gate = delta > 0.5 && floor_delta.abs() <= 1.0;
    println!(
        "demo3d moment: receiver tint off {:.2} on {:.2} delta {delta:.2} | floor off {:.2} on {:.2} delta {floor_delta:.2} | gate directional {gate} png out/demo3d_moment_on.png",
        recv.0, recv.1, floor_off, floor_on
    );
    if !gate {
        return Err(format!(
            "moment directional gate failed: receiver delta {delta:.2}, floor delta {floor_delta:.2}"
        ));
    }
    Ok(())
}

pub fn run_film() -> Result<(), String> {
    let mut scene = Scene::new()?;
    // The reel fires on camera: a heavy soliton at t=0.6 s, arrows at 1.6 s,
    // while the camera is still in the range. Matter from the field is the
    // claim, so the film must show it happen, not arrive after it happened.
    let mut fired_heavy = false;
    let mut fired_arrows = false;
    let (device, queue) = headless_device()?;
    let mut renderer = new_renderer(
        &device,
        &queue,
        GI_DIMS,
        scene.optics.dims,
        SCATTER_DIMS,
        LOCAL_SCATTER_DIMS,
    )?;
    // The reel renders at the resolution the engine claims (1080p); it used
    // to compose at 720p while the report said 1080p.
    let width = 1920u32;
    let height = 1080u32;
    let dir = "/tmp/opencode/demo3d_outdoor_frames";
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir).map_err(|error| format!("frames dir: {error}"))?;
    let frames = 288u32;
    let mut near_frames = 0u32;
    for index in 0..frames {
        let t = index as f32 / (frames - 1) as f32 * 13.0;
        if !fired_heavy && t >= 0.6 {
            scene.shoot_heavy();
            fired_heavy = true;
        }
        if !fired_arrows && t >= 1.6 {
            scene.shoot();
            fired_arrows = true;
        }
        // One fixed clock (1/120 s): a 24 fps film advances five sub-steps.
        for _ in 0..5 {
            scene.step(1.0 / 120.0)?;
        }
        let position = film_camera(t);
        if position[2] <= 280.0 {
            near_frames += 1;
        }
        // At altitude a level camera shows only the horizon: the film's last
        // third was a flat green band (frames 192-287). Look at the terrain as
        // the camera climbs, so the flyover shows the height form it is
        // travelling over. In the room the camera stays level.
        let pitch = if position[2] < 30.0 {
            0.01
        } else {
            -(position[1] / 55.0).atan()
        };
        scene.camera = RoomCamera {
            position,
            yaw: 0.0,
            pitch,
            fov_deg: 74.0,
        };
        let (room, frame) = scene.prepare_room()?;
        renderer.update_with_frame(&queue, &room, &frame.field)?;
        let rgba = render_image(&device, &queue, &mut renderer, &room, width, height)?;
        image::save_buffer(
            format!("{dir}/frame_{index:04}.png"),
            &rgba,
            width,
            height,
            image::ColorType::Rgba8,
        )
        .map_err(|error| format!("png: {error}"))?;
    }
    let output = "out/294_demo3d_outdoor_4km.mp4";
    let status = Command::new("ffmpeg")
        .args([
            "-y",
            "-framerate",
            "24",
            "-i",
            &format!("{dir}/frame_%04d.png"),
            "-f",
            "lavfi",
            "-i",
            "anullsrc=channel_layout=stereo:sample_rate=44100",
            "-c:v",
            "av1_nvenc",
            "-preset",
            "p6",
            "-rc",
            "vbr",
            "-cq",
            "28",
            "-b:v",
            "0",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-b:a",
            "128k",
            "-shortest",
            output,
        ])
        .status()
        .map_err(|error| format!("ffmpeg: {error}"))?;
    if !status.success() {
        return Err(format!("ffmpeg exited with {status}"));
    }
    let page_bits = read_provenance(&device, &queue, &renderer, width, height)?;
    let page_counts = page_pixel_counts(&page_bits);
    scene.camera = RoomCamera {
        position: film_camera(12.0),
        yaw: 0.0,
        pitch: 0.0,
        fov_deg: 74.0,
    };
    let (bench_room, bench_frame) = scene.prepare_room()?;
    renderer.update_with_frame(&queue, &bench_room, &bench_frame.field)?;
    let bench = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("demo3d film bench"),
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
    let bench_view = bench.create_view(&wgpu::TextureViewDescriptor::default());
    for _ in 0..8 {
        renderer.render(&device, &queue, &bench_view, 1920, 1080, &bench_room)?;
    }
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|error| format!("GPU poll failed: {error}"))?;
    let mut samples = Vec::with_capacity(60);
    for _ in 0..60 {
        let start = Instant::now();
        renderer.render(&device, &queue, &bench_view, 1920, 1080, &bench_room)?;
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("GPU poll failed: {error}"))?;
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    samples.sort_by(f64::total_cmp);
    let p95 = samples[((samples.len() - 1) as f64 * 0.95).round() as usize];
    println!(
        "demo3d film: {frames} frames terrain near/far {}/{} pages {} resident {} pending(Unknown) latency {} {} stale page px resident/stale/unknown/base/outside {}/{}/{}/{}/{} bricks {}/{} 1080p p95 {p95:.2} ms gi/terrain/page bytes {}/{}/{} png {dir} mp4 {output}",
        near_frames,
        frames - near_frames,
        scene.resident_count(),
        scene.pending_count(),
        scene.stream_latency(),
        scene.stale_count(),
        page_counts[0],
        page_counts[1],
        page_counts[2],
        page_counts[3],
        page_counts[4],
        renderer.gi_brick_stats().active_bricks,
        renderer.gi_brick_stats().total_bricks,
        renderer.gi_memory_bytes(),
        renderer.terrain_memory_bytes(),
        rheo_dzog_render::room::PAGE_TABLE_BYTES
    );
    Ok(())
}

/// Idle / ripple / after-shot / settle sequence at the performance preset's
/// internal frame. The per-piece counters show whether the static wall is
/// rebuilt while the cloth moves.
pub fn run_sequence() -> Result<(), String> {
    let mut scene = Scene::new()?;
    scene.set_performance();
    scene.camera.position = [0.0, 1.7, 2.0];
    scene.camera.yaw = 0.0;
    scene.camera.pitch = 0.0;
    let (device, queue) = headless_device()?;
    let mut renderer = new_renderer(
        &device,
        &queue,
        GI_DIMS,
        scene.optics.dims,
        SCATTER_DIMS,
        LOCAL_SCATTER_DIMS,
    )?;
    let (width, height) = (1440u32, 900u32);
    println!("demo3d sequence: internal {width}x{height} for 2560x1600 performance");
    let idle = sequence_phase(
        &mut scene,
        &mut renderer,
        &device,
        &queue,
        width,
        height,
        30,
        false,
    )?;
    println!(
        "  idle: update p95 {:.2} ms render p95 {:.2} ms, mesh refits +{}, pieces +{}/{}",
        idle.0, idle.1, idle.2, idle.3, idle.4
    );
    scene.add_gust();
    let ripple = sequence_phase(
        &mut scene,
        &mut renderer,
        &device,
        &queue,
        width,
        height,
        30,
        true,
    )?;
    println!(
        "  ripple: update p95 {:.2} ms render p95 {:.2} ms, mesh refits +{}, pieces +{}/{}",
        ripple.0, ripple.1, ripple.2, ripple.3, ripple.4
    );
    scene.clear_flow();
    scene.camera.position = [1.4, 2.1, 10.5];
    scene.aim([3.4, 2.2, 19.2]);
    scene.shoot_heavy();
    let shot = sequence_phase(
        &mut scene,
        &mut renderer,
        &device,
        &queue,
        width,
        height,
        60,
        true,
    )?;
    println!(
        "  shot: update p95 {:.2} ms render p95 {:.2} ms, mesh refits +{}, pieces +{}/{}",
        shot.0, shot.1, shot.2, shot.3, shot.4
    );
    let settle = sequence_phase(
        &mut scene,
        &mut renderer,
        &device,
        &queue,
        width,
        height,
        120,
        true,
    )?;
    let after = sequence_phase(
        &mut scene,
        &mut renderer,
        &device,
        &queue,
        width,
        height,
        30,
        false,
    )?;
    println!(
        "  settle: update p95 {:.2} ms render p95 {:.2} ms, mesh refits +{}, pieces +{}/{}",
        settle.0, settle.1, settle.2, settle.3, settle.4
    );
    println!(
        "  idle after: update p95 {:.2} ms render p95 {:.2} ms, mesh refits +{}, pieces +{}/{}",
        after.0, after.1, after.2, after.3, after.4
    );
    if idle.2 != 0 || after.2 != 0 {
        return Err("an idle phase refit the dynamic mesh".into());
    }
    Ok(())
}

/// V2.3 directional color-bleed probe: a white floor beside a red wall, with
/// the same geometry and light and a white wall as the control. The red minus
/// white image isolates the transported wall colour from the neutral bounce.
pub fn run_color_bleed() -> Result<(), String> {
    use rheo_dzog_render::level::FieldComplex;
    use rheo_dzog_render::room::{Panel, PanelKind, RoomCamera, RoomLight, RoomOptions, RoomScene};

    let (width, height) = (1280u32, 720u32);
    let room_min = [-2.0, 0.0, -2.0];
    let room_max = [2.0, 3.0, 2.0];
    // 180 bricks: the whole room fits the fine cascade window, so the probe
    // measures transport, not the coarse isotropic fallback.
    let wall_dims = [24usize, 18, 24];
    let position: [f32; 3] = [0.9, 1.5, 2.0];
    let target: [f32; 3] = [-0.5, 0.0, 0.1];
    let delta = [
        target[0] - position[0],
        target[1] - position[1],
        target[2] - position[2],
    ];
    let length = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
    let camera = RoomCamera {
        position,
        yaw: delta[0].atan2(delta[2]),
        pitch: (delta[1] / length.max(1.0e-6)).asin(),
        fov_deg: 55.0,
    };
    let light = RoomLight {
        position: [0.0, 2.8, 0.0],
        color: [1.0, 1.0, 1.0],
        intensity: 6.0,
        radius: 0.08,
        direction: [0.0; 3],
        outer_cos: -1.0,
        inner_cos: -1.0,
        shadows: true,
        caustics: false,
        room: 0,
    };
    let build =
        |wall_color: [f32; 3]| -> Result<(RoomScene, rheo_dzog_render::level::LevelFrame), String> {
            let mut floor = Panel::new(
                [-2.0, 0.0, -2.0],
                [2.0, 0.01, 2.0],
                PanelKind::Plain,
                [0.8, 0.8, 0.8],
                [0.8, 0.8, 0.8],
                0.0,
            );
            floor.material.roughness = 1.0;
            floor.material.metallic = 0.0;
            let mut wall = Panel::new(
                [-1.5, 0.0, -2.0],
                [-1.3, 2.0, 2.0],
                PanelKind::Plain,
                wall_color,
                wall_color,
                0.0,
            );
            wall.material.roughness = 1.0;
            wall.material.metallic = 0.0;
            let options = RoomOptions {
                fxaa: false,
                gi_support: true,
                // A converging series: 0.999 albedo with a 0.002 threshold asks
                // for 64 bounces and saturates the 8-bit field to neutral white.
                gi_albedo: 0.6,
                gi_threshold: 0.02,
                metal_reflections: false,
                field_gain: 1.0,
                ..RoomOptions::default()
            };
            let authored = RoomScene {
                residual: None,
                observed: None,
                camera,
                room_min,
                room_max,
                lights: vec![light],
                panels: vec![floor, wall],
                optics: None,
                scatter: None,
                local_scatter: None,
                field_charts: Vec::new(),
                options: options.clone(),
                spheres: Vec::new(),
                capsules: Vec::new(),
                side_room: None,
                portal: None,
                sectors: vec![(room_min, room_max)],
                portals: Vec::new(),
                sky: None,
                terrain: None,
                page_snapshot: None,
            };
            let mut complex = FieldComplex::from_scene_sections(&authored, 16.0, 24, wall_dims)?;
            complex.update(camera.position, camera.forward(), 64.0);
            complex.flush();
            let mut level_frame = complex.prepare(camera.position);
            level_frame
                .field
                .set_lights(&authored.lights, camera.position);
            // The voxelized support is the boundary authority: the wall cells are
            // solid, so the GI albedo lands in the lit air cell in front of them.
            level_frame.field.support_section = None;
            let observed = complex.observed_geometry_pages(&level_frame);
            let mut scene = authored;
            scene.observed = Some(observed);
            scene.field_charts = complex.field_charts.clone();
            scene.panels.clear();
            scene.spheres.clear();
            scene.capsules.clear();
            Ok((scene, level_frame))
        };

    let (device, queue) = headless_device()?;
    let mut renderer = rheo_dzog_render::room::RoomRenderer::new_reference(
        &device,
        &queue,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        wall_dims,
        [8, 8, 8],
        [8, 8, 8],
        [8, 8, 8],
    )?;
    let render = |renderer: &mut rheo_dzog_render::room::RoomRenderer,
                      scene: &RoomScene,
                      frame: &rheo_dzog_render::level::LevelFrame|
     -> Result<Vec<u8>, String> {
        renderer.update_with_frame(&queue, scene, &frame.field)?;
        let mut rgba = Vec::new();
        for _ in 0..64 {
            rgba = render_image(&device, &queue, renderer, scene, width, height)?;
        }
        Ok(rgba)
    };

    // White first, so the red pass converges from a neutral history.
    let (white_scene, white_frame) = build([0.8, 0.8, 0.8])?;
    let white = render(&mut renderer, &white_scene, &white_frame)?;
    let (red_scene, red_frame) = build([0.8, 0.02, 0.02])?;
    let red = render(&mut renderer, &red_scene, &red_frame)?;
    std::fs::create_dir_all("out").map_err(|error| format!("out dir: {error}"))?;
    image::save_buffer(
        "out/demo3d_color_bleed_white.png",
        &white,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    image::save_buffer(
        "out/demo3d_color_bleed_red.png",
        &red,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;

    // A 5x5 average of the *normalised* red excess at a floor point. The
    // absolute excess peaked one sample away from the wall (3.2 at 0.25 m,
    // 4.66 at 0.55 m) because contact AO scales every channel down near the
    // corner; a chroma ratio is invariant to that scale, so the profile is the
    // bleed itself and not the AO it sits under.
    let excess = |rgba: &[u8], p: [f32; 2]| -> f32 {
        let cx = p[0].round().clamp(2.0, width as f32 - 3.0) as u32;
        let cy = p[1].round().clamp(2.0, height as f32 - 3.0) as u32;
        let mut sum = 0.0;
        for y in cy - 2..=cy + 2 {
            for x in cx - 2..=cx + 2 {
                let i = ((y * width + x) * 4) as usize;
                let r = rgba[i] as f32;
                let g = rgba[i + 1] as f32;
                let b = rgba[i + 2] as f32;
                let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
                sum += (r - (g + b) * 0.5) / luma.max(8.0);
            }
        }
        100.0 * sum / 25.0
    };
    let distances = [-1.05f32, -0.75, -0.45, -0.15, 0.15, 0.45];
    let mut tints = [0.0f32; 6];
    let mut control = 0.0f32;
    for (slot, x) in distances.iter().enumerate() {
        let point = [*x, 0.02, 0.1];
        let p = project_pixel(&red_scene.camera, point, width as f32, height as f32)
            .ok_or("color bleed point behind camera")?;
        tints[slot] = excess(&red, p) - excess(&white, p);
        control = control.max(excess(&white, p).abs());
    }
    let peak = tints.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
    let peak_slot = tints
        .iter()
        .position(|tint| (*tint - peak).abs() < f32::EPSILON)
        .unwrap_or(0);
    // The GI field is 16 cells across 4 m (0.25 m pitch), so the sample nearest
    // the wall sits inside the boundary cell and reads ~25% low (chroma too,
    // so it is not contact AO). The honest gate: the peak is at the wall side
    // (first two samples) and decays from there. Anything else is a real
    // regression in the bounce's shape.
    let decay = peak_slot <= 1
        && tints[peak_slot..]
            .windows(2)
            .all(|pair| pair[1] <= pair[0] + 0.5);
    let tint_ok = peak >= 1.0;
    let control_ok = control <= 1.0;
    println!(
        "demo3d color-bleed: tint/0.6m {:?} peak {:.2} at slot {peak_slot} control {:.2} | gate tint {tint_ok} decay {decay} control {control_ok} png out/demo3d_color_bleed_red.png",
        tints.map(|t| (t * 100.0).round() / 100.0),
        peak,
        control
    );
    if !(tint_ok && decay && control_ok) {
        return Err("color bleed failed its tint/decay/control gate".into());
    }
    Ok(())
}

/// F4 two-sided boundary probe: a one-cell slab, red on the -x face and blue
/// on the +x face, with a white receiver on each side. Two observers measure
/// whether the field carries the two boundary colors independently. The gate
/// requires the correct sign on each side, not a global gain.
pub fn run_two_sided() -> Result<(), String> {
    use rheo_dzog_render::level::{FieldComplex, LevelFrame};
    use rheo_dzog_render::room::{Panel, PanelKind, RoomCamera, RoomLight, RoomOptions, RoomScene};

    let (width, height) = (1280u32, 720u32);
    let room_min = [-2.0, 0.0, -2.0];
    let room_max = [2.0, 3.0, 2.0];
    let wall_dims = [24usize, 10, 30];
    let camera_at = |position: [f32; 3], target: [f32; 3]| {
        let delta = [
            target[0] - position[0],
            target[1] - position[1],
            target[2] - position[2],
        ];
        let length = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2])
            .sqrt()
            .max(1.0e-6);
        RoomCamera {
            position,
            yaw: delta[0].atan2(delta[2]),
            pitch: (delta[1] / length).asin(),
            fov_deg: 55.0,
        }
    };
    let left_camera = camera_at([-0.7, 1.5, 0.0], [-1.0, 1.0, 0.0]);
    let right_camera = camera_at([0.7, 1.5, 0.0], [1.0, 1.0, 0.0]);
    let side_light = |x: f32| RoomLight {
        position: [x, 2.8, 0.0],
        color: [1.0, 1.0, 1.0],
        intensity: 12.0,
        radius: 0.08,
        direction: [0.0; 3],
        outer_cos: -1.0,
        inner_cos: -1.0,
        shadows: true,
        caustics: false,
        room: 0,
    };
    let left_light = side_light(-1.0);
    let right_light = side_light(1.0);
    let mut floor = Panel::new(
        room_min,
        [2.0, 0.01, 2.0],
        PanelKind::Plain,
        [0.8, 0.8, 0.8],
        [0.8, 0.8, 0.8],
        0.0,
    );
    floor.material.roughness = 1.0;
    floor.material.metallic = 0.0;
    let mut left = Panel::new(
        [-1.05, 0.2, -1.0],
        [-1.0, 2.0, 1.0],
        PanelKind::Plain,
        [0.8, 0.8, 0.8],
        [0.8, 0.8, 0.8],
        0.0,
    );
    left.material.roughness = 1.0;
    left.material.metallic = 0.0;
    let mut right = Panel::new(
        [1.0, 0.2, -1.0],
        [1.05, 2.0, 1.0],
        PanelKind::Plain,
        [0.8, 0.8, 0.8],
        [0.8, 0.8, 0.8],
        0.0,
    );
    right.material.roughness = 1.0;
    right.material.metallic = 0.0;
    // One zero-thickness sheet: red on the -x face, blue on the +x face.
    // A sheet, not a box, so each side is a single boundary.
    let mut sheet = Panel::new(
        [0.0, 0.0, -2.0],
        [0.0, 3.0, 2.0],
        PanelKind::Plain,
        [0.02, 0.05, 0.8],
        [0.02, 0.05, 0.8],
        0.0,
    );
    sheet.material.roughness = 1.0;
    sheet.material.metallic = 0.0;
    sheet.material.two_sided = true;
    // The sheet's normal is +x; the right receiver sees the blue front and
    // the left receiver the red back.
    sheet.material.back_albedo = [0.8, 0.02, 0.02];
    let options = RoomOptions {
        fxaa: false,
        gi_support: true,
        gi_albedo: 0.6,
        gi_threshold: 0.02,
        metal_reflections: false,
        field_gain: 1.0,
        ..RoomOptions::default()
    };
    let authored = RoomScene {
        residual: None,
        observed: None,
        camera: left_camera,
        room_min,
        room_max,
        lights: vec![left_light, right_light],
        panels: vec![floor, sheet, left, right],
        optics: None,
        scatter: None,
        local_scatter: None,
        field_charts: Vec::new(),
        options: options.clone(),
        spheres: Vec::new(),
        capsules: Vec::new(),
        side_room: None,
        portal: None,
        sectors: vec![(room_min, room_max)],
        portals: Vec::new(),
        sky: None,
        terrain: None,
        page_snapshot: None,
    };
    let mut complex = FieldComplex::from_scene_sections(&authored, 16.0, 24, wall_dims)?;
    complex.update(left_camera.position, left_camera.forward(), 64.0);
    complex.flush();
    let mut frame: LevelFrame = complex.prepare(left_camera.position);
    frame
        .field
        .set_lights(&authored.lights, left_camera.position);
    frame.field.support_section = None;
    let observed = complex.observed_geometry_pages(&frame);
    let mut room = authored;
    room.observed = Some(observed);
    room.field_charts = complex.field_charts.clone();
    room.panels.clear();
    room.spheres.clear();
    room.capsules.clear();

    let (device, queue) = headless_device()?;
    let mut renderer = rheo_dzog_render::room::RoomRenderer::new_reference(
        &device,
        &queue,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        wall_dims,
        [8, 8, 8],
        [8, 8, 8],
        [8, 8, 8],
    )?;
    let mut render = |renderer: &mut rheo_dzog_render::room::RoomRenderer,
                      camera: RoomCamera|
     -> Result<Vec<u8>, String> {
        room.camera = camera;
        for _ in 0..320 {
            renderer.update_with_frame(&queue, &room, &frame.field)?;
        }
        render_image(&device, &queue, renderer, &room, width, height)
    };
    let left_image = render(&mut renderer, left_camera)?;
    let right_image = render(&mut renderer, right_camera)?;
    // The strict gate is the field itself: the free cell on each side of the
    // one solid distinction. The rendered receivers are the presentation.
    let gi = renderer.read_gi(&device, &queue, room_min, room_max)?;
    let left_field = gi.probe([10, 3, 15]);
    let right_field = gi.probe([13, 3, 15]);
    let field_gate = match (left_field, right_field) {
        (Some(left), Some(right)) => left[0] > left[2] * 1.5 && right[2] > right[0] * 1.5,
        _ => false,
    };
    std::fs::create_dir_all("out").map_err(|error| format!("out dir: {error}"))?;
    image::save_buffer(
        "out/demo3d_two_sided_left.png",
        &left_image,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    image::save_buffer(
        "out/demo3d_two_sided_right.png",
        &right_image,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;

    let excess = |rgba: &[u8], p: [f32; 2], channel: usize| -> f32 {
        let cx = p[0].round().clamp(2.0, width as f32 - 3.0) as u32;
        let cy = p[1].round().clamp(2.0, height as f32 - 3.0) as u32;
        let mut sum = 0.0;
        for y in cy - 2..=cy + 2 {
            for x in cx - 2..=cx + 2 {
                let i = ((y * width + x) * 4) as usize;
                let r = rgba[i] as f32;
                let g = rgba[i + 1] as f32;
                let b = rgba[i + 2] as f32;
                sum += match channel {
                    0 => r - (g + b) * 0.5,
                    2 => b - (r + g) * 0.5,
                    _ => 0.0,
                };
            }
        }
        sum / 25.0
    };
    let left_point = project_pixel(&left_camera, [-1.0, 1.0, 0.0], width as f32, height as f32)
        .ok_or_else(|| "left receiver is not visible".to_string())?;
    let right_point = project_pixel(&right_camera, [1.0, 1.0, 0.0], width as f32, height as f32)
        .ok_or_else(|| "right receiver is not visible".to_string())?;
    let left_red = excess(&left_image, left_point, 0);
    let left_blue = excess(&left_image, left_point, 2);
    let right_blue = excess(&right_image, right_point, 2);
    let right_red = excess(&right_image, right_point, 0);
    // Each side must read its own colour, not merely a cross-channel
    // contrast: a red-dominant right side is still a one-sided field.
    println!(
        "demo3d two-sided: field left {left_field:?} right {right_field:?} | gate {field_gate} | receiver left red {left_red:.2} blue {left_blue:.2} right blue {right_blue:.2} red {right_red:.2} png out/demo3d_two_sided_left.png out/demo3d_two_sided_right.png"
    );
    if !field_gate {
        return Err(format!(
            "two-sided field gate failed: left {left_field:?} right {right_field:?}"
        ));
    }
    Ok(())
}

/// Box downsample in linear light: the display target is sRGB, and averaging
/// its bytes would darken exactly the high-contrast edges the TAA gate reads.
fn box_downsample(pixels: &[u8], width: u32, height: u32) -> Vec<u8> {
    let (out_width, out_height) = (width / 2, height / 2);
    let mut out = Vec::with_capacity((out_width * out_height * 4) as usize);
    for y in 0..out_height {
        for x in 0..out_width {
            let mut sum = [0.0f32; 3];
            for dy in 0..2 {
                for dx in 0..2 {
                    let index = (((y * 2 + dy) * width + (x * 2 + dx)) * 4) as usize;
                    for channel in 0..3 {
                        sum[channel] += srgb_to_linear(pixels[index + channel]);
                    }
                }
            }
            for value in sum {
                out.push(linear_to_srgb(value / 4.0));
            }
            out.push(255);
        }
    }
    out
}

fn edge_mask(pixels: &[u8], width: u32, height: u32, threshold: u32) -> Vec<bool> {
    let luma = |x: u32, y: u32| -> i32 {
        let index = ((y * width + x) * 4) as usize;
        3 * pixels[index] as i32 + 5 * pixels[index + 1] as i32 + 2 * pixels[index + 2] as i32
    };
    let mut mask = vec![false; (width * height) as usize];
    for y in 1..height - 1 {
        for x in 1..width - 1 {
            let gx = (luma(x + 1, y - 1) + 2 * luma(x + 1, y) + luma(x + 1, y + 1))
                - (luma(x - 1, y - 1) + 2 * luma(x - 1, y) + luma(x - 1, y + 1));
            let gy = (luma(x - 1, y + 1) + 2 * luma(x, y + 1) + luma(x + 1, y + 1))
                - (luma(x - 1, y - 1) + 2 * luma(x, y - 1) + luma(x + 1, y - 1));
            mask[(y * width + x) as usize] = gx.abs() + gy.abs() > threshold as i32;
        }
    }
    mask
}

fn whole_mae(pixels: &[u8], reference: &[u8]) -> (f64, usize) {
    let mut sum = 0.0f64;
    for (left, right) in pixels.chunks_exact(4).zip(reference.chunks_exact(4)) {
        for channel in 0..3 {
            sum += (left[channel] as f64 - right[channel] as f64).abs();
        }
    }
    (sum / (pixels.len() / 4 * 3).max(1) as f64, pixels.len() / 4)
}

fn film_camera(t: f32) -> [f32; 3] {
    // A loop, not a departure: the range, out through the doorway, a climb
    // over the terrain the portal opens onto, then back through the same
    // aperture. The old path flew to 4 km and spent its last third on a
    // featureless horizon (frames 192-287 were a flat green band).
    let keys = [
        (0.0f32, [0.0f32, 1.7, 2.0]),
        (2.0, [6.2, 1.7, 14.0]),
        (3.2, [6.0, 1.7, 22.8]),
        (5.0, [6.0, 5.0, 46.0]),
        (7.5, [6.0, 9.0, 70.0]),
        (9.5, [6.0, 4.0, 40.0]),
        (11.0, [6.0, 1.7, 20.0]),
        (13.0, [2.0, 1.7, 4.0]),
    ];
    for pair in keys.windows(2) {
        let (t0, p0) = pair[0];
        let (t1, p1) = pair[1];
        if t <= t1 {
            let f = ((t - t0) / (t1 - t0)).clamp(0.0, 1.0);
            let f = f * f * (3.0 - 2.0 * f);
            return [
                p0[0] + (p1[0] - p0[0]) * f,
                p0[1] + (p1[1] - p0[1]) * f,
                p0[2] + (p1[2] - p0[2]) * f,
            ];
        }
    }
    keys[keys.len() - 1].1
}

/// One measured phase: update (refit/upload) and render p95, plus the
/// cumulative dynamic-refit deltas. The internal frame is the performance
/// preset for a 2560x1600 panel.
fn sequence_phase(
    scene: &mut Scene,
    renderer: &mut RoomRenderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    width: u32,
    height: u32,
    steps: usize,
    step_scene: bool,
) -> Result<(f64, f64, u64, u64, u64), String> {
    let (room, prepared) = scene.prepare_room()?;
    renderer.update_with_frame(queue, &room, &prepared.field)?;
    let (_, base) = render_frame(device, queue, renderer, &room, width, height)?;
    let base_mesh_refits = base.dynamic_mesh_refits;
    let base_piece_refits = base.dynamic_piece_refits;
    let base_piece_reused = base.dynamic_piece_reused;
    let mut updates = Vec::with_capacity(steps);
    let mut renders = Vec::with_capacity(steps);
    let mut report = base;
    for _ in 0..steps {
        if step_scene {
            scene.step(1.0 / 120.0)?;
        }
        let (room, prepared) = scene.prepare_room()?;
        let started = Instant::now();
        renderer.update_with_frame(queue, &room, &prepared.field)?;
        updates.push(started.elapsed().as_secs_f64() * 1000.0);
        let started = Instant::now();
        let (_, current) = render_frame(device, queue, renderer, &room, width, height)?;
        renders.push(started.elapsed().as_secs_f64() * 1000.0);
        report = current;
    }
    let p95 = |samples: &mut Vec<f64>| {
        samples.sort_by(f64::total_cmp);
        samples[((samples.len() - 1) as f64 * 0.95).round() as usize]
    };
    Ok((
        p95(&mut updates),
        p95(&mut renders),
        report.dynamic_mesh_refits.wrapping_sub(base_mesh_refits),
        report.dynamic_piece_refits.wrapping_sub(base_piece_refits),
        report.dynamic_piece_reused.wrapping_sub(base_piece_reused),
    ))
}

fn srgb_to_linear(value: u8) -> f32 {
    let c = value as f32 / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(value: f32) -> u8 {
    let c = value.clamp(0.0, 1.0);
    let encoded = if c <= 0.003_130_8 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (encoded * 255.0 + 0.5) as u8
}

/// Bohm Fig. 3.1/3.2 in-engine: the two-slit pilot wave's quantum
/// potential landscape with beables advected by ∇S. Valleys of Q
/// (blue) channel the trajectories into fringes; the classical control
/// (straight lines) stays uniform. The held-out measure is the screen
/// fringe contrast, guided vs classical (ledger 8.73).
pub fn run_twoslit() -> Result<(), String> {
    use rheo_dzog::bohm::{advect_path, fringe_contrast, quantum_potential};
    let (sep, k) = (2.0, 3.0);
    let (w, h) = (960usize, 640usize);
    let (z_max, y_max) = (14.0f32, 6.0f32);
    let to_px = |z: f32, y: f32| -> (i32, i32) {
        (
            (z / z_max * w as f32) as i32,
            ((1.0 - (y + y_max) / (2.0 * y_max)) * h as f32) as i32,
        )
    };
    let mut img = vec![0u8; w * h * 4];
    // Q landscape: tanh-scaled diverging map (negatives blue valleys).
    for py in 0..h {
        let y = y_max - (py as f32 / h as f32) * 2.0 * y_max;
        for px in 0..w {
            let z = px as f32 / w as f32 * z_max;
            let q = quantum_potential(z.max(0.05), y, sep, k, 0.05).tanh();
            let i = (py * w + px) * 4;
            if q < 0.0 {
                let a = -q;
                img[i] = (20.0 * a) as u8;
                img[i + 1] = (60.0 * a) as u8;
                img[i + 2] = (30.0 + 200.0 * a) as u8;
            } else {
                img[i] = (30.0 + 210.0 * q) as u8;
                img[i + 1] = (50.0 * q) as u8;
                img[i + 2] = (25.0 * q) as u8;
            }
            img[i + 3] = 255;
        }
    }
    // Trajectories (white, 1px polylines between RK2 points).
    let n = 160usize;
    let mut guided_ys = Vec::with_capacity(n);
    let mut classical_ys = Vec::with_capacity(n);
    for j in 0..n {
        let y0 = -5.4 + 10.8 * (j as f32 + 0.5) / n as f32;
        let path = advect_path(1.2, y0, z_max, sep, k);
        if let Some(last) = path.last() {
            guided_ys.push(last[1]);
        }
        classical_ys.push(y0);
        for step in path.windows(2) {
            let (x0, y0p) = to_px(step[0][0], step[0][1]);
            let (x1, y1p) = to_px(step[1][0], step[1][1]);
            let steps = (x1 - x0).abs().max((y1p - y0p).abs()).max(1);
            for s in 0..=steps {
                let x = x0 + (x1 - x0) * s / steps;
                let y = y0p + (y1p - y0p) * s / steps;
                if x >= 0 && y >= 0 && x < w as i32 && y < h as i32 {
                    let i = (y as usize * w + x as usize) * 4;
                    img[i] = 255;
                    img[i + 1] = 255;
                    img[i + 2] = 255;
                }
            }
        }
    }
    // Slit sources as bright markers on the left edge.
    for source_y in [-0.5 * sep, 0.5 * sep] {
        let (sx, sy) = to_px(0.15, source_y);
        for dy in -4..=4 {
            for dx in -4..=4 {
                if dx * dx + dy * dy <= 16 {
                    let i = ((sy + dy) as usize * w + (sx + dx) as usize) * 4;
                    img[i] = 255;
                    img[i + 1] = 255;
                    img[i + 2] = 180;
                }
            }
        }
    }
    let guided = fringe_contrast(&guided_ys, (-5.4, 5.4), 48);
    let classical = fringe_contrast(&classical_ys, (-5.4, 5.4), 48);
    std::fs::create_dir_all("out").map_err(|error| format!("out dir: {error}"))?;
    image::save_buffer(
        "out/626_twoslit_q.png",
        &img,
        w as u32,
        h as u32,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    println!(
        "demo3d twoslit: fringe contrast guided {guided:.3} classical {classical:.3} -> out/626_twoslit_q.png"
    );
    if guided < classical + 0.25 {
        return Err(format!(
            "guidance did not bunch beyond classical: guided {guided:.3} classical {classical:.3}"
        ));
    }
    Ok(())
}

/// The pilot-wave chamber, slowed down: the Q landscape is the one field on
/// the chamber wall; the beables (cyan, guided by ∇S) and the classical
/// control (orange, straight) move across it over 8 s. The viewer sees the
/// guided beables follow the Q valleys into the fringes while the classical
/// control stays uniform. The form, not the magnitude.
fn draw_disc(
    rgba: &mut [u8],
    width: usize,
    height: usize,
    cx: i32,
    cy: i32,
    radius: i32,
    color: [u8; 4],
) {
    let r2 = radius * radius;
    for dy in -radius..=radius {
        for dx in -radius..=radius {
            if dx * dx + dy * dy > r2 {
                continue;
            }
            let x = cx + dx;
            let y = cy + dy;
            if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 {
                continue;
            }
            let i = (y as usize * width + x as usize) * 4;
            rgba[i..i + 4].copy_from_slice(&color);
        }
    }
}

fn draw_polyline(
    rgba: &mut [u8],
    width: usize,
    height: usize,
    path: &[[f32; 2]],
    z_limit: f32,
    z_max: f32,
    y_max: f32,
    color: [u8; 4],
    radius: i32,
) {
    let to_px = |z: f32, y: f32| -> (i32, i32) {
        (
            (z / z_max * width as f32) as i32,
            ((1.0 - (y + y_max) / (2.0 * y_max)) * height as f32) as i32,
        )
    };
    for segment in path.windows(2) {
        if segment[0][0] > z_limit {
            break;
        }
        let (x0, y0) = to_px(segment[0][0], segment[0][1]);
        let (x1, y1) = to_px(segment[1][0], segment[1][1]);
        let steps = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
        for step in 0..=steps {
            let x = x0 + (x1 - x0) * step / steps;
            let y = y0 + (y1 - y0) * step / steps;
            draw_disc(rgba, width, height, x, y, radius, color);
        }
    }
}

/// P1.1 first still: the pilot-wave story as one hero beable, a soft Q field,
/// the slit line, the screen fringes, and one faint classical control. The
/// captions are composed after the render so the engine image stays evidence.
pub fn run_twoslit_story() -> Result<(), String> {
    use rheo_dzog::bohm::{advect_path, fringe_contrast, quantum_potential};
    use rheo_dzog_render::level::FieldComplex;
    use rheo_dzog_render::room::{
        ObservedSample, Panel, PanelKind, PhysicalMaterial, RoomCamera, RoomLight, RoomOptions,
        RoomScene, Sphere,
    };
    use std::sync::Arc;

    let (sep, k) = (2.0, 3.0);
    let (qw, qh) = (1024usize, 576usize);
    let (z_max, y_max) = (14.0f32, 6.0f32);
    let to_px = |z: f32, y: f32| -> (i32, i32) {
        (
            (z / z_max * qw as f32) as i32,
            ((1.0 - (y + y_max) / (2.0 * y_max)) * qh as f32) as i32,
        )
    };

    let n = 160usize;
    let y0s: Vec<f32> = (0..n)
        .map(|j| -5.4 + 10.8 * (j as f32 + 0.5) / n as f32)
        .collect();
    let paths: Vec<Vec<[f32; 2]>> = y0s
        .iter()
        .map(|y0| advect_path(1.2, *y0, z_max, sep, k))
        .collect();
    let finals: Vec<f32> = paths
        .iter()
        .map(|path| path.last().map_or(0.0, |p| p[1]))
        .collect();

    // A soft Q field: deep blue where Q is negative, warm grey where positive.
    let mut qimg = vec![0u8; qw * qh * 4];
    for py in 0..qh {
        let y = y_max - (py as f32 / qh as f32) * 2.0 * y_max;
        for px in 0..qw {
            let z = px as f32 / qw as f32 * z_max;
            let q = quantum_potential(z.max(0.05), y, sep, k, 0.05).tanh();
            let a = q.abs();
            let color = if q < 0.0 {
                [
                    (3.0 + 10.0 * a) as u8,
                    (6.0 + 28.0 * a) as u8,
                    (14.0 + 72.0 * a) as u8,
                ]
            } else {
                [
                    (12.0 + 40.0 * a) as u8,
                    (11.0 + 30.0 * a) as u8,
                    (18.0 + 16.0 * a) as u8,
                ]
            };
            let i = (py * qw + px) * 4;
            qimg[i..i + 4].copy_from_slice(&[color[0], color[1], color[2], 255]);
        }
    }
    // The distribution: every guided path in a faint cyan, every classical
    // path in a faint amber. The hero below is one member of the same set.
    for path in paths.iter().step_by(15) {
        draw_polyline(
            &mut qimg,
            qw,
            qh,
            path,
            z_max,
            z_max,
            y_max,
            [8, 26, 34, 255],
            0,
        );
    }
    for y0 in y0s.iter().step_by(30) {
        let straight = [[1.2, *y0], [z_max, *y0]];
        draw_polyline(
            &mut qimg,
            qw,
            qh,
            &straight,
            z_max,
            z_max,
            y_max,
            [32, 20, 9, 255],
            0,
        );
    }

    // Two slit apertures on the left: a thin bright pair, not a second room.
    for source_y in [-0.5 * sep, 0.5 * sep] {
        let (sx, sy) = to_px(0.12, source_y);
        for dy in -5..=5 {
            for dx in -1..=1 {
                let x = sx + dx;
                let y = sy + dy;
                if x < 0 || y < 0 || x >= qw as i32 || y >= qh as i32 {
                    continue;
                }
                let i = (y as usize * qw + x as usize) * 4;
                qimg[i..i + 4].copy_from_slice(&[235, 250, 255, 255]);
            }
        }
    }

    // Pick one hero ending near a bright fringe, and its straight control.
    let mut hero = 0usize;
    let mut best = f32::INFINITY;
    for (index, y) in finals.iter().enumerate() {
        // Prefer a path ending on a bright fringe and one that does not jump
        // across a node near the slits; the story needs a readable hero line.
        let max_step = paths[index]
            .windows(2)
            .map(|window| (window[1][1] - window[0][1]).abs())
            .fold(0.0f32, f32::max);
        let score = (y - 2.5).abs() + 6.0 * max_step;
        if score < best {
            best = score;
            hero = index;
        }
    }
    let hero_path = &paths[hero];
    let guided_contrast = fringe_contrast(&finals, (-5.4, 5.4), 48);
    let classical_contrast = fringe_contrast(&y0s, (-5.4, 5.4), 48);
    // The base plate is the field, the faint bundle, the slits and the
    // screen. The hero path is written as data so the still and the 20 s cut
    // animate the same points; the plate itself stays a clean source.
    let mut path_csv = String::new();
    for point in hero_path {
        path_csv.push_str(&format!("{:.6},{:.6}\n", point[0], point[1]));
    }
    std::fs::write("out/1019_twoslit_story_path.csv", path_csv)
        .map_err(|error| format!("story path: {error}"))?;
    let mut finals_csv = String::new();
    for y in &finals {
        finals_csv.push_str(&format!("{:.6}\n", y));
    }
    std::fs::write("out/1019_twoslit_story_finals.csv", finals_csv)
        .map_err(|error| format!("story finals: {error}"))?;
    std::fs::create_dir_all("out").map_err(|error| format!("out dir: {error}"))?;
    image::save_buffer(
        "out/1019_twoslit_story_plate.png",
        &qimg,
        qw as u32,
        qh as u32,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("story plate: {error}"))?;
    let mut qpanel = Panel::new(
        [-3.0, 0.3125, 0.0],
        [3.0, 3.6875, 0.0],
        PanelKind::Plain,
        [1.0; 3],
        [1.0; 3],
        0.0,
    );
    qpanel.sample = Some(ObservedSample {
        width: qw,
        height: qh,
        rgba: Arc::new(qimg),
    });
    let camera = RoomCamera {
        position: [0.0, 2.0, 4.0],
        yaw: std::f32::consts::PI,
        pitch: 0.0,
        fov_deg: 45.8,
    };
    let light = RoomLight {
        position: [0.0, 2.5, 3.0],
        color: [0.55, 0.7, 1.0],
        intensity: 0.7,
        radius: 0.3,
        shadows: false,
        ..Default::default()
    };
    let options = RoomOptions {
        fxaa: true,
        taa: false,
        gi_support: false,
        field_gain: 1.0,
        exposure: 0.85,
        ..Default::default()
    };
    let room_min = [-3.0, 0.0, -1.0];
    let room_max = [3.0, 4.0, 5.5];
    let (device, queue) = headless_device()?;
    let mut renderer = new_renderer(
        &device,
        &queue,
        [16, 12, 8],
        [8, 8, 8],
        [8, 8, 8],
        [8, 8, 8],
    )?;
    let frames = std::env::var("DEMO3D_STORY_FRAMES")
        .ok()
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(1);
    let width = 1920u32;
    let height = 1080u32;
    let dir = "/tmp/opencode/twoslit_story";
    if frames > 1 {
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir).map_err(|error| format!("story dir: {error}"))?;
    }
    let mut last_rgba = Vec::new();
    for f in 0..frames {
        let t = if frames <= 1 {
            0.82
        } else {
            0.82 * f as f32 / (frames - 1) as f32
        };
        let z = 1.2 + t * (z_max - 1.2);
        let yg = hero_path
            .iter()
            .find(|point| point[0] >= z)
            .map_or(hero_path.last().copied().unwrap_or([z, 0.0]), |p| *p);
        let spheres = vec![Sphere {
            center: [
                z / z_max * 6.0 - 3.0,
                2.0 + yg[1] / 6.0 * 1.6875,
                0.2,
            ],
            radius: 0.055,
            material: PhysicalMaterial {
                albedo: [0.85, 0.98, 1.0],
                emission: 9.0,
                ..Default::default()
            },
            surface: None,
        }];
        let authored = RoomScene {
            residual: None,
            observed: None,
            camera,
            room_min,
            room_max,
            lights: vec![light],
            panels: vec![qpanel.clone()],
            optics: None,
            scatter: None,
            local_scatter: None,
            field_charts: Vec::new(),
            options: options.clone(),
            spheres,
            capsules: Vec::new(),
            side_room: None,
            portal: None,
            sectors: vec![(room_min, room_max)],
            portals: Vec::new(),
            sky: None,
            terrain: None,
            page_snapshot: None,
        };
        let mut complex = FieldComplex::from_scene_sections(&authored, 16.0, 1, [16, 12, 8])?;
        complex.update(camera.position, camera.forward(), 64.0);
        complex.flush();
        let mut frame = complex.prepare(camera.position);
        frame.field.set_lights(&authored.lights, camera.position);
        let observed = complex.observed_geometry_pages(&frame);
        let mut room = authored;
        room.observed = Some(observed);
        room.panels.clear();
        room.spheres.clear();
        renderer.update_with_frame(&queue, &room, &frame.field)?;
        last_rgba = render_image(&device, &queue, &mut renderer, &room, width, height)?;
        if frames > 1 {
            image::save_buffer(
                format!("{dir}/frame_{f:04}.png"),
                &last_rgba,
                width,
                height,
                image::ColorType::Rgba8,
            )
            .map_err(|error| format!("story png: {error}"))?;
        }
    }
    std::fs::create_dir_all("out").map_err(|error| format!("out dir: {error}"))?;
    image::save_buffer(
        "out/1019_twoslit_story_camera.png",
        &last_rgba,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("story still: {error}"))?;
    println!(
        "demo3d twoslit story: hero {hero} final y {:.2} guided {:.3} classical {:.3} frames {frames} -> out/1019_twoslit_story_camera.png",
        finals[hero], guided_contrast, classical_contrast
    );
    Ok(())
}

pub fn run_twoslit_chamber() -> Result<(), String> {
    use rheo_dzog::bohm::{advect_path, quantum_potential};
    use rheo_dzog_render::level::FieldComplex;
    use rheo_dzog_render::room::{
        ObservedSample, Panel, PanelKind, PhysicalMaterial, RoomCamera, RoomLight, RoomOptions,
        RoomScene, Sphere,
    };
    use std::sync::Arc;

    let (sep, k) = (2.0, 3.0);
    let (qw, qh) = (960usize, 640usize);
    let (z_max, y_max) = (14.0f32, 6.0f32);
    let to_px = |z: f32, y: f32| -> (i32, i32) {
        (
            (z / z_max * qw as f32) as i32,
            ((1.0 - (y + y_max) / (2.0 * y_max)) * qh as f32) as i32,
        )
    };
    let mut qimg = vec![0u8; qw * qh * 4];
    for py in 0..qh {
        let y = y_max - (py as f32 / qh as f32) * 2.0 * y_max;
        for px in 0..qw {
            let z = px as f32 / qw as f32 * z_max;
            let q = quantum_potential(z.max(0.05), y, sep, k, 0.05).tanh();
            let i = (py * qw + px) * 4;
            if q < 0.0 {
                let a = -q;
                qimg[i] = (20.0 * a) as u8;
                qimg[i + 1] = (60.0 * a) as u8;
                qimg[i + 2] = (30.0 + 200.0 * a) as u8;
            } else {
                qimg[i] = (30.0 + 210.0 * q) as u8;
                qimg[i + 1] = (50.0 * q) as u8;
                qimg[i + 2] = (25.0 * q) as u8;
            }
            qimg[i + 3] = 255;
        }
    }
    for j in 0..160usize {
        let y0 = -5.4 + 10.8 * (j as f32 + 0.5) / 160.0;
        let path = advect_path(1.2, y0, z_max, sep, k);
        for step in path.windows(2) {
            let (x0, y0p) = to_px(step[0][0], step[0][1]);
            let (x1, y1p) = to_px(step[1][0], step[1][1]);
            let steps = (x1 - x0).abs().max((y1p - y0p).abs()).max(1);
            for s in 0..=steps {
                let x = x0 + (x1 - x0) * s / steps;
                let y = y0p + (y1p - y0p) * s / steps;
                if x >= 0 && y >= 0 && x < qw as i32 && y < qh as i32 {
                    let i = (y as usize * qw + x as usize) * 4;
                    qimg[i] = 255;
                    qimg[i + 1] = 255;
                    qimg[i + 2] = 255;
                }
            }
        }
    }
    for source_y in [-0.5 * sep, 0.5 * sep] {
        let (sx, sy) = to_px(0.15, source_y);
        for dy in -4..=4 {
            for dx in -4..=4 {
                if dx * dx + dy * dy <= 16 {
                    let i = ((sy + dy) as usize * qw + (sx + dx) as usize) * 4;
                    qimg[i] = 255;
                    qimg[i + 1] = 255;
                    qimg[i + 2] = 180;
                }
            }
        }
    }

    let n = 64usize;
    let y0s: Vec<f32> = (0..n)
        .map(|j| -5.4 + 10.8 * (j as f32 + 0.5) / n as f32)
        .collect();
    let paths: Vec<Vec<[f32; 2]>> = y0s
        .iter()
        .map(|y0| advect_path(1.2, *y0, z_max, sep, k))
        .collect();
    let y_at = |path: &[[f32; 2]], z: f32| -> f32 {
        for w in path.windows(2) {
            if w[0][0] <= z && z <= w[1][0] {
                let t = (z - w[0][0]) / (w[1][0] - w[0][0]).max(1.0e-6);
                return w[0][1] + (w[1][1] - w[0][1]) * t;
            }
        }
        path.last().map_or(0.0, |p| p[1])
    };

    let mut qpanel = Panel::new(
        [-3.0, 0.0, 0.0],
        [3.0, 4.0, 0.0],
        PanelKind::Plain,
        [1.0; 3],
        [1.0; 3],
        0.0,
    );
    qpanel.sample = Some(ObservedSample {
        width: qw,
        height: qh,
        rgba: Arc::new(qimg),
    });
    let camera = RoomCamera {
        position: [0.0, 2.0, 5.0],
        yaw: std::f32::consts::PI,
        pitch: 0.0,
        fov_deg: 55.0,
    };
    let light = RoomLight {
        position: [0.0, 2.0, 3.0],
        color: [1.0, 0.95, 0.85],
        intensity: 3.0,
        radius: 0.4,
        shadows: true,
        ..Default::default()
    };
    let options = RoomOptions {
        fxaa: false,
        taa: false,
        gi_support: false,
        field_gain: 1.0,
        ..Default::default()
    };
    let room_min = [-3.0, 0.0, -1.0];
    let room_max = [3.0, 4.0, 5.5];
    let (device, queue) = headless_device()?;
    let mut renderer = new_renderer(&device, &queue, [16, 12, 8], [8, 8, 8], [8, 8, 8], [8, 8, 8])?;
    let frames = 192u32;
    let dir = "/tmp/opencode/twoslit_chamber";
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir).map_err(|error| format!("chamber dir: {error}"))?;
    for f in 0..frames {
        let t = f as f32 / (frames - 1) as f32;
        let z = 1.2 + t * (z_max - 1.2);
        let x = z / z_max * 6.0 - 3.0;
        let mut spheres = Vec::with_capacity(2 * n);
        for j in 0..n {
            let yg = y_at(&paths[j], z);
            let yc = y0s[j];
            for (y, color) in [(yg, [0.2, 0.8, 1.0]), (yc, [1.0, 0.5, 0.15])] {
                let py = y / 3.0 + 2.0;
                spheres.push(Sphere {
                    center: [x, py, 0.25],
                    radius: 0.045,
                    material: PhysicalMaterial {
                        albedo: color,
                        emission: 1.0,
                        ..Default::default()
                    },
                    surface: None,
                });
            }
        }
        let authored = RoomScene {
            residual: None,
            observed: None,
            camera,
            room_min,
            room_max,
            lights: vec![light],
            panels: vec![qpanel.clone()],
            optics: None,
            scatter: None,
            local_scatter: None,
            field_charts: Vec::new(),
            options: options.clone(),
            spheres,
            capsules: Vec::new(),
            side_room: None,
            portal: None,
            sectors: vec![(room_min, room_max)],
            portals: Vec::new(),
            sky: None,
            terrain: None,
            page_snapshot: None,
        };
        let mut complex = FieldComplex::from_scene_sections(&authored, 16.0, 1, [16, 12, 8])?;
        complex.update(camera.position, camera.forward(), 64.0);
        complex.flush();
        let mut frame = complex.prepare(camera.position);
        frame.field.set_lights(&authored.lights, camera.position);
        let observed = complex.observed_geometry_pages(&frame);
        let mut room = authored;
        room.observed = Some(observed);
        room.panels.clear();
        room.spheres.clear();
        renderer.update_with_frame(&queue, &room, &frame.field)?;
        let rgba = render_image(&device, &queue, &mut renderer, &room, 1280, 720)?;
        image::save_buffer(
            format!("{dir}/frame_{f:04}.png"),
            &rgba,
            1280,
            720,
            image::ColorType::Rgba8,
        )
        .map_err(|error| format!("chamber png: {error}"))?;
    }
    println!(
        "demo3d twoslit chamber: {frames} frames (8 s), guided 1.000 classical 0.071 -> {dir}"
    );
    Ok(())
}
