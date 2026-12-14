//! `rheo unfold` — inspect one brick of the contact-matrix unfoldment.
//!
//! The command is a read-only window on the law: the same `unfold_brick` the
//! player will call, with no renderer in the loop.

use std::path::Path;

use rheo_dzog::implicate::ImplicateSeed;
use rheo_dzog::unfoldment::{BrickKey, UnfoldOptions, unfold_brick};

pub fn run(args: &[String]) -> Result<(), String> {
    match args {
        [verb, seed, x, y, z, rest @ ..] if verb == "brick" => {
            brick(seed, x, y, z, rest)
        }
        _ => Err("usage: rheo unfold brick <seed> <x> <y> <z> [--dims N] [--cell m] [--breadth N] [--min-scale N] [--json] [--out file.json]".into()),
    }
}

fn brick(seed: &str, x: &str, y: &str, z: &str, rest: &[String]) -> Result<(), String> {
    let mut options = UnfoldOptions::default();
    let mut json = false;
    let mut out: Option<String> = None;
    let mut index = 0;
    while index < rest.len() {
        match rest[index].as_str() {
            "--json" => {
                json = true;
                index += 1;
            }
            "--out" => {
                out = Some(rest.get(index + 1).ok_or("--out needs a path")?.clone());
                index += 2;
            }
            name => {
                let value = rest
                    .get(index + 1)
                    .ok_or_else(|| format!("{name} needs a value"))?;
                match name {
                    "--dims" => {
                        let dims: usize = parse(value, name)?;
                        options.dims = [dims; 3];
                    }
                    "--cell" => options.cell = parse(value, name)?,
                    "--breadth" => options.max_breadth = parse(value, name)?,
                    "--min-scale" => options.motor_min_scale = parse(value, name)?,
                    "--motors" => options.motors_per_atom = parse(value, name)?,
                    "--max-regions" => options.max_regions = parse(value, name)?,
                    other => return Err(format!("unknown unfold option {other}")),
                }
                index += 2;
            }
        }
    }
    let bytes = std::fs::read(seed).map_err(|error| error.to_string())?;
    let seed = ImplicateSeed::decode(&bytes)?;
    let key = BrickKey::new(parse(x, "x")?, parse(y, "y")?, parse(z, "z")?);
    let brick = unfold_brick(&seed, key, options)?;
    println!(
        "brick [{}, {}, {}] origin [{:.2}, {:.2}, {:.2}] cell {:.2} dims {:?}",
        key.x,
        key.y,
        key.z,
        brick.support.origin[0],
        brick.support.origin[1],
        brick.support.origin[2],
        brick.support.cell,
        brick.support.dims
    );
    println!(
        "regions {} (observed {}, inferred {}), forms {}, contacts {} (blocked {})",
        brick.stats.regions,
        brick.stats.observed_regions,
        brick.stats.inferred_regions,
        brick.stats.forms,
        brick.stats.contacts,
        brick.stats.blocked_contacts
    );
    let mut digest = String::new();
    for byte in brick.digest() {
        digest.push_str(&format!("{byte:02x}"));
    }
    println!("digest {digest}");
    if let Some(path) = out {
        let payload = serde_json::json!({
            "key": [key.x, key.y, key.z],
            "origin": brick.support.origin,
            "cell": brick.support.cell,
            "dims": brick.support.dims,
            "stats": {
                "regions": brick.stats.regions,
                "observed_regions": brick.stats.observed_regions,
                "inferred_regions": brick.stats.inferred_regions,
                "forms": brick.stats.forms,
                "contacts": brick.stats.contacts,
                "blocked_contacts": brick.stats.blocked_contacts,
            },
            "forms": brick.forms,
        });
        std::fs::write(
            Path::new(&path),
            serde_json::to_vec_pretty(&payload).map_err(|error| error.to_string())?,
        )
        .map_err(|error| error.to_string())?;
        println!("wrote {path}");
    } else if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&brick.forms).map_err(|error| error.to_string())?
        );
    }
    Ok(())
}

fn parse<T: std::str::FromStr>(value: &str, name: &str) -> Result<T, String> {
    value
        .parse()
        .map_err(|_| format!("{name} value {value:?} is not valid"))
}
