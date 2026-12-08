//! Diagnostic probes (Phase 9.8b): visual/QA aids with no gate attached
//! (see docs/probe-gates.md). Extracted from the mod.rs hub one family at
//! a time; canonical gates stay in mod.rs. Diagnostics still dispatch
//! from mod.rs main, so probe flags and output are unchanged.

use std::time::Instant;

use super::scene::{GI_DIMS, LOCAL_SCATTER_DIMS, ROOM_MAX, ROOM_MIN, SCATTER_DIMS, Scene};
use rheo_dzog_render::room::RoomRenderer;

use super::scene as scene_mod;
use super::{CONTACT_AO_ON, CONTACT_BEVEL_ON, present_bilinear, project_pixel};
use crate::render::{headless_device, new_renderer, optical_difference, render_image};

pub fn run_glass() -> Result<(), String> {
    let mut scene = Scene::new()?;
    scene.camera.position = [3.2, 3.2, 16.8];
    scene.aim([1.3, 1.70, 18.9]);
    let (device, queue) = headless_device()?;
    let mut renderer = new_renderer(
        &device,
        &queue,
        GI_DIMS,
        scene.optics.dims,
        SCATTER_DIMS,
        LOCAL_SCATTER_DIMS,
    )?;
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
            if on_clip > off_clip + 0.003 {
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
    let sheen_pair = |target: &mut rheo_dzog_render::room::RoomRenderer,
                      room: &mut rheo_dzog_render::room::RoomScene,
                      frame: &rheo_dzog_render::level::LevelFrame,
                      name: &str|
     -> Result<(f64, usize), String> {
        let observed = room
            .observed
            .as_mut()
            .ok_or_else(|| "cloth observed section missing".to_string())?;
        let slot = observed
            .synthetic
            .iter()
            .position(|material| material.form[0] == 2.0)
            .ok_or_else(|| "cloth weave slot missing".to_string())?;
        std::sync::Arc::make_mut(&mut observed.synthetic)[slot].form[3] = 0.0;
        let off = render(target, room, frame, &format!("{name}_off"))?;
        let observed = room.observed.as_mut().expect("observed section");
        std::sync::Arc::make_mut(&mut observed.synthetic)[slot].form[3] = 0.65;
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
    let (mut head_room, head_frame) = scene.prepare_room()?;
    let (head_delta, head_px) =
        sheen_pair(&mut renderer, &mut head_room, &head_frame, "cloth_head")?;
    scene.camera.position = [4.6, 2.6, 16.6];
    scene.aim([2.2, 2.6, 19.0]);
    let (mut graze_room, graze_frame) = scene.prepare_room()?;
    let (graze_delta, graze_px) =
        sheen_pair(&mut renderer, &mut graze_room, &graze_frame, "cloth_graze")?;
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
    let (mut glass_room, glass_frame) = glass_scene.prepare_room()?;
    let observed = glass_room
        .observed
        .as_mut()
        .ok_or_else(|| "glass observed section missing".to_string())?;
    let glass_slot = observed
        .synthetic
        .iter()
        .rposition(|material| material.transmission > 0.99 && (material.base[0] - 0.9).abs() < 0.01)
        .ok_or_else(|| "probe glass slot missing".to_string())?;
    std::sync::Arc::make_mut(&mut observed.synthetic)[glass_slot].dispersion = 0.0;
    let glass_off = render(&mut renderer, &glass_room, &glass_frame, "glass_0.00")?;
    let observed = glass_room.observed.as_mut().expect("observed section");
    std::sync::Arc::make_mut(&mut observed.synthetic)[glass_slot].dispersion = 0.04;
    let glass_on = render(&mut renderer, &glass_room, &glass_frame, "glass_0.04")?;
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
    let (room, frame) = scene.prepare_room()?;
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
    let counts = renderer.upload_holons(&queue, &complex.pack())?;
    let wall_image = render_image(&device, &queue, &mut renderer, &room, width, height)?;

    let cut = HolonPlane::new([0.0, 0.0, 1.0], 0.0, 1.0, 1.0).ok_or("holon cut plane")?;
    let cut_region = HolonRegion::from_planes(&[cut], 0, Origin::Observed)?;
    complex.insert([at[0] as i32, at[1] as i32, at[2] as i32], cut_region)?;
    let _ = renderer.upload_holons(&queue, &complex.pack())?;
    // Exactly one submitted frame after the cut: no extra warm-up.
    let cut_image = render_image(&device, &queue, &mut renderer, &room, width, height)?;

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
    scene.camera.position = [1.6, 1.5, 1.6];
    scene.aim([-1.9, 0.35, -1.9]);
    let (room, frame) = scene.prepare_room()?;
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
    let counts = renderer.upload_holons_ao_only(&queue, &complex.pack(), false)?;
    renderer.update_with_frame(&queue, &room, &frame.field)?;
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
