//! Phase E2 probe: overlapping-motif local context continuation on fit/holdout
//! feature grids.

use std::io::{Read, Write};

use rheo_holomovement::evaluate_overlap_motif_holdout;
use serde::Deserialize;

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
struct OverlapInput {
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
    let input: OverlapInput =
        serde_json::from_str(&input_text).map_err(|error| format!("overlap probe input: {error}"))?;
    let mut rows = Vec::with_capacity(input.grids.len());
    for grid in &input.grids {
        let evaluation = evaluate_overlap_motif_holdout(
            grid.rank,
            grid.shape,
            &grid.features,
            grid.sweep_axis,
            grid.fit_extent,
            grid.motif_count,
        )
        .map_err(|error| format!("{}: {error:?}", grid.group))?;
        rows.push(serde_json::json!({
            "group": grid.group,
            "evaluation": evaluation,
        }));
    }
    let text = serde_json::to_string_pretty(&serde_json::json!({
        "schema": "rheo-overlap-holdout-probe/1",
        "rows": rows,
    }))
    .map_err(|error| format!("overlap probe output: {error}"))?;
    if let Some(path) = args.get(2) {
        std::fs::write(path, format!("{text}\n")).map_err(|error| format!("{path}: {error}"))?;
    } else {
        std::io::stdout()
            .write_all(format!("{text}\n").as_bytes())
            .map_err(|error| format!("stdout: {error}"))?;
    }
    Ok(())
}
