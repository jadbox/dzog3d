//! Phase E3e probe: extract bounded support-plane regions from fit points and
//! consume them via held-out ray casting (support-radius bounded hits).

use std::io::{Read, Write};

use rheo_holomovement::{
    SupportPlaneChart, evaluate_support_plane_raycast, extract_support_planes,
};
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
    tolerance: f64,
    max_planes: usize,
    min_inliers: usize,
    iterations: usize,
    sample_cap: usize,
    views: Vec<ViewInput>,
}

#[derive(Clone, Debug, Deserialize)]
struct BoundedInput {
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
    let input: BoundedInput =
        serde_json::from_str(&input_text).map_err(|error| format!("bounded probe input: {error}"))?;
    let mut rows = Vec::new();
    for world in &input.worlds {
        let (planes, assignments) = extract_support_planes(
            &world.fit_points,
            world.tolerance,
            world.max_planes,
            world.min_inliers,
            world.iterations,
            world.sample_cap,
        )
        .map_err(|error| format!("{}: {error:?}", world.name))?;
        let assigned = assignments.iter().filter(|&&id| id >= 0).count();
        let chart = SupportPlaneChart {
            rank: 3,
            fit_views: world.views.len().max(1),
            tolerance: world.tolerance,
            assigned_fit_fraction: assigned as f64 / world.fit_points.len().max(1) as f64,
            planes,
        };
        for view in &world.views {
            let evaluation = evaluate_support_plane_raycast(
                &chart,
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
                "planes": chart.planes.len(),
                "assigned_fit_fraction": chart.assigned_fit_fraction,
                "evaluation": evaluation,
            }));
        }
    }
    let text = serde_json::to_string_pretty(&serde_json::json!({
        "schema": "rheo-bounded-support-plane-probe/1",
        "rows": rows,
    }))
    .map_err(|error| format!("bounded probe output: {error}"))?;
    if let Some(path) = args.get(2) {
        std::fs::write(path, format!("{text}\n")).map_err(|error| format!("{path}: {error}"))?;
    } else {
        std::io::stdout()
            .write_all(format!("{text}\n").as_bytes())
            .map_err(|error| format!("stdout: {error}"))?;
    }
    Ok(())
}
