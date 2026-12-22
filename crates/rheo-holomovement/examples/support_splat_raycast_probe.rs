//! Phase E3f probe: oriented contact-splat support-field raycast.

use std::io::{Read, Write};

use rheo_holomovement::evaluate_support_splat_raycast;
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
struct ViewInput {
    name: String,
    ray_origin: [f64; 3],
    directions: Vec<[f64; 3]>,
    observed_depths: Vec<f64>,
    baseline_depths: Vec<f64>,
    observed_normals: Vec<[f64; 3]>,
    grid: [usize; 2],
}

#[derive(Clone, Debug, Deserialize)]
struct WorldInput {
    name: String,
    fit_points: Vec<[f64; 3]>,
    fit_normals: Vec<[f64; 3]>,
    splat_radius: f64,
    views: Vec<ViewInput>,
}

#[derive(Clone, Debug, Deserialize)]
struct SplatInput {
    worlds: Vec<WorldInput>,
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let mut input_text = String::new();
    if let Some(path) = args.get(1) {
        input_text = std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
    } else {
        std::io::stdin()
            .read_to_string(&mut input_text)
            .map_err(|error| format!("stdin: {error}"))?;
    }
    let input: SplatInput =
        serde_json::from_str(&input_text).map_err(|error| format!("splat probe input: {error}"))?;
    let mut rows = Vec::new();
    for world in &input.worlds {
        for view in &world.views {
            let evaluation = evaluate_support_splat_raycast(
                &world.fit_points,
                &world.fit_normals,
                world.splat_radius,
                view.ray_origin,
                &view.directions,
                &view.observed_depths,
                &view.baseline_depths,
                &view.observed_normals,
                view.grid,
            )
            .map_err(|error| format!("{}/{}: {error:?}", world.name, view.name))?;
            rows.push(serde_json::json!({
                "name": format!("{}/{}", world.name, view.name),
                "evaluation": evaluation,
            }));
        }
    }
    let text = serde_json::to_string_pretty(&serde_json::json!({
        "schema": "rheo-support-splat-probe/1",
        "rows": rows,
    }))
    .map_err(|error| format!("splat probe output: {error}"))?;
    if let Some(path) = args.get(2) {
        std::fs::write(path, format!("{text}\n")).map_err(|error| format!("{path}: {error}"))?;
    } else {
        std::io::stdout()
            .write_all(format!("{text}\n").as_bytes())
            .map_err(|error| format!("stdout: {error}"))?;
    }
    Ok(())
}
