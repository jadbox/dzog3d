//! `rheo unfold` — inspect one brick of the contact-matrix unfoldment.
//!
//! The command is a read-only window on the law: the same `unfold_brick` the
//! player will call, with no renderer in the loop.

use std::path::Path;

use rheo_dzog::implicate::ImplicateSeed;
use rheo_dzog::unfoldment::{BrickKey, UnfoldOptions, mesh_from_complex, unfold_brick};

pub fn run(args: &[String]) -> Result<(), String> {
    match args {
        [verb, seed, x, y, z, rest @ ..] if verb == "brick" => {
            brick(seed, x, y, z, rest)
        }
        [verb, seed, x, y, z, out, rest @ ..] if verb == "mesh" => {
            mesh(seed, x, y, z, out, rest)
        }
        [verb, seed, x, y, z, scene_path, holn, rest @ ..] if verb == "scene" => {
            scene(seed, x, y, z, scene_path, holn, rest)
        }
        _ => Err("usage: rheo unfold <brick|mesh|scene> <seed> <x> <y> <z> [out.dmesh|scene.json holn] [--dims N] [--cell m] [--breadth N] [--min-scale N] [--template file] [--json] [--out file.json]".into()),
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
                    "--origin" => options.origin = Some(parse_origin(value)?),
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

fn mesh(seed: &str, x: &str, y: &str, z: &str, out: &str, rest: &[String]) -> Result<(), String> {
    let mut options = UnfoldOptions::default();
    let mut index = 0;
    while index < rest.len() {
        let value = rest
            .get(index + 1)
            .ok_or_else(|| format!("{} needs a value", rest[index]))?;
        match rest[index].as_str() {
            "--dims" => {
                let dims: usize = parse(value, "--dims")?;
                options.dims = [dims; 3];
            }
            "--cell" => options.cell = parse(value, "--cell")?,
            "--breadth" => options.max_breadth = parse(value, "--breadth")?,
            "--min-scale" => options.motor_min_scale = parse(value, "--min-scale")?,
            "--motors" => options.motors_per_atom = parse(value, "--motors")?,
            "--max-regions" => options.max_regions = parse(value, "--max-regions")?,
            "--origin" => options.origin = Some(parse_origin(value)?),
            other => return Err(format!("unknown unfold option {other}")),
        }
        index += 2;
    }
    let bytes = std::fs::read(seed).map_err(|error| error.to_string())?;
    let seed = ImplicateSeed::decode(&bytes)?;
    let key = BrickKey::new(parse(x, "x")?, parse(y, "y")?, parse(z, "z")?);
    let brick = unfold_brick(&seed, key, options)?;
    let mesh = mesh_from_complex(&brick.complex, &seed.materials);
    let inferred = mesh.inferred.iter().filter(|flag| **flag != 0).count();
    std::fs::write(out, mesh.to_dmesh4()).map_err(|error| error.to_string())?;
    println!(
        "brick [{}, {}, {}]: {} regions, {} vertices, {} triangles ({} inferred)",
        key.x,
        key.y,
        key.z,
        brick.stats.regions,
        mesh.positions.len(),
        mesh.indices.len(),
        inferred
    );
    println!("wrote {out}");
    Ok(())
}

fn scene(
    seed: &str,
    x: &str,
    y: &str,
    z: &str,
    scene_out: &str,
    holn_out: &str,
    rest: &[String],
) -> Result<(), String> {
    let mut options = UnfoldOptions::default();
    let mut template = "out/pavilion_template.json".to_string();
    let mut index = 0;
    while index < rest.len() {
        let value = rest
            .get(index + 1)
            .ok_or_else(|| format!("{} needs a value", rest[index]))?;
        match rest[index].as_str() {
            "--dims" => {
                let dims: usize = parse(value, "--dims")?;
                options.dims = [dims; 3];
            }
            "--cell" => options.cell = parse(value, "--cell")?,
            "--breadth" => options.max_breadth = parse(value, "--breadth")?,
            "--min-scale" => options.motor_min_scale = parse(value, "--min-scale")?,
            "--motors" => options.motors_per_atom = parse(value, "--motors")?,
            "--max-regions" => options.max_regions = parse(value, "--max-regions")?,
            "--origin" => options.origin = Some(parse_origin(value)?),
            "--template" => template = value.clone(),
            other => return Err(format!("unknown unfold option {other}")),
        }
        index += 2;
    }
    let bytes = std::fs::read(seed).map_err(|error| error.to_string())?;
    let seed = ImplicateSeed::decode(&bytes)?;
    let key = BrickKey::new(parse(x, "x")?, parse(y, "y")?, parse(z, "z")?);
    let brick = unfold_brick(&seed, key, options)?;
    let pack = brick.complex.pack();
    std::fs::write(holn_out, pack.to_bytes()).map_err(|error| error.to_string())?;
    let mut room_min = [f32::INFINITY; 3];
    let mut room_max = [f32::NEG_INFINITY; 3];
    for cell in brick.complex.cells() {
        for axis in 0..3 {
            let center =
                brick.support.origin[axis] + (cell[axis] as f32 + 0.5) * brick.support.cell;
            room_min[axis] = room_min[axis].min(center);
            room_max[axis] = room_max[axis].max(center);
        }
    }
    if !room_min.iter().all(|value| value.is_finite()) {
        room_min = brick.support.origin;
        room_max = [
            room_min[0] + brick.support.dims[0] as f32 * brick.support.cell,
            room_min[1] + brick.support.dims[1] as f32 * brick.support.cell,
            room_min[2] + brick.support.dims[2] as f32 * brick.support.cell,
        ];
    } else {
        for axis in 0..3 {
            room_min[axis] -= brick.support.cell;
            room_max[axis] += brick.support.cell;
        }
    }
    let mut panels: Vec<(f32, serde_json::Value)> = brick
        .forms
        .iter()
        .filter_map(|form| {
            let normal = form.normal;
            let center = form.center;
            let (hu, hv) = (form.half_extent[0], form.half_extent[1]);
            let extent = |a: usize, b: usize| {
                hu * form.tangent_u[a].abs() + hv * form.tangent_v[b].abs()
            };
            let (min, max, area) = if normal[1].abs() > 0.7 {
                let ex = extent(0, 0);
                let ez = extent(2, 2);
                (
                    [center[0] - ex, center[1] - 0.01, center[2] - ez],
                    [center[0] + ex, center[1] + 0.01, center[2] + ez],
                    4.0 * ex * ez,
                )
            } else if normal[0].abs() > 0.7 {
                let ey = extent(1, 1);
                let ez = extent(2, 2);
                (
                    [center[0] - 0.01, center[1] - ey, center[2] - ez],
                    [center[0] + 0.01, center[1] + ey, center[2] + ez],
                    4.0 * ey * ez,
                )
            } else if normal[2].abs() > 0.7 {
                let ex = extent(0, 0);
                let ey = extent(1, 1);
                (
                    [center[0] - ex, center[1] - ey, center[2] - 0.01],
                    [center[0] + ex, center[1] + ey, center[2] + 0.01],
                    4.0 * ex * ey,
                )
            } else {
                return None;
            };
            let min = [
                min[0].max(room_min[0] + 0.01),
                min[1].max(room_min[1] + 0.01),
                min[2].max(room_min[2] + 0.01),
            ];
            let max = [
                max[0].min(room_max[0] - 0.01),
                max[1].min(room_max[1] - 0.01),
                max[2].min(room_max[2] - 0.01),
            ];
            if (0..3).any(|axis| max[axis] <= min[axis]) {
                return None;
            }
            let albedo = seed
                .materials
                .get(form.material as usize)
                .map(|material| material.albedo)
                .unwrap_or([0.5; 3]);
            let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
            Some((
                area,
                serde_json::json!({
                    "min": min,
                    "max": max,
                    "albedo": albedo,
                    "accent": albedo,
                    "emission": 0.0,
                    "pattern": 0,
                    "form": 0,
                    "form_scale": 1.0,
                    "form_depth": 0.0,
                    "form_anisotropy": 0.0,
                    "metallic": 0.0,
                    "roughness": 0.8,
                    "sample": {"width": 1, "height": 1, "rgba": [channel(albedo[0]), channel(albedo[1]), channel(albedo[2]), 0]},
                    "sample_provenance": "seed-reflectance",
                    "style_provenance": "inferred-material",
                }),
            ))
        })
        .collect();
    panels.sort_by(|a, b| b.0.total_cmp(&a.0));
    panels.truncate(1024);
    let mut scene: serde_json::Value = serde_json::from_slice(
        &std::fs::read(&template).map_err(|error| format!("{template}: {error}"))?,
    )
    .map_err(|error| error.to_string())?;
    scene["room"] = serde_json::json!({"min": room_min, "max": room_max});
    let floor = room_min[1] + 0.35;
    scene["floor"] = serde_json::json!(floor);
    scene["floor_scene"] = serde_json::json!(floor);
    scene["panels"] = serde_json::json!(
        panels
            .into_iter()
            .map(|(_, panel)| panel)
            .collect::<Vec<_>>()
    );
    scene["capsules"] = serde_json::json!([]);
    scene["spheres"] = serde_json::json!([]);
    scene["lights"] = serde_json::json!([]);
    scene["apertures"] = serde_json::json!([]);
    scene["camera"] = serde_json::json!({
        "position": [room_min[0] + (room_max[0] - room_min[0]) * 0.5, floor + 1.7, room_min[2] + (room_max[2] - room_min[2]) * 0.75],
        "yaw": 3.1415927,
        "pitch": -0.03,
        "fov_deg": 64.168556,
    });
    std::fs::write(
        scene_out,
        serde_json::to_vec_pretty(&scene).map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())?;
    println!(
        "brick [{}, {}, {}]: {} regions, {} panels, {} vertices",
        key.x,
        key.y,
        key.z,
        brick.stats.regions,
        scene["panels"].as_array().map(|p| p.len()).unwrap_or(0),
        pack.region_count
    );
    println!("wrote {scene_out} and {holn_out}");
    Ok(())
}

fn parse_origin(value: &str) -> Result<[f32; 3], String> {
    let parts: Vec<&str> = value.split(',').collect();
    if parts.len() != 3 {
        return Err(format!("origin {value:?} is not x,y,z"));
    }
    Ok([
        parse(parts[0], "--origin x")?,
        parse(parts[1], "--origin y")?,
        parse(parts[2], "--origin z")?,
    ])
}

fn parse<T: std::str::FromStr>(value: &str, name: &str) -> Result<T, String> {
    value
        .parse()
        .map_err(|_| format!("{name} value {value:?} is not valid"))
}
