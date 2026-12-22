//! Thin-shell projection: a 3D cloth section, not a scalar heightfield.
//!
//! Position-based dynamics on one grid: in-plane structural links, shear and
//! bending links, gravity, a clamped roof row, and strain-driven shell damage.
//! The record is the same `MaterialSection` as the bulk and the renderer; a
//! tear is damage crossing the fracture energy, never a scripted hole.

use crate::damage::UniaxialState;
use crate::flow::VelocityField;
use crate::form::{self, FormAxis};
use crate::material::MaterialSection;
use crate::provenance::Origin;

/// The crack path's projection of the damage form: a link inside the form's
/// process zone loses up to this fraction of its fracture energy.
const CRACK_FORM_COUPLING: f32 = 0.5;

/// How a section meets its boundary: a rigid slab is held at its frame; a
/// membrane is held at its clamped samples. `connectivity.held` reads this,
/// and every consumer reads that one record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Boundary {
    Rigid,
    Membrane,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkKind {
    Structural,
    Shear,
    Bending,
}

/// One step's solver cost: sweeps used and the residual they left.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SolverReport {
    pub sweeps: u32,
    pub residual: f32,
    pub structural_residual: f32,
    pub shear_residual: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShellLink {
    pub a: usize,
    pub b: usize,
    pub rest: f32,
    pub kind: LinkKind,
    /// The same damage state as the bulk projection: plastic strain,
    /// dissipation, damage, failed.
    pub state: UniaxialState,
    pub failed: bool,
}

#[derive(Clone, Debug)]
pub struct Shell {
    pub material: MaterialSection,
    pub cols: usize,
    pub rows: usize,
    pub spacing: f32,
    pub thickness: f32,
    pub positions: Vec<[f32; 3]>,
    pub previous: Vec<[f32; 3]>,
    pub rest: Vec<[f32; 3]>,
    pub clamped: Vec<bool>,
    pub boundary: Boundary,
    pub links: Vec<ShellLink>,
    pub damping: f32,
    /// Project the damage form onto the crack path. The control turns it off
    /// without changing the material or the loading.
    pub crack_form: bool,
    /// Solver sweep cap; the loop exits earlier when the membrane residual is
    /// below its elastic resolution.
    pub iterations: usize,
    /// The one connectivity read, cached by `topology_key`: the failed
    /// structural set, the clamps, and the grid — never positions, so motion
    /// alone does not bust it and a cut always does. Interior because every
    /// consumer reads connectivity through `&self`.
    connectivity_cache: std::cell::RefCell<Option<(u64, Connectivity)>>,
}

/// Equality is over the section's records, never its cache: two shells with
/// the same material, samples, and links are the same section however often
/// each has been read.
impl PartialEq for Shell {
    fn eq(&self, other: &Self) -> bool {
        self.material == other.material
            && self.cols == other.cols
            && self.rows == other.rows
            && self.spacing == other.spacing
            && self.thickness == other.thickness
            && self.positions == other.positions
            && self.previous == other.previous
            && self.rest == other.rest
            && self.clamped == other.clamped
            && self.boundary == other.boundary
            && self.links == other.links
            && self.damping == other.damping
            && self.crack_form == other.crack_form
            && self.iterations == other.iterations
    }
}

/// One load-path read over the section's own structural graph. A component is
/// supported when it reaches an anchor sample; `kappa` is the fraction of its
/// structural links that are intact, and an unanchored component is debris
/// whose provenance is inferred, never observed.
pub struct Support {
    pub components: Vec<Vec<usize>>,
    pub labels: Vec<usize>,
    pub anchored: Vec<bool>,
    /// 1 for a fully intact supported component, 0 for a released one.
    pub kappa: Vec<f32>,
    pub origin: Vec<Origin>,
}

impl Support {
    /// The components with no load path to an anchor: they are debris.
    pub fn released(&self) -> Vec<Vec<usize>> {
        self.components
            .iter()
            .zip(&self.anchored)
            .filter(|(_, anchored)| !**anchored)
            .map(|(component, _)| component.clone())
            .collect()
    }
}

/// One read of a shell's structural connectivity. Labels are per sample;
/// `held` is per component. The solver, the surface walk, the fragment set and
/// the release path all read this record.
#[derive(Clone, Debug, PartialEq)]
pub struct Connectivity {
    pub components: Vec<Vec<usize>>,
    pub labels: Vec<usize>,
    pub held: Vec<bool>,
}

impl Shell {
    /// A free slab: the same quadrature as a hanging sheet, no clamped row,
    /// and its own thickness. A wood panel is this section, not a second body
    /// model; its components, cut-consistent faces, and `UniaxialState` are
    /// the shell's.
    pub fn slab(
        material: MaterialSection,
        grid: [usize; 2],
        extent: [f32; 2],
        thickness: f32,
    ) -> Self {
        let mut shell = Self::hanging_rect(material, grid, extent);
        shell.clamped.fill(false);
        shell.boundary = Boundary::Rigid;
        shell.thickness = thickness;
        shell
    }

    /// A hanging cloth in the XY plane, clamped along the top row.
    pub fn hanging(material: MaterialSection, grid: usize, size: f32) -> Self {
        Self::hanging_rect(material, [grid, grid], [size, size])
    }

    /// A hanging rectangular cloth, clamped along the top row. The grid and the
    /// extent are the section's quadratature, not a type.
    pub fn hanging_rect(material: MaterialSection, grid: [usize; 2], extent: [f32; 2]) -> Self {
        let cols = grid[0].max(2);
        let rows = grid[1].max(2);
        let spacing_x = extent[0] / (cols - 1) as f32;
        let spacing_y = extent[1] / (rows - 1) as f32;
        let spacing = spacing_x.max(spacing_y).max(1.0e-6);
        let mut positions = Vec::with_capacity(cols * rows);
        let mut clamped = Vec::with_capacity(cols * rows);
        for row in 0..rows {
            for column in 0..cols {
                positions.push([column as f32 * spacing_x, row as f32 * spacing_y, 0.0]);
                clamped.push(row + 1 == rows);
            }
        }
        let rest = positions.clone();
        let mut links = Vec::new();
        let push = |a: usize, b: usize, kind: LinkKind, links: &mut Vec<ShellLink>| {
            let delta = [
                rest[a][0] - rest[b][0],
                rest[a][1] - rest[b][1],
                rest[a][2] - rest[b][2],
            ];
            let distance = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
            links.push(ShellLink {
                a,
                b,
                rest: distance,
                kind,
                state: UniaxialState::default(),
                failed: false,
            });
        };
        for row in 0..rows {
            for column in 0..cols {
                let index = row * cols + column;
                if column + 1 < cols {
                    push(index, index + 1, LinkKind::Structural, &mut links);
                }
                if row + 1 < rows {
                    push(index, index + cols, LinkKind::Structural, &mut links);
                    if column + 1 < cols {
                        push(index, index + cols + 1, LinkKind::Shear, &mut links);
                    }
                    if column > 0 {
                        push(index, index + cols - 1, LinkKind::Shear, &mut links);
                    }
                }
                if column + 2 < cols {
                    push(index, index + 2, LinkKind::Bending, &mut links);
                }
                if row + 2 < rows {
                    push(index, index + 2 * cols, LinkKind::Bending, &mut links);
                }
            }
        }
        Self {
            material,
            cols,
            rows,
            spacing,
            thickness: spacing * 0.2,
            positions,
            previous: rest.clone(),
            rest,
            clamped,
            boundary: Boundary::Membrane,
            links,
            // The material's damping, not a solver constant.
            damping: material.damping,
            crack_form: true,
            iterations: 16,
            connectivity_cache: std::cell::RefCell::new(None),
        }
    }

    /// Clamp the left and right columns: a banner under in-plane tension.
    pub fn clamp_columns(&mut self) {
        for row in 0..self.rows {
            self.clamped[row * self.cols] = true;
            self.clamped[row * self.cols + self.cols - 1] = true;
        }
    }

    /// Clamp the section's outer frame: the solver side of `Boundary::Rigid`.
    /// The interior is held by connectivity; a detached interior component is
    /// free by `held`, with no second release rule.
    pub fn clamp_frame(&mut self) {
        for row in 0..self.rows {
            self.clamped[row * self.cols] = true;
            self.clamped[row * self.cols + self.cols - 1] = true;
        }
        for column in 0..self.cols {
            self.clamped[column] = true;
            self.clamped[(self.rows - 1) * self.cols + column] = true;
        }
    }

    /// One clock tick. Gravity is the field's one gravity, supplied by the
    /// projection set; the shell owns no private constant. The returned report
    /// is the step's solver cost, aggregated by the projection set.
    ///
    /// Still air: the one field with no charts.
    pub fn step(&mut self, dt: f32, gravity: [f32; 3]) -> SolverReport {
        self.integrate(dt, gravity, &VelocityField::default())
    }

    /// One clock tick in the one velocity field. A sample a chart contains is
    /// carried by that medium: `advect` supplies the next velocity (drag toward
    /// the chart's motion, buoyancy along +y), which replaces the inertial
    /// velocity; the medium's drag is the loss there. A sample outside every
    /// chart — and every sample of an empty field — integrates exactly as
    /// `step`, with the material's own damping.
    pub fn step_with_flow(
        &mut self,
        dt: f32,
        gravity: [f32; 3],
        flow: &VelocityField,
    ) -> SolverReport {
        self.integrate(dt, gravity, flow)
    }

    /// The one projection step: the medium flow, gravity, the solver, and the
    /// one support in a single call. Free and clamped sections use it; the
    /// caller only chooses the support, never a private integration path.
    pub fn step_in_field(
        &mut self,
        dt: f32,
        gravity: [f32; 3],
        flow: &VelocityField,
        support: Option<&crate::projection::FieldSupport>,
    ) -> SolverReport {
        let report = self.step_with_flow(dt, gravity, flow);
        if let Some(support) = support {
            self.resolve_support(support);
        }
        report
    }

    fn integrate(&mut self, dt: f32, gravity: [f32; 3], flow: &VelocityField) -> SolverReport {
        if dt <= 0.0 {
            return SolverReport::default();
        }
        // The material's damping is the fiber's own loss; `damping` is
        // evaluated once, as before.
        let damping = 1.0 - self.damping * dt;
        for index in 0..self.positions.len() {
            if self.clamped[index] {
                self.positions[index] = self.rest[index];
                self.previous[index] = self.rest[index];
                continue;
            }
            let position = self.positions[index];
            let previous = self.previous[index];
            let mut next = [
                position[0] + (position[0] - previous[0]) * damping,
                position[1] + (position[1] - previous[1]) * damping + gravity[1] * dt * dt,
                position[2] + (position[2] - previous[2]) * damping,
            ];
            if flow.chart_at(position).is_some() {
                let velocity = [
                    (position[0] - previous[0]) / dt,
                    (position[1] - previous[1]) / dt,
                    (position[2] - previous[2]) / dt,
                ];
                let advected = flow.advect(position, velocity, dt);
                next = [
                    position[0] + advected[0] * dt,
                    position[1] + advected[1] * dt + gravity[1] * dt * dt,
                    position[2] + advected[2] * dt,
                ];
            }
            if !next.iter().all(|value| value.is_finite()) {
                next = position;
            }
            self.previous[index] = position;
            self.positions[index] = next;
        }
        // Damage reads the predicted strain before the constraint projection:
        // a solved link is at rest length and would hide the impact's stretch.
        self.damage(dt);
        // One connectivity read: structural failure defines the section's
        // components, and every constraint kind below obeys them.
        let connectivity = self.connectivity();
        // Solve until the membrane's own residual is below its elastic
        // resolution: a link stretch the material would read as damage is a
        // solver error, not a tear. The cap bounds the tear frame.
        let tolerance = (self.material.damage.yield_strain * 0.25).max(1.0e-6);
        let mut sweeps = 0u32;
        let mut residual = 0.0f32;
        let mut structural_residual = 0.0f32;
        let mut shear_residual = 0.0f32;
        for _ in 0..self.iterations {
            sweeps += 1;
            structural_residual = self.solve(LinkKind::Structural, &connectivity.labels);
            shear_residual = self.solve(LinkKind::Shear, &connectivity.labels);
            residual = structural_residual.max(shear_residual);
            // Bending is cosmetic stiffness, not the membrane's residual; it
            // gets every other sweep and keeps the structural budget.
            if sweeps % 2 == 0 {
                self.solve(LinkKind::Bending, &connectivity.labels);
            }
            if residual <= tolerance {
                break;
            }
        }
        SolverReport {
            sweeps,
            residual,
            structural_residual,
            shear_residual,
        }
    }

    /// One constraint sweep; returns the largest relative error left among
    /// the links of this kind. Structural links define the components; shear
    /// and bending are relations only inside one component (a link across a
    /// cut is not a weak spring, it is undefined).
    fn solve(&mut self, kind: LinkKind, labels: &[usize]) -> f32 {
        let stiffness = match kind {
            LinkKind::Structural => 1.0,
            LinkKind::Shear => 0.7,
            LinkKind::Bending => 0.08,
        };
        let mut error = 0.0f32;
        {
            for link in &mut self.links {
                if link.failed || link.kind != kind {
                    continue;
                }
                if kind != LinkKind::Structural && labels[link.a] != labels[link.b] {
                    continue;
                }
                let a = self.positions[link.a];
                let b = self.positions[link.b];
                let delta = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
                let length =
                    (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
                if length <= 1.0e-9 {
                    continue;
                }
                let difference = (length - link.rest) / length * stiffness;
                let correction = [
                    delta[0] * difference,
                    delta[1] * difference,
                    delta[2] * difference,
                ];
                let weight_a: f32 = if self.clamped[link.a] { 0.0 } else { 1.0 };
                let weight_b: f32 = if self.clamped[link.b] { 0.0 } else { 1.0 };
                let total = (weight_a + weight_b).max(1.0);
                for axis in 0..3 {
                    self.positions[link.a][axis] -= correction[axis] * weight_a / total;
                    self.positions[link.b][axis] += correction[axis] * weight_b / total;
                }
                error = error.max((length - link.rest).abs() / link.rest.max(1.0e-9));
            }
        }
        error
    }

    /// Structural strain drives shell damage through the one uniaxial law:
    /// plastic strain, dissipated work, damage, failed. The shell and the bulk
    /// read the same record and the same state; a tear is `failed`, not a
    /// scripted hole.
    fn damage(&mut self, _dt: f32) {
        let material = self.material;
        // The crack follows the damage form once a crack exists: nucleation
        // is the material's own law, and propagation weakens the high-form
        // links so the tear follows the ridge. The form is amplitude-
        // invariant; the coupling is the projection.
        let propagating = self.crack_form && self.links.iter().any(|link| link.failed);
        let forms = if propagating {
            self.damage_form()
        } else {
            Vec::new()
        };
        for link in &mut self.links {
            if link.failed || link.kind == LinkKind::Bending {
                continue;
            }
            let a = self.positions[link.a];
            let b = self.positions[link.b];
            let delta = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
            let length = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
            let strain = (length - link.rest) / link.rest.max(1.0e-9);
            let bias = |index: usize| -> f32 {
                forms.get(index).map_or(0.0, |form| {
                    (form[0] * form[0] + form[1] * form[1] + form[2] * form[2]).sqrt()
                })
            };
            // Propagation reads the form: a high-form link loses up to
            // `CRACK_FORM_COUPLING` of its fracture energy, so the tear runs
            // along the ridge once nucleation has happened.
            let form = bias(link.a).max(bias(link.b)).clamp(0.0, 1.0);
            if form > 0.0 {
                let mut local = material;
                local.damage.fracture_energy *= 1.0 - CRACK_FORM_COUPLING * form;
                link.state.step(&local, strain);
            } else {
                link.state.step(&material, strain);
            }
            if link.state.failed {
                link.failed = true;
            }
        }
    }

    /// The arrow's in-plane drag: a moving capsule pulls cloth samples inside
    /// its radius along its own direction. The contact acts on the sheet's
    /// plane (a graze), so the response is an in-plane pull and fold, not a
    /// radial out-of-plane bulge. The pull is bounded per step; the solver and
    /// the clamped edges supply the reaction that tears the sheet.
    /// A step whose free samples meet the one field support: a sample that
    /// enters a blocked cell is projected out through its nearest free face
    /// and loses its velocity. Clamped samples are the wall and are untouched.
    /// This is the same support the projectiles and the GI mask read.
    pub fn step_on_support(
        &mut self,
        dt: f32,
        gravity: [f32; 3],
        support: &crate::projection::FieldSupport,
    ) -> SolverReport {
        let report = self.step(dt, gravity);
        self.resolve_support(support);
        report
    }

    /// Project free samples out of the one support. The segment is marched at
    /// a quarter cell and the crossed cell face is the exit, so a fast sample
    /// cannot tunnel through a wall or floor.
    fn resolve_support(&mut self, support: &crate::projection::FieldSupport) {
        for index in 0..self.positions.len() {
            if self.clamped[index] {
                continue;
            }
            let point = self.positions[index];
            let previous = self.previous[index];
            let travel = [
                point[0] - previous[0],
                point[1] - previous[1],
                point[2] - previous[2],
            ];
            let distance = travel
                .iter()
                .fold(0.0f32, |worst, axis| worst.max(axis.abs()));
            // A fast sample can cross a whole cell between frames. March the
            // segment at a quarter cell and stop at the first blocked sample,
            // so the boundary is seen even when the endpoint is already
            // outside the support.
            let steps = ((distance / (support.cell * 0.24)).ceil() as usize).clamp(1, 128);
            let cell_of = |point: [f32; 3]| {
                [
                    ((point[0] - support.origin[0]) / support.cell).floor() as i32,
                    ((point[1] - support.origin[1]) / support.cell).floor() as i32,
                    ((point[2] - support.origin[2]) / support.cell).floor() as i32,
                ]
            };
            let mut last_cell = cell_of(previous);
            for step in 1..=steps {
                let fraction = step as f32 / steps as f32;
                let probe = [
                    previous[0] + travel[0] * fraction,
                    previous[1] + travel[1] * fraction,
                    previous[2] + travel[2] * fraction,
                ];
                let cell = cell_of(probe);
                let inside = !cell.iter().any(|value| *value < 0)
                    && (cell[0] as usize) < support.dims[0]
                    && (cell[1] as usize) < support.dims[1]
                    && (cell[2] as usize) < support.dims[2];
                if !inside || !support.blocked(cell) {
                    last_cell = cell;
                    continue;
                }
                let min = [
                    support.origin[0] + cell[0] as f32 * support.cell,
                    support.origin[1] + cell[1] as f32 * support.cell,
                    support.origin[2] + cell[2] as f32 * support.cell,
                ];
                // The face is the one the segment crossed, read from the cell
                // index change since the last free probe. Nearest-face
                // projection fails on a wide floor: a sample near the cell's
                // side exits sideways and stays below the ground. The crossed
                // face is exact and independent of the cell's aspect.
                let mut axis = 1;
                let mut entered = 0i32;
                let mut best = 0i32;
                for candidate in 0..3 {
                    let delta = cell[candidate] - last_cell[candidate];
                    if delta != 0 && delta.abs() >= best {
                        best = delta.abs();
                        axis = candidate;
                        entered = delta;
                    }
                }
                let skin = support.cell * 1.0e-3;
                let mut pushed = probe;
                pushed[axis] = if entered < 0 {
                    min[axis] + support.cell + skin
                } else if entered > 0 {
                    min[axis] - skin
                } else {
                    // The previous probe was already inside: leave by the
                    // nearest face.
                    let t = (probe[axis] - min[axis]) / support.cell;
                    if t < 0.5 {
                        min[axis] - skin
                    } else {
                        min[axis] + support.cell + skin
                    }
                };
                self.positions[index] = pushed;
                self.previous[index] = pushed;
                break;
            }
        }
    }

    /// Clear the samples a projectile crosses at a breach. The hole is the
    /// projectile's body, not only the failed-link disc: the crossed samples
    /// are pushed behind the boundary and every incident link fails, so a
    /// second projectile sees an open path.
    pub fn breach(&mut self, a: [f32; 3], b: [f32; 3], radius: f32, push: [f32; 3]) -> usize {
        let mut crossed = vec![false; self.positions.len()];
        let mut cleared = 0usize;
        for index in 0..self.positions.len() {
            let point = self.positions[index];
            let (closest, _) = closest_on_segment(point, a, b);
            let dx = point[0] - closest[0];
            let dy = point[1] - closest[1];
            let dz = point[2] - closest[2];
            if dx * dx + dy * dy + dz * dz <= radius * radius {
                crossed[index] = true;
                cleared += 1;
                self.clamped[index] = false;
                for axis in 0..3 {
                    self.positions[index][axis] += push[axis];
                    self.previous[index][axis] += push[axis];
                }
            }
        }
        for link in &mut self.links {
            if crossed[link.a] || crossed[link.b] {
                link.failed = true;
            }
        }
        cleared
    }

    /// Inject a smooth Gaussian momentum wave into unclamped samples of a
    /// membrane through Verlet inertia, letting the shell's own constraint
    /// solver and damage law propagate ripples, folds, and secondary strain.
    pub fn impulse_wave(
        &mut self,
        center: [f32; 3],
        direction: [f32; 3],
        radius: f32,
        speed_impulse: f32,
        dt: f32,
    ) -> usize {
        if radius <= 1.0e-6 || dt <= 0.0 || speed_impulse <= 0.0 {
            return 0;
        }
        let dlen = (direction[0] * direction[0]
            + direction[1] * direction[1]
            + direction[2] * direction[2])
            .sqrt()
            .max(1.0e-9);
        let dir = [direction[0] / dlen, direction[1] / dlen, direction[2] / dlen];
        let inv_r2 = 1.0 / (radius * radius);
        let max_step = 0.24 * self.spacing.max(1.0e-4);
        let mut touched = 0usize;
        for index in 0..self.positions.len() {
            if self.clamped[index] {
                continue;
            }
            let p = self.positions[index];
            let dx = p[0] - center[0];
            let dy = p[1] - center[1];
            let dz = p[2] - center[2];
            let d2 = dx * dx + dy * dy + dz * dz;
            if d2 >= radius * radius {
                continue;
            }
            let w = (1.0 - d2 * inv_r2).max(0.0);
            let gaussian = w * w * (-2.6 * d2 * inv_r2).exp();
            let step = (speed_impulse * dt * gaussian).min(max_step);
            // Pure forward Verlet wave pulse (no radial blow-out or position teleport).
            for axis in 0..3 {
                self.previous[index][axis] -= dir[axis] * step;
            }
            touched += 1;
        }
        // Deposit purely elastic strain onto links inside the wave front so
        // the Active Information needles and shader strain form track the real
        // ripple without shattering the entire sheet into a ring.
        let elastic_cap = (self.material.damage.yield_strain * 0.72).max(0.008);
        for link in &mut self.links {
            if link.failed || link.kind == LinkKind::Bending {
                continue;
            }
            let mx = (self.positions[link.a][0] + self.positions[link.b][0]) * 0.5 - center[0];
            let my = (self.positions[link.a][1] + self.positions[link.b][1]) * 0.5 - center[1];
            let mz = (self.positions[link.a][2] + self.positions[link.b][2]) * 0.5 - center[2];
            let d2 = mx * mx + my * my + mz * mz;
            if d2 >= radius * radius {
                continue;
            }
            let w = (1.0 - d2 * inv_r2).max(0.0);
            let pulse_strain = ((speed_impulse * dt / self.spacing.max(1.0e-4)) * w * w * 0.25)
                .min(elastic_cap);
            link.state.strain = link.state.strain.max(pulse_strain);
        }
        touched
    }

    /// Peak Verlet sample speed (m/s) across unclamped nodes. Used by the
    /// unified `Enfolded ⇄ Unfolded` lifecycle to detect honest rest state.
    pub fn peak_speed(&self, dt: f32) -> f32 {
        if dt <= 1.0e-6 {
            return 0.0;
        }
        let mut max_d2 = 0.0f32;
        for i in 0..self.positions.len().min(self.previous.len()) {
            if self.clamped.get(i).copied().unwrap_or(false) {
                continue;
            }
            let p = self.positions[i];
            let q = self.previous[i];
            let dx = p[0] - q[0];
            let dy = p[1] - q[1];
            let dz = p[2] - q[2];
            let d2 = dx * dx + dy * dy + dz * dz;
            if d2 > max_d2 {
                max_d2 = d2;
            }
        }
        max_d2.sqrt() / dt
    }

    /// Compute the dominant tear seam direction from degree-0 Bohm–Hiley active
    /// information `Q = -∇²R / R` over the sheet's local coherence amplitude
    /// `R(x) = 1 / (1 + 20 * strain(x))` (the same Laplacian potential law as
    /// `StructureField::active_information_q`). Projects onto the sheet's own
    /// woven warp/weft axes so rips part cleanly along fibers rather than
    /// carving stair-stepped diagonal blocks across the mesh.
    pub fn active_information_tear_axis(&self, center: [f32; 3]) -> [f32; 3] {
        let cols = self.cols;
        let rows = self.rows;
        if cols < 4 || rows < 4 || self.positions.len() < cols * rows {
            return [0.0, 1.0, 0.0];
        }
        let n = self.positions.len();
        let mut r = vec![1.0f32; n];
        for link in &self.links {
            if link.failed || link.kind == LinkKind::Bending {
                continue;
            }
            let atten = 1.0 / (1.0 + 20.0 * link.state.strain.abs());
            if link.a < n {
                r[link.a] = r[link.a].min(atten);
            }
            if link.b < n {
                r[link.b] = r[link.b].min(atten);
            }
        }
        // Evaluate degree-0 Bohm–Hiley quantum potential Q = -∇²R / R on interior nodes.
        let mut q = vec![0.0f32; n];
        for row in 1..rows - 1 {
            for col in 1..cols - 1 {
                let i = row * cols + col;
                let avg = 0.25 * (r[i - 1] + r[i + 1] + r[i - cols] + r[i + cols]);
                let laplacian = avg - r[i];
                q[i] = -laplacian / r[i].max(1.0e-3);
            }
        }
        // Accumulate |∂Q/∂u| vs |∂Q/∂v| weighted near the impact locus.
        let radius2 = (self.spacing * 5.0).powi(2).max(0.05);
        let mut q_u = 0.0f32;
        let mut q_v = 0.0f32;
        for row in 2..rows - 2 {
            for col in 2..cols - 2 {
                let i = row * cols + col;
                let p = self.positions[i];
                let d2 = (p[0] - center[0]).powi(2)
                    + (p[1] - center[1]).powi(2)
                    + (p[2] - center[2]).powi(2);
                if d2 > radius2 {
                    continue;
                }
                let du = (q[i + 1] - q[i - 1]).abs();
                let dv = (q[i + cols] - q[i - cols]).abs();
                let w = 1.0 - d2 / radius2;
                q_u += du * w;
                q_v += dv * w;
            }
        }
        // Pick the sheet's woven axis aligned with the steepest active-information
        // gradient `|∇Q|` (zero arbitrary bias: intact sheets follow tension,
        // while rippled sheets couple successive tears through the one field).
        if q_v > q_u {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 1.0, 0.0]
        }
    }

    /// Nucleate a clean woven stress rip across a tensioned membrane centered
    /// at `center`, oriented along the active-information seam `axis`. Snaps
    /// strictly to a single woven column/row seam (zero zig-zag Z-tetris
    /// holes) and parts the fabric lips into a billowing almond opening via
    /// smooth Verlet inertia.
    pub fn nucleate_tear(
        &mut self,
        center: [f32; 3],
        direction: [f32; 3],
        axis: [f32; 3],
        slit_half_len: f32,
        _seed: u32,
        dt: f32,
    ) -> usize {
        if slit_half_len <= 1.0e-6 {
            return 0;
        }
        let dlen = (direction[0] * direction[0]
            + direction[1] * direction[1]
            + direction[2] * direction[2])
            .sqrt()
            .max(1.0e-9);
        let dir = [direction[0] / dlen, direction[1] / dlen, direction[2] / dlen];
        let vertical = axis[1].abs() >= axis[0].abs();
        let (ax, perp) = if vertical {
            ([0.0f32, 1.0, 0.0], [1.0f32, 0.0, 0.0])
        } else {
            ([1.0f32, 0.0, 0.0], [0.0f32, 1.0, 0.0])
        };

        // Pick the single cell seam that brackets `center` so the impact point
        // lies strictly inside the slit opening (zero off-by-one jog).
        let mut best_col = 1usize;
        let mut best_row = 1usize;
        let mut best_d2 = f32::INFINITY;
        for row in 1..self.rows.saturating_sub(2) {
            for col in 1..self.cols.saturating_sub(2) {
                let a = self.positions[row * self.cols + col];
                let d = self.positions[(row + 1) * self.cols + col + 1];
                let mx = 0.5 * (a[0] + d[0]) - center[0];
                let my = 0.5 * (a[1] + d[1]) - center[1];
                let mz = 0.5 * (a[2] + d[2]) - center[2];
                let d2 = mx * mx + my * my + mz * mz;
                if d2 < best_d2 {
                    best_d2 = d2;
                    best_col = col;
                    best_row = row;
                }
            }
        }
        let seam_coord = if vertical {
            let a = self.positions[best_row * self.cols + best_col][0];
            let b = self.positions[best_row * self.cols + best_col + 1][0];
            0.5 * (a + b)
        } else {
            let a = self.positions[best_row * self.cols + best_col][1];
            let b = self.positions[(best_row + 1) * self.cols + best_col][1];
            0.5 * (a + b)
        };
        let seam_center = if vertical {
            [seam_coord, center[1], center[2]]
        } else {
            [center[0], seam_coord, center[2]]
        };

        let mut failed = 0usize;
        for link in &mut self.links {
            if link.failed || link.kind == LinkKind::Bending {
                continue;
            }
            let (lo, hi) = (link.a.min(link.b), link.a.max(link.b));
            let c_lo = lo % self.cols;
            let r_lo = lo / self.cols;
            let c_hi = hi % self.cols;
            let r_hi = hi / self.cols;
            let crosses_seam = if vertical {
                c_lo == best_col && c_hi == best_col + 1 && (r_lo == r_hi || r_lo.abs_diff(r_hi) == 1)
            } else {
                r_lo == best_row && r_hi == best_row + 1 && (c_lo == c_hi || c_lo.abs_diff(c_hi) == 1)
            };
            if !crosses_seam {
                continue;
            }
            let mid = [
                0.5 * (self.positions[lo][0] + self.positions[hi][0]) - seam_center[0],
                0.5 * (self.positions[lo][1] + self.positions[hi][1]) - seam_center[1],
                0.5 * (self.positions[lo][2] + self.positions[hi][2]) - seam_center[2],
            ];
            let along = mid[0] * ax[0] + mid[1] * ax[1] + mid[2] * ax[2];
            if along.abs() <= slit_half_len {
                link.failed = true;
                link.state.failed = true;
                link.state.damage = 1.0;
                failed += 1;
            }
        }
        // Smooth Gaussian-bell Verlet lip opening + curling tent billow so the
        // puncture blossoms organically and ripples outward across the sheet.
        let along_span = (slit_half_len * 1.85).max(self.spacing * 2.4);
        let across_span = (self.spacing * 4.8).max(0.22);
        let lip_cap = 0.46 * self.spacing.max(1.0e-4);
        for index in 0..self.positions.len() {
            if self.clamped[index] {
                continue;
            }
            let rx = self.positions[index][0] - seam_center[0];
            let ry = self.positions[index][1] - seam_center[1];
            let rz = self.positions[index][2] - seam_center[2];
            let along = rx * ax[0] + ry * ax[1] + rz * ax[2];
            let across = rx * perp[0] + ry * perp[1] + rz * perp[2];
            if along.abs() > along_span || across.abs() > across_span {
                continue;
            }
            let aw = 1.0 - (along.abs() / along_span).min(1.0);
            let cw = 1.0 - (across.abs() / across_span).min(1.0);
            let bell = aw * aw * (3.0 - 2.0 * aw) * cw * cw;
            let sign = if across >= 0.0 { 1.0 } else { -1.0 };
            let sep = lip_cap * bell;
            let billow = (3.8 * dt * bell).min(0.45 * self.spacing);
            for axis_i in 0..3 {
                self.previous[index][axis_i] -=
                    perp[axis_i] * sign * sep + dir[axis_i] * billow;
            }
        }
        if failed > 0 {
            *self.connectivity_cache.borrow_mut() = None;
        }
        failed
    }

    /// Brittle wall spall fracture: clears a jagged inner breach aperture and
    /// splits the surrounding fracture ring along radial & concentric crack
    /// lines into connected shards that detach and carry Verlet momentum out
    /// of the wall through the one support law.
    #[allow(clippy::too_many_arguments)]
    pub fn fracture_spall(
        &mut self,
        center: [f32; 3],
        direction: [f32; 3],
        hole_radius: f32,
        spall_radius: f32,
        push: [f32; 3],
        eject_speed: f32,
        seed: u32,
        dt: f32,
    ) -> usize {
        let count = self.positions.len();
        let dlen = (direction[0] * direction[0]
            + direction[1] * direction[1]
            + direction[2] * direction[2])
            .sqrt()
            .max(1.0e-9);
        let dir = [direction[0] / dlen, direction[1] / dlen, direction[2] / dlen];
        let mut inside_hole = vec![false; count];
        let mut cleared = 0usize;
        let radial_mod = |dx: f32, dy: f32| -> f32 {
            let ang = dy.atan2(dx);
            let s = seed as f32 * 0.17;
            1.0 + 0.18 * (ang * 5.0 + s).sin() + 0.11 * (ang * 9.0 - s * 1.4).cos()
        };
        for index in 0..count {
            let p = self.positions[index];
            let dx = p[0] - center[0];
            let dy = p[1] - center[1];
            let dz = p[2] - center[2];
            let dist = (dx * dx + dy * dy + dz * dz).sqrt();
            let rmod = radial_mod(dx, dy);
            if dist <= hole_radius * rmod {
                inside_hole[index] = true;
                cleared += 1;
                self.clamped[index] = false;
                for axis in 0..3 {
                    self.positions[index][axis] += push[axis];
                    self.previous[index][axis] += push[axis];
                }
            } else if dist <= spall_radius * rmod {
                // Spall zone breaks free of the clamped frame so its connected
                // radial/ring sectors detach into falling masonry shards.
                self.clamped[index] = false;
            }
        }
        // Fail links entering the inner aperture AND radial/concentric crack
        // seams across the spall ring so intact multi-triangle masonry chunks
        // cleanly break loose around the jagged rim instead of turning to dust.
        let sectors = 7.0f32;
        let spall_mid = (hole_radius + spall_radius) * 0.5;
        let crack_sector = |p: [f32; 3]| -> (i32, i32) {
            let dx = p[0] - center[0];
            let dy = p[1] - center[1];
            let dist = (dx * dx + dy * dy).sqrt();
            let ang = dy.atan2(dx) + std::f32::consts::PI;
            let s = (ang / std::f32::consts::TAU * sectors + (seed as f32 * 0.031)).floor() as i32;
            let ring = if dist < spall_mid * radial_mod(dx, dy) {
                0
            } else if dist < spall_radius * radial_mod(dx, dy) {
                1
            } else {
                2
            };
            (s, ring)
        };
        for link in &mut self.links {
            if link.failed {
                continue;
            }
            if inside_hole[link.a] || inside_hole[link.b] {
                link.failed = true;
                link.state.failed = true;
                link.state.damage = 1.0;
                continue;
            }
            let (sa, ra) = crack_sector(self.positions[link.a]);
            let (sb, rb) = crack_sector(self.positions[link.b]);
            if (ra < 2 || rb < 2) && (sa != sb || ra != rb) {
                link.failed = true;
                link.state.failed = true;
                link.state.damage = 1.0;
            }
        }
        *self.connectivity_cache.borrow_mut() = None;
        self.release_detached_components();
        // Seed outward/forward ejection inertia on detached spall chunks so
        // they physically burst away from the impact along the shot momentum.
        if dt > 0.0 && eject_speed > 0.0 {
            let connectivity = self.connectivity();
            for (component, held) in connectivity.components.iter().zip(&connectivity.held) {
                if *held || component.len() < 2 {
                    continue;
                }
                let mut com = [0.0f32; 3];
                for &idx in component {
                    for axis in 0..3 {
                        com[axis] += self.positions[idx][axis];
                    }
                }
                let inv = 1.0 / component.len() as f32;
                for axis in 0..3 {
                    com[axis] *= inv;
                }
                let rdx = com[0] - center[0];
                let rdy = com[1] - center[1];
                let rlen = (rdx * rdx + rdy * rdy).sqrt().max(1.0e-3);
                let hash = ((component[0] as u32).wrapping_mul(2654435761) ^ seed) as f32
                    / u32::MAX as f32;
                let side_sign = if hash > 0.35 { 1.0 } else { -0.45 };
                let speed = eject_speed * (0.55 + 0.65 * hash);
                let vel = [
                    dir[0] * speed * side_sign + (rdx / rlen) * (1.2 + 0.8 * hash),
                    dir[1] * speed * side_sign + (rdy / rlen) * (0.8 + 0.6 * hash) + 0.8,
                    dir[2] * speed * side_sign,
                ];
                for &idx in component {
                    for axis in 0..3 {
                        self.previous[idx][axis] = self.positions[idx][axis] - vel[axis] * dt;
                    }
                }
            }
        }
        cleared
    }

    /// Sever every structural link that crosses a plane. A cut divides the
    /// section; it does not erase the cut line. The plane is the cut's
    /// geometry, not a material or a game event.
    pub fn sever(&mut self, point: [f32; 3], normal: [f32; 3]) -> usize {
        let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2])
            .sqrt()
            .max(1.0e-9);
        let normal = [normal[0] / length, normal[1] / length, normal[2] / length];
        let offset = point[0] * normal[0] + point[1] * normal[1] + point[2] * normal[2];
        let side = |index: usize| {
            self.positions[index][0] * normal[0]
                + self.positions[index][1] * normal[1]
                + self.positions[index][2] * normal[2]
                - offset
        };
        let mut severed = 0usize;
        for link in &mut self.links {
            if link.failed {
                continue;
            }
            // A cut severs every relation that crosses it, not just the
            // structural set; connectivity still reads the structural links.
            if side(link.a) * side(link.b) < 0.0 {
                link.failed = true;
                severed += 1;
            }
        }
        severed
    }

    /// The components a tear has detached from the section's frame. Tenure is
    /// the one connectivity record: a component without a clamped sample is
    /// free.
    pub fn released_components(&self) -> Vec<Vec<usize>> {
        let connectivity = self.connectivity();
        connectivity
            .components
            .into_iter()
            .zip(connectivity.held)
            .filter(|(_, held)| !held)
            .map(|(component, _)| component)
            .collect()
    }

    /// Release the clamps of components that no longer reach the slab's outer
    /// frame. A wall is held at its boundary; once a tear detaches an interior
    /// component it is free, and the one clock moves it.
    pub fn release_detached_components(&mut self) -> usize {
        // One tenure: a component `held` by the section's boundary stays
        // clamped; a released component's clamp cache is cleared so the same
        // record drives its motion.
        let connectivity = self.connectivity();
        let mut released = 0usize;
        for (component, held) in connectivity.components.iter().zip(connectivity.held) {
            if held {
                continue;
            }
            for &index in component {
                if self.clamped[index] {
                    self.clamped[index] = false;
                    released += 1;
                }
            }
        }
        released
    }

    pub fn contact_capsule(
        &mut self,
        a: [f32; 3],
        b: [f32; 3],
        radius: f32,
        velocity: [f32; 3],
        strain: f32,
        dt: f32,
    ) -> usize {
        let shaft_radius = radius;
        let patch_radius = radius;
        // The coupling is the cloth record's field, not a solver argument.
        let friction = self.material.friction;
        // Two scales: the shaft's cross-section separates fibers; the momentum
        // lives in the patch it meets. The patch is the sampling footprint or
        // one support cell, whichever is larger.
        let footprint = patch_radius.max(self.spacing);
        let speed =
            (velocity[0] * velocity[0] + velocity[1] * velocity[1] + velocity[2] * velocity[2])
                .sqrt();
        // The drag is a CFL-bounded transport: one contact step moves a sample
        // at most half a link, so a fast projectile couples through the solver
        // instead of teleporting a sample out of its rest neighbourhood.
        let travel = speed * friction * dt;
        let bound = if travel > 0.5 * self.spacing {
            0.5 * self.spacing / travel
        } else {
            1.0
        };
        for index in 0..self.positions.len() {
            if self.clamped[index] {
                continue;
            }
            let point = self.positions[index];
            let (closest, _) = closest_on_segment(point, a, b);
            let offset = [
                point[0] - closest[0],
                point[1] - closest[1],
                point[2] - closest[2],
            ];
            let distance =
                (offset[0] * offset[0] + offset[1] * offset[1] + offset[2] * offset[2]).sqrt();
            if distance >= footprint {
                continue;
            }
            let pull = friction * dt * (1.0 - distance / footprint) * bound;
            for axis in 0..3 {
                self.positions[index][axis] += velocity[axis] * pull;
            }
        }
        // A rigid shaft displaces the fibers it passes through by its own
        // radius. That separation is a real stretch of the links around it;
        // the next step's damage read decides whether the material tears. No
        // link is failed here, and the displacement is the section's geometry
        // (not a CFL transport), so a wide ball opens a wide hole.
        for index in 0..self.positions.len() {
            if self.clamped[index] {
                continue;
            }
            let point = self.positions[index];
            let (closest, _) = closest_on_segment(point, a, b);
            let offset = [
                point[0] - closest[0],
                point[1] - closest[1],
                point[2] - closest[2],
            ];
            let distance =
                (offset[0] * offset[0] + offset[1] * offset[1] + offset[2] * offset[2]).sqrt();
            if distance >= shaft_radius || distance <= 1.0e-6 {
                continue;
            }
            // The geometric separation is CFL-bounded: one contact step may not
            // move a sample more than half a link.
            let push = (shaft_radius - distance).min(0.5 * self.spacing);
            for axis in 0..3 {
                self.positions[index][axis] += offset[axis] / distance * push;
            }
        }
        // The same contact strains the links it crosses: the patch's energy is
        // the `UniaxialState` step, so a wide, heavy section fails more links
        // than a thin one even when the bounded displacement is one cell.
        // The contact is an impulse, not only an energy density: the fiber
        // velocity changes over one step, so the link strain is the reaction
        // travel over the link length. This is what opens a ball-sized hole
        // instead of an energy-threshold dent.
        let reaction_speed =
            (velocity[0] * velocity[0] + velocity[1] * velocity[1] + velocity[2] * velocity[2])
                .sqrt();
        let strain = strain.max(reaction_speed * dt / self.spacing.max(1.0e-6));
        let mut failed = 0usize;
        if strain > 0.0 {
            for link in &mut self.links {
                if link.kind != LinkKind::Structural || link.failed {
                    continue;
                }
                let midpoint = [
                    (self.positions[link.a][0] + self.positions[link.b][0]) * 0.5,
                    (self.positions[link.a][1] + self.positions[link.b][1]) * 0.5,
                    (self.positions[link.a][2] + self.positions[link.b][2]) * 0.5,
                ];
                let (closest, _) = closest_on_segment(midpoint, a, b);
                let offset = [
                    midpoint[0] - closest[0],
                    midpoint[1] - closest[1],
                    midpoint[2] - closest[2],
                ];
                if offset[0] * offset[0] + offset[1] * offset[1] + offset[2] * offset[2]
                    > patch_radius * patch_radius
                {
                    continue;
                }
                link.state.step(&self.material, strain);
                if link.state.failed && !link.failed {
                    link.failed = true;
                    failed += 1;
                }
            }
        }
        failed
    }

    pub fn failed_links(&self) -> usize {
        self.links.iter().filter(|link| link.failed).count()
    }

    /// The section's faces, partitioned by damage: the intact surface and the
    /// faces bordering a severed structural edge. The two sets are disjoint and
    /// cover every cell face, so publishing both keeps the tear a transition of
    /// the same quadrature rather than a vanishing hole.
    pub fn surface_and_fragments(&self) -> (Vec<[[f32; 3]; 3]>, Vec<[[f32; 3]; 3]>) {
        let mut intact = Vec::with_capacity((self.cols - 1) * (self.rows - 1) * 2);
        let mut fragments = Vec::with_capacity(intact.capacity() / 8);
        self.for_each_face(|fragment, _anchor, triangle| {
            if fragment {
                fragments.push(triangle);
            } else {
                intact.push(triangle);
            }
        });
        (intact, fragments)
    }

    /// Visit every emitted face as `(fragment, anchor, triangle)`. The rule is
    /// one cut policy: a face whose structural boundary is intact is surface;
    /// a face touching a severed link is the hole; a face in an unheld
    /// component is a fragment. No half-cell slivers, no per-material branch.
    fn for_each_face(&self, mut visit: impl FnMut(bool, usize, [[f32; 3]; 3])) {
        self.for_each_face_indices(|fragment, anchor, corners| {
            visit(
                fragment,
                anchor,
                corners.map(|sample| self.positions[sample]),
            );
        });
    }

    fn for_each_face_with(
        &self,
        connectivity: &Connectivity,
        mut visit: impl FnMut(bool, usize, [[f32; 3]; 3]),
    ) {
        self.for_each_face_indices_with(connectivity, |fragment, anchor, corners| {
            visit(
                fragment,
                anchor,
                corners.map(|sample| self.positions[sample]),
            );
        });
    }

    /// Visit every emitted face with its corner sample indices. The indices let
    /// a consumer read the rest configuration, so a material coordinate stays
    /// attached to the section instead of to its deformed world position.
    fn for_each_face_indices(&self, mut visit: impl FnMut(bool, usize, [usize; 3])) {
        self.with_connectivity(|connectivity| {
            self.for_each_face_indices_with(connectivity, |fragment, anchor, corners| {
                visit(fragment, anchor, corners);
            });
        });
    }

    fn for_each_face_indices_with(
        &self,
        connectivity: &Connectivity,
        mut visit: impl FnMut(bool, usize, [usize; 3]),
    ) {
        let mut severed = vec![false; self.cols * self.rows * 2];
        for link in &self.links {
            if !link.failed || link.kind != LinkKind::Structural {
                continue;
            }
            let (a, b) = (link.a.min(link.b), link.a.max(link.b));
            if b == a + 1 {
                severed[a * 2] = true;
            } else if b == a + self.cols {
                severed[a * 2 + 1] = true;
            }
        }
        // The same record the solver reads: a component with a clamped
        // sample is held by the scene, a component without one is torn free.
        // The same record the solver reads: a component with a clamped
        // sample is held by the scene, a component without one is torn free.
        // The cut-rim band is emitted only for a link whose bodies are still
        // one component (see `rim_tris_keyed_with`); a band across a separated
        // cut stretched into a fan of slivers (the cannonball tear).
        for row in 0..self.rows - 1 {
            for column in 0..self.cols - 1 {
                let a = row * self.cols + column;
                let b = a + 1;
                let c = a + self.cols;
                let d = c + 1;
                // Top face: structural edges a-b and a-c share a.
                let free = connectivity.labels[a] != usize::MAX
                    && !connectivity.held[connectivity.labels[a]];
                if free || (!severed[a * 2] && !severed[a * 2 + 1]) {
                    visit(free, a, [a, c, b]);
                }
                // Bottom face: structural edges b-d and c-d share d.
                let free = connectivity.labels[d] != usize::MAX
                    && !connectivity.held[connectivity.labels[d]];
                if free || (!severed[b * 2 + 1] && !severed[c * 2]) {
                    visit(free, d, [b, c, d]);
                }
            }
        }
    }

    /// Triangles and bounds of each connected piece, in section coordinates.
    /// The traversal is the same one `surface_and_fragments` uses: a piece
    /// carries its **cut-consistent boundary sub-triangles**, anchored on its
    /// side of the severed link, so the piece range follows the cut at half a
    /// cell rather than stopping at the last intact cell. Fully detached faces
    /// remain the fragment set and are published separately.
    pub fn piece_tris(&self) -> Vec<(Vec<[[f32; 3]; 3]>, ([f32; 3], [f32; 3]))> {
        self.piece_tris_keyed()
            .into_iter()
            .map(|(_, triangles, bounds)| (triangles, bounds))
            .collect()
    }

    /// The cut boundary closed into the section's thickness: one quad per
    /// severed structural link, extruded along `normal` by `thickness`. The rim
    /// is attached to the component that owns the edge, so a rigid shard carries
    /// its own cut face. This is the one thickness method for every section.
    /// The sheet's rest normal: the plane its quadrature spans. Thickness and
    /// rim closure are published along this one normal, not a per-call vector.
    pub fn rest_normal(&self) -> [f32; 3] {
        if self.cols < 2 || self.rows < 2 {
            return [0.0, 0.0, 1.0];
        }
        let a = self.rest[0];
        let b = self.rest[1];
        let c = self.rest[self.cols];
        let e1 = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
        let e2 = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
        let n = [
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ];
        let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if length <= 1.0e-12 {
            return [0.0, 0.0, 1.0];
        }
        [n[0] / length, n[1] / length, n[2] / length]
    }

    /// The one operator's strain form at each sample: the world-space gradient
    /// of the link strain, measured by `form::sample` on the sheet's own
    /// parametric axes. Uniform strain scaling leaves it unchanged; a flat
    /// sheet is zero. The returned vector is `direction * (|curvature| / (1 +
    /// |curvature|))`, so its magnitude is bounded by one. The renderer
    /// projects it as the crease direction.
    pub fn strain_form(&self) -> Vec<[f32; 3]> {
        self.section_form(&self.section_scalar(|link| link.state.strain))
    }

    /// The damage form: the same one operator over the accumulated link
    /// damage. The crack path reads it; a flat damage field has no form.
    pub fn damage_form(&self) -> Vec<[f32; 3]> {
        self.section_form(&self.section_scalar(|link| link.state.damage))
    }

    /// Average one link scalar onto its two samples. The section operator
    /// reads this vertex field, not a second per-link history.
    fn section_scalar(&self, read: impl Fn(&ShellLink) -> f32) -> Vec<f32> {
        let count = self.positions.len();
        let mut local = vec![0.0f32; count];
        let mut samples = vec![0usize; count];
        for link in &self.links {
            let value = read(link);
            for index in [link.a, link.b] {
                if index < count {
                    local[index] += value;
                    samples[index] += 1;
                }
            }
        }
        for (value, samples) in local.iter_mut().zip(&samples) {
            if *samples > 0 {
                *value /= *samples as f32;
            }
        }
        local
    }

    /// The one form measurement over a vertex field. Amplitude scaling leaves
    /// it unchanged; a flat field is zero.
    fn section_form(&self, local: &[f32]) -> Vec<[f32; 3]> {
        let count = self.positions.len();
        if count == 0 || local.len() != count {
            return Vec::new();
        }
        let cols = self.cols.max(2);
        let rows = self.rows.max(2);
        let axis = |left: usize, right: usize, spacing: f32| -> Option<FormAxis> {
            let (left, right) = (local.get(left).copied(), local.get(right).copied());
            match (left, right) {
                (Some(left), Some(right)) => Some(FormAxis::new(left, right, spacing)),
                _ => None,
            }
        };
        (0..count)
            .map(|index| {
                let row = index / cols;
                let column = index % cols;
                let left = if column > 0 { index - 1 } else { index };
                let right = if column + 1 < cols { index + 1 } else { index };
                let down = if row > 0 { index - cols } else { index };
                let up = if row + 1 < rows { index + cols } else { index };
                let spacing_x = (self.rest[index][0] - self.rest[right][0])
                    .abs()
                    .max((self.rest[index][0] - self.rest[left][0]).abs())
                    .max(1.0e-6);
                let spacing_y = (self.rest[index][1] - self.rest[up][1])
                    .abs()
                    .max((self.rest[index][1] - self.rest[down][1]).abs())
                    .max(1.0e-6);
                let form = form::sample(
                    local[index],
                    [
                        axis(left, right, spacing_x),
                        axis(down, up, spacing_y),
                        None,
                    ],
                    1.0e-6,
                );
                let direction = form.direction();
                let weight = form.curvature.abs() / (1.0 + form.curvature.abs());
                [
                    direction[0] * weight,
                    direction[1] * weight,
                    direction[2] * weight,
                ]
            })
            .collect()
    }

    pub fn rim_tris_keyed(
        &self,
        normal: [f32; 3],
        thickness: f32,
    ) -> Vec<(usize, Vec<[[f32; 3]; 3]>)> {
        self.with_connectivity(|connectivity| {
            self.rim_tris_keyed_with(connectivity, normal, thickness)
        })
    }

    /// `rim_tris_keyed` over a connectivity the caller already read: one
    /// topology read serves the partition, the rims, and the face walk.
    pub fn rim_tris_keyed_with(
        &self,
        connectivity: &Connectivity,
        normal: [f32; 3],
        thickness: f32,
    ) -> Vec<(usize, Vec<[[f32; 3]; 3]>)> {
        if thickness <= 1.0e-6 {
            return Vec::new();
        }
        let mut rims: std::collections::BTreeMap<usize, Vec<[[f32; 3]; 3]>> =
            std::collections::BTreeMap::new();
        for link in &self.links {
            if !link.failed || link.kind != LinkKind::Structural {
                continue;
            }
            let label = connectivity.labels[link.a];
            if label == usize::MAX || label != connectivity.labels[link.b] {
                // A link whose two bodies have separated is an open cut, not a
                // thickness band. Spanning the gap with a rim quad stretched it
                // into a fan of slivers when the ball dragged the flap away.
                continue;
            }
            let key = connectivity.components[label]
                .iter()
                .copied()
                .min()
                .unwrap_or(link.a);
            let p0 = self.positions[link.a];
            let p1 = self.positions[link.b];
            let q0 = [
                p0[0] + normal[0] * thickness,
                p0[1] + normal[1] * thickness,
                p0[2] + normal[2] * thickness,
            ];
            let q1 = [
                p1[0] + normal[0] * thickness,
                p1[1] + normal[1] * thickness,
                p1[2] + normal[2] * thickness,
            ];
            let rim = rims.entry(key).or_default();
            rim.push([p0, p1, q1]);
            rim.push([p0, q1, q0]);
        }
        rims.into_iter().collect()
    }

    /// `piece_tris` with each piece's component key (its lowest sample index),
    /// so a consumer can bind state to a piece without matching bounds.
    pub fn piece_tris_keyed(&self) -> Vec<(usize, Vec<[[f32; 3]; 3]>, ([f32; 3], [f32; 3]))> {
        self.with_connectivity(|connectivity| self.piece_tris_keyed_with(connectivity))
    }

    /// `piece_tris_keyed` over a connectivity the caller already read.
    pub fn piece_tris_keyed_with(
        &self,
        connectivity: &Connectivity,
    ) -> Vec<(usize, Vec<[[f32; 3]; 3]>, ([f32; 3], [f32; 3]))> {
        let components = &connectivity.components;
        let label = &connectivity.labels;
        let mut pieces: Vec<(Vec<[[f32; 3]; 3]>, ([f32; 3], [f32; 3]))> = components
            .iter()
            .map(|_| (Vec::new(), ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3])))
            .collect();
        // Every component is a piece: a held body and a free shard are both
        // regions of the same section. Holes are already absent from the face
        // walk, so no piece carries a face that the material lost.
        self.for_each_face_with(connectivity, |_fragment, anchor, triangle| {
            let piece = label[anchor];
            if piece == usize::MAX {
                return;
            }
            let (triangles, (min, max)) = &mut pieces[piece];
            triangles.push(triangle);
            for point in triangle {
                for axis in 0..3 {
                    min[axis] = min[axis].min(point[axis]);
                    max[axis] = max[axis].max(point[axis]);
                }
            }
        });
        pieces
            .into_iter()
            .enumerate()
            .filter(|(_, (triangles, _))| !triangles.is_empty())
            .map(|(index, (triangles, bounds))| {
                let key = components[index].iter().copied().min().unwrap_or(index);
                (key, triangles, bounds)
            })
            .collect()
    }

    /// Each piece's faces with both the current and the rest corners. A
    /// material coordinate read from the rest corner stays on the fabric when
    /// a flap tears and rotates; the current corner still carries the normal
    /// and the bounds.
    /// Each piece's faces as sample indices (the same walk
    /// `piece_rest_tris_keyed` uses, without copying corners): the indexed
    /// topology a GPU expansion consumes directly. Bounds are over the
    /// current positions of the indexed corners.
    pub fn piece_face_indices_keyed(&self) -> Vec<(usize, Vec<[usize; 3]>, ([f32; 3], [f32; 3]))> {
        self.with_connectivity(|connectivity| self.piece_face_indices_keyed_with(connectivity))
    }

    /// `piece_face_indices_keyed` over a connectivity the caller already
    /// read: the face walk and the partition share the one record.
    pub fn piece_face_indices_keyed_with(
        &self,
        connectivity: &Connectivity,
    ) -> Vec<(usize, Vec<[usize; 3]>, ([f32; 3], [f32; 3]))> {
        let components = &connectivity.components;
        let label = &connectivity.labels;
        let mut pieces: Vec<(Vec<[usize; 3]>, ([f32; 3], [f32; 3]))> = components
            .iter()
            .map(|_| (Vec::new(), ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3])))
            .collect();
        self.for_each_face_indices_with(connectivity, |_fragment, anchor, corners| {
            let piece = label[anchor];
            if piece == usize::MAX {
                return;
            }
            let (faces, (min, max)) = &mut pieces[piece];
            faces.push(corners);
            for &sample in corners.iter() {
                let point = self.positions[sample];
                for axis in 0..3 {
                    min[axis] = min[axis].min(point[axis]);
                    max[axis] = max[axis].max(point[axis]);
                }
            }
        });
        pieces
            .into_iter()
            .enumerate()
            .filter(|(_, (faces, _))| !faces.is_empty())
            .map(|(index, (faces, bounds))| {
                let key = components[index].iter().copied().min().unwrap_or(index);
                (key, faces, bounds)
            })
            .collect()
    }

    pub fn piece_rest_tris_keyed(
        &self,
    ) -> Vec<(
        usize,
        Vec<([[f32; 3]; 3], [[f32; 3]; 3])>,
        ([f32; 3], [f32; 3]),
    )> {
        self.with_connectivity(|connectivity| self.piece_rest_tris_keyed_with(connectivity))
    }

    /// `piece_rest_tris_keyed` over a connectivity the caller already read.
    pub fn piece_rest_tris_keyed_with(
        &self,
        connectivity: &Connectivity,
    ) -> Vec<(
        usize,
        Vec<([[f32; 3]; 3], [[f32; 3]; 3])>,
        ([f32; 3], [f32; 3]),
    )> {
        self.piece_face_indices_keyed_with(connectivity)
            .into_iter()
            .map(|(key, faces, bounds)| {
                let mapped = faces
                    .into_iter()
                    .map(|corners| {
                        (
                            corners.map(|sample| self.positions[sample]),
                            corners.map(|sample| self.rest[sample]),
                        )
                    })
                    .collect();
                (key, mapped, bounds)
            })
            .collect()
    }

    /// The topology key: everything connectivity reads and nothing it does
    /// not — grid, sample count, boundary, the clamp set, and every link's
    /// endpoints, kind, and failed flag. Positions are absent on purpose:
    /// motion is not topology, so a moving section keeps its cached read
    /// and a cut (or a healed link, or a clamp edit) always busts it.
    pub fn topology_key(&self) -> u64 {
        let mut hash = 1469598103934665603u64;
        let mix = |value: u64, hash: &mut u64| {
            *hash ^= value;
            *hash = hash.wrapping_mul(1099511628211);
        };
        mix(self.cols as u64, &mut hash);
        mix(self.rows as u64, &mut hash);
        mix(self.positions.len() as u64, &mut hash);
        mix(self.links.len() as u64, &mut hash);
        mix(
            match self.boundary {
                Boundary::Rigid => 0,
                Boundary::Membrane => 1,
            },
            &mut hash,
        );
        for &clamped in &self.clamped {
            mix(clamped as u64, &mut hash);
        }
        for link in &self.links {
            mix(link.a as u64, &mut hash);
            mix(link.b as u64, &mut hash);
            mix(
                match link.kind {
                    LinkKind::Structural => 0,
                    LinkKind::Shear => 1,
                    LinkKind::Bending => 2,
                },
                &mut hash,
            );
            mix(link.failed as u64, &mut hash);
        }
        hash
    }

    /// Read connectivity, serving the cached record while the topology key
    /// is unchanged. A cut is a key change, never a stale hit.
    pub fn connectivity(&self) -> Connectivity {
        let key = self.topology_key();
        if let Some((cached, connectivity)) = self.connectivity_cache.borrow().as_ref() {
            if *cached == key {
                return connectivity.clone();
            }
        }
        let connectivity = self.connectivity_uncached();
        *self.connectivity_cache.borrow_mut() = Some((key, connectivity.clone()));
        connectivity
    }

    /// Run `read` over the one connectivity record without cloning it: the
    /// cache is borrowed for the call, so `read` must go through the
    /// `*_with` walks, never back into `connectivity()`.
    fn with_connectivity<R>(&self, read: impl FnOnce(&Connectivity) -> R) -> R {
        let key = self.topology_key();
        {
            let cache = self.connectivity_cache.borrow();
            if let Some((cached, connectivity)) = cache.as_ref() {
                if *cached == key {
                    return read(connectivity);
                }
            }
        }
        let connectivity = self.connectivity_uncached();
        let result = read(&connectivity);
        *self.connectivity_cache.borrow_mut() = Some((key, connectivity));
        result
    }

    /// The section's one connectivity record: the structural components, a
    /// label per sample, and whether each component is held by a clamped
    /// sample. Every consumer reads this, so the solver and the surface cannot
    /// disagree about a cut.
    fn connectivity_uncached(&self) -> Connectivity {
        let components = self.components();
        let mut labels = vec![usize::MAX; self.positions.len()];
        let mut held = vec![false; components.len()];
        for (index, component) in components.iter().enumerate() {
            let touches_frame = component.iter().any(|&sample| {
                let row = sample / self.cols;
                let column = sample % self.cols;
                row == 0 || row + 1 == self.rows || column == 0 || column + 1 == self.cols
            });
            held[index] = match self.boundary {
                Boundary::Rigid => touches_frame,
                Boundary::Membrane => component.iter().any(|&sample| self.clamped[sample]),
            };
            for &sample in component {
                labels[sample] = index;
            }
        }
        Connectivity {
            components,
            labels,
            held,
        }
    }

    /// The samples resting on the section's own lowest row: the floor is the
    /// anchor, not an index constant. A section raised above the floor passes
    /// its own anchor set to `support` instead.
    pub fn ground_anchors(&self) -> Vec<usize> {
        let floor = self
            .positions
            .iter()
            .map(|point| point[1])
            .fold(f32::INFINITY, f32::min);
        self.positions
            .iter()
            .enumerate()
            .filter(|(_, point)| point[1] <= floor + 1.0e-4)
            .map(|(index, _)| index)
            .collect()
    }

    /// The samples the boundary holds: the clamped row of a membrane, or the
    /// clamped frame of a rigid slab. The support relation's anchors.
    pub fn clamped_anchors(&self) -> Vec<usize> {
        self.clamped
            .iter()
            .enumerate()
            .filter(|(_, clamped)| **clamped)
            .map(|(index, _)| index)
            .collect()
    }

    /// The one coherence fraction per sample: `(1 - damage)` while the
    /// component reaches an anchor, zero once it is debris. The same relation
    /// answers the cannon on brick, the arrow on wood, and the arrow on cloth;
    /// no representation is chosen by a material type.
    pub fn coherence(&self, anchors: &[usize]) -> Vec<f32> {
        let support = self.support(anchors);
        let mut damage = vec![0.0f32; self.positions.len()];
        for link in &self.links {
            if link.kind != LinkKind::Structural {
                continue;
            }
            let value = link.state.damage.clamp(0.0, 1.0);
            damage[link.a] = damage[link.a].max(value);
            damage[link.b] = damage[link.b].max(value);
        }
        (0..self.positions.len())
            .map(|index| {
                let label = support.labels[index];
                let held = label != usize::MAX && support.anchored[label];
                if held { 1.0 - damage[index] } else { 0.0 }
            })
            .collect()
    }

    pub fn coherence_mean(&self, anchors: &[usize]) -> f32 {
        let values = self.coherence(anchors);
        if values.is_empty() {
            return 0.0;
        }
        values.iter().sum::<f32>() / values.len() as f32
    }

    /// The coherence of the impacted patch: the same field, read in a window
    /// around the impact point. The window is a measurement, not a material.
    pub fn coherence_patch(&self, anchors: &[usize], point: [f32; 3], radius: f32) -> f32 {
        let values = self.coherence(anchors);
        let mut sum = 0.0f32;
        let mut count = 0usize;
        for (index, sample) in self.positions.iter().enumerate() {
            let dx = sample[0] - point[0];
            let dy = sample[1] - point[1];
            let dz = sample[2] - point[2];
            if dx * dx + dy * dy + dz * dz <= radius * radius {
                sum += values[index];
                count += 1;
            }
        }
        if count == 0 { 0.0 } else { sum / count as f32 }
    }

    /// One sparse load/connectivity relation: intact structural links carry
    /// load, a component is supported when it reaches an anchor, and `kappa`
    /// measures how much of its structure survived. Gravity is not a second
    /// graph; the anchor is where the load leaves the section.
    pub fn support(&self, anchors: &[usize]) -> Support {
        let components = self.components();
        let mut is_anchor = vec![false; self.positions.len()];
        for &index in anchors {
            if index < is_anchor.len() {
                is_anchor[index] = true;
            }
        }
        let mut labels = vec![usize::MAX; self.positions.len()];
        let mut anchored = vec![false; components.len()];
        for (index, component) in components.iter().enumerate() {
            anchored[index] = component.iter().any(|&sample| is_anchor[sample]);
            for &sample in component {
                labels[sample] = index;
            }
        }
        let mut intact = vec![0usize; components.len()];
        let mut total = vec![0usize; components.len()];
        for link in &self.links {
            if link.kind != LinkKind::Structural {
                continue;
            }
            let label = labels[link.a];
            if label == usize::MAX || labels[link.b] != label {
                continue;
            }
            total[label] += 1;
            if !link.failed {
                intact[label] += 1;
            }
        }
        let kappa = components
            .iter()
            .enumerate()
            .map(|(index, _)| {
                if !anchored[index] {
                    return 0.0;
                }
                if total[index] == 0 {
                    return 1.0;
                }
                intact[index] as f32 / total[index] as f32
            })
            .collect();
        let origin = anchored
            .iter()
            .map(|anchored| {
                if *anchored {
                    Origin::Observed
                } else {
                    Origin::Inferred
                }
            })
            .collect();
        Support {
            components,
            labels,
            anchored,
            kappa,
            origin,
        }
    }

    /// Connected components of the intact grid. A failed structural link is a
    /// severed relation: samples on either side belong to different pieces.
    /// The pieces share the one material, damage state, and gravity; they are
    /// separate regions, not a hole.
    pub fn components(&self) -> Vec<Vec<usize>> {
        fn find(parent: &mut [usize], index: usize) -> usize {
            let mut root = index;
            while parent[root] != root {
                root = parent[root];
            }
            let mut cursor = index;
            while parent[cursor] != cursor {
                let next = parent[cursor];
                parent[cursor] = root;
                cursor = next;
            }
            root
        }
        let mut parent: Vec<usize> = (0..self.positions.len()).collect();
        for link in &self.links {
            if link.failed || link.kind != LinkKind::Structural {
                continue;
            }
            let a = find(&mut parent, link.a);
            let b = find(&mut parent, link.b);
            if a != b {
                parent[b] = a;
            }
        }
        let mut groups: std::collections::BTreeMap<usize, Vec<usize>> =
            std::collections::BTreeMap::new();
        for index in 0..self.positions.len() {
            let root = find(&mut parent, index);
            groups.entry(root).or_default().push(index);
        }
        groups.into_values().collect()
    }

    /// Bounds of one component in section coordinates.
    pub fn piece_bounds(&self, component: &[usize]) -> ([f32; 3], [f32; 3]) {
        let mut min = [f32::INFINITY; 3];
        let mut max = [f32::NEG_INFINITY; 3];
        for &index in component {
            let p = self.positions[index];
            for axis in 0..3 {
                min[axis] = min[axis].min(p[axis]);
                max[axis] = max[axis].max(p[axis]);
            }
        }
        (min, max)
    }

    /// Intact surface triangles in section coordinates.
    pub fn surface_tris(&self) -> Vec<[[f32; 3]; 3]> {
        self.surface_and_fragments().0
    }

    /// Detached surface triangles: the faces the tear removed from the sheet.
    pub fn fragment_tris(&self) -> Vec<[[f32; 3]; 3]> {
        self.surface_and_fragments().1
    }

    /// A content-addressed generation for the renderer: positions quantized to
    /// a tenth of the section's own quadrature, plus the severed topology. A
    /// resting section keeps its generation; a moving one changes it. The
    /// clock is not a content hash.
    pub fn content_generation(&self) -> u64 {
        let quantum = (self.spacing * 0.1).max(1.0e-6);
        let mut hash = 1469598103934665603u64;
        for point in &self.positions {
            for axis in 0..3 {
                let quantized = (point[axis] / quantum).round() as i64;
                hash ^= quantized as u64;
                hash = hash.wrapping_mul(1099511628211);
            }
        }
        hash ^= self.failed_links() as u64;
        hash = hash.wrapping_mul(1099511628211);
        hash ^= self.positions.len() as u64;
        hash.wrapping_mul(1099511628211)
    }

    /// Largest per-step motion of the held body; free shards are fragments,
    /// not the section's rest state.
    pub fn max_held_speed(&self, dt: f32) -> f32 {
        let inverse = 1.0 / dt.max(1.0e-9);
        let connectivity = self.connectivity();
        self.positions
            .iter()
            .zip(&self.previous)
            .enumerate()
            .filter(|(index, _)| {
                let label = connectivity.labels[*index];
                label != usize::MAX && connectivity.held[label]
            })
            .map(|(_, (position, previous))| {
                let d = [
                    position[0] - previous[0],
                    position[1] - previous[1],
                    position[2] - previous[2],
                ];
                (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() * inverse
            })
            .fold(0.0f32, f32::max)
    }

    /// Largest per-step sample motion; the field's own rate, not a timer.
    pub fn max_step(&self) -> f32 {
        self.positions
            .iter()
            .zip(&self.previous)
            .map(|(position, previous)| {
                let d = [
                    position[0] - previous[0],
                    position[1] - previous[1],
                    position[2] - previous[2],
                ];
                (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
            })
            .fold(0.0f32, f32::max)
    }

    /// Largest absolute displacement from rest along `axis`.
    pub fn max_displacement(&self, axis: usize) -> f32 {
        self.positions
            .iter()
            .zip(&self.rest)
            .map(|(position, rest)| (position[axis] - rest[axis]).abs())
            .fold(0.0f32, f32::max)
    }

    /// Largest sample speed from the last step; the settle probe.
    pub fn max_speed(&self, dt: f32) -> f32 {
        let inverse = 1.0 / dt.max(1.0e-9);
        self.positions
            .iter()
            .zip(&self.previous)
            .map(|(position, previous)| {
                let delta = [
                    position[0] - previous[0],
                    position[1] - previous[1],
                    position[2] - previous[2],
                ];
                (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt() * inverse
            })
            .fold(0.0f32, f32::max)
    }

    /// Maximum displacement along `axis` inside a band around `center`.
    pub fn displacement_in_band(&self, center: [f32; 3], half: [f32; 3], axis: usize) -> f32 {
        self.positions
            .iter()
            .enumerate()
            .filter(|(index, position)| {
                !self.clamped[*index]
                    && (position[0] - center[0]).abs() <= half[0]
                    && (position[1] - center[1]).abs() <= half[1]
                    && (position[2] - center[2]).abs() <= half[2]
            })
            .map(|(_, position)| position[axis] - center[axis])
            .fold(0.0f32, |value, delta| value.max(delta.abs()))
    }

    /// Maximum displacement outside a band: the radial-wave control.
    pub fn displacement_outside_band(&self, center: [f32; 3], half: [f32; 3], axis: usize) -> f32 {
        self.positions
            .iter()
            .enumerate()
            .filter(|(index, position)| {
                !self.clamped[*index]
                    && ((position[0] - center[0]).abs() > half[0]
                        || (position[1] - center[1]).abs() > half[1]
                        || (position[2] - center[2]).abs() > half[2])
            })
            .map(|(_, position)| position[axis] - center[axis])
            .fold(0.0f32, |value, delta| value.max(delta.abs()))
    }
}

fn closest_on_segment(point: [f32; 3], a: [f32; 3], b: [f32; 3]) -> ([f32; 3], f32) {
    let ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let ap = [point[0] - a[0], point[1] - a[1], point[2] - a[2]];
    let denominator = ab[0] * ab[0] + ab[1] * ab[1] + ab[2] * ab[2];
    let t = if denominator > 1.0e-12 {
        ((ap[0] * ab[0] + ap[1] * ab[1] + ap[2] * ab[2]) / denominator).clamp(0.0, 1.0)
    } else {
        0.0
    };
    ([a[0] + ab[0] * t, a[1] + ab[1] * t, a[2] + ab[2] * t], t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cloth() -> MaterialSection {
        MaterialSection {
            stiffness: 0.5e9,
            density: 200.0,
            damage: crate::material::MaterialDamage {
                shear: 0.2e9,
                yield_strain: 0.02,
                hardening: 1.0e7,
                fracture_energy: 2.0e5,
                ..Default::default()
            },
            ..MaterialSection::default()
        }
    }

    #[test]
    fn fast_fall_rests_on_the_support_floor() {
        let mut support =
            crate::projection::FieldSupport::new([8, 8, 8], [0.0; 3], 0.25).expect("support");
        for x in 0..8 {
            for z in 0..8 {
                support.set_blocked([x, 0, z], true);
            }
        }
        let mut shell = Shell::slab(cloth(), [2, 2], [0.1, 0.1], 0.01);
        for point in &mut shell.positions {
            *point = [0.5, 0.10, 0.5];
        }
        for point in &mut shell.previous {
            *point = [0.5, 0.30, 0.5];
        }
        shell.resolve_support(&support);
        for point in &shell.positions {
            assert!(
                point[1] >= 0.25 - 1.0e-4,
                "sample tunneled through the floor to {point:?}"
            );
        }
    }

    #[test]
    fn wall_entry_leaves_through_the_near_face() {
        let mut support =
            crate::projection::FieldSupport::new([8, 8, 8], [0.0; 3], 0.25).expect("support");
        for y in 0..8 {
            for z in 0..8 {
                support.set_blocked([2, y, z], true);
            }
        }
        let mut shell = Shell::slab(cloth(), [2, 2], [0.1, 0.1], 0.01);
        for point in &mut shell.positions {
            *point = [0.62, 0.5, 0.5];
        }
        for point in &mut shell.previous {
            *point = [0.46, 0.5, 0.5];
        }
        shell.resolve_support(&support);
        for point in &shell.positions {
            assert!(
                point[0] <= 0.5,
                "sample crossed the wall instead of stopping at {point:?}"
            );
        }
    }

    #[test]
    fn connectivity_cache_tracks_the_failed_set_and_the_clamps() {
        let mut shell = Shell::hanging_rect(cloth(), [8, 6], [1.0, 1.0]);
        let whole = shell.connectivity();
        assert_eq!(whole.components.len(), 1);
        assert!(whole.held[0]);
        // A second read is the cache serving the same record.
        assert_eq!(shell.connectivity(), whole);
        // Motion is not topology: moving every sample changes no component.
        for point in &mut shell.positions {
            point[0] += 0.25;
        }
        assert_eq!(shell.connectivity().components, whole.components);
        // A cut across the sheet busts the cache: the lower piece holds no
        // clamp and is debris, so `held` flips with the components.
        let cols = shell.cols;
        for link in &mut shell.links {
            let (low, high) = (link.a.min(link.b), link.a.max(link.b));
            if low / cols < 3 && high / cols >= 3 {
                link.failed = true;
            }
        }
        let cut = shell.connectivity();
        assert_eq!(cut.components.len(), 2);
        assert_eq!(cut.held.iter().filter(|held| **held).count(), 1);
        // Healing the cut restores the one piece — no stale half-cut record.
        for link in &mut shell.links {
            link.failed = false;
        }
        assert_eq!(shell.connectivity().components.len(), 1);
        // The clamp set is topology too: releasing every clamp releases the
        // held body without touching a single link.
        shell.clamped.fill(false);
        let released = shell.connectivity();
        assert_eq!(released.components.len(), 1);
        assert!(!released.held[0]);
        // The threaded walk agrees with the standalone read it replaces.
        assert_eq!(
            shell.piece_face_indices_keyed_with(&released),
            shell.piece_face_indices_keyed()
        );
    }

    #[test]
    fn a_torn_cell_opens_a_face_sized_hole_and_keeps_the_rest() {
        let mut shell = Shell::hanging(cloth(), 12, 0.4);
        shell.clamp_columns();
        for _ in 0..400 {
            let a = [0.1, 0.1, 0.0];
            let b = [0.12, 0.1, 0.0];
            shell.contact_capsule(a, b, 0.06, [2.0, 0.0, 0.0], 0.0, 1.0e-3);
            shell.step(1.0e-3, [0.0, -9.81, 0.0]);
        }
        assert!(shell.failed_links() > 0);
        let intact = shell.surface_tris();
        let fragments = shell.fragment_tris();
        assert!(!intact.is_empty());
        // One policy: a face touching a severed structural edge is the hole; a
        // face in an unheld component is a fragment. Pieces cover both.
        let pieces = shell.piece_tris();
        let published: usize = pieces.iter().map(|(triangles, _)| triangles.len()).sum();
        assert_eq!(
            published,
            intact.len() + fragments.len(),
            "the piece range and the surface disagree about the emitted faces"
        );
        let full = (shell.cols - 1) * (shell.rows - 1) * 2;
        assert!(
            published < full,
            "the tear removed no face: {published} of {full}"
        );
        assert!(
            published + fragments.len() <= 8192,
            "the section exceeds the triangle cap"
        );
    }

    #[test]
    fn a_clean_cut_opens_a_hole_between_two_pieces() {
        let mut shell = Shell::hanging_rect(cloth(), [24, 20], [3.0, 2.5]);
        let cols = shell.cols;
        let cut_row = 12;
        for link in &mut shell.links {
            let (low, high) = (link.a.min(link.b), link.a.max(link.b));
            if low / cols < cut_row && high / cols >= cut_row {
                link.failed = true;
            }
        }
        let intact = shell.surface_tris();
        let fragments = shell.fragment_tris();
        let pieces = shell.piece_tris();
        assert_eq!(pieces.len(), 2, "the cut splits the sheet into two pieces");
        let published: usize = pieces.iter().map(|(triangles, _)| triangles.len()).sum();
        assert_eq!(
            published,
            intact.len() + fragments.len(),
            "the piece ranges must cover the emitted tessellation"
        );
        assert!(
            !fragments.is_empty(),
            "the lower half has no clamp and falls"
        );
        let full = (shell.cols - 1) * (shell.rows - 1) * 2;
        assert!(published < full, "the cut removed no faces");
        assert!(
            published <= 8192,
            "{published} triangles over the section cap"
        );
        // The control without the cut emits every face; the cut removes the
        // faces along it. The exact number is the quadratura's, not a constant.
        let mut control = Shell::hanging_rect(cloth(), [24, 20], [3.0, 2.5]);
        control.positions = shell.positions.clone();
        control.previous = shell.previous.clone();
        control.rest = shell.rest.clone();
        let control_faces: usize = control
            .piece_tris()
            .iter()
            .map(|(triangles, _)| triangles.len())
            .sum();
        assert!(
            published < control_faces,
            "the cut emitted the full face set: {published} of {control_faces}"
        );
    }

    #[test]
    fn a_fine_cloth_settles_under_the_one_clock_without_failing() {
        // The demo's section: 48x42 samples at the 1/120 field clock. The
        // sweep cap is the measured requirement of this chain (see P8); a
        // lower cap leaves tens of false failed links.
        let mut shell = Shell::hanging_rect(cloth(), [48, 42], [3.5, 3.0]);
        for _ in 0..240 {
            shell.step(1.0 / 120.0, [0.0, -9.81, 0.0]);
        }
        assert_eq!(shell.failed_links(), 0);
        assert!(
            shell
                .positions
                .iter()
                .all(|p| p.iter().all(|v| v.is_finite()))
        );
    }

    #[test]
    fn strain_form_is_the_one_operator_and_scale_invariant() {
        let mut shell = Shell::hanging_rect(MaterialSection::default(), [5, 5], [2.0, 2.0]);
        // A quadratic strain bump is a real crease relation.
        for link in &mut shell.links {
            let column = (link.a % 5) as f32 - 2.0;
            link.state.strain = 0.01 * column * column;
        }
        let a = shell.strain_form();
        assert!(
            a.iter()
                .any(|value| value[0].abs() + value[1].abs() > 1.0e-4)
        );
        for link in &mut shell.links {
            link.state.strain *= 2.0;
        }
        let b = shell.strain_form();
        assert_eq!(a.len(), b.len());
        for (left, right) in a.iter().zip(&b) {
            for axis in 0..3 {
                assert!(
                    (left[axis] - right[axis]).abs() < 1.0e-5,
                    "{left:?} vs {right:?}"
                );
            }
        }
        for link in &mut shell.links {
            link.state.strain = 0.01;
        }
        assert!(
            shell
                .strain_form()
                .iter()
                .all(|value| value.iter().all(|axis| axis.abs() < 1.0e-5))
        );
    }

    #[test]
    fn damage_form_is_the_one_operator_and_scale_invariant() {
        let mut shell = Shell::hanging_rect(MaterialSection::default(), [5, 5], [2.0, 2.0]);
        for link in &mut shell.links {
            let column = (link.a % 5) as f32 - 2.0;
            link.state.damage = 0.1 + 0.05 * column * column;
        }
        let a = shell.damage_form();
        assert!(
            a.iter()
                .any(|value| value[0].abs() + value[1].abs() > 1.0e-4)
        );
        for link in &mut shell.links {
            link.state.damage *= 2.0;
        }
        let b = shell.damage_form();
        for (left, right) in a.iter().zip(&b) {
            for axis in 0..3 {
                assert!(
                    (left[axis] - right[axis]).abs() < 1.0e-5,
                    "{left:?} vs {right:?}"
                );
            }
        }
        for link in &mut shell.links {
            link.state.damage = 0.4;
        }
        assert!(
            shell
                .damage_form()
                .iter()
                .all(|value| value.iter().all(|axis| axis.abs() < 1.0e-5))
        );
    }

    #[test]
    fn a_clamped_cloth_sags_and_stays_finite() {
        let mut shell = Shell::hanging(cloth(), 16, 0.4);
        for _ in 0..400 {
            shell.step(1.0e-3, [0.0, -9.81, 0.0]);
        }
        assert!(
            shell
                .positions
                .iter()
                .all(|p| p.iter().all(|v| v.is_finite()))
        );
        let bottom = &shell.positions[0];
        assert!(bottom[1] < 0.0, "cloth did not sag: {bottom:?}");
        assert!(bottom[1] > -0.4, "cloth fell through its clamp: {bottom:?}");
        assert_eq!(shell.failed_links(), 0);
    }

    #[test]
    fn an_arrow_drag_pulls_the_cloth_and_tears_it() {
        let mut shell = Shell::hanging(cloth(), 16, 0.4);
        shell.clamp_columns();
        let mut arrow_x = -0.1f32;
        for _ in 0..800 {
            let a = [arrow_x, 0.18, 0.0];
            let b = [arrow_x + 0.08, 0.18, 0.0];
            shell.contact_capsule(a, b, 0.06, [2.0, 0.0, 0.0], 0.0, 1.0e-3);
            shell.step(1.0e-3, [0.0, -9.81, 0.0]);
            arrow_x += 2.0e-3;
        }
        // The band is material, not world height: gravity and the tear move
        // the sheet, but these are the samples the arrow crossed.
        let band: Vec<usize> = (0..shell.positions.len())
            .filter(|&index| {
                !shell.clamped[index]
                    && (shell.rest[index][0] - 0.2).abs() <= 0.14
                    && (shell.rest[index][1] - 0.18).abs() <= 0.03
                    && shell.rest[index][2].abs() <= 0.2
            })
            .collect();
        assert!(!band.is_empty(), "the arrow band contains no samples");
        let pull = band
            .iter()
            .map(|&index| (shell.positions[index][0] - shell.rest[index][0]).abs())
            .fold(0.0f32, f32::max);
        let out_of_plane = band
            .iter()
            .map(|&index| (shell.positions[index][2] - shell.rest[index][2]).abs())
            .fold(0.0f32, f32::max);
        assert!(pull > 0.02, "in-plane pull too small: {pull}");
        assert!(
            out_of_plane < pull * 0.4,
            "the response is a radial bulge, not an in-plane pull: pull {pull}, z {out_of_plane}"
        );
        assert!(shell.failed_links() > 0, "the arrow did not tear the cloth");
        let failed_near = shell
            .links
            .iter()
            .filter(|link| link.failed)
            .filter(|link| {
                // Material coordinates: the tear sags, so the world height is
                // not the arrow's cross-section.
                let a = shell.rest[link.a];
                let b = shell.rest[link.b];
                ((a[1] + b[1]) * 0.5 - 0.18).abs() < 0.06
            })
            .count();
        let failed = shell.failed_links();
        assert!(
            failed_near * 2 >= failed,
            "tear is not at the arrow cross-section: {failed_near}/{failed}"
        );
    }

    #[test]
    fn a_cut_releases_a_piece_under_the_one_gravity() {
        let mut shell = Shell::hanging_rect(cloth(), [24, 20], [3.0, 2.5]);
        let cols = shell.cols;
        let cut_row = 12;
        // A clean cut: every link whose endpoints straddle the row is severed,
        // regardless of kind.
        for link in &mut shell.links {
            let (low, high) = (link.a.min(link.b), link.a.max(link.b));
            if low / cols < cut_row && high / cols >= cut_row {
                link.failed = true;
            }
        }
        let components = shell.components();
        assert_eq!(components.len(), 2, "the cut splits the sheet");
        // `hanging_rect` clamps the last row (the top of the hanging sheet),
        // so the rows below the cut are the free piece.
        let lower: Vec<usize> = components
            .iter()
            .find(|part| part.iter().all(|index| index / cols < cut_row))
            .expect("released piece")
            .clone();
        let mean_y = |shell: &Shell, part: &[usize]| {
            part.iter()
                .map(|&i| shell.positions[i][1] as f64)
                .sum::<f64>()
                / part.len() as f64
        };
        let before = mean_y(&shell, &lower);
        // The one gravity, through the one clock.
        for _ in 0..240 {
            shell.step(1.0 / 120.0, [0.0, -9.81, 0.0]);
        }
        let after = mean_y(&shell, &lower);
        assert!(
            after < before - 0.05,
            "the released piece did not fall: {before:.4} -> {after:.4}"
        );
        let (min, max) = shell.piece_bounds(&lower);
        assert!(max[1] - min[1] > 0.0, "the piece has its own bounds");
    }

    #[test]
    fn a_slab_is_free_and_keeps_its_thickness() {
        let shell = Shell::slab(cloth(), [12, 10], [4.0, 2.8], 0.15);
        assert!(shell.clamped.iter().all(|clamped| !clamped));
        assert!((shell.thickness - 0.15).abs() < 1.0e-6);
        assert_eq!(shell.positions.len(), 120);
        assert!(shell.failed_links() == 0);
    }

    #[test]
    fn a_slab_tears_into_pieces_with_the_same_faces_as_the_cloth() {
        let mut shell = Shell::slab(cloth(), [24, 20], [4.0, 2.8], 0.15);
        let cols = shell.cols;
        for link in &mut shell.links {
            let (low, high) = (link.a.min(link.b), link.a.max(link.b));
            if low / cols < 12 && high / cols >= 12 {
                link.failed = true;
            }
        }
        assert_eq!(shell.components().len(), 2, "the slab cut splits it");
        let intact = shell.surface_tris().len();
        let fragments = shell.fragment_tris().len();
        let published: usize = shell
            .piece_tris()
            .iter()
            .map(|(triangles, _)| triangles.len())
            .sum();
        assert_eq!(
            published,
            intact + fragments,
            "the slab's ranges cover its emitted tessellation"
        );
        assert!(published <= 8192);
    }

    #[test]
    fn a_separated_cut_is_an_open_edge_with_no_spanning_rim() {
        let mut shell = Shell::hanging_rect(cloth(), [12, 10], [2.0, 1.6]);
        let cols = shell.cols;
        for link in &mut shell.links {
            let (low, high) = (link.a.min(link.b), link.a.max(link.b));
            if low / cols < 5 && high / cols >= 5 {
                link.failed = true;
            }
        }
        assert_eq!(shell.components().len(), 2, "the cut separates the sheet");
        let rims = shell.rim_tris_keyed(shell.rest_normal(), shell.thickness);
        assert!(
            rims.is_empty(),
            "a cut whose bodies have separated is an open edge, not a band across the gap"
        );
    }

    #[test]
    fn rest_faces_follow_the_section_not_the_deformation() {
        let mut shell = Shell::hanging_rect(cloth(), [8, 6], [1.4, 0.6]);
        let sample = shell.cols + 2;
        shell.positions[sample][2] += 0.3;
        let faces = shell.piece_rest_tris_keyed();
        let moved = faces
            .iter()
            .flat_map(|(_, faces, _)| faces)
            .find(|(world, _)| world.iter().any(|point| point[2].abs() > 0.1))
            .expect("a face follows the deformed sample");
        assert!(
            moved.1.iter().all(|point| point[2].abs() < 1.0e-6),
            "the rest corner stayed in the rest plane"
        );
        assert!(
            moved.0.iter().any(|point| (point[2] - 0.3).abs() < 1.0e-6),
            "the world corner carries the deformation"
        );
    }

    #[test]
    fn a_free_shell_sample_stops_on_a_blocked_support_cell() {
        let mut support =
            crate::projection::FieldSupport::new([8, 8, 8], [0.0; 3], 0.25).expect("support");
        support.set_blocked([3, 2, 3], true);
        let mut shell = Shell::slab(cloth(), [2, 2], [0.1, 0.1], 0.01);
        for point in &mut shell.positions {
            point[0] += 0.875;
            point[1] += 1.2;
            point[2] += 0.875;
        }
        shell.previous = shell.positions.clone();
        for _ in 0..240 {
            shell.step_on_support(1.0 / 120.0, [0.0, -9.81, 0.0], &support);
        }
        let low = shell
            .positions
            .iter()
            .map(|point| point[1])
            .fold(f32::INFINITY, f32::min);
        // The blocked cell's top face is y = 0.75; the sample rests on it.
        assert!(low >= 0.75 - 1.0e-2, "sample entered the support: {low}");
        assert!(low < 0.95, "the sample fell through: {low}");
    }

    #[test]
    fn a_clamped_wall_releases_an_interior_component_and_not_the_frame() {
        let mut shell = Shell::slab(cloth(), [12, 10], [2.0, 1.5], 0.15);
        shell.clamped.fill(true);
        let cols = shell.cols;
        let centre = 5 * cols + 6;
        // Sever every structural link incident to one interior sample: it is
        // its own component and cannot reach the slab's frame.
        for link in &mut shell.links {
            if link.kind == LinkKind::Structural && (link.a == centre || link.b == centre) {
                link.failed = true;
            }
        }
        assert_eq!(shell.components().len(), 2, "a sample and the rest");
        let released = shell.release_detached_components();
        assert_eq!(released, 1, "only the interior sample is released");
        assert!(!shell.clamped[centre], "the interior sample is still held");
        assert!(shell.clamped[0], "the frame lost its clamp");
        assert!(shell.clamped[cols - 1], "the frame lost its clamp");
    }

    #[test]
    fn a_wall_contact_opens_only_the_links_under_its_patch() {
        let mut shell = Shell::slab(cloth(), [12, 10], [2.0, 1.5], 0.15);
        shell.clamped.fill(true);
        let before = shell.failed_links();
        let failed = shell.contact_capsule(
            [0.2, 0.2, 0.0],
            [0.2, 0.2, 0.0],
            0.15,
            [0.0; 3],
            0.2,
            1.0 / 120.0,
        );
        assert!(failed > 0, "the contact did not fail a link");
        assert_eq!(shell.failed_links(), before + failed);
        assert!(
            shell.links.iter().filter(|link| link.failed).all(|link| {
                let point = shell.positions[link.a];
                (point[0] - 0.2).abs() < 0.5 && (point[1] - 0.2).abs() < 0.5
            }),
            "links outside the patch failed"
        );
    }
    #[test]
    fn a_wall_contact_fails_only_the_links_under_its_patch() {
        let mut shell = Shell::slab(cloth(), [12, 10], [2.0, 1.5], 0.15);
        shell.clamped.fill(true);
        let before = shell.failed_links();
        let failed = shell.contact_capsule(
            [0.2, 0.2, 0.0],
            [0.2, 0.2, 0.0],
            0.15,
            [0.0; 3],
            0.2,
            1.0 / 120.0,
        );
        assert!(failed > 0);
        assert_eq!(shell.failed_links(), before + failed);
        let far = shell.links.iter().filter(|link| link.failed).all(|link| {
            let p = shell.positions[link.a];
            (p[0] - 0.2).abs() < 0.5 && (p[1] - 0.2).abs() < 0.5
        });
        assert!(far, "links outside the patch failed");
    }

    #[test]
    fn released_components_lists_the_detached_piece() {
        let mut shell = Shell::slab(cloth(), [12, 10], [2.0, 1.5], 0.15);
        let cols = shell.cols;
        let centre = 5 * cols + 6;
        for link in &mut shell.links {
            if link.kind == LinkKind::Structural && (link.a == centre || link.b == centre) {
                link.failed = true;
            }
        }
        let released = shell.released_components();
        assert_eq!(released.len(), 1);
        assert_eq!(released[0], vec![centre]);
    }

    fn field(velocity: [f32; 3], drag: f32) -> crate::flow::VelocityField {
        crate::flow::VelocityField {
            charts: vec![crate::flow::FlowChart {
                min: [-100.0; 3],
                max: [100.0; 3],
                velocity,
                drag,
                priority: 1.0,
                ..crate::flow::FlowChart::default()
            }],
        }
    }

    fn mean(positions: &[[f32; 3]], axis: usize) -> f32 {
        positions.iter().map(|point| point[axis]).sum::<f32>() / positions.len() as f32
    }

    #[test]
    fn a_shell_in_a_uniform_flow_drifts_with_the_medium() {
        let dt = 1.0 / 120.0;
        let steps = 120;
        let gravity = [0.0; 3];
        let wind = field([2.0, 0.0, 0.0], 1.0);
        let still = Shell::slab(cloth(), [6, 6], [0.5, 0.5], 0.05);
        let mut drifter = still.clone();
        let mut control = still.clone();
        for _ in 0..steps {
            control.step(dt, gravity);
            drifter.step_with_flow(dt, gravity, &wind);
        }
        // The same clock: the control keeps its samples, the chart's drag
        // carries the sheet along +x at the medium's own velocity.
        let drift = mean(&drifter.positions, 0) - mean(&still.positions, 0);
        let control_drift = mean(&control.positions, 0) - mean(&still.positions, 0);
        assert!(
            control_drift.abs() < 1.0e-6,
            "still air moved the control: {control_drift}"
        );
        assert!(
            drift > 0.2,
            "the uniform flow did not carry the shell: drift {drift}"
        );
        assert!(
            drifter
                .positions
                .iter()
                .all(|point| point.iter().all(|value| value.is_finite())),
            "the advected shell left the reals"
        );
    }

    #[test]
    fn an_empty_field_steps_exactly_as_still_air() {
        let dt = 1.0 / 120.0;
        let gravity = [0.0, -9.81, 0.0];
        let mut still = Shell::hanging_rect(cloth(), [8, 6], [0.3, 0.2]);
        let mut flowed = still.clone();
        let empty = crate::flow::VelocityField::default();
        let mut still_report = SolverReport::default();
        let mut flowed_report = SolverReport::default();
        for _ in 0..24 {
            still_report = still.step(dt, gravity);
            flowed_report = flowed.step_with_flow(dt, gravity, &empty);
        }
        assert_eq!(
            flowed.positions, still.positions,
            "empty field moved a sample"
        );
        assert_eq!(
            flowed.previous, still.previous,
            "empty field changed the clocks"
        );
        assert_eq!(flowed_report, still_report, "empty field changed the solve");
    }

    #[test]
    fn coherence_is_one_minus_damage_until_the_component_is_debris() {
        let mut shell = Shell::slab(cloth(), [6, 6], [5.0, 5.0], 0.1);
        let anchors = shell.ground_anchors();
        assert!((shell.coherence_mean(&anchors) - 1.0).abs() < 1.0e-6);
        let link = shell
            .links
            .iter_mut()
            .find(|link| link.kind == LinkKind::Structural)
            .expect("structural link");
        link.state.damage = 0.5;
        let damaged = shell.coherence_mean(&anchors);
        assert!(damaged < 1.0 && damaged > 0.9, "damaged kappa {damaged}");

        // A cut makes the top half debris: its coherence is zero, the held
        // half keeps its damage-weighted value.
        shell.sever([0.0, 2.5, 0.0], [0.0, 1.0, 0.0]);
        let support = shell.support(&anchors);
        let released = support.released();
        assert_eq!(released.len(), 1);
        let values = shell.coherence(&anchors);
        assert_eq!(values[released[0][0]], 0.0);
        assert!(values[anchors[0]] > 0.0);
    }

    #[test]
    fn a_cut_span_loses_its_load_path_and_becomes_inferred_debris() {
        let mut shell = Shell::slab(cloth(), [6, 6], [5.0, 5.0], 0.1);
        let anchors = shell.ground_anchors();
        assert_eq!(anchors.len(), 6);
        let before = shell.support(&anchors);
        assert_eq!(before.components.len(), 1);
        assert!(before.anchored[0]);
        assert!((before.kappa[0] - 1.0).abs() < 1.0e-6);
        assert_eq!(before.origin[0], Origin::Observed);

        let severed = shell.sever([0.0, 2.5, 0.0], [0.0, 1.0, 0.0]);
        assert!(severed >= 6, "the cut must cross every link on the plane");
        let after = shell.support(&anchors);
        assert_eq!(after.components.len(), 2);
        let released = after.released();
        assert_eq!(released.len(), 1);
        let label = after.labels[released[0][0]];
        assert!(!after.anchored[label]);
        assert_eq!(after.kappa[label], 0.0);
        assert_eq!(after.origin[label], Origin::Inferred);

        // The supported half keeps its load path and its measured coherence.
        let held = after.labels[anchors[0]];
        assert!(after.anchored[held]);
        assert_eq!(after.origin[held], Origin::Observed);
        assert!((after.kappa[held] - 1.0).abs() < 1.0e-6);
    }

    #[test]
    fn a_chart_outside_the_sheet_leaves_it_in_still_air() {
        let dt = 1.0 / 120.0;
        let gravity = [0.0, -9.81, 0.0];
        let mut still = Shell::hanging_rect(cloth(), [8, 6], [0.3, 0.2]);
        let mut elsewhere = still.clone();
        let far = crate::flow::VelocityField {
            charts: vec![crate::flow::FlowChart {
                min: [50.0; 3],
                max: [60.0; 3],
                velocity: [2.0, 0.0, 0.0],
                drag: 1.0,
                priority: 1.0,
                ..crate::flow::FlowChart::default()
            }],
        };
        for _ in 0..24 {
            still.step(dt, gravity);
            elsewhere.step_with_flow(dt, gravity, &far);
        }
        assert_eq!(
            elsewhere.positions, still.positions,
            "a chart away from the sheet changed it"
        );
    }

    /// Phase 9.1 prototype: the coherence field as a density source. ρ at a
    /// sample is its anchored coherence (1 − damage while held, 0 in
    /// debris); splatting ρ onto a coarse grid should recover the intact
    /// mesh's silhouette — hole and debris exclusion included — without
    /// any triangle tests. This is the CPU reference a GPU ρ trace (the
    /// `trace_holon_field` seed) would render against.
    #[test]
    fn density_silhouette_tracks_mesh_coverage() {
        let mut shell = Shell::hanging_rect(cloth(), [24, 20], [3.0, 2.5]);
        let cols = shell.cols;
        for link in &mut shell.links {
            let (low, high) = (link.a.min(link.b), link.a.max(link.b));
            if low / cols < 12 && high / cols >= 12 {
                link.failed = true;
            }
        }
        let anchors = shell.clamped_anchors();
        let rho = shell.coherence(&anchors);
        // Density splat: max coherence within one cell of each sample.
        let (gx, gy) = (48usize, 40usize);
        let (x_max, y_max) = (3.0f32, 2.5f32);
        let mut density = vec![0.0f32; gx * gy];
        for (index, value) in rho.iter().enumerate() {
            if *value <= 0.0 {
                continue;
            }
            let p = shell.positions[index];
            let cx = (p[0] / x_max * gx as f32) as i32;
            let cy = (p[1] / y_max * gy as f32) as i32;
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (qx, qy) = (cx + dx, cy + dy);
                    if qx >= 0 && qy >= 0 && (qx as usize) < gx && (qy as usize) < gy {
                        let cell = &mut density[qy as usize * gx + qx as usize];
                        *cell = cell.max(*value);
                    }
                }
            }
        }
        let tris = shell.surface_tris();
        let inside = |p: [f32; 2], tri: &[[f32; 3]; 3]| -> bool {
            let bary = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| {
                (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])
            };
            let d = bary(
                [tri[0][0], tri[0][1]],
                [tri[1][0], tri[1][1]],
                [tri[2][0], tri[2][1]],
            );
            if d.abs() < 1.0e-12 {
                return false;
            }
            let u = bary(p, [tri[1][0], tri[1][1]], [tri[2][0], tri[2][1]]) / d;
            let v = bary([tri[0][0], tri[0][1]], p, [tri[2][0], tri[2][1]]) / d;
            u >= 0.0 && v >= 0.0 && u + v <= 1.0
        };
        let (mut both, mut either) = (0usize, 0usize);
        for gy_i in 0..gy {
            for gx_i in 0..gx {
                let center = [
                    (gx_i as f32 + 0.5) / gx as f32 * x_max,
                    (gy_i as f32 + 0.5) / gy as f32 * y_max,
                ];
                let mesh_hit = tris.iter().any(|tri| inside(center, tri));
                let density_hit = density[gy_i * gx + gx_i] > 0.5;
                if mesh_hit || density_hit {
                    either += 1;
                }
                if mesh_hit && density_hit {
                    both += 1;
                }
            }
        }
        let iou = both as f32 / either.max(1) as f32;
        println!("density silhouette: IoU {iou:.3} (both {both}, either {either})");
        assert!(
            iou > 0.75,
            "density silhouette IoU {iou:.3} vs mesh coverage"
        );
    }

    /// Phase 9.1c shading-parity prerequisite: a density field that only
    /// carries occupancy cannot shade a sheet. Splat per-sample surface
    /// normals (central differences on the section grid) weighted by the
    /// same coherence, and compare against averaged mesh face normals at
    /// covered cells — mean cosine is the shading-parityulp number a GPU
    /// density trace would have to beat to replace triangle shading.
    #[test]
    fn density_normals_track_mesh_normals() {
        let mut shell = Shell::hanging_rect(cloth(), [24, 20], [3.0, 2.5]);
        for p in &mut shell.positions {
            p[2] = 0.15 * (p[0] * 2.0).sin() * (p[1] * 1.3).cos();
        }
        let cols = shell.cols;
        for link in &mut shell.links {
            let (low, high) = (link.a.min(link.b), link.a.max(link.b));
            if low / cols < 12 && high / cols >= 12 {
                link.failed = true;
            }
        }
        let rho = shell.coherence(&shell.clamped_anchors());
        let rows = shell.rows;
        let sample_normal = |index: usize| -> [f32; 3] {
            let row = index / cols;
            let col = index % cols;
            let left = shell.positions[row * cols + col.saturating_sub(1)];
            let right = shell.positions[row * cols + (col + 1).min(cols - 1)];
            let down = shell.positions[row.saturating_sub(1) * cols + col];
            let up = shell.positions[(row + 1).min(rows - 1) * cols + col];
            let dx = [right[0] - left[0], right[1] - left[1], right[2] - left[2]];
            let dy = [up[0] - down[0], up[1] - down[1], up[2] - down[2]];
            // dy x dx: matches the face winding ([a,c,b] / [b,c,d]) the
            // mesh normals use — measured cos was -0.9998 before alignment.
            let n = [
                dy[1] * dx[2] - dy[2] * dx[1],
                dy[2] * dx[0] - dy[0] * dx[2],
                dy[0] * dx[1] - dy[1] * dx[0],
            ];
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2])
                .sqrt()
                .max(1.0e-12);
            [n[0] / len, n[1] / len, n[2] / len]
        };
        let (gx, gy) = (48usize, 40usize);
        let (x_max, y_max) = (3.0f32, 2.5f32);
        let mut normal_sum = vec![[0.0f32; 3]; gx * gy];
        let mut weight_sum = vec![0.0f32; gx * gy];
        for (index, value) in rho.iter().enumerate() {
            if *value <= 0.0 {
                continue;
            }
            let p = shell.positions[index];
            let n = sample_normal(index);
            let cx = (p[0] / x_max * gx as f32) as i32;
            let cy = (p[1] / y_max * gy as f32) as i32;
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (qx, qy) = (cx + dx, cy + dy);
                    if qx >= 0 && qy >= 0 && (qx as usize) < gx && (qy as usize) < gy {
                        let cell = qy as usize * gx + qx as usize;
                        for axis in 0..3 {
                            normal_sum[cell][axis] += n[axis] * value;
                        }
                        weight_sum[cell] += value;
                    }
                }
            }
        }
        let tris = shell.surface_tris();
        let inside = |p: [f32; 2], tri: &[[f32; 3]; 3]| -> bool {
            let bary = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| {
                (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])
            };
            let d = bary(
                [tri[0][0], tri[0][1]],
                [tri[1][0], tri[1][1]],
                [tri[2][0], tri[2][1]],
            );
            if d.abs() < 1.0e-12 {
                return false;
            }
            let u = bary(p, [tri[1][0], tri[1][1]], [tri[2][0], tri[2][1]]) / d;
            let v = bary([tri[0][0], tri[0][1]], p, [tri[2][0], tri[2][1]]) / d;
            u >= 0.0 && v >= 0.0 && u + v <= 1.0
        };
        let (mut dot_sum, mut compared) = (0.0f64, 0usize);
        for gy_i in 0..gy {
            for gx_i in 0..gx {
                let cell = gy_i * gx + gx_i;
                if weight_sum[cell] <= 0.0 {
                    continue;
                }
                let center = [
                    (gx_i as f32 + 0.5) / gx as f32 * x_max,
                    (gy_i as f32 + 0.5) / gy as f32 * y_max,
                ];
                let mut mesh_n = [0.0f32; 3];
                let mut hits = 0usize;
                for tri in &tris {
                    if inside(center, tri) {
                        let e1 = [
                            tri[1][0] - tri[0][0],
                            tri[1][1] - tri[0][1],
                            tri[1][2] - tri[0][2],
                        ];
                        let e2 = [
                            tri[2][0] - tri[0][0],
                            tri[2][1] - tri[0][1],
                            tri[2][2] - tri[0][2],
                        ];
                        mesh_n[0] += e1[1] * e2[2] - e1[2] * e2[1];
                        mesh_n[1] += e1[2] * e2[0] - e1[0] * e2[2];
                        mesh_n[2] += e1[0] * e2[1] - e1[1] * e2[0];
                        hits += 1;
                    }
                }
                if hits == 0 {
                    continue;
                }
                let mlen = (mesh_n[0] * mesh_n[0] + mesh_n[1] * mesh_n[1] + mesh_n[2] * mesh_n[2])
                    .sqrt()
                    .max(1.0e-12);
                let slen = (normal_sum[cell][0] * normal_sum[cell][0]
                    + normal_sum[cell][1] * normal_sum[cell][1]
                    + normal_sum[cell][2] * normal_sum[cell][2])
                    .sqrt()
                    .max(1.0e-12);
                let dot: f64 = (0..3)
                    .map(|axis| (normal_sum[cell][axis] / slen * (mesh_n[axis] / mlen)) as f64)
                    .sum();
                dot_sum += dot;
                compared += 1;
            }
        }
        let mean_dot = dot_sum / compared.max(1) as f64;
        println!("density normals: mean cos vs mesh {mean_dot:.4} over {compared} cells");
        assert!(compared > 100, "too few comparable cells: {compared}");
        assert!(mean_dot > 0.85, "density normal mean cos {mean_dot:.4}");
    }

    #[test]
    fn impulse_wave_and_nucleate_tear_disturb_and_open_membrane() {
        let mut sheet = Shell::hanging_rect(cloth(), [24, 20], [3.0, 2.5]);
        let center = [1.5, 1.25, 0.0];
        let touched = sheet.impulse_wave(center, [0.0, 0.0, 1.0], 0.85, 14.0, 1.0 / 120.0);
        assert!(touched > 20, "expected wave to couple many samples, got {touched}");
        let failed = sheet.nucleate_tear(center, [0.0, 0.0, 1.0], [0.15, 1.0, 0.0], 0.45, 7, 1.0 / 120.0);
        assert!(failed > 4, "expected jagged rip links to fail, got {failed}");
        for _ in 0..30 {
            sheet.step(1.0 / 120.0, [0.0, -9.81, 0.0]);
        }
        assert!(sheet.max_displacement(2) > 0.05, "membrane should visibly billow");
        assert!(sheet.positions.iter().all(|p| p.iter().all(|v| v.is_finite())));
    }

    #[test]
    fn fracture_spall_opens_jagged_hole_and_detaches_chunks() {
        let mut wall = Shell::hanging_rect(cloth(), [24, 16], [6.0, 4.0]);
        wall.clamped.fill(true);
        let center = [3.0, 2.0, 0.0];
        let cleared = wall.fracture_spall(
            center,
            [0.0, 0.0, 1.0],
            0.55,
            1.25,
            [0.0, 0.0, 0.6],
            4.5,
            42,
            1.0 / 120.0,
        );
        assert!(cleared > 4, "expected breach aperture vertices cleared, got {cleared}");
        let released = wall.released_components();
        let multi_vertex = released.iter().filter(|c| c.len() >= 3).count();
        assert!(
            multi_vertex >= 4,
            "expected multiple connected masonry chunks detached, got {multi_vertex}"
        );
    }

    #[test]
    fn active_information_q_tear_axis_and_peak_speed_couple_through_one_field() {
        let mut sheet = Shell::hanging_rect(cloth(), [24, 20], [3.0, 2.5]);
        let center = [1.5, 1.25, 0.0];
        let dt = 1.0 / 120.0;
        assert!(sheet.peak_speed(dt) < 1.0e-4, "rest sheet starts calm");
        // Seed an anisotropic horizontal strain ridge so Q = -∇²R/R varies
        // steeply along vertical v (dv > du) -> selects horizontal weft seam.
        for link in &mut sheet.links {
            if link.kind != LinkKind::Bending {
                let py = 0.5 * (sheet.positions[link.a][1] + sheet.positions[link.b][1]);
                if (py - center[1]).abs() < 0.20 {
                    link.state.strain = 0.18;
                }
            }
        }
        let axis = sheet.active_information_tear_axis(center);
        assert_eq!(axis, [1.0, 0.0, 0.0], "horizontal Q ridge parts weft seam");
        sheet.impulse_wave(center, [0.0, 0.0, 1.0], 0.8, 12.0, dt);
        assert!(sheet.peak_speed(dt) > 0.5, "impact wakes kinetic speed");
    }
}
