//! 2D–3D relation unification.
//!
//! A 2D line in the floor plane lifts to a vertical 3D plane. Under gravity
//! out of the floor, the same parallel/orthogonal/repetition grammar applies.
//! The lift is a lawful projection only for planes whose normal lies in the
//! floor; a tilted 3D plane has no lossless 2D image.

use rheo_evidence::Primitive;

use crate::{RelationKind, RelationOptions};

/// A line in the floor plane: `normal . (x, y) + offset = 0`.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Plane2 {
    pub normal: [f32; 2],
    pub offset: f32,
}

/// Lift a 2D line to a vertical 3D plane.
pub fn lift_2d(plane: Plane2) -> Primitive {
    Primitive::Plane {
        normal: [plane.normal[0], plane.normal[1], 0.0],
        offset: plane.offset,
        support: 0,
        residual: 0.0,
        covariance: None,
        provenance: rheo_evidence::Provenance::Inferred,
    }
}

/// 2D relation grammar, matching the 3D plane rules.
pub fn relations_2d(planes: &[Plane2], options: RelationOptions) -> Vec<(RelationKind, f32)> {
    let mut relations = Vec::new();
    for a in 0..planes.len() {
        for b in (a + 1)..planes.len() {
            let alignment = dot2(planes[a].normal, planes[b].normal);
            if alignment.abs() >= options.parallel_cos {
                relations.push((RelationKind::Parallel, alignment.abs()));
            } else if alignment.abs() <= options.orthogonal_cos {
                relations.push((RelationKind::Orthogonal, alignment.abs()));
            }
        }
    }
    // Repetition: runs of at least three parallel lines with equal spacing.
    let mut grouped = vec![false; planes.len()];
    for start in 0..planes.len() {
        if grouped[start] {
            continue;
        }
        let mut group: Vec<usize> = (start..planes.len())
            .filter(|&index| {
                dot2(planes[index].normal, planes[start].normal) >= options.parallel_cos
            })
            .collect();
        group.sort_by(|&left, &right| {
            planes[left]
                .offset
                .partial_cmp(&planes[right].offset)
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
            let first =
                (planes[group[run_start]].offset - planes[group[run_start + 1]].offset).abs();
            let second =
                (planes[group[run_start + 1]].offset - planes[group[run_start + 2]].offset).abs();
            if !equal(first, second, options.repetition_tolerance) {
                run_start += 1;
                continue;
            }
            let mut run_end = run_start + 2;
            while run_end + 1 < group.len() {
                let previous =
                    (planes[group[run_end - 1]].offset - planes[group[run_end]].offset).abs();
                let next =
                    (planes[group[run_end]].offset - planes[group[run_end + 1]].offset).abs();
                if !equal(previous, next, options.repetition_tolerance) {
                    break;
                }
                run_end += 1;
            }
            for pair in group[run_start..=run_end].windows(2) {
                relations.push((
                    RelationKind::Repetition,
                    (planes[pair[0]].offset - planes[pair[1]].offset).abs(),
                ));
            }
            run_start = run_end;
        }
    }
    relations
}

fn equal(a: f32, b: f32, tolerance: f32) -> bool {
    let scale = a.max(b);
    scale > 1.0e-4 && (a - b).abs() <= tolerance * scale
}

fn dot2(a: [f32; 2], b: [f32; 2]) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{RelationOptions, build_with};
    use rheo_evidence::{CameraPose, Evidence, Gauge, Provenance, Split};

    fn floor_plan() -> Vec<Plane2> {
        vec![
            Plane2 {
                normal: [0.0, 1.0],
                offset: 0.0,
            },
            Plane2 {
                normal: [0.0, 1.0],
                offset: -3.0,
            },
            Plane2 {
                normal: [1.0, 0.0],
                offset: 0.0,
            },
            Plane2 {
                normal: [1.0, 0.0],
                offset: -2.0,
            },
            Plane2 {
                normal: [1.0, 0.0],
                offset: -4.0,
            },
        ]
    }

    fn lifted_evidence() -> Evidence {
        let mut evidence = Evidence::new(
            "unify",
            "synthetic",
            Gauge {
                scale_m_per_unit: 1.0,
                camera_height_m: 1.6,
            },
        );
        // q = [sqrt(1/2), -sqrt(1/2), 0, 0] gives world up = +z.
        evidence.cameras.push(CameraPose {
            name: "top".into(),
            split: Split::Fit,
            center: [0.0, 0.0, 1.6],
            quaternion: [
                std::f32::consts::FRAC_1_SQRT_2,
                -std::f32::consts::FRAC_1_SQRT_2,
                0.0,
                0.0,
            ],
            covariance: None,
            provenance: Provenance::Observed,
        });
        evidence
    }

    #[test]
    fn a_floor_plan_and_its_lift_share_the_relation_grammar() {
        let lines = floor_plan();
        let mut two_d = relations_2d(&lines, RelationOptions::default());
        let lifted: Vec<Primitive> = lines.into_iter().map(lift_2d).collect();
        let graph = build_with(&lifted_evidence(), &lifted, RelationOptions::default());
        let mut three_d: Vec<(RelationKind, f32)> = graph
            .relations
            .iter()
            .map(|relation| (relation.kind, relation.value))
            .collect();
        let normalize = |relations: &mut Vec<(RelationKind, f32)>| {
            relations.sort_by(|left, right| {
                format!("{:?}{:.3}", left.0, left.1).cmp(&format!("{:?}{:.3}", right.0, right.1))
            });
            relations
                .iter()
                .map(|(kind, value)| (format!("{kind:?}"), (value * 1000.0).round() / 1000.0))
                .collect::<Vec<_>>()
        };
        assert_eq!(normalize(&mut two_d), normalize(&mut three_d));
        assert!(
            two_d
                .iter()
                .any(|(kind, _)| *kind == RelationKind::Repetition)
        );
        assert!(
            two_d
                .iter()
                .any(|(kind, _)| *kind == RelationKind::Orthogonal)
        );
    }

    #[test]
    fn a_tilted_plane_has_no_lossless_2d_image() {
        let lines = floor_plan();
        let mut lifted: Vec<Primitive> = lines.into_iter().map(lift_2d).collect();
        // A horizontal plane is outside the floor's vertical-wall family.
        lifted.push(Primitive::Plane {
            normal: [0.0, 0.0, 1.0],
            offset: -1.0,
            support: 0,
            residual: 0.0,
            covariance: None,
            provenance: Provenance::Inferred,
        });
        let graph = build_with(&lifted_evidence(), &lifted, RelationOptions::default());
        let horizontal = graph
            .nodes
            .iter()
            .filter(|node| node.class == crate::PlaneClass::Horizontal)
            .count();
        assert_eq!(horizontal, 1, "{graph:?}");
    }
}
