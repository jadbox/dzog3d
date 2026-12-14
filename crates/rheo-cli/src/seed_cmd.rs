//! `rheo seed` — enfold a bundle into the Implicate Seed and inspect it.
//!
//! Every verb is Rust and reads the same core record the renderer will read.

use std::path::Path;

use rheo_dzog::implicate::ImplicateSeed;
use rheo_seed::{EnfoldOptions, enfold_bundle};

pub fn run(args: &[String]) -> Result<(), String> {
    match args {
        [verb, bundle, out, rest @ ..] if verb == "enfold" => enfold(bundle, out, rest),
        [verb, path, rest @ ..] if verb == "inspect" => inspect(path, rest),
        _ => Err(
            "usage: rheo seed <enfold <bundle> <out.seed> [options] | inspect <seed> [--json]>"
                .into(),
        ),
    }
}

fn enfold(bundle: &str, out: &str, rest: &[String]) -> Result<(), String> {
    let mut options = EnfoldOptions::default();
    let mut index = 0;
    while index < rest.len() {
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
