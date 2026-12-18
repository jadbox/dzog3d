//! `rheo unfold` — inspect one brick of the contact-matrix unfoldment.
//!
//! The command is a read-only window on the law: the same `unfold_brick` the
//! player will call, with no renderer in the loop.

use std::path::Path;

use rheo_dzog::frame::{CameraPose, FrameVersor};
use rheo_dzog::implicate::{ImplicateSeed, SeedMaterial};
use rheo_dzog::unfoldment::FormSpec;
use rheo_dzog::unfoldment::{
    BrickKey, StreamWindow, SurfaceOptions, UnfoldOptions, mesh_from_complex, mesh_from_forms,
    stitch_windows, surface_from_complex, unfold_brick,
};
use dzog_seed::bake_world_pages;
use dzog_seed::evidence::{parse_dnsv, parse_obsv};

pub fn run(args: &[String]) -> Result<(), String> {
    match args {
        [verb, seed, x, y, z, rest @ ..] if verb == "brick" => brick(seed, x, y, z, rest),
        [verb, seed, x, y, z, out, rest @ ..] if verb == "mesh" => {
            mesh_run(seed, x, y, z, out, false, rest)
        }
        [verb, seed, x, y, z, out, rest @ ..] if verb == "forms" => {
            mesh_run(seed, x, y, z, out, true, rest)
        }
        [verb, seed, x, y, z, scene_path, holn, rest @ ..] if verb == "scene" => {
            scene(seed, x, y, z, scene_path, holn, rest)
        }
        [verb, seed, holn, scene_path, rest @ ..] if verb == "stitch" => {
            stitch(seed, holn, scene_path, rest)
        }
        [verb, seed, prefix, rest @ ..] if verb == "advance" => advance(seed, prefix, rest),
        [verb, base, control] if verb == "compare" => compare(base, control),
        _ => Err("usage: rheo unfold <brick|mesh|forms|scene|stitch|advance|compare> ... (see tasks.md)".into()),
    }
}


/// Negative-control gate on the inferred extension. The baseline brick and a
/// control brick (e.g. shuffled motors) must keep the same inferred region
/// count within 10% and the same form count within 5%; a scrambled motor
/// relation fragments the extension and fails. The observed regions are the
/// pinned control: a control that changes them has broken pinning, not motors.
fn compare(base: &str, control: &str) -> Result<(), String> {
    let read = |path: &str| -> Result<serde_json::Value, String> {
        let text = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
        serde_json::from_str(&text).map_err(|error| error.to_string())
    };
    let stats = |value: &serde_json::Value| -> Result<(u64, u64, u64), String> {
        let get = |name: &str| -> Result<u64, String> {
            value["stats"][name]
                .as_u64()
                .ok_or_else(|| format!("missing stats.{name}"))
        };
        Ok((get("inferred_regions")?, get("forms")?, get("observed_regions")?))
    };
    let (base_inferred, base_forms, base_observed) = stats(&read(base)?)?;
    let (control_inferred, control_forms, control_observed) = stats(&read(control)?)?;
    let inferred_delta = control_inferred as f32 / base_inferred.max(1) as f32 - 1.0;
    let form_delta = control_forms as f32 / base_forms.max(1) as f32 - 1.0;
    let pinning = base_observed == control_observed;
    let inferred_pass = inferred_delta <= 0.10;
    let forms_pass = form_delta >= -0.05;
    println!(
        "compare {base} vs {control}: inferred {base_inferred} -> {control_inferred} ({:+.1}%), forms {base_forms} -> {control_forms} ({:+.1}%), observed {}",
        inferred_delta * 100.0,
        form_delta * 100.0,
        if pinning { "equal" } else { "CHANGED" }
    );
    println!(
        "motor gate: inferred <= +10% {}, forms >= -5% {}, pinning {} => {}",
        if inferred_pass { "PASS" } else { "FAIL" },
        if forms_pass { "PASS" } else { "FAIL" },
        if pinning { "PASS" } else { "FAIL" },
        if pinning && inferred_pass && forms_pass {
            "PASS"
        } else {
            "FAIL"
        }
    );
    Ok(())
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

fn mesh_run(
    seed: &str,
    x: &str,
    y: &str,
    z: &str,
    out: &str,
    from_forms: bool,
    rest: &[String],
) -> Result<(), String> {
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
    let mesh = if from_forms {
        mesh_from_forms(&brick.forms, &seed.materials)
    } else {
        mesh_from_complex(&brick.complex, &seed.materials)
    };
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

fn panel_json(panel: &rheo_dzog_render::room::Panel) -> serde_json::Value {
    let sample = panel.sample.as_ref().map(|sample| {
        serde_json::json!({
            "width": sample.width,
            "height": sample.height,
            "rgba": sample.rgba.as_ref(),
        })
    });
    let observed = sample.is_some();
    serde_json::json!({
        "min": panel.min,
        "max": panel.max,
        "albedo": panel.material.albedo,
        "accent": panel.material.accent,
        "emission": panel.material.emission,
        "pattern": panel.material.pattern,
        "form": panel.material.form.kind,
        "form_scale": panel.material.form.scale,
        "form_depth": panel.material.form.depth,
        "form_anisotropy": panel.material.form.anisotropy,
        "metallic": panel.material.metallic,
        "roughness": panel.material.roughness,
        "transmission": panel.material.transmission,
        "ior": panel.material.ior,
        "optical_density": panel.material.optical_density,
        "absorption": panel.material.absorption,
        "sample": sample,
        "sample_provenance": if observed { "observed-page" } else { "inferred-material" },
        "style_provenance": if observed { "observed" } else { "inferred-material" },
    })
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
    let mut bundle: Option<String> = None;
    let mut datum: Option<f32> = None;
    let mut surface: Option<String> = None;
    let mut seed_out: Option<String> = None;
    let mut mesh_only = false;
    let mut no_completion = false;
    let mut index = 0;
    while index < rest.len() {
        if rest[index] == "--mesh-only" {
            mesh_only = true;
            index += 1;
            continue;
        }
        if rest[index] == "--no-completion" {
            no_completion = true;
            index += 1;
            continue;
        }
        if rest[index] == "--seed-out" {
            seed_out = Some(
                rest.get(index + 1)
                    .ok_or("--seed-out needs a path")?
                    .clone(),
            );
            index += 2;
            continue;
        }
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
            "--floor" => options.floor = Some(parse(value, "--floor")?),
            "--datum" => datum = Some(parse(value, "--datum")?),
            "--surface" => surface = Some(value.clone()),
            "--template" => template = value.clone(),
            "--bundle" => bundle = Some(value.clone()),
            other => return Err(format!("unknown unfold option {other}")),
        }
        index += 2;
    }
    let bytes = std::fs::read(seed).map_err(|error| error.to_string())?;
    let mut seed = ImplicateSeed::decode(&bytes)?;
    let mut template_scene: Option<serde_json::Value> = None;
    let mut registered = false;
    let mut registration: Option<FrameVersor> = None;
    if let Some(bundle_path) = &bundle {
        let bundle_bytes = std::fs::read(bundle_path).map_err(|error| error.to_string())?;
        let appearance = rheo_bundle::read_section(&bundle_bytes, "evidence/appearance")
            .map_err(|error| format!("{bundle_path}: {error}"))?;
        let views = parse_obsv(&appearance)?;
        let view = views
            .first()
            .ok_or_else(|| format!("{bundle_path}: no observed view"))?;
        let template_value: serde_json::Value = serde_json::from_slice(
            &std::fs::read(&template).map_err(|error| format!("{template}: {error}"))?,
        )
        .map_err(|error| error.to_string())?;
        let camera = &template_value["camera"];
        let position = camera["position"]
            .as_array()
            .ok_or("template camera has no position")?;
        let scene_pose = CameraPose::new(
            [
                position[0].as_f64().unwrap_or(0.0) as f32,
                position[1].as_f64().unwrap_or(0.0) as f32,
                position[2].as_f64().unwrap_or(0.0) as f32,
            ],
            camera["yaw"].as_f64().unwrap_or(0.0) as f32,
            camera["pitch"].as_f64().unwrap_or(0.0) as f32,
        );
        let evidence_pose = CameraPose::new(view.position, view.yaw, view.pitch);
        let frame = FrameVersor::from_cameras(evidence_pose, scene_pose);
        registration = Some(frame);
        eprintln!(
            "frame: evidence [{:.2}, {:.2}, {:.2}] -> scene [{:.2}, {:.2}, {:.2}], translation [{:.2}, {:.2}, {:.2}], rotor [{:.3}, {:.3}, {:.3}, {:.3}]",
            evidence_pose.position[0],
            evidence_pose.position[1],
            evidence_pose.position[2],
            scene_pose.position[0],
            scene_pose.position[1],
            scene_pose.position[2],
            frame.translation[0],
            frame.translation[1],
            frame.translation[2],
            frame.rotor[0],
            frame.rotor[1],
            frame.rotor[2],
            frame.rotor[3]
        );
        seed = frame.apply_seed(&seed);
        registered = true;
        template_scene = Some(template_value);
        if let Some(floor) = template_scene
            .as_ref()
            .and_then(|scene| scene["floor_scene"].as_f64())
        {
            options.floor = Some(floor as f32);
        }
        if let Some(scene) = template_scene.as_ref()
            && let (Some(min), Some(max)) = (
                scene["room"]["min"].as_array(),
                scene["room"]["max"].as_array(),
            )
            && min.len() == 3
            && max.len() == 3
        {
            let read = |values: &Vec<serde_json::Value>, axis: usize, fallback: f32| {
                values[axis].as_f64().unwrap_or(fallback as f64) as f32
            };
            let room_min = [
                read(min, 0, 0.0),
                read(min, 1, 0.0),
                read(min, 2, 0.0),
            ];
            let room_max = [
                read(max, 0, 0.0),
                read(max, 1, 0.0),
                read(max, 2, 0.0),
            ];
            options.room_min = Some(room_min);
            options.room_max = Some(room_max);
            options.ceiling = Some(room_max[1] - 0.06);
        }
        if options.origin.is_none() {
            // The brick is centered on the registered scene room, not on the
            // seed's scattered evidence bounds: the room is the datum the
            // forms and the completion share.
            if let Some(min) = template_scene
                .as_ref()
                .and_then(|scene| scene["room"]["min"].as_array())
                && min.len() == 3
            {
                options.origin = Some([
                    min[0].as_f64().unwrap_or(0.0) as f32 - options.cell,
                    min[1].as_f64().unwrap_or(0.0) as f32 - options.cell,
                    min[2].as_f64().unwrap_or(0.0) as f32 - options.cell,
                ]);
            } else {
                options.origin = Some([
                    seed.bounds.min[0] - options.cell,
                    seed.bounds.min[1] - options.cell,
                    seed.bounds.min[2] - options.cell,
                ]);
            }
        }
        if let Some(path) = &seed_out {
            let encoded = seed.encode()?;
            std::fs::write(path, encoded).map_err(|error| error.to_string())?;
            eprintln!("registered seed {path}");
        }
    }
    let key = BrickKey::new(parse(x, "x")?, parse(y, "y")?, parse(z, "z")?);
    let brick = unfold_brick(&seed, key, options)?;
    if let Some(path) = &surface {
        let mut mesh = surface_from_complex(
            &brick.complex,
            &seed.materials,
            if no_completion { &[] } else { &brick.forms },
            SurfaceOptions::default(),
        );
        if let (Some(frame), Some(bundle_path)) = (registration, &bundle)
            && let Ok(bytes) = std::fs::read(bundle_path)
            && let Ok(appearance) = rheo_bundle::read_section(&bytes, "evidence/appearance")
            && let Ok(dense) = rheo_bundle::read_section(&bytes, "evidence/dense")
            && let Ok(views) = parse_obsv(&appearance)
            && let Ok(depths) = parse_dnsv(&dense)
        {
            let before = mesh.colors.clone();
            bake_world_pages(&mut mesh, &views, &depths, &frame, 0.4, 2);
            let changed = mesh
                .colors
                .iter()
                .zip(before.iter())
                .filter(|(a, b)| a != b)
                .count();
            println!(
                "world pages: {changed}/{} vertices sampled",
                mesh.colors.len()
            );
        }
        std::fs::write(path, mesh.to_dmesh4()).map_err(|error| error.to_string())?;
        println!(
            "surface {path}: {} vertices, {} triangles, {} boundary edges",
            mesh.positions.len(),
            mesh.indices.len(),
            mesh.boundary_edges()
        );
    }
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
    if let Some(template_value) = &template_scene {
        if let (Some(min), Some(max)) = (
            template_value["room"]["min"].as_array(),
            template_value["room"]["max"].as_array(),
        ) && min.len() == 3
            && max.len() == 3
        {
            for axis in 0..3 {
                room_min[axis] = min[axis].as_f64().unwrap_or(room_min[axis] as f64) as f32;
                room_max[axis] = max[axis].as_f64().unwrap_or(room_max[axis] as f64) as f32;
            }
        }
    }
    // The one blueprint projection of the completed complex. Observed patches
    // carry their observed texel; inferred patches carry no sample.
    let blueprint = rheo_dzog_render::unfold_forms::forms_blueprint(&brick, &seed)?;
    let projection = blueprint.project()?;
    let mut panels: Vec<(f32, serde_json::Value)> = projection
        .panels
        .iter()
        .map(|panel| {
            let area = (panel.max[0] - panel.min[0]).max(0.0)
                * (panel.max[1] - panel.min[1]).max(0.0)
                * (panel.max[2] - panel.min[2]).max(0.0);
            (area, panel_json(panel))
        })
        .filter_map(|(area, mut panel)| {
            // The one blueprint may carry seed forms beyond the registered
            // scene datum. The room is the contract; clip, never invent.
            for axis in 0..3 {
                let low = room_min[axis] + 0.01;
                let high = room_max[axis] - 0.01;
                let a = panel["min"][axis].as_f64().unwrap_or(low as f64) as f32;
                let b = panel["max"][axis].as_f64().unwrap_or(high as f64) as f32;
                if b <= low || a >= high {
                    return None;
                }
                panel["min"][axis] = serde_json::json!(a.max(low));
                panel["max"][axis] = serde_json::json!(b.min(high));
            }
            Some((area, panel))
        })
        .collect();
    // Close the room at the template roof. The ceiling is inferred and
    // labelled; the observed facade below it stays the observed evidence.
    if registered {
        let albedo = [0.30, 0.28, 0.25];
        let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
        let roof = (room_max[1] - 0.06).max(room_min[1] + 1.0);
        panels.push((
            (room_max[0] - room_min[0]) * (room_max[2] - room_min[2]),
            serde_json::json!({
                "min": [room_min[0], roof - 0.02, room_min[2]],
                "max": [room_max[0], roof + 0.02, room_max[2]],
                "albedo": albedo,
                "accent": albedo,
                "emission": 0.0,
                "pattern": 0,
                "form": 0,
                "form_scale": 1.0,
                "form_depth": 0.0,
                "form_anisotropy": 0.0,
                "metallic": 0.0,
                "roughness": 0.9,
                "sample": {"width": 1, "height": 1, "rgba": [channel(albedo[0]), channel(albedo[1]), channel(albedo[2]), 0]},
                "sample_provenance": "inferred-ceiling",
                "style_provenance": "inferred-material",
            }),
        ));
    }
    let mut panels = merge_panels(panels);
    // The completed room shell is part of the one-blueprint scene: the
    // ceiling and right wall are projected from the registered room datum,
    // with a contact-AO/bevel trim at the floor/wall and wall/ceiling seams.
    let shell = |min: [f32; 3], max: [f32; 3], albedo: [f32; 3], provenance: &str| {
        let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
        let area = (max[0] - min[0]).max(0.0)
            * (max[1] - min[1]).max(0.0)
            * (max[2] - min[2]).max(0.0);
        (area, serde_json::json!({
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
            "roughness": 0.9,
            "sample": serde_json::Value::Null,
            "sample_provenance": provenance,
            "style_provenance": "inferred-material",
        }))
    };
    let ceiling = [0.22, 0.21, 0.19];
    let right = [0.26, 0.25, 0.23];
    let bevel = [0.12, 0.115, 0.105];
    panels.push(shell(
        [room_min[0] + 0.01, room_max[1] - 0.08, room_min[2] + 0.01],
        [room_max[0] - 0.01, room_max[1] - 0.02, room_max[2] - 0.01],
        [ceiling[0] * 0.72, ceiling[1] * 0.72, ceiling[2] * 0.72],
        "inferred-ceiling-contact",
    ));
    panels.push(shell(
        [room_max[0] - 0.02, room_min[1] + 0.01, room_min[2] + 0.01],
        [room_max[0], room_max[1] - 0.07, room_max[2] - 0.01],
        [right[0] * 0.72, right[1] * 0.72, right[2] * 0.72],
        "inferred-right-wall-contact",
    ));
    // A thin darker bevel at the floor/ceiling edges is the contact AO.
    panels.push(shell(
        [room_min[0] + 0.01, room_min[1] + 0.01, room_max[2] - 0.08],
        [room_max[0] - 0.01, room_min[1] + 0.08, room_max[2] - 0.01],
        bevel,
        "inferred-contact-bevel-floor",
    ));
    panels.push(shell(
        [room_min[0] + 0.01, room_max[1] - 0.14, room_max[2] - 0.08],
        [room_max[0] - 0.01, room_max[1] - 0.07, room_max[2] - 0.01],
        bevel,
        "inferred-contact-bevel-ceiling",
    ));
    panels.sort_by(|a, b| b.0.total_cmp(&a.0));
    panels.truncate(1024);
    if surface.is_some() && mesh_only {
        panels.clear();
    }
    if surface.is_some() && panels.is_empty() {
        // The player's scene base requires one synthetic section; the mesh
        // carrier is the visible surface. A 5 cm anchor at a room corner is
        // not visible and does not claim geometry.
        let anchor = [0.28, 0.27, 0.25];
        let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
        panels.push((
            0.0,
            serde_json::json!({
                "min": [room_min[0], room_min[1] + 0.05, room_min[2]],
                "max": [room_min[0] + 0.05, room_min[1] + 0.10, room_min[2] + 0.05],
                "albedo": anchor,
                "accent": anchor,
                "emission": 0.0,
                "pattern": 0,
                "form": 0,
                "form_scale": 1.0,
                "form_depth": 0.0,
                "form_anisotropy": 0.0,
                "metallic": 0.0,
                "roughness": 0.9,
                "sample": {"width": 1, "height": 1, "rgba": [channel(anchor[0]), channel(anchor[1]), channel(anchor[2]), 0]},
                "sample_provenance": "scene-anchor",
                "style_provenance": "inferred-material",
            }),
        ));
    }
    let mut scene: serde_json::Value = match template_scene {
        Some(value) => value,
        None => serde_json::from_slice(
            &std::fs::read(&template).map_err(|error| format!("{template}: {error}"))?,
        )
        .map_err(|error| error.to_string())?,
    };
    scene["room"] = serde_json::json!({"min": room_min, "max": room_max});
    let floor = if registered {
        scene["floor_scene"]
            .as_f64()
            .unwrap_or((room_min[1] + 0.35) as f64) as f32
    } else {
        room_min[1] + 0.35
    };
    scene["floor"] = serde_json::json!(datum.unwrap_or(floor));
    scene["floor_scene"] = serde_json::json!(floor);
    if surface.is_some() {
        if let Some(options) = scene
            .get_mut("options")
            .and_then(|value| value.as_object_mut())
        {
            options.insert("scene_base".into(), serde_json::json!(false));
            options.insert("textures".into(), serde_json::json!(false));
            options.insert("surface_relief".into(), serde_json::json!(true));
            options.insert("ambient".into(), serde_json::json!([0.12, 0.12, 0.13]));
            options.insert("exposure".into(), serde_json::json!(1.0));
        }
    }
    scene["panels"] = serde_json::json!(
        panels
            .into_iter()
            .map(|(_, panel)| panel)
            .collect::<Vec<_>>()
    );
    scene["capsules"] = serde_json::json!([]);
    scene["spheres"] = serde_json::json!([]);
    scene["apertures"] = serde_json::json!([]);
    if !registered {
        scene["camera"] = serde_json::json!({
            "position": [room_min[0] + (room_max[0] - room_min[0]) * 0.5, floor + 1.7, room_min[2] + (room_max[2] - room_min[2]) * 0.75],
            "yaw": 3.1415927,
            "pitch": -0.03,
            "fov_deg": 64.168556,
        });
    }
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

#[derive(Clone)]
struct PanelBox {
    min: [f32; 3],
    max: [f32; 3],
    area: f32,
    thin: usize,
    observed: bool,
    value: serde_json::Value,
}

/// Merge thin, coplanar and adjacent panels into continuous walls/floors.
/// This is the global completion of the room relation; it does not invent a
/// new plane, it joins the components that already lie on one.
fn merge_panels(panels: Vec<(f32, serde_json::Value)>) -> Vec<(f32, serde_json::Value)> {
    let mut boxes: Vec<PanelBox> = panels
        .into_iter()
        .filter_map(|(area, value)| {
            let min = value.get("min")?.as_array()?;
            let max = value.get("max")?.as_array()?;
            if min.len() != 3 || max.len() != 3 {
                return None;
            }
            let min = [
                min[0].as_f64()? as f32,
                min[1].as_f64()? as f32,
                min[2].as_f64()? as f32,
            ];
            let max = [
                max[0].as_f64()? as f32,
                max[1].as_f64()? as f32,
                max[2].as_f64()? as f32,
            ];
            let extent = [max[0] - min[0], max[1] - min[1], max[2] - min[2]];
            let thin = (0..3).min_by(|a, b| extent[*a].total_cmp(&extent[*b]))?;
            let observed = value
                .get("sample")
                .map(|sample| !sample.is_null())
                .unwrap_or(false);
            Some(PanelBox {
                min,
                max,
                area,
                thin,
                observed,
                value,
            })
        })
        .collect();
    let mut changed = true;
    while changed {
        changed = false;
        'outer: for i in 0..boxes.len() {
            for j in i + 1..boxes.len() {
                if boxes[i].thin != boxes[j].thin {
                    continue;
                }
                // Observed geometry is never merged into an inferred panel:
                // the observed page is the producer's evidence and must keep
                // its own record. Inferred panels may merge with inferred.
                if boxes[i].observed != boxes[j].observed || boxes[i].observed {
                    continue;
                }
                let thin = boxes[i].thin;
                let mut mergeable = true;
                for axis in 0..3 {
                    if axis == thin {
                        continue;
                    }
                    let gap = (boxes[j].min[axis] - boxes[i].max[axis])
                        .max(boxes[i].min[axis] - boxes[j].max[axis]);
                    if gap > 0.4 {
                        mergeable = false;
                        break;
                    }
                }
                let thin_gap = (boxes[j].min[thin] - boxes[i].max[thin])
                    .max(boxes[i].min[thin] - boxes[j].max[thin]);
                if !mergeable || thin_gap > 0.2 {
                    continue;
                }
                let mut merged = boxes[i].clone();
                for axis in 0..3 {
                    merged.min[axis] = merged.min[axis].min(boxes[j].min[axis]);
                    merged.max[axis] = merged.max[axis].max(boxes[j].max[axis]);
                }
                merged.area = boxes[i].area.max(boxes[j].area);
                merged.value["min"] = serde_json::json!(merged.min);
                merged.value["max"] = serde_json::json!(merged.max);
                boxes[i] = merged;
                boxes.remove(j);
                changed = true;
                break 'outer;
            }
        }
    }
    boxes
        .into_iter()
        .map(|panel| (panel.area, panel.value))
        .collect()
}

fn forms_to_panels(
    forms: &[FormSpec],
    materials: &[SeedMaterial],
    room_min: [f32; 3],
    room_max: [f32; 3],
) -> Vec<serde_json::Value> {
    let mut panels: Vec<(f32, serde_json::Value)> = forms
        .iter()
        .filter_map(|form| {
            let normal = form.normal;
            let center = form.center;
            let (hu, hv) = (form.half_extent[0], form.half_extent[1]);
            let extent = |a: usize, b: usize| {
                hu * form.tangent_u[a].abs() + hv * form.tangent_v[b].abs()
            };
            let (mut min, mut max, mut area) = if normal[1].abs() > 0.7 {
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
            if normal[1].abs() <= 0.7 {
                min[1] = room_min[1] + 0.02;
                max[1] = room_max[1] - 0.02;
                area = (max[1] - min[1]) * (max[0] - min[0]).max(max[2] - min[2]);
            }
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
            let albedo = materials
                .get(form.material as usize)
                .map(|material| material.albedo)
                .unwrap_or([0.5; 3]);
            let spread = albedo[0].max(albedo[1]).max(albedo[2])
                - albedo[0].min(albedo[1]).min(albedo[2]);
            let (form_kind, form_scale, form_depth, anisotropy) = if albedo[0] - albedo[2] > 0.05 {
                (1, 8.0, 0.35, 0.5)
            } else if spread < 0.05 {
                (6, 2.0, 0.20, 0.0)
            } else {
                (0, 1.0, 0.0, 0.0)
            };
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
                    "form": form_kind,
                    "form_scale": form_scale,
                    "form_depth": form_depth,
                    "form_anisotropy": anisotropy,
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
    panels.into_iter().map(|(_, panel)| panel).collect()
}

fn advance(seed_path: &str, prefix: &str, rest: &[String]) -> Result<(), String> {
    let mut options = UnfoldOptions::default();
    let mut count = 25usize;
    let mut step = [0.0f32, 0.0, -8.0];
    let mut origin: Option<[f32; 3]> = None;
    let mut write_packs = true;
    let mut report_path: Option<String> = None;
    let mut progression_axis: Option<[f32; 3]> = None;
    let mut progression_origin: Option<[f32; 2]> = None;
    let mut index = 0;
    while index < rest.len() {
        match rest[index].as_str() {
            "--no-packs" => {
                write_packs = false;
                index += 1;
                continue;
            }
            "--observed-only" => {
                options.observed_only = true;
                index += 1;
                continue;
            }
            "--periodic" => {
                options.periodic_tiling = true;
                index += 1;
                continue;
            }
            _ => {}
        }
        let value = rest
            .get(index + 1)
            .ok_or_else(|| format!("{} needs a value", rest[index]))?;
        match rest[index].as_str() {
            "--count" => count = parse(value, "--count")?,
            "--step" => step = parse_origin(value)?,
            "--dims" => {
                let parts: Vec<&str> = value.split(',').collect();
                options.dims = if parts.len() == 1 {
                    let dims: usize = parse(value, "--dims")?;
                    [dims; 3]
                } else if parts.len() == 3 {
                    [
                        parse(parts[0], "--dims x")?,
                        parse(parts[1], "--dims y")?,
                        parse(parts[2], "--dims z")?,
                    ]
                } else {
                    return Err(format!("dims {value:?} is not N or x,y,z"));
                };
            }
            "--cell" => options.cell = parse(value, "--cell")?,
            "--breadth" => options.max_breadth = parse(value, "--breadth")?,
            "--min-scale" => options.motor_min_scale = parse(value, "--min-scale")?,
            "--motors" => options.motors_per_atom = parse(value, "--motors")?,
            "--max-regions" => options.max_regions = parse(value, "--max-regions")?,
            "--origin" => origin = Some(parse_origin(value)?),
            "--progression-axis" => progression_axis = Some(parse_origin(value)?),
            "--progression-origin" => {
                let parts: Vec<&str> = value.split(',').collect();
                if parts.len() != 2 {
                    return Err(format!("progression origin {value:?} is not x,z"));
                }
                progression_origin = Some([
                    parse(parts[0], "--progression-origin x")?,
                    parse(parts[1], "--progression-origin z")?,
                ]);
            }
            "--toroidal-period" => options.toroidal_period_m = Some(parse(value, "--toroidal-period")?),
            "--json" => report_path = Some(value.clone()),
            other => return Err(format!("unknown advance option {other}")),
        }
        index += 2;
    }
    options.progression_axis = progression_axis;
    options.progression_origin = progression_origin;
    let bytes = std::fs::read(seed_path).map_err(|error| error.to_string())?;
    let seed = ImplicateSeed::decode(&bytes).or_else(|_| {
        let section = rheo_bundle::read_section(&bytes, "implicate")?;
        ImplicateSeed::decode(&section)
    })?;
    let start = origin.unwrap_or_else(|| {
        [
            seed.bounds.min[0] - options.cell,
            seed.bounds.min[1] - options.cell,
            seed.bounds.min[2] - options.cell,
        ]
    });
    let mut window = StreamWindow::new(seed, start, step, options);
    let mut overlap_total = 0u32;
    let mut mismatch_total = 0u32;
    let mut max_offset_error = 0.0f32;
    let mut max_normal_angle = 0.0f32;
    let mut rows = Vec::new();
    let world_cells = |brick: &rheo_dzog::unfoldment::UnfoldedBrick| {
        brick
            .complex
            .cells()
            .map(|cell| {
                let world = [
                    brick.support.origin[0] + (cell[0] as f32 + 0.5) * brick.support.cell,
                    brick.support.origin[1] + (cell[1] as f32 + 0.5) * brick.support.cell,
                    brick.support.origin[2] + (cell[2] as f32 + 0.5) * brick.support.cell,
                ];
                [
                    (world[0] / brick.support.cell).floor() as i32,
                    (world[1] / brick.support.cell).floor() as i32,
                    (world[2] / brick.support.cell).floor() as i32,
                ]
            })
            .collect::<std::collections::BTreeSet<_>>()
    };
    let rss_kb = || -> u64 {
        std::fs::read_to_string("/proc/self/status")
            .ok()
            .and_then(|text| {
                text.lines()
                    .find(|line| line.starts_with("VmRSS:"))
                    .and_then(|line| line.split_whitespace().nth(1))
                    .and_then(|value| value.parse().ok())
            })
            .unwrap_or(0)
    };
    let mut previous_cells = std::collections::BTreeSet::new();
    for window_index in 0..count {
        let brick = window.advance()?;
        let cells = world_cells(&brick);
        let raw_seam = window.last_seam;
        let (overlap, mismatch) = raw_seam.map_or((0, 0), |seam| {
            (seam.overlap_cells, seam.mismatch_cells)
        });
        overlap_total += overlap;
        mismatch_total += mismatch;
        let leading = cells.difference(&previous_cells).count();
        let evicted = previous_cells.difference(&cells).count();
        let retained = cells.intersection(&previous_cells).count();
        if let Some(seam) = raw_seam {
            max_offset_error = max_offset_error.max(seam.max_offset_error_m);
            max_normal_angle = max_normal_angle.max(seam.max_normal_angle_rad);
        }
        let digest = brick.digest();
        let digest_hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
        let origin = brick.support.origin;
        let regions = brick.complex.len();
        let observed_regions = brick.stats.observed_regions;
        let inferred_regions = brick.stats.inferred_regions;
        let forms = brick.stats.forms;
        let contacts = brick.stats.contacts;
        let rss = rss_kb();
        if write_packs {
            let path = format!("{prefix}_{window_index:03}.holn");
            std::fs::write(&path, brick.complex.pack().to_bytes())
                .map_err(|error| error.to_string())?;
        }
        rows.push(serde_json::json!({
            "index": window_index,
            "origin": origin,
            "digest": digest_hex,
            "regions": regions,
            "observed_regions": observed_regions,
            "inferred_regions": inferred_regions,
            "forms": forms,
            "contacts": contacts,
            "overlap_cells": overlap,
            "overlap_mismatch": mismatch,
            "raw_max_offset_error_m": raw_seam.map_or(0.0, |seam| seam.max_offset_error_m),
            "raw_max_normal_angle_rad": raw_seam.map_or(0.0, |seam| seam.max_normal_angle_rad),
            "raw_material_mismatch": raw_seam.map_or(0, |seam| seam.material_mismatch_cells),
            "leading_cells": leading,
            "evicted_cells": evicted,
            "retained_cells": retained,
            "rss_kb": rss,
        }));
        previous_cells = cells;
    }
    let report = serde_json::json!({
        "schema": "rheo-unfold-advance/1",
        "seed": seed_path,
        "dims": window.options.dims,
        "cell": window.options.cell,
        "step": step,
        "count": count,
        "travelled_m": window.travelled(),
        "overlap_cells": overlap_total,
        "mismatch_cells": mismatch_total,
        "max_offset_error_m": max_offset_error,
        "max_normal_angle_rad": max_normal_angle,
        "windows": rows,
    });
    if let Some(path) = report_path {
        std::fs::write(
            &path,
            serde_json::to_vec_pretty(&report).map_err(|error| error.to_string())?,
        )
        .map_err(|error| error.to_string())?;
    }
    println!(
        "advance: {count} windows, {:.1} m, {overlap_total} overlap cells, {mismatch_total} mismatches, max seam offset {max_offset_error:.6} m / {max_normal_angle:.6} rad",
        window.travelled()
    );
    Ok(())
}

fn stitch(seed_path: &str, holn_out: &str, scene_out: &str, rest: &[String]) -> Result<(), String> {
    let mut options = UnfoldOptions::default();
    let mut count = 3usize;
    let mut step = [0.0f32, 0.0, -8.0];
    let mut template = "out/pavilion_template.json".to_string();
    let mut index = 0;
    while index < rest.len() {
        let value = rest
            .get(index + 1)
            .ok_or_else(|| format!("{} needs a value", rest[index]))?;
        match rest[index].as_str() {
            "--count" => count = parse(value, "--count")?,
            "--step" => step = parse_origin(value)?,
            "--dims" => {
                let dims: usize = parse(value, "--dims")?;
                options.dims = [dims; 3];
            }
            "--cell" => options.cell = parse(value, "--cell")?,
            "--breadth" => options.max_breadth = parse(value, "--breadth")?,
            "--min-scale" => options.motor_min_scale = parse(value, "--min-scale")?,
            "--origin" => options.origin = Some(parse_origin(value)?),
            "--template" => template = value.clone(),
            other => return Err(format!("unknown stitch option {other}")),
        }
        index += 2;
    }
    let bytes = std::fs::read(seed_path).map_err(|error| error.to_string())?;
    let seed = ImplicateSeed::decode(&bytes)?;
    let start = options.origin.unwrap_or_else(|| {
        [
            seed.bounds.min[0] - options.cell,
            seed.bounds.min[1] - options.cell,
            seed.bounds.min[2] - options.cell,
        ]
    });
    eprintln!(
        "stitch options dims {:?} cell {} count {count} step {step:?}",
        options.dims, options.cell
    );
    let (complex, forms, stats) = stitch_windows(&seed, start, step, count, options)?;
    std::fs::write(holn_out, complex.pack().to_bytes()).map_err(|error| error.to_string())?;
    let mut scene: serde_json::Value = serde_json::from_slice(
        &std::fs::read(&template).map_err(|error| format!("{template}: {error}"))?,
    )
    .map_err(|error| error.to_string())?;
    let mut room_min = [f32::INFINITY; 3];
    let mut room_max = [f32::NEG_INFINITY; 3];
    for cell in complex.cells() {
        for axis in 0..3 {
            let center =
                complex.support.origin[axis] + (cell[axis] as f32 + 0.5) * complex.support.cell;
            room_min[axis] = room_min[axis].min(center);
            room_max[axis] = room_max[axis].max(center);
        }
    }
    if !room_min.iter().all(|value| value.is_finite()) {
        room_min = complex.support.origin;
        room_max = [
            room_min[0] + complex.support.dims[0] as f32 * complex.support.cell,
            room_min[1] + complex.support.dims[1] as f32 * complex.support.cell,
            room_min[2] + complex.support.dims[2] as f32 * complex.support.cell,
        ];
    } else {
        for axis in 0..3 {
            room_min[axis] -= complex.support.cell;
            room_max[axis] += complex.support.cell;
        }
    }
    let panels = forms_to_panels(&forms, &seed.materials, room_min, room_max);
    scene["room"] = serde_json::json!({"min": room_min, "max": room_max});
    scene["panels"] = serde_json::json!(panels);
    std::fs::write(
        scene_out,
        serde_json::to_vec_pretty(&scene).map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())?;
    println!(
        "stitch: {} windows, {} regions, {} overlap cells, {} mismatches, {} forms",
        stats.windows, stats.regions, stats.overlap_cells, stats.overlap_mismatch, stats.forms
    );
    println!("wrote {holn_out} and {scene_out}");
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
