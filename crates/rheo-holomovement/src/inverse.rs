//! HM6 inverse-enfolder reference: held-out p-set field evolution on the
//! pre-space contact complex.
//!
//! A fit split learns region transition p-sets from source-derived chronology;
//! a frozen held-out split (`frame_id % 4 == 3`) is projected from the previous
//! observed region and compared to the global closure baseline. No held-out
//! transition enters the fit; controls shuffle the transition keys.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::prespace::RegionId;
use crate::seed::HolomovementSeed;

pub const HELDOUT_TARGET_MOD: u64 = 4;
pub const HELDOUT_TARGET_REM: u64 = 3;
pub const INNER_VAL_MOD: u64 = 5;
pub const INNER_VAL_REM: u64 = 1;
const ALPHA_GRID: [f64; 5] = [0.0, 0.25, 0.5, 0.75, 1.0];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InverseEvaluation {
    pub schema: String,
    pub heldout_rule: String,
    pub train_transitions: usize,
    pub validation_transitions: usize,
    pub heldout_transitions: usize,
    pub alpha: f64,
    pub baseline_global_error: f64,
    pub candidate_error: f64,
    pub persistence_control_error: f64,
    pub shuffled_control_error: f64,
    pub baseline_order_error: f64,
    pub candidate_order_error: f64,
    pub shuffled_order_error: f64,
    pub improvement: f64,
    pub per_channel_baseline: Vec<f64>,
    pub per_channel_candidate: Vec<f64>,
    pub per_channel_control: Vec<f64>,
}

impl InverseEvaluation {
    pub fn pass(&self) -> bool {
        self.candidate_error < self.baseline_global_error
            && self.candidate_error <= self.persistence_control_error + 1.0e-12
            && self.candidate_error < self.shuffled_control_error
            && self.candidate_order_error < self.baseline_order_error
            && self.candidate_order_error < self.shuffled_order_error
            && self.improvement > 0.0
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TemporalEnfolder {
    alpha: f64,
    global_mean: Vec<f64>,
    transition_means: BTreeMap<RegionId, Vec<f64>>,
    transition_weights: BTreeMap<RegionId, Vec<(RegionId, f64)>>,
    region_features: BTreeMap<RegionId, Vec<f64>>,
}

impl TemporalEnfolder {
    fn region_features(seed: &HolomovementSeed) -> Result<BTreeMap<RegionId, Vec<f64>>, String> {
        let has_imaginary = seed.pre_space.p_sets.values.values().any(|values| {
            values.iter().any(|value| value.im.abs() > 1.0e-12)
        });
        let mut out = BTreeMap::new();
        for region in seed.pre_space.region_ids() {
            let values = seed
                .pre_space
                .p_sets
                .values(region)
                .ok_or_else(|| "pre-space missing region p-set".to_string())?;
            let mut feature = Vec::with_capacity(values.len() * if has_imaginary { 2 } else { 1 });
            for value in values {
                feature.push(value.re);
                if has_imaginary {
                    feature.push(value.im);
                }
            }
            out.insert(region, feature);
        }
        Ok(out)
    }

    fn frame_regions(seed: &HolomovementSeed) -> BTreeMap<u64, RegionId> {
        let mut out = BTreeMap::new();
        for observation in &seed.observations {
            if let Some((region, _)) = observation
                .region_weights
                .iter()
                .max_by(|a, b| a.1.norm_sq().partial_cmp(&b.1.norm_sq()).unwrap_or(std::cmp::Ordering::Equal))
            {
                out.entry(observation.frame_index).or_insert(*region);
            }
        }
        out
    }

    fn mean_feature(rows: &[&Vec<f64>]) -> Vec<f64> {
        if rows.is_empty() {
            return Vec::new();
        }
        let dim = rows[0].len();
        let mut out = vec![0.0; dim];
        for row in rows {
            for (slot, value) in out.iter_mut().zip(row.iter()) {
                *slot += *value;
            }
        }
        for value in &mut out {
            *value /= rows.len() as f64;
        }
        out
    }

    fn l1(prediction: &[f64], target: &[f64]) -> f64 {
        if prediction.len() != target.len() || target.is_empty() {
            return f64::INFINITY;
        }
        prediction
            .iter()
            .zip(target)
            .map(|(a, b)| (a - b).abs())
            .sum::<f64>()
            / target.len() as f64
    }

    /// Recursive similar-differences order signature (`level 0/1/2`) of a
    /// predicted p-set field. This is the HM6 order conservation axis.
    fn order_signature(feature: &[f64]) -> Vec<f64> {
        if feature.len() < 2 {
            return feature.to_vec();
        }
        let sample: Vec<f64> = if feature.len() >= 11 {
            [0usize, 1, 3, 4, 5, 6, 7, 8, 9, 10]
                .iter()
                .map(|index| feature[*index])
                .collect()
        } else {
            feature.to_vec()
        };
        let first: Vec<f64> = sample.windows(2).map(|pair| pair[1] - pair[0]).collect();
        let second: Vec<f64> = first.windows(2).map(|pair| pair[1] - pair[0]).collect();
        let mut out = Vec::with_capacity(sample.len() + first.len() + second.len());
        out.extend_from_slice(&sample);
        out.extend_from_slice(&first);
        out.extend_from_slice(&second);
        out
    }

    fn order_error(prediction: &[f64], target: &[f64]) -> f64 {
        Self::l1(&Self::order_signature(prediction), &Self::order_signature(target))
    }

    pub fn fit(seed: &HolomovementSeed) -> Result<Self, String> {
        seed.validate()?;
        let features = Self::region_features(seed)?;
        let frames = Self::frame_regions(seed);
        let mut transitions = Vec::new();
        let keys: Vec<u64> = frames.keys().copied().collect();
        for pair in keys.windows(2) {
            if pair[1] != pair[0] + 1 {
                continue;
            }
            let from = frames[&pair[0]];
            let to = frames[&pair[1]];
            transitions.push((pair[1], from, to));
        }
        let train: Vec<(u64, RegionId, RegionId)> = transitions
            .iter()
            .copied()
            .filter(|(frame, _, _)| frame % HELDOUT_TARGET_MOD != HELDOUT_TARGET_REM)
            .collect();
        let inner_train: Vec<(u64, RegionId, RegionId)> = train
            .iter()
            .copied()
            .filter(|(frame, _, _)| frame % INNER_VAL_MOD != INNER_VAL_REM)
            .collect();
        let validation: Vec<(u64, RegionId, RegionId)> = train
            .iter()
            .copied()
            .filter(|(frame, _, _)| frame % INNER_VAL_MOD == INNER_VAL_REM)
            .collect();

        let fit_transition_means = |rows: &[(u64, RegionId, RegionId)]| -> Result<BTreeMap<RegionId, Vec<f64>>, String> {
            let mut grouped: BTreeMap<RegionId, Vec<&Vec<f64>>> = BTreeMap::new();
            for (_, from, target) in rows {
                let feature = features
                    .get(target)
                    .ok_or_else(|| "transition target region missing feature".to_string())?;
                grouped.entry(*from).or_default().push(feature);
            }
            let mut out: BTreeMap<RegionId, Vec<f64>> = BTreeMap::new();
            for (from, rows) in grouped {
                out.insert(from, Self::mean_feature(&rows));
            }
            Ok(out)
        };

        let validation_means = fit_transition_means(&inner_train)?;
        let mut scored: Vec<(f64, f64, f64)> = Vec::new();
        for alpha in ALPHA_GRID {
            let mut errors = Vec::new();
            for (_, from, target) in &validation {
                let prev = features
                    .get(from)
                    .ok_or_else(|| "transition source region missing feature".to_string())?;
                let target = features
                    .get(target)
                    .ok_or_else(|| "transition target region missing feature".to_string())?;
                let transition = validation_means.get(from).cloned().unwrap_or_else(|| prev.clone());
                let prediction: Vec<f64> = prev
                    .iter()
                    .zip(&transition)
                    .map(|(p, t)| (1.0 - alpha) * p + alpha * t)
                    .collect();
                errors.push(Self::l1(&prediction, target));
            }
            if !errors.is_empty() {
                let mean = errors.iter().sum::<f64>() / errors.len() as f64;
                let variance = errors
                    .iter()
                    .map(|error| (error - mean) * (error - mean))
                    .sum::<f64>()
                    / errors.len() as f64;
                scored.push((alpha, mean, (variance / errors.len() as f64).sqrt()));
            }
        }
        // Conservative inner-validation selection: prefer lower transition
        // weight (persistence/identity) within half a standard error of the
        // best validation mean. This prevents small inner folds from
        // overfitting a transition mean that is worse than persistence on
        // held-out frames.
        let mut best_alpha = 0.0;
        if let Some((_, best_mean, best_se)) = scored.iter().copied().reduce(|left, right| {
            if right.1 < left.1 { right } else { left }
        }) {
            let threshold = best_mean + 0.5 * best_se;
            best_alpha = scored
                .iter()
                .filter(|(_, mean, _)| *mean <= threshold)
                .map(|(alpha, _, _)| *alpha)
                .fold(f64::INFINITY, f64::min);
            if !best_alpha.is_finite() {
                best_alpha = 0.0;
            }
        }
        let transition_means = fit_transition_means(&train)?;
        let mut transition_counts: BTreeMap<RegionId, BTreeMap<RegionId, f64>> = BTreeMap::new();
        for (_, from, to) in &train {
            *transition_counts
                .entry(*from)
                .or_default()
                .entry(*to)
                .or_insert(0.0) += 1.0;
        }
        let mut transition_weights: BTreeMap<RegionId, Vec<(RegionId, f64)>> = BTreeMap::new();
        for (from, counts) in transition_counts {
            let total: f64 = counts.values().sum();
            if total <= 0.0 {
                continue;
            }
            let mut row: Vec<(RegionId, f64)> = counts
                .into_iter()
                .map(|(to, count)| (to, count / total))
                .collect();
            row.sort_by_key(|(to, _)| *to);
            transition_weights.insert(from, row);
        }
        let all_rows: Vec<&Vec<f64>> = features.values().collect();
        let global_mean = Self::mean_feature(&all_rows);
        Ok(Self {
            alpha: best_alpha,
            global_mean,
            transition_means,
            transition_weights,
            region_features: features,
        })
    }

    pub fn alpha(&self) -> f64 {
        self.alpha
    }

    pub fn predict_next(&self, previous: RegionId) -> Result<Vec<f64>, String> {
        let prev = self
            .region_features
            .get(&previous)
            .ok_or_else(|| "previous region missing from pre-space".to_string())?;
        let transition = self
            .transition_means
            .get(&previous)
            .cloned()
            .unwrap_or_else(|| prev.clone());
        Ok(prev
            .iter()
            .zip(&transition)
            .map(|(p, t)| (1.0 - self.alpha) * p + self.alpha * t)
            .collect())
    }

    /// Propagate the learned region-transition kernel forward from the last
    /// observed chronology frame. Each returned map is the predicted region
    /// distribution at one future step; no held-out transition is read.
    pub fn continuation_distributions(
        &self,
        seed: &HolomovementSeed,
        steps: usize,
    ) -> Result<Vec<BTreeMap<RegionId, f64>>, String> {
        seed.validate()?;
        let frames = Self::frame_regions(seed);
        let last = frames
            .iter()
            .next_back()
            .map(|(_, region)| *region)
            .ok_or_else(|| "seed has no chronology to continue".to_string())?;
        if steps == 0 {
            return Ok(Vec::new());
        }
        let mut distribution = BTreeMap::new();
        distribution.insert(last, 1.0);
        let mut out = Vec::with_capacity(steps);
        for _ in 0..steps {
            let mut next: BTreeMap<RegionId, f64> = BTreeMap::new();
            for (region, mass) in &distribution {
                match self.transition_weights.get(region) {
                    Some(row) if !row.is_empty() => {
                        for (to, weight) in row {
                            *next.entry(*to).or_insert(0.0) += mass * weight;
                        }
                    }
                    _ => {
                        *next.entry(*region).or_insert(0.0) += mass;
                    }
                }
            }
            let total: f64 = next.values().sum();
            if total <= 1.0e-15 {
                return Err("continuation transition kernel lost all mass".into());
            }
            for value in next.values_mut() {
                *value /= total;
            }
            out.push(next.clone());
            distribution = next;
        }
        Ok(out)
    }

    /// Predicted p-set feature vectors for future steps, computed as the
    /// distribution-weighted field expectation over the transition kernel.
    pub fn predict_continuation(
        &self,
        seed: &HolomovementSeed,
        steps: usize,
    ) -> Result<Vec<Vec<f64>>, String> {
        let distributions = self.continuation_distributions(seed, steps)?;
        let mut out = Vec::with_capacity(distributions.len());
        for distribution in distributions {
            let mut feature: Option<Vec<f64>> = None;
            for (region, mass) in distribution {
                let row = self
                    .region_features
                    .get(&region)
                    .ok_or_else(|| "continuation region missing feature".to_string())?;
                let acc = feature.get_or_insert_with(|| vec![0.0; row.len()]);
                for (slot, value) in acc.iter_mut().zip(row.iter()) {
                    *slot += mass * value;
                }
            }
            out.push(feature.unwrap_or_default());
        }
        Ok(out)
    }

    pub fn evaluate(&self, seed: &HolomovementSeed) -> Result<InverseEvaluation, String> {
        seed.validate()?;
        let features = Self::region_features(seed)?;
        let frames = Self::frame_regions(seed);
        let keys: Vec<u64> = frames.keys().copied().collect();
        let mut total_transitions = 0usize;
        let mut validation_transitions = 0usize;
        let mut baseline_errors = Vec::new();
        let mut candidate_errors = Vec::new();
        let mut persistence_errors = Vec::new();
        let mut baseline_order_errors = Vec::new();
        let mut candidate_order_errors = Vec::new();
        let mut control_rows: Vec<(Vec<f64>, Vec<f64>)> = Vec::new();
        let mut channel_baseline = vec![0.0; features.values().next().map_or(0, Vec::len)];
        let mut channel_candidate = vec![0.0; channel_baseline.len()];
        let mut channel_control = vec![0.0; channel_baseline.len()];
        for pair in keys.windows(2) {
            if pair[1] != pair[0] + 1 {
                continue;
            }
            let from = frames[&pair[0]];
            let target_region = frames[&pair[1]];
            total_transitions += 1;
            if pair[1] % HELDOUT_TARGET_MOD != HELDOUT_TARGET_REM {
                if pair[1] % INNER_VAL_MOD == INNER_VAL_REM {
                    validation_transitions += 1;
                }
                continue;
            }
            let target = features
                .get(&target_region)
                .ok_or_else(|| "held-out target missing feature".to_string())?;
            let previous = features
                .get(&from)
                .ok_or_else(|| "held-out source missing feature".to_string())?;
            let prediction = self.predict_next(from)?;
            baseline_errors.push(Self::l1(&self.global_mean, target));
            candidate_errors.push(Self::l1(&prediction, target));
            persistence_errors.push(Self::l1(previous, target));
            baseline_order_errors.push(Self::order_error(&self.global_mean, target));
            candidate_order_errors.push(Self::order_error(&prediction, target));
            control_rows.push((prediction.clone(), target.clone()));
            for (index, (p, t)) in self.global_mean.iter().zip(target).enumerate() {
                channel_baseline[index] += (p - t).abs();
            }
            for (index, (p, t)) in prediction.iter().zip(target).enumerate() {
                channel_candidate[index] += (p - t).abs();
            }
        }
        let heldout_transitions = candidate_errors.len();
        if heldout_transitions == 0 {
            return Err("no held-out transitions in seed".into());
        }
        // Frame-shuffle control: match each held-out prediction with the next
        // held-out target instead of its own target. A model that ignores the
        // temporal order loses its margin.
        let mut control_errors = Vec::with_capacity(heldout_transitions);
        let mut control_order_errors = Vec::with_capacity(heldout_transitions);
        for index in 0..heldout_transitions {
            let (prediction, _) = &control_rows[index];
            let (_, shuffled_target) = &control_rows[(index + 1) % heldout_transitions];
            control_errors.push(Self::l1(prediction, shuffled_target));
            control_order_errors.push(Self::order_error(prediction, shuffled_target));
            for (slot, (p, t)) in prediction.iter().zip(shuffled_target).enumerate() {
                channel_control[slot] += (p - t).abs();
            }
        }
        let mean = |values: &[f64]| values.iter().sum::<f64>() / values.len() as f64;
        let baseline_global_error = mean(&baseline_errors);
        let candidate_error = mean(&candidate_errors);
        let persistence_control_error = mean(&persistence_errors);
        let shuffled_control_error = mean(&control_errors);
        let baseline_order_error = mean(&baseline_order_errors);
        let candidate_order_error = mean(&candidate_order_errors);
        let shuffled_order_error = mean(&control_order_errors);
        for values in [&mut channel_baseline, &mut channel_candidate, &mut channel_control] {
            for value in values.iter_mut() {
                *value /= heldout_transitions as f64;
            }
        }
        Ok(InverseEvaluation {
            schema: "rheo-holomovement-inverse/1".into(),
            heldout_rule: format!(
                "frame_index % {HELDOUT_TARGET_MOD} == {HELDOUT_TARGET_REM}; inner validation mod {INNER_VAL_MOD} rem {INNER_VAL_REM}"
            ),
            train_transitions: total_transitions - validation_transitions - heldout_transitions,
            validation_transitions,
            heldout_transitions,
            alpha: self.alpha,
            baseline_global_error,
            candidate_error,
            persistence_control_error,
            shuffled_control_error,
            baseline_order_error,
            candidate_order_error,
            shuffled_order_error,
            improvement: baseline_global_error - candidate_error,
            per_channel_baseline: channel_baseline,
            per_channel_candidate: channel_candidate,
            per_channel_control: channel_control,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::complex::Complex;
    use crate::order::OrderHierarchy;
    use crate::prespace::{
        ContactMatrix, PSet, PreSpaceComplex, Provenance, RegionChart, RegionId,
    };
    use crate::seed::{HolomovementSeed, ObservationOperator};

    fn synthetic_seed() -> HolomovementSeed {
        let mut regions = Vec::new();
        for id in 0..3u64 {
            regions.push(RegionChart {
                id: RegionId(id),
                scale: 0,
                rank: 2,
                measure: 1.0,
                boundary: Vec::new(),
                provenance: Provenance::Observed,
                uncertainty: 0.0,
            });
        }
        let mut pset = PSet::new(2).unwrap();
        for id in 0..3u64 {
            let value = if id == 0 { 0.2 } else if id == 1 { 0.8 } else { 0.5 };
            pset.set(
                RegionId(id),
                vec![Complex::new(value, 0.0), Complex::new(value * 2.0, 0.0)],
            )
            .unwrap();
        }
        let mut contact = ContactMatrix::new();
        contact.set(RegionId(0), RegionId(1), Complex::ONE).unwrap();
        contact.set(RegionId(1), RegionId(0), Complex::ONE).unwrap();
        let orders = vec![OrderHierarchy::from_samples(&[0.0, 1.0, 2.0], 2).unwrap()];
        let pre_space =
            PreSpaceComplex::new(regions, pset, contact, orders).unwrap();
        let mut observations = Vec::new();
        // Deterministic region cycle with varied held-out targets.
        for frame in 0..30u64 {
            let region = frame % 3;
            observations.push(
                ObservationOperator::new(
                    frame,
                    frame,
                    vec![(RegionId(region), Complex::ONE)],
                    1.0,
                    Provenance::Observed,
                )
                .unwrap(),
            );
        }
        HolomovementSeed::new(pre_space, observations, None, None).unwrap()
    }

    #[test]
    fn temporal_enfolder_beats_global_closure_on_synthetic_heldout() {
        let seed = synthetic_seed();
        let model = TemporalEnfolder::fit(&seed).unwrap();
        let evaluation = model.evaluate(&seed).unwrap();
        assert!(evaluation.heldout_transitions >= 3);
        assert!(evaluation.candidate_error < evaluation.baseline_global_error);
        assert!(evaluation.candidate_error <= evaluation.persistence_control_error + 1.0e-12);
        assert!(evaluation.candidate_error < evaluation.shuffled_control_error);
        assert!(evaluation.candidate_order_error < evaluation.baseline_order_error);
        assert!(evaluation.candidate_order_error < evaluation.shuffled_order_error);
        assert!(evaluation.pass());
        let prediction = model.predict_next(RegionId(0)).unwrap();
        assert_eq!(prediction.len(), 2);
        // Continuation distributions are normalized and determined solely by
        // the train transition kernel from the last observed frame.
        let distributions = model.continuation_distributions(&seed, 4).unwrap();
        assert_eq!(distributions.len(), 4);
        for distribution in &distributions {
            let total: f64 = distribution.values().sum();
            assert!((total - 1.0).abs() < 1.0e-12);
            assert!(!distribution.is_empty());
        }
        let sequence = model.predict_continuation(&seed, 3).unwrap();
        assert_eq!(sequence[0].len(), 2);
        assert!(sequence.iter().flatten().all(|value| value.is_finite()));
    }
}
