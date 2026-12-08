//! Diagnostic probes (Phase 9.8b): visual/QA aids with no gate attached
//! (see docs/probe-gates.md). Extracted from the mod.rs hub one family at
//! a time; canonical gates stay in mod.rs. Diagnostics still dispatch
//! from mod.rs main, so probe flags and output are unchanged.

use std::time::Instant;

use super::scene::{GI_DIMS, LOCAL_SCATTER_DIMS, SCATTER_DIMS, Scene};
use rheo_dzog_render::room::RoomRenderer;

use super::present_bilinear;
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
