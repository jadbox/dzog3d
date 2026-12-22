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

pub(crate) fn nearest_mode(dictionary: &[Vec<f64>], feature: &[f64]) -> usize {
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

pub(crate) fn build_context_map(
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

pub(crate) fn best_mode(counts: &BTreeMap<usize, usize>) -> Option<usize> {
    counts
        .iter()
        .max_by(|(ma, ca), (mb, cb)| ca.cmp(cb).then(mb.cmp(ma)))
        .map(|(mode, _)| *mode)
}

pub(crate) fn predict_columns(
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

pub(crate) fn build_maps(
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

pub(crate) fn feature_error_for_modes(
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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HierarchicalOverlapHoldoutEvaluation {
    pub rank: u8,
    pub shape: [usize; 3],
    pub sweep_axis: u8,
    pub fit_extent: usize,
    pub holdout_extent: usize,
    pub coarse_motif_count: usize,
    pub fine_motif_count: usize,
    pub selected_stencil: String,
    pub inner_validation_error: f64,
    pub coarse_candidate_feature_error: f64,
    pub coarse_persistence_feature_error: f64,
    pub candidate_fine_feature_error: f64,
    pub candidate_fine_mode_error: f64,
    pub persistence_fine_feature_error: f64,
    pub persistence_fine_mode_error: f64,
    pub control_fine_feature_error: f64,
    pub control_fine_mode_error: f64,
    pub fallback_fine_cells: usize,
    pub improved_persistence: bool,
    pub improved_control: bool,
}

fn hierarchical_fine_predict(
    width: usize,
    height: usize,
    fit_extent: usize,
    coarse_fit: &[usize],
    coarse_working: &[usize],
    fine_fit: &[usize],
    fine_dictionary: &[Vec<f64>],
) -> (Vec<usize>, usize) {
    let mut maps: BTreeMap<(usize, usize, usize), BTreeMap<usize, usize>> = BTreeMap::new();
    let mut priors: BTreeMap<(usize, usize), BTreeMap<usize, usize>> = BTreeMap::new();
    for y in 0..height {
        for x in 0..fit_extent {
            let coarse = coarse_fit[y * fit_extent + x];
            let fine = fine_fit[y * fit_extent + x];
            *priors
                .entry((y, coarse))
                .or_default()
                .entry(fine)
                .or_insert(0) += 1;
            if x > 0 {
                let target_coarse = coarse_fit[y * fit_extent + x];
                let left_fine = fine_fit[y * fit_extent + x - 1];
                *maps
                    .entry((y, target_coarse, left_fine))
                    .or_default()
                    .entry(fine)
                    .or_insert(0) += 1;
            }
        }
    }
    let mut fine = vec![0usize; height * width];
    for y in 0..height {
        for x in 0..fit_extent {
            fine[y * width + x] = fine_fit[y * fit_extent + x];
        }
    }
    let mut fallback = 0usize;
    for x in fit_extent..width {
        for y in 0..height {
            let target_coarse = coarse_working[y * width + x];
            let left_fine = fine[y * width + x - 1];
            let prediction = maps
                .get(&(y, target_coarse, left_fine))
                .and_then(best_mode)
                .or_else(|| {
                    priors
                        .get(&(y, target_coarse))
                        .and_then(best_mode)
                });
            let mode = prediction.unwrap_or_else(|| {
                fallback += 1;
                left_fine
            });
            fine[y * width + x] = mode;
        }
    }
    let _ = fine_dictionary;
    (fine, fallback)
}

/// Evaluate hierarchy-coupled overlapping motif continuation: coarse modes
/// are continued by the inner-validated overlap model and fine appearance
/// modes are predicted from observed `(left coarse, left fine) -> fine`
/// transitions with coarse-target row prior backoff. Controls reverse the
/// fit fine rows while keeping the coarse field fixed.
pub fn evaluate_hierarchical_overlap_holdout(
    rank: u8,
    shape: [usize; 3],
    coarse_features: &[Vec<f64>],
    fine_features: &[Vec<f64>],
    sweep_axis: usize,
    fit_extent: usize,
    coarse_motif_count: usize,
    fine_motif_count: usize,
) -> Result<HierarchicalOverlapHoldoutEvaluation, ClosureRefusal> {
    if rank != 2 || sweep_axis != 0 || shape[2] != 1 {
        return Err(ClosureRefusal::InvalidChart(
            "hierarchical overlap holdout supports rank 2, sweep_axis 0".into(),
        ));
    }
    let width = shape[0];
    let height = shape[1];
    if width == 0 || height == 0 || fit_extent == 0 || fit_extent >= width {
        return Err(ClosureRefusal::InvalidChart(
            "hierarchical holdout extent is invalid".into(),
        ));
    }
    let expected = width * height;
    if coarse_features.len() != expected
        || fine_features.len() != expected
        || coarse_features.iter().any(|row| row.is_empty())
        || fine_features.iter().any(|row| row.is_empty())
    {
        return Err(ClosureRefusal::InvalidChart(
            "hierarchical holdout feature count mismatch".into(),
        ));
    }
    if coarse_motif_count == 0 || fine_motif_count == 0 {
        return Err(ClosureRefusal::InvalidChart(
            "hierarchical holdout needs positive motif counts".into(),
        ));
    }
    let cell = |x: usize, y: usize| -> usize { y * width + x };
    let holdout_extent = width - fit_extent;
    let fit_coarse: Vec<Vec<f64>> = (0..height)
        .flat_map(|y| (0..fit_extent).map(move |x| coarse_features[cell(x, y)].clone()))
        .collect();
    let fit_fine: Vec<Vec<f64>> = (0..height)
        .flat_map(|y| (0..fit_extent).map(move |x| fine_features[cell(x, y)].clone()))
        .collect();
    let (coarse_dictionary, coarse_labels) =
        deterministic_kmeans(&fit_coarse, coarse_motif_count).map_err(ClosureRefusal::InvalidChart)?;
    let (fine_dictionary, fine_labels) =
        deterministic_kmeans(&fit_fine, fine_motif_count).map_err(ClosureRefusal::InvalidChart)?;
    let mut coarse_fit = vec![0usize; height * fit_extent];
    let mut fine_fit = vec![0usize; height * fit_extent];
    for y in 0..height {
        for x in 0..fit_extent {
            coarse_fit[y * fit_extent + x] = coarse_labels[y * fit_extent + x];
            fine_fit[y * fit_extent + x] = fine_labels[y * fit_extent + x];
        }
    }

    // Inner validation selects the coarse context stencil using fit columns.
    let inner_fit = ((fit_extent * 4) / 5).clamp(1, fit_extent - 1);
    let inner_coarse_features: Vec<Vec<f64>> = (0..height)
        .flat_map(|y| (0..inner_fit).map(move |x| coarse_features[cell(x, y)].clone()))
        .collect();
    let (inner_dictionary, inner_labels) =
        deterministic_kmeans(&inner_coarse_features, coarse_motif_count)
            .map_err(ClosureRefusal::InvalidChart)?;
    let mut inner_fit_grid = vec![0usize; height * inner_fit];
    for y in 0..height {
        for x in 0..inner_fit {
            inner_fit_grid[y * inner_fit + x] = inner_labels[y * inner_fit + x];
        }
    }
    let validation_truth: Vec<Vec<f64>> = (0..height)
        .flat_map(|y| (inner_fit..fit_extent).map(move |x| coarse_features[cell(x, y)].clone()))
        .collect();
    let mut best_stencil = OverlapStencil::Left1;
    let mut best_validation = f64::INFINITY;
    for stencil in OverlapStencil::all() {
        let maps = build_maps(&inner_fit_grid, height, inner_fit, *stencil);
        let mut working = vec![0usize; height * fit_extent];
        for y in 0..height {
            for x in 0..inner_fit {
                working[y * fit_extent + x] = inner_fit_grid[y * inner_fit + x];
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
        let mut predicted = Vec::with_capacity(height * (fit_extent - inner_fit));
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

    // Coarse continuation over the full fit columns.
    let coarse_maps = build_maps(&coarse_fit, height, fit_extent, best_stencil);
    let mut coarse_working = vec![0usize; height * width];
    for y in 0..height {
        for x in 0..fit_extent {
            coarse_working[cell(x, y)] = coarse_fit[y * fit_extent + x];
        }
    }
    let _ = predict_columns(
        &mut coarse_working,
        height,
        width,
        fit_extent,
        width,
        best_stencil,
        &coarse_maps,
    );

    let holdout_coarse_truth: Vec<Vec<f64>> = (0..height)
        .flat_map(|y| (fit_extent..width).map(move |x| coarse_features[cell(x, y)].clone()))
        .collect();
    let holdout_fine_truth: Vec<Vec<f64>> = (0..height)
        .flat_map(|y| (fit_extent..width).map(move |x| fine_features[cell(x, y)].clone()))
        .collect();
    let mut coarse_candidate_modes = Vec::with_capacity(height * holdout_extent);
    for y in 0..height {
        for x in fit_extent..width {
            coarse_candidate_modes.push(coarse_working[cell(x, y)]);
        }
    }
    let coarse_candidate_feature_error =
        feature_error_for_modes(&coarse_candidate_modes, &coarse_dictionary, &holdout_coarse_truth);
    let mut coarse_persistence_modes = Vec::with_capacity(height * holdout_extent);
    for y in 0..height {
        let last = coarse_fit[y * fit_extent + fit_extent - 1];
        for _ in fit_extent..width {
            coarse_persistence_modes.push(last);
        }
    }
    let coarse_persistence_feature_error = feature_error_for_modes(
        &coarse_persistence_modes,
        &coarse_dictionary,
        &holdout_coarse_truth,
    );

    let (fine_working, fallback_fine_cells) = hierarchical_fine_predict(
        width,
        height,
        fit_extent,
        &coarse_fit,
        &coarse_working,
        &fine_fit,
        &fine_dictionary,
    );
    let mut fine_candidate_modes = Vec::with_capacity(height * holdout_extent);
    for y in 0..height {
        for x in fit_extent..width {
            fine_candidate_modes.push(fine_working[cell(x, y)]);
        }
    }
    let fine_truth_modes: Vec<usize> = holdout_fine_truth
        .iter()
        .map(|feature| nearest_mode(&fine_dictionary, feature))
        .collect();
    let candidate_fine_feature_error =
        feature_error_for_modes(&fine_candidate_modes, &fine_dictionary, &holdout_fine_truth);
    let candidate_fine_mode_error = fine_candidate_modes
        .iter()
        .zip(&fine_truth_modes)
        .filter(|(a, b)| a != b)
        .count() as f64
        / fine_candidate_modes.len().max(1) as f64;

    let mut fine_persistence_modes = Vec::with_capacity(height * holdout_extent);
    for y in 0..height {
        let last = fine_fit[y * fit_extent + fit_extent - 1];
        for _ in fit_extent..width {
            fine_persistence_modes.push(last);
        }
    }
    let persistence_fine_feature_error =
        feature_error_for_modes(&fine_persistence_modes, &fine_dictionary, &holdout_fine_truth);
    let persistence_fine_mode_error = fine_persistence_modes
        .iter()
        .zip(&fine_truth_modes)
        .filter(|(a, b)| a != b)
        .count() as f64
        / fine_persistence_modes.len().max(1) as f64;

    // Control: reverse fit fine rows while keeping the coarse field fixed.
    let mut reversed_fine_fit = vec![0usize; height * fit_extent];
    for y in 0..height {
        let source_y = height - 1 - y;
        for x in 0..fit_extent {
            reversed_fine_fit[y * fit_extent + x] = fine_fit[source_y * fit_extent + x];
        }
    }
    let (reversed_working, _) = hierarchical_fine_predict(
        width,
        height,
        fit_extent,
        &coarse_fit,
        &coarse_working,
        &reversed_fine_fit,
        &fine_dictionary,
    );
    let mut control_fine_modes = Vec::with_capacity(height * holdout_extent);
    for y in 0..height {
        for x in fit_extent..width {
            control_fine_modes.push(reversed_working[cell(x, y)]);
        }
    }
    let control_fine_feature_error =
        feature_error_for_modes(&control_fine_modes, &fine_dictionary, &holdout_fine_truth);
    let control_fine_mode_error = control_fine_modes
        .iter()
        .zip(&fine_truth_modes)
        .filter(|(a, b)| a != b)
        .count() as f64
        / control_fine_modes.len().max(1) as f64;

    Ok(HierarchicalOverlapHoldoutEvaluation {
        rank,
        shape,
        sweep_axis: sweep_axis as u8,
        fit_extent,
        holdout_extent,
        coarse_motif_count: coarse_dictionary.len(),
        fine_motif_count: fine_dictionary.len(),
        selected_stencil: best_stencil.name().to_string(),
        inner_validation_error: best_validation,
        coarse_candidate_feature_error,
        coarse_persistence_feature_error,
        candidate_fine_feature_error,
        candidate_fine_mode_error,
        persistence_fine_feature_error,
        persistence_fine_mode_error,
        control_fine_feature_error,
        control_fine_mode_error,
        fallback_fine_cells,
        improved_persistence: candidate_fine_feature_error + 1.0e-12
            < persistence_fine_feature_error,
        improved_control: candidate_fine_feature_error + 1.0e-12
            < control_fine_feature_error,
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

        let mut fine_classes = vec![0usize; 12 * 3];
        for y in 0..3 {
            for x in 0..12 {
                fine_classes[y * 12 + x] = (classes[y * 12 + x] + y) % 3;
            }
        }
        let fine_features: Vec<Vec<f64>> = fine_classes
            .iter()
            .map(|class| features_for(*class))
            .collect();
        let hierarchical = evaluate_hierarchical_overlap_holdout(
            2,
            shape,
            &features,
            &fine_features,
            0,
            8,
            4,
            4,
        )
        .unwrap();
        assert!(
            hierarchical.candidate_fine_feature_error < 1.0e-9,
            "{hierarchical:?}"
        );
        assert!(hierarchical.improved_persistence, "{hierarchical:?}");
        assert!(hierarchical.improved_control, "{hierarchical:?}");
    }
}
