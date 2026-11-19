//! Bounding-volume hierarchy over observed triangles.
//!
//! The tree is built once from geometry and traversed by the CPU reference
//! adapter and the GPU level path. Nodes are flat and POD; leaves store a
//! contiguous range in `order`. No spatial hash is keyed by room or game type.

use crate::q2::LevelTriangle;

pub const BVH_LEAF_SIZE: usize = 4;
const MAX_STACK: usize = 64;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BvhNode {
    pub min: [f32; 3],
    pub max: [f32; 3],
    /// First index in `Bvh::order` for a leaf; child index for an interior node.
    pub first: u32,
    /// Right child index for an interior node; unused for a leaf.
    pub right: u32,
    /// Triangle count for a leaf; `0` for an interior node.
    pub count: u32,
}

#[derive(Clone, Debug, Default)]
pub struct Bvh {
    pub nodes: Vec<BvhNode>,
    pub order: Vec<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BvhHit {
    pub triangle: u32,
    pub t: f32,
    pub u: f32,
    pub v: f32,
}

impl Bvh {
    pub fn build(triangles: &[LevelTriangle]) -> Self {
        let bounds: Vec<([f32; 3], [f32; 3])> = triangles
            .iter()
            .map(|triangle| {
                let mut min = [f32::INFINITY; 3];
                let mut max = [f32::NEG_INFINITY; 3];
                for point in triangle.p {
                    for axis in 0..3 {
                        min[axis] = min[axis].min(point[axis]);
                        max[axis] = max[axis].max(point[axis]);
                    }
                }
                (min, max)
            })
            .collect();
        let mut order: Vec<u32> = (0..triangles.len() as u32).collect();
        let mut nodes = Vec::with_capacity(triangles.len().max(1) * 2);
        if triangles.is_empty() {
            nodes.push(BvhNode::default());
        } else {
            build_node(&bounds, &mut order, 0, triangles.len(), &mut nodes);
        }
        Self { nodes, order }
    }

    pub fn triangle_count(&self) -> usize {
        self.order.len()
    }

    pub fn hit(
        &self,
        triangles: &[LevelTriangle],
        origin: [f32; 3],
        dir: [f32; 3],
        tmax: f32,
    ) -> Option<BvhHit> {
        if self.nodes.is_empty() || triangles.is_empty() {
            return None;
        }
        let inv = [1.0 / dir[0], 1.0 / dir[1], 1.0 / dir[2]];
        let mut best = BvhHit {
            triangle: u32::MAX,
            t: tmax,
            u: 0.0,
            v: 0.0,
        };
        let mut stack = [0u32; MAX_STACK];
        let mut top = 0usize;
        stack[top] = 0;
        top += 1;
        while top > 0 {
            top -= 1;
            let index = stack[top] as usize;
            let node = self.nodes[index];
            if !slab(node.min, node.max, origin, inv, best.t) {
                continue;
            }
            if node.count > 0 {
                let start = node.first as usize;
                for &triangle_index in &self.order[start..start + node.count as usize] {
                    if let Some((t, u, v)) =
                        triangle_hit(triangles[triangle_index as usize], origin, dir, best.t)
                    {
                        best = BvhHit {
                            triangle: triangle_index,
                            t,
                            u,
                            v,
                        };
                    }
                }
            } else {
                if top + 2 > stack.len() {
                    break;
                }
                stack[top] = node.first;
                stack[top + 1] = node.right;
                top += 2;
            }
        }
        (best.triangle != u32::MAX).then_some(best)
    }

    pub fn any_hit(
        &self,
        triangles: &[LevelTriangle],
        origin: [f32; 3],
        dir: [f32; 3],
        tmax: f32,
    ) -> bool {
        if self.nodes.is_empty() || triangles.is_empty() {
            return false;
        }
        let inv = [1.0 / dir[0], 1.0 / dir[1], 1.0 / dir[2]];
        let mut stack = [0u32; MAX_STACK];
        let mut top = 0usize;
        stack[top] = 0;
        top += 1;
        while top > 0 {
            top -= 1;
            let index = stack[top] as usize;
            let node = self.nodes[index];
            if !slab(node.min, node.max, origin, inv, tmax) {
                continue;
            }
            if node.count > 0 {
                let start = node.first as usize;
                for &triangle_index in &self.order[start..start + node.count as usize] {
                    if triangle_hit(triangles[triangle_index as usize], origin, dir, tmax).is_some()
                    {
                        return true;
                    }
                }
            } else {
                if top + 2 > stack.len() {
                    return false;
                }
                stack[top] = node.first;
                stack[top + 1] = node.right;
                top += 2;
            }
        }
        false
    }
}

fn build_node(
    bounds: &[([f32; 3], [f32; 3])],
    order: &mut [u32],
    start: usize,
    end: usize,
    nodes: &mut Vec<BvhNode>,
) -> u32 {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    let mut centroid_min = [f32::INFINITY; 3];
    let mut centroid_max = [f32::NEG_INFINITY; 3];
    for index in start..end {
        let (tri_min, tri_max) = bounds[order[index] as usize];
        for axis in 0..3 {
            min[axis] = min[axis].min(tri_min[axis]);
            max[axis] = max[axis].max(tri_max[axis]);
            let centroid = 0.5 * (tri_min[axis] + tri_max[axis]);
            centroid_min[axis] = centroid_min[axis].min(centroid);
            centroid_max[axis] = centroid_max[axis].max(centroid);
        }
    }
    let node_index = nodes.len() as u32;
    nodes.push(BvhNode {
        min,
        max,
        first: start as u32,
        right: 0,
        count: (end - start) as u32,
    });
    let count = end - start;
    if count <= BVH_LEAF_SIZE {
        return node_index;
    }
    let axis = (0..3)
        .max_by(|&a, &b| {
            (centroid_max[a] - centroid_min[a])
                .partial_cmp(&(centroid_max[b] - centroid_min[b]))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .unwrap_or(0);
    if centroid_max[axis] - centroid_min[axis] <= 1.0e-6 {
        return node_index;
    }
    order[start..end].sort_unstable_by(|&a, &b| {
        let ca = 0.5 * (bounds[a as usize].0[axis] + bounds[a as usize].1[axis]);
        let cb = 0.5 * (bounds[b as usize].0[axis] + bounds[b as usize].1[axis]);
        ca.partial_cmp(&cb).unwrap_or(std::cmp::Ordering::Equal)
    });
    let middle = start + count / 2;
    let left = build_node(bounds, order, start, middle, nodes);
    let right = build_node(bounds, order, middle, end, nodes);
    nodes[node_index as usize] = BvhNode {
        min,
        max,
        first: left,
        right,
        count: 0,
    };
    let _ = right;
    node_index
}

fn slab(min: [f32; 3], max: [f32; 3], origin: [f32; 3], inv: [f32; 3], tmax: f32) -> bool {
    let mut near = 0.0f32;
    let mut far = tmax;
    for axis in 0..3 {
        let mut t0 = (min[axis] - origin[axis]) * inv[axis];
        let mut t1 = (max[axis] - origin[axis]) * inv[axis];
        if t0 > t1 {
            std::mem::swap(&mut t0, &mut t1);
        }
        near = near.max(t0);
        far = far.min(t1);
        if near > far {
            return false;
        }
    }
    true
}

pub fn triangle_hit(
    triangle: LevelTriangle,
    origin: [f32; 3],
    dir: [f32; 3],
    tmax: f32,
) -> Option<(f32, f32, f32)> {
    let edge1 = sub(triangle.p[1], triangle.p[0]);
    let edge2 = sub(triangle.p[2], triangle.p[0]);
    let pvec = cross(dir, edge2);
    let det = dot(edge1, pvec);
    if det.abs() < 1.0e-7 {
        return None;
    }
    let inv_det = 1.0 / det;
    let tvec = sub(origin, triangle.p[0]);
    let u = dot(tvec, pvec) * inv_det;
    if !(-1.0e-5..=1.00001).contains(&u) {
        return None;
    }
    let qvec = cross(tvec, edge1);
    let v = dot(dir, qvec) * inv_det;
    if v < -1.0e-5 || u + v > 1.00001 {
        return None;
    }
    let t = dot(edge2, qvec) * inv_det;
    (t > 1.0e-4 && t < tmax).then_some((t, u, v))
}

pub fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn triangle(p: [[f32; 3]; 3]) -> LevelTriangle {
        LevelTriangle {
            vertices: None,
            p,
            uv: [[0.0; 2]; 3],
            normal: [0.0, 0.0, 1.0],
            material: 0,
            face: 0,
            lightmap: None,
            page: 0,
        }
    }

    #[test]
    fn bvh_hits_and_misses_the_observed_triangle() {
        let triangles = vec![triangle([
            [-1.0, -1.0, 2.0],
            [1.0, -1.0, 2.0],
            [0.0, 1.0, 2.0],
        ])];
        let bvh = Bvh::build(&triangles);
        let hit = bvh
            .hit(&triangles, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 10.0)
            .expect("hit");
        assert!((hit.t - 2.0).abs() < 1.0e-5);
        assert!(bvh.any_hit(&triangles, [0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 10.0));
        assert!(!bvh.any_hit(&triangles, [0.0, 0.0, 0.0], [0.0, 1.0, 0.0], 10.0));
        assert!(
            bvh.hit(&triangles, [0.0, 0.0, 0.0], [0.0, 0.0, -1.0], 10.0)
                .is_none()
        );
    }

    #[test]
    fn bvh_splits_many_triangles() {
        let triangles: Vec<_> = (0..64)
            .map(|index| {
                let x = index as f32;
                triangle([[x, 0.0, 5.0], [x + 0.8, 0.0, 5.0], [x, 0.8, 5.0]])
            })
            .collect();
        let bvh = Bvh::build(&triangles);
        assert!(bvh.nodes.len() > 1);
        let hit = bvh
            .hit(&triangles, [32.1, 0.1, 0.0], [0.0, 0.0, 1.0], 10.0)
            .expect("hit");
        assert_eq!(hit.triangle, 32);
    }
}
