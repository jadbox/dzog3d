//! Support segmentation and the generative invariants.
//!
//! The support is a set of surfels; a *distinction* is a boundary plane. The
//! segmentation repeats one operation on the field: cluster the normals (the
//! orientations the field carries), then peak the offsets along each mode
//! (the parallel planes the field carries). The occupancy of a plane is
//! decided by the observers' own measured depth: a ray that passes through
//! the plane to a deeper surface witnesses an opening; a ray that stops at
//! it witnesses a surface; a ray occluded before it is unknown, never an
//! opening.
//!
//! The invariants are scale-free: dihedral cosines and gravity alignments,
//! proportions in log-ratios, so a generated level can be compared to its
//! source without a magnitude.

use crate::field_program::FieldProgram;

#[derive(Clone, Debug, Default)]
pub struct Plane {
    pub normal: [f32; 3],
    pub offset: f32,
    pub support: u32,
    pub centre: [f32; 3],
    pub basis_u: [f32; 3],
    pub basis_v: [f32; 3],
    pub half_u: f32,
    pub half_v: f32,
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(a: [f32; 3]) -> [f32; 3] {
    let n = dot(a, a).sqrt().max(1e-9);
    [a[0] / n, a[1] / n, a[2] / n]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// A two-sided orientation: the field does not distinguish a plane from its
/// opposite, so every normal is carried to the same hemisphere.
fn canonical(normal: [f32; 3]) -> [f32; 3] {
    let lead = [normal[0], normal[1], normal[2]]
        .iter()
        .copied()
        .find(|value| value.abs() > 1e-6)
        .unwrap_or(1.0);
    if lead < 0.0 {
        [-normal[0], -normal[1], -normal[2]]
    } else {
        normal
    }
}

/// Segment the support into boundary planes. One operation: normal modes,
/// then offset peaks along each mode, then a plane fit per peak.
pub fn segment(surfels: &[([f32; 3], [f32; 3], u32)], cell: f32) -> Vec<Plane> {
    let cell = cell.max(1e-3);
    let mut planes = Vec::new();
    // Normal modes: a coarse weighted histogram on the canonical hemisphere.
    let mut modes: Vec<([f32; 3], f32, u32)> = Vec::new();
    for &(_, normal, agreement) in surfels {
        let n = canonical(unit(normal));
        let weight = (agreement.max(1)) as f32;
        match modes.iter_mut().find(|(m, _, _)| dot(*m, n) > 0.94) {
            Some((mode, mass, count)) => {
                *mode = unit([
                    mode[0] * *mass + n[0] * weight,
                    mode[1] * *mass + n[1] * weight,
                    mode[2] * *mass + n[2] * weight,
                ]);
                *mass += weight;
                *count += 1;
            }
            None => modes.push((n, weight, 1)),
        }
    }
    modes.sort_by(|a, b| b.1.total_cmp(&a.1));
    for (mode, _, _) in modes.iter().take(12) {
        let aligned: Vec<([f32; 3], u32)> = surfels
            .iter()
            .filter(|(_, normal, _)| dot(canonical(unit(*normal)), *mode) > 0.92)
            .map(|&(position, _, agreement)| (position, agreement))
            .collect();
        if aligned.len() < 32 {
            continue;
        }
        // Offset peaks: a weighted histogram along the mode, at the cell.
        let mut offsets: Vec<(f32, f32)> = Vec::new();
        for &(position, agreement) in &aligned {
            let s = dot(position, *mode);
            let weight = agreement.max(1) as f32;
            match offsets
                .iter_mut()
                .find(|(value, _)| (s - *value).abs() <= cell)
            {
                Some((value, mass)) => {
                    *value = (*value * *mass + s * weight) / (*mass + weight);
                    *mass += weight;
                }
                None => offsets.push((s, weight)),
            }
        }
        let peak_mass = offsets.iter().map(|(_, mass)| *mass).fold(0.0f32, f32::max);
        for (offset, mass) in offsets {
            if mass < 0.15 * peak_mass {
                continue;
            }
            let inliers: Vec<([f32; 3], u32)> = aligned
                .iter()
                .filter(|(position, _)| (dot(*position, *mode) - offset).abs() <= 1.5 * cell)
                .copied()
                .collect();
            if inliers.len() < 32 {
                continue;
            }
            let total: f32 = inliers.iter().map(|(_, a)| (*a).max(1) as f32).sum();
            let centre = inliers.iter().fold([0.0f32; 3], |sum, (position, a)| {
                let weight = (*a).max(1) as f32 / total;
                [
                    sum[0] + position[0] * weight,
                    sum[1] + position[1] * weight,
                    sum[2] + position[2] * weight,
                ]
            });
            let reference = if mode[2].abs() < 0.9 {
                [0.0, 0.0, 1.0]
            } else {
                [1.0, 0.0, 0.0]
            };
            let basis_u = unit(cross(*mode, reference));
            let basis_v = cross(*mode, basis_u);
            // Robust extents: the support's own 95th percentile, not an
            // outlier's reach. A plane covers the region its surfels witness.
            let mut u_values: Vec<f32> = Vec::with_capacity(inliers.len());
            let mut v_values: Vec<f32> = Vec::with_capacity(inliers.len());
            for (position, _) in &inliers {
                let rel = [
                    position[0] - centre[0],
                    position[1] - centre[1],
                    position[2] - centre[2],
                ];
                u_values.push(dot(rel, basis_u).abs());
                v_values.push(dot(rel, basis_v).abs());
            }
            u_values.sort_by(f32::total_cmp);
            v_values.sort_by(f32::total_cmp);
            let quantile = |values: &[f32]| values[(0.95 * (values.len() - 1) as f32) as usize];
            let half_u = quantile(&u_values);
            let half_v = quantile(&v_values);
            // Merge duplicates: the same distinction claimed twice (sub-degree
            // normal drift, sub-cell offset drift) is one plane.
            if planes.iter().any(|plane: &Plane| {
                dot(plane.normal, *mode) > 0.995 && (plane.offset - offset).abs() < 2.0 * cell
            }) {
                continue;
            }
            planes.push(Plane {
                normal: *mode,
                offset,
                support: inliers.len() as u32,
                centre,
                basis_u,
                basis_v,
                half_u,
                half_v,
            });
        }
    }
    planes.sort_by(|a, b| b.support.cmp(&a.support));
    planes.truncate(24);
    planes
}

/// One observer's measured depth, the witness for a plane's occupancy.
pub struct DepthView {
    pub position: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub fov_deg: f32,
    pub width: usize,
    pub height: usize,
    pub depth_width: usize,
    pub depth_height: usize,
    pub depth: Vec<f32>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Occupancy {
    pub solid: u32,
    pub open: u32,
    pub unknown: u32,
}

impl Occupancy {
    pub fn total(&self) -> u32 {
        self.solid + self.open + self.unknown
    }

    pub fn shares(&self) -> (f32, f32, f32) {
        let total = self.total().max(1) as f32;
        (
            self.solid as f32 / total,
            self.open as f32 / total,
            self.unknown as f32 / total,
        )
    }
}

/// The plane's occupancy from the observers' own depths. A ray that stops at
/// the plane is a surface; a ray that passes through it to a deeper surface
/// is an opening; a ray occluded before it is unknown.
pub fn witness(plane: &Plane, views: &[DepthView], cell: f32) -> Occupancy {
    let mut occupancy = Occupancy::default();
    let tolerance = 3.0 * cell;
    let step = cell.max(1e-3);
    let nu = (plane.half_u / step).ceil().max(1.0) as usize;
    let nv = (plane.half_v / step).ceil().max(1.0) as usize;
    for iv in 0..=nv {
        for iu in 0..=nu {
            let u = -plane.half_u + 2.0 * plane.half_u * iu as f32 / nu as f32;
            let v = -plane.half_v + 2.0 * plane.half_v * iv as f32 / nv as f32;
            let point = [
                plane.centre[0] + plane.basis_u[0] * u + plane.basis_v[0] * v,
                plane.centre[1] + plane.basis_u[1] * u + plane.basis_v[1] * v,
                plane.centre[2] + plane.basis_u[2] * u + plane.basis_v[2] * v,
            ];
            let mut saw_solid = false;
            let mut saw_open = false;
            let mut saw_unknown = false;
            for view in views {
                let (forward, right, up) = basis(view.yaw, view.pitch);
                let rel = [
                    point[0] - view.position[0],
                    point[1] - view.position[1],
                    point[2] - view.position[2],
                ];
                let vz = dot(rel, forward);
                if vz <= 0.05 {
                    continue;
                }
                let fx =
                    (view.height as f32 * 0.5) / (0.5 * view.fov_deg.to_radians()).tan().max(1e-6);
                let cx = view.width as f32 * 0.5;
                let cy = view.height as f32 * 0.5;
                let sx = cx + fx * dot(rel, right) / vz;
                let sy = cy - fx * dot(rel, up) / vz;
                if sx < 0.0
                    || sy < 0.0
                    || sx >= view.width as f32 - 1.0
                    || sy >= view.height as f32 - 1.0
                {
                    continue;
                }
                let (dw, dh) = (view.depth_width, view.depth_height);
                if dw == 0 || dh == 0 || view.depth.len() != dw * dh {
                    continue;
                }
                let dx = ((sx * dw as f32 / view.width as f32) as usize).min(dw - 1);
                let dy = ((sy * dh as f32 / view.height as f32) as usize).min(dh - 1);
                let measured = view.depth[dy * dw + dx];
                if !(measured > 0.05) {
                    continue;
                }
                if measured > vz + tolerance {
                    saw_open = true;
                } else if measured >= vz - tolerance {
                    saw_solid = true;
                } else {
                    saw_unknown = true;
                }
            }
            if saw_solid {
                occupancy.solid += 1;
            } else if saw_open {
                occupancy.open += 1;
            } else if saw_unknown || views.is_empty() {
                occupancy.unknown += 1;
            }
        }
    }
    occupancy
}

fn basis(yaw: f32, pitch: f32) -> ([f32; 3], [f32; 3], [f32; 3]) {
    let forward = [
        yaw.sin() * pitch.cos(),
        pitch.sin(),
        yaw.cos() * pitch.cos(),
    ];
    let right = unit(cross([0.0, 1.0, 0.0], forward));
    let up = cross(right, forward);
    (forward, right, up)
}

/// The scale-free relation signature: the distribution of dihedral cosines
/// between boundary planes. Two levels with the same grammar have the same
/// signature; a box and a corridor do not.
pub fn relation_signature(planes: &[Plane]) -> [f32; 9] {
    let mut histogram = [0.0f32; 9];
    let mut count = 0.0f32;
    for i in 0..planes.len() {
        for j in i + 1..planes.len() {
            let cosine = dot(planes[i].normal, planes[j].normal)
                .abs()
                .clamp(0.0, 1.0);
            let bin = ((cosine * 8.0).round() as usize).min(8);
            histogram[bin] += 1.0;
            count += 1.0;
        }
    }
    if count > 0.0 {
        for value in &mut histogram {
            *value /= count;
        }
    }
    histogram
}

/// The distribution of log-proportions of a region: form, not magnitude. The
/// horizontal pair is sorted, so a mirror of the same form has the same
/// signature: a symmetry is not novelty.
pub fn proportion_signature(extents: [f32; 3]) -> [f32; 3] {
    let height = extents[1].max(1e-3);
    let mut horizontal = [
        (extents[0] / height).max(1e-3).ln(),
        (extents[2] / height).max(1e-3).ln(),
    ];
    horizontal.sort_by(f32::total_cmp);
    [
        horizontal[0],
        horizontal[1],
        (horizontal[1] - horizontal[0]).abs(),
    ]
}

/// Wasserstein-1 distance between two normalized signatures.
pub fn signature_distance(a: &[f32], b: &[f32]) -> f32 {
    a.iter()
        .zip(b.iter())
        .map(|(x, y)| (x - y).abs())
        .sum::<f32>()
        / a.len().max(1) as f32
}

/// Planes of a field program, for comparing a generated level to its source.
pub fn program_planes(program: &FieldProgram) -> Vec<Plane> {
    let room = program.room;
    let centre = [
        0.5 * (room[0] + room[3]),
        0.5 * (room[1] + room[4]),
        0.5 * (room[2] + room[5]),
    ];
    program
        .planes
        .iter()
        .map(|plane| {
            let size = [
                plane.max[0] - plane.min[0],
                plane.max[1] - plane.min[1],
                plane.max[2] - plane.min[2],
            ];
            let thin = (0..3)
                .min_by(|a, b| size[*a].total_cmp(&size[*b]))
                .unwrap_or(1);
            let mid = 0.5 * (plane.min[thin] + plane.max[thin]);
            let mut normal = [0.0f32; 3];
            normal[thin] = if mid < centre[thin] { 1.0 } else { -1.0 };
            let offset = -dot(
                normal,
                [
                    0.5 * (plane.min[0] + plane.max[0]),
                    0.5 * (plane.min[1] + plane.max[1]),
                    0.5 * (plane.min[2] + plane.max[2]),
                ],
            );
            let reference = if thin == 2 {
                [1.0, 0.0, 0.0]
            } else {
                [0.0, 0.0, 1.0]
            };
            let basis_u = unit(cross(normal, reference));
            let basis_v = cross(normal, basis_u);
            let (u, v) =
                (0..3)
                    .filter(|axis| *axis != thin)
                    .fold((0usize, 1usize), |(u, v), axis| {
                        if u == thin { (axis, v) } else { (u, axis) }
                    });
            Plane {
                normal,
                offset,
                support: 1,
                centre: [
                    0.5 * (plane.min[0] + plane.max[0]),
                    0.5 * (plane.min[1] + plane.max[1]),
                    0.5 * (plane.min[2] + plane.max[2]),
                ],
                basis_u,
                basis_v,
                half_u: 0.5 * size[u].abs(),
                half_v: 0.5 * size[v].abs(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn box_support() -> Vec<([f32; 3], [f32; 3], u32)> {
        let mut points = Vec::new();
        let (hx, hy, hz) = (4.0f32, 3.0f32, 2.0f32);
        for i in 0..40 {
            for j in 0..30 {
                let u = -hx + 2.0 * hx * i as f32 / 39.0;
                let v = -hz + 2.0 * hz * j as f32 / 29.0;
                points.push(([u, -hy, v], [0.0, 1.0, 0.0], 2));
                points.push(([u, hy, v], [0.0, -1.0, 0.0], 2));
            }
        }
        for i in 0..30 {
            for j in 0..20 {
                let u = -hx + 2.0 * hx * i as f32 / 29.0;
                let v = -hy + 2.0 * hy * j as f32 / 19.0;
                points.push(([u, v, -hz], [0.0, 0.0, 1.0], 2));
            }
        }
        points
    }

    #[test]
    fn the_support_segments_into_its_boundary_planes() {
        let planes = segment(&box_support(), 0.1);
        assert!(planes.len() >= 3, "found {}", planes.len());
        // Gravity: the floor and ceiling are recovered.
        assert!(planes
            .iter()
            .any(|plane| plane.normal[1].abs() > 0.98 && (plane.offset.abs() - 3.0).abs() < 0.2));
    }

    #[test]
    fn a_free_space_witness_separates_solid_from_open() {
        // A wall at z = 4 with a hole on its left half; the observer sees the
        // wall and, through the hole, a surface at z = 8.
        let plane = Plane {
            normal: [0.0, 0.0, 1.0],
            offset: -4.0,
            support: 100,
            centre: [0.0, 0.0, 4.0],
            basis_u: [1.0, 0.0, 0.0],
            basis_v: [0.0, 1.0, 0.0],
            half_u: 1.0,
            half_v: 1.0,
        };
        let (dw, dh) = (64, 36);
        let mut depth = vec![0.0f32; dw * dh];
        // Left half (world x < 0) traverses to z = 8; right half stops at 4.
        for y in 0..dh {
            for x in 0..dw {
                let u = (x as f32 + 0.5) / dw as f32;
                depth[y * dw + x] = if u < 0.5 { 8.0 } else { 4.0 };
            }
        }
        let view = DepthView {
            position: [0.0, 0.0, 0.0],
            yaw: 0.0,
            pitch: 0.0,
            fov_deg: 90.0,
            width: 64,
            height: 36,
            depth_width: dw,
            depth_height: dh,
            depth,
        };
        let occupancy = witness(&plane, &[view], 0.1);
        let (solid, open, _unknown) = occupancy.shares();
        assert!(solid > 0.2, "solid {solid}");
        assert!(open > 0.2, "open {open}");
    }

    #[test]
    fn identical_levels_have_zero_relation_distance() {
        let program = crate::field_program::extract(&serde_json::json!({
            "room": { "min": [-4.0, 0.0, -2.0], "max": [4.0, 3.0, 2.0] },
            "camera": { "position": [0.0, 1.6, 0.0], "yaw": 0.0, "pitch": 0.0, "fov_deg": 90.0 },
            "panels": [
                { "min": [-4.0, 0.0, -2.0], "max": [4.0, 0.1, 2.0], "albedo": [0.2, 0.1, 0.05] },
                { "min": [3.9, 0.0, -2.0], "max": [4.0, 3.0, 2.0], "albedo": [0.5, 0.1, 0.1] }
            ]
        }))
        .expect("program");
        let planes = program_planes(&program);
        let signature = relation_signature(&planes);
        assert_eq!(signature_distance(&signature, &signature), 0.0);
        assert!(proportion_signature([8.0, 3.0, 4.0])[0] > 0.0);
    }
}

/// Boundary samples on the room box: each plane clipped to the box, its
/// polygon edges sampled. The support for the structural (Chamfer) distance.
pub fn boundary_samples(
    planes: &[Plane],
    min: [f32; 3],
    max: [f32; 3],
    step: f32,
) -> Vec<[f32; 3]> {
    let mut samples = Vec::new();
    let step = step.max(1e-3);
    for plane in planes {
        let polygon = plane_box_polygon(plane.normal, plane.offset, min, max);
        for index in 0..polygon.len() {
            let a = polygon[index];
            let b = polygon[(index + 1) % polygon.len()];
            let length =
                ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2)).sqrt();
            let steps = (length / step).ceil().max(1.0) as usize;
            for s in 0..=steps {
                let t = s as f32 / steps as f32;
                samples.push([
                    a[0] + (b[0] - a[0]) * t,
                    a[1] + (b[1] - a[1]) * t,
                    a[2] + (b[2] - a[2]) * t,
                ]);
            }
        }
    }
    samples
}

fn plane_box_polygon(normal: [f32; 3], offset: f32, min: [f32; 3], max: [f32; 3]) -> Vec<[f32; 3]> {
    let length = dot(normal, normal).sqrt();
    if length <= 1.0e-6 {
        return Vec::new();
    }
    let normal = [normal[0] / length, normal[1] / length, normal[2] / length];
    let offset = offset / length;
    let mut points: Vec<[f32; 3]> = Vec::new();
    for axis in 0..3 {
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        for i in 0..2 {
            for j in 0..2 {
                let mut a = [0.0f32; 3];
                let mut b = [0.0f32; 3];
                a[axis] = min[axis];
                b[axis] = max[axis];
                a[u] = if i == 0 { min[u] } else { max[u] };
                b[u] = a[u];
                a[v] = if j == 0 { min[v] } else { max[v] };
                b[v] = a[v];
                let da = dot(normal, a) + offset;
                let db = dot(normal, b) + offset;
                if da * db < 0.0 {
                    let t = da / (da - db);
                    points.push([
                        a[0] + (b[0] - a[0]) * t,
                        a[1] + (b[1] - a[1]) * t,
                        a[2] + (b[2] - a[2]) * t,
                    ]);
                }
            }
        }
    }
    if points.len() < 3 {
        return Vec::new();
    }
    let centre = points.iter().fold([0.0f32; 3], |sum, p| {
        [sum[0] + p[0], sum[1] + p[1], sum[2] + p[2]]
    });
    let centre = [
        centre[0] / points.len() as f32,
        centre[1] / points.len() as f32,
        centre[2] / points.len() as f32,
    ];
    let reference = if normal[2].abs() < 0.9 {
        [0.0, 0.0, 1.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let basis_u = unit(cross(normal, reference));
    let basis_v = cross(normal, basis_u);
    points.sort_by(|a, b| {
        let angle = |point: &[f32; 3]| {
            let rel = [
                point[0] - centre[0],
                point[1] - centre[1],
                point[2] - centre[2],
            ];
            (dot(rel, basis_v)).atan2(dot(rel, basis_u))
        };
        angle(a).total_cmp(&angle(b))
    });
    points
}

/// Chamfer distance between two boundary sample sets, quotiented by the
/// gravity-preserving symmetries (yaw rotations and the mirror), normalized by
/// the region height. A rotation of the same form is not novelty.
pub fn structural_distance(a: &[[f32; 3]], b: &[[f32; 3]], centre: [f32; 3], height: f32) -> f32 {
    if a.is_empty() || b.is_empty() {
        return f32::INFINITY;
    }
    let one_way = |from: &[[f32; 3]], to: &[[f32; 3]]| -> f32 {
        from.iter()
            .map(|p| {
                to.iter()
                    .map(|q| (p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2) + (p[2] - q[2]).powi(2))
                    .fold(f32::INFINITY, f32::min)
                    .sqrt()
            })
            .sum::<f32>()
            / from.len() as f32
    };
    let mirror: Vec<[f32; 3]> = b
        .iter()
        .map(|p| [2.0 * centre[0] - p[0], p[1], p[2]])
        .collect();
    let mut best = f32::INFINITY;
    for step in 0..24 {
        let angle = step as f32 * std::f32::consts::TAU / 24.0;
        let (sin, cos) = angle.sin_cos();
        let transform = |points: &[[f32; 3]]| -> Vec<[f32; 3]> {
            points
                .iter()
                .map(|p| {
                    let x = p[0] - centre[0];
                    let z = p[2] - centre[2];
                    [
                        centre[0] + cos * x - sin * z,
                        p[1],
                        centre[2] + sin * x + cos * z,
                    ]
                })
                .collect()
        };
        for source in [b, mirror.as_slice()] {
            let turned = transform(source);
            let distance = 0.5 * (one_way(a, &turned) + one_way(&turned, a));
            best = best.min(distance);
        }
    }
    best / height.max(1e-3)
}
