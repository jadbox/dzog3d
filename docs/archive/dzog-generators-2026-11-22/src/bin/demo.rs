//! The generator demo: a target image, a neutral corridor, and the measured
//! search for the seed that lands on the image.
//!
//! Usage:
//!   cargo run -p dzog-generators --profile fast --bin dzog-generators-demo
//!   cargo run -p dzog-generators --profile fast --bin dzog-generators-demo -- --target photo.jpg
//!   cargo run -p dzog-generators --profile fast --bin dzog-generators-demo -- --target photo.jpg --seed fitted_seed.txt
//!
//! Without `--target`, the demo renders a hidden reference seed through the
//! same generator and recovers it: a self-consistency gate for the plumbing.
//! A real photograph is the intended input. `--seed` renders a saved seed
//! without fitting, so two geometry variants can be compared at one pose.

use std::fs;
use std::path::{Path, PathBuf};

use dzog_generators::fit::{describe, fit};
use dzog_generators::image::Target;
use dzog_generators::render::Oracle;
use dzog_generators::seed::CorridorSeed;

const WIDTH: u32 = 960;
const HEIGHT: u32 = 540;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let target_arg = args
        .iter()
        .position(|arg| arg == "--target")
        .and_then(|index| args.get(index + 1))
        .cloned();
    let passes = args
        .iter()
        .position(|arg| arg == "--passes")
        .and_then(|index| args.get(index + 1))
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(2);
    let seed_arg = args
        .iter()
        .position(|arg| arg == "--seed")
        .and_then(|index| args.get(index + 1))
        .cloned();
    let pursue = args.iter().any(|arg| arg == "--pursue");
    let sections = args
        .iter()
        .position(|arg| arg == "--sections")
        .and_then(|index| args.get(index + 1))
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(24);
    let out = args
        .iter()
        .position(|arg| arg == "--out")
        .and_then(|index| args.get(index + 1))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("out/generator"));
    let out = out.as_path();
    fs::create_dir_all(out).map_err(|error| format!("out dir: {error}"))?;
    if args.iter().any(|arg| arg == "--lift-still") {
        return dzog_generators::lift::gate_still(out).map(|gate| {
            println!(
                "lift still {} projection {:.3} px parallax {:.1}/{:.1} marked {:.1}/{:.1}",
                gate.regions,
                gate.projection_error_px,
                gate.parallax_lift_px,
                gate.parallax_plane_px,
                gate.marked_parallax_lift_px,
                gate.marked_parallax_plane_px
            );
        });
    }
    if args.iter().any(|arg| arg == "--lift") {
        return dzog_generators::lift::gate(out).map(|gate| {
            println!(
                "lift {} regions, projection {:.3} px, parallax {:.1}/{:.1} px, edge {:.4}/{:.4}",
                gate.regions,
                gate.projection_error_px,
                gate.parallax_lift_px,
                gate.parallax_plane_px,
                gate.source_edge_lift,
                gate.source_edge_plane
            );
        });
    }
    if args.iter().any(|arg| arg == "--corpus-ecrs") {
        return dzog_generators::lift::run_corpus(out);
    }
    if args.iter().any(|arg| arg == "--pavilion") {
        return dzog_generators::pavilion::run_demo(out);
    }
    if args.iter().any(|arg| arg == "--pavilion-still") {
        return dzog_generators::pavilion::run_still(out);
    }
    if let Some(index) = args.iter().position(|arg| arg == "--pavilion-holdout") {
        let name = args
            .get(index + 1)
            .cloned()
            .unwrap_or_else(|| "frame_0032.png".to_string());
        return dzog_generators::pavilion::run_holdout(out, &name);
    }
    if args.iter().any(|arg| arg == "--pavilion-tune") {
        return dzog_generators::pavilion::tune(out);
    }
    if args.iter().any(|arg| arg == "--home") {
        return dzog_generators::home::run_demo(out);
    }
    if args.iter().any(|arg| arg == "--room") {
        let path = target_arg
            .as_deref()
            .ok_or("--room requires --target <image>")?;
        return dzog_generators::room::run_demo(path, out);
    }
    if args.iter().any(|arg| arg == "--room-botwalk") {
        let path = target_arg
            .as_deref()
            .ok_or("--room-botwalk requires --target <image>")?;
        return dzog_generators::room::run_botwalk(path, out);
    }
    if args.iter().any(|arg| arg == "--botwalk") {
        let path = seed_arg
            .as_deref()
            .ok_or("--botwalk requires --seed <fitted_seed.txt>")?;
        let text = fs::read_to_string(path).map_err(|error| format!("seed file: {error}"))?;
        let seed = CorridorSeed::from_encoded(text.trim())?;
        return dzog_generators::botwalk::run(&seed, out);
    }

    let mut oracle = Oracle::new()?;
    let (target_rgba, reference) = if let Some(path) = &target_arg {
        let target = image::open(path).map_err(|error| format!("target image: {error}"))?;
        let rgba = target.to_rgba8();
        let (width, height) = rgba.dimensions();
        let aspect = 16.0 / 9.0;
        let source_aspect = width as f32 / height as f32;
        let (crop_w, crop_h) = if source_aspect > aspect {
            ((height as f32 * aspect) as u32, height)
        } else {
            (width, (width as f32 / aspect) as u32)
        };
        let x = (width - crop_w) / 2;
        let y = (height - crop_h) / 2;
        let cropped = image::imageops::crop_imm(&rgba, x, y, crop_w, crop_h).to_image();
        let resized = image::imageops::resize(
            &cropped,
            WIDTH,
            HEIGHT,
            image::imageops::FilterType::Lanczos3,
        );
        // A diagnostic run must not clobber the canonical target crop.
        if !args.iter().any(|arg| arg == "--regions") {
            save(out.join("target.png"), &resized)?;
        }
        (resized.into_raw(), None)
    } else {
        let reference = CorridorSeed::reference();
        let pixels = oracle.render(&reference, WIDTH, HEIGHT)?;
        save_rgba(out.join("target.png"), &pixels)?;
        (pixels, Some(reference))
    };
    let target = Target::from_rgba(&target_rgba, WIDTH, HEIGHT);

    if args.iter().any(|arg| arg == "--regions") {
        let proposals = dzog_generators::image::propose_regions(&target_rgba, WIDTH, HEIGHT);
        for (index, region) in proposals.iter().enumerate() {
            println!(
                "region {index}: bbox [{}, {}, {}, {}] tiles {} class {:?} ridge {:.3} pitch {:.1}px coherence {:.3} fine {:.2} duty {:.2}",
                region.bbox[0],
                region.bbox[1],
                region.bbox[2],
                region.bbox[3],
                region.tiles,
                region.class,
                region.ridge_angle,
                region.pitch_px,
                region.coherence,
                region.fine_ratio,
                region.duty
            );
        }
        return Ok(());
    }

    let mut initial = CorridorSeed::neutral();
    // Observed support: the top band decides roofed vs open air, and the
    // canopy/hedge colours come from the same photograph.
    let top_rows = (HEIGHT as usize / 8).max(1);
    let mut top_luma = 0.0f32;
    let mut foliage = [0.0f32; 3];
    let mut foliage_n = 0u32;
    for y in 0..top_rows {
        for x in 0..WIDTH as usize {
            let at = (y * WIDTH as usize + x) * 4;
            let pixel = [
                target_rgba[at] as f32 / 255.0,
                target_rgba[at + 1] as f32 / 255.0,
                target_rgba[at + 2] as f32 / 255.0,
            ];
            let luma = 0.2126 * pixel[0] + 0.7152 * pixel[1] + 0.0722 * pixel[2];
            top_luma += luma;
            if luma > 0.32 && pixel[0] > pixel[2] * 1.25 && pixel[0] > pixel[1] * 1.02 {
                for channel in 0..3 {
                    foliage[channel] += pixel[channel];
                }
                foliage_n += 1;
            }
        }
    }
    top_luma /= (top_rows * WIDTH as usize) as f32;
    let openness = if top_luma > 0.40 { 1.0f32 } else { 0.0 };
    initial.roof = 1.0 - openness;
    initial.open_side = openness;
    if foliage_n > 64 {
        for channel in 0..3 {
            initial.foliage[channel] = foliage[channel] / foliage_n as f32;
        }
    }
    let mut hedge = [0.0f32; 3];
    let mut hedge_n = 0u32;
    for y in (HEIGHT as usize * 9 / 20)..(HEIGHT as usize * 17 / 20) {
        for x in (WIDTH as usize * 11 / 20)..(WIDTH as usize * 19 / 20) {
            let at = (y * WIDTH as usize + x) * 4;
            let pixel = [
                target_rgba[at] as f32 / 255.0,
                target_rgba[at + 1] as f32 / 255.0,
                target_rgba[at + 2] as f32 / 255.0,
            ];
            let luma = 0.2126 * pixel[0] + 0.7152 * pixel[1] + 0.0722 * pixel[2];
            if luma > 0.10 && pixel[1] > pixel[0] * 1.04 && pixel[1] > pixel[2] * 1.10 {
                for channel in 0..3 {
                    hedge[channel] += pixel[channel];
                }
                hedge_n += 1;
            }
        }
    }
    if hedge_n > 64 {
        for channel in 0..3 {
            initial.hedge[channel] = hedge[channel] / hedge_n as f32;
        }
    }
    println!(
        "generator proposal support: {} (top luma {top_luma:.3}, foliage [{:.3}, {:.3}, {:.3}], hedge [{:.3}, {:.3}, {:.3}])",
        if initial.open_side > initial.roof {
            "outdoor"
        } else {
            "roofed"
        },
        initial.foliage[0],
        initial.foliage[1],
        initial.foliage[2],
        initial.hedge[0],
        initial.hedge[1],
        initial.hedge[2]
    );
    let probes = dzog_generators::image::surface_probes(
        &target_rgba,
        WIDTH,
        HEIGHT,
        initial.height,
        initial.camera_height,
        initial.camera_pitch,
        initial.camera_fov,
    );
    let mut probe_report = String::new();
    for probe in &probes {
        let line = format!(
            "surface {}: energy {:.5} bivector [{:.3}, {:.3}] gradient {:.3} ridge {:.3} coherence {:.3} pitch {:.1}px duty {:.2} rise {:.2} fine_ratio {:.2} class {:?} / {:.3}m\n",
            probe.name,
            probe.stats.energy,
            probe.stats.bivector[0],
            probe.stats.bivector[1],
            probe.stats.gradient_angle,
            probe.stats.ridge_angle,
            probe.stats.coherence,
            probe.stats.pitch_px,
            probe.stats.duty,
            probe.stats.asymmetry,
            probe.stats.fine_ratio,
            probe.stats.relief_class(),
            probe.pitch_m
        );
        print!("{line}");
        probe_report.push_str(&line);
    }
    if let Some(wall) = probes.iter().find(|probe| probe.name == "right wall")
        && wall.stats.coherence > 0.10
        && (0.05..=0.70).contains(&wall.pitch_m)
    {
        initial.surface_pitch = wall.pitch_m.clamp(0.06, 0.70);
        println!(
            "generator surface proposal: corrugation pitch {:.3} m from {:.1} px",
            initial.surface_pitch, wall.stats.pitch_px
        );
    }
    if let Some(ceiling) = probes.iter().find(|probe| probe.name == "ceiling")
        && ceiling.is_sheen()
        && (0.10..=2.5).contains(&ceiling.pitch_m)
    {
        // The material form's broad ridge sits a quarter of the structural
        // pitch; its 4x fine secondary is then the observed sheet bump.
        initial.ceiling_pitch = (ceiling.pitch_m * 0.25).clamp(0.03, 0.80);
        println!(
            "generator ceiling proposal: sheen sheet {:.3} m from {:.1} px / {:.3} m structural",
            initial.ceiling_pitch, ceiling.stats.pitch_px, ceiling.pitch_m
        );
    }
    let mut proposal = String::new();
    if let Some((start, length, color, side)) =
        dzog_generators::image::red_segment(&target, &initial)
    {
        initial.sign_start = start;
        initial.sign_length = length;
        initial.sign_red = color;
        initial.side = if side < 0.0 { -1.0 } else { 1.0 };
        proposal = format!(
            "proposal red sign z {start:.2}..{:.2} colour [{:.4}, {:.4}, {:.4}]\n",
            start + length,
            color[0],
            color[1],
            color[2]
        );
        let side_name = if initial.side < 0.0 { "left" } else { "right" };
        proposal.push_str(&format!("proposal red wall: {side_name}\n"));
        print!("generator proposal red wall: {side_name}\n");
    }
    let mut camera_report = String::new();
    if let Some(camera) = dzog_generators::camera::estimate_camera(&target_rgba, WIDTH, HEIGHT) {
        // A one-point corridor does not determine fov; do not overwrite the
        // photometric camera with an ambiguous line solve. Apply only when a
        // finite orthogonal family was actually observed.
        if camera.fov_observed {
            initial.camera_yaw = camera.yaw.clamp(-0.3, 0.3);
            initial.camera_pitch = camera.pitch.clamp(-0.6, 0.6);
            initial.camera_fov = camera.fov_deg.clamp(40.0, 110.0);
        }
        camera_report = format!(
            "camera proposal: yaw {:.3} pitch {:.3} fov {:.2}{} z_vp [{:.1}, {:.1}] x_vp [{:.1}, {:.1}] support {} lines {}\n",
            camera.yaw,
            camera.pitch,
            camera.fov_deg,
            if camera.fov_observed {
                ""
            } else {
                " (prior; one-point)"
            },
            camera.z_vp[0],
            camera.z_vp[1],
            camera.x_vp[0],
            camera.x_vp[1],
            camera.support,
            camera.lines
        );
        print!("generator {camera_report}");
    }
    let initial_pixels = oracle.render(&initial, WIDTH, HEIGHT)?;
    save_rgba(out.join("initial.png"), &initial_pixels)?;
    let initial_score = target.score(&initial_pixels, WIDTH, HEIGHT);

    let (fitted_seed, history) = if let Some(path) = &seed_arg {
        let text = fs::read_to_string(path).map_err(|error| format!("seed file: {error}"))?;
        let seed = CorridorSeed::from_encoded(text.trim())?;
        println!("generator: rendering saved seed {path}");
        (seed, Vec::new())
    } else {
        println!(
            "generator: fitting {} -> {}x{} for {passes} passes",
            target_arg.as_deref().unwrap_or("hidden reference"),
            WIDTH,
            HEIGHT
        );
        let result = fit(&mut oracle, &target, &initial, passes)?;
        (result.seed, result.history)
    };
    let fitted_pixels = oracle.render(&fitted_seed, WIDTH, HEIGHT)?;
    save_rgba(out.join("fitted.png"), &fitted_pixels)?;
    if pursue {
        let report = dzog_generators::pursuit::pursue(
            &mut oracle,
            &target,
            &target_rgba,
            WIDTH,
            HEIGHT,
            &fitted_seed,
            sections,
        )?;
        let scene = dzog_generators::build_with_patches(&fitted_seed, &report.patches);
        let pursuit_pixels = oracle.render_scene(&scene, WIDTH, HEIGHT)?;
        save_rgba(out.join("pursuit_final.png"), &pursuit_pixels)?;
        let mut compare = image::RgbaImage::new(WIDTH * 3, HEIGHT);
        for (index, pixels) in [&target_rgba, &fitted_pixels, &pursuit_pixels]
            .into_iter()
            .enumerate()
        {
            let panel = image::RgbaImage::from_raw(WIDTH, HEIGHT, pixels.clone())
                .ok_or_else(|| "panel buffer".to_string())?;
            image::imageops::replace(&mut compare, &panel, (index as i64) * WIDTH as i64, 0);
        }
        compare
            .save(out.join("pursuit_compare.png"))
            .map_err(|error| format!("pursuit compare png: {error}"))?;
        let mut metrics = String::new();
        metrics.push_str(&format!("initial_total {:.4}\n", report.initial_total));
        metrics.push_str(&format!("final_total {:.4}\n", report.final_total));
        metrics.push_str(&format!("holdout_before {:.4}\n", report.holdout_before));
        metrics.push_str(&format!("holdout_after {:.4}\n", report.holdout_after));
        metrics.push_str(&format!(
            "accepted {} attempted {}\n",
            report.accepted, report.attempted
        ));
        for (index, patch) in report.patches.iter().enumerate() {
            metrics.push_str(&format!(
                "patch {index} min [{:.3}, {:.3}, {:.3}] max [{:.3}, {:.3}, {:.3}] albedo [{:.3}, {:.3}, {:.3}]\n",
                patch.min[0], patch.min[1], patch.min[2],
                patch.max[0], patch.max[1], patch.max[2],
                patch.albedo[0], patch.albedo[1], patch.albedo[2]
            ));
        }
        fs::write(out.join("pursuit_metrics.txt"), &metrics)
            .map_err(|error| format!("pursuit metrics: {error}"))?;
        println!(
            "generator pursuit: {:.4} -> {:.4}, holdout {:.4} -> {:.4}, {} sections accepted of {} attempted",
            report.initial_total,
            report.final_total,
            report.holdout_before,
            report.holdout_after,
            report.accepted,
            report.attempted
        );
        println!(
            "generator pursuit images {}/pursuit_final.png pursuit_compare.png",
            out.display()
        );
        return Ok(());
    }
    let fitted_score = target.score(&fitted_pixels, WIDTH, HEIGHT);

    let mut compare = image::RgbaImage::new(WIDTH * 3, HEIGHT);
    for (index, pixels) in [&target_rgba, &initial_pixels, &fitted_pixels]
        .into_iter()
        .enumerate()
    {
        let panel = image::RgbaImage::from_raw(WIDTH, HEIGHT, pixels.clone())
            .ok_or_else(|| "panel buffer".to_string())?;
        image::imageops::replace(&mut compare, &panel, (index as i64) * WIDTH as i64, 0);
    }
    compare
        .save(out.join("compare.png"))
        .map_err(|error| format!("compare png: {error}"))?;

    let improvement = if initial_score.total > 0.0 {
        (initial_score.total - fitted_score.total) / initial_score.total * 100.0
    } else {
        0.0
    };
    let mut report = String::new();
    report.push_str(
        "provenance structure=Observed(vanishing geometry) \
appearance=Observed(region proposal) surface=Observed(oriented probe) \
style+light=Inferred(fit)\n",
    );
    report.push_str(&probe_report);
    report.push_str(&camera_report);
    report.push_str(&proposal);
    if let Some(reference) = reference {
        report.push_str(&format!("reference_seed {}\n", describe(&reference)));
    }
    report.push_str(&format!(
        "initial_seed {}\ninitial rgb {:.4} edge {:.4} chroma {:.4} total {:.4}\n",
        describe(&initial),
        initial_score.rgb,
        initial_score.edge,
        initial_score.chroma,
        initial_score.total
    ));
    report.push_str(&format!("fitted_seed {}\n", describe(&fitted_seed)));
    report.push_str(&format!(
        "fitted rgb {:.4} edge {:.4} chroma {:.4} total {:.4}\nimprovement {:.2}%\naccepted_moves {}\n",
        fitted_score.rgb,
        fitted_score.edge,
        fitted_score.chroma,
        fitted_score.total,
        improvement,
        history.len()
    ));
    for (name, total) in &history {
        report.push_str(&format!("accept {name} total {total:.4}\n"));
    }
    fs::write(out.join("metrics.txt"), &report).map_err(|error| format!("metrics: {error}"))?;
    fs::write(
        out.join("fitted_seed.txt"),
        format!("{}\n", fitted_seed.encode()),
    )
    .map_err(|error| format!("fitted seed: {error}"))?;

    println!(
        "generator initial: rgb {:.4} edge {:.4} chroma {:.4} total {:.4}",
        initial_score.rgb, initial_score.edge, initial_score.chroma, initial_score.total
    );
    println!(
        "generator fitted:  rgb {:.4} edge {:.4} chroma {:.4} total {:.4}",
        fitted_score.rgb, fitted_score.edge, fitted_score.chroma, fitted_score.total
    );
    println!(
        "generator improvement {improvement:.2}% over {} accepted moves",
        history.len()
    );
    println!(
        "generator images {}/target.png initial.png fitted.png compare.png",
        out.display()
    );
    Ok(())
}

fn save(path: impl AsRef<Path>, image: &image::RgbaImage) -> Result<(), String> {
    image.save(path).map_err(|error| format!("png: {error}"))
}

fn save_rgba(path: impl AsRef<Path>, rgba: &[u8]) -> Result<(), String> {
    image::save_buffer(path, rgba, WIDTH, HEIGHT, image::ColorType::Rgba8)
        .map_err(|error| format!("png: {error}"))
}
