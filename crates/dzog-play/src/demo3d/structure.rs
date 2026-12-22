//! Implicate structural coherence field & Bohm–Hiley active-information
//! collapse operator.
//!
//! No per-building HP, no hardcoded wall/roof triggers:
//! - Any cluster of touching solid `Panel`s forms one connected component on a
//!   coarse 3D structural lattice (`CELL = 0.55 m`).
//! - The implicate coherence amplitude `R(x) ∈ [ε, 1]` relaxes from grounded
//!   foundation anchors (`R = 1`) around carved/missing voids (`R = ε`) with
//!   downward load flow and finite lateral arch transfer.
//! - Bohm–Hiley active information `Q(x) = -∇²R(x) / R(x)` is strictly degree-0
//!   (invariant under `R ↦ c·R`). Its peak locates the failing hinge/arch
//!   `locus_q`, and the guidance field `-∇R` points toward missing support so a
//!   compromised building tips and fractures into its blown-out side.

use rheo_dzog_render::room::Panel;

const CELL: f32 = 0.55;
const EPS_R: f32 = 0.02;
const RELAX_ITERS: usize = 24;
const TOUCH_PAD: f32 = 0.14;

/// Summary of one connected building/structure component evaluated from the
/// implicate coherence field.
#[derive(Clone, Debug)]
pub struct StructureState {
    pub id: usize,
    /// Indices into the authored structural panel list (excludes plinths).
    pub panel_indices: Vec<usize>,
    pub base_y: f32,
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
    pub anchor_ratio: f32,
    pub support_ratio: f32,
    pub roof_support: f32,
    /// Minimum normalized roof-quadrant support (detects cantilevered corner loss).
    pub corner_support: f32,
    /// Maximum magnitude of active information `|Q(x)|` over intact cells.
    pub peak_q: f32,
    /// World locus of peak active information (hinge where collapse nucleates).
    pub locus_q: [f32; 3],
    /// Normalized horizontal guidance vector (`-∇R`) pointing toward missing support.
    pub tilt_dir: [f32; 3],
    pub stressed: bool,
    pub compromised: bool,
    pub collapsed: bool,
}

#[derive(Clone, Debug)]
struct Lattice {
    dims: [usize; 3],
    origin: [f32; 3],
    /// Intact authored structural mask (never changes after construction).
    authored: Vec<bool>,
    /// Ground foundation mask (lowest layer touching the plinth/terrain).
    anchor: Vec<bool>,
    /// Upper load/roof band mask.
    roof: Vec<bool>,
    /// Per-cell compressive attenuation factor `γ ∈ (0, 1)`.
    gamma: Vec<f32>,
    intact_anchors: usize,
    intact_mean_r: f32,
    intact_roof_r: f32,
    intact_quad_r: [f32; 4],
}

#[derive(Clone, Debug)]
struct Component {
    id: usize,
    panel_indices: Vec<usize>,
    base_y: f32,
    bounds_min: [f32; 3],
    bounds_max: [f32; 3],
    lattice: Lattice,
    collapsed: bool,
}

/// Pure degree-0 Bohm–Hiley active-information potential at one lattice cell:
/// `Q(x) = -∇²R(x) / max(R(x), ε)`. Invariant under positive scaling `R ↦ c·R`.
pub fn active_information_q(center_r: f32, neighbors_r: &[f32]) -> f32 {
    if neighbors_r.is_empty() {
        return 0.0;
    }
    let sum: f32 = neighbors_r.iter().copied().sum();
    let laplacian = sum / neighbors_r.len() as f32 - center_r;
    -laplacian / center_r.abs().max(EPS_R * 0.1)
}

fn aabb_touches(a_min: [f32; 3], a_max: [f32; 3], b_min: [f32; 3], b_max: [f32; 3], pad: f32) -> bool {
    (0..3).all(|k| a_min[k] <= b_max[k] + pad && b_min[k] <= a_max[k] + pad)
}

fn is_plinth(panel: &Panel) -> bool {
    let sx = panel.max[0] - panel.min[0];
    let sy = panel.max[1] - panel.min[1];
    let sz = panel.max[2] - panel.min[2];
    // Wide, low slabs with default `form.depth == 0.0` are grounded
    // foundation plinths (roofs carry `WallStyle::Roof` with `form.depth > 0`).
    sy <= 1.2 && sx >= 2.0 && sz >= 2.0 && panel.material.pattern == 2 && panel.material.form.depth <= 0.0
}

fn idx3(dims: [usize; 3], x: usize, y: usize, z: usize) -> usize {
    (z * dims[1] + y) * dims[0] + x
}

fn solve_amplitude(lattice: &Lattice, occupied: &[bool]) -> Vec<f32> {
    let dims = lattice.dims;
    let total = dims[0] * dims[1] * dims[2];
    let mut r = vec![EPS_R; total];
    for i in 0..total {
        if occupied[i] && lattice.anchor[i] {
            r[i] = 1.0;
        } else if occupied[i] {
            r[i] = 0.25;
        }
    }
    let mut next = r.clone();
    for _ in 0..RELAX_ITERS {
        for z in 0..dims[2] {
            for y in 0..dims[1] {
                for x in 0..dims[0] {
                    let i = idx3(dims, x, y, z);
                    if !occupied[i] {
                        next[i] = EPS_R;
                        continue;
                    }
                    if lattice.anchor[i] {
                        next[i] = 1.0;
                        continue;
                    }
                    let below = if y > 0 && occupied[idx3(dims, x, y - 1, z)] {
                        r[idx3(dims, x, y - 1, z)]
                    } else {
                        EPS_R
                    };
                    let above = if y + 1 < dims[1] && occupied[idx3(dims, x, y + 1, z)] {
                        r[idx3(dims, x, y + 1, z)]
                    } else {
                        EPS_R
                    };
                    let mut side_sum = 0.0f32;
                    let mut side_max = EPS_R;
                    let mut side_n = 0u32;
                    let dirs: [(isize, isize); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];
                    for (dx, dz) in dirs {
                        let nx = x as isize + dx;
                        let nz = z as isize + dz;
                        if nx < 0 || nz < 0 || nx >= dims[0] as isize || nz >= dims[2] as isize {
                            continue;
                        }
                        let ni = idx3(dims, nx as usize, y, nz as usize);
                        if occupied[ni] {
                            side_sum += r[ni];
                            side_max = side_max.max(r[ni]);
                            side_n += 1;
                        }
                    }
                    let side_eff = if side_n > 0 {
                        0.50 * side_max + 0.50 * (side_sum / side_n as f32)
                    } else {
                        EPS_R
                    };
                    // Masonry/timber carries load downward strongly, arches laterally
                    // with finite decay, and hangs from above only weakly.
                    let support = below.max(0.68 * side_eff).max(0.30 * above);
                    next[i] = (lattice.gamma[i] * support).clamp(EPS_R, 1.0);
                }
            }
        }
        std::mem::swap(&mut r, &mut next);
    }
    r
}

fn build_lattice(panels: &[Panel], indices: &[usize]) -> (Lattice, [f32; 3], [f32; 3], f32) {
    let mut bmin = [f32::INFINITY; 3];
    let mut bmax = [f32::NEG_INFINITY; 3];
    for &pi in indices {
        let p = &panels[pi];
        for k in 0..3 {
            bmin[k] = bmin[k].min(p.min[k]);
            bmax[k] = bmax[k].max(p.max[k]);
        }
    }
    let base_y = bmin[1];
    let dims = [
        ((bmax[0] - bmin[0]) / CELL).ceil().max(1.0) as usize,
        ((bmax[1] - bmin[1]) / CELL).ceil().max(1.0) as usize,
        ((bmax[2] - bmin[2]) / CELL).ceil().max(1.0) as usize,
    ];
    let total = dims[0] * dims[1] * dims[2];
    let mut authored = vec![false; total];
    let mut anchor = vec![false; total];
    let mut roof = vec![false; total];
    let mut gamma = vec![0.90f32; total];

    for &pi in indices {
        let p = &panels[pi];
        let sx = p.max[0] - p.min[0];
        let sy = p.max[1] - p.min[1];
        let sz = p.max[2] - p.min[2];
        let is_roof_slab = sy <= 0.45 && sx >= 2.0 && sz >= 2.0;
        let x0 = (((p.min[0] - bmin[0]) / CELL).floor().max(0.0) as usize).min(dims[0] - 1);
        let x1 = (((p.max[0] - bmin[0]) / CELL).ceil().max(1.0) as usize).min(dims[0]);
        let y0 = (((p.min[1] - bmin[1]) / CELL).floor().max(0.0) as usize).min(dims[1] - 1);
        let y1 = (((p.max[1] - bmin[1]) / CELL).ceil().max(1.0) as usize).min(dims[1]);
        let z0 = (((p.min[2] - bmin[2]) / CELL).floor().max(0.0) as usize).min(dims[2] - 1);
        let z1 = (((p.max[2] - bmin[2]) / CELL).ceil().max(1.0) as usize).min(dims[2]);
        // Dimensionless cohesion factor projected from MaterialSection:
        // stiffer/more cohesive materials carry wider spans before sagging.
        let cell_gamma = if p.material.metallic > 0.5 {
            0.94
        } else if p.material.transmission > 0.05 {
            0.84
        } else if p.material.pattern == 3 {
            0.91
        } else {
            0.88
        };
        for z in z0..z1 {
            for y in y0..y1 {
                let cell_min_y = bmin[1] + y as f32 * CELL;
                for x in x0..x1 {
                    let i = idx3(dims, x, y, z);
                    authored[i] = true;
                    gamma[i] = gamma[i].max(cell_gamma);
                    if cell_min_y <= base_y + 0.16 && p.min[1] <= base_y + 0.16 {
                        anchor[i] = true;
                    }
                    if is_roof_slab {
                        roof[i] = true;
                    }
                }
            }
        }
    }
    let mut lattice = Lattice {
        dims,
        origin: bmin,
        authored,
        anchor,
        roof,
        gamma,
        intact_anchors: 0,
        intact_mean_r: 1.0,
        intact_roof_r: 1.0,
        intact_quad_r: [1.0; 4],
    };
    let r0 = solve_amplitude(&lattice, &lattice.authored);
    let mut sum_r = 0.0f32;
    let mut n_r = 0u32;
    let mut sum_roof = 0.0f32;
    let mut n_roof = 0u32;
    let mut quad_sum = [0.0f32; 4];
    let mut quad_n = [0u32; 4];
    let mut anchors = 0usize;
    let hx = dims[0] / 2;
    let hz = dims[2] / 2;
    for z in 0..dims[2] {
        for y in 0..dims[1] {
            for x in 0..dims[0] {
                let i = idx3(dims, x, y, z);
                if lattice.authored[i] {
                    sum_r += r0[i];
                    n_r += 1;
                    if lattice.anchor[i] {
                        anchors += 1;
                    }
                    if lattice.roof[i] {
                        sum_roof += r0[i];
                        n_roof += 1;
                        let q = usize::from(x >= hx) + usize::from(z >= hz) * 2;
                        quad_sum[q] += r0[i];
                        quad_n[q] += 1;
                    }
                }
            }
        }
    }
    lattice.intact_anchors = anchors.max(1);
    lattice.intact_mean_r = (sum_r / n_r.max(1) as f32).max(EPS_R);
    lattice.intact_roof_r = (sum_roof / n_roof.max(1) as f32).max(EPS_R);
    for q in 0..4 {
        if quad_n[q] > 0 {
            lattice.intact_quad_r[q] = (quad_sum[q] / quad_n[q] as f32).max(EPS_R);
        }
    }
    (lattice, bmin, bmax, base_y)
}

/// One implicate structural field built from any list of static solid `Panel`s.
#[derive(Clone, Debug, Default)]
pub struct StructureField {
    components: Vec<Component>,
}

impl StructureField {
    /// Discover connected structural components from solid panels (skipping
    /// foundation plinths) and solve each component's intact baseline amplitude.
    pub fn from_panels(panels: &[Panel]) -> Self {
        let solid: Vec<usize> = panels
            .iter()
            .enumerate()
            .filter(|(_, p)| p.solid && !is_plinth(p))
            .map(|(i, _)| i)
            .collect();
        let mut visited = vec![false; solid.len()];
        let mut components = Vec::new();
        for start in 0..solid.len() {
            if visited[start] {
                continue;
            }
            let mut stack = vec![start];
            visited[start] = true;
            let mut group = Vec::new();
            while let Some(cur) = stack.pop() {
                let pi = solid[cur];
                group.push(pi);
                let pa = &panels[pi];
                for next in 0..solid.len() {
                    if visited[next] {
                        continue;
                    }
                    let pb = &panels[solid[next]];
                    if aabb_touches(pa.min, pa.max, pb.min, pb.max, TOUCH_PAD) {
                        visited[next] = true;
                        stack.push(next);
                    }
                }
            }
            // Single small decorative panels aren't load-bearing buildings.
            if group.len() < 4 {
                continue;
            }
            let (lattice, bmin, bmax, base_y) = build_lattice(panels, &group);
            components.push(Component {
                id: components.len(),
                panel_indices: group,
                base_y,
                bounds_min: bmin,
                bounds_max: bmax,
                lattice,
                collapsed: false,
            });
        }
        Self { components }
    }

    pub fn is_empty(&self) -> bool {
        self.components.is_empty()
    }

    /// Re-solve implicate amplitude `R` and active information `Q = -∇²R / R`
    /// given the currently missing/released debris AABBs (`voids`).
    pub fn evaluate(&self, voids: &[([f32; 3], [f32; 3])]) -> Vec<StructureState> {
        let mut out = Vec::with_capacity(self.components.len());
        for comp in &self.components {
            if comp.collapsed {
                out.push(StructureState {
                    id: comp.id,
                    panel_indices: comp.panel_indices.clone(),
                    base_y: comp.base_y,
                    bounds_min: comp.bounds_min,
                    bounds_max: comp.bounds_max,
                    anchor_ratio: 0.0,
                    support_ratio: 0.0,
                    roof_support: 0.0,
                    corner_support: 0.0,
                    peak_q: 0.0,
                    locus_q: [
                        0.5 * (comp.bounds_min[0] + comp.bounds_max[0]),
                        0.5 * (comp.bounds_min[1] + comp.bounds_max[1]),
                        0.5 * (comp.bounds_min[2] + comp.bounds_max[2]),
                    ],
                    tilt_dir: [0.0, 0.0, -1.0],
                    stressed: false,
                    compromised: false,
                    collapsed: true,
                });
                continue;
            }
            let lat = &comp.lattice;
            let dims = lat.dims;
            let mut occupied = lat.authored.clone();
            // Subtract missing/released brick voids overlapping each lattice cell.
            if !voids.is_empty() {
                for z in 0..dims[2] {
                    let cz_lo = lat.origin[2] + z as f32 * CELL;
                    let cz_hi = cz_lo + CELL;
                    for y in 0..dims[1] {
                        let cy_lo = lat.origin[1] + y as f32 * CELL;
                        let cy_hi = cy_lo + CELL;
                        for x in 0..dims[0] {
                            let i = idx3(dims, x, y, z);
                            if !occupied[i] {
                                continue;
                            }
                            let cx_lo = lat.origin[0] + x as f32 * CELL;
                            let cx_hi = cx_lo + CELL;
                            for (vmin, vmax) in voids {
                                if vmin[0] < cx_hi
                                    && vmax[0] > cx_lo
                                    && vmin[1] < cy_hi
                                    && vmax[1] > cy_lo
                                    && vmin[2] < cz_hi
                                    && vmax[2] > cz_lo
                                {
                                    occupied[i] = false;
                                    break;
                                }
                            }
                        }
                    }
                }
            }
            let r = solve_amplitude(lat, &occupied);
            let mut cur_anchors = 0usize;
            let mut sum_r = 0.0f32;
            let mut n_r = 0u32;
            let mut sum_roof = 0.0f32;
            let mut n_roof = 0u32;
            let mut quad_sum = [0.0f32; 4];
            let mut quad_n = [0u32; 4];
            let hx = dims[0] / 2;
            let hz = dims[2] / 2;
            let mut peak_q = 0.0f32;
            let mut locus_q = [
                0.5 * (comp.bounds_min[0] + comp.bounds_max[0]),
                0.5 * (comp.bounds_min[1] + comp.bounds_max[1]),
                0.5 * (comp.bounds_min[2] + comp.bounds_max[2]),
            ];
            let mut grad_x = 0.0f32;
            let mut grad_z = 0.0f32;
            let mut neigh = Vec::with_capacity(6);
            for z in 0..dims[2] {
                for y in 0..dims[1] {
                    for x in 0..dims[0] {
                        let i = idx3(dims, x, y, z);
                        if lat.authored[i] {
                            n_r += 1;
                            if lat.roof[i] {
                                n_roof += 1;
                            }
                        }
                        if !occupied[i] {
                            continue;
                        }
                        sum_r += r[i];
                        if lat.anchor[i] {
                            cur_anchors += 1;
                        }
                        if lat.roof[i] {
                            sum_roof += r[i];
                            let q = usize::from(x >= hx) + usize::from(z >= hz) * 2;
                            quad_sum[q] += r[i];
                            quad_n[q] += 1;
                        }
                        neigh.clear();
                        let dirs: [(isize, isize, isize); 6] = [
                            (-1, 0, 0),
                            (1, 0, 0),
                            (0, -1, 0),
                            (0, 1, 0),
                            (0, 0, -1),
                            (0, 0, 1),
                        ];
                        for (dx, dy, dz) in dirs {
                            let nx = x as isize + dx;
                            let ny = y as isize + dy;
                            let nz = z as isize + dz;
                            if nx < 0
                                || ny < 0
                                || nz < 0
                                || nx >= dims[0] as isize
                                || ny >= dims[1] as isize
                                || nz >= dims[2] as isize
                            {
                                continue;
                            }
                            let ni = idx3(dims, nx as usize, ny as usize, nz as usize);
                            if lat.authored[ni] {
                                neigh.push(r[ni]);
                                // Accumulate -∇R over upper/roof cells so the building
                                // leans directly toward missing/damaged support.
                                if lat.roof[i] || y >= dims[1] / 2 {
                                    let diff = r[i] - r[ni];
                                    grad_x += dx as f32 * diff;
                                    grad_z += dz as f32 * diff;
                                }
                            }
                        }
                        let q = active_information_q(r[i], &neigh).abs();
                        if q > peak_q {
                            peak_q = q;
                            locus_q = [
                                lat.origin[0] + (x as f32 + 0.5) * CELL,
                                lat.origin[1] + (y as f32 + 0.5) * CELL,
                                lat.origin[2] + (z as f32 + 0.5) * CELL,
                            ];
                        }
                    }
                }
            }
            let anchor_ratio = cur_anchors as f32 / lat.intact_anchors as f32;
            let support_ratio = (sum_r / n_r.max(1) as f32) / lat.intact_mean_r;
            let roof_support = (sum_roof / n_roof.max(1) as f32) / lat.intact_roof_r;
            let mut corner_support = 1.0f32;
            for q in 0..4 {
                if quad_n[q] > 0 {
                    let qr = (quad_sum[q] / quad_n[q] as f32) / lat.intact_quad_r[q];
                    corner_support = corner_support.min(qr);
                }
            }
            let glen = (grad_x * grad_x + grad_z * grad_z).sqrt();
            let tilt_dir = if glen > 1.0e-4 {
                [grad_x / glen, 0.0, grad_z / glen]
            } else {
                [0.0, 0.0, -1.0]
            };
            let stressed = support_ratio < 0.92 || anchor_ratio < 0.88 || corner_support < 0.86;
            let compromised = anchor_ratio < 0.72
                || support_ratio < 0.70
                || roof_support < 0.68
                || corner_support < 0.62;
            out.push(StructureState {
                id: comp.id,
                panel_indices: comp.panel_indices.clone(),
                base_y: comp.base_y,
                bounds_min: comp.bounds_min,
                bounds_max: comp.bounds_max,
                anchor_ratio,
                support_ratio,
                roof_support,
                corner_support,
                peak_q,
                locus_q,
                tilt_dir,
                stressed,
                compromised,
                collapsed: false,
            });
        }
        out
    }

    pub fn mark_collapsed(&mut self, id: usize) {
        if let Some(comp) = self.components.iter_mut().find(|c| c.id == id) {
            comp.collapsed = true;
        }
    }

    pub fn is_panel_collapsed(&self, panel_index: usize) -> bool {
        self.components
            .iter()
            .any(|c| c.collapsed && c.panel_indices.contains(&panel_index))
    }

    pub fn collapsed_panel_indices(&self) -> Vec<usize> {
        let mut out = Vec::new();
        for comp in &self.components {
            if comp.collapsed {
                out.extend_from_slice(&comp.panel_indices);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo3d::outbuildings;

    #[test]
    fn active_information_q_is_degree_zero_scale_invariant() {
        let center = 0.62f32;
        let neighbors = [0.91f32, 0.84, 0.40, 0.12, 0.77];
        let q1 = active_information_q(center, &neighbors);
        let scale = 7.5f32;
        let scaled_n: Vec<f32> = neighbors.iter().map(|v| v * scale).collect();
        let q2 = active_information_q(center * scale, &scaled_n);
        assert!(q1.is_finite() && q2.is_finite());
        assert!(
            (q1 - q2).abs() < 1.0e-5,
            "Q must be invariant under R -> c*R: {q1} vs {q2}"
        );
    }

    #[test]
    fn implicate_field_detects_outbuilding_compromise_and_tilt_direction() {
        let panels = outbuildings::panels();
        let field = StructureField::from_panels(&panels);
        assert_eq!(field.components.len(), 2, "two outbuildings discovered automatically");

        let intact = field.evaluate(&[]);
        for state in &intact {
            assert!((state.anchor_ratio - 1.0).abs() < 1.0e-4);
            assert!((state.support_ratio - 1.0).abs() < 1.0e-4);
            assert!(!state.compromised);
        }

        // One small breach stresses near the hole without collapsing the building.
        let west = &outbuildings::buildings()[0];
        let base_w = outbuildings::floor_height(west);
        let small = [
            ([west.x0 + 0.5, base_w + 0.4, west.z0 - 0.1], [west.x0 + 1.1, base_w + 1.0, west.z0 + 0.4]),
            ([west.x0 + 0.5, base_w + 0.4, west.z0 - 0.1], [west.x0 + 1.1, base_w + 1.0, west.z0 + 0.4]),
        ];
        let partial = field.evaluate(&small);
        assert!(!partial[0].compromised, "small hole must not drop the whole building");
        assert!(partial[0].peak_q > 0.0, "active information spikes at the breach");
        assert!(!partial[1].stressed, "east building remains calm and isolated");

        // Blasting out the front wall + west side base compromises support and
        // tilts guidance (-grad R) forward/west toward the blown-out corner.
        let mut voids = Vec::new();
        for x in 0..8 {
            let fx = west.x0 + x as f32 * 0.45;
            for y in 0..5 {
                let fy = base_w + y as f32 * 0.35;
                for _ in 0..2 {
                    voids.push(([fx, fy, west.z0 - 0.08], [fx + 0.42, fy + 0.30, west.z0 + 0.32]));
                }
            }
        }
        for z in 0..6 {
            let fz = west.z0 + z as f32 * 0.45;
            for y in 0..5 {
                let fy = base_w + y as f32 * 0.35;
                for _ in 0..2 {
                    voids.push(([west.x0 - 0.08, fy, fz], [west.x0 + 0.32, fy + 0.30, fz + 0.42]));
                }
            }
        }
        let failing = field.evaluate(&voids);
        assert!(
            failing[0].compromised,
            "severing front+side foundation compromises building: anchor={} support={} roof={} corner={}",
            failing[0].anchor_ratio, failing[0].support_ratio, failing[0].roof_support, failing[0].corner_support
        );
        assert!(
            failing[0].tilt_dir[2] < 0.0,
            "roof/upper guidance should tilt toward the missing front wall (-z): {:?}",
            failing[0].tilt_dir
        );
        assert!(!failing[1].compromised, "untouched east building stays standing");
    }
}
