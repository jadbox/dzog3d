//! Context-coupled hierarchical motif continuation (Phase E2c experiment).
//!
//! Coarse modes are continued by the inner-validated overlapping-context
//! model. Fine appearance modes choose, on an inner fit/validation split, among
//! deterministic local contexts (target/left coarse plus left fine history),
//! then continue held-out columns with row-specific priors and left-fine
//! backoff. Controls include persistence, a row-prior-only predictor, reversed
//! fit rows and a deterministic within-row shuffled fine association that
//! preserves row marginals while breaking spatial/coarse coupling.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::closure::ClosureRefusal;
use crate::observe::deterministic_kmeans;
use crate::overlap::{
    OverlapStencil, best_mode, build_maps, feature_error_for_modes, nearest_mode, predict_columns,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FineContext {
    TargetCoarseLeftFine,
    LeftCoarseLeftFine,
    TargetLeftCoarseLeftFine,
    TargetCoarseLeft2Fine,
    FineLeft1,
    FineLeft2,
}

impl FineContext {
    pub fn all() -> &'static [FineContext] {
        &[
            FineContext::TargetCoarseLeftFine,
            FineContext::LeftCoarseLeftFine,
            FineContext::TargetLeftCoarseLeftFine,
            FineContext::TargetCoarseLeft2Fine,
            FineContext::FineLeft1,
            FineContext::FineLeft2,
        ]
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::TargetCoarseLeftFine => "target_coarse_left_fine",
            Self::LeftCoarseLeftFine => "left_coarse_left_fine",
            Self::TargetLeftCoarseLeftFine => "target_left_coarse_left_fine",
            Self::TargetCoarseLeft2Fine => "target_coarse_left2_fine",
            Self::FineLeft1 => "fine_left1",
            Self::FineLeft2 => "fine_left2",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ContextCoupledHoldoutEvaluation {
    pub rank: u8,
    pub shape: [usize; 3],
    pub sweep_axis: u8,
    pub fit_extent: usize,
    pub holdout_extent: usize,
    pub coarse_motif_count: usize,
    pub fine_motif_count: usize,
    pub selected_coarse_stencil: String,
    pub selected_fine_context: String,
    pub coarse_inner_validation_error: f64,
    pub fine_inner_validation_error: f64,
    pub fine_inner_errors: BTreeMap<String, f64>,
    pub coarse_candidate_feature_error: f64,
    pub coarse_persistence_feature_error: f64,
    pub candidate_fine_feature_error: f64,
    pub candidate_fine_mode_error: f64,
    pub persistence_fine_feature_error: f64,
    pub persistence_fine_mode_error: f64,
    pub row_prior_fine_feature_error: f64,
    pub row_prior_fine_mode_error: f64,
    pub shuffled_association_fine_feature_error: f64,
    pub shuffled_association_fine_mode_error: f64,
    pub reversed_row_fine_feature_error: f64,
    pub reversed_row_fine_mode_error: f64,
    pub fallback_fine_cells: usize,
    pub improved_persistence: bool,
    pub improved_row_prior: bool,
    pub improved_shuffled_association: bool,
    pub improved_reversed_row: bool,
}

fn fine_key(
    context: FineContext,
    x: usize,
    y: usize,
    coarse: &[usize],
    fine: &[usize],
    width: usize,
) -> Option<Vec<usize>> {
    let index = |xx: usize| y * width + xx;
    match context {
        FineContext::TargetCoarseLeftFine => {
            (x >= 1).then(|| vec![coarse[index(x)], fine[index(x - 1)]])
        }
        FineContext::LeftCoarseLeftFine => {
            (x >= 1).then(|| vec![coarse[index(x - 1)], fine[index(x - 1)]])
        }
        FineContext::TargetLeftCoarseLeftFine => (x >= 1)
            .then(|| vec![coarse[index(x)], coarse[index(x - 1)], fine[index(x - 1)]]),
        FineContext::TargetCoarseLeft2Fine => (x >= 2)
            .then(|| vec![coarse[index(x)], fine[index(x - 2)], fine[index(x - 1)]]),
        FineContext::FineLeft1 => (x >= 1).then(|| vec![fine[index(x - 1)]]),
        FineContext::FineLeft2 => (x >= 2).then(|| vec![fine[index(x - 2)], fine[index(x - 1)]]),
    }
}

#[derive(Clone, Debug, Default)]
struct FineModel {
    maps: Vec<BTreeMap<Vec<usize>, BTreeMap<usize, usize>>>,
    priors: Vec<BTreeMap<usize, BTreeMap<usize, usize>>>,
}

fn build_fine_model(
    context: FineContext,
    coarse: &[usize],
    fine: &[usize],
    height: usize,
    width: usize,
    train_extent: usize,
) -> FineModel {
    let mut model = FineModel {
        maps: vec![BTreeMap::new(); height],
        priors: vec![BTreeMap::new(); height],
    };
    for y in 0..height {
        for x in 0..train_extent {
            let target_coarse = coarse[y * width + x];
            let target_fine = fine[y * width + x];
            *model.priors[y]
                .entry(target_coarse)
                .or_default()
                .entry(target_fine)
                .or_insert(0) += 1;
            if let Some(key) = fine_key(context, x, y, coarse, fine, width) {
                *model.maps[y]
                    .entry(key)
                    .or_default()
                    .entry(target_fine)
                    .or_insert(0) += 1;
            }
        }
    }
    model
}

fn predict_fine_columns(
    context: FineContext,
    model: &FineModel,
    coarse: &[usize],
    fine: &mut [usize],
    height: usize,
    width: usize,
    from_x: usize,
    to_x: usize,
) -> usize {
    let mut fallback = 0usize;
    for x in from_x..to_x {
        for y in 0..height {
            let prediction = fine_key(context, x, y, coarse, fine, width)
                .and_then(|key| model.maps.get(y).and_then(|row| row.get(&key)))
                .and_then(best_mode)
                .or_else(|| {
                    model
                        .priors
                        .get(y)
                        .and_then(|row| row.get(&coarse[y * width + x]))
                        .and_then(best_mode)
                });
            let mode = prediction.unwrap_or_else(|| {
                fallback += 1;
                if x > 0 { fine[y * width + x - 1] } else { 0 }
            });
            fine[y * width + x] = mode;
        }
    }
    fallback
}

fn shuffle_fit_rows(fine_fit: &[usize], height: usize, fit_extent: usize) -> Vec<usize> {
    let mut shuffled = fine_fit.to_vec();
    for y in 0..height {
        let mut state = (y as u64 + 1)
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .wrapping_add(fit_extent as u64);
        let row = &mut shuffled[y * fit_extent..(y + 1) * fit_extent];
        for i in (1..fit_extent).rev() {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let j = ((state >> 33) as usize) % (i + 1);
            row.swap(i, j);
        }
    }
    shuffled
}

/// Evaluate context-coupled coarse/fine motif continuation on a rank-2 chart
/// with sweep_axis = 0. All fitting and context selection use fit columns only.
pub fn evaluate_context_coupled_holdout(
    rank: u8,
    shape: [usize; 3],
    coarse_features: &[Vec<f64>],
    fine_features: &[Vec<f64>],
    sweep_axis: usize,
    fit_extent: usize,
    coarse_motif_count: usize,
    fine_motif_count: usize,
) -> Result<ContextCoupledHoldoutEvaluation, ClosureRefusal> {
    if rank != 2 || sweep_axis != 0 || shape[2] != 1 {
        return Err(ClosureRefusal::InvalidChart(
            "context-coupled holdout supports rank 2, sweep_axis 0".into(),
        ));
    }
    let width = shape[0];
    let height = shape[1];
    if width == 0 || height == 0 || fit_extent < 2 || fit_extent >= width {
        return Err(ClosureRefusal::InvalidChart(
            "context-coupled holdout extent is invalid".into(),
        ));
    }
    let expected = width * height;
    if coarse_features.len() != expected
        || fine_features.len() != expected
        || coarse_features.iter().any(|row| row.is_empty())
        || fine_features.iter().any(|row| row.is_empty())
    {
        return Err(ClosureRefusal::InvalidChart(
            "context-coupled holdout feature count mismatch".into(),
        ));
    }
    if coarse_motif_count == 0 || fine_motif_count == 0 {
        return Err(ClosureRefusal::InvalidChart(
            "context-coupled holdout needs positive motif counts".into(),
        ));
    }
    let cell = |x: usize, y: usize| -> usize { y * width + x };
    let holdout_extent = width - fit_extent;
    let inner_fit = ((fit_extent * 4) / 5).clamp(1, fit_extent - 1);

    // Coarse inner validation and continuation.
    let inner_coarse_features: Vec<Vec<f64>> = (0..height)
        .flat_map(|y| (0..inner_fit).map(move |x| coarse_features[cell(x, y)].clone()))
        .collect();
    let (inner_coarse_dictionary, inner_coarse_labels) =
        deterministic_kmeans(&inner_coarse_features, coarse_motif_count)
            .map_err(ClosureRefusal::InvalidChart)?;
    let mut inner_coarse_grid = vec![0usize; height * inner_fit];
    for y in 0..height {
        for x in 0..inner_fit {
            inner_coarse_grid[y * inner_fit + x] = inner_coarse_labels[y * inner_fit + x];
        }
    }
    let coarse_validation_truth: Vec<Vec<f64>> = (0..height)
        .flat_map(|y| (inner_fit..fit_extent).map(move |x| coarse_features[cell(x, y)].clone()))
        .collect();
    let mut best_stencil = OverlapStencil::Left1;
    let mut best_coarse_validation = f64::INFINITY;
    for stencil in OverlapStencil::all() {
        let maps = build_maps(&inner_coarse_grid, height, inner_fit, *stencil);
        let mut working = vec![0usize; height * fit_extent];
        for y in 0..height {
            for x in 0..inner_fit {
                working[y * fit_extent + x] = inner_coarse_grid[y * inner_fit + x];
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
        let error =
            feature_error_for_modes(&predicted, &inner_coarse_dictionary, &coarse_validation_truth);
        if error + 1.0e-12 < best_coarse_validation {
            best_coarse_validation = error;
            best_stencil = *stencil;
        }
    }
    let fit_coarse_features: Vec<Vec<f64>> = (0..height)
        .flat_map(|y| (0..fit_extent).map(move |x| coarse_features[cell(x, y)].clone()))
        .collect();
    let (coarse_dictionary, coarse_labels) =
        deterministic_kmeans(&fit_coarse_features, coarse_motif_count)
            .map_err(ClosureRefusal::InvalidChart)?;
    let mut coarse_fit = vec![0usize; height * fit_extent];
    for y in 0..height {
        for x in 0..fit_extent {
            coarse_fit[y * fit_extent + x] = coarse_labels[y * fit_extent + x];
        }
    }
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
    let mut coarse_candidate_modes = Vec::with_capacity(height * holdout_extent);
    for y in 0..height {
        for x in fit_extent..width {
            coarse_candidate_modes.push(coarse_working[cell(x, y)]);
        }
    }
    let coarse_candidate_feature_error = feature_error_for_modes(
        &coarse_candidate_modes,
        &coarse_dictionary,
        &holdout_coarse_truth,
    );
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

    // Fine inner validation: pick the local fine context using fit columns.
    let inner_fine_features: Vec<Vec<f64>> = (0..height)
        .flat_map(|y| (0..inner_fit).map(move |x| fine_features[cell(x, y)].clone()))
        .collect();
    let (inner_fine_dictionary, inner_fine_labels) =
        deterministic_kmeans(&inner_fine_features, fine_motif_count)
            .map_err(ClosureRefusal::InvalidChart)?;
    let mut inner_fine_grid = vec![0usize; height * inner_fit];
    for y in 0..height {
        for x in 0..inner_fit {
            inner_fine_grid[y * inner_fit + x] = inner_fine_labels[y * inner_fit + x];
        }
    }
    let inner_coarse_for_fine = inner_coarse_grid;
    let fine_validation_truth: Vec<Vec<f64>> = (0..height)
        .flat_map(|y| (inner_fit..fit_extent).map(move |x| fine_features[cell(x, y)].clone()))
        .collect();
    let mut inner_coarse_full = vec![0usize; height * fit_extent];
    for y in 0..height {
        for x in 0..inner_fit {
            inner_coarse_full[y * fit_extent + x] = inner_coarse_for_fine[y * inner_fit + x];
        }
        for x in inner_fit..fit_extent {
            inner_coarse_full[y * fit_extent + x] =
                nearest_mode(&inner_coarse_dictionary, &coarse_features[cell(x, y)]);
        }
    }
    let mut fine_inner_errors = BTreeMap::new();
    let mut selected_context = FineContext::TargetCoarseLeftFine;
    let mut best_fine_validation = f64::INFINITY;
    for context in FineContext::all() {
        let model = build_fine_model(
            *context,
            &inner_coarse_for_fine,
            &inner_fine_grid,
            height,
            inner_fit,
            inner_fit,
        );
        let mut working = vec![0usize; height * fit_extent];
        for y in 0..height {
            for x in 0..inner_fit {
                working[y * fit_extent + x] = inner_fine_grid[y * inner_fit + x];
            }
        }
        let _ = predict_fine_columns(
            *context,
            &model,
            &inner_coarse_full,
            &mut working,
            height,
            fit_extent,
            inner_fit,
            fit_extent,
        );
        let mut predicted = Vec::with_capacity(height * (fit_extent - inner_fit));
        for y in 0..height {
            for x in inner_fit..fit_extent {
                predicted.push(working[y * fit_extent + x]);
            }
        }
        let error = feature_error_for_modes(&predicted, &inner_fine_dictionary, &fine_validation_truth);
        fine_inner_errors.insert(context.name().to_string(), error);
        if error + 1.0e-12 < best_fine_validation {
            best_fine_validation = error;
            selected_context = *context;
        }
    }

    // Full fit fine dictionary and holdout continuation.
    let fit_fine_features: Vec<Vec<f64>> = (0..height)
        .flat_map(|y| (0..fit_extent).map(move |x| fine_features[cell(x, y)].clone()))
        .collect();
    let (fine_dictionary, fine_labels) =
        deterministic_kmeans(&fit_fine_features, fine_motif_count)
            .map_err(ClosureRefusal::InvalidChart)?;
    let mut fine_fit = vec![0usize; height * fit_extent];
    for y in 0..height {
        for x in 0..fit_extent {
            fine_fit[y * fit_extent + x] = fine_labels[y * fit_extent + x];
        }
    }
    let holdout_fine_truth: Vec<Vec<f64>> = (0..height)
        .flat_map(|y| (fit_extent..width).map(move |x| fine_features[cell(x, y)].clone()))
        .collect();
    let truth_modes: Vec<usize> = holdout_fine_truth
        .iter()
        .map(|feature| nearest_mode(&fine_dictionary, feature))
        .collect();

    let score = |modes: &[usize]| -> (f64, f64) {
        let feature = feature_error_for_modes(modes, &fine_dictionary, &holdout_fine_truth);
        let mode_error = modes
            .iter()
            .zip(&truth_modes)
            .filter(|(a, b)| a != b)
            .count() as f64
            / modes.len().max(1) as f64;
        (feature, mode_error)
    };
    let collect_holdout = |grid: &[usize], stride: usize, offset: usize| -> Vec<usize> {
        let mut modes = Vec::with_capacity(height * holdout_extent);
        for y in 0..height {
            for x in 0..holdout_extent {
                modes.push(grid[y * stride + offset + x]);
            }
        }
        modes
    };

    let full_model = build_fine_model(
        selected_context,
        &coarse_fit,
        &fine_fit,
        height,
        fit_extent,
        fit_extent,
    );
    let mut candidate_grid = vec![0usize; height * width];
    for y in 0..height {
        for x in 0..fit_extent {
            candidate_grid[y * width + x] = fine_fit[y * fit_extent + x];
        }
    }
    let fallback_fine_cells = predict_fine_columns(
        selected_context,
        &full_model,
        &coarse_working,
        &mut candidate_grid,
        height,
        width,
        fit_extent,
        width,
    );
    let candidate_modes = collect_holdout(&candidate_grid, width, fit_extent);

    // Persistence and row-prior-only controls.
    let mut persistence_modes = Vec::with_capacity(height * holdout_extent);
    for y in 0..height {
        let last = fine_fit[y * fit_extent + fit_extent - 1];
        for _ in fit_extent..width {
            persistence_modes.push(last);
        }
    }
    let mut row_prior_modes = Vec::with_capacity(height * holdout_extent);
    for y in 0..height {
        let last = fine_fit[y * fit_extent + fit_extent - 1];
        for x in fit_extent..width {
            let prior = full_model
                .priors
                .get(y)
                .and_then(|row| row.get(&coarse_working[y * width + x]))
                .and_then(best_mode)
                .unwrap_or(last);
            row_prior_modes.push(prior);
        }
    }

    // Control: deterministic within-row shuffle of fine labels preserves row
    // marginals while destroying spatial and coarse-fine association.
    let shuffled_fit = shuffle_fit_rows(&fine_fit, height, fit_extent);
    let shuffled_model = build_fine_model(
        selected_context,
        &coarse_fit,
        &shuffled_fit,
        height,
        fit_extent,
        fit_extent,
    );
    let mut shuffled_grid = vec![0usize; height * width];
    for y in 0..height {
        for x in 0..fit_extent {
            shuffled_grid[y * width + x] = shuffled_fit[y * fit_extent + x];
        }
    }
    let _ = predict_fine_columns(
        selected_context,
        &shuffled_model,
        &coarse_working,
        &mut shuffled_grid,
        height,
        width,
        fit_extent,
        width,
    );
    let shuffled_modes = collect_holdout(&shuffled_grid, width, fit_extent);

    // Control: reverse fit fine rows while keeping the coarse field fixed.
    let mut reversed_fit = vec![0usize; height * fit_extent];
    for y in 0..height {
        let source_y = height - 1 - y;
        for x in 0..fit_extent {
            reversed_fit[y * fit_extent + x] = fine_fit[source_y * fit_extent + x];
        }
    }
    let reversed_model = build_fine_model(
        selected_context,
        &coarse_fit,
        &reversed_fit,
        height,
        fit_extent,
        fit_extent,
    );
    let mut reversed_grid = vec![0usize; height * width];
    for y in 0..height {
        for x in 0..fit_extent {
            reversed_grid[y * width + x] = reversed_fit[y * fit_extent + x];
        }
    }
    let _ = predict_fine_columns(
        selected_context,
        &reversed_model,
        &coarse_working,
        &mut reversed_grid,
        height,
        width,
        fit_extent,
        width,
    );
    let reversed_modes = collect_holdout(&reversed_grid, width, fit_extent);

    let (candidate_fine_feature_error, candidate_fine_mode_error) = score(&candidate_modes);
    let (persistence_fine_feature_error, persistence_fine_mode_error) = score(&persistence_modes);
    let (row_prior_fine_feature_error, row_prior_fine_mode_error) = score(&row_prior_modes);
    let (shuffled_association_fine_feature_error, shuffled_association_fine_mode_error) =
        score(&shuffled_modes);
    let (reversed_row_fine_feature_error, reversed_row_fine_mode_error) = score(&reversed_modes);

    Ok(ContextCoupledHoldoutEvaluation {
        rank,
        shape,
        sweep_axis: sweep_axis as u8,
        fit_extent,
        holdout_extent,
        coarse_motif_count: coarse_dictionary.len(),
        fine_motif_count: fine_dictionary.len(),
        selected_coarse_stencil: best_stencil.name().to_string(),
        selected_fine_context: selected_context.name().to_string(),
        coarse_inner_validation_error: best_coarse_validation,
        fine_inner_validation_error: best_fine_validation,
        fine_inner_errors,
        coarse_candidate_feature_error,
        coarse_persistence_feature_error,
        candidate_fine_feature_error,
        candidate_fine_mode_error,
        persistence_fine_feature_error,
        persistence_fine_mode_error,
        row_prior_fine_feature_error,
        row_prior_fine_mode_error,
        shuffled_association_fine_feature_error,
        shuffled_association_fine_mode_error,
        reversed_row_fine_feature_error,
        reversed_row_fine_mode_error,
        fallback_fine_cells,
        improved_persistence: candidate_fine_feature_error + 1.0e-12
            < persistence_fine_feature_error,
        improved_row_prior: candidate_fine_feature_error + 1.0e-12
            < row_prior_fine_feature_error,
        improved_shuffled_association: candidate_fine_feature_error + 1.0e-12
            < shuffled_association_fine_feature_error,
        improved_reversed_row: candidate_fine_feature_error + 1.0e-12
            < reversed_row_fine_feature_error,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn class_feature(class: usize) -> Vec<f64> {
        let mut row = vec![0.0; 12];
        row[class % 12] = 10.0;
        row
    }

    #[test]
    fn context_coupled_holdout_recovers_recurrent_fine_structure() {
        let height = 8;
        let width = 32;
        let fit_extent = 28;
        let mut coarse_classes = vec![0usize; width * height];
        let mut fine_classes = vec![0usize; width * height];
        for y in 0..height {
            let mut fine = y % 4;
            for x in 0..width {
                let coarse = (x + y) % 4;
                coarse_classes[y * width + x] = coarse;
                if x > 0 {
                    fine = (coarse + fine + 1) % 4;
                }
                fine_classes[y * width + x] = fine;
            }
        }
        let coarse_features: Vec<Vec<f64>> = coarse_classes
            .iter()
            .map(|class| class_feature(*class))
            .collect();
        let fine_features: Vec<Vec<f64>> = fine_classes
            .iter()
            .map(|class| class_feature(*class))
            .collect();
        let evaluation = evaluate_context_coupled_holdout(
            2,
            [width, height, 1],
            &coarse_features,
            &fine_features,
            0,
            fit_extent,
            4,
            4,
        )
        .unwrap();
        assert!(
            evaluation.candidate_fine_feature_error < 1.0e-9,
            "{evaluation:?}"
        );
        assert!(evaluation.improved_persistence, "{evaluation:?}");
        assert!(evaluation.improved_row_prior, "{evaluation:?}");
        assert!(evaluation.improved_shuffled_association, "{evaluation:?}");
        assert!(evaluation.improved_reversed_row, "{evaluation:?}");
        assert_eq!(evaluation.selected_coarse_stencil, "left1");
        assert!(
            evaluate_context_coupled_holdout(
                1,
                [width, height, 1],
                &coarse_features,
                &fine_features,
                0,
                fit_extent,
                4,
                4,
            )
            .is_err()
        );
    }
}
