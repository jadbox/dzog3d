//! Phase E3b probe: contact-conditioned support-plane region transfer.

use std::io::{Read, Write};

use rheo_holomovement::evaluate_support_plane_transfer;
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
struct CaseInput {
    name: String,
    tolerance: f64,
    max_planes: usize,
    min_inliers: usize,
    iterations: usize,
    sample_cap: usize,
    fit_points: Vec<[f64; 3]>,
    holdout_points: Vec<[f64; 3]>,
}

#[derive(Clone, Debug, Deserialize)]
struct SupportInput {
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
    let input: SupportInput =
        serde_json::from_str(&input_text).map_err(|error| format!("support probe input: {error}"))?;
    let mut rows = Vec::with_capacity(input.cases.len());
    for case in &input.cases {
        let evaluation = evaluate_support_plane_transfer(
            &case.fit_points,
            &case.holdout_points,
            case.tolerance,
            case.max_planes,
            case.min_inliers,
            case.iterations,
            case.sample_cap,
        )
        .map_err(|error| format!("{}: {error:?}", case.name))?;
        rows.push(serde_json::json!({
            "name": case.name,
            "evaluation": evaluation,
        }));
    }
    let text = serde_json::to_string_pretty(&serde_json::json!({
        "schema": "rheo-support-plane-probe/1",
        "rows": rows,
    }))
    .map_err(|error| format!("support probe output: {error}"))?;
    if let Some(path) = args.get(2) {
        std::fs::write(path, format!("{text}\n")).map_err(|error| format!("{path}: {error}"))?;
    } else {
        std::io::stdout()
            .write_all(format!("{text}\n").as_bytes())
            .map_err(|error| format!("stdout: {error}"))?;
    }
    Ok(())
}
