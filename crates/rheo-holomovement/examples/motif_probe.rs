//! Measure motif-mode chart extraction over observed local cell feature grids.
//! Input JSON supplies feature grids; the core `extract_motif_charts` law does
//! the quantization, contact chart construction and closure extension.

use std::io::{Read, Write};

use rheo_holomovement::{
    ClosureConfig, attach_motif_appearance_order, extract_motif_charts,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize)]
struct ConfigOverrides {
    max_order: Option<usize>,
    min_similarity: Option<f64>,
    max_uncertainty: Option<f64>,
    period_tolerance: Option<f64>,
    persistence_margin: Option<f64>,
}

impl ConfigOverrides {
    fn resolve(&self) -> ClosureConfig {
        let defaults = ClosureConfig::default();
        ClosureConfig {
            max_order: self.max_order.unwrap_or(defaults.max_order),
            min_similarity: self.min_similarity.unwrap_or(defaults.min_similarity),
            max_uncertainty: self.max_uncertainty.unwrap_or(defaults.max_uncertainty),
            period_tolerance: self.period_tolerance.unwrap_or(defaults.period_tolerance),
            persistence_margin: self.persistence_margin.unwrap_or(defaults.persistence_margin),
            max_neighbors: defaults.max_neighbors,
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
struct GridInput {
    group: String,
    rank: u8,
    shape: [usize; 3],
    sweep_axis: usize,
    steps: usize,
    motif_count: usize,
    features: Vec<Vec<f64>>,
    #[serde(default)]
    appearance_features: Option<Vec<Vec<f64>>>,
    #[serde(default)]
    appearance_motif_count: Option<usize>,
}

#[derive(Clone, Debug, Deserialize)]
struct MotifProbeInput {
    #[serde(default)]
    config: Option<ConfigOverrides>,
    grids: Vec<GridInput>,
}

#[derive(Clone, Debug, Serialize)]
struct BandRow {
    transverse_start: usize,
    transverse_len: usize,
    generated_regions: usize,
}

#[derive(Clone, Debug, Serialize)]
struct GridReport {
    group: String,
    rank: u8,
    shape: [usize; 3],
    sweep_axis: usize,
    steps: usize,
    requested_motifs: usize,
    dictionary_size: usize,
    swept_lines: usize,
    closed_lines: usize,
    bands: usize,
    generated_regions: usize,
    band_rows: Vec<BandRow>,
    refused: bool,
    refusal: Option<String>,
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
    let input: MotifProbeInput =
        serde_json::from_str(&input_text).map_err(|error| format!("motif probe input: {error}"))?;
    let config = input
        .config
        .as_ref()
        .map(ConfigOverrides::resolve)
        .unwrap_or_default();
    config.validate().map_err(|error| error.to_string())?;
    let mut reports = Vec::with_capacity(input.grids.len());
    let mut full_extractions: Vec<(String, serde_json::Value)> =
        Vec::with_capacity(input.grids.len());
    for grid in &input.grids {
        // The motif path builds its own one-hot contact grid with rank bound 2.
        let rank_config = if grid.rank == 2 {
            ClosureConfig {
                max_neighbors: 4,
                ..config
            }
        } else {
            config
        };
        match extract_motif_charts(
            grid.rank,
            grid.shape,
            &grid.features,
            grid.sweep_axis,
            grid.steps,
            grid.motif_count,
            &rank_config,
        ) {
            Ok(mut extraction) => {
                if let (Some(appearance), Some(count)) = (
                    grid.appearance_features.as_ref(),
                    grid.appearance_motif_count,
                ) {
                    attach_motif_appearance_order(&mut extraction, appearance, count)
                        .map_err(|error| format!("motif appearance order: {error}"))?;
                }
                let band_rows: Vec<BandRow> = extraction
                    .bands
                    .iter()
                    .map(|band| BandRow {
                        transverse_start: band.transverse_start,
                        transverse_len: band.transverse_len,
                        generated_regions: band.extension.generated.len(),
                    })
                    .collect();
                full_extractions.push((
                    grid.group.clone(),
                    serde_json::to_value(&extraction)
                        .map_err(|error| format!("motif extraction encode: {error}"))?,
                ));
                reports.push(GridReport {
                    group: grid.group.clone(),
                    rank: grid.rank,
                    shape: grid.shape,
                    sweep_axis: grid.sweep_axis,
                    steps: grid.steps,
                    requested_motifs: grid.motif_count,
                    dictionary_size: extraction.motif_count,
                    swept_lines: extraction.swept_lines,
                    closed_lines: extraction.closed_lines,
                    bands: band_rows.len(),
                    generated_regions: band_rows.iter().map(|row| row.generated_regions).sum(),
                    band_rows,
                    refused: false,
                    refusal: None,
                });
            }
            Err(refusal) => reports.push(GridReport {
                group: grid.group.clone(),
                rank: grid.rank,
                shape: grid.shape,
                sweep_axis: grid.sweep_axis,
                steps: grid.steps,
                requested_motifs: grid.motif_count,
                dictionary_size: 0,
                swept_lines: 0,
                closed_lines: 0,
                bands: 0,
                generated_regions: 0,
                band_rows: Vec::new(),
                refused: true,
                refusal: Some(format!("{refusal:?}")),
            }),
        }
    }
    if let Some(path) = args.get(3) {
        let full = serde_json::json!({
            "extractions": full_extractions
                .into_iter()
                .map(|(group, extraction)| serde_json::json!({
                    "group": group,
                    "extraction": extraction,
                }))
                .collect::<Vec<_>>(),
        });
        std::fs::write(
            path,
            serde_json::to_string(&full).map_err(|error| format!("full extractions: {error}"))?,
        )
        .map_err(|error| format!("{path}: {error}"))?;
    }
    let output = serde_json::json!({
        "schema": "rheo-motif-probe/1",
        "grids": reports,
        "config": config,
    });
    let text = serde_json::to_string_pretty(&output)
        .map_err(|error| format!("motif probe output: {error}"))?;
    if let Some(path) = args.get(2) {
        std::fs::write(path, format!("{text}\n")).map_err(|error| format!("{path}: {error}"))?;
    } else {
        std::io::stdout()
            .write_all(format!("{text}\n").as_bytes())
            .map_err(|error| format!("stdout: {error}"))?;
    }
    Ok(())
}
