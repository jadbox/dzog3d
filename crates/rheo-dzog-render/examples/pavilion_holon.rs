//! Write the fitted pavilion family as a HOLN pack and a scene record.
//!
//! usage: cargo run --profile fast -p rheo-dzog-render --example pavilion_holon -- out/pavilion.holn [out/pavilion_scene.json]

use std::path::PathBuf;

use rheo_dzog_render::pavilion::{PavilionParams, pavilion_family};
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
    let params = PavilionParams::fitted().shifted_y(0.035);
    let projection = pavilion_family(&params)?;
    let pack = projection.complex.pack();
    std::fs::write(&path, pack.to_bytes())
        .map_err(|error| format!("{}: {error}", path.display()))?;

    let mut capsules = Vec::new();
    for capsule in &projection.capsules {
        capsules.push(json!({
            "a": capsule.a,
            "b": capsule.b,
            "radius": capsule.radius,
            "color": capsule.material.albedo,
            "emission": capsule.material.emission,
        }));
    }
    // The scene record has no sphere primitive; a sphere is a zero-length
    // capsule, the same boundary with a radial end.
    for sphere in &projection.spheres {
        // The scene record has no sphere; a near-zero capsule carries the same
        // radial boundary without a degenerate a == b segment.
        let down = [sphere.center[0], sphere.center[1] - 0.01, sphere.center[2]];
        let up = [sphere.center[0], sphere.center[1] + 0.01, sphere.center[2]];
        capsules.push(json!({
            "a": down,
            "b": up,
            "radius": sphere.radius,
            "color": sphere.material.albedo,
            "emission": sphere.material.emission,
        }));
    }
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
    scene["room"] = json!({"min": params.room_min, "max": params.room_max});
    scene["floor"] = json!(params.floor);
    scene["floor_scene"] = json!(params.floor);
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
    scene["capsules"] = json!(capsules);
    scene["lights"] = json!(lights);
    // A real flat water boundary: a thin transmissive panel. The shader path
    // refracts through the slab, reflects the boundary and absorbs over the
    // water depth; the pulse bends its normal through the same sample.
    // A real water boundary: a transmissive water orb on a stone pedestal.
    // The glass path gives reflection/refraction; the pulse bends its normal
    // through the same pulse_response sample.
    capsules.push(json!({
        "a": [-2.4, params.floor, -20.2],
        "b": [-2.4, params.floor + 0.45, -20.2],
        "radius": 0.35,
        "color": [0.20, 0.19, 0.17],
        "emission": 0.0,
    }));
    scene["spheres"] = json!([{
        "center": [-2.4, params.floor + 1.10, -20.2],
        "radius": 0.65,
        "albedo": [0.05, 0.12, 0.14],
        "roughness": 0.02,
        "metallic": 0.0,
        "transmission": 1.0,
        "ior": 1.333,
        "density": 1.5,
        "absorption": [0.35, 0.15, 0.08],
    }]);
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
        "min": [-3.8, params.floor + 0.10, -17.8],
        "max": [-2.1, params.floor + 1.10, -17.8],
        "columns": 16,
        "rows": 8,
        "thickness": 0.03,
        "color": [0.30, 0.20, 0.12],
        "amplitude": 0.45,
    });
    // A swarm is the same front's nodal ring: motes organize on the pulse
    // radius, no agent steers another.
    scene["swarm"] = json!({
        "center": [0.35, params.floor + 1.20, -18.9],
        "count": 48,
        "radius": 4.0,
        "size": 0.018,
        "color": [0.75, 0.95, 0.55],
        "emission": 1.2,
    });
    scene["panels"] = json!(panels);
    // A dynamic silk lattice on the garden side of the gate. The player reads
    // this record and sets the frame's dynamic capsule section; the threads
    // are displaced by the same pulse strain, not by a static panel.
    scene["cloth"] = json!({
        "min": [-3.60, params.floor + 0.25, -14.85],
        "max": [-2.60, params.floor + 2.60, -14.85],
        "columns": 10,
        "rows": 12,
        "radius": 0.012,
        "color": [0.72, 0.67, 0.58],
        "amplitude": 0.65,
    });
    let options = scene["options"].as_object_mut().ok_or("template has no options")?;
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
