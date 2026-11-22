//! Generic relation graph over structural planes.
//!
//! The graph names relations, not game objects: gravity from observer poses,
//! support/ground, vertical boundaries, parallelism, orthogonality and spacing.
//! Every edge carries confidence and provenance. Aperture/connectivity and
//! model selection are later slices.

use rheo_evidence::{Evidence, Primitive, Provenance, Split};
use serde::{Deserialize, Serialize};

/// One plane node.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlaneNode {
    pub id: usize,
    pub normal: [f32; 3],
    pub offset: f32,
    pub support: usize,
    pub residual: f32,
    pub confidence: f32,
    pub provenance: Provenance,
}

/// Relation kind. Names are geometric, never per-game.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RelationKind {
    SupportGround,
    BoundaryVertical,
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
    let gravity = mean_camera_up(evidence);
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
            } => Some(PlaneNode {
                id,
                normal: *normal,
                offset: *offset,
                support: *support,
                residual: *residual,
                confidence: (*support as f32 / 1200.0).clamp(0.0, 1.0)
                    * (1.0 - (*residual / 0.1).clamp(0.0, 1.0)),
                provenance: *provenance,
            }),
            _ => None,
        })
        .collect();
    let camera_centers: Vec<[f32; 3]> = evidence
        .cameras
        .iter()
        .filter(|camera| camera.split == Split::Fit)
        .map(|camera| camera.center)
        .collect();
    let mut ground = None;
    let mut best_support = 0;
    for node in &nodes {
        let vertical = dot(node.normal, gravity).abs();
        if vertical < 0.85 {
            continue;
        }
        let mean_side = camera_centers
            .iter()
            .map(|center| dot(node.normal, *center) + node.offset)
            .sum::<f32>()
            / camera_centers.len().max(1) as f32;
        if mean_side < 0.0 {
            continue;
        }
        if node.support > best_support {
            best_support = node.support;
            ground = Some(node.id);
        }
    }
    let mut relations = Vec::new();
    if let Some(ground) = ground {
        relations.push(Relation {
            a: ground,
            b: ground,
            kind: RelationKind::SupportGround,
            value: nodes[ground].residual,
            confidence: nodes[ground].confidence,
            provenance: Provenance::Inferred,
        });
    }
    for a in 0..nodes.len() {
        let vertical_a = dot(nodes[a].normal, gravity).abs();
        for b in (a + 1)..nodes.len() {
            let vertical_b = dot(nodes[b].normal, gravity).abs();
            let alignment = dot(nodes[a].normal, nodes[b].normal).abs();
            if vertical_a < 0.4 && vertical_b < 0.4 {
                relations.push(Relation {
                    a,
                    b,
                    kind: RelationKind::BoundaryVertical,
                    value: alignment,
                    confidence: nodes[a].confidence.min(nodes[b].confidence),
                    provenance: Provenance::Inferred,
                });
            }
            if alignment > 0.98 {
                relations.push(Relation {
                    a,
                    b,
                    kind: RelationKind::Parallel,
                    value: alignment,
                    confidence: nodes[a].confidence.min(nodes[b].confidence),
                    provenance: Provenance::Inferred,
                });
                let spacing = (nodes[a].offset - nodes[b].offset).abs();
                if spacing > 1.0e-3 {
                    relations.push(Relation {
                        a,
                        b,
                        kind: RelationKind::Repetition,
                        value: spacing,
                        confidence: nodes[a].confidence.min(nodes[b].confidence) * 0.8,
                        provenance: Provenance::Inferred,
                    });
                }
            } else if alignment < 0.2 {
                relations.push(Relation {
                    a,
                    b,
                    kind: RelationKind::Orthogonal,
                    value: alignment,
                    confidence: nodes[a].confidence.min(nodes[b].confidence),
                    provenance: Provenance::Inferred,
                });
            }
        }
    }
    RelationGraph {
        gravity,
        ground,
        nodes,
        relations,
    }
}

fn mean_camera_up(evidence: &Evidence) -> [f32; 3] {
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
            provenance: Provenance::Observed,
        });
        evidence
    }

    #[test]
    fn ground_and_wall_relations_are_geometric() {
        let mut evidence = evidence();
        evidence.cameras.push(CameraPose {
            name: "holdout2".into(),
            split: Split::Holdout,
            center: [0.0, 1.6, 2.0],
            quaternion: [1.0, 0.0, 0.0, 0.0],
            covariance: None,
            provenance: Provenance::Observed,
        });
        let ground = Primitive::Plane {
            normal: [0.0, 1.0, 0.0],
            offset: 0.0,
            support: 500,
            residual: 0.01,
            covariance: None,
            provenance: Provenance::Observed,
        };
        let wall = Primitive::Plane {
            normal: [1.0, 0.0, 0.0],
            offset: 1.0,
            support: 300,
            residual: 0.02,
            covariance: None,
            provenance: Provenance::Inferred,
        };
        let wall2 = Primitive::Plane {
            normal: [1.0, 0.0, 0.0],
            offset: -1.0,
            support: 280,
            residual: 0.02,
            covariance: None,
            provenance: Provenance::Inferred,
        };
        let graph = build(&evidence, &[ground, wall, wall2]);
        assert_eq!(graph.ground, Some(0));
        assert!(
            graph
                .relations
                .iter()
                .any(|relation| relation.kind == RelationKind::BoundaryVertical)
        );
        assert!(
            graph
                .relations
                .iter()
                .any(|relation| relation.kind == RelationKind::Orthogonal)
        );
    }
}
