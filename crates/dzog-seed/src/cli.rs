//! `dzog-gen seed` — enfold a bundle into the Implicate Seed and inspect it.
//!
//! Every verb is Rust and reads the same core record the renderer will read.

use std::path::Path;

use sha2::{Digest, Sha256};

use rheo_dzog::implicate::ImplicateSeed;
use crate::{EnfoldOptions, audit_holdout, enfold_bundle};

pub fn run(args: &[String]) -> Result<(), String> {
    match args {
        [verb, bundle, out, rest @ ..] if verb == "enfold" => enfold(bundle, out, rest),
        [verb, bundle, rest @ ..] if verb == "calibrate" => calibrate(bundle, rest),
        [verb, path, rest @ ..] if verb == "inspect" => inspect(path, rest),
        [verb, bundle, seed, rest @ ..] if verb == "audit" => audit(bundle, seed, rest),
        [verb, seed, out] if verb == "shuffle" => shuffle(seed, out),
        [verb, seed, rest @ ..] if verb == "biome-unfold" => biome_unfold(seed, rest),
        [verb, bundle, rest @ ..] if verb == "assess" => assess(bundle, rest),
        [verb, bundle, rest @ ..] if verb == "factor-graph" => factor_graph(bundle, rest),
        [verb, bundle, rest @ ..] if verb == "observe" => observe(bundle, rest),
        [verb, bundle, rest @ ..] if verb == "wholeness" => wholeness(bundle, rest),
        [verb, rest @ ..] if verb == "observe-calibrate" => observe_calibrate(rest),
        [verb, rest @ ..] if verb == "moments" => moments(rest),
        [verb, rest @ ..] if verb == "capture-controls" => capture_controls(rest),
        [verb, seed, rest @ ..] if verb == "agreement" => agreement(seed, rest),
        _ => Err(
            "usage: dzog-gen seed <enfold <bundle> <out.seed> [options] | calibrate <bundle> [--scales] | inspect <seed> [--json] | audit <bundle> <seed> [options] | shuffle <seed> <out.seed> | biome-unfold <seed> [--from K] [--to K] [--swap-source] [--json] | assess <bundle> [--json] [--max-points N] [--no-calibrate] | factor-graph <bundle> [--json] [--sigma PX] [--max-iterations N] [--associate] [--association-radius M] [--association-reprojection PX] | --pixel-tracks [--pixel-min-ncc F] [--pixel-search-radius N] [--pixel-grid-stride N] [--pixel-max-tracks N] [--pixel-max-new N] [--prune-view-support N] [--holdout-mod N --holdout-phase P] [--max-points N] [--no-calibrate] | observe <bundle> [--json] [--fps F] [--max-points N] [--no-calibrate] | wholeness <bundle> [--json] [--ablate CHANNEL] [--shuffle-frames] [--fps F] [--max-points N] [--no-calibrate] | observe-calibrate <bundle>... [--split F] [--json] [--fps F] [--max-points N] [--no-calibrate] | moments [--json] [--seed <path>] | agreement <seed> [--json] | capture-controls [--json]>"
                .into(),
        ),
    }
}

fn enfold(bundle: &str, out: &str, rest: &[String]) -> Result<(), String> {
    let mut options = EnfoldOptions::default();
    let mut index = 0;
    while index < rest.len() {
        if rest[index] == "--flat-heat" {
            options.flat_heat = true;
            index += 1;
            continue;
        }
        let value = rest
            .get(index + 1)
            .ok_or_else(|| format!("{} needs a value", rest[index]))?;
        match rest[index].as_str() {
            "--voxel" => options.voxel = parse(value, "--voxel")?,
            "--stride" => options.stride = parse(value, "--stride")?,
            "--quantile" => options.quantile = parse(value, "--quantile")?,
            "--levels" => options.levels = parse(value, "--levels")?,
            "--max-atoms" => options.max_atoms = parse(value, "--max-atoms")?,
            "--max-motors" => options.max_motors = parse(value, "--max-motors")?,
            "--min-observations" => options.min_observations = parse(value, "--min-observations")?,
            "--motor-radius" => options.motor_radius = parse(value, "--motor-radius")?,
            "--view-mod" => options.view_mod = parse(value, "--view-mod")?,
            "--view-phase" => options.view_phase = parse(value, "--view-phase")?,
            other => return Err(format!("unknown seed option {other}")),
        }
        index += 2;
    }
    let bundle = std::fs::read(bundle).map_err(|error| error.to_string())?;
    let seed = enfold_bundle(&bundle, &options)?;
    let bytes = seed.encode()?;
    std::fs::write(Path::new(out), &bytes).map_err(|error| error.to_string())?;
    print_stats(&seed);
    println!("wrote {out} ({} bytes)", bytes.len());
    Ok(())
}


fn audit(bundle: &str, seed: &str, rest: &[String]) -> Result<(), String> {
    let mut options = EnfoldOptions::default();
    let mut view_mod = 2usize;
    let mut view_phase = 1usize;
    let mut control: Option<String> = None;
    let mut json = false;
    let mut index = 0;
    while index < rest.len() {
        if rest[index] == "--json" {
            json = true;
            index += 1;
            continue;
        }
        let value = rest
            .get(index + 1)
            .ok_or_else(|| format!("{} needs a value", rest[index]))?;
        match rest[index].as_str() {
            "--stride" => options.stride = parse(value, "--stride")?,
            "--quantile" => options.quantile = parse(value, "--quantile")?,
            "--voxel" => options.voxel = parse(value, "--voxel")?,
            "--view-mod" => view_mod = parse(value, "--view-mod")?,
            "--view-phase" => view_phase = parse(value, "--view-phase")?,
            "--control" => control = Some(value.clone()),
            other => return Err(format!("unknown audit option {other}")),
        }
        index += 2;
    }
    let bundle_bytes = std::fs::read(bundle).map_err(|error| error.to_string())?;
    let seed_bytes = std::fs::read(seed).map_err(|error| error.to_string())?;
    let seed = ImplicateSeed::decode(&seed_bytes)?;
    let report = audit_holdout(&bundle_bytes, &seed, &options, view_mod, view_phase)?;
    let coverage = report.coverage();
    let sign = report.sign_agreement();
    if json {
        let summary = |row: &crate::enfold::HoldoutAudit| {
            serde_json::json!({
                "views": row.views,
                "samples": row.samples,
                "cells": row.cells,
                "covered_cells": row.covered_cells,
                "coverage": row.coverage(),
                "envelope_cells": row.envelope_cells,
                "covered_envelope_cells": row.covered_envelope_cells,
                "envelope_coverage": row.envelope_coverage(),
                "raw_outlier_cells": row.raw_outlier_cells(),
                "raw_outlier_fraction": row.raw_outlier_fraction(),
                "envelope_excluded_cells": row.envelope_excluded_cells(),
                "envelope_excluded_fraction": row.envelope_excluded_fraction(),
                "covered_samples": row.covered_samples,
                "sign_agree": row.sign_agree,
                "sign_agreement": row.sign_agreement(),
                "plane_rms": row.plane_rms,
                "detail": {
                    "samples": row.detail_samples,
                    "covered": row.detail_covered,
                    "coverage": row.detail_coverage(),
                    "plane_rms": row.detail_plane_rms(),
                    "normal_mean": row.detail_normal_mean(),
                    "normal_agreement": row.detail_normal_agreement(),
                    "normal_agree": row.detail_normal_agree,
                    "normal_count": row.detail_normal_count,
                },
            })
        };
        let hex = |bytes: &[u8]| -> String {
            bytes.iter().map(|byte| format!("{byte:02x}")).collect()
        };
        let provenance = |bytes: &[u8], seed: &ImplicateSeed| {
            serde_json::json!({
                "sha256": format!("{:x}", Sha256::digest(bytes)),
                "source_digest": hex(&seed.source_digest),
                "levels": seed.levels,
                "atoms": seed.atoms.len(),
                "motors": seed.motors.len(),
                "materials": seed.materials.len(),
                "rooms": seed.rooms.len(),
                "features": seed.features.len(),
                "bound": seed.biome.is_some(),
            })
        };
        let mut output = serde_json::json!({
            "schema": "rheo-seed-audit/1",
            "view_mod": view_mod,
            "view_phase": view_phase,
            "seed": provenance(&seed_bytes, &seed),
            "report": summary(&report),
        });
        if let Some(control_path) = control {
            let control_bytes = std::fs::read(&control_path).map_err(|error| error.to_string())?;
            let control_seed = ImplicateSeed::decode(&control_bytes)?;
            let control_report =
                audit_holdout(&bundle_bytes, &control_seed, &options, view_mod, view_phase)?;
            let coverage_delta = report.detail_coverage() - control_report.detail_coverage();
            let plane_gain = control_report.detail_plane_rms() - report.detail_plane_rms();
            let margins = serde_json::json!({
                "coverage": report.coverage() - control_report.coverage(),
                "envelope_coverage": report.envelope_coverage() - control_report.envelope_coverage(),
                "sign_agreement": report.sign_agreement() - control_report.sign_agreement(),
                "plane_rms_gain": control_report.plane_rms - report.plane_rms,
                "detail_coverage": coverage_delta,
                "detail_plane_rms_gain": plane_gain,
                "detail_normal_agreement": report.detail_normal_agreement() - control_report.detail_normal_agreement(),
            });
            output["control"] = summary(&control_report);
            output["control_seed"] = provenance(&control_bytes, &control_seed);
            output["margins"] = margins;
            output["differential"] = serde_json::json!({
                "detail_coverage_delta": coverage_delta,
                "plane_gain": plane_gain,
                "min_detail_coverage_delta": 0.015,
                "min_plane_gain": 0.002,
                "pass": coverage_delta >= 0.015 && plane_gain >= 0.002,
            });
        }
        println!(
            "{}",
            serde_json::to_string_pretty(&output).map_err(|error| error.to_string())?
        );
        return Ok(());
    }
    println!(
        "holdout: {} views, {} samples, {} cells",
        report.views, report.samples, report.cells
    );
    let envelope = report.envelope_coverage();
    println!(
        "coverage {:.4} raw ({} / {} cells); envelope {:.4} ({} / {}) {}",
        coverage,
        report.covered_cells,
        report.cells,
        envelope,
        report.covered_envelope_cells,
        report.envelope_cells,
        if envelope >= 0.99 { "PASS" } else { "FAIL" }
    );
    println!(
        "raw outliers: {} / {} cells uncovered ({:.4}); envelope-excluded {} / {} cells ({:.4}); envelope uncovered {}; raw coverage {:.4}",
        report.raw_outlier_cells(),
        report.cells,
        report.raw_outlier_fraction(),
        report.envelope_excluded_cells(),
        report.cells,
        report.envelope_excluded_fraction(),
        report.envelope_outlier_cells(),
        coverage
    );
    println!(
        "contact-sign agreement {:.4} ({} / {}) {}",
        sign,
        report.sign_agree,
        report.covered_samples,
        if sign >= 0.95 { "PASS" } else { "FAIL" }
    );
    println!("plane rms {:.4} m", report.plane_rms);
    println!(
        "detail: {} samples, coverage {:.4} ({}), plane rms {:.4} m, normal mean {:.4} agree {:.4} ({}/{})",
        report.detail_samples,
        report.detail_coverage(),
        report.detail_covered,
        report.detail_plane_rms(),
        report.detail_normal_mean(),
        report.detail_normal_agreement(),
        report.detail_normal_agree,
        report.detail_normal_count
    );
    if let Some(control_path) = control {
        let control_bytes = std::fs::read(&control_path).map_err(|error| error.to_string())?;
        let control_seed = ImplicateSeed::decode(&control_bytes)?;
        let control_report =
            audit_holdout(&bundle_bytes, &control_seed, &options, view_mod, view_phase)?;
        let coverage_delta = report.detail_coverage() - control_report.detail_coverage();
        let plane_gain = control_report.detail_plane_rms() - report.detail_plane_rms();
        // Differential structural gate: heat-selected sampling must beat the
        // matched-budget flat-heat control on high-curvature held-out cells.
        let coverage_pass = coverage_delta >= 0.015;
        let plane_pass = plane_gain >= 0.002;
        println!(
            "structural gate vs {control_path}: detail coverage {coverage_delta:+.4} (>= 0.015) {}; plane gain {plane_gain:+.4} m (>= 0.002) {} => {}",
            if coverage_pass { "PASS" } else { "FAIL" },
            if plane_pass { "PASS" } else { "FAIL" },
            if coverage_pass && plane_pass { "PASS" } else { "FAIL" }
        );
    }
    Ok(())
}

/// Scramble the motor relation while keeping each scale's histogram: rotate
/// translations and rotors within a scale. The atoms are untouched, so the
/// seed-level detail gate stays identical; this is the unfoldment control.
fn shuffle(seed_path: &str, out: &str) -> Result<(), String> {
    let bytes = std::fs::read(seed_path).map_err(|error| error.to_string())?;
    let mut seed = ImplicateSeed::decode(&bytes)?;
    let mut by_scale: std::collections::BTreeMap<u8, Vec<usize>> =
        std::collections::BTreeMap::new();
    for (index, motor) in seed.motors.iter().enumerate() {
        by_scale.entry(motor.scale).or_default().push(index);
    }
    for indices in by_scale.values() {
        if indices.len() < 2 {
            continue;
        }
        let first_translation = seed.motors[indices[0]].translation;
        let first_rotor = seed.motors[indices[0]].rotor;
        for window in indices.windows(2) {
            seed.motors[window[0]].translation = seed.motors[window[1]].translation;
            seed.motors[window[0]].rotor = seed.motors[window[1]].rotor;
        }
        let last = *indices.last().unwrap();
        seed.motors[last].translation = first_translation;
        seed.motors[last].rotor = first_rotor;
    }
    let encoded = seed.encode()?;
    std::fs::write(Path::new(out), &encoded).map_err(|error| error.to_string())?;
    println!(
        "shuffled {} motors by scale; wrote {out} ({} bytes)",
        seed.motors.len(),
        encoded.len()
    );
    Ok(())
}

fn calibrate(bundle: &str, rest: &[String]) -> Result<(), String> {
    let bytes = std::fs::read(bundle).map_err(|error| error.to_string())?;
    let calibration = crate::calibrate::calibrate_bundle(&bytes)?;
    let report = &calibration.report;
    println!(
        "calibration: {} views, {} pairs, {} edges, {} components, scale {:.4}..{:.4}",
        report.views,
        report.pairs,
        report.edges_used,
        report.components,
        report.scale_min,
        report.scale_max
    );
    println!(
        "range log-ratio: before median {:.4}, after median {:.4}, rms {:.4}",
        report.before_median_abs_log_ratio,
        report.median_abs_log_residual,
        report.rms_log_residual
    );
    if rest.iter().any(|arg| arg == "--scales") {
        let scales: Vec<String> = calibration
            .scales
            .iter()
            .map(|(name, scale)| format!("{name}={scale:.4}"))
            .collect();
        println!("{}", scales.join(" "));
    }
    Ok(())
}

fn agreement(seed_path: &str, rest: &[String]) -> Result<(), String> {
    let bytes = std::fs::read(seed_path).map_err(|error| error.to_string())?;
    let seed = ImplicateSeed::decode(&bytes)?;
    let name = Path::new(seed_path)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("seed");
    let gate = rheo_dzog::agreement::moment_agreement_gate(name, &seed)?;
    gate.validate()?;
    if rest.iter().any(|arg| arg == "--json") {
        println!(
            "{}",
            serde_json::to_string_pretty(&gate).map_err(|error| error.to_string())?
        );
        return Ok(());
    }
    println!(
        "fixture {}: {} probes, {} lights, {} regions, {} occluders, full image {}x{} hits {}",
        gate.fixture,
        gate.probes,
        gate.lights,
        gate.regions,
        gate.occluders,
        gate.full_image_dims[0],
        gate.full_image_dims[1],
        gate.full_image_hits
    );
    for moment in &gate.moments {
        println!(
            "  {:?}: error {:.4} (tol {:.3}) image_max {:.4} full_image {:.4}/{:.4} temporal {:.4} (tol {:.3}) bias {:+.4} verdict {:?} | analytic p50 {:.5} ms p95 {:.5} ms ref p50 {:.4} ms p95 {:.4} ms",
            moment.kind,
            moment.error,
            moment.tolerance,
            moment.image_max_error,
            moment.full_image_mae,
            moment.full_image_max_error,
            moment.temporal_error,
            moment.temporal_tolerance,
            moment.energy_bias,
            moment.verdict,
            moment.analytic_ms_p50,
            moment.analytic_ms_p95,
            moment.reference_ms_p50,
            moment.reference_ms_p95
        );
    }
    Ok(())
}

fn capture_controls(rest: &[String]) -> Result<(), String> {
    let mut json = false;
    for arg in rest {
        match arg.as_str() {
            "--json" => json = true,
            other => return Err(format!("unknown capture-controls option {other}")),
        }
    }
    let mut rows = Vec::new();
    for (label, evidence) in rheo_dzog::capture::synthetic_capture_controls() {
        match rheo_dzog::capture::assess_capture(&evidence) {
            Ok(model) => {
                let subspace = rheo_dzog::capture::ProjectionSubspace::from_model(&model);
                rows.push(serde_json::json!({
                    "label": label,
                    "model": model,
                    "subspace": subspace,
                }));
            }
            Err(error) => {
                rows.push(serde_json::json!({
                    "label": label,
                    "error": error,
                }));
            }
        }
    }
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&rows).map_err(|error| error.to_string())?
        );
    } else {
        for row in &rows {
            let label = row["label"].as_str().unwrap_or("?");
            if let Some(error) = row.get("error").and_then(|v| v.as_str()) {
                println!("{label}: ERROR {error}");
            } else {
                let model = &row["model"];
                let subspace = &row["subspace"];
                println!(
                    "{label}: views {} points {} center_w {:.3} plane_rank {} geometry_rank {} motion_rank {} incidence {:.4} confidence {:.3} subspace {} refusal {:?}",
                    model["views"],
                    model["points"],
                    model["center_w"].as_f64().unwrap_or(0.0),
                    model["plane_rank"],
                    model["geometry_rank"],
                    model["motion_rank"],
                    model["incidence_rms_m"].as_f64().unwrap_or(0.0),
                    model["confidence"].as_f64().unwrap_or(0.0),
                    subspace["kind"].as_str().unwrap_or("?"),
                    model["refusal"].as_str(),
                );
            }
        }
    }
    Ok(())
}

fn moments(rest: &[String]) -> Result<(), String> {
    let moments = rheo_dzog::transport_moment::transport_moment_registry();
    rheo_dzog::transport_moment::validate_transport_moment_registry(&moments)?;
    let seed_path = rest.windows(2).find_map(|pair| {
        (pair[0] == "--seed").then(|| pair[1].clone())
    });
    let closures = match seed_path.as_deref() {
        Some(path) => {
            let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
            let seed = ImplicateSeed::decode(&bytes)?;
            Some((
                rheo_dzog::transport_moment::AerialHazeClosure::from_seed(&seed),
                rheo_dzog::transport_moment::MaterialClosure::from_seed(&seed),
                rheo_dzog::transport_moment::LightingClosure::from_seed(&seed),
            ))
        }
        None => None,
    };
    if rest.iter().any(|arg| arg == "--json") {
        match closures {
            Some((haze, material, lighting)) => {
                let value = serde_json::json!({
                    "moments": moments,
                    "aerial_haze_closure": haze,
                    "material_closure": material,
                    "lighting_closure": lighting,
                });
                println!(
                    "{}",
                    serde_json::to_string_pretty(&value).map_err(|error| error.to_string())?
                );
            }
            None => {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&moments).map_err(|error| error.to_string())?
                );
            }
        }
        return Ok(());
    }
    println!("transport moments: {} (all default enabled)", moments.len());
    for moment in &moments {
        println!(
            "  {} [{}]: enabled {} default {} shared-support {} seed-derived {} provenance {} priors {}",
            moment.id,
            match moment.kind {
                rheo_dzog::transport_moment::TransportMomentKind::ContactAo => "contact_ao",
                rheo_dzog::transport_moment::TransportMomentKind::AerialHaze => "aerial_haze",
                rheo_dzog::transport_moment::TransportMomentKind::MaterialFormReflectance => "material_form_reflectance",
                rheo_dzog::transport_moment::TransportMomentKind::SkyAmbient => "sky_ambient",
                rheo_dzog::transport_moment::TransportMomentKind::LuminaireFlux => "luminaire_flux",
            },
            moment.enabled,
            moment.enabled_by_default,
            moment.reads_shared_support,
            moment.seed_derived,
            moment.provenance.label(),
            moment.fixed_priors.len()
        );
    }
    if let Some((haze, material, lighting)) = closures {
        println!(
            "seed haze closure: path {:.3} m openness {:.3} -> start {:.3} m extinction {:.4}/m max {:.3} gain {:.3}",
            haze.path_scale,
            haze.openness,
            haze.start_distance,
            haze.extinction,
            haze.max_scatter,
            haze.gain
        );
        println!(
            "seed material closure: luma {:.3} chroma {:.3} emission mean {:.3} peak {:.3} -> lamp mix {:.3} radiance {:.3} trim level {:.3} neutral {:.3}",
            material.material_luma,
            material.material_chroma,
            material.emission_mean,
            material.emission_peak,
            material.lamp_white_mix,
            material.lamp_radiance,
            material.trim_level,
            material.trim_neutral_tint
        );
        println!(
            "seed lighting closure: ambient [{:.3},{:.3},{:.3}] light gain {:.3} bounce {:.3} sky {:.3}",
            lighting.ambient[0], lighting.ambient[1], lighting.ambient[2],
            lighting.light_gain, lighting.bounce_gain, lighting.sky_gain
        );
    }
    Ok(())
}

fn factor_graph(bundle: &str, rest: &[String]) -> Result<(), String> {
    let mut capture = crate::capture::CaptureAssessOptions::default();
    let mut options = rheo_dzog::capture::FactorGraphOptions::default();
    let mut associate = false;
    let mut association = rheo_dzog::capture::LandmarkAssociationOptions::default();
    let mut pixel_tracks = false;
    let mut tracks = crate::tracks::PixelTrackOptions::default();
    let mut prune_views: Option<usize> = None;
    let mut holdout: Option<(usize, usize)> = None;
    let mut calibrate_rolling = false;
    let mut json = false;
    let mut index = 0usize;
    while index < rest.len() {
        match rest[index].as_str() {
            "--json" => {
                json = true;
                index += 1;
            }
            "--associate" => {
                associate = true;
                index += 1;
            }
            "--pixel-tracks" => {
                pixel_tracks = true;
                index += 1;
            }
            "--factor-huber" => {
                let value = rest.get(index + 1).ok_or("--factor-huber needs a value")?;
                options.huber_delta_px = parse(value, "--factor-huber")?;
                index += 2;
            }
            "--factor-outlier" => {
                let value = rest.get(index + 1).ok_or("--factor-outlier needs a value")?;
                options.outlier_threshold_px = parse(value, "--factor-outlier")?;
                index += 2;
            }
            "--factor-radial-k1" => {
                let value = rest
                    .get(index + 1)
                    .ok_or("--factor-radial-k1 needs a value")?;
                options.radial_k1 = parse(value, "--factor-radial-k1")?;
                index += 2;
            }
            "--factor-focal-scale" => {
                let value = rest
                    .get(index + 1)
                    .ok_or("--factor-focal-scale needs a value")?;
                options.focal_scale = parse(value, "--factor-focal-scale")?;
                index += 2;
            }
            "--factor-rolling-shutter-ms" => {
                let value = rest
                    .get(index + 1)
                    .ok_or("--factor-rolling-shutter-ms needs a value")?;
                let ms: f32 = parse(value, "--factor-rolling-shutter-ms")?;
                options.rolling_shutter_readout_s = ms / 1000.0;
                index += 2;
            }
            "--factor-frame-fps" => {
                let value = rest
                    .get(index + 1)
                    .ok_or("--factor-frame-fps needs a value")?;
                let fps: f32 = parse(value, "--factor-frame-fps")?;
                if !fps.is_finite() || fps <= 0.0 {
                    return Err("--factor-frame-fps must be finite and positive".into());
                }
                options.rolling_shutter_frame_s = 1.0 / fps;
                index += 2;
            }
            "--factor-optimize-focal" => {
                options.optimize_focal_scale = true;
                index += 1;
            }
            "--factor-optimize-radial" => {
                options.optimize_radial_k1 = true;
                index += 1;
            }
            "--factor-calibrate-rolling" => {
                calibrate_rolling = true;
                index += 1;
            }
            "--holdout-mod" => {
                let value = rest
                    .get(index + 1)
                    .ok_or("--holdout-mod needs a value")?;
                let modulus = parse(value, "--holdout-mod")?;
                holdout = Some((modulus, 0));
                index += 2;
            }
            "--holdout-phase" => {
                let value = rest
                    .get(index + 1)
                    .ok_or("--holdout-phase needs a value")?;
                let phase = parse(value, "--holdout-phase")?;
                let modulus = holdout.map(|(m, _)| m).unwrap_or(2);
                holdout = Some((modulus, phase));
                index += 2;
            }
            "--prune-view-support" => {
                let value = rest
                    .get(index + 1)
                    .ok_or("--prune-view-support needs a value")?;
                prune_views = Some(parse(value, "--prune-view-support")?);
                index += 2;
            }
            "--pixel-ambiguity-margin" => {
                let value = rest
                    .get(index + 1)
                    .ok_or("--pixel-ambiguity-margin needs a value")?;
                tracks.ambiguity_margin = parse(value, "--pixel-ambiguity-margin")?;
                index += 2;
            }
            "--pixel-backward-tol" => {
                let value = rest
                    .get(index + 1)
                    .ok_or("--pixel-backward-tol needs a value")?;
                tracks.backward_tol_px = parse(value, "--pixel-backward-tol")?;
                index += 2;
            }
            "--pixel-distance-penalty" => {
                let value = rest
                    .get(index + 1)
                    .ok_or("--pixel-distance-penalty needs a value")?;
                tracks.distance_penalty = parse(value, "--pixel-distance-penalty")?;
                index += 2;
            }
            "--pixel-epipolar-tol" => {
                let value = rest
                    .get(index + 1)
                    .ok_or("--pixel-epipolar-tol needs a value")?;
                tracks.epipolar_tol_px = parse(value, "--pixel-epipolar-tol")?;
                index += 2;
            }
            "--pixel-patch-radius" => {
                let value = rest
                    .get(index + 1)
                    .ok_or("--pixel-patch-radius needs a value")?;
                tracks.patch_radius = parse(value, "--pixel-patch-radius")?;
                index += 2;
            }
            "--pixel-min-ncc" => {
                let value = rest.get(index + 1).ok_or("--pixel-min-ncc needs a value")?;
                tracks.min_ncc = parse(value, "--pixel-min-ncc")?;
                index += 2;
            }
            "--pixel-search-radius" => {
                let value = rest
                    .get(index + 1)
                    .ok_or("--pixel-search-radius needs a value")?;
                tracks.search_radius = parse(value, "--pixel-search-radius")?;
                index += 2;
            }
            "--pixel-grid-stride" => {
                let value = rest
                    .get(index + 1)
                    .ok_or("--pixel-grid-stride needs a value")?;
                tracks.grid_stride = parse(value, "--pixel-grid-stride")?;
                index += 2;
            }
            "--pixel-max-tracks" => {
                let value = rest
                    .get(index + 1)
                    .ok_or("--pixel-max-tracks needs a value")?;
                tracks.max_tracks = parse(value, "--pixel-max-tracks")?;
                index += 2;
            }
            "--pixel-max-new" => {
                let value = rest
                    .get(index + 1)
                    .ok_or("--pixel-max-new needs a value")?;
                tracks.max_new_per_view = parse(value, "--pixel-max-new")?;
                index += 2;
            }
            "--pixel-max-missed" => {
                let value = rest
                    .get(index + 1)
                    .ok_or("--pixel-max-missed needs a value")?;
                tracks.max_missed_frames = parse(value, "--pixel-max-missed")?;
                index += 2;
            }
            "--pixel-max-reproj" => {
                let value = rest
                    .get(index + 1)
                    .ok_or("--pixel-max-reproj needs a value")?;
                tracks.max_reprojection_rms_px = parse(value, "--pixel-max-reproj")?;
                index += 2;
            }
            "--association-radius" => {
                let value = rest
                    .get(index + 1)
                    .ok_or("--association-radius needs a value")?;
                association.radius_m = parse(value, "--association-radius")?;
                index += 2;
            }
            "--association-reprojection" => {
                let value = rest
                    .get(index + 1)
                    .ok_or("--association-reprojection needs a value")?;
                association.reprojection_tol_px =
                    parse(value, "--association-reprojection")?;
                index += 2;
            }
            "--no-calibrate" => {
                capture.calibrate = false;
                index += 1;
            }
            "--max-points" => {
                let value = rest.get(index + 1).ok_or("--max-points needs a value")?;
                capture.max_points = parse(value, "--max-points")?;
                index += 2;
            }
            "--sigma" => {
                let value = rest.get(index + 1).ok_or("--sigma needs a value")?;
                options.sigma_px = parse(value, "--sigma")?;
                index += 2;
            }
            "--max-iterations" => {
                let value = rest.get(index + 1).ok_or("--max-iterations needs a value")?;
                options.max_iterations = parse(value, "--max-iterations")?;
                index += 2;
            }
            other => return Err(format!("unknown factor-graph option {other}")),
        }
    }
    if associate && pixel_tracks {
        return Err("factor-graph: choose --associate or --pixel-tracks, not both".into());
    }
    let bytes = std::fs::read(bundle).map_err(|error| error.to_string())?;
    let mut evidence = crate::capture::evidence_bundle(&bytes, &capture)?;
    let mut association_summary = None;
    let mut track_summary = None;
    if pixel_tracks {
        let (tracked, summary) = crate::tracks::track_bundle(&bytes, &capture, &tracks)?;
        evidence = tracked;
        track_summary = Some(summary);
    } else if associate {
        let (associated, summary) =
            rheo_dzog::capture::associate_capture_landmarks(&evidence, &association)?;
        evidence = associated;
        association_summary = Some(summary);
    }
    let prune_summary = if let Some(min_observations) = prune_views {
        let (pruned, summary) =
            rheo_dzog::capture::prune_sparse_views(&evidence, min_observations)?;
        evidence = pruned;
        Some(summary)
    } else {
        None
    };
    let holdout_report = if let Some((modulus, phase)) = holdout {
        Some(rheo_dzog::capture::evaluate_factor_graph_holdout(
            &evidence,
            &options,
            modulus,
            phase,
        )?)
    } else {
        None
    };
    let rolling_calibration = if calibrate_rolling {
        Some(rheo_dzog::capture::calibrate_factor_graph_rolling_shutter(
            &evidence,
            &options,
        )?)
    } else {
        None
    };
    let (_refined, summary) =
        rheo_dzog::capture::factor_graph_refine(&evidence, &options)?;
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "association": association_summary,
                "pixel_tracks": track_summary,
                "view_prune": prune_summary,
                "factor_graph": summary,
                "holdout": holdout_report,
                "rolling_shutter_calibration": rolling_calibration,
            }))
            .map_err(|error| error.to_string())?
        );
    } else {
        if let Some(report) = &holdout_report {
            println!(
                "holdout: {} train views, {} heldout views localized {}/{} ({} obs), rms {:.3} px median {:.3} max {:.3}; inliers {} (frac {:.3}, inlier rms {:.3}, median {:.3}) outliers {}, leaks {}",
                report.train_views,
                report.heldout_views,
                report.heldout_localized,
                report.heldout_views,
                report.heldout_observations,
                report.heldout_rms_px,
                report.heldout_median_px,
                report.heldout_max_px,
                report.heldout_inlier_observations,
                report.heldout_inlier_fraction,
                report.heldout_inlier_rms_px,
                report.heldout_inlier_median_px,
                report.heldout_outlier_observations,
                report.leak_observations
            );
            if let Some(refusal) = &report.refused {
                println!("holdout refusal: {refusal}");
            }
        }
        if let Some(calibration) = &rolling_calibration {
            println!(
                "rolling-shutter calibration: readout {:.3} ms (frame {:.3} ms), cost {:.3} -> {:.3} ({} evals, converged {})",
                calibration.readout_s * 1000.0,
                calibration.frame_s * 1000.0,
                calibration.initial_cost,
                calibration.final_cost,
                calibration.evaluations,
                calibration.converged
            );
        }
        if let Some(prune) = &prune_summary {
            println!(
                "view prune: kept {}/{} views (dropped {}), kept {}/{} landmarks above {} obs/view",
                prune.kept_views,
                prune.input_views,
                prune.dropped_views,
                prune.kept_points,
                prune.input_points,
                prune.min_observations
            );
        }
        if let Some(tracked) = &track_summary {
            println!(
                "pixel tracks: {} started, {} linked ({} obs, max {} views, mean ncc {:.3}, min {:.3}, triangulated {}, rejected {}, reprojection-rejected {}, per-view min {} max {})",
                tracked.tracks_started,
                tracked.linked_tracks,
                tracked.observations,
                tracked.max_views_per_track,
                tracked.mean_ncc,
                tracked.min_ncc,
                tracked.triangulated_tracks,
                tracked.rejected_matches,
                tracked.reprojection_rejected_tracks,
                tracked.observations_per_view.iter().copied().min().unwrap_or(0),
                tracked.observations_per_view.iter().copied().max().unwrap_or(0)
            );
        }
        if let Some(assoc) = &association_summary {
            println!(
                "association: {} points -> {} landmarks ({} linked >=2 views, max {} views, max distance {:.3} m, {} reprojection rejections)",
                assoc.input_points,
                assoc.output_landmarks,
                assoc.linked_landmarks,
                assoc.max_views_per_landmark,
                assoc.max_association_distance_m,
                assoc.reprojection_rejections
            );
        }
        println!(
            "factor graph: {} iterations, {} observations, {} pose vars, {} landmark vars, gauge {} (pinned view {})",
            summary.iterations,
            summary.observations,
            summary.pose_variables,
            summary.landmark_variables,
            summary.gauge_dimensions,
            summary.pinned_view
        );
        println!(
            "cost {:.3e} -> {:.3e}; rms {:.3} -> {:.3} px (median {:.3}, p90 {:.3}); pose rank {}/{}; condition {:.3}; converged {}",
            summary.initial_cost,
            summary.final_cost,
            summary.initial_rms_px,
            summary.final_rms_px,
            summary.median_axis_residual_px,
            summary.p90_axis_residual_px,
            summary.pose_rank,
            summary.pose_variables,
            summary.pose_condition_number,
            summary.converged
        );
        if let Some(refusal) = &summary.refused {
            println!("refusal: {refusal}");
        }
    }
    Ok(())
}

fn assess(bundle: &str, rest: &[String]) -> Result<(), String> {
    let mut options = crate::capture::CaptureAssessOptions::default();
    let mut json = false;
    let mut index = 0;
    while index < rest.len() {
        match rest[index].as_str() {
            "--json" => {
                json = true;
                index += 1;
            }
            "--no-calibrate" => {
                options.calibrate = false;
                index += 1;
            }
            "--max-points" => {
                let value = rest
                    .get(index + 1)
                    .ok_or("--max-points needs a value")?;
                options.max_points = parse(value, "--max-points")?;
                index += 2;
            }
            other => return Err(format!("unknown assess option {other}")),
        }
    }
    let bytes = std::fs::read(bundle).map_err(|error| error.to_string())?;
    let model = crate::capture::assess_bundle(&bytes, &options)?;
    let subspace = rheo_dzog::capture::ProjectionSubspace::from_model(&model);
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&model).map_err(|error| error.to_string())?
        );
    } else {
        println!(
            "capture: {} views, {} points, {} observations, provenance {}",
            model.views,
            model.points,
            model.observations,
            model.provenance.label()
        );
        println!(
            "center_w {:.3} (1 finite, 0 ideal); perspective rms {:.2} px, affine rms {:.2} px",
            model.center_w, model.perspective_rms_px, model.affine_rms_px
        );
        println!(
            "incidence rms {:.4} m; plane rank {}/3 span [{:.3}, {:.3}, {:.3}]; geometry rank {}/3 span [{:.3}, {:.3}, {:.3}]; motion rank {}/3",
            model.incidence_rms_m,
            model.plane_rank,
            model.normal_span[0],
            model.normal_span[1],
            model.normal_span[2],
            model.geometry_rank,
            model.geometry_span[0],
            model.geometry_span[1],
            model.geometry_span[2],
            model.motion_rank
        );
        println!(
            "motor closure {:.5}, route closure {:.5} (translation {:.3} m, rotation {:.3} rad); depth observability {:.3}; confidence {:.3}",
            model.motor_closure,
            model.route_closure,
            model.route_translation_m,
            model.route_rotation_rad,
            model.depth_observability,
            model.confidence
        );
        println!(
            "pose observability rank {}/6, min singular {:.3}, condition {:.3}",
            model.pose_observability_rank,
            model.pose_min_singular_value,
            model.pose_condition_number
        );
        println!(
            "subspace {:?} confidence {:.3} plane_normal [{:.3}, {:.3}, {:.3}] extrusion_axis [{:.3}, {:.3}, {:.3}]",
            subspace.kind,
            subspace.confidence,
            subspace.plane_normal[0],
            subspace.plane_normal[1],
            subspace.plane_normal[2],
            subspace.extrusion_axis[0],
            subspace.extrusion_axis[1],
            subspace.extrusion_axis[2]
        );
        if let Some(top) = model.projection_hypotheses.first() {
            println!(
                "projection hypotheses: top {:?} score {:.3} train_rms {:.3} heldout_rms {:.3} confidence {:.3} ({} ranked)",
                top.kind,
                top.score,
                top.train_rms_px,
                top.heldout_rms_px,
                top.confidence,
                model.projection_hypotheses.len()
            );
        }
        if let Some(boot) = model
            .projection_hypothesis_bootstrap
            .iter()
            .find(|b| model.projection_hypotheses.first().map(|h| h.kind) == Some(b.kind))
        {
            println!(
                "hypothesis bootstrap: {:?} n={} mean {:.4} px ci95 [{:.4}, {:.4}]",
                boot.kind, boot.resamples, boot.mean_heldout_rms_px, boot.ci95_low_px, boot.ci95_high_px
            );
        }
        if let Some(focal) = model.estimated_focal_px {
            println!("estimated focal: {:.2} px (planar homography calibration)", focal);
        }
        if let Some(observability) = &model.whitened_observability {
            println!(
                "whitened observability: rank {}/6, sigma {:.3} px, singular [{:.3} .. {:.3}], condition {:.3}, gauge_dim {}, obs_cov[0][0] {:.4}",
                observability.rank,
                observability.sigma_px,
                observability.singular_values[0],
                observability.singular_values[5],
                observability.condition_number,
                observability.gauge_basis.len(),
                observability.covariance[0][0]
            );
        }
        if let Some(refusal) = &model.refusal {
            println!("refusal: {refusal}");
        }
    }
    Ok(())
}

fn observe_calibrate(args: &[String]) -> Result<(), String> {
    let mut options = crate::observer::ObserverOptions::default();
    let mut split = 0.5f32;
    let mut json = false;
    let mut bundles: Vec<String> = Vec::new();
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--json" => {
                json = true;
                index += 1;
            }
            "--no-calibrate" => {
                options.capture.calibrate = false;
                index += 1;
            }
            "--split" => {
                let value = args.get(index + 1).ok_or("--split needs a value")?;
                split = parse(value, "--split")?;
                index += 2;
            }
            "--fps" => {
                let value = args.get(index + 1).ok_or("--fps needs a value")?;
                options.fps = parse(value, "--fps")?;
                index += 2;
            }
            "--max-points" => {
                let value = args.get(index + 1).ok_or("--max-points needs a value")?;
                options.capture.max_points = parse(value, "--max-points")?;
                index += 2;
            }
            other if other.starts_with("--") => {
                return Err(format!("unknown observe-calibrate option {other}"));
            }
            bundle => {
                bundles.push(bundle.to_string());
                index += 1;
            }
        }
    }
    if bundles.len() < 2 {
        return Err("observe-calibrate needs at least two bundle series".into());
    }
    let mut records = Vec::with_capacity(bundles.len());
    for bundle in &bundles {
        let bytes = std::fs::read(bundle).map_err(|error| error.to_string())?;
        records.push(crate::observer::observe_bundle(&bytes, &options)?);
    }
    let report =
        rheo_dzog::observer::evaluate_observer_holdout_multi(&records, split)?;
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "bundles": bundles,
                "series": records.len(),
                "frames": records.iter().map(|record| record.frames.len()).sum::<usize>(),
                "report": report,
            }))
            .map_err(|error| error.to_string())?
        );
    } else {
        println!(
            "multi-clip calibration: {} series, {} frames total, train {} / heldout {} frames",
            bundles.len(),
            records.iter().map(|record| record.frames.len()).sum::<usize>(),
            report.train_frames,
            report.heldout_frames
        );
        println!(
            "thresholds: confidence {:.2}, alpha {:.2}",
            report.confidence_threshold, report.alpha_threshold
        );
        println!(
            "precision/recall: train {:.3}/{:.3}, heldout {:.3}/{:.3}",
            report.train_precision,
            report.train_recall,
            report.heldout_precision,
            report.heldout_recall
        );
        println!(
            "leaks: world {} page {} provenance {} occlusion {}",
            report.heldout_world_leaks,
            report.heldout_page_leaks,
            report.heldout_provenance_mismatches,
            report.heldout_occlusion_mismatches
        );
    }
    Ok(())
}

fn observe(bundle: &str, rest: &[String]) -> Result<(), String> {
    let mut options = crate::observer::ObserverOptions::default();
    let mut json = false;
    let mut index = 0;
    while index < rest.len() {
        match rest[index].as_str() {
            "--json" => {
                json = true;
                index += 1;
            }
            "--no-calibrate" => {
                options.capture.calibrate = false;
                index += 1;
            }
            "--fps" => {
                let value = rest.get(index + 1).ok_or("--fps needs a value")?;
                options.fps = parse(value, "--fps")?;
                index += 2;
            }
            "--max-points" => {
                let value = rest.get(index + 1).ok_or("--max-points needs a value")?;
                options.capture.max_points = parse(value, "--max-points")?;
                index += 2;
            }
            other => return Err(format!("unknown observe option {other}")),
        }
    }
    let bytes = std::fs::read(bundle).map_err(|error| error.to_string())?;
    let record = crate::observer::observe_bundle(&bytes, &options)?;
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&record).map_err(|error| error.to_string())?
        );
    } else {
        println!(
            "observer: {} frames, schema {}, coverage {:.4}, mask coverage {}, observability {:.3}, provenance {}",
            record.frames.len(),
            record.schema,
            record.coverage,
            record
                .mask_coverage
                .map(|value| format!("{value:.4}"))
                .unwrap_or_else(|| "none".into()),
            record.observability,
            record.provenance.label()
        );
        println!(
            "capture: {} views, {} points, center_w {:.3}, confidence {:.3}, refusal {}",
            record.capture.views,
            record.capture.points,
            record.capture.center_w,
            record.capture.confidence,
            record.refusal.as_deref().unwrap_or("none")
        );
        println!(
            "route closure {:.5}, cycle detected {}, cycle closure {}",
            record.route_closure,
            record.cycle_detected,
            record
                .cycle_closure
                .map(|value| format!("{value:.5}"))
                .unwrap_or_else(|| "none".into())
        );
        let continuous = record.intervals.iter().filter(|interval| interval.continuous).count();
        println!(
            "intervals: {} total, {} continuous, {} missing masks",
            record.intervals.len(),
            continuous,
            record
                .intervals
                .iter()
                .filter(|interval| interval.mask_provenance.is_none())
                .count()
        );
        println!(
            "attachments: {}",
            record.attachments.len()
        );
        for attachment in &record.attachments {
            let active = attachment
                .pages
                .iter()
                .filter(|page| page.coverage > 0.0)
                .count();
            let mean_cov = if record.frames.is_empty() {
                0.0
            } else {
                attachment.pages.iter().map(|page| page.coverage).sum::<f32>()
                    / record.frames.len() as f32
            };
            println!(
                "  id {}: {} active pages, mean coverage {:.4}, occlusion {:.2}, local motor present {}, support planes {} materials {} features {} motors {} bands {}",
                attachment.id,
                active,
                mean_cov,
                attachment.occlusion_order,
                attachment.relation.local_motor.is_some(),
                attachment.support.planes.len(),
                attachment.support.materials.len(),
                attachment.support.features.len(),
                attachment.support.motors.len(),
                attachment.support.bands.len()
            );
        }
        if record.layers.len() >= 2 {
            let split = (record.layers.len() / 2).max(1);
            let report = rheo_dzog::observer::evaluate_observer_holdout(&record, split)?;
            println!(
                "holdout: train {} / heldout {} frames, thresholds conf {:.2} alpha {:.2}, train P/R {:.3}/{:.3}, heldout P/R {:.3}/{:.3}, leaks world {} page {} provenance {} occlusion {}",
                report.train_frames,
                report.heldout_frames,
                report.confidence_threshold,
                report.alpha_threshold,
                report.train_precision,
                report.train_recall,
                report.heldout_precision,
                report.heldout_recall,
                report.heldout_world_leaks,
                report.heldout_page_leaks,
                report.heldout_provenance_mismatches,
                report.heldout_occlusion_mismatches
            );
        }
        if let Some(layer) = record.layers.first() {
            use rheo_dzog::observer::{
                LAYER_DYNAMIC_WORLD, LAYER_HELD, LAYER_UNKNOWN, LAYER_VIEWPORT,
                LAYER_WORLD_STATIC,
            };
            println!(
                "layers: {} frames, {}x{}, first coverage world {:.3} viewport {:.3} held {:.3} dynamic {:.3} unknown {:.3}",
                record.layers.len(),
                layer.width,
                layer.height,
                layer.coverage[LAYER_WORLD_STATIC as usize],
                layer.coverage[LAYER_VIEWPORT as usize],
                layer.coverage[LAYER_HELD as usize],
                layer.coverage[LAYER_DYNAMIC_WORLD as usize],
                layer.coverage[LAYER_UNKNOWN as usize]
            );
        }
        if let Some(frame) = record.frames.first() {
            println!(
                "first frame: t {:.3}s step {:.3}s, center [{:.2}, {:.2}, {:.2}], attention {:?}, mask {:?}",
                frame.time_s,
                frame.step_s,
                frame.view.center[0],
                frame.view.center[1],
                frame.view.center[2],
                frame.attention,
                frame.mask.as_ref().map(|mask| mask.coverage)
            );
        }
    }
    Ok(())
}

fn biome_unfold(path: &str, rest: &[String]) -> Result<(), String> {
    use rheo_dzog::unfoldment::biome_continuation_report;
    let mut k_lo = -16i32;
    let mut k_hi = 64i32;
    let mut json = false;
    let mut swap_source = false;
    let mut index = 0usize;
    while index < rest.len() {
        match rest[index].as_str() {
            "--json" => {
                json = true;
                index += 1;
            }
            "--swap-source" => {
                swap_source = true;
                index += 1;
            }
            "--from" => {
                let value = rest.get(index + 1).ok_or("--from needs a value")?;
                k_lo = value
                    .parse::<i32>()
                    .map_err(|_| format!("invalid --from {value:?}"))?;
                index += 2;
            }
            "--to" => {
                let value = rest.get(index + 1).ok_or("--to needs a value")?;
                k_hi = value
                    .parse::<i32>()
                    .map_err(|_| format!("invalid --to {value:?}"))?;
                index += 2;
            }
            other => return Err(format!("unknown biome-unfold option {other}")),
        }
    }
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    let mut seed = ImplicateSeed::decode(&bytes)?;
    if swap_source {
        // Video-swap control: change only the source digest while keeping the
        // observed biome regions/contacts intact; inferred continuation must
        // differ.
        seed.source_digest[0] ^= 0x5a;
    }
    let report = biome_continuation_report(&seed, k_lo, k_hi)?;
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&report).map_err(|error| error.to_string())?
        );
    } else {
        let seq: Vec<String> = report
            .sequence
            .iter()
            .map(|id| id.to_string())
            .collect();
        println!(
            "biome unfold: regions {} bays {}..={} distinct {} transitions {} contact followed/breaks {}/{} max_run {} period {:?}",
            report.regions,
            report.k_lo,
            report.k_hi,
            report.distinct_regions,
            report.transitions,
            report.contact_followed,
            report.contact_breaks,
            report.max_run,
            report.period
        );
        println!("sequence: {}", seq.join(" "));
        println!("region materials: {:?}", report.region_materials);
        println!("region contacts: {:?}", report.region_contacts);
    }
    Ok(())
}

fn wholeness(bundle: &str, rest: &[String]) -> Result<(), String> {
    use rheo_dzog::observed_world::{OBSERVED_WORLD_SECTION, ObservedWorld};
    use rheo_dzog::wholeness::{
        ChannelAblation, fuse_wholeness_observed_world, shuffle_observer_frames,
    };
    let mut options = crate::observer::ObserverOptions::default();
    let mut json = false;
    let mut ablation = ChannelAblation::None;
    let mut shuffle_frames = false;
    let mut index = 0usize;
    while index < rest.len() {
        match rest[index].as_str() {
            "--json" => {
                json = true;
                index += 1;
            }
            "--shuffle-frames" => {
                shuffle_frames = true;
                index += 1;
            }
            "--no-calibrate" => {
                options.capture.calibrate = false;
                index += 1;
            }
            "--ablate" => {
                let value = rest.get(index + 1).ok_or("--ablate needs a value")?;
                ablation = ChannelAblation::from_name(value)
                    .ok_or_else(|| format!("unknown wholeness channel {value:?}"))?;
                index += 2;
            }
            "--fps" => {
                let value = rest.get(index + 1).ok_or("--fps needs a value")?;
                options.fps = parse(value, "--fps")?;
                index += 2;
            }
            "--max-points" => {
                let value = rest.get(index + 1).ok_or("--max-points needs a value")?;
                options.capture.max_points = parse(value, "--max-points")?;
                index += 2;
            }
            other => return Err(format!("unknown wholeness option {other}")),
        }
    }
    let bytes = std::fs::read(bundle).map_err(|error| error.to_string())?;
    let seed_bytes = rheo_bundle::read_section(&bytes, "implicate")
        .map_err(|error| format!("wholeness: no implicate section: {error}"))?;
    let seed = ImplicateSeed::decode(&seed_bytes)?;
    let record = crate::observer::observe_bundle(&bytes, &options)?;
    let record = if shuffle_frames {
        shuffle_observer_frames(&record)?
    } else {
        record
    };
    let world_bytes = rheo_bundle::read_section(&bytes, OBSERVED_WORLD_SECTION)
        .map_err(|error| format!("wholeness: no {OBSERVED_WORLD_SECTION} section: {error}"))?;
    let world = ObservedWorld::decode(&world_bytes)?;
    let fused = fuse_wholeness_observed_world(&seed, &world, &record, ablation)?;
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&fused).map_err(|error| error.to_string())?
        );
    } else {
        let hex = |d: &[u8; 32]| -> String {
            d[..8].iter().map(|b| format!("{b:02x}")).collect()
        };
        println!(
            "wholeness: {} regions {} contacts {} motors, ablation {}, provenance {}",
            fused.seed_biome.regions.len(),
            fused.seed_biome.contacts.len(),
            fused.seed_biome.motors.len(),
            fused.ablation.name(),
            fused.provenance.label()
        );
        println!(
            "digests: channel {} biome {} combined {} observer {}",
            hex(&fused.channel_digest),
            hex(&fused.biome_digest),
            hex(&fused.combined_digest),
            hex(&fused.observer_digest)
        );
        println!(
            "geometry/contacts: plane_rank {} geom_rank {} contacts {} aperture {:.3}; motion: rank {} flow {:.3} dynamic {:.3} cycle {}; appearance: mats {} rooms {} luma {:.3} forms panel/wood/stone {}/{}/{}; observer: mask {:?} attachments {} pages viewport/held {:.3}/{:.3}; events: frames {} intervals {} observed_pages {}; temporal: span {:.2}s edges {} biome_contacts {} motors {}",
            fused.channels.geometry_contacts.plane_rank,
            fused.channels.geometry_contacts.geometry_rank,
            fused.channels.geometry_contacts.contact_edges,
            fused.channels.geometry_contacts.mean_aperture,
            fused.channels.motion_parallax.motion_rank,
            fused.channels.motion_parallax.mean_flow_magnitude,
            fused.channels.motion_parallax.mean_dynamic_fraction,
            fused.channels.motion_parallax.cycle_detected,
            fused.channels.appearance_material.materials,
            fused.channels.appearance_material.rooms,
            fused.channels.appearance_material.mean_luma,
            fused.channels.appearance_material.panel_forms,
            fused.channels.appearance_material.wood_forms,
            fused.channels.appearance_material.masonry_forms,
            fused.channels.observer_separation.mask_coverage,
            fused.channels.observer_separation.attachments,
            fused.channels.observer_separation.viewport_pages,
            fused.channels.observer_separation.held_pages,
            fused.channels.persistent_events.frame_count,
            fused.channels.persistent_events.intervals,
            fused.channels.persistent_events.observed_page_refs,
            fused.channels.temporal_recurrence.time_span_s,
            fused.channels.temporal_recurrence.room_neighbor_edges,
            fused.channels.temporal_recurrence.biome_contacts,
            fused.channels.temporal_recurrence.biome_motors,
        );
    }
    Ok(())
}

fn inspect(path: &str, rest: &[String]) -> Result<(), String> {
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    let seed = ImplicateSeed::decode(&bytes)?;
    if rest.contains(&"--json".to_string()) {
        println!(
            "{}",
            serde_json::to_string_pretty(&seed).map_err(|error| error.to_string())?
        );
        return Ok(());
    }
    print_stats(&seed);
    if let Some(biome) = &seed.biome {
        println!("{}", biome.summary());
    }
    println!(
        "support cell {:.4} m, levels {}",
        seed.support_cell, seed.levels
    );
    println!(
        "bounds min [{:.2}, {:.2}, {:.2}] max [{:.2}, {:.2}, {:.2}]",
        seed.bounds.min[0],
        seed.bounds.min[1],
        seed.bounds.min[2],
        seed.bounds.max[0],
        seed.bounds.max[1],
        seed.bounds.max[2]
    );
    if let Some(atom) = seed.atoms.first() {
        println!(
            "first atom scale {} at [{:.2}, {:.2}, {:.2}] provenance {:?}",
            atom.scale, atom.position[0], atom.position[1], atom.position[2], atom.provenance
        );
    }
    if let Some(motor) = seed.motors.first() {
        println!(
            "first motor scale {} translation [{:.2}, {:.2}, {:.2}] weight {:.1}",
            motor.scale,
            motor.translation[0],
            motor.translation[1],
            motor.translation[2],
            motor.weight
        );
    }
    for scale in 2..=3u8 {
        let mut modes: Vec<_> = seed
            .motors
            .iter()
            .filter(|motor| motor.scale == scale)
            .collect();
        modes.sort_by(|a, b| b.weight.total_cmp(&a.weight));
        for (rank, motor) in modes.iter().take(3).enumerate() {
            let turn = 2.0 * motor.rotor[0].atan2(motor.rotor[3]).abs();
            println!(
                "motor scale {scale} #{rank}: translation [{:.2}, {:.2}, {:.2}] turn {:.2} rad weight {:.1}",
                motor.translation[0],
                motor.translation[1],
                motor.translation[2],
                turn,
                motor.weight
            );
        }
    }
    Ok(())
}

fn print_stats(seed: &ImplicateSeed) {
    let stats = seed.stats();
    println!(
        "seed: {} atoms ({} observed, {} inferred, {} free), {} motors, {} materials, {} bands",
        stats.atoms,
        stats.observed_atoms,
        stats.inferred_atoms,
        stats.free_space_atoms,
        stats.motors,
        stats.materials,
        stats.appearance_bands
    );
    println!(
        "heat means: geometry {:.3} material {:.3} aperture {:.3} scale {:.3}",
        stats.heat_mean[0], stats.heat_mean[1], stats.heat_mean[2], stats.heat_mean[3]
    );
    println!(
        "plane rms mean {:.4} m, median {:.4} m",
        stats.plane_rms_mean, stats.plane_rms_median
    );
}

fn parse<T: std::str::FromStr>(value: &str, name: &str) -> Result<T, String> {
    value
        .parse()
        .map_err(|_| format!("{name} value {value:?} is not valid"))
}
