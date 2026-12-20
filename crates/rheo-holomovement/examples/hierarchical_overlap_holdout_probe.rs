//! Phase E2b probe: hierarchy-coupled overlapping motif continuation.

use std::io::{Read, Write};

use rheo_holomovement::evaluate_hierarchical_overlap_holdout;
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
struct GridInput {
    group: String,
    rank: u8,
    shape: [usize; 3],
    sweep_axis: usize,
    fit_extent: usize,
    coarse_motif_count: usize,
    fine_motif_count: usize,
    coarse_features: Vec<Vec<f64>>,
    fine_features: Vec<Vec<f64>>,
}

#[derive(Clone, Debug, Deserialize)]
struct HierarchicalInput {
    grids: Vec<GridInput>,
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
    let input: HierarchicalInput = serde_json::from_str(&input_text)
        .map_err(|error| format!("hierarchical probe input: {error}"))?;
    let mut rows = Vec::with_capacity(input.grids.len());
    for grid in &input.grids {
        let evaluation = evaluate_hierarchical_overlap_holdout(
            grid.rank,
            grid.shape,
            &grid.coarse_features,
            &grid.fine_features,
            grid.sweep_axis,
            grid.fit_extent,
            grid.coarse_motif_count,
            grid.fine_motif_count,
        )
        .map_err(|error| format!("{}: {error:?}", grid.group))?;
        rows.push(serde_json::json!({
            "group": grid.group,
            "evaluation": evaluation,
        }));
    }
    let text = serde_json::to_string_pretty(&serde_json::json!({
        "schema": "rheo-hierarchical-overlap-probe/1",
        "rows": rows,
    }))
    .map_err(|error| format!("hierarchical probe output: {error}"))?;
    if let Some(path) = args.get(2) {
        std::fs::write(path, format!("{text}\n")).map_err(|error| format!("{path}: {error}"))?;
    } else {
        std::io::stdout()
            .write_all(format!("{text}\n").as_bytes())
            .map_err(|error| format!("stdout: {error}"))?;
    }
    Ok(())
}
