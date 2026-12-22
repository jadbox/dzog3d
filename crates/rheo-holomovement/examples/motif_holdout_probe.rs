//! Fit/holdout probe for motif-mode closure on observed feature grids.

use std::io::{Read, Write};

use rheo_holomovement::{ClosureConfig, evaluate_motif_chart_holdout};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize)]
struct GridInput {
    group: String,
    rank: u8,
    shape: [usize; 3],
    sweep_axis: usize,
    fit_extent: usize,
    motif_count: usize,
    features: Vec<Vec<f64>>,
}

#[derive(Clone, Debug, Deserialize)]
struct HoldoutInput {
    grids: Vec<GridInput>,
}

#[derive(Clone, Debug, Serialize)]
struct HoldoutRow {
    group: String,
    evaluation: rheo_holomovement::MotifHoldoutEvaluation,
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
    let input: HoldoutInput =
        serde_json::from_str(&input_text).map_err(|error| format!("holdout probe input: {error}"))?;
    let mut reports = Vec::with_capacity(input.grids.len());
    for grid in &input.grids {
        let config = if grid.rank == 2 {
            ClosureConfig {
                max_neighbors: 4,
                ..ClosureConfig::default()
            }
        } else {
            ClosureConfig::default()
        };
        let evaluation = evaluate_motif_chart_holdout(
            grid.rank,
            grid.shape,
            &grid.features,
            grid.sweep_axis,
            grid.fit_extent,
            grid.motif_count,
            &config,
        )
        .map_err(|error| format!("{}: {error:?}", grid.group))?;
        reports.push(HoldoutRow {
            group: grid.group.clone(),
            evaluation,
        });
    }
    let text = serde_json::to_string_pretty(&serde_json::json!({
        "schema": "rheo-motif-holdout-probe/1",
        "rows": reports,
    }))
    .map_err(|error| format!("holdout probe output: {error}"))?;
    if let Some(path) = args.get(2) {
        std::fs::write(path, format!("{text}\n")).map_err(|error| format!("{path}: {error}"))?;
    } else {
        std::io::stdout()
            .write_all(format!("{text}\n").as_bytes())
            .map_err(|error| format!("stdout: {error}"))?;
    }
    Ok(())
}
