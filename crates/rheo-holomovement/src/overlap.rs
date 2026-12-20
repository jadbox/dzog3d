//! Overlapping motif constraint continuation (Phase E2 experiment).
//!
//! Instead of extrapolating one transverse line at a time, a deterministic
//! local context model records observed `context -> next motif mode`
//! transitions on the fit grid, selects a context stencil on an inner
//! fit/validation split, and continues the held-out chart columns with
//! deterministic backoff to persistence. No held-out cell enters fitting or
//! stencil selection.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::closure::ClosureRefusal;
use crate::observe::deterministic_kmeans;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OverlapStencil {
    Left1,
    Left2,
    PrevCol3,
    Left2PrevCol3,
    TwoBy2,
    TwoBy3,
}

impl OverlapStencil {
    pub fn all() -> &'static [OverlapStencil] {
        &[
            OverlapStencil::Left1,
            OverlapStencil::Left2,
            OverlapStencil::PrevCol3,
            OverlapStencil::Left2PrevCol3,
            OverlapStencil::TwoBy2,
            OverlapStencil::TwoBy3,
        ]
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Left1 => "left1",
            Self::Left2 => "left2",
            Self::PrevCol3 => "prevcol3",
            Self::Left2PrevCol3 => "left2_prev3",
            Self::TwoBy2 => "two_by2",
            Self::TwoBy3 => "two_by3",
        }
    }

    /// Offsets relative to the target cell ordered farthest/oldest first so
    /// suffix backoff always keeps the nearest contact.
    pub fn offsets(self) -> &'static [(i32, i32)] {
        match self {
            Self::Left1 => &[(-1, 0)],
            Self::Left2 => &[(-2, 0), (-1, 0)],
            Self::PrevCol3 => &[(-1, -1), (-1, 1), (-1, 0)],
            Self::Left2PrevCol3 => &[(-2, 0), (-1, -1), (-1, 1), (-1, 0)],
            Self::TwoBy2 => &[(-2, -1), (-2, 0), (-1, -1), (-1, 0)],
            Self::TwoBy3 => &[
                (-2, -1),
                (-2, 1),
                (-2, 0),
                (-1, -1),
                (-1, 1),
                (-1, 0),
            ],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OverlapMotifHoldoutEvaluation {
    pub rank: u8,
    pub shape: [usize; 3],
    pub sweep_axis: u8,
    pub fit_extent: usize,
    pub holdout_extent: usize,
    pub motif_count: usize,
    pub selected_stencil: String,
    pub inner_validation_error: f64,
    pub candidate_feature_error: f64,
    pub candidate_mode_error: f64,
    pub persistence_feature_error: f64,
    pub persistence_mode_error: f64,
    pub control_feature_error: f64,
    pub control_mode_error: f64,
    pub fallback_cells: usize,
    pub improved_persistence: bool,
    pub improved_control: bool,
}

type RowContextMap = BTreeMap<Vec<usize>, BTreeMap<usize, usize>>;
type ContextMap = Vec<RowContextMap>;

fn feature_l1(a: &[f64], b: &[f64]) -> f64 {
    if a.len() != b.len() || a.is_empty() {
        return f64::INFINITY;
    }
    a.iter()
        .zip(b)
        .map(|(x, y)| (x - y).abs())
        .sum::<f64>()
        / a.len() as f64
}

fn nearest_mode(dictionary: &[Vec<f64>], feature: &[f64]) -> usize {
    dictionary
        .iter()
        .enumerate()
        .min_by(|(ia, a), (ib, b)| {
            let da: f64 = a
                .iter()
                .zip(feature)
                .map(|(x, y)| (x - y) * (x - y))
                .sum();
            let db: f64 = b
                .iter()
                .zip(feature)
                .map(|(x, y)| (x - y) * (x - y))
                .sum();
            da.total_cmp(&db).then(ia.cmp(ib))
        })
        .map(|(index, _)| index)
        .unwrap_or(0)
}

fn context_variants(stencil: OverlapStencil) -> Vec<&'static [(i32, i32)]> {
    let offsets = stencil.offsets();
    (0..offsets.len())
        .map(|start| &offsets[start..])
        .collect()
}

fn build_context_map(
    grid: &[usize],
    height: usize,
    width: usize,
    offsets: &[(i32, i32)],
) -> ContextMap {
    let mut map: ContextMap = vec![BTreeMap::new(); height];
    if offsets.is_empty() {
        return map;
    }
    for y in 0..height {
        for x in 0..width {
            let mut key = Vec::with_capacity(offsets.len());
            let mut valid = true;
            for &(dx, dy) in offsets {
                let xx = x as i32 + dx;
                let yy = y as i32 + dy;
                if xx < 0 || yy < 0 || xx >= width as i32 || yy >= height as i32 {
                    valid = false;
                    break;
                }
                key.push(grid[yy as usize * width + xx as usize]);
            }
            if valid {
                let next = grid[y * width + x];
                *map[y].entry(key).or_default().entry(next).or_insert(0) += 1;
            }
        }
    }
    map
}

fn best_mode(counts: &BTreeMap<usize, usize>) -> Option<usize> {
    counts
        .iter()
        .max_by(|(ma, ca), (mb, cb)| ca.cmp(cb).then(mb.cmp(ma)))
        .map(|(mode, _)| *mode)
}

fn predict_columns(
    grid: &mut [usize],
    height: usize,
    width: usize,
    from_x: usize,
    to_x: usize,
    stencil: OverlapStencil,
    maps: &[(Vec<(i32, i32)>, ContextMap)],
) -> usize {
    let mut fallback = 0usize;
    for x in from_x..to_x {
        for y in 0..height {
            let mut prediction = None;
            for (offsets, map) in maps {
                let mut key = Vec::with_capacity(offsets.len());
                let mut valid = true;
                for &(dx, dy) in offsets {
                    let xx = x as i32 + dx;
                    let yy = y as i32 + dy;
                    if xx < 0 || yy < 0 || xx >= width as i32 || yy >= height as i32 {
                        valid = false;
                        break;
                    }
                    key.push(grid[yy as usize * width + xx as usize]);
                }
                if valid
                    && let Some(counts) = map.get(y).and_then(|row| row.get(&key))
                    && let Some(mode) = best_mode(counts)
                {
                    prediction = Some(mode);
                    break;
                }
            }
            let mode = prediction.unwrap_or_else(|| {
                fallback += 1;
                grid[y * width + x - 1]
            });
            grid[y * width + x] = mode;
        }
    }
    let _ = stencil;
    fallback
}

fn build_maps(
    grid: &[usize],
    height: usize,
    width: usize,
    stencil: OverlapStencil,
) -> Vec<(Vec<(i32, i32)>, ContextMap)> {
    context_variants(stencil)
        .into_iter()
        .map(|offsets| {
            (
                offsets.to_vec(),
                build_context_map(grid, height, width, offsets),
            )
        })
        .collect()
}

fn feature_error_for_modes(
    modes: &[usize],
    dictionary: &[Vec<f64>],
    truth_features: &[Vec<f64>],
) -> f64 {
    modes
        .iter()
        .zip(truth_features)
        .map(|(mode, truth)| {
            dictionary
                .get(*mode)
                .map_or(1.0, |row| feature_l1(row, truth))
        })
        .sum::<f64>()
        / modes.len().max(1) as f64
}

/// Evaluate deterministic overlapping-motif continuation on a rank-2 chart
/// with sweep_axis = 0. Motif dictionary, inner stencil selection and context
/// model use fit columns only; holdout columns are scored only after
/// prediction.
pub fn evaluate_overlap_motif_holdout(
    rank: u8,
    shape: [usize; 3],
    features: &[Vec<f64>],
    sweep_axis: usize,
    fit_extent: usize,
    motif_count: usize,
) -> Result<OverlapMotifHoldoutEvaluation, ClosureRefusal> {
    if rank != 2 || sweep_axis != 0 || shape[2] != 1 {
        return Err(ClosureRefusal::InvalidChart(
            "overlap motif holdout supports rank 2, sweep_axis 0".into(),
        ));
    }
    let width = shape[0];
    let height = shape[1];
    if width == 0 || height == 0 || fit_extent == 0 || fit_extent >= width {
        return Err(ClosureRefusal::InvalidChart(
            "overlap motif holdout extent is invalid".into(),
        ));
    }
    if features.len() != width * height || features.iter().any(|row| row.is_empty()) {
        return Err(ClosureRefusal::InvalidChart(
            "overlap motif holdout feature count mismatch".into(),
        ));
    }
    if motif_count == 0 {
        return Err(ClosureRefusal::InvalidChart(
            "overlap motif holdout needs positive motif count".into(),
        ));
    }
    let holdout_extent = width - fit_extent;
    let cell = |x: usize, y: usize| -> usize { y * width + x };

    // Inner fit/validation split inside the fit columns.
    let inner_fit = ((fit_extent * 4) / 5).clamp(1, fit_extent - 1);
    let inner_features: Vec<Vec<f64>> = (0..height)
        .flat_map(|y| (0..inner_fit).map(move |x| features[cell(x, y)].clone()))
        .collect();
    let (inner_dictionary, inner_labels) = deterministic_kmeans(&inner_features, motif_count)
        .map_err(ClosureRefusal::InvalidChart)?;
    let mut inner_grid = vec![0usize; height * inner_fit];
    for y in 0..height {
        for x in 0..inner_fit {
            inner_grid[y * inner_fit + x] = inner_labels[y * inner_fit + x];
        }
    }
    let validation_modes_count = height * (fit_extent - inner_fit);
    let validation_truth: Vec<Vec<f64>> = (0..height)
        .flat_map(|y| (inner_fit..fit_extent).map(move |x| features[cell(x, y)].clone()))
        .collect();
    let mut best_stencil = OverlapStencil::Left1;
    let mut best_validation = f64::INFINITY;
    for stencil in OverlapStencil::all() {
        let maps = build_maps(&inner_grid, height, inner_fit, *stencil);
        let mut working = vec![0usize; height * fit_extent];
        for y in 0..height {
            for x in 0..inner_fit {
                working[y * fit_extent + x] = inner_grid[y * inner_fit + x];
            }
        }
        let _ = predict_columns(
            &mut working,
            height,
            fit_extent,
            inner_fit,
            fit_extent,
            *stencil,
            &maps,
        );
        let mut predicted = Vec::with_capacity(validation_modes_count);
        for y in 0..height {
            for x in inner_fit..fit_extent {
                predicted.push(working[y * fit_extent + x]);
            }
        }
        let error = feature_error_for_modes(&predicted, &inner_dictionary, &validation_truth);
        if error + 1.0e-12 < best_validation {
            best_validation = error;
            best_stencil = *stencil;
        }
    }
    let _ = validation_modes_count;

    // Full fit-only motif dictionary and modes.
    let fit_features: Vec<Vec<f64>> = (0..height)
        .flat_map(|y| (0..fit_extent).map(move |x| features[cell(x, y)].clone()))
        .collect();
    let (dictionary, fit_labels) =
        deterministic_kmeans(&fit_features, motif_count).map_err(ClosureRefusal::InvalidChart)?;
    let mut fit_grid = vec![0usize; height * fit_extent];
    for y in 0..height {
        for x in 0..fit_extent {
            fit_grid[y * fit_extent + x] = fit_labels[y * fit_extent + x];
        }
    }
    let maps = build_maps(&fit_grid, height, fit_extent, best_stencil);
    let mut working = vec![0usize; height * width];
    for y in 0..height {
        for x in 0..fit_extent {
            working[cell(x, y)] = fit_labels[y * fit_extent + x];
        }
    }
    let fallback_cells = predict_columns(
        &mut working,
        height,
        width,
        fit_extent,
        width,
        best_stencil,
        &maps,
    );
    let holdout_truth: Vec<Vec<f64>> = (0..height)
        .flat_map(|y| (fit_extent..width).map(move |x| features[cell(x, y)].clone()))
        .collect();
    let mut candidate_modes = Vec::with_capacity(height * holdout_extent);
    for y in 0..height {
        for x in fit_extent..width {
            candidate_modes.push(working[cell(x, y)]);
        }
    }
    let truth_modes: Vec<usize> = holdout_truth
        .iter()
        .map(|feature| nearest_mode(&dictionary, feature))
        .collect();
    let candidate_mode_error = candidate_modes
        .iter()
        .zip(&truth_modes)
        .filter(|(a, b)| a != b)
        .count() as f64
        / candidate_modes.len().max(1) as f64;
    let candidate_feature_error =
        feature_error_for_modes(&candidate_modes, &dictionary, &holdout_truth);

    // Persistence control: repeat the last fit column.
    let mut persistence_modes = Vec::with_capacity(height * holdout_extent);
    for y in 0..height {
        let last = fit_labels[y * fit_extent + fit_extent - 1];
        for _ in fit_extent..width {
            persistence_modes.push(last);
        }
    }
    let persistence_feature_error =
        feature_error_for_modes(&persistence_modes, &dictionary, &holdout_truth);
    let persistence_mode_error = persistence_modes
        .iter()
        .zip(&truth_modes)
        .filter(|(a, b)| a != b)
        .count() as f64
        / persistence_modes.len().max(1) as f64;

    // Shuffled-transverse control: reverse fit rows before building contexts.
    let mut control_fit = vec![0usize; height * fit_extent];
    for y in 0..height {
        let source_y = height - 1 - y;
        for x in 0..fit_extent {
            control_fit[y * fit_extent + x] = fit_labels[source_y * fit_extent + x];
        }
    }
    let control_maps = build_maps(&control_fit, height, fit_extent, best_stencil);
    let mut control_working = vec![0usize; height * width];
    for y in 0..height {
        for x in 0..fit_extent {
            control_working[cell(x, y)] = control_fit[y * fit_extent + x];
        }
    }
    let _ = predict_columns(
        &mut control_working,
        height,
        width,
        fit_extent,
        width,
        best_stencil,
        &control_maps,
    );
    let mut control_modes = Vec::with_capacity(height * holdout_extent);
    for y in 0..height {
        for x in fit_extent..width {
            control_modes.push(control_working[cell(x, y)]);
        }
    }
    let control_feature_error =
        feature_error_for_modes(&control_modes, &dictionary, &holdout_truth);
    let control_mode_error = control_modes
        .iter()
        .zip(&truth_modes)
        .filter(|(a, b)| a != b)
        .count() as f64
        / control_modes.len().max(1) as f64;

    Ok(OverlapMotifHoldoutEvaluation {
        rank,
        shape,
        sweep_axis: sweep_axis as u8,
        fit_extent,
        holdout_extent,
        motif_count: dictionary.len(),
        selected_stencil: best_stencil.name().to_string(),
        inner_validation_error: best_validation,
        candidate_feature_error,
        candidate_mode_error,
        persistence_feature_error,
        persistence_mode_error,
        control_feature_error,
        control_mode_error,
        fallback_cells,
        improved_persistence: candidate_feature_error + 1.0e-12 < persistence_feature_error,
        improved_control: candidate_feature_error + 1.0e-12 < control_feature_error,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn features_for(class: usize) -> Vec<f64> {
        let base = match class {
            0 => [0.0, 0.0, 0.0],
            1 => [10.0, 0.0, 0.0],
            _ => [0.0, 10.0, 0.0],
        };
        let mut row = base.to_vec();
        row.extend(std::iter::repeat_n(0.0, 9));
        row
    }

    #[test]
    fn overlap_motif_continuation_beats_persistence_on_periodic_holdout() {
        let shape = [12, 3, 1];
        let mut classes = vec![0usize; 12 * 3];
        for x in 0..12 {
            classes[x] = x % 3;
            classes[12 + x] = 0;
            classes[24 + x] = x % 2;
        }
        let features: Vec<Vec<f64>> = classes.iter().map(|c| features_for(*c)).collect();
        let evaluation =
            evaluate_overlap_motif_holdout(2, shape, &features, 0, 8, 4).unwrap();
        assert!(
            evaluation.candidate_feature_error < 1.0e-9,
            "{evaluation:?}"
        );
        assert!(evaluation.candidate_mode_error < 1.0e-9, "{evaluation:?}");
        assert!(evaluation.persistence_feature_error > 0.1, "{evaluation:?}");
        assert!(evaluation.improved_persistence);
        assert!(evaluation.improved_control);
        assert!(!OverlapStencil::all().is_empty());
        assert!(evaluate_overlap_motif_holdout(1, shape, &features, 0, 8, 4).is_err());
    }
}
