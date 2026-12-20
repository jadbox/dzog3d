//! Core observation quantization operators (HM6 migration).
//!
//! Generic p-set/cluster centroids and weighted appearance p-set palette
//! quantization used by observed-world measurement. These are representation
//! utilities, not a second scene/world authority: observed geometry still
//! enters through `ObservationOperator` projection into the pre-space complex.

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


/// Deterministic unweighted k-means over local feature samples. Farthest-first
/// initialization from sample 0 (smallest-index tie), fixed nearest-centroid
/// assignment and mean updates. Returns `(centers, labels)`; fewer centers are
/// returned when the samples contain fewer distinct points than `k`.
pub fn deterministic_kmeans(
    samples: &[Vec<f64>],
    k: usize,
) -> Result<(Vec<Vec<f64>>, Vec<usize>), String> {
    if samples.is_empty() || k == 0 {
        return Err("kmeans needs non-empty samples and positive k".into());
    }
    let dim = samples[0].len();
    if dim == 0
        || samples
            .iter()
            .any(|row| row.len() != dim || row.iter().any(|value| !value.is_finite()))
    {
        return Err("kmeans samples must be finite and share a positive dimension".into());
    }
    let distance_sq = |a: &[f64], b: &[f64]| -> f64 {
        a.iter()
            .zip(b)
            .map(|(x, y)| (x - y) * (x - y))
            .sum()
    };
    let mut centers = vec![samples[0].clone()];
    let target = k.min(samples.len());
    while centers.len() < target {
        let mut best_index = 0usize;
        let mut best_distance = -1.0f64;
        for (index, sample) in samples.iter().enumerate() {
            let nearest = centers
                .iter()
                .map(|center| distance_sq(sample, center))
                .fold(f64::INFINITY, f64::min);
            if nearest > best_distance + 1.0e-12 {
                best_distance = nearest;
                best_index = index;
            }
        }
        if best_distance <= 1.0e-12 {
            break;
        }
        centers.push(samples[best_index].clone());
    }
    let active = centers.len();
    let mut labels = vec![0usize; samples.len()];
    for _ in 0..16 {
        for (label, sample) in labels.iter_mut().zip(samples) {
            let mut best = 0usize;
            let mut best_distance = f64::INFINITY;
            for (index, center) in centers.iter().enumerate() {
                let distance = distance_sq(sample, center);
                if distance < best_distance - 1.0e-12 {
                    best_distance = distance;
                    best = index;
                }
            }
            *label = best;
        }
        let mut sums = vec![vec![0.0f64; dim]; active];
        let mut counts = vec![0usize; active];
        for (sample, &label) in samples.iter().zip(&labels) {
            counts[label] += 1;
            for (sum, value) in sums[label].iter_mut().zip(sample) {
                *sum += *value;
            }
        }
        for index in 0..active {
            if counts[index] > 0 {
                let inv = 1.0 / counts[index] as f64;
                for (center, sum) in centers[index].iter_mut().zip(&sums[index]) {
                    *center = *sum * inv;
                }
            }
        }
    }
    // Final deterministic assignment after the last center update.
    for (label, sample) in labels.iter_mut().zip(samples) {
        let mut best = 0usize;
        let mut best_distance = f64::INFINITY;
        for (index, center) in centers.iter().enumerate() {
            let distance = distance_sq(sample, center);
            if distance < best_distance - 1.0e-12 {
                best_distance = distance;
                best = index;
            }
        }
        *label = best;
    }
    Ok((centers, labels))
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
    fn deterministic_kmeans_separates_two_clusters_and_caps_to_distinct_points() {
        let samples = vec![
            vec![0.0, 0.0],
            vec![0.1, 0.0],
            vec![0.0, 0.2],
            vec![10.0, 10.0],
            vec![10.1, 10.0],
            vec![10.0, 10.2],
        ];
        let (centers, labels) = deterministic_kmeans(&samples, 2).unwrap();
        assert_eq!(centers.len(), 2);
        assert_eq!(labels, vec![0, 0, 0, 1, 1, 1]);
        let (same_centers, same_labels) = deterministic_kmeans(&samples, 2).unwrap();
        assert_eq!(centers, same_centers);
        assert_eq!(labels, same_labels);
        let (capped, capped_labels) = deterministic_kmeans(
            &[vec![1.0], vec![1.0], vec![1.0]],
            8,
        )
        .unwrap();
        assert_eq!(capped.len(), 1);
        assert_eq!(capped_labels, vec![0, 0, 0]);
        assert!(deterministic_kmeans(&[], 2).is_err());
        assert!(deterministic_kmeans(&[vec![0.0]], 0).is_err());
        assert!(deterministic_kmeans(&[vec![f64::NAN]], 1).is_err());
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
