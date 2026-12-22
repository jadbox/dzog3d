//! First-arrival light time on the room support.
//!
//! The field is a scalar phase: the optical path from the pulse source to each
//! cell. Free space advances at one metre per metre; a dielectric advances at
//! `n` metres per metre; an opaque cell is not a path. The solve is a
//! twenty-six-neighbour Dijkstra over the room grid, so a front wraps around
//! an occluder and slows through glass instead of being a camera-depth ramp.
//!
//! This is a diagnostic support field, not a Maxwell solve. It carries the
//! first arrival only: no reflection, no caustic focus, no diffraction. The
//! steady image still comes from the renderer; this field decides when each
//! visible surface answers.

use rheo_dzog_render::room::RoomScene;

/// One scalar arrival field sampled at cell centres.
pub struct TofField {
    dims: [usize; 3],
    min: [f32; 3],
    cell: f32,
    time: Vec<f32>,
}

impl TofField {
    /// Optical path from the source to `p`, in metres. Trilinear in free
    /// space; near a boundary the occupied corners are dropped and the
    /// remaining free corners carry the interpolation. A surface reads the
    /// first light that can reach it, which is the minimum over its
    /// neighbourhood.
    pub fn sample(&self, p: [f32; 3]) -> f32 {
        let [nx, ny, nz] = self.dims;
        let gx = (p[0] - self.min[0]) / self.cell - 0.5;
        let gy = (p[1] - self.min[1]) / self.cell - 0.5;
        let gz = (p[2] - self.min[2]) / self.cell - 0.5;
        let cx = gx.floor() as isize;
        let cy = gy.floor() as isize;
        let cz = gz.floor() as isize;
        let fx = gx - cx as f32;
        let fy = gy - cy as f32;
        let fz = gz - cz as f32;
        let index = |x: isize, y: isize, z: isize| -> Option<usize> {
            if x < 0 || y < 0 || z < 0 || x >= nx as isize || y >= ny as isize || z >= nz as isize {
                None
            } else {
                Some(x as usize + nx * (y as usize + ny * z as usize))
            }
        };
        let mut sum = 0.0f32;
        let mut weight_sum = 0.0f32;
        for dz in 0..=1 {
            for dy in 0..=1 {
                for dx in 0..=1 {
                    let Some(j) = index(cx + dx, cy + dy, cz + dz) else {
                        continue;
                    };
                    let t = self.time[j];
                    if !t.is_finite() {
                        continue;
                    }
                    let w = (if dx == 0 { 1.0 - fx } else { fx })
                        * (if dy == 0 { 1.0 - fy } else { fy })
                        * (if dz == 0 { 1.0 - fz } else { fz });
                    sum += t * w;
                    weight_sum += w;
                }
            }
        }
        if weight_sum > 0.25 {
            return sum / weight_sum;
        }
        // The hit is inside a boundary: read the nearest free cells on either
        // side of it, expanding until the surface finds the field. A thick
        // panel can put the first free cell several cells away.
        let mut best = f32::INFINITY;
        for radius in 1..=6isize {
            for dz in -radius..=radius {
                for dy in -radius..=radius {
                    for dx in -radius..=radius {
                        if dx.abs() != radius && dy.abs() != radius && dz.abs() != radius {
                            continue;
                        }
                        if let Some(j) = index(cx + dx, cy + dy, cz + dz) {
                            best = best.min(self.time[j]);
                        }
                    }
                }
            }
            if best.is_finite() {
                break;
            }
        }
        best
    }

    #[allow(dead_code)]
    pub fn max_finite(&self) -> f32 {
        self.time
            .iter()
            .copied()
            .filter(|t| t.is_finite())
            .fold(0.0, f32::max)
    }
}

/// The first-arrival field for one room and one source.
pub fn solve(room: &RoomScene, source: [f32; 3], cell: f32) -> TofField {
    let span = [
        room.room_max[0] - room.room_min[0],
        room.room_max[1] - room.room_min[1],
        room.room_max[2] - room.room_min[2],
    ];
    let dims = [
        (span[0] / cell).ceil().max(2.0) as usize,
        (span[1] / cell).ceil().max(2.0) as usize,
        (span[2] / cell).ceil().max(2.0) as usize,
    ];
    let [nx, ny, nz] = dims;
    let count = nx * ny * nz;
    let mut solid = vec![false; count];
    let mut index_of_refraction = vec![1.0f32; count];
    let centre = |x: usize, y: usize, z: usize| -> [f32; 3] {
        [
            room.room_min[0] + (x as f32 + 0.5) * cell,
            room.room_min[1] + (y as f32 + 0.5) * cell,
            room.room_min[2] + (z as f32 + 0.5) * cell,
        ]
    };
    let range = |lo: [f32; 3], hi: [f32; 3]| -> ([usize; 3], [usize; 3]) {
        let mut a = [0usize; 3];
        let mut b = [0usize; 3];
        for axis in 0..3 {
            let first = ((lo[axis] - room.room_min[axis]) / cell).floor();
            let last = ((hi[axis] - room.room_min[axis]) / cell).ceil();
            a[axis] = first.max(0.0) as usize;
            b[axis] = (last.max(0.0) as usize).min(dims[axis] - 1);
        }
        (a, b)
    };

    for sphere in &room.spheres {
        let material = &sphere.material;
        // Bulbs are the source, not an obstacle.
        if material.emission > 0.5 {
            continue;
        }
        let glass = material.transmission > 0.5 && material.ior > 1.01;
        let radius = sphere.radius;
        let lo = [
            sphere.center[0] - radius,
            sphere.center[1] - radius,
            sphere.center[2] - radius,
        ];
        let hi = [
            sphere.center[0] + radius,
            sphere.center[1] + radius,
            sphere.center[2] + radius,
        ];
        let (a, b) = range(lo, hi);
        for z in a[2]..=b[2] {
            for y in a[1]..=b[1] {
                for x in a[0]..=b[0] {
                    let p = centre(x, y, z);
                    let d = [
                        p[0] - sphere.center[0],
                        p[1] - sphere.center[1],
                        p[2] - sphere.center[2],
                    ];
                    if d[0] * d[0] + d[1] * d[1] + d[2] * d[2] > radius * radius {
                        continue;
                    }
                    let index = x + nx * (y + ny * z);
                    if glass {
                        index_of_refraction[index] = index_of_refraction[index].max(material.ior);
                    } else {
                        solid[index] = true;
                    }
                }
            }
        }
    }

    for capsule in &room.capsules {
        let material = &capsule.material;
        let radius = capsule.radius.max(capsule.radius_b);
        if material.emission > 0.5 || capsule.blend < 0.0 || radius < cell * 0.25 {
            continue;
        }
        let lo = [
            capsule.a[0].min(capsule.b[0]) - radius,
            capsule.a[1].min(capsule.b[1]) - radius,
            capsule.a[2].min(capsule.b[2]) - radius,
        ];
        let hi = [
            capsule.a[0].max(capsule.b[0]) + radius,
            capsule.a[1].max(capsule.b[1]) + radius,
            capsule.a[2].max(capsule.b[2]) + radius,
        ];
        let (a, b) = range(lo, hi);
        for z in a[2]..=b[2] {
            for y in a[1]..=b[1] {
                for x in a[0]..=b[0] {
                    let p = centre(x, y, z);
                    if point_segment_distance2(p, capsule.a, capsule.b) <= radius * radius {
                        solid[x + nx * (y + ny * z)] = true;
                    }
                }
            }
        }
    }

    for panel in &room.panels {
        // Panels are boundaries; expand by half a cell so a zero-thickness
        // target still owns the cell its surface passes through.
        let lo = [
            panel.min[0] - cell * 0.5,
            panel.min[1] - cell * 0.5,
            panel.min[2] - cell * 0.5,
        ];
        let hi = [
            panel.max[0] + cell * 0.5,
            panel.max[1] + cell * 0.5,
            panel.max[2] + cell * 0.5,
        ];
        let (a, b) = range(lo, hi);
        for z in a[2]..=b[2] {
            for y in a[1]..=b[1] {
                for x in a[0]..=b[0] {
                    solid[x + nx * (y + ny * z)] = true;
                }
            }
        }
    }

    let time = propagate(
        dims,
        room.room_min,
        cell,
        &solid,
        &index_of_refraction,
        source,
    );
    TofField {
        dims,
        min: room.room_min,
        cell,
        time,
    }
}

/// How much glass a camera ray crosses when the glass is in front of the
/// visible surface. The hidden glass volume is the latent form: the pulse
/// slows inside it before the surface becomes the steady lit image.
pub fn glass_thickness(
    room: &RoomScene,
    origin: [f32; 3],
    direction: [f32; 3],
    surface: f32,
) -> f32 {
    let mut total = 0.0f32;
    for sphere in &room.spheres {
        let material = &sphere.material;
        if material.transmission < 0.5 || material.emission > 0.1 || sphere.radius < 0.04 {
            continue;
        }
        let oc = [
            origin[0] - sphere.center[0],
            origin[1] - sphere.center[1],
            origin[2] - sphere.center[2],
        ];
        let b = oc[0] * direction[0] + oc[1] * direction[1] + oc[2] * direction[2];
        let c = oc[0] * oc[0] + oc[1] * oc[1] + oc[2] * oc[2] - sphere.radius * sphere.radius;
        let discriminant = b * b - c;
        if discriminant <= 0.0 {
            continue;
        }
        let root = discriminant.sqrt();
        let enter = -b - root;
        let exit = -b + root;
        // The ray's visible surface is the glass itself when the sphere is
        // seen; the full chord behind that surface is still glass the pulse
        // must cross. A sphere behind an opaque surface is not latent glass.
        if enter > surface + 0.02 || exit <= 0.0 {
            continue;
        }
        total += exit - enter.max(0.0);
    }
    total
}

/// First arrival by fast sweeping: solve `|grad T| = n` on the support with
/// upwind differences, sweeping each axis forward and back. Unlike a
/// twenty-six-neighbour Dijkstra, the metric has no preferred diagonal, so a
/// free-space front stays round. Opaque cells are infinite; a dielectric cell
/// advances by `n` times its size.
fn propagate(
    dims: [usize; 3],
    min: [f32; 3],
    cell: f32,
    solid: &[bool],
    index_of_refraction: &[f32],
    source: [f32; 3],
) -> Vec<f32> {
    let [nx, ny, nz] = dims;
    let count = nx * ny * nz;
    let mut time = vec![f32::INFINITY; count];
    let source_cell = {
        let x = (((source[0] - min[0]) / cell).floor() as isize).clamp(0, nx as isize - 1);
        let y = (((source[1] - min[1]) / cell).floor() as isize).clamp(0, ny as isize - 1);
        let z = (((source[2] - min[2]) / cell).floor() as isize).clamp(0, nz as isize - 1);
        x as usize + nx * (y as usize + ny * z as usize)
    };
    let mut start = None;
    if !solid[source_cell] {
        start = Some(source_cell);
    } else {
        'search: for radius in 1..=6isize {
            for dz in -radius..=radius {
                for dy in -radius..=radius {
                    for dx in -radius..=radius {
                        let x =
                            ((source_cell % nx) as isize + dx).clamp(0, nx as isize - 1) as usize;
                        let y = (((source_cell / nx) % ny) as isize + dy).clamp(0, ny as isize - 1)
                            as usize;
                        let z = ((source_cell / (nx * ny)) as isize + dz).clamp(0, nz as isize - 1)
                            as usize;
                        let index = x + nx * (y + ny * z);
                        if !solid[index] {
                            start = Some(index);
                            break 'search;
                        }
                    }
                }
            }
        }
    }
    let Some(start) = start else {
        return time;
    };
    let index = |x: usize, y: usize, z: usize| x + nx * (y + ny * z);
    // Seed a small sphere with the exact point-source distance. A single zero
    // cell leaves a first-order source error on every later contour; a round
    // seed lets the sweeps carry an isotropic front.
    let seed_radius = cell * 4.5;
    let source_cell_coord = [
        (start % nx) as isize,
        ((start / nx) % ny) as isize,
        (start / (nx * ny)) as isize,
    ];
    for dz in -5isize..=5 {
        for dy in -5isize..=5 {
            for dx in -5isize..=5 {
                let x = source_cell_coord[0] + dx;
                let y = source_cell_coord[1] + dy;
                let z = source_cell_coord[2] + dz;
                if x < 0
                    || y < 0
                    || z < 0
                    || x >= nx as isize
                    || y >= ny as isize
                    || z >= nz as isize
                {
                    continue;
                }
                let i = index(x as usize, y as usize, z as usize);
                if solid[i] {
                    continue;
                }
                let p = [
                    min[0] + (x as f32 + 0.5) * cell,
                    min[1] + (y as f32 + 0.5) * cell,
                    min[2] + (z as f32 + 0.5) * cell,
                ];
                let d = [p[0] - source[0], p[1] - source[1], p[2] - source[2]];
                let distance = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                if distance > seed_radius {
                    continue;
                }
                // The seed is a free-space ball, so a wall inside it must not
                // be jumped: walk the segment on the grid first.
                let steps = (distance / cell * 2.0).ceil() as usize + 1;
                let blocked = (1..steps).any(|step| {
                    let t = step as f32 / steps as f32;
                    let q = [
                        source[0] + (p[0] - source[0]) * t,
                        source[1] + (p[1] - source[1]) * t,
                        source[2] + (p[2] - source[2]) * t,
                    ];
                    let qx = (((q[0] - min[0]) / cell).floor() as isize).clamp(0, nx as isize - 1)
                        as usize;
                    let qy = (((q[1] - min[1]) / cell).floor() as isize).clamp(0, ny as isize - 1)
                        as usize;
                    let qz = (((q[2] - min[2]) / cell).floor() as isize).clamp(0, nz as isize - 1)
                        as usize;
                    let q = index(qx, qy, qz);
                    solid[q] || index_of_refraction[q] > 1.01
                });
                if !blocked {
                    time[i] = distance * index_of_refraction[i];
                }
            }
        }
    }
    time[start] = time[start].min(0.0);
    let axis_min = |time: &[f32], x: usize, y: usize, z: usize, axis: usize| -> f32 {
        let mut best = f32::INFINITY;
        for step in [-1isize, 1] {
            let (mut xx, mut yy, mut zz) = (x as isize, y as isize, z as isize);
            match axis {
                0 => xx += step,
                1 => yy += step,
                _ => zz += step,
            }
            if xx < 0
                || yy < 0
                || zz < 0
                || xx >= nx as isize
                || yy >= ny as isize
                || zz >= nz as isize
            {
                continue;
            }
            let j = index(xx as usize, yy as usize, zz as usize);
            if !solid[j] {
                best = best.min(time[j]);
            }
        }
        best
    };
    let solve = |time: &[f32], x: usize, y: usize, z: usize| -> f32 {
        let mut minima = [
            axis_min(time, x, y, z, 0),
            axis_min(time, x, y, z, 1),
            axis_min(time, x, y, z, 2),
        ];
        minima.sort_by(|a, b| a.total_cmp(b));
        let [a, b, c] = minima;
        if !a.is_finite() {
            return f32::INFINITY;
        }
        let step = index_of_refraction[index(x, y, z)] * cell;
        if a + step <= b {
            return a + step;
        }
        if a + step <= c {
            // Two active axes.
            let disc = 2.0 * step * step - (a - b) * (a - b);
            return 0.5 * (a + b + disc.max(0.0).sqrt());
        }
        // Three active axes.
        let sum = a + b + c;
        let disc = sum * sum - 3.0 * (a * a + b * b + c * c - step * step);
        1.0 / 3.0 * (sum + disc.max(0.0).sqrt())
    };
    // Eight direction sweeps per pass; a second pass settles the corners.
    for _pass in 0..3 {
        let mut changed = false;
        for sweep in 0..8 {
            let x_forward = sweep & 1 == 0;
            let y_forward = sweep & 2 == 0;
            let z_forward = sweep & 4 == 0;
            for zi in 0..nz {
                let z = if z_forward { zi } else { nz - 1 - zi };
                for yi in 0..ny {
                    let y = if y_forward { yi } else { ny - 1 - yi };
                    for xi in 0..nx {
                        let x = if x_forward { xi } else { nx - 1 - xi };
                        let i = index(x, y, z);
                        if solid[i] || i == start {
                            continue;
                        }
                        let candidate = solve(&time, x, y, z);
                        if candidate + 1.0e-5 < time[i] {
                            time[i] = candidate;
                            changed = true;
                        }
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }
    time
}

fn point_segment_distance2(p: [f32; 3], a: [f32; 3], b: [f32; 3]) -> f32 {
    let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let ap = [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
    let length2 = ab[0] * ab[0] + ab[1] * ab[1] + ab[2] * ab[2];
    let t = if length2 > 1.0e-9 {
        ((ap[0] * ab[0] + ap[1] * ab[1] + ap[2] * ab[2]) / length2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let q = [a[0] + ab[0] * t, a[1] + ab[1] * t, a[2] + ab[2] * t];
    let d = [p[0] - q[0], p[1] - q[1], p[2] - q[2]];
    d[0] * d[0] + d[1] * d[1] + d[2] * d[2]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(dims: [usize; 3], solid: Vec<bool>, index_of_refraction: Vec<f32>) -> Vec<f32> {
        propagate(
            dims,
            [0.0; 3],
            1.0,
            &solid,
            &index_of_refraction,
            [4.5, 4.5, 4.5],
        )
    }

    #[test]
    fn empty_space_is_euclidean_on_the_diagonal() {
        let dims = [9, 9, 9];
        let time = field(dims, vec![false; 729], vec![1.0; 729]);
        // Target cell (0,0,4), centre (0.5, 0.5, 4.5): four diagonal steps.
        let target = 0 + 9 * (0 + 9 * 4);
        let expected = (4.0f32 * 4.0 + 4.0 * 4.0).sqrt();
        assert!(
            (time[target] - expected).abs() < 0.10,
            "{} vs {}",
            time[target],
            expected
        );
    }

    #[test]
    fn a_wall_delays_the_far_side() {
        let dims = [9, 9, 9];
        let mut solid = vec![false; 729];
        // A partial wall at x = 5, spanning y = 2..6: the source at y = 4 is
        // free, and the target behind the wall is reached by going around.
        for z in 0..9 {
            for y in 2..=6 {
                solid[5 + 9 * (y + 9 * z)] = true;
            }
        }
        let time = field(dims, solid, vec![1.0; 729]);
        let target = 8 + 9 * (4 + 9 * 4);
        assert!(time[target] > 4.3, "wall did not delay: {}", time[target]);
        assert!(time[target].is_finite());
    }

    #[test]
    fn glass_adds_optical_path() {
        let dims = [9, 9, 9];
        let mut index_of_refraction = vec![1.0f32; 729];
        // A full cross-section slab two cells thick at x = 5, 6.
        for z in 0..9 {
            for y in 0..9 {
                for x in 5..=6 {
                    index_of_refraction[x + 9 * (y + 9 * z)] = 1.5;
                }
            }
        }
        let time = field(dims, vec![false; 729], index_of_refraction);
        let target = 8 + 9 * (4 + 9 * 4);
        // Four metres of room and two metres of glass at n = 1.5.
        assert!((time[target] - 5.0).abs() < 0.10, "{} vs 5.0", time[target]);
    }
}
