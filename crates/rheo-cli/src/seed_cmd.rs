//! `rheo seed` — enfold a bundle into the Implicate Seed and inspect it.
//!
//! Every verb is Rust and reads the same core record the renderer will read.

use std::path::Path;

use rheo_dzog::implicate::ImplicateSeed;
use rheo_seed::{EnfoldOptions, audit_holdout, enfold_bundle};

pub fn run(args: &[String]) -> Result<(), String> {
    match args {
        [verb, bundle, out, rest @ ..] if verb == "enfold" => enfold(bundle, out, rest),
        [verb, path, rest @ ..] if verb == "inspect" => inspect(path, rest),
        [verb, bundle, seed, rest @ ..] if verb == "audit" => audit(bundle, seed, rest),
        _ => Err(
            "usage: rheo seed <enfold <bundle> <out.seed> [options] | inspect <seed> [--json] | audit <bundle> <seed> [options]>"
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
    let mut index = 0;
    while index < rest.len() {
        let value = rest
            .get(index + 1)
            .ok_or_else(|| format!("{} needs a value", rest[index]))?;
        match rest[index].as_str() {
            "--stride" => options.stride = parse(value, "--stride")?,
            "--quantile" => options.quantile = parse(value, "--quantile")?,
            "--voxel" => options.voxel = parse(value, "--voxel")?,
            "--view-mod" => view_mod = parse(value, "--view-mod")?,
            "--view-phase" => view_phase = parse(value, "--view-phase")?,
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
        "contact-sign agreement {:.4} ({} / {}) {}",
        sign,
        report.sign_agree,
        report.covered_samples,
        if sign >= 0.95 { "PASS" } else { "FAIL" }
    );
    println!("plane rms {:.4} m", report.plane_rms);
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
