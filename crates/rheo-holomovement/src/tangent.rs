//! Depth-supported local tangent chart closure (Phase E3 experiment).
//!
//! A local 3D point neighborhood is reduced to a deterministic PCA tangent
//! chart (origin, right-handed tangent axes, normal, planarity residual).
//! Planarity is the scale-invariant ratio `sqrt(lambda_min / lambda_max)`;
//! charts above the configured bound refuse. Holdout evaluation projects
//! held-out points onto the fit-only chart plane and compares against
//! persistence (centroid) and a fixed world-axis plane control.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum TangentRefusal {
    InvalidConfig(String),
    TooFewPoints { count: usize, required: usize },
    EmptyHoldout,
    NonFiniteValue,
    DegenerateCloud,
    NonPlanar { planarity: f64, limit: f64 },
}

impl std::fmt::Display for TangentRefusal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{self:?}")
    }
}

impl std::error::Error for TangentRefusal {}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TangentChart {
    pub point_count: usize,
    pub origin: [f64; 3],
    pub axis_u: [f64; 3],
    pub axis_v: [f64; 3],
    pub normal: [f64; 3],
    pub residual_rms: f64,
    pub extent_u: f64,
    pub extent_v: f64,
    pub planarity: f64,
}

impl TangentChart {
    pub fn project(&self, point: [f64; 3]) -> [f64; 2] {
        let delta = [
            point[0] - self.origin[0],
            point[1] - self.origin[1],
            point[2] - self.origin[2],
        ];
        [
            dot(delta, self.axis_u),
            dot(delta, self.axis_v),
        ]
    }

    pub fn signed_distance(&self, point: [f64; 3]) -> f64 {
        let delta = [
            point[0] - self.origin[0],
            point[1] - self.origin[1],
            point[2] - self.origin[2],
        ];
        dot(delta, self.normal)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TangentHoldoutEvaluation {
    pub fit_points: usize,
    pub holdout_points: usize,
    pub planarity: f64,
    pub residual_rms: f64,
    pub holdout_plane_rms: f64,
    pub persistence_rms: f64,
    pub axis_control_rms: f64,
    pub improved_persistence: bool,
    pub improved_axis_control: bool,
    pub chart: TangentChart,
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn norm(a: [f64; 3]) -> f64 {
    dot(a, a).sqrt()
}

fn normalize(a: [f64; 3]) -> Option<[f64; 3]> {
    let length = norm(a);
    if !length.is_finite() || length <= 1.0e-14 {
        None
    } else {
        Some([a[0] / length, a[1] / length, a[2] / length])
    }
}

fn orient_positive(mut vector: [f64; 3]) -> [f64; 3] {
    for component in vector {
        if component.abs() > 1.0e-9 {
            if component < 0.0 {
                for value in &mut vector {
                    *value = -*value;
                }
            }
            break;
        }
    }
    vector
}

fn symmetric_eigen_3x3(matrix: [[f64; 3]; 3]) -> ([f64; 3], [[f64; 3]; 3]) {
    let mut a = matrix;
    let mut v = [[0.0f64; 3]; 3];
    for (index, row) in v.iter_mut().enumerate() {
        row[index] = 1.0;
    }
    for _ in 0..60 {
        let mut off = 0.0f64;
        for p in 0..3 {
            for q in (p + 1)..3 {
                off += a[p][q] * a[p][q];
            }
        }
        if off.sqrt() <= 1.0e-15 {
            break;
        }
        for p in 0..3 {
            for q in (p + 1)..3 {
                let apq = a[p][q];
                if apq.abs() <= 1.0e-18 {
                    continue;
                }
                let theta = (a[q][q] - a[p][p]) / (2.0 * apq);
                let t = if theta >= 0.0 {
                    1.0 / (theta + (theta * theta + 1.0).sqrt())
                } else {
                    -1.0 / (-theta + (theta * theta + 1.0).sqrt())
                };
                let c = 1.0 / (t * t + 1.0).sqrt();
                let s = t * c;
                let tau = s / (1.0 + c);
                let h = t * apq;
                a[p][p] -= h;
                a[q][q] += h;
                a[p][q] = 0.0;
                a[q][p] = 0.0;
                for j in 0..3 {
                    if j != p && j != q {
                        let g = a[j][p];
                        let h = a[j][q];
                        let new_p = g - s * (h + g * tau);
                        let new_q = h + s * (g - h * tau);
                        a[j][p] = new_p;
                        a[p][j] = new_p;
                        a[j][q] = new_q;
                        a[q][j] = new_q;
                    }
                }
                for j in 0..3 {
                    let g = v[j][p];
                    let h = v[j][q];
                    v[j][p] = g - s * (h + g * tau);
                    v[j][q] = h + s * (g - h * tau);
                }
            }
        }
    }
    let mut order = [0usize, 1, 2];
    order.sort_by(|&left, &right| a[left][left].total_cmp(&a[right][right]));
    let mut values = [0.0f64; 3];
    let mut vectors = [[0.0f64; 3]; 3];
    for (new_column, &old_column) in order.iter().enumerate() {
        values[new_column] = a[old_column][old_column].max(0.0);
        for row in 0..3 {
            vectors[new_column][row] = v[row][old_column];
        }
    }
    (values, vectors)
}

/// Fit a deterministic right-handed PCA tangent chart on 3D points. The chart
/// must satisfy `planarity <= max_planarity`; degenerate or non-planar clouds
/// refuse.
pub fn fit_tangent_chart(
    points: &[[f64; 3]],
    max_planarity: f64,
) -> Result<TangentChart, TangentRefusal> {
    if !max_planarity.is_finite() || max_planarity < 0.0 {
        return Err(TangentRefusal::InvalidConfig(
            "max_planarity must be finite and non-negative".into(),
        ));
    }
    if points.iter().any(|point| point.iter().any(|value| !value.is_finite())) {
        return Err(TangentRefusal::NonFiniteValue);
    }
    if points.len() < 3 {
        return Err(TangentRefusal::TooFewPoints {
            count: points.len(),
            required: 3,
        });
    }
    let count = points.len() as f64;
    let mut origin = [0.0f64; 3];
    for point in points {
        for axis in 0..3 {
            origin[axis] += point[axis];
        }
    }
    for value in &mut origin {
        *value /= count;
    }
    let mut covariance = [[0.0f64; 3]; 3];
    for point in points {
        let delta = [
            point[0] - origin[0],
            point[1] - origin[1],
            point[2] - origin[2],
        ];
        for row in 0..3 {
            for col in 0..3 {
                covariance[row][col] += delta[row] * delta[col];
            }
        }
    }
    for row in 0..3 {
        for col in 0..3 {
            covariance[row][col] /= count;
        }
    }
    let (eigenvalues, eigenvectors) = symmetric_eigen_3x3(covariance);
    let lambda_min = eigenvalues[0];
    let lambda_mid = eigenvalues[1];
    let lambda_max = eigenvalues[2];
    if !lambda_max.is_finite() || lambda_max <= 1.0e-16 {
        return Err(TangentRefusal::DegenerateCloud);
    }
    let planarity = (lambda_min / lambda_max).max(0.0).sqrt();
    if !planarity.is_finite() || planarity > max_planarity {
        return Err(TangentRefusal::NonPlanar {
            planarity,
            limit: max_planarity,
        });
    }
    let axis_u = orient_positive(
        normalize(eigenvectors[2]).ok_or(TangentRefusal::DegenerateCloud)?,
    );
    let axis_v = orient_positive(
        normalize(eigenvectors[1]).ok_or(TangentRefusal::DegenerateCloud)?,
    );
    // Re-orthogonalize v against u deterministically, then fix right-handed n.
    let projection = dot(axis_v, axis_u);
    let axis_v = normalize([
        axis_v[0] - projection * axis_u[0],
        axis_v[1] - projection * axis_u[1],
        axis_v[2] - projection * axis_u[2],
    ])
    .ok_or(TangentRefusal::DegenerateCloud)?;
    let axis_v = orient_positive(axis_v);
    let normal = normalize(cross(axis_u, axis_v)).ok_or(TangentRefusal::DegenerateCloud)?;
    Ok(TangentChart {
        point_count: points.len(),
        origin,
        axis_u,
        axis_v,
        normal,
        residual_rms: lambda_min.sqrt(),
        extent_u: lambda_max.sqrt(),
        extent_v: lambda_mid.sqrt(),
        planarity,
    })
}

/// Fit a tangent plane on `fit` and score held-out points against it,
/// nearest-fit-point persistence, and the best world-axis-aligned plane
/// through the fitted origin.
pub fn evaluate_tangent_holdout(
    fit: &[[f64; 3]],
    holdout: &[[f64; 3]],
    max_planarity: f64,
) -> Result<TangentHoldoutEvaluation, TangentRefusal> {
    if holdout.is_empty() {
        return Err(TangentRefusal::EmptyHoldout);
    }
    if holdout
        .iter()
        .any(|point| point.iter().any(|value| !value.is_finite()))
    {
        return Err(TangentRefusal::NonFiniteValue);
    }
    let chart = fit_tangent_chart(fit, max_planarity)?;
    let count = holdout.len() as f64;
    let mut plane_sq = 0.0f64;
    let mut persistence_sq = 0.0f64;
    let mut axis_sq = 0.0f64;
    for point in holdout {
        let delta = [
            point[0] - chart.origin[0],
            point[1] - chart.origin[1],
            point[2] - chart.origin[2],
        ];
        let plane = dot(delta, chart.normal);
        plane_sq += plane * plane;
        let persistence = nearest_fit_point_distance(*point, fit);
        persistence_sq += persistence * persistence;
        let axis = delta[0].abs().min(delta[1].abs()).min(delta[2].abs());
        axis_sq += axis * axis;
    }
    let holdout_plane_rms = (plane_sq / count).sqrt();
    let persistence_rms = (persistence_sq / count).sqrt();
    let axis_control_rms = (axis_sq / count).sqrt();
    Ok(TangentHoldoutEvaluation {
        fit_points: fit.len(),
        holdout_points: holdout.len(),
        planarity: chart.planarity,
        residual_rms: chart.residual_rms,
        holdout_plane_rms,
        persistence_rms,
        axis_control_rms,
        improved_persistence: holdout_plane_rms + 1.0e-12 < persistence_rms,
        improved_axis_control: holdout_plane_rms + 1.0e-12 < axis_control_rms,
        chart,
    })
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TangentTransferEvaluation {
    pub fit_charts: usize,
    pub holdout_points: usize,
    pub matched_points: usize,
    pub support_fraction: f64,
    pub candidate_plane_rms: f64,
    pub point_persistence_rms: f64,
    pub axis_plane_rms: f64,
    pub shuffled_normal_rms: f64,
    pub improved_persistence: bool,
    pub improved_axis_plane: bool,
    pub improved_shuffled_normal: bool,
}

fn nearest_fit_point_distance(point: [f64; 3], fit_points: &[[f64; 3]]) -> f64 {
    let mut best = f64::INFINITY;
    for candidate in fit_points {
        let delta = [
            point[0] - candidate[0],
            point[1] - candidate[1],
            point[2] - candidate[2],
        ];
        let distance = dot(delta, delta);
        if distance < best {
            best = distance;
        }
    }
    best.sqrt()
}

/// Transfer fitted tangent charts to held-out world points. Each query matches
/// the nearest chart whose world-space support radius covers it. The candidate
/// predicts signed distance to that chart; controls are the nearest observed
/// fit point (persistence), the best world-axis-aligned plane through the
/// matched origin, and a deterministically mismatched chart normal through the
/// same origin. Unmatched queries are excluded from every metric and reported
/// through `support_fraction`.
pub fn evaluate_tangent_chart_transfer(
    charts: &[TangentChart],
    fit_points: &[[f64; 3]],
    holdout_points: &[[f64; 3]],
    support_scale: f64,
) -> Result<TangentTransferEvaluation, TangentRefusal> {
    if !support_scale.is_finite() || support_scale <= 0.0 {
        return Err(TangentRefusal::InvalidConfig(
            "support_scale must be finite and positive".into(),
        ));
    }
    if charts.is_empty() || fit_points.is_empty() || holdout_points.is_empty() {
        return Err(TangentRefusal::TooFewPoints {
            count: charts.len().min(fit_points.len()).min(holdout_points.len()),
            required: 1,
        });
    }
    if charts.iter().any(|chart| {
        chart
            .origin
            .iter()
            .chain(&chart.axis_u)
            .chain(&chart.axis_v)
            .chain(&chart.normal)
            .any(|value| !value.is_finite())
            || !chart.extent_u.is_finite()
            || !chart.extent_v.is_finite()
    }) || fit_points
        .iter()
        .chain(holdout_points)
        .any(|point| point.iter().any(|value| !value.is_finite()))
    {
        return Err(TangentRefusal::NonFiniteValue);
    }
    let mut matched = 0usize;
    let mut candidate_sq = 0.0f64;
    let mut persistence_sq = 0.0f64;
    let mut axis_sq = 0.0f64;
    let mut shuffled_sq = 0.0f64;
    for &point in holdout_points {
        let mut best_chart: Option<(usize, f64)> = None;
        for (index, chart) in charts.iter().enumerate() {
            let delta = [
                point[0] - chart.origin[0],
                point[1] - chart.origin[1],
                point[2] - chart.origin[2],
            ];
            let distance = dot(delta, delta);
            let support = chart.extent_u.max(chart.extent_v).max(1.0e-9) * support_scale;
            if distance > support * support {
                continue;
            }
            let closer = match best_chart {
                Some((_, best)) => distance < best,
                None => true,
            };
            if closer {
                best_chart = Some((index, distance));
            }
        }
        let Some((chart_index, _)) = best_chart else {
            continue;
        };
        matched += 1;
        let chart = &charts[chart_index];
        let delta = [
            point[0] - chart.origin[0],
            point[1] - chart.origin[1],
            point[2] - chart.origin[2],
        ];
        let plane = dot(delta, chart.normal);
        candidate_sq += plane * plane;
        let axis = delta[0].abs().min(delta[1].abs()).min(delta[2].abs());
        axis_sq += axis * axis;
        let shuffled = &charts[(chart_index + charts.len() / 2) % charts.len()];
        let wrong = dot(delta, shuffled.normal);
        shuffled_sq += wrong * wrong;
        let persistence = nearest_fit_point_distance(point, fit_points);
        persistence_sq += persistence * persistence;
    }
    if matched == 0 {
        return Err(TangentRefusal::EmptyHoldout);
    }
    let count = matched as f64;
    let candidate_plane_rms = (candidate_sq / count).sqrt();
    let point_persistence_rms = (persistence_sq / count).sqrt();
    let axis_plane_rms = (axis_sq / count).sqrt();
    let shuffled_normal_rms = (shuffled_sq / count).sqrt();
    Ok(TangentTransferEvaluation {
        fit_charts: charts.len(),
        holdout_points: holdout_points.len(),
        matched_points: matched,
        support_fraction: matched as f64 / holdout_points.len() as f64,
        candidate_plane_rms,
        point_persistence_rms,
        axis_plane_rms,
        shuffled_normal_rms,
        improved_persistence: candidate_plane_rms + 1.0e-9 < point_persistence_rms,
        improved_axis_plane: candidate_plane_rms + 1.0e-9 < axis_plane_rms,
        improved_shuffled_normal: candidate_plane_rms + 1.0e-9 < shuffled_normal_rms,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tangent_chart_recovers_plane_and_beats_persistence_on_holdout() {
        let mut fit = Vec::new();
        let mut holdout = Vec::new();
        for y in -3i32..=3 {
            for x in -3i32..=3 {
                let point = [
                    x as f64 * 0.2,
                    y as f64 * 0.2,
                    1.5 + 0.5 * x as f64 * 0.2 - 0.25 * y as f64 * 0.2,
                ];
                if x.abs() <= 1 && y.abs() <= 1 {
                    holdout.push(point);
                } else {
                    fit.push(point);
                }
            }
        }
        let evaluation = evaluate_tangent_holdout(&fit, &holdout, 0.05).unwrap();
        assert!(evaluation.planarity < 1.0e-6, "{evaluation:?}");
        assert!(evaluation.holdout_plane_rms < 1.0e-6, "{evaluation:?}");
        assert!(evaluation.improved_persistence);
        assert!(evaluation.improved_axis_control);
        let chart = &evaluation.chart;
        assert!((norm(chart.axis_u) - 1.0).abs() < 1.0e-12);
        assert!((norm(chart.axis_v) - 1.0).abs() < 1.0e-12);
        assert!((norm(chart.normal) - 1.0).abs() < 1.0e-12);
        assert!(dot(chart.axis_u, chart.normal).abs() < 1.0e-12);
        let projection = chart.project(holdout[0]);
        assert!(projection.iter().all(|value| value.is_finite()));
        let repeat = fit_tangent_chart(&fit, 0.05).unwrap();
        assert_eq!(chart, &repeat);
        assert!(matches!(
            fit_tangent_chart(&fit[..2], 0.05),
            Err(TangentRefusal::TooFewPoints { .. })
        ));
        let nonplanar = vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
        ];
        assert!(matches!(
            fit_tangent_chart(&nonplanar, 0.01),
            Err(TangentRefusal::NonPlanar { .. }) | Err(TangentRefusal::InvalidConfig(_))
        ));
    }

    #[test]
    fn tangent_chart_transfer_beats_persistence_and_axis_on_tilted_plane() {
        let mut charts = Vec::new();
        let mut fit_points = Vec::new();
        let mut primary = Vec::new();
        for y in -2..=2 {
            for x in -2..=2 {
                let px = x as f64 * 0.2;
                let py = y as f64 * 0.2;
                let point = [px, py, 1.5 + 0.5 * px - 0.25 * py];
                primary.push(point);
                fit_points.push(point);
            }
        }
        charts.push(fit_tangent_chart(&primary, 0.05).unwrap());
        for (index, slope) in [(1.0, 0.8), (2.0, -0.6), (3.0, 0.4), (4.0, -0.9)] {
            let mut far = Vec::new();
            for y in -2..=2 {
                for x in -2..=2 {
                    let px = x as f64 * 0.2;
                    let py = y as f64 * 0.2;
                    let point = [px + 5.0 * index, py, 1.5 + slope * px];
                    far.push(point);
                    fit_points.push(point);
                }
            }
            charts.push(fit_tangent_chart(&far, 0.05).unwrap());
        }
        let holdout = vec![
            [0.1, 0.1, 1.5 + 0.5 * 0.1 - 0.25 * 0.1],
            [-0.1, -0.1, 1.5 - 0.5 * 0.1 + 0.25 * 0.1],
        ];
        let evaluation =
            evaluate_tangent_chart_transfer(&charts, &fit_points, &holdout, 3.0).unwrap();
        assert_eq!(evaluation.matched_points, 2);
        assert!(evaluation.support_fraction > 0.99);
        assert!(evaluation.candidate_plane_rms < 1.0e-9);
        assert!(evaluation.improved_persistence);
        assert!(evaluation.improved_axis_plane);
        assert!(evaluation.improved_shuffled_normal);
        assert!(evaluate_tangent_chart_transfer(&[], &fit_points, &holdout, 3.0).is_err());
        assert!(evaluate_tangent_chart_transfer(&charts, &fit_points, &holdout, 0.0).is_err());
    }
}
