//! Write the fitted pavilion family as a HOLN pack and a scene record.
//!
//! usage: cargo run --profile fast -p rheo-dzog-render --example pavilion_holon -- out/pavilion.holn [out/pavilion_scene.json]

use std::path::PathBuf;

use rheo_dzog::implicate::ImplicateSeed;
use rheo_dzog_render::pavilion::{HeatSeed, PavilionParams, pavilion_family_seeded, pavilion_room};
use serde_json::json;

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let path = args
        .next()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("out/pavilion.holn"));
    let scene_path = args
        .next()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("out/pavilion_scene.json"));
    let template_path = args
        .next()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("out/pavilion_template.json"));
    // The generated level repeats the fitted court behind its far gate.
    let courts = args
        .next()
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(2);
    // The residual cloud is the analysis-by-synthesis diagnostic, not public
    // geometry: its free clumps float where the back-projection landed. Keep
    // it out of the reveal unless the caller asks for the diagnostic scene.
    let residual = std::env::var("PAVILION_RESIDUAL").map_or(true, |value| value != "0");
    // Growth seeds are the registered observed-heat clusters. Missing seeds
    // keep the fitted family; present seeds unfold the field-grown layer.
    let load_seeds = |path: &str, free: bool| -> Vec<HeatSeed> {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
            .and_then(|value| value.get("seeds").and_then(|s| s.as_array()).cloned())
            .map(|values| {
                values
                    .iter()
                    .filter_map(|value| {
                        let p = value.get("p")?.as_array()?;
                        let n = value.get("n")?.as_array()?;
                        let color = value.get("color")?.as_array()?;
                        let at = |v: &[serde_json::Value]| -> Option<[f32; 3]> {
                            Some([
                                v[0].as_f64()? as f32,
                                v[1].as_f64()? as f32,
                                v[2].as_f64()? as f32,
                            ])
                        };
                        Some(HeatSeed {
                            p: at(p)?,
                            n: at(n)?,
                            color: at(color)?,
                            heat: value.get("heat")?.as_f64()? as f32,
                            free,
                        })
                    })
                    .collect()
            })
            .unwrap_or_default()
    };
    // The contact hedge is an observed p-set transfer, not a film
    // constant: normalized positions/colours from the registered clusters on
    // the fitted court hedge. `auto` asks for that summary; a number is a
    // diagnostic override.
    let fitted = PavilionParams::fitted().shifted_y(0.035);
    let (room_min, room_max) = pavilion_room(&fitted);
    let contact_cloud = load_seeds("out/pavilion_heat_seeds.json", false);
    let hedge_depth = fitted.court[3] - fitted.court[1];
    let left_inner = room_min[0];
    let right_inner = room_max[0] - 0.34;
    let mut hedge_p_sets: Vec<(f32, f32, f32, [f32; 3])> = contact_cloud
        .iter()
        .filter_map(|seed| {
            if seed.p[1] < fitted.floor - 0.2
                || seed.p[1] > fitted.floor + 1.8
                || seed.p[2] < fitted.court[1]
                || seed.p[2] > fitted.court[3]
            {
                return None;
            }
            let left = seed.p[0] > left_inner - 0.4 && seed.p[0] < left_inner + 0.7;
            let right = seed.p[0] > right_inner - 0.7 && seed.p[0] < right_inner + 1.0;
            if !left && !right {
                return None;
            }
            // Both court sides are the same hedge relation; the right-side
            // observed set transfers to the left run by mirroring u.
            let u = if left {
                ((seed.p[0] - left_inner) / 0.34).clamp(0.0, 1.0)
            } else {
                1.0 - ((seed.p[0] - right_inner) / 0.34).clamp(0.0, 1.0)
            };
            let v = ((seed.p[2] - fitted.court[1]) / hedge_depth).clamp(0.0, 1.0);
            Some((u, v, seed.heat, seed.color))
        })
        .collect();
    hedge_p_sets.sort_by(|a, b| b.2.total_cmp(&a.2));
    let mut contact_p_sets = [[0.0; 6]; 8];
    let mut contact_p_set_count = 0u32;
    for (u, v, heat, color) in hedge_p_sets.iter().take(8) {
        contact_p_sets[contact_p_set_count as usize] = [
            *u,
            *v,
            *heat,
            color[0].clamp(0.0, 1.0),
            color[1].clamp(0.0, 1.0),
            color[2].clamp(0.0, 1.0),
        ];
        contact_p_set_count += 1;
    }
    let learned_heat = if hedge_p_sets.is_empty() {
        0.0
    } else {
        hedge_p_sets.iter().map(|p| p.2).sum::<f32>() / hedge_p_sets.len() as f32
    };
    let contact_mode = std::env::var("PAVILION_CONTACT_HEDGE").ok();
    let contact_heat = match contact_mode.as_deref() {
        Some("auto") => learned_heat,
        Some(value) => value.parse().unwrap_or(0.0),
        None => 0.0,
    };
    eprintln!(
        "contact hedge heat {contact_heat:.3}, p-sets {contact_p_set_count} (learned {learned_heat:.3})"
    );
    let base = match std::env::var("PAVILION_SEED") {
        Ok(path) => {
            let bytes = std::fs::read(&path).map_err(|error| format!("{path}: {error}"))?;
            let seed = ImplicateSeed::decode(&bytes)?;
            eprintln!(
                "pavilion seed {}: {} atoms, bay {:.2} m, cell {:.2} m",
                path,
                seed.stats().atoms,
                PavilionParams::from_seed(&seed).bay,
                PavilionParams::from_seed(&seed).support_cell
            );
            PavilionParams::from_seed(&seed)
        }
        Err(_) => PavilionParams::fitted(),
    };
    let mut params = base
        .shifted_y(0.035)
        .extended(courts)
        .with_water(-1.0)
        .detailed(!residual);
    // The bay is the terminal terrace; long seeded extensions drop it so the
    // pack stays inside the 192-cell window (the generator law is the repeat,
    // the pack is a window on it).
    if std::env::var("PAVILION_BAY").map_or(true, |v| v != "0") {
        params = params.with_terrace_bay();
    }
    let mut params = params
        .with_contact_hedge(contact_heat)
        .with_contact_p_sets(contact_p_sets, contact_p_set_count);
    if let Ok(cell) = std::env::var("PAVILION_CELL") {
        params.support_cell = cell
            .parse::<f32>()
            .unwrap_or(params.support_cell)
            .clamp(0.25, 0.5);
    }
    let mut seeds = load_seeds("out/pavilion_growth_seeds.json", false);
    if residual {
        seeds.extend(load_seeds("out/pavilion_residual_seeds.json", true));
    }
    let projection = pavilion_family_seeded(&params, &seeds)?;
    let pack = projection.complex.pack();
    std::fs::write(&path, pack.to_bytes())
        .map_err(|error| format!("{}: {error}", path.display()))?;
    // Occupancy is the pack's own support projection, not the Python template's
    // baked grid. One bit per 0.25 m cell, x-fastest.
    let dims = [
        pack.dims[0] as usize,
        pack.dims[1] as usize,
        pack.dims[2] as usize,
    ];
    let cells = dims[0] * dims[1] * dims[2];
    let mut open = vec![1u8; cells];
    let mut aperture = vec![1.0f32; cells];
    let max = [
        pack.support_origin[0] + dims[0] as f32 * pack.support_cell,
        pack.support_origin[1] + dims[1] as f32 * pack.support_cell,
        pack.support_origin[2] + dims[2] as f32 * pack.support_cell,
    ];
    pack.project_support(dims, pack.support_origin, max, &mut open, &mut aperture)?;
    let mut words = vec![0u32; cells.div_ceil(32)];
    for (index, code) in open.iter().enumerate() {
        if *code == 0 {
            words[index / 32] |= 1u32 << (index % 32);
        }
    }

    let mut capsules = Vec::new();
    for capsule in &projection.capsules {
        capsules.push(json!({
            "a": capsule.a,
            "b": capsule.b,
            "radius": capsule.radius,
            "radius_b": capsule.radius_b,
            "blend": capsule.blend,
            "relief": capsule.relief,
            "color": capsule.material.albedo,
            "emission": capsule.material.emission,
            "metallic": capsule.material.metallic,
            "roughness": capsule.material.roughness,
            "form": capsule.material.form.kind,
            "form_scale": capsule.material.form.scale,
            "form_depth": capsule.material.form.depth,
            "form_anisotropy": capsule.material.form.anisotropy,
        }));
    }
    // A sphere is a sphere: the analytic boundary is smoother than a
    // near-zero capsule and carries the same region. The scene's sphere list
    // is the one place the radial boundary lives.
    let mut sphere_records: Vec<_> = projection
        .spheres
        .iter()
        .map(|sphere| {
            json!({
                "center": sphere.center,
                "radius": sphere.radius,
                "albedo": sphere.material.albedo,
                "emission": sphere.material.emission,
                "roughness": sphere.material.roughness,
                "metallic": sphere.material.metallic,
                // A leaf clump is a radial boundary with a clumped surface,
                // not a billiard ball: the same sphere field, one octave up.
                "surface_amplitude": 0.075,
                "surface_frequency": 21.0,
                "surface_phase": sphere.center[0] + sphere.center[2],
            })
        })
        .collect();
    let mut panels: Vec<_> = projection
        .panels
        .iter()
        .map(|panel| {
            // A fitted panel still names a reflectance page. One texel of its
            // own albedo, alpha 0: the atlas has no empty-tile seams, and the
            // structural light/shadow path reads the panel as a surface.
            let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
            json!({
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
                // A transmissive boundary is its medium, not an observed
                // page: leaving the sample out exposes the synthetic material
                // slot (and its IOR/absorption) to the glass pass.
                "sample": if panel.material.transmission > 0.0 {
                    serde_json::Value::Null
                } else {
                    json!({
                        "width": 1,
                        "height": 1,
                        "rgba": [
                            channel(panel.material.albedo[0]),
                            channel(panel.material.albedo[1]),
                            channel(panel.material.albedo[2]),
                            0
                        ]
                    })
                },
                "sample_provenance": "fitted-albedo-page",
                "style_provenance": "inferred-material",
            })
        })
        .collect();
    let lights: Vec<_> = projection
        .lights
        .iter()
        .map(|light| {
            json!({
                "position": light.position,
                "color": light.color,
                "intensity": light.intensity,
                "radius": light.radius,
            })
        })
        .collect();
    // The template is the fitted scene's non-geometry record: sky, occupancy,
    // light colour and provenance survive the geometry port. Only the family
    // fields are replaced.
    let mut scene: serde_json::Value = serde_json::from_slice(
        &std::fs::read(&template_path)
            .map_err(|error| format!("{}: {error}", template_path.display()))?,
    )
    .map_err(|error| format!("{}: {error}", template_path.display()))?;
    let (room_min, room_max) = pavilion_room(&params);
    scene["room"] = json!({"min": room_min, "max": room_max});
    scene["floor"] = json!(params.floor);
    scene["floor_scene"] = json!(params.floor);
    // Material/density pass: the inferred surfaces carry the same analytic
    // relief as the fitted panels, with the pavilion's grain a little stronger.
    if let Some(options) = scene.get_mut("options").and_then(|o| o.as_object_mut()) {
        options.insert("surface_relief".into(), json!(true));
        options.insert("surface_relief_gain".into(), json!(2.0));
        options.insert("textures".into(), json!(true));
    }
    // The template camera is in the pre-datum frame; use the observed pose,
    // which is already in the render frame and inside the density.
    scene["camera"] = json!({
        "position": [0.0, 0.3935125, 0.0],
        "yaw": 2.9820857,
        "pitch": -0.0156969,
        "fov_deg": 64.168556,
    });
    // The Rust family is an open pavilion; the seed's apertures are its old
    // shell faces and would reject the new room.
    scene["apertures"] = json!([]);
    // The generated level repeats the court module behind the far gate. This
    // record is provenance, not a second geometry list.
    scene["extension"] = json!({
        "family": "court_module",
        "provenance": "inferred",
        "courts": params.extension_courts,
        "depth": params.court[3] - params.court[1],
        "gate_half_width": 1.55,
        "bay": params.bay,
    });
    scene["capsules"] = json!(capsules);
    scene["lights"] = json!(lights);
    // A real flat water boundary: a thin transmissive panel. The shader path
    // refracts through the slab, reflects the boundary and absorbs over the
    // water depth; the pulse bends its normal through the same sample.
    // A dynamic water orb was tested here and removed: the sphere path reads
    // as a matte balloon in free roam, not a water boundary.
    scene["spheres"] = json!(sphere_records);
    // The dynamic wood sheet was tested here and removed: at eye level it read
    // as a broken crate, not a beam. The pulse band carries the strain on the
    // fitted timber.
    scene["panels"] = json!(panels);
    // The courtyard sky is the film-run fit carried in Rust, not the Python
    // template's record. The sun direction is the measured elevation 38 deg,
    // azimuth 287 deg; the rest is the observed sky fit.
    scene["sky"] = json!({
        "sun_direction": [0.23039181530475616, 0.6156615018844604, -0.7535785436630249],
        "sun_color": [1.0, 0.86, 0.62],
        "sun_intensity": 2.4,
        "haze": 0.004,
        "provenance": "inferred-sky",
    });
    scene["occupancy"] = json!({
        "cell": pack.support_cell,
        "dims": dims,
        "words": words,
        "provenance": "inferred-from-depth",
        "support": "holon-pack",
    });
    // The dynamic cloth lattice was tested here and rejected: below the pixel
    // footprint its weave read as a gray slab. The pulse band and the fitted
    // timber carry the reveal.
    let options = scene["options"]
        .as_object_mut()
        .ok_or("template has no options")?;
    for (key, value) in [
        ("scene_base", json!(true)),
        ("no_shell", json!(true)),
        ("textures", json!(true)),
        ("exposure", json!(0.65)),
        ("volumetric", json!(false)),
        ("gi_albedo", json!(0.55)),
    ] {
        options.insert(key.to_string(), value);
    }
    std::fs::write(&scene_path, serde_json::to_vec_pretty(&scene).unwrap())
        .map_err(|error| format!("{}: {error}", scene_path.display()))?;
    println!(
        "pavilion: {} panels, {} capsules, {} spheres, {} lights, {} regions, {} planes, dims {:?}, {} bytes",
        projection.stats.panels,
        projection.stats.capsules,
        projection.stats.spheres,
        projection.stats.lights,
        projection.stats.regions,
        pack.plane_count,
        pack.dims,
        pack.to_bytes().len()
    );
    Ok(())
}
