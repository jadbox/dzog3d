//! Write the fitted pavilion family as a HOLN pack and a scene record.
//!
//! usage: cargo run --profile fast -p rheo-dzog-render --example pavilion_holon -- out/pavilion.holn [out/pavilion_scene.json]

use std::path::PathBuf;

use rheo_dzog_render::pavilion::{pavilion_family_seeded, pavilion_room, HeatSeed, PavilionParams};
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
    let params = PavilionParams::fitted().shifted_y(0.035).extended(courts);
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
    let mut seeds = load_seeds("out/pavilion_growth_seeds.json", false);
    // The residual cloud is the analysis-by-synthesis diagnostic, not public
    // geometry: its free clumps float where the back-projection landed. Keep
    // it out of the reveal unless the caller asks for the diagnostic scene.
    if std::env::var("PAVILION_RESIDUAL").map_or(true, |value| value != "0") {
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
    // A real water boundary: a transmissive water orb on a stone pedestal.
    // The glass path gives reflection/refraction; the pulse bends its normal
    // through the same pulse_response sample.
    capsules.push(json!({
        "a": [2.4, params.floor, -20.2],
        "b": [2.4, params.floor + 0.45, -20.2],
        "radius": 0.35,
        "color": [0.20, 0.19, 0.17],
        "emission": 0.0,
    }));
    sphere_records.push(json!({
        "center": [2.4, params.floor + 1.10, -20.2],
        "radius": 0.65,
        "albedo": [0.05, 0.12, 0.14],
        "roughness": 0.02,
        "metallic": 0.0,
        "transmission": 1.0,
        "ior": 1.333,
        "density": 1.5,
        "absorption": [0.35, 0.15, 0.08],
    }));
    scene["spheres"] = json!(sphere_records);
    // A wood beam across two stone supports; the player bends its segments
    // with the same pulse strain. This is dynamic wood, not a static panel.
    for x in [-3.8, -2.1] {
        capsules.push(json!({
            "a": [x, params.floor, -17.8],
            "b": [x, params.floor + 0.55, -17.8],
            "radius": 0.14,
            "color": [0.20, 0.19, 0.17],
            "emission": 0.0,
        }));
    }
    scene["wood"] = json!({
        "min": [2.1, params.floor + 0.10, -17.8],
        "max": [3.8, params.floor + 1.10, -17.8],
        "columns": 16,
        "rows": 8,
        "thickness": 0.03,
        "color": [0.30, 0.20, 0.12],
        "amplitude": 0.45,
    });
    // A swarm is the same front's nodal ring: motes organize on the pulse
    // radius, no agent steers another.
    scene["swarm"] = json!({
        "center": [-0.35, params.floor + 1.20, -18.9],
        "count": 48,
        "radius": 4.0,
        "size": 0.018,
        "color": [0.75, 0.95, 0.55],
        "emission": 1.2,
        // Inside the hedge faces: the ring is confined to the court, never
        // through the exterior wall.
        // The court is mirrored in x; these are the inner hedge faces of the
        // mirrored court.
        "bounds": [
            -params.court[2] + 0.34,
            params.court[1] + 0.34,
            -params.court[0] - 0.34,
            params.court[3] - 0.34,
        ],
    });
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
    // A dynamic silk lattice on the garden side of the gate. The player reads
    // this record and sets the frame's dynamic capsule section; the threads
    // are displaced by the same pulse strain, not by a static panel.
    scene["cloth"] = json!({
        "min": [2.60, params.floor + 0.25, -14.85],
        "max": [3.60, params.floor + 2.60, -14.85],
        "columns": 24,
        "rows": 28,
        "radius": 0.012,
        "color": [0.72, 0.67, 0.58],
        "amplitude": 0.65,
    });
    let options = scene["options"]
        .as_object_mut()
        .ok_or("template has no options")?;
    for (key, value) in [
        ("scene_base", json!(true)),
        ("no_shell", json!(true)),
        ("textures", json!(false)),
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
