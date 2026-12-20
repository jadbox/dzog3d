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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SupportPlane {
    pub origin: [f64; 3],
    pub normal: [f64; 3],
    pub offset: f64,
    pub inliers: usize,
    /// Bounded support radius from the plane origin (0 = legacy unbounded).
    #[serde(default)]
    pub support_radius: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SupportPlaneChart {
    pub rank: u8,
    pub fit_views: usize,
    pub tolerance: f64,
    pub assigned_fit_fraction: f64,
    pub planes: Vec<SupportPlane>,
}

impl SupportPlaneChart {
    pub fn validate(&self) -> Result<(), String> {
        if self.rank != 3 {
            return Err("support plane chart must be rank 3".into());
        }
        if self.fit_views == 0 {
            return Err("support plane chart needs at least one fit view".into());
        }
        if !self.tolerance.is_finite() || self.tolerance <= 0.0 {
            return Err("support plane chart tolerance must be finite and positive".into());
        }
        if !self.assigned_fit_fraction.is_finite()
            || !(0.0..=1.0).contains(&self.assigned_fit_fraction)
        {
            return Err("support plane chart assigned fraction is invalid".into());
        }
        if self.planes.is_empty() {
            return Err("support plane chart is empty".into());
        }
        for plane in &self.planes {
            if plane
                .origin
                .iter()
                .chain(&plane.normal)
                .any(|value| !value.is_finite())
                || !plane.offset.is_finite()
                || !plane.support_radius.is_finite()
                || plane.support_radius < 0.0
                || plane.inliers < 3
            {
                return Err("support plane chart plane is invalid".into());
            }
            let length = dot(plane.normal, plane.normal).sqrt();
            if !length.is_finite() || (length - 1.0).abs() > 1.0e-6 {
                return Err("support plane chart normal is not unit".into());
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SupportSplatChart {
    pub rank: u8,
    pub fit_views: usize,
    pub splat_radius: f64,
    pub points: Vec<[f64; 3]>,
    pub normals: Vec<[f64; 3]>,
}

impl SupportSplatChart {
    pub fn validate(&self) -> Result<(), String> {
        if self.rank != 3 {
            return Err("support splat chart must be rank 3".into());
        }
        if self.fit_views == 0 || self.points.is_empty() {
            return Err("support splat chart is empty".into());
        }
        if !self.splat_radius.is_finite() || self.splat_radius <= 0.0 {
            return Err("support splat chart radius must be finite and positive".into());
        }
        if self.points.len() != self.normals.len() {
            return Err("support splat chart points/normals mismatch".into());
        }
        for (point, normal) in self.points.iter().zip(&self.normals) {
            if point.iter().chain(normal).any(|value| !value.is_finite()) {
                return Err("support splat chart has non-finite values".into());
            }
            let length = dot(*normal, *normal).sqrt();
            if !length.is_finite() || length <= 1.0e-6 {
                return Err("support splat chart normal is zero".into());
            }
        }
        Ok(())
    }
    /// Apply the bundle's observed frame similarity `world = scale * (R @ p - origin)`
    /// to support points/normals/radius (keeps the chart in scene gauge).
    pub fn transformed(
        &self,
        scale: f64,
        rotation: [[f64; 3]; 3],
        origin: [f64; 3],
    ) -> Result<Self, TangentRefusal> {
        if !scale.is_finite() || scale <= 0.0
            || rotation.iter().flatten().any(|v| !v.is_finite())
            || origin.iter().any(|v| !v.is_finite())
        {
            return Err(TangentRefusal::InvalidConfig(
                "support splat frame transform is invalid".into(),
            ));
        }
        let transform_point = |p: [f64; 3]| -> [f64; 3] {
            [
                scale * (rotation[0][0] * p[0] + rotation[0][1] * p[1] + rotation[0][2] * p[2] - origin[0]),
                scale * (rotation[1][0] * p[0] + rotation[1][1] * p[1] + rotation[1][2] * p[2] - origin[1]),
                scale * (rotation[2][0] * p[0] + rotation[2][1] * p[1] + rotation[2][2] * p[2] - origin[2]),
            ]
        };
        let transform_normal = |n: [f64; 3]| -> Option<[f64; 3]> {
            let r = [
                rotation[0][0] * n[0] + rotation[0][1] * n[1] + rotation[0][2] * n[2],
                rotation[1][0] * n[0] + rotation[1][1] * n[1] + rotation[1][2] * n[2],
                rotation[2][0] * n[0] + rotation[2][1] * n[1] + rotation[2][2] * n[2],
            ];
            normalize(r)
        };
        let points = self.points.iter().map(|p| transform_point(*p)).collect();
        let normals = self
            .normals
            .iter()
            .map(|n| transform_normal(*n).ok_or(TangentRefusal::DegenerateCloud))
            .collect::<Result<Vec<_>, _>>()?;
        let transformed = Self {
            rank: self.rank,
            fit_views: self.fit_views,
            splat_radius: self.splat_radius * scale,
            points,
            normals,
        };
        transformed.validate().map_err(TangentRefusal::InvalidConfig)?;
        Ok(transformed)
    }

}

/// Consumable oriented contact-splat support field (normalized normals,
/// Per-splat tangent-plane clip rectangle relative to the splat point. A
/// clipped splat never overhangs past its source patch boundary.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SupportSplatClip {
    pub u_axis: [f64; 3],
    pub v_axis: [f64; 3],
    pub u_min: f64,
    pub u_max: f64,
    pub v_min: f64,
    pub v_max: f64,
}

impl SupportSplatClip {
    fn contains_offset(&self, offset: [f64; 3]) -> bool {
        let u = dot(offset, self.u_axis);
        let v = dot(offset, self.v_axis);
        u >= self.u_min - 1.0e-9
            && u <= self.u_max + 1.0e-9
            && v >= self.v_min - 1.0e-9
            && v <= self.v_max + 1.0e-9
    }
}

/// bounded splat radius). This is the geometry projection surface used by
/// renderer/sandbox raycasts; it stores no zone/actor/game branch.
#[derive(Clone, Debug, PartialEq)]
pub struct SupportSplatField {
    pub points: Vec<[f64; 3]>,
    pub normals: Vec<[f64; 3]>,
    pub splat_radius: f64,
    pub clips: Vec<SupportSplatClip>,
}

const SUPPORT_SPLAT_CONSENSUS_MIN_HITS: usize = 3;
const SUPPORT_SPLAT_CONSENSUS_NORMAL_DOT: f64 = 0.5;

fn support_splat_plane_hits(
    points: &[[f64; 3]],
    normal_at: &impl Fn(usize) -> Option<[f64; 3]>,
    clips: Option<&[SupportSplatClip]>,
    splat_radius: f64,
    ray_origin: [f64; 3],
    direction: [f64; 3],
) -> Vec<(usize, f64)> {
    let dir_len2 = dot(direction, direction);
    if !dir_len2.is_finite() || dir_len2 <= 1.0e-18 {
        return Vec::new();
    }
    let radius_sq = splat_radius * splat_radius;
    let mut hits = Vec::new();
    for (index, point) in points.iter().enumerate() {
        let Some(normal) = normal_at(index) else { continue };
        let delta = [
            point[0] - ray_origin[0],
            point[1] - ray_origin[1],
            point[2] - ray_origin[2],
        ];
        let t_along = dot(delta, direction) / dir_len2;
        if t_along <= 0.05 {
            continue;
        }
        let perpendicular = [
            delta[0] - t_along * direction[0],
            delta[1] - t_along * direction[1],
            delta[2] - t_along * direction[2],
        ];
        if dot(perpendicular, perpendicular) > radius_sq {
            continue;
        }
        let denom = dot(normal, direction);
        if denom.abs() <= 1.0e-9 {
            continue;
        }
        let t = (dot(normal, *point) - dot(normal, ray_origin)) / denom;
        if !t.is_finite() || t <= 0.05 {
            continue;
        }
        let hit = [
            ray_origin[0] + t * direction[0],
            ray_origin[1] + t * direction[1],
            ray_origin[2] + t * direction[2],
        ];
        let offset = [hit[0] - point[0], hit[1] - point[1], hit[2] - point[2]];
        if dot(offset, offset) > radius_sq {
            continue;
        }
        if let Some(clip) = clips.and_then(|clips| clips.get(index)) {
            if !clip.contains_offset(offset) {
                continue;
            }
        }
        hits.push((index, t));
    }
    hits
}

/// Nearest depth-consensus cluster: overlapping noisy tangent planes can lie
/// slightly in front of the true surface, so a single nearest splat biases
/// depth toward the viewer. Require at least three support hits within one
/// splat radius and compatible surface normals, and return their median depth.
fn support_splat_consensus_hit(
    points: &[[f64; 3]],
    normal_at: impl Fn(usize) -> Option<[f64; 3]>,
    clips: Option<&[SupportSplatClip]>,
    splat_radius: f64,
    ray_origin: [f64; 3],
    direction: [f64; 3],
) -> Option<(usize, f64)> {
    let mut hits =
        support_splat_plane_hits(points, &normal_at, clips, splat_radius, ray_origin, direction);
    if hits.is_empty() {
        return None;
    }
    hits.sort_by(|a, b| a.1.total_cmp(&b.1));
    let mut start = 0usize;
    while start < hits.len() {
        let start_normal = normal_at(hits[start].0);
        let mut end = start + 1;
        while end < hits.len() {
            let compatible = match (start_normal, normal_at(hits[end].0)) {
                (Some(first), Some(next)) => {
                    dot(first, next).abs() >= SUPPORT_SPLAT_CONSENSUS_NORMAL_DOT
                }
                _ => false,
            };
            if !compatible || hits[end].1 - hits[end - 1].1 > splat_radius {
                break;
            }
            end += 1;
        }
        if end - start >= SUPPORT_SPLAT_CONSENSUS_MIN_HITS {
            let mid = (start + end) / 2;
            let depth = if (end - start) % 2 == 1 {
                hits[mid].1
            } else {
                0.5 * (hits[mid - 1].1 + hits[mid].1)
            };
            return Some((hits[mid].0, depth));
        }
        start = end;
    }
    None
}

/// Inferred translatable structure of an observed support chart. Vectors are
/// the shortest independent translations that map all surface orientations
/// coherently; generated cells are always labelled inferred.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SupportSplatLattice {
    pub vectors: Vec<[f64; 3]>,
    pub support: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SupportSplatLatticeHit {
    pub depth: f64,
    pub normal: [f64; 3],
    pub cell: [i32; 3],
    pub observed: bool,
}

const SUPPORT_SPLAT_LATTICE_MIN_SUPPORT: f64 = 0.5;
const SUPPORT_SPLAT_LATTICE_NORMAL_DOT: f64 = 0.9;

fn support_splat_normal_bin(normal: [f64; 3]) -> [i8; 3] {
    let mut bin = [
        normal[0].round().clamp(-1.0, 1.0) as i8,
        normal[1].round().clamp(-1.0, 1.0) as i8,
        normal[2].round().clamp(-1.0, 1.0) as i8,
    ];
    if bin == [0, 0, 0] {
        let axis = (0..3)
            .max_by(|a, b| normal[*a].abs().total_cmp(&normal[*b].abs()))
            .unwrap_or(0);
        bin[axis] = if normal[axis] >= 0.0 { 1 } else { -1 };
    }
    bin
}

fn canonical_translation(mut d: [f64; 3]) -> [f64; 3] {
    let dominant = (0..3)
        .max_by(|a, b| d[*a].abs().total_cmp(&d[*b].abs()))
        .unwrap_or(0);
    if d[dominant] < 0.0 {
        for component in &mut d {
            *component = -*component;
        }
    }
    d
}

fn support_lattice_coordinates(vectors: &[[f64; 3]], point: [f64; 3]) -> Option<[f64; 3]> {
    let k = vectors.len();
    if k == 0 || k > 3 {
        return None;
    }
    let mut a = [[0.0f64; 4]; 3];
    for i in 0..k {
        for j in 0..k {
            a[i][j] = dot(vectors[i], vectors[j]);
        }
        a[i][k] = dot(vectors[i], point);
    }
    for col in 0..k {
        let mut pivot = col;
        for row in col + 1..k {
            if a[row][col].abs() > a[pivot][col].abs() {
                pivot = row;
            }
        }
        if a[pivot][col].abs() <= 1.0e-9 {
            return None;
        }
        a.swap(col, pivot);
        let div = a[col][col];
        for j in col..=k {
            a[col][j] /= div;
        }
        for row in 0..k {
            if row == col {
                continue;
            }
            let factor = a[row][col];
            for j in col..=k {
                a[row][j] -= factor * a[col][j];
            }
        }
    }
    let mut coeff = [0.0f64; 3];
    for i in 0..k {
        coeff[i] = a[i][k];
    }
    Some(coeff)
}

fn support_lattice_query_shifts(
    vectors: &[[f64; 3]],
    ray_origin: [f64; 3],
    cell_radius: i32,
) -> Option<Vec<([i32; 3], [f64; 3])>> {
    let k = vectors.len();
    if k == 0 || k > 3 || cell_radius < 0 {
        return None;
    }
    let coords = support_lattice_coordinates(vectors, ray_origin)?;
    let mut center = [0i32; 3];
    for axis in 0..k {
        center[axis] = coords[axis].round() as i32;
    }
    let mut combos = vec![[0i32; 3]];
    for axis in 0..k {
        let mut next = Vec::with_capacity(combos.len() * (2 * cell_radius as usize + 1));
        for combo in combos {
            for delta in -cell_radius..=cell_radius {
                let mut cell = combo;
                cell[axis] = center[axis] + delta;
                next.push(cell);
            }
        }
        combos = next;
    }
    let mut out = Vec::with_capacity(combos.len());
    for cell in combos {
        let mut shift = [0.0f64; 3];
        for axis in 0..k {
            for component in 0..3 {
                shift[component] += cell[axis] as f64 * vectors[axis][component];
            }
        }
        out.push((cell, shift));
    }
    Some(out)
}

impl SupportSplatField {
    pub fn from_chart(chart: &SupportSplatChart) -> Result<Self, TangentRefusal> {
        chart.validate().map_err(TangentRefusal::InvalidConfig)?;
        let normals: Vec<[f64; 3]> = chart
            .normals
            .iter()
            .map(|normal| normalize(*normal).ok_or(TangentRefusal::DegenerateCloud))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            points: chart.points.clone(),
            normals,
            splat_radius: chart.splat_radius,
            clips: Vec::new(),
        })
    }

    pub fn from_chart_with_clips(
        chart: &SupportSplatChart,
        clips: Vec<SupportSplatClip>,
    ) -> Result<Self, TangentRefusal> {
        if !clips.is_empty() && clips.len() != chart.points.len() {
            return Err(TangentRefusal::InvalidConfig(
                "support splat clip count must match point count".into(),
            ));
        }
        for clip in &clips {
            if !clip.u_axis.iter().chain(&clip.v_axis).all(|value| value.is_finite())
                || !clip.u_min.is_finite()
                || !clip.u_max.is_finite()
                || !clip.v_min.is_finite()
                || !clip.v_max.is_finite()
                || clip.u_min > clip.u_max
                || clip.v_min > clip.v_max
            {
                return Err(TangentRefusal::InvalidConfig(
                    "support splat clip is invalid".into(),
                ));
            }
        }
        let mut field = Self::from_chart(chart)?;
        field.clips = clips;
        Ok(field)
    }

    pub fn raycast_hit(
        &self,
        ray_origin: [f64; 3],
        direction: [f64; 3],
    ) -> Option<(f64, [f64; 3])> {
        let clips = (!self.clips.is_empty()).then_some(self.clips.as_slice());
        let (index, depth) = support_splat_consensus_hit(
            &self.points,
            |index| self.normals.get(index).copied(),
            clips,
            self.splat_radius,
            ray_origin,
            direction,
        )?;
        Some((depth, self.normals[index]))
    }

    pub fn raycast(&self, ray_origin: [f64; 3], direction: [f64; 3]) -> Option<f64> {
        self.raycast_hit(ray_origin, direction).map(|(depth, _)| depth)
    }

    /// Infer the shortest independent translations that repeat every surface
    /// orientation of the observed chart. Uniform planes/floor samples do not
    /// qualify because support is checked per normal bin; unstructured charts
    /// return None instead of inventing a lattice.
    pub fn infer_lattice(&self) -> Option<SupportSplatLattice> {
        if self.points.len() < 64 || self.points.len() != self.normals.len() {
            return None;
        }
        let tolerance = 2.0 * self.splat_radius;
        if !tolerance.is_finite() || tolerance <= 0.0 {
            return None;
        }
        let tol_sq = tolerance * tolerance;
        let mut bins: std::collections::BTreeMap<[i8; 3], Vec<usize>> =
            std::collections::BTreeMap::new();
        for (index, normal) in self.normals.iter().enumerate() {
            let len = dot(*normal, *normal).sqrt();
            if len <= 1.0e-9 {
                continue;
            }
            let unit = [normal[0] / len, normal[1] / len, normal[2] / len];
            bins.entry(support_splat_normal_bin(unit)).or_default().push(index);
        }
        if bins.len() < 2 {
            return None;
        }
        let bin_size = tolerance.max(1.0e-9);
        let mut displacement_bins: std::collections::HashMap<(i64, i64, i64), ([f64; 3], usize)> =
            std::collections::HashMap::new();
        for list in bins.values() {
            let stride = (list.len() / 24).max(1);
            for &i in list.iter().step_by(stride).take(24) {
                let pi = self.points[i];
                for &j in list {
                    let delta = [
                        self.points[j][0] - pi[0],
                        self.points[j][1] - pi[1],
                        self.points[j][2] - pi[2],
                    ];
                    if dot(delta, delta) <= tol_sq {
                        continue;
                    }
                    let d = canonical_translation(delta);
                    let key = (
                        (d[0] / bin_size).round() as i64,
                        (d[1] / bin_size).round() as i64,
                        (d[2] / bin_size).round() as i64,
                    );
                    let entry = displacement_bins.entry(key).or_insert(([0.0; 3], 0));
                    entry.0[0] += d[0];
                    entry.0[1] += d[1];
                    entry.0[2] += d[2];
                    entry.1 += 1;
                }
            }
        }
        let mut samples: Vec<(usize, [i8; 3])> = Vec::new();
        for (key, list) in &bins {
            let stride = (list.len() / 12).max(1);
            for &index in list.iter().step_by(stride).take(12) {
                samples.push((index, *key));
            }
        }
        let mut candidates: Vec<([f64; 3], usize)> = displacement_bins
            .into_values()
            .filter(|(_, count)| *count >= 2)
            .map(|(sum, count)| {
                (
                    [
                        sum[0] / count as f64,
                        sum[1] / count as f64,
                        sum[2] / count as f64,
                    ],
                    count,
                )
            })
            .collect();
        candidates.sort_by(|a, b| {
            b.1.cmp(&a.1)
                .then_with(|| dot(a.0, a.0).total_cmp(&dot(b.0, b.0)))
        });
        candidates.truncate(48);
        let mut qualified: Vec<([f64; 3], f64)> = Vec::new();
        for (delta, _) in candidates {
            if !delta.iter().all(|value| value.is_finite()) {
                continue;
            }
            let mut bin_total: std::collections::BTreeMap<[i8; 3], (usize, usize)> =
                std::collections::BTreeMap::new();
            let mut exact_matches: Vec<[f64; 3]> = Vec::new();
            for &(index, key) in &samples {
                let point = self.points[index];
                let target = [
                    point[0] + delta[0],
                    point[1] + delta[1],
                    point[2] + delta[2],
                ];
                let normal = self.normals[index];
                let mut best_match: Option<(f64, [f64; 3])> = None;
                for (other, other_normal) in self.points.iter().zip(&self.normals) {
                    let offset = [
                        target[0] - other[0],
                        target[1] - other[1],
                        target[2] - other[2],
                    ];
                    let d2 = dot(offset, offset);
                    if d2 > tol_sq || dot(normal, *other_normal) < SUPPORT_SPLAT_LATTICE_NORMAL_DOT {
                        continue;
                    }
                    if best_match.is_none_or(|(best, _)| d2 < best) {
                        best_match = Some((
                            d2,
                            [other[0] - point[0], other[1] - point[1], other[2] - point[2]],
                        ));
                    }
                }
                let matched = best_match.is_some();
                if let Some((_, exact)) = best_match {
                    exact_matches.push(exact);
                }
                let entry = bin_total.entry(key).or_insert((0, 0));
                entry.1 += 1;
                if matched {
                    entry.0 += 1;
                }
            }
            if bin_total.len() < 2 {
                continue;
            }
            let min_support = bin_total
                .values()
                .map(|(matched, total)| *matched as f64 / (*total).max(1) as f64)
                .fold(f64::INFINITY, f64::min);
            if min_support >= SUPPORT_SPLAT_LATTICE_MIN_SUPPORT {
                let delta = if exact_matches.is_empty() {
                    delta
                } else {
                    let mut refined = [0.0f64; 3];
                    for axis in 0..3 {
                        let mut values: Vec<f64> = exact_matches.iter().map(|d| d[axis]).collect();
                        values.sort_by(f64::total_cmp);
                        refined[axis] = values[values.len() / 2];
                    }
                    refined
                };
                let delta = canonical_translation(delta);
                if dot(delta, delta).sqrt() <= tolerance {
                    continue;
                }
                qualified.push((delta, min_support));
            }
        }
        if qualified.is_empty() {
            return None;
        }
        qualified.sort_by(|a, b| {
            dot(a.0, a.0)
                .total_cmp(&dot(b.0, b.0))
                .then_with(|| b.1.total_cmp(&a.1))
        });
        let mut vectors: Vec<[f64; 3]> = Vec::new();
        let mut support = 1.0f64;
        for (candidate, candidate_support) in qualified {
            if !vectors.is_empty() {
                let mut residual = candidate;
                for vector in &vectors {
                    let denom = dot(*vector, *vector).max(1.0e-18);
                    let projection = dot(residual, *vector) / denom;
                    for axis in 0..3 {
                        residual[axis] -= projection * vector[axis];
                    }
                }
                if dot(residual, residual).sqrt() <= tolerance * 0.5 {
                    continue;
                }
            }
            vectors.push(candidate);
            support = support.min(candidate_support);
            if vectors.len() == 3 {
                break;
            }
        }
        if vectors.is_empty() {
            return None;
        }
        Some(SupportSplatLattice { vectors, support })
    }

    /// Stream coherent support cells around any player position from the
    /// inferred lattice. Non-zero cell coordinates are translated copies and
    /// are always labelled inferred; the identity cell stays observed.
    pub fn raycast_lattice_hit(
        &self,
        ray_origin: [f64; 3],
        direction: [f64; 3],
        lattice: &SupportSplatLattice,
        cell_radius: i32,
    ) -> Option<SupportSplatLatticeHit> {
        let query = support_lattice_query_shifts(&lattice.vectors, ray_origin, cell_radius)?;
        let mut best: Option<SupportSplatLatticeHit> = None;
        for (cell, shift) in query {
            let shifted_origin = [
                ray_origin[0] - shift[0],
                ray_origin[1] - shift[1],
                ray_origin[2] - shift[2],
            ];
            let Some((depth, normal)) = self.raycast_hit(shifted_origin, direction) else {
                continue;
            };
            let observed = cell == [0, 0, 0];
            let better = match best.as_ref() {
                None => true,
                Some(hit) => {
                    depth < hit.depth - 1.0e-9
                        || ((depth - hit.depth).abs() <= 1.0e-9 && observed && !hit.observed)
                }
            };
            if better {
                best = Some(SupportSplatLatticeHit {
                    depth,
                    normal,
                    cell,
                    observed,
                });
            }
        }
        best
    }

    /// Spread of support normals: sqrt(trace(covariance of unit normals)).
    /// A single planar support has ~0 spread; multi-surface 3D support is >0.
    pub fn normal_spread(&self) -> f64 {
        if self.normals.is_empty() {
            return 0.0;
        }
        let count = self.normals.len() as f64;
        let mut mean = [0.0f64; 3];
        for normal in &self.normals {
            for axis in 0..3 {
                mean[axis] += normal[axis] / count;
            }
        }
        let mut trace = 0.0f64;
        for normal in &self.normals {
            let delta = [
                normal[0] - mean[0],
                normal[1] - mean[1],
                normal[2] - mean[2],
            ];
            trace += dot(delta, delta) / count;
        }
        trace.max(0.0).sqrt()
    }

    /// Construct a field only when support normals are sufficiently diverse
    /// (`normal_spread >= min_normal_spread`); flat/degenerate planar support
    /// returns `Ok(None)` so callers refuse splat geometry and keep the flat
    /// persistence/plane path.
    pub fn from_chart_if_structured(
        chart: &SupportSplatChart,
        min_normal_spread: f64,
    ) -> Result<Option<Self>, TangentRefusal> {
        Self::from_chart_with_clips_if_structured(chart, Vec::new(), min_normal_spread)
    }

    pub fn from_chart_with_clips_if_structured(
        chart: &SupportSplatChart,
        clips: Vec<SupportSplatClip>,
        min_normal_spread: f64,
    ) -> Result<Option<Self>, TangentRefusal> {
        if !min_normal_spread.is_finite() || min_normal_spread < 0.0 {
            return Err(TangentRefusal::InvalidConfig(
                "min_normal_spread must be finite and non-negative".into(),
            ));
        }
        let field = Self::from_chart_with_clips(chart, clips)?;
        if field.normal_spread() < min_normal_spread {
            Ok(None)
        } else {
            Ok(Some(field))
        }
    }

    pub fn project_depth(
        &self,
        ray_origin: [f64; 3],
        directions: &[[f64; 3]],
    ) -> Vec<Option<f64>> {
        directions
            .iter()
            .map(|direction| self.raycast(ray_origin, *direction))
            .collect()
    }

    pub fn project_depth_lattice(
        &self,
        ray_origin: [f64; 3],
        directions: &[[f64; 3]],
        lattice: &SupportSplatLattice,
        cell_radius: i32,
    ) -> Vec<Option<SupportSplatLatticeHit>> {
        directions
            .iter()
            .map(|direction| self.raycast_lattice_hit(ray_origin, *direction, lattice, cell_radius))
            .collect()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SupportSplatBiomeHit {
    pub depth: f64,
    pub normal: [f64; 3],
    pub cell: [i32; 3],
    pub theme: usize,
    pub observed: bool,
}

/// Stream heterogeneous biome theme cells around any player position. Each
/// theme field is a local cell chart; `theme_at` selects the contact-order
/// theme for every lattice cell and translated cells stay labelled inferred.
pub fn raycast_support_biome_hit(
    themes: &[SupportSplatField],
    lattice: &SupportSplatLattice,
    theme_at: impl Fn([i32; 3]) -> usize,
    ray_origin: [f64; 3],
    direction: [f64; 3],
    cell_radius: i32,
) -> Option<SupportSplatBiomeHit> {
    if themes.is_empty() {
        return None;
    }
    let query = support_lattice_query_shifts(&lattice.vectors, ray_origin, cell_radius)?;
    let mut best: Option<SupportSplatBiomeHit> = None;
    for (cell, shift) in query {
        let theme = theme_at(cell);
        let Some(field) = themes.get(theme) else {
            continue;
        };
        let shifted_origin = [
            ray_origin[0] - shift[0],
            ray_origin[1] - shift[1],
            ray_origin[2] - shift[2],
        ];
        let Some((depth, normal)) = field.raycast_hit(shifted_origin, direction) else {
            continue;
        };
        let observed = cell == [0, 0, 0];
        let better = match best.as_ref() {
            None => true,
            Some(hit) => {
                depth < hit.depth - 1.0e-9
                    || ((depth - hit.depth).abs() <= 1.0e-9 && observed && !hit.observed)
            }
        };
        if better {
            best = Some(SupportSplatBiomeHit {
                depth,
                normal,
                cell,
                theme,
                observed,
            });
        }
    }
    best
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SupportSplatRaycastEvaluation {
    pub rays: usize,
    pub hits: usize,
    pub coverage: f64,
    pub candidate_depth_mae: f64,
    pub persistence_depth_mae: f64,
    pub shuffled_normal_depth_mae: f64,
    pub normal_agreement: f64,
    pub shuffled_normal_agreement: f64,
    pub edge_iou: f64,
    pub persistence_edge_iou: f64,
    pub improved_persistence: bool,
    pub improved_shuffled: bool,
    pub improved_normal: bool,
    pub improved_edges: bool,
}

/// Consume oriented contact support points (bounded tangent splats) as a
/// support-connected surface: cast depth-parameterized rays against each
/// support point's tangent plane, accepting only hits within `splat_radius`
/// of the observed point and choosing the nearest supported depth-consensus
/// cluster (at least three hits within one splat radius, median depth).
/// Normals are deterministically shifted by half the cloud as the
/// shuffled-normal control.
pub fn evaluate_support_splat_raycast(
    fit_points: &[[f64; 3]],
    fit_normals: &[[f64; 3]],
    splat_radius: f64,
    ray_origin: [f64; 3],
    directions: &[[f64; 3]],
    observed_depths: &[f64],
    baseline_depths: &[f64],
    observed_normals: &[[f64; 3]],
    grid: [usize; 2],
) -> Result<SupportSplatRaycastEvaluation, TangentRefusal> {
    if !splat_radius.is_finite() || splat_radius <= 0.0 {
        return Err(TangentRefusal::InvalidConfig(
            "splat radius must be finite and positive".into(),
        ));
    }
    if fit_points.len() != fit_normals.len() || fit_points.is_empty() {
        return Err(TangentRefusal::InvalidConfig(
            "splat fit points/normals mismatch or empty".into(),
        ));
    }
    if grid[0] == 0 || grid[1] == 0 || grid[0] * grid[1] != directions.len() {
        return Err(TangentRefusal::InvalidConfig("splat ray grid mismatch".into()));
    }
    if observed_depths.len() != directions.len()
        || baseline_depths.len() != directions.len()
        || observed_normals.len() != directions.len()
    {
        return Err(TangentRefusal::InvalidConfig("splat ray lengths mismatch".into()));
    }
    if fit_points
        .iter()
        .chain(fit_normals)
        .chain(directions)
        .chain(observed_normals)
        .any(|vector| vector.iter().any(|value| !value.is_finite()))
        || ray_origin.iter().any(|value| !value.is_finite())
        || observed_depths
            .iter()
            .chain(baseline_depths)
            .any(|value| !value.is_finite())
    {
        return Err(TangentRefusal::NonFiniteValue);
    }
    let normals_unit: Vec<Option<[f64; 3]>> = fit_normals
        .iter()
        .map(|normal| normalize(*normal))
        .collect();
    let shifted_normals: Vec<Option<[f64; 3]>> = (0..fit_points.len())
        .map(|index| {
            normals_unit[(index + fit_points.len() / 2) % fit_points.len()]
        })
        .collect();
    let mut hits = 0usize;
    let mut candidate_sq = 0.0f64;
    let mut persistence_sq = 0.0f64;
    let mut shuffled_sq = 0.0f64;
    let mut normal_sum = 0.0f64;
    let mut shuffled_normal_sum = 0.0f64;
    let mut candidate_map = baseline_depths.to_vec();
    let mut shuffled_map = baseline_depths.to_vec();
    for index in 0..directions.len() {
        let observed = observed_depths[index];
        if !observed.is_finite() || observed <= 0.05 {
            continue;
        }
        let direction = directions[index];
        if let Some((plane_index, depth)) = support_splat_consensus_hit(
            fit_points,
            |index| shifted_normals[index],
            None,
            splat_radius,
            ray_origin,
            direction,
        ) {
            shuffled_map[index] = depth;
            let diff = depth - observed;
            shuffled_sq += diff * diff;
            if let Some(normal) = shifted_normals[plane_index] {
                let obs = observed_normals[index];
                let obs_len = dot(obs, obs).sqrt();
                if obs_len > 1.0e-9 {
                    shuffled_normal_sum += dot(normal, [obs[0] / obs_len, obs[1] / obs_len, obs[2] / obs_len]).abs();
                }
            }
        } else {
            let diff = baseline_depths[index] - observed;
            shuffled_sq += diff * diff;
        }
        if let Some((plane_index, depth)) = support_splat_consensus_hit(
            fit_points,
            |index| normals_unit[index],
            None,
            splat_radius,
            ray_origin,
            direction,
        ) {
            hits += 1;
            candidate_map[index] = depth;
            let diff = depth - observed;
            candidate_sq += diff * diff;
            let base_diff = baseline_depths[index] - observed;
            persistence_sq += base_diff * base_diff;
            if let Some(normal) = normals_unit[plane_index] {
                let obs = observed_normals[index];
                let obs_len = dot(obs, obs).sqrt();
                if obs_len > 1.0e-9 {
                    normal_sum += dot(normal, [obs[0] / obs_len, obs[1] / obs_len, obs[2] / obs_len]).abs();
                }
            }
        }
    }
    if hits == 0 {
        return Err(TangentRefusal::EmptyHoldout);
    }
    let count = hits as f64;
    let candidate_depth_mae = (candidate_sq / count).sqrt();
    let persistence_depth_mae = (persistence_sq / count).sqrt();
    let shuffled_normal_depth_mae = (shuffled_sq / directions.len().max(1) as f64).sqrt();
    let normal_agreement = normal_sum / count;
    let shuffled_normal_agreement = shuffled_normal_sum / directions.len().max(1) as f64;
    let edge_iou = depth_edge_iou(&candidate_map, observed_depths, grid);
    let persistence_edge_iou = depth_edge_iou(baseline_depths, observed_depths, grid);
    let _ = shuffled_map;
    Ok(SupportSplatRaycastEvaluation {
        rays: directions.len(),
        hits,
        coverage: hits as f64 / directions.len() as f64,
        candidate_depth_mae,
        persistence_depth_mae,
        shuffled_normal_depth_mae,
        normal_agreement,
        shuffled_normal_agreement,
        edge_iou,
        persistence_edge_iou,
        improved_persistence: candidate_depth_mae + 1.0e-9 < persistence_depth_mae,
        improved_shuffled: candidate_depth_mae + 1.0e-9 < shuffled_normal_depth_mae,
        improved_normal: normal_agreement > shuffled_normal_agreement + 1.0e-6,
        improved_edges: edge_iou > persistence_edge_iou + 1.0e-6,
    })
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SupportPlaneRaycastEvaluation {
    pub rays: usize,
    pub hits: usize,
    pub coverage: f64,
    pub candidate_depth_mae: f64,
    pub persistence_depth_mae: f64,
    pub shuffled_plane_depth_mae: f64,
    pub normal_agreement: f64,
    pub shuffled_normal_agreement: f64,
    pub edge_iou: f64,
    pub persistence_edge_iou: f64,
    pub improved_persistence: bool,
    pub improved_shuffled: bool,
    pub improved_normal: bool,
    pub improved_edges: bool,
}

fn ray_plane_depth(origin: [f64; 3], direction: [f64; 3], plane: &SupportPlane) -> Option<f64> {
    let denom = dot(plane.normal, direction);
    if denom.abs() <= 1.0e-9 {
        return None;
    }
    let t = (plane.offset - dot(plane.normal, origin)) / denom;
    (t.is_finite() && t > 0.05).then_some(t)
}

fn nearest_plane_hit(
    origin: [f64; 3],
    direction: [f64; 3],
    planes: &[SupportPlane],
) -> Option<(usize, f64)> {
    let mut best: Option<(usize, f64)> = None;
    for (index, plane) in planes.iter().enumerate() {
        if let Some(t) = ray_plane_depth(origin, direction, plane) {
            if plane.support_radius > 0.0 {
                let hit = [
                    origin[0] + t * direction[0],
                    origin[1] + t * direction[1],
                    origin[2] + t * direction[2],
                ];
                let delta = [
                    hit[0] - plane.origin[0],
                    hit[1] - plane.origin[1],
                    hit[2] - plane.origin[2],
                ];
                if dot(delta, delta) > plane.support_radius * plane.support_radius {
                    continue;
                }
            }
            if best.is_none_or(|(_, best_t)| t < best_t) {
                best = Some((index, t));
            }
        }
    }
    best
}

fn depth_edge_iou(predicted: &[f64], observed: &[f64], grid: [usize; 2]) -> f64 {
    let width = grid[0];
    let height = grid[1];
    let edge = |a: f64, b: f64| -> bool {
        let low = a.min(b).max(1.0e-6);
        (a - b).abs() / low > 0.1
    };
    let mut intersection = 0usize;
    let mut union = 0usize;
    for y in 0..height {
        for x in 0..width {
            let index = y * width + x;
            let mut neighbors = Vec::with_capacity(2);
            if x + 1 < width {
                neighbors.push(y * width + x + 1);
            }
            if y + 1 < height {
                neighbors.push((y + 1) * width + x);
            }
            for neighbor in neighbors {
                let obs = edge(observed[index], observed[neighbor]);
                let pred = edge(predicted[index], predicted[neighbor]);
                if obs || pred {
                    union += 1;
                    if obs && pred {
                        intersection += 1;
                    }
                }
            }
        }
    }
    if union == 0 {
        1.0
    } else {
        intersection as f64 / union as f64
    }
}

/// Consume a support-plane chart as geometry: cast depth-parameterized rays
/// `p(t) = origin + t * direction` against the chart planes (nearest positive
/// hit) and score held-out axial depths, normals and depth-edge structure
/// against persistence depths (nearest fit view), a shuffled-normal plane
/// control and shuffled normal agreement.
pub fn evaluate_support_plane_raycast(
    chart: &SupportPlaneChart,
    ray_origin: [f64; 3],
    directions: &[[f64; 3]],
    observed_depths: &[f64],
    baseline_depths: &[f64],
    observed_normals: &[[f64; 3]],
    grid: [usize; 2],
) -> Result<SupportPlaneRaycastEvaluation, TangentRefusal> {
    chart.validate().map_err(TangentRefusal::InvalidConfig)?;
    if ray_origin.iter().any(|value| !value.is_finite()) {
        return Err(TangentRefusal::NonFiniteValue);
    }
    if grid[0] == 0 || grid[1] == 0 || grid[0] * grid[1] != directions.len() {
        return Err(TangentRefusal::InvalidConfig(
            "raycast grid does not match ray count".into(),
        ));
    }
    if observed_depths.len() != directions.len()
        || baseline_depths.len() != directions.len()
        || observed_normals.len() != directions.len()
    {
        return Err(TangentRefusal::InvalidConfig(
            "raycast input lengths mismatch".into(),
        ));
    }
    if directions.iter().chain(observed_normals).any(|vector| {
        vector.iter().any(|value| !value.is_finite())
    }) || observed_depths
        .iter()
        .chain(baseline_depths)
        .any(|value| !value.is_finite())
    {
        return Err(TangentRefusal::NonFiniteValue);
    }
    let shuffled_planes: Vec<SupportPlane> = chart
        .planes
        .iter()
        .enumerate()
        .map(|(index, plane)| {
            let normal = chart.planes[(index + chart.planes.len() / 2) % chart.planes.len()].normal;
            SupportPlane {
                origin: plane.origin,
                normal,
                offset: dot(normal, plane.origin),
                inliers: plane.inliers,
                support_radius: plane.support_radius,
            }
        })
        .collect();
    let mut hits = 0usize;
    let mut candidate_sq = 0.0f64;
    let mut persistence_sq = 0.0f64;
    let mut shuffled_sq = 0.0f64;
    let mut normal_total = 0.0f64;
    let mut shuffled_normal_total = 0.0f64;
    let mut candidate_map = baseline_depths.to_vec();
    let mut shuffled_map = baseline_depths.to_vec();
    for index in 0..directions.len() {
        let observed = observed_depths[index];
        if !observed.is_finite() || observed <= 0.05 {
            continue;
        }
        let baseline = baseline_depths[index];
        let shuffled_hit = nearest_plane_hit(ray_origin, directions[index], &shuffled_planes);
        if let Some((plane_index, depth)) = shuffled_hit {
            shuffled_map[index] = depth;
            let diff = depth - observed;
            shuffled_sq += diff * diff;
            let obs_normal = observed_normals[index];
            let obs_length = dot(obs_normal, obs_normal).sqrt();
            if obs_length > 1.0e-9 {
                let unit = [
                    obs_normal[0] / obs_length,
                    obs_normal[1] / obs_length,
                    obs_normal[2] / obs_length,
                ];
                shuffled_normal_total +=
                    dot(shuffled_planes[plane_index].normal, unit).abs();
            }
        } else {
            let diff = baseline - observed;
            shuffled_sq += diff * diff;
        }
        if let Some((plane_index, depth)) = nearest_plane_hit(ray_origin, directions[index], &chart.planes)
        {
            hits += 1;
            candidate_map[index] = depth;
            let diff = depth - observed;
            candidate_sq += diff * diff;
            let base_diff = baseline - observed;
            persistence_sq += base_diff * base_diff;
            let obs_normal = observed_normals[index];
            let obs_length = dot(obs_normal, obs_normal).sqrt();
            if obs_length > 1.0e-9 {
                let unit = [
                    obs_normal[0] / obs_length,
                    obs_normal[1] / obs_length,
                    obs_normal[2] / obs_length,
                ];
                normal_total += dot(chart.planes[plane_index].normal, unit).abs();
            }
        }
    }
    if hits == 0 {
        return Err(TangentRefusal::EmptyHoldout);
    }
    let count = hits as f64;
    let candidate_depth_mae = (candidate_sq / count).sqrt();
    let persistence_depth_mae = (persistence_sq / count).sqrt();
    let shuffled_plane_depth_mae = (shuffled_sq / directions.len().max(1) as f64).sqrt();
    let normal_agreement = normal_total / count;
    let shuffled_normal_agreement = shuffled_normal_total / directions.len().max(1) as f64;
    let candidate_depths: Vec<f64> = candidate_map;
    let observed_depths: Vec<f64> = observed_depths.to_vec();
    let baseline_depths: Vec<f64> = baseline_depths.to_vec();
    let edge_iou = depth_edge_iou(&candidate_depths, &observed_depths, grid);
    let persistence_edge_iou = depth_edge_iou(&baseline_depths, &observed_depths, grid);
    let _ = shuffled_map;
    Ok(SupportPlaneRaycastEvaluation {
        rays: directions.len(),
        hits,
        coverage: hits as f64 / directions.len() as f64,
        candidate_depth_mae,
        persistence_depth_mae,
        shuffled_plane_depth_mae,
        normal_agreement,
        shuffled_normal_agreement,
        edge_iou,
        persistence_edge_iou,
        improved_persistence: candidate_depth_mae + 1.0e-9 < persistence_depth_mae,
        improved_shuffled: candidate_depth_mae + 1.0e-9 < shuffled_plane_depth_mae,
        improved_normal: normal_agreement > shuffled_normal_agreement + 1.0e-6,
        improved_edges: edge_iou > persistence_edge_iou + 1.0e-6,
    })
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SupportPlaneHoldoutEvaluation {
    pub fit_points: usize,
    pub holdout_points: usize,
    pub tolerance: f64,
    pub planes: Vec<SupportPlane>,
    pub assigned_fit_points: usize,
    pub assigned_fit_fraction: f64,
    pub matched_points: usize,
    pub support_fraction: f64,
    pub candidate_plane_rms: f64,
    pub persistence_rms: f64,
    pub axis_plane_rms: f64,
    pub shuffled_region_normal_rms: f64,
    pub improved_persistence: bool,
    pub improved_axis_plane: bool,
    pub improved_shuffled_region: bool,
}

struct DeterministicRng {
    state: u64,
}

impl DeterministicRng {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn pick(&mut self, bound: usize) -> usize {
        (self.next() % bound.max(1) as u64) as usize
    }
}

fn orient_positive_vec(mut vector: [f64; 3]) -> [f64; 3] {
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

fn plane_from_points(points: &[[f64; 3]]) -> Option<([f64; 3], [f64; 3], f64)> {
    if points.len() < 3 {
        return None;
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
    let (eigenvalues, eigenvectors) = symmetric_eigen_3x3(covariance);
    if !eigenvalues[2].is_finite() || eigenvalues[2] <= 1.0e-16 {
        return None;
    }
    let normal = orient_positive_vec(normalize(eigenvectors[0])?);
    let offset = dot(normal, origin);
    Some((origin, normal, offset))
}

/// Extract deterministic support-plane regions from a fit point cloud. Planes
/// are found by seeded RANSAC over at most `sample_cap` strided remaining
/// points per iteration, refit by PCA on all inliers, and assigned in
/// deterministic extraction order; every point receives at most one plane id
/// (`-1` when no plane supports it).
pub fn extract_support_planes(
    fit_points: &[[f64; 3]],
    tolerance: f64,
    max_planes: usize,
    min_inliers: usize,
    iterations: usize,
    sample_cap: usize,
) -> Result<(Vec<SupportPlane>, Vec<i32>), TangentRefusal> {
    if !tolerance.is_finite() || tolerance <= 0.0 {
        return Err(TangentRefusal::InvalidConfig(
            "support plane tolerance must be finite and positive".into(),
        ));
    }
    if max_planes == 0 || min_inliers < 3 || iterations == 0 || sample_cap < 3 {
        return Err(TangentRefusal::InvalidConfig(
            "support plane extraction needs positive planes/iterations and >=3 inliers/sample".into(),
        ));
    }
    if fit_points.iter().any(|point| point.iter().any(|value| !value.is_finite())) {
        return Err(TangentRefusal::NonFiniteValue);
    }
    if fit_points.len() < min_inliers {
        return Err(TangentRefusal::TooFewPoints {
            count: fit_points.len(),
            required: min_inliers,
        });
    }
    let mut remaining: Vec<usize> = (0..fit_points.len()).collect();
    let mut assignments = vec![-1i32; fit_points.len()];
    let mut planes: Vec<SupportPlane> = Vec::new();
    let mut rng = DeterministicRng::new(0xE3B0_2026_1220_0001);
    for _ in 0..max_planes {
        if remaining.len() < min_inliers {
            break;
        }
        let step = (remaining.len() / sample_cap).max(1);
        let subset: Vec<usize> = remaining.iter().copied().step_by(step).take(sample_cap).collect();
        if subset.len() < 3 {
            break;
        }
        let mut best: Option<([f64; 3], f64, usize)> = None;
        for _ in 0..iterations {
            let i0 = subset[rng.pick(subset.len())];
            let i1 = subset[rng.pick(subset.len())];
            let i2 = subset[rng.pick(subset.len())];
            if i0 == i1 || i0 == i2 || i1 == i2 {
                continue;
            }
            let p0 = fit_points[i0];
            let p1 = fit_points[i1];
            let p2 = fit_points[i2];
            let candidate_normal = cross(
                [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]],
                [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]],
            );
            let Some(normal) = normalize(candidate_normal) else {
                continue;
            };
            let offset = dot(normal, p0);
            let mut count = 0usize;
            for &index in &subset {
                let point = fit_points[index];
                if (dot(normal, point) - offset).abs() <= tolerance {
                    count += 1;
                }
            }
            let better = match best {
                Some((_, _, best_count)) => count > best_count,
                None => true,
            };
            if better {
                best = Some((normal, offset, count));
            }
        }
        let Some((seed_normal, seed_offset, seed_count)) = best else {
            break;
        };
        if seed_count < min_inliers {
            break;
        }
        let seed_inliers: Vec<usize> = remaining
            .iter()
            .copied()
            .filter(|&index| {
                (dot(seed_normal, fit_points[index]) - seed_offset).abs() <= tolerance
            })
            .collect();
        if seed_inliers.len() < min_inliers {
            break;
        }
        let seed_points: Vec<[f64; 3]> = seed_inliers.iter().map(|&i| fit_points[i]).collect();
        let Some((origin, normal, offset)) = plane_from_points(&seed_points) else {
            break;
        };
        let inliers: Vec<usize> = remaining
            .iter()
            .copied()
            .filter(|&index| (dot(normal, fit_points[index]) - offset).abs() <= tolerance)
            .collect();
        if inliers.len() < min_inliers {
            break;
        }
        let plane_id = planes.len() as i32;
        for &index in &inliers {
            assignments[index] = plane_id;
        }
        let inlier_set: std::collections::BTreeSet<usize> = inliers.iter().copied().collect();
        remaining.retain(|index| !inlier_set.contains(index));
        let support_radius = inliers
            .iter()
            .map(|&index| {
                let point = fit_points[index];
                let delta = [
                    point[0] - origin[0],
                    point[1] - origin[1],
                    point[2] - origin[2],
                ];
                dot(delta, delta).sqrt()
            })
            .fold(0.0f64, f64::max);
        planes.push(SupportPlane {
            origin,
            normal,
            offset,
            inliers: inliers.len(),
            support_radius,
        });
    }
    Ok((planes, assignments))
}

/// Evaluate contact-conditioned support-plane transfer: extract planar regions
/// from observed fit points, associate each held-out point with the plane
/// assigned to its nearest observed fit point, and compare the candidate plane
/// residual with nearest-fit-point persistence, the best world-axis plane
/// through the plane origin, and a deterministically shuffled region normal.
pub fn evaluate_support_plane_transfer(
    fit_points: &[[f64; 3]],
    holdout_points: &[[f64; 3]],
    tolerance: f64,
    max_planes: usize,
    min_inliers: usize,
    iterations: usize,
    sample_cap: usize,
) -> Result<SupportPlaneHoldoutEvaluation, TangentRefusal> {
    if holdout_points.is_empty() {
        return Err(TangentRefusal::EmptyHoldout);
    }
    if holdout_points
        .iter()
        .any(|point| point.iter().any(|value| !value.is_finite()))
    {
        return Err(TangentRefusal::NonFiniteValue);
    }
    let (planes, assignments) = extract_support_planes(
        fit_points,
        tolerance,
        max_planes,
        min_inliers,
        iterations,
        sample_cap,
    )?;
    let assigned_fit_points = assignments.iter().filter(|&&id| id >= 0).count();
    let mut matched = 0usize;
    let mut candidate_sq = 0.0f64;
    let mut persistence_sq = 0.0f64;
    let mut axis_sq = 0.0f64;
    let mut shuffled_sq = 0.0f64;
    for &point in holdout_points {
        let mut best_index = 0usize;
        let mut best_distance_sq = f64::INFINITY;
        for (index, candidate) in fit_points.iter().enumerate() {
            let delta = [
                point[0] - candidate[0],
                point[1] - candidate[1],
                point[2] - candidate[2],
            ];
            let distance_sq = dot(delta, delta);
            if distance_sq < best_distance_sq {
                best_distance_sq = distance_sq;
                best_index = index;
            }
        }
        let plane_id = assignments[best_index];
        if plane_id < 0 {
            continue;
        }
        matched += 1;
        let plane = &planes[plane_id as usize];
        let delta = [
            point[0] - plane.origin[0],
            point[1] - plane.origin[1],
            point[2] - plane.origin[2],
        ];
        let plane_error = dot(delta, plane.normal);
        candidate_sq += plane_error * plane_error;
        persistence_sq += best_distance_sq;
        let axis = delta[0].abs().min(delta[1].abs()).min(delta[2].abs());
        axis_sq += axis * axis;
        let shuffled = &planes[(plane_id as usize + planes.len() / 2) % planes.len()];
        let shuffled_error = dot(delta, shuffled.normal);
        shuffled_sq += shuffled_error * shuffled_error;
    }
    if matched == 0 {
        return Err(TangentRefusal::EmptyHoldout);
    }
    let count = matched as f64;
    let candidate_plane_rms = (candidate_sq / count).sqrt();
    let persistence_rms = (persistence_sq / count).sqrt();
    let axis_plane_rms = (axis_sq / count).sqrt();
    let shuffled_region_normal_rms = (shuffled_sq / count).sqrt();
    Ok(SupportPlaneHoldoutEvaluation {
        fit_points: fit_points.len(),
        holdout_points: holdout_points.len(),
        tolerance,
        planes,
        assigned_fit_points,
        assigned_fit_fraction: assigned_fit_points as f64 / fit_points.len() as f64,
        matched_points: matched,
        support_fraction: matched as f64 / holdout_points.len() as f64,
        candidate_plane_rms,
        persistence_rms,
        axis_plane_rms,
        shuffled_region_normal_rms,
        improved_persistence: candidate_plane_rms + 1.0e-12 < persistence_rms,
        improved_axis_plane: candidate_plane_rms + 1.0e-12 < axis_plane_rms,
        improved_shuffled_region: candidate_plane_rms + 1.0e-12 < shuffled_region_normal_rms,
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

    #[test]
    fn support_plane_transfer_recovers_regions_and_beats_controls() {
        let mut fit_points = Vec::new();
        for y in -3i32..=3 {
            for x in -3i32..=3 {
                let px = x as f64 * 0.2;
                let py = y as f64 * 0.2;
                fit_points.push([px, py, 1.5 + 0.5 * px - 0.25 * py]);
            }
        }
        for y in -3i32..=3 {
            for z in -3i32..=3 {
                fit_points.push([6.0, y as f64 * 0.2, 2.0 + z as f64 * 0.2]);
            }
        }
        let holdout = vec![
            [0.1, 0.1, 1.5 + 0.5 * 0.1 - 0.25 * 0.1],
            [-0.1, -0.1, 1.5 - 0.5 * 0.1 + 0.25 * 0.1],
        ];
        let evaluation = evaluate_support_plane_transfer(
            &fit_points,
            &holdout,
            0.01,
            4,
            12,
            128,
            1000,
        )
        .unwrap();
        assert!(evaluation.planes.len() >= 2, "{evaluation:?}");
        assert_eq!(evaluation.matched_points, 2);
        assert!(evaluation.support_fraction > 0.99);
        assert!(evaluation.candidate_plane_rms < 1.0e-9, "{evaluation:?}");
        assert!(evaluation.improved_persistence, "{evaluation:?}");
        assert!(evaluation.improved_axis_plane, "{evaluation:?}");
        assert!(evaluation.improved_shuffled_region, "{evaluation:?}");
        assert!(evaluate_support_plane_transfer(&fit_points, &holdout, 0.0, 4, 12, 64, 500).is_err());
        assert!(evaluate_support_plane_transfer(&fit_points, &[], 0.01, 4, 12, 64, 500).is_err());
        let chart = SupportPlaneChart {
            rank: 3,
            fit_views: 1,
            tolerance: 0.01,
            assigned_fit_fraction: evaluation.assigned_fit_fraction,
            planes: evaluation.planes.clone(),
        };
        chart.validate().unwrap();
        let mut tampered = chart.clone();
        tampered.planes[0].normal[0] = f64::NAN;
        assert!(tampered.validate().is_err());

        let ray_chart = SupportPlaneChart {
            rank: 3,
            fit_views: 1,
            tolerance: 0.01,
            assigned_fit_fraction: 1.0,
            planes: vec![
                SupportPlane {
                    origin: [0.0, 0.0, 2.0],
                    normal: [0.0, 0.0, 1.0],
                    offset: 2.0,
                    inliers: 20,
                    support_radius: 0.0,
                },
                SupportPlane {
                    origin: [5.0, 0.0, 0.0],
                    normal: [1.0, 0.0, 0.0],
                    offset: 5.0,
                    inliers: 20,
                    support_radius: 0.0,
                },
            ],
        };
        let directions = vec![[0.0, 0.0, 1.0]; 4];
        let evaluation = evaluate_support_plane_raycast(
            &ray_chart,
            [0.0, 0.0, 0.0],
            &directions,
            &[2.0; 4],
            &[3.0; 4],
            &[[0.0, 0.0, 1.0]; 4],
            [2, 2],
        )
        .unwrap();
        assert_eq!(evaluation.hits, 4);
        assert!(evaluation.coverage > 0.99);
        assert!(evaluation.candidate_depth_mae < 1.0e-9, "{evaluation:?}");
        assert!(evaluation.improved_persistence, "{evaluation:?}");
        assert!(evaluation.improved_shuffled, "{evaluation:?}");
        assert!(evaluation.improved_normal, "{evaluation:?}");
    }

    #[test]
    fn support_splat_raycast_recovers_bounded_tangent_support() {
        let mut points = Vec::new();
        let mut normals = Vec::new();
        for y in -2i32..=2 {
            for x in -2i32..=2 {
                points.push([x as f64 * 0.2, y as f64 * 0.2, 2.0]);
                normals.push([0.0, 0.0, 1.0]);
            }
        }
        for y in -3i32..=3 {
            for z in -3i32..=3 {
                points.push([5.0, y as f64 * 0.2, 2.0 + z as f64 * 0.2]);
                normals.push([1.0, 0.0, 0.0]);
            }
        }
        let evaluation = evaluate_support_splat_raycast(
            &points,
            &normals,
            0.25,
            [0.0, 0.0, 0.0],
            &[[0.0, 0.0, 1.0]; 4],
            &[2.0; 4],
            &[3.0; 4],
            &[[0.0, 0.0, 1.0]; 4],
            [2, 2],
        )
        .unwrap();
        assert!(evaluation.candidate_depth_mae < 1.0e-9, "{evaluation:?}");
        assert!(evaluation.improved_persistence, "{evaluation:?}");
        assert!(evaluation.improved_shuffled, "{evaluation:?}");
        assert!(evaluation.improved_normal, "{evaluation:?}");
        // Visibility / occlusion: front wall occludes back wall; missing support refuses.
        let mut occ_points = Vec::new();
        let mut occ_normals = Vec::new();
        for y in -5i32..=5 {
            for x in -5i32..=5 {
                occ_points.push([x as f64 * 0.15, y as f64 * 0.15, 3.0]);
                occ_normals.push([0.0, 0.0, 1.0]);
                if x.abs() <= 1 && y.abs() <= 1 {
                    occ_points.push([x as f64 * 0.15, y as f64 * 0.15, 1.0]);
                    occ_normals.push([0.0, 0.0, 1.0]);
                }
            }
        }
        let occ_eval = evaluate_support_splat_raycast(
            &occ_points,
            &occ_normals,
            0.25,
            [0.0, 0.0, 0.0],
            &[[0.0, 0.0, 1.0], [0.5, 0.0, 1.0]],
            &[1.0, 3.0],
            &[4.0, 4.0],
            &[[0.0, 0.0, 1.0], [0.0, 0.0, 1.0]],
            [2, 1],
        )
        .unwrap();
        assert!(occ_eval.candidate_depth_mae < 1.0e-9, "{occ_eval:?}");
        assert!(
            evaluate_support_splat_raycast(
                &points,
                &normals,
                0.1,
                [0.0, 0.0, 0.0],
                &[[10.0, 10.0, 1.0]],
                &[2.0],
                &[3.0],
                &[[0.0, 0.0, 1.0]],
                [1, 1],
            )
            .is_err()
        );
        assert!(evaluate_support_splat_raycast(
            &points, &normals, 0.0, [0.0; 3], &[[0.0, 0.0, 1.0]], &[2.0], &[3.0],
            &[[0.0, 0.0, 1.0]], [1, 1]
        )
        .is_err());
    }
    #[test]
    fn support_splat_consensus_rejects_near_outlier_bias() {
        let mut points = Vec::new();
        let mut normals = Vec::new();
        for y in -2i32..=2 {
            for x in -2i32..=2 {
                points.push([x as f64 * 0.2, y as f64 * 0.2, 2.0]);
                normals.push([0.0, 0.0, 1.0]);
            }
        }
        // Two isolated noisy near-splats: below the three-hit consensus.
        points.push([0.0, 0.0, 1.85]);
        normals.push([0.0, 0.0, 1.0]);
        points.push([0.05, 0.0, 1.90]);
        normals.push([0.0, 0.0, 1.0]);
        let evaluation = evaluate_support_splat_raycast(
            &points,
            &normals,
            0.25,
            [0.0, 0.0, 0.0],
            &[[0.0, 0.0, 1.0]; 4],
            &[2.0; 4],
            &[3.0; 4],
            &[[0.0, 0.0, 1.0]; 4],
            [2, 2],
        )
        .unwrap();
        assert_eq!(evaluation.hits, 4, "{evaluation:?}");
        assert!(evaluation.candidate_depth_mae < 1.0e-9, "{evaluation:?}");
        let chart = SupportSplatChart {
            rank: 3,
            fit_views: 2,
            splat_radius: 0.25,
            points,
            normals,
        };
        let field = SupportSplatField::from_chart(&chart).unwrap();
        let (depth, normal) = field.raycast_hit([0.0; 3], [0.0, 0.0, 1.0]).unwrap();
        assert!((depth - 2.0).abs() < 1.0e-9, "{depth}");
        assert_eq!(normal, [0.0, 0.0, 1.0]);
    }

    #[test]
    fn support_splat_clips_reject_patch_overhang_and_keep_interior() {
        let mut points = Vec::new();
        let mut normals = Vec::new();
        for y in -2i32..=2 {
            for x in -2i32..=2 {
                points.push([x as f64 * 0.05, y as f64 * 0.05, 2.0]);
                normals.push([0.0, 0.0, 1.0]);
            }
        }
        let chart = SupportSplatChart {
            rank: 3,
            fit_views: 2,
            splat_radius: 0.2,
            points: points.clone(),
            normals,
        };
        let half = 0.1;
        let clips: Vec<SupportSplatClip> = points
            .iter()
            .map(|point| SupportSplatClip {
                u_axis: [1.0, 0.0, 0.0],
                v_axis: [0.0, 1.0, 0.0],
                u_min: -half - point[0],
                u_max: half - point[0],
                v_min: -half - point[1],
                v_max: half - point[1],
            })
            .collect();
        let unclipped = SupportSplatField::from_chart(&chart).unwrap();
        let clipped = SupportSplatField::from_chart_with_clips(&chart, clips).unwrap();
        let interior = unclipped.raycast_hit([0.0; 3], [0.0, 0.0, 1.0]);
        let clipped_interior = clipped.raycast_hit([0.0; 3], [0.0, 0.0, 1.0]);
        assert!((interior.unwrap().0 - 2.0).abs() < 1.0e-9);
        assert!((clipped_interior.unwrap().0 - 2.0).abs() < 1.0e-9);
        assert!(unclipped
            .raycast_hit([0.15, 0.0, 0.0], [0.0, 0.0, 1.0])
            .is_some());
        assert!(clipped
            .raycast_hit([0.15, 0.0, 0.0], [0.0, 0.0, 1.0])
            .is_none());
    }

    #[test]
    fn support_splat_consensus_preserves_occlusion_order() {
        let mut points = Vec::new();
        let mut normals = Vec::new();
        for y in -1i32..=1 {
            for x in -1i32..=1 {
                points.push([x as f64 * 0.1, y as f64 * 0.1, 1.0]);
                normals.push([0.0, 0.0, 1.0]);
            }
        }
        for y in -10i32..=10 {
            for x in -10i32..=10 {
                points.push([x as f64 * 0.1, y as f64 * 0.1, 3.0]);
                normals.push([0.0, 0.0, 1.0]);
            }
        }
        let evaluation = evaluate_support_splat_raycast(
            &points,
            &normals,
            0.15,
            [0.0, 0.0, 0.0],
            &[[0.0, 0.0, 1.0], [0.3, 0.0, 1.0]],
            &[1.0, 3.0],
            &[4.0, 4.0],
            &[[0.0, 0.0, 1.0], [0.0, 0.0, 1.0]],
            [2, 1],
        )
        .unwrap();
        assert_eq!(evaluation.hits, 2, "{evaluation:?}");
        assert!(evaluation.candidate_depth_mae < 1.0e-9, "{evaluation:?}");
    }

    #[test]
    fn support_splat_lattice_streams_remote_cells_and_labels_inferred() {
        let mut points = Vec::new();
        let mut normals = Vec::new();
        for iy in -2i32..=2 {
            for ix in -2i32..=2 {
                points.push([ix as f64 * 0.1, iy as f64 * 0.1, 2.0]);
                normals.push([0.0, 0.0, 1.0]);
            }
        }
        let chart = SupportSplatChart {
            rank: 3,
            fit_views: 1,
            splat_radius: 0.15,
            points,
            normals,
        };
        let field = SupportSplatField::from_chart(&chart).unwrap();
        let lattice = SupportSplatLattice {
            vectors: vec![[0.0, 0.0, 4.0]],
            support: 0.5,
        };
        let origin = field
            .raycast_lattice_hit([0.0, 0.0, 1.0], [0.0, 0.0, 1.0], &lattice, 0)
            .unwrap();
        assert!((origin.depth - 1.0).abs() < 1.0e-9);
        assert_eq!(origin.cell, [0, 0, 0]);
        assert!(origin.observed);
        let remote = field
            .raycast_lattice_hit([0.0, 0.0, 5.0], [0.0, 0.0, 1.0], &lattice, 1)
            .unwrap();
        assert!((remote.depth - 1.0).abs() < 1.0e-9);
        assert_eq!(remote.cell, [1, 0, 0]);
        assert!(!remote.observed);
    }

    #[test]
    fn support_splat_chart_scene_transform_preserves_geometry() {
        let chart = SupportSplatChart {
            rank: 3,
            fit_views: 2,
            splat_radius: 0.2,
            points: vec![[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            normals: vec![[0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        };
        let rotation = [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
        let moved = chart.transformed(0.5, rotation, [0.0, 0.0, 0.0]).unwrap();
        assert!((moved.splat_radius - 0.1).abs() < 1e-12);
        assert!((moved.points[0][0]).abs() < 1e-12);
        assert!((moved.points[0][1] - 0.5).abs() < 1e-12);
        assert!((moved.points[2][2] - 0.5).abs() < 1e-12);
        let field = SupportSplatField::from_chart(&moved).unwrap();
        let original = SupportSplatField::from_chart(&chart).unwrap();
        assert!((field.normal_spread() - original.normal_spread()).abs() < 1e-9);
        assert!(chart.transformed(0.0, rotation, [0.0; 3]).is_err());
    }

}
