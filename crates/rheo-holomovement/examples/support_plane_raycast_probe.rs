//! Phase E3d probe: consume support-plane charts as geometry by ray casting
//! held-out view rays and scoring depth/normal/edge reconstruction.

use std::io::{Read, Write};

use rheo_holomovement::{SupportPlaneChart, evaluate_support_plane_raycast};
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
struct CaseInput {
    name: String,
    chart: SupportPlaneChart,
    ray_origin: [f64; 3],
    directions: Vec<[f64; 3]>,
    observed_depths: Vec<f64>,
    baseline_depths: Vec<f64>,
    observed_normals: Vec<[f64; 3]>,
    grid: [usize; 2],
}

#[derive(Clone, Debug, Deserialize)]
struct RaycastInput {
    cases: Vec<CaseInput>,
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
    let input: RaycastInput =
        serde_json::from_str(&input_text).map_err(|error| format!("raycast probe input: {error}"))?;
    let mut rows = Vec::with_capacity(input.cases.len());
    for case in &input.cases {
        let evaluation = evaluate_support_plane_raycast(
            &case.chart,
            case.ray_origin,
            &case.directions,
            &case.observed_depths,
            &case.baseline_depths,
            &case.observed_normals,
            case.grid,
        )
        .map_err(|error| format!("{}: {error:?}", case.name))?;
        rows.push(serde_json::json!({
            "name": case.name,
            "evaluation": evaluation,
        }));
    }
    let text = serde_json::to_string_pretty(&serde_json::json!({
        "schema": "rheo-support-plane-raycast-probe/1",
        "rows": rows,
    }))
    .map_err(|error| format!("raycast probe output: {error}"))?;
    if let Some(path) = args.get(2) {
        std::fs::write(path, format!("{text}\n")).map_err(|error| format!("{path}: {error}"))?;
    } else {
        std::io::stdout()
            .write_all(format!("{text}\n").as_bytes())
            .map_err(|error| format!("stdout: {error}"))?;
    }
    Ok(())
}
