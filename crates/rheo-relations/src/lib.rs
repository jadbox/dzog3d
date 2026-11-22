//! Generic relation graph over structural planes.
//!
//! The graph names geometry, not game objects. Gravity comes from fit observer
//! poses; each plane is classified `Ground`/`Overhead`/`Vertical`/`Oblique`,
//! and pair relations are `Parallel`, `Orthogonal` and `Repetition`.
//! `Repetition` needs a run of at least three parallel planes with equal
//! spacing; two parallel planes alone are not a repetition. Every edge carries
//! confidence and provenance. Confidence is a ranking heuristic, not a
//! probability: support share times residual quality at the declared
//! measurement scale.
//!
//! Aperture, containment, connectivity and model selection are later slices.

use rheo_evidence::{Evidence, Primitive, Provenance, Split};
use serde::{Deserialize, Serialize};

/// Relation options.
#[derive(Clone, Copy, Debug)]
pub struct RelationOptions {
    /// Residual at which confidence halves; the evidence sampling resolution.
    pub residual_scale_m: f32,
    /// Cosine above which normals are parallel.
    pub parallel_cos: f32,
    /// Cosine below which normals are orthogonal.
    pub orthogonal_cos: f32,
    /// Allowed relative deviation between consecutive repetition gaps.
    pub repetition_tolerance: f32,
}

impl Default for RelationOptions {
    fn default() -> Self {
        Self {
            residual_scale_m: 0.03,
            parallel_cos: 0.98,
            orthogonal_cos: 0.2,
            repetition_tolerance: 0.05,
        }
    }
}

/// Geometric class of a plane relative to gravity.
///
/// `camera_side` says whether the observers are above or below a horizontal
/// plane; that is a measurement, not a second class. `ground` names the chosen
/// support plane among horizontal planes below the observers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaneClass {
    Horizontal,
    Vertical,
    Oblique,
}

/// One plane node.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlaneNode {
    pub id: usize,
    pub normal: [f32; 3],
    pub offset: f32,
    pub support: usize,
    pub residual: f32,
    pub class: PlaneClass,
    /// Mean signed camera distance along the normal; positive = cameras on
    /// the normal side.
    pub camera_side: f32,
    pub confidence: f32,
    pub provenance: Provenance,
}

/// Relation kind. Names are geometric, never per-game.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RelationKind {
    Parallel,
    Orthogonal,
    Repetition,
}

/// One relation edge.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Relation {
    pub a: usize,
    pub b: usize,
    pub kind: RelationKind,
    pub value: f32,
    pub confidence: f32,
    pub provenance: Provenance,
}

/// The relation graph.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RelationGraph {
    pub gravity: [f32; 3],
    pub ground: Option<usize>,
    pub nodes: Vec<PlaneNode>,
    pub relations: Vec<Relation>,
}

/// Build the relation graph from fit-only camera poses and fitted planes.
pub fn build(evidence: &Evidence, planes: &[Primitive]) -> RelationGraph {
    build_with(evidence, planes, RelationOptions::default())
}

/// Build with explicit measurement scale and angular thresholds.
pub fn build_with(
    evidence: &Evidence,
    planes: &[Primitive],
    options: RelationOptions,
) -> RelationGraph {
    let gravity = observer_gravity(evidence);
    let camera_centers: Vec<[f32; 3]> = evidence
        .cameras
        .iter()
        .filter(|camera| camera.split == Split::Fit)
        .map(|camera| camera.center)
        .collect();
    let max_support = planes
        .iter()
        .filter_map(|plane| match plane {
            Primitive::Plane { support, .. } => Some(*support),
            _ => None,
        })
        .max()
        .unwrap_or(0)
        .max(1);
    let nodes: Vec<PlaneNode> = planes
        .iter()
        .enumerate()
        .filter_map(|(id, primitive)| match primitive {
            Primitive::Plane {
                normal,
                offset,
                support,
                residual,
                provenance,
                ..
            } => {
                let camera_side = mean_side(*normal, *offset, &camera_centers);
                let alignment = dot(*normal, gravity).abs();
                let class = if alignment >= 0.85 {
                    PlaneClass::Horizontal
                } else if alignment <= 0.25 {
                    PlaneClass::Vertical
                } else {
                    PlaneClass::Oblique
                };
                let share = *support as f32 / max_support as f32;
                let quality =
                    options.residual_scale_m / (options.residual_scale_m + residual.max(0.0));
                Some(PlaneNode {
                    id,
                    normal: *normal,
                    offset: *offset,
                    support: *support,
                    residual: *residual,
                    class,
                    camera_side,
                    confidence: share * quality,
                    provenance: *provenance,
                })
            }
            _ => None,
        })
        .collect();
    // Ground is the best-supported horizontal plane with cameras above it.
    let ground = nodes
        .iter()
        .filter(|node| node.class == PlaneClass::Horizontal && node.camera_side > 0.0)
        .max_by_key(|node| node.support)
        .map(|node| node.id);
    let mut relations = Vec::new();
    for a in 0..nodes.len() {
        for b in (a + 1)..nodes.len() {
            let alignment = dot(nodes[a].normal, nodes[b].normal);
            let confidence = nodes[a].confidence.min(nodes[b].confidence);
            if alignment.abs() >= options.parallel_cos {
                relations.push(Relation {
                    a: nodes[a].id,
                    b: nodes[b].id,
                    kind: RelationKind::Parallel,
                    value: alignment.abs(),
                    confidence,
                    provenance: Provenance::Inferred,
                });
            } else if alignment.abs() <= options.orthogonal_cos {
                relations.push(Relation {
                    a: nodes[a].id,
                    b: nodes[b].id,
                    kind: RelationKind::Orthogonal,
                    value: alignment.abs(),
                    confidence,
                    provenance: Provenance::Inferred,
                });
            }
        }
    }
    relations.extend(repetition_runs(&nodes, options));
    RelationGraph {
        gravity,
        ground,
        nodes,
        relations,
    }
}

/// Runs of at least three parallel planes with equal consecutive spacing.
fn repetition_runs(nodes: &[PlaneNode], options: RelationOptions) -> Vec<Relation> {
    let mut relations = Vec::new();
    let mut grouped = vec![false; nodes.len()];
    for start in 0..nodes.len() {
        if grouped[start] {
            continue;
        }
        // The normal sign is canonical, so parallel planes share orientation.
        let mut group: Vec<usize> = (start..nodes.len())
            .filter(|&index| dot(nodes[index].normal, nodes[start].normal) >= options.parallel_cos)
            .collect();
        group.sort_by(|&left, &right| {
            nodes[left]
                .offset
                .partial_cmp(&nodes[right].offset)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        if group.len() < 3 {
            continue;
        }
        for index in &group {
            grouped[*index] = true;
        }
        let mut run_start = 0usize;
        while run_start + 2 < group.len() {
            let first = gap(nodes, group[run_start], group[run_start + 1]);
            let second = gap(nodes, group[run_start + 1], group[run_start + 2]);
            if !equal_spacing(first, second, options.repetition_tolerance) {
                run_start += 1;
                continue;
            }
            let mut run_end = run_start + 2;
            while run_end + 1 < group.len() {
                let previous = gap(nodes, group[run_end - 1], group[run_end]);
                let next = gap(nodes, group[run_end], group[run_end + 1]);
                if !equal_spacing(previous, next, options.repetition_tolerance) {
                    break;
                }
                run_end += 1;
            }
            for pair in group[run_start..=run_end].windows(2) {
                let spacing = gap(nodes, pair[0], pair[1]);
                relations.push(Relation {
                    a: nodes[pair[0]].id,
                    b: nodes[pair[1]].id,
                    kind: RelationKind::Repetition,
                    value: spacing,
                    confidence: nodes[pair[0]].confidence.min(nodes[pair[1]].confidence),
                    provenance: Provenance::Inferred,
                });
            }
            run_start = run_end;
        }
    }
    relations
}

fn gap(nodes: &[PlaneNode], a: usize, b: usize) -> f32 {
    (nodes[a].offset - nodes[b].offset).abs()
}

fn equal_spacing(previous: f32, next: f32, tolerance: f32) -> bool {
    let scale = previous.max(next);
    scale > 1.0e-4 && (previous - next).abs() <= tolerance * scale
}

fn mean_side(normal: [f32; 3], offset: f32, centers: &[[f32; 3]]) -> f32 {
    if centers.is_empty() {
        return 0.0;
    }
    centers
        .iter()
        .map(|center| dot(normal, *center) + offset)
        .sum::<f32>()
        / centers.len() as f32
}

/// Gravity from the mean up axis of fit observers, normalized.
pub fn observer_gravity(evidence: &Evidence) -> [f32; 3] {
    let mut sum = [0.0f32; 3];
    let mut count = 0usize;
    for camera in evidence
        .cameras
        .iter()
        .filter(|camera| camera.split == Split::Fit)
    {
        let [w, x, y, z] = camera.quaternion;
        // R^T * (0,1,0): the camera's up vector in world coordinates.
        let up = [
            2.0 * (x * y + w * z),
            1.0 - 2.0 * (x * x + z * z),
            2.0 * (y * z - w * x),
        ];
        for axis in 0..3 {
            sum[axis] += up[axis];
        }
        count += 1;
    }
    let length = (sum[0] * sum[0] + sum[1] * sum[1] + sum[2] * sum[2]).sqrt();
    if length > 1.0e-6 && count > 0 {
        [sum[0] / length, sum[1] / length, sum[2] / length]
    } else {
        [0.0, 1.0, 0.0]
    }
}

/// Ground-support control: the true fit against structureless points.
///
/// Coordinate-wise shuffling is not a valid null: it preserves axis-aligned
/// planes because their degenerate coordinate marginal is unchanged. The null
/// here replaces every point with a uniform draw in the observed bounding box,
/// preserving count and extent while destroying all structure. A support
/// relation that survives this is not evidence.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SupportControl {
    pub true_ground_support: usize,
    pub shuffled_ground_supports: Vec<usize>,
    pub max_shuffled: usize,
    pub ratio: f32,
    /// Axis with extent below the null's usable range; `ratio` is then not
    /// interpretable because the bounding-box null is degenerate.
    pub degenerate_axis: Option<usize>,
}

/// Run the support control over `shuffles` deterministic permutations.
pub fn support_control(
    evidence: &Evidence,
    plane_options: rheo_geometry::primitives::PlaneOptions,
    options: RelationOptions,
    shuffles: usize,
) -> SupportControl {
    let true_planes = rheo_geometry::primitives::fit_planes(evidence, plane_options);
    let true_graph = build_with(evidence, &true_planes, options);
    let true_ground_support = true_graph
        .ground
        .map(|index| true_graph.nodes[index].support)
        .unwrap_or(0);
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for point in &evidence.points {
        for axis in 0..3 {
            min[axis] = min[axis].min(point.xyz[axis]);
            max[axis] = max[axis].max(point.xyz[axis]);
        }
    }
    let usable_extent = plane_options.tolerance_m * 8.0;
    let degenerate_axis = (0..3).find(|&axis| max[axis] - min[axis] < usable_extent);
    let mut shuffled_ground_supports = Vec::new();
    for seed in 0..shuffles as u64 {
        let shuffled = randomize_points(evidence, 0x9e37_79b9_u64 ^ seed);
        let planes = rheo_geometry::primitives::fit_planes(&shuffled, plane_options);
        let graph = build_with(&shuffled, &planes, options);
        shuffled_ground_supports.push(
            graph
                .ground
                .map(|index| graph.nodes[index].support)
                .unwrap_or(0),
        );
    }
    let max_shuffled = shuffled_ground_supports.iter().copied().max().unwrap_or(0);
    let ratio = if max_shuffled > 0 {
        true_ground_support as f32 / max_shuffled as f32
    } else if true_ground_support > 0 {
        f32::INFINITY
    } else {
        0.0
    };
    SupportControl {
        true_ground_support,
        shuffled_ground_supports,
        max_shuffled,
        ratio,
        degenerate_axis,
    }
}

fn randomize_points(evidence: &Evidence, seed: u64) -> Evidence {
    let mut randomized = evidence.clone();
    if randomized.points.is_empty() {
        return randomized;
    }
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for point in &randomized.points {
        for axis in 0..3 {
            min[axis] = min[axis].min(point.xyz[axis]);
            max[axis] = max[axis].max(point.xyz[axis]);
        }
    }
    let mut state = seed;
    let mut unit = || {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        ((state >> 40) as f32) / ((1u64 << 24) as f32)
    };
    for point in &mut randomized.points {
        for axis in 0..3 {
            point.xyz[axis] = min[axis] + unit() * (max[axis] - min[axis]);
        }
        point.normal = None;
    }
    randomized
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[cfg(test)]
mod tests {
    use super::*;
    use rheo_evidence::{CameraPose, EvidencePoint, Gauge};

    fn evidence() -> Evidence {
        let mut evidence = Evidence::new(
            "test",
            "test",
            Gauge {
                scale_m_per_unit: 1.0,
                camera_height_m: 1.6,
            },
        );
        for index in 0..2 {
            evidence.cameras.push(CameraPose {
                name: format!("cam{index}"),
                split: if index == 0 {
                    Split::Fit
                } else {
                    Split::Holdout
                },
                center: [0.0, 1.6, index as f32],
                quaternion: [1.0, 0.0, 0.0, 0.0],
                covariance: None,
                provenance: Provenance::Observed,
            });
        }
        evidence.points.push(EvidencePoint {
            xyz: [0.0, 0.0, 2.0],
            rgb: [0; 3],
            covariance: None,
            observations: Vec::new(),
            reprojection_error: None,
            normal: None,
            provenance: Provenance::Observed,
        });
        evidence
    }

    fn plane(normal: [f32; 3], offset: f32, support: usize) -> Primitive {
        Primitive::Plane {
            normal,
            offset,
            support,
            residual: 0.02,
            covariance: None,
            provenance: Provenance::Inferred,
        }
    }

    #[test]
    fn ground_and_vertical_classes_are_geometric() {
        let evidence = evidence();
        let graph = build(
            &evidence,
            &[
                plane([0.0, 1.0, 0.0], 0.0, 500),
                plane([1.0, 0.0, 0.0], 2.0, 300),
            ],
        );
        assert_eq!(graph.ground, Some(0));
        assert_eq!(graph.nodes[0].class, PlaneClass::Horizontal);
        assert_eq!(graph.nodes[1].class, PlaneClass::Vertical);
        assert!(
            graph
                .relations
                .iter()
                .any(|relation| relation.kind == RelationKind::Orthogonal)
        );
        assert!(
            graph
                .relations
                .iter()
                .all(|relation| relation.a != relation.b)
        );
    }

    #[test]
    fn shuffled_points_lose_ground_support() {
        let mut evidence = evidence();
        let mut state = 11u64;
        for _ in 0..600 {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            let x = (state >> 33) as f32 / 1.0e9 * 8.0 - 4.0;
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            let z = (state >> 33) as f32 / 1.0e9 * 8.0;
            evidence.points.push(EvidencePoint {
                xyz: [x, 0.0, z],
                rgb: [0; 3],
                covariance: None,
                observations: Vec::new(),
                reprojection_error: None,
                normal: None,
                provenance: Provenance::Observed,
            });
        }
        for index in 0..50 {
            let x = index as f32 * 0.1;
            let z = index as f32 * 0.07;
            evidence.points.push(EvidencePoint {
                xyz: [x, 0.5 + index as f32 * 0.03, z],
                rgb: [0; 3],
                covariance: None,
                observations: Vec::new(),
                reprojection_error: None,
                normal: None,
                provenance: Provenance::Observed,
            });
        }
        let control = support_control(
            &evidence,
            rheo_geometry::primitives::PlaneOptions {
                max_planes: 4,
                tolerance_m: 0.05,
                min_support: 32,
                iterations: 400,
                ..Default::default()
            },
            RelationOptions::default(),
            3,
        );
        assert!(control.true_ground_support >= 600, "{control:?}");
        assert!(
            control.max_shuffled < control.true_ground_support,
            "{control:?}"
        );
        assert!(control.degenerate_axis.is_none(), "{control:?}");
        assert!(control.ratio > 2.0, "{control:?}");
    }

    #[test]
    fn repetition_needs_three_equal_gaps() {
        let evidence = evidence();
        let posts: Vec<Primitive> = [0.0f32, 2.0, 4.0]
            .iter()
            .map(|offset| plane([1.0, 0.0, 0.0], *offset, 200))
            .collect();
        let graph = build(&evidence, &posts);
        assert_eq!(
            graph
                .relations
                .iter()
                .filter(|relation| relation.kind == RelationKind::Repetition)
                .count(),
            2
        );
        let uneven: Vec<Primitive> = [0.0f32, 2.0, 5.0]
            .iter()
            .map(|offset| plane([1.0, 0.0, 0.0], *offset, 200))
            .collect();
        let graph = build(&evidence, &uneven);
        assert!(
            !graph
                .relations
                .iter()
                .any(|relation| relation.kind == RelationKind::Repetition)
        );
    }
}
