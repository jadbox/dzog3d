//! Local-context pattern synthesis in continuous feature space (Phase E2d).
//!
//! Unlike motif-mode quantization, the carrier is the continuous order-aware
//! feature vector of each cell (e.g. 4x4 RGB tile appearance). For every row a
//! deterministic k-nearest-overlap predictor maps the causal previous-context
//! window to the next feature vector and continues held-out columns. The
//! context length and neighbor count are selected on an inner fit/validation
//! split; controls are persistence, row mean, linear extrapolation, reversed
//! fit rows and a deterministic within-row shuffled association preserving
//! row marginals.

use serde::{Deserialize, Serialize};

use crate::closure::ClosureRefusal;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LocalPatternHoldoutEvaluation {
    pub rank: u8,
    pub shape: [usize; 3],
    pub sweep_axis: u8,
    pub fit_extent: usize,
    pub holdout_extent: usize,
    pub feature_dim: usize,
    pub selected_context_length: usize,
    pub selected_neighbor_count: usize,
    pub inner_validation_error: f64,
    pub candidate_feature_error: f64,
    pub persistence_feature_error: f64,
    pub row_mean_feature_error: f64,
    pub linear_extrapolation_feature_error: f64,
    pub shuffled_association_feature_error: f64,
    pub reversed_row_feature_error: f64,
    pub improved_persistence: bool,
    pub improved_row_mean: bool,
    pub improved_linear_extrapolation: bool,
    pub improved_shuffled_association: bool,
    pub improved_reversed_row: bool,
}

fn feature_l1(prediction: &[f64], truth: &[f64]) -> f64 {
    prediction
        .iter()
        .zip(truth)
        .map(|(a, b)| (a - b).abs())
        .sum::<f64>()
        / truth.len().max(1) as f64
}

fn context_sq_distance(a: &[f64], b: &[f64]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(x, y)| (x - y) * (x - y))
        .sum()
}

/// Predict columns `from_x..to_x` row by row using causal kNN continuation.
/// `rows[y]` has length `width` and `context_length` must be <= `from_x`.
fn continue_rows(
    fit_rows: &[Vec<Vec<f64>>],
    width: usize,
    fit_extent: usize,
    context_length: usize,
    neighbor_count: usize,
) -> Vec<Vec<Vec<f64>>> {
    let height = fit_rows.len();
    let dim = fit_rows.first().map(|row| row[0].len()).unwrap_or(0);
    let mut rows = vec![vec![vec![0.0; dim]; width]; height];
    for y in 0..height {
        for x in 0..fit_extent {
            rows[y][x] = fit_rows[y][x].clone();
        }
        let mut sample_contexts: Vec<Vec<f64>> = Vec::new();
        let mut sample_targets: Vec<&Vec<f64>> = Vec::new();
        for x in context_length..fit_extent {
            let mut context = Vec::with_capacity(context_length * dim);
            for back in (1..=context_length).rev() {
                context.extend_from_slice(&fit_rows[y][x - back]);
            }
            sample_contexts.push(context);
            sample_targets.push(&fit_rows[y][x]);
        }
        for x in fit_extent..width {
            let mut context = Vec::with_capacity(context_length * dim);
            for back in (1..=context_length).rev() {
                context.extend_from_slice(&rows[y][x - back]);
            }
            let mut order: Vec<(usize, f64)> = sample_contexts
                .iter()
                .enumerate()
                .map(|(index, sample)| (index, context_sq_distance(&context, sample)))
                .collect();
            order.sort_by(|(ia, da), (ib, db)| da.total_cmp(db).then(ia.cmp(ib)));
            let mut prediction = vec![0.0; dim];
            let count = neighbor_count.min(order.len()).max(1);
            for &(index, _) in order.iter().take(count) {
                for (slot, value) in prediction.iter_mut().zip(sample_targets[index]) {
                    *slot += *value / count as f64;
                }
            }
            rows[y][x] = prediction;
        }
    }
    rows
}

fn holdout_truth(rows: &[Vec<Vec<f64>>], fit_extent: usize, width: usize) -> Vec<Vec<f64>> {
    let mut truth = Vec::new();
    for row in rows {
        for x in fit_extent..width {
            truth.push(row[x].clone());
        }
    }
    truth
}

fn flatten_holdout(rows: &[Vec<Vec<f64>>], fit_extent: usize, width: usize) -> Vec<Vec<f64>> {
    let mut out = Vec::new();
    for row in rows {
        for x in fit_extent..width {
            out.push(row[x].clone());
        }
    }
    out
}

fn mean_feature_error(predicted: &[Vec<f64>], truth: &[Vec<f64>]) -> f64 {
    if predicted.len() != truth.len() || predicted.is_empty() {
        return f64::INFINITY;
    }
    predicted
        .iter()
        .zip(truth)
        .map(|(a, b)| feature_l1(a, b))
        .sum::<f64>()
        / predicted.len() as f64
}

fn shuffle_rows(rows: &[Vec<Vec<f64>>], fit_extent: usize) -> Vec<Vec<Vec<f64>>> {
    let mut shuffled = rows.to_vec();
    for (y, row) in shuffled.iter_mut().enumerate() {
        let fit = &mut row[..fit_extent];
        let mut state = (y as u64 + 1)
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .wrapping_add(fit_extent as u64);
        for i in (1..fit_extent).rev() {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let j = ((state >> 33) as usize) % (i + 1);
            fit.swap(i, j);
        }
    }
    shuffled
}

/// Evaluate local-context kNN continuation on a rank-2 chart (sweep_axis 0).
/// All selection uses fit columns only; holdout columns are scored once.
pub fn evaluate_local_pattern_holdout(
    rank: u8,
    shape: [usize; 3],
    features: &[Vec<f64>],
    sweep_axis: usize,
    fit_extent: usize,
) -> Result<LocalPatternHoldoutEvaluation, ClosureRefusal> {
    if rank != 2 || sweep_axis != 0 || shape[2] != 1 {
        return Err(ClosureRefusal::InvalidChart(
            "local pattern holdout supports rank 2, sweep_axis 0".into(),
        ));
    }
    let width = shape[0];
    let height = shape[1];
    if width == 0 || height == 0 || fit_extent < 3 || fit_extent >= width {
        return Err(ClosureRefusal::InvalidChart(
            "local pattern holdout extent is invalid".into(),
        ));
    }
    if features.len() != width * height || features.iter().any(|row| row.is_empty()) {
        return Err(ClosureRefusal::InvalidChart(
            "local pattern holdout feature count mismatch".into(),
        ));
    }
    let dim = features[0].len();
    if features
        .iter()
        .any(|row| row.len() != dim || row.iter().any(|value| !value.is_finite()))
    {
        return Err(ClosureRefusal::InvalidChart(
            "local pattern holdout features must be finite with shared dimension".into(),
        ));
    }
    let mut rows: Vec<Vec<Vec<f64>>> = Vec::with_capacity(height);
    for y in 0..height {
        let mut row = Vec::with_capacity(width);
        for x in 0..width {
            row.push(features[y * width + x].clone());
        }
        rows.push(row);
    }
    let holdout_extent = width - fit_extent;
    let inner_fit = ((fit_extent * 4) / 5).clamp(2, fit_extent - 1);
    let inner_truth = holdout_truth(&rows, inner_fit, fit_extent);

    let mut best_context = 1usize;
    let mut best_neighbors = 1usize;
    let mut best_validation = f64::INFINITY;
    for context_length in 1..=2usize {
        if context_length >= inner_fit {
            continue;
        }
        for &neighbor_count in &[1usize, 3usize, 5usize] {
            let predicted =
                continue_rows(&rows, fit_extent, inner_fit, context_length, neighbor_count);
            let modes = flatten_holdout(&predicted, inner_fit, fit_extent);
            let error = mean_feature_error(&modes, &inner_truth);
            if error + 1.0e-12 < best_validation {
                best_validation = error;
                best_context = context_length;
                best_neighbors = neighbor_count;
            }
        }
    }

    let truth = holdout_truth(&rows, fit_extent, width);
    let candidate_rows = continue_rows(&rows, width, fit_extent, best_context, best_neighbors);
    let candidate_error = mean_feature_error(
        &flatten_holdout(&candidate_rows, fit_extent, width),
        &truth,
    );

    let mut persistence = Vec::with_capacity(height * holdout_extent);
    let mut row_mean = Vec::with_capacity(height * holdout_extent);
    let mut linear = Vec::with_capacity(height * holdout_extent);
    for (y, row) in rows.iter().enumerate() {
        let last = &row[fit_extent - 1];
        let previous = &row[fit_extent - 2];
        let mut mean = vec![0.0; dim];
        for x in 0..fit_extent {
            for (slot, value) in mean.iter_mut().zip(&row[x]) {
                *slot += value;
            }
        }
        for value in &mut mean {
            *value /= fit_extent as f64;
        }
        let slope: Vec<f64> = last
            .iter()
            .zip(previous)
            .map(|(a, b)| a - b)
            .collect();
        let _ = y;
        for step in 1..=holdout_extent {
            persistence.push(last.clone());
            row_mean.push(mean.clone());
            linear.push(
                last.iter()
                    .zip(&slope)
                    .map(|(value, rate)| value + *rate * step as f64)
                    .collect(),
            );
        }
    }
    let persistence_error = mean_feature_error(&persistence, &truth);
    let row_mean_error = mean_feature_error(&row_mean, &truth);
    let linear_error = mean_feature_error(&linear, &truth);

    let shuffled = shuffle_rows(&rows, fit_extent);
    let shuffled_rows =
        continue_rows(&shuffled, width, fit_extent, best_context, best_neighbors);
    let shuffled_error = mean_feature_error(
        &flatten_holdout(&shuffled_rows, fit_extent, width),
        &truth,
    );

    let mut reversed = rows.clone();
    reversed.reverse();
    let reversed_rows =
        continue_rows(&reversed, width, fit_extent, best_context, best_neighbors);
    let reversed_error = mean_feature_error(
        &flatten_holdout(&reversed_rows, fit_extent, width),
        &truth,
    );

    Ok(LocalPatternHoldoutEvaluation {
        rank,
        shape,
        sweep_axis: sweep_axis as u8,
        fit_extent,
        holdout_extent,
        feature_dim: dim,
        selected_context_length: best_context,
        selected_neighbor_count: best_neighbors,
        inner_validation_error: best_validation,
        candidate_feature_error: candidate_error,
        persistence_feature_error: persistence_error,
        row_mean_feature_error: row_mean_error,
        linear_extrapolation_feature_error: linear_error,
        shuffled_association_feature_error: shuffled_error,
        reversed_row_feature_error: reversed_error,
        improved_persistence: candidate_error + 1.0e-12 < persistence_error,
        improved_row_mean: candidate_error + 1.0e-12 < row_mean_error,
        improved_linear_extrapolation: candidate_error + 1.0e-12 < linear_error,
        improved_shuffled_association: candidate_error + 1.0e-12 < shuffled_error,
        improved_reversed_row: candidate_error + 1.0e-12 < reversed_error,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feature(class: usize) -> Vec<f64> {
        let mut row = vec![0.0; 8];
        row[class % 8] = 1.0;
        row
    }

    #[test]
    fn local_pattern_recovers_recurrent_sequence_and_beats_controls() {
        let height = 4;
        let width = 20;
        let fit_extent = 16;
        let mut features = Vec::new();
        for y in 0..height {
            let a = y;
            let b = y + 4;
            for x in 0..width {
                features.push(feature(if x % 2 == 0 { a } else { b }));
            }
        }
        let evaluation = evaluate_local_pattern_holdout(
            2,
            [width, height, 1],
            &features,
            0,
            fit_extent,
        )
        .unwrap();
        assert!(
            evaluation.candidate_feature_error < 1.0e-9,
            "{evaluation:?}"
        );
        assert!(evaluation.improved_persistence, "{evaluation:?}");
        assert!(evaluation.improved_row_mean, "{evaluation:?}");
        assert!(evaluation.improved_linear_extrapolation, "{evaluation:?}");
        assert!(evaluation.improved_shuffled_association, "{evaluation:?}");
        assert!(evaluation.improved_reversed_row, "{evaluation:?}");
        assert!(evaluate_local_pattern_holdout(
            1,
            [width, height, 1],
            &features,
            0,
            fit_extent,
        )
        .is_err());
    }
}
