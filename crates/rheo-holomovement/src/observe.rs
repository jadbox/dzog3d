//! Core observation quantization operators (HM6 migration).
//!
//! Generic p-set/cluster centroids and weighted appearance p-set palette
//! quantization used by observed-world measurement. These are representation
//! utilities, not a second scene/world authority: observed geometry still
//! enters through `ObservationOperator` projection into the pre-space complex.

use serde::{Deserialize, Serialize};

/// Drop empty clusters, recompute non-empty centroids and remap labels. Keeps
/// cluster indices in their previous relative order for deterministic ties.
pub fn compact_cluster_centers(
    features: &[Vec<f32>],
    centers: &mut Vec<Vec<f32>>,
    labels: &mut Vec<usize>,
) {
    let dim = centers.first().map(Vec::len).unwrap_or(0);
    let old_len = centers.len();
    let mut sums = vec![vec![0.0f64; dim]; old_len];
    let mut counts = vec![0usize; old_len];
    for (index, &label) in labels.iter().enumerate() {
        if label >= old_len {
            continue;
        }
        counts[label] += 1;
        let feature = &features[index];
        for (sum, value) in sums[label].iter_mut().zip(feature) {
            *sum += *value as f64;
        }
    }
    let mut remap = vec![usize::MAX; old_len];
    let mut next_centers = Vec::with_capacity(old_len);
    for old in 0..old_len {
        if counts[old] == 0 {
            continue;
        }
        remap[old] = next_centers.len();
        let inv = 1.0 / counts[old] as f64;
        next_centers.push(
            sums[old]
                .iter()
                .map(|sum| (*sum * inv) as f32)
                .collect(),
        );
    }
    if next_centers.is_empty() {
        next_centers.push(
            centers
                .first()
                .cloned()
                .unwrap_or_else(|| vec![0.0f32; dim]),
        );
    }
    for label in labels.iter_mut() {
        *label = remap
            .get(*label)
            .copied()
            .filter(|index| *index != usize::MAX)
            .unwrap_or(0);
    }
    *centers = next_centers;
}


/// Deterministic weighted k-means palette over a 64-bin 4x4x4 colour
/// histogram. Returns `(weight, rgb)` entries sorted by weight descending.
pub fn weighted_palette_p_set(
    hist_count: [f64; 64],
    hist_rgb: [[f64; 3]; 64],
    k: usize,
) -> Vec<(f64, [f32; 3])> {
    let mut bins: Vec<(usize, f64, [f64; 3])> = Vec::new();
    for (index, &count) in hist_count.iter().enumerate() {
        if count > 0.0 {
            let mean = [
                hist_rgb[index][0] / count,
                hist_rgb[index][1] / count,
                hist_rgb[index][2] / count,
            ];
            bins.push((index, count, mean));
        }
    }
    if bins.is_empty() {
        return Vec::new();
    }
    bins.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let mut centers: Vec<[f64; 3]> = vec![bins[0].2];
    while centers.len() < k {
        let mut best = None::<(f64, [f64; 3])>;
        for &(_, count, colour) in &bins {
            let min_d = centers
                .iter()
                .map(|center| {
                    (0..3)
                        .map(|c| (colour[c] - center[c]).powi(2))
                        .sum::<f64>()
                })
                .fold(f64::INFINITY, f64::min);
            let score = count * min_d;
            if best.is_none_or(|(s, _)| score > s + 1.0e-9) {
                best = Some((score, colour));
            }
        }
        let Some((score, colour)) = best else { break };
        if score <= 1.0e-9 {
            break;
        }
        centers.push(colour);
    }
    let k = centers.len();
    let mut assign = vec![0usize; bins.len()];
    for _ in 0..6 {
        for (slot, &(_, _, colour)) in bins.iter().enumerate() {
            let mut best = 0usize;
            let mut best_d = f64::INFINITY;
            for (ci, center) in centers.iter().enumerate() {
                let d: f64 = (0..3).map(|c| (colour[c] - center[c]).powi(2)).sum();
                if d < best_d - 1.0e-9 {
                    best_d = d;
                    best = ci;
                }
            }
            assign[slot] = best;
        }
        let mut sums = vec![[0.0f64; 3]; k];
        let mut counts = vec![0.0f64; k];
        for (slot, &(_, count, colour)) in bins.iter().enumerate() {
            let ci = assign[slot];
            counts[ci] += count;
            for c in 0..3 {
                sums[ci][c] += colour[c] * count;
            }
        }
        for ci in 0..k {
            if counts[ci] > 0.0 {
                for c in 0..3 {
                    centers[ci][c] = sums[ci][c] / counts[ci];
                }
            }
        }
    }
    let mut clusters: Vec<(f64, [f64; 3])> = vec![(0.0, [0.0; 3]); k];
    for (slot, &(_, count, colour)) in bins.iter().enumerate() {
        let ci = assign[slot];
        clusters[ci].0 += count;
        for c in 0..3 {
            clusters[ci].1[c] += colour[c] * count;
        }
    }
    let mut entries: Vec<(f64, [f32; 3])> = clusters
        .into_iter()
        .filter(|(weight, _)| *weight > 0.0)
        .map(|(weight, sum)| {
            let colour = [
                ((sum[0] / weight).clamp(0.0, 255.0) / 255.0) as f32,
                ((sum[1] / weight).clamp(0.0, 255.0) / 255.0) as f32,
                ((sum[2] / weight).clamp(0.0, 255.0) / 255.0) as f32,
            ];
            (weight, colour)
        })
        .collect();
    entries.sort_by(|a, b| {
        b.0.total_cmp(&a.0)
            .then_with(|| a.1[0].total_cmp(&b.1[0]))
            .then_with(|| a.1[1].total_cmp(&b.1[1]))
            .then_with(|| a.1[2].total_cmp(&b.1[2]))
    });
    entries
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_cluster_centers_removes_empty_clusters_and_remaps_labels() {
        let features = vec![
            vec![0.0f32, 0.0],
            vec![0.2f32, 0.1],
            vec![1.0f32, 1.0],
        ];
        let mut centers = vec![vec![0.1f32, 0.05], vec![99.0, 99.0], vec![1.0, 1.0]];
        let mut labels = vec![0usize, 0, 2];
        compact_cluster_centers(&features, &mut centers, &mut labels);
        assert_eq!(centers.len(), 2);
        assert_eq!(labels, vec![0, 0, 1]);
        assert!((centers[0][0] - 0.1).abs() < 1.0e-6);
        assert_eq!(centers[1], vec![1.0, 1.0]);
    }

    #[test]
    fn weighted_palette_p_set_is_deterministic_weight_ordered_and_normalized() {
        let mut count = [0.0f64; 64];
        let mut rgb = [[0.0f64; 3]; 64];
        let bins = [
            (0usize, 10.0, [20.0, 30.0, 40.0]),
            (1usize, 30.0, [200.0, 210.0, 220.0]),
            (5usize, 5.0, [100.0, 100.0, 100.0]),
        ];
        for (bin, weight, colour) in bins {
            count[bin] += weight;
            for c in 0..3 {
                rgb[bin][c] += colour[c] * weight;
            }
        }
        let first = weighted_palette_p_set(count, rgb, 2);
        let second = weighted_palette_p_set(count, rgb, 2);
        assert_eq!(first, second);
        assert_eq!(first.len(), 2);
        assert!(first[0].0 >= first[1].0);
        assert!(first.iter().all(|(w, colour)| *w > 0.0
            && colour.iter().all(|v| (0.0..=1.0).contains(v))));
        let empty = weighted_palette_p_set([0.0; 64], [[0.0; 3]; 64], 3);
        assert!(empty.is_empty());
    }
}
