//! Thin-shell projection: a 3D cloth section, not a scalar heightfield.
//!
//! Position-based dynamics on one grid: in-plane structural links, shear and
//! bending links, gravity, a clamped roof row, and strain-driven shell damage.
//! The record is the same `MaterialSection` as the bulk and the renderer; a
//! tear is damage crossing the fracture energy, never a scripted hole.

use crate::damage::UniaxialState;
use crate::flow::VelocityField;
use crate::material::MaterialSection;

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

#[derive(Clone, Debug, PartialEq)]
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
    pub links: Vec<ShellLink>,
    pub damping: f32,
    /// Solver sweep cap; the loop exits earlier when the membrane residual is
    /// below its elastic resolution.
    pub iterations: usize,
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
        shell.thickness = thickness;
        shell
    }

    /// A hanging cloth in the XY plane, clamped along the top row.
    pub fn hanging(material: MaterialSection, grid: usize, size: f32) -> Self {
        Self::hanging_rect(material, [grid, grid], [size, size])
    }

    /// A hanging rectangular cloth, clamped along the top row. The grid and the
    /// extent are the section's quadratature, not a type.
    pub fn hanging_rect(
        material: MaterialSection,
        grid: [usize; 2],
        extent: [f32; 2],
    ) -> Self {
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
            links,
            // The material's damping, not a solver constant.
            damping: material.damping,
            iterations: 16,
        }
    }

    /// Clamp the left and right columns: a banner under in-plane tension.
    pub fn clamp_columns(&mut self) {
        for row in 0..self.rows {
            self.clamped[row * self.cols] = true;
            self.clamped[row * self.cols + self.cols - 1] = true;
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
            structural_residual = self.solve(LinkKind::Structural);
            shear_residual = self.solve(LinkKind::Shear);
            residual = structural_residual.max(shear_residual);
            // Bending is cosmetic stiffness, not the membrane's residual; it
            // gets every other sweep and keeps the structural budget.
            if sweeps % 2 == 0 {
                self.solve(LinkKind::Bending);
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
    /// the links of this kind.
    fn solve(&mut self, kind: LinkKind) -> f32 {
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
        for link in &mut self.links {
            if link.failed || link.kind == LinkKind::Bending {
                continue;
            }
            let a = self.positions[link.a];
            let b = self.positions[link.b];
            let delta = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
            let length = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
            let strain = (length - link.rest) / link.rest.max(1.0e-9);
            link.state.step(&material, strain);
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

    fn resolve_support(&mut self, support: &crate::projection::FieldSupport) {
        for index in 0..self.positions.len() {
            if self.clamped[index] {
                continue;
            }
            let point = self.positions[index];
            let cell = [
                ((point[0] - support.origin[0]) / support.cell).floor() as i32,
                ((point[1] - support.origin[1]) / support.cell).floor() as i32,
                ((point[2] - support.origin[2]) / support.cell).floor() as i32,
            ];
            if cell.iter().any(|value| *value < 0)
                || cell[0] as usize >= support.dims[0]
                || cell[1] as usize >= support.dims[1]
                || cell[2] as usize >= support.dims[2]
            {
                continue;
            }
            if !support.blocked(cell) {
                continue;
            }
            let min = [
                support.origin[0] + cell[0] as f32 * support.cell,
                support.origin[1] + cell[1] as f32 * support.cell,
                support.origin[2] + cell[2] as f32 * support.cell,
            ];
            let t = [
                (point[0] - min[0]) / support.cell,
                (point[1] - min[1]) / support.cell,
                (point[2] - min[2]) / support.cell,
            ];
            // Leave through the face the sample entered: the motion's own
            // axis. Nearest-face projection lets a fast sample tunnel past the
            // entry face and exit the far side.
            let previous = self.previous[index];
            let velocity = [
                point[0] - previous[0],
                point[1] - previous[1],
                point[2] - previous[2],
            ];
            let axis = (0..3)
                .max_by(|left, right| velocity[*left].abs().total_cmp(&velocity[*right].abs()))
                .unwrap_or(1);
            let skin = support.cell * 1.0e-3;
            let mut pushed = point;
            if velocity[axis].abs() > 1.0e-9 {
                pushed[axis] = if velocity[axis] < 0.0 {
                    min[axis] + support.cell + skin
                } else {
                    min[axis] - skin
                };
            } else {
                let faces = [t[0], 1.0 - t[0], t[1], 1.0 - t[1], t[2], 1.0 - t[2]];
                let (face, _) = faces
                    .iter()
                    .enumerate()
                    .min_by(|left, right| left.1.total_cmp(right.1))
                    .expect("six faces");
                let fallback = face / 2;
                pushed[fallback] = if face % 2 == 0 {
                    min[fallback] - skin
                } else {
                    min[fallback] + support.cell + skin
                };
            }
            self.positions[index] = pushed;
            self.previous[index] = pushed;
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

    /// The components a tear has detached from the slab's frame: the pieces
    /// the one clock now owns.
    pub fn released_components(&self) -> Vec<Vec<usize>> {
        self.components()
            .into_iter()
            .filter(|component| {
                !component.iter().any(|&index| {
                    let row = index / self.cols;
                    let column = index % self.cols;
                    row == 0
                        || row + 1 == self.rows
                        || column == 0
                        || column + 1 == self.cols
                })
            })
            .collect()
    }

    /// Release the clamps of components that no longer reach the slab's outer
    /// frame. A wall is held at its boundary; once a tear detaches an interior
    /// component it is free, and the one clock moves it.
    pub fn release_detached_components(&mut self) -> usize {
        let mut released = 0usize;
        for component in self.components() {
            let held = component.iter().any(|&index| {
                let row = index / self.cols;
                let column = index % self.cols;
                row == 0 || row + 1 == self.rows || column == 0 || column + 1 == self.cols
            });
            if held {
                continue;
            }
            for index in component {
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
        let speed = (velocity[0] * velocity[0]
            + velocity[1] * velocity[1]
            + velocity[2] * velocity[2])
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
        let reaction_speed = (velocity[0] * velocity[0]
            + velocity[1] * velocity[1]
            + velocity[2] * velocity[2])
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

    /// Visit every emitted face as `(fragment, anchor, triangle)`. A face whose
    /// structural edges hold is one triangle pair. A face touching a severed
    /// edge is split at its edge midpoints and only the sub-triangles away from
    /// the cut are kept, so the hole is half a cell deep and follows the cut
    /// line; the anchor is the corner the kept sub-triangle belongs to, so a
    /// piece range can follow the same cut.
    fn for_each_face(&self, mut visit: impl FnMut(bool, usize, [[f32; 3]; 3])) {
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
        // A fragment is a face whose corners are mutually disconnected — a
        // shard torn from every side. A face that straddles a cut still shares
        // a component on one side, so it is split at the cut, not discarded.
        let mut label = vec![usize::MAX; self.positions.len()];
        for (index, component) in self.components().iter().enumerate() {
            for &sample in component {
                label[sample] = index;
            }
        }
        let shard = |a: usize, b: usize, c: usize| {
            label[a] != label[b] && label[b] != label[c] && label[a] != label[c]
        };
        let mid = |a: [f32; 3], b: [f32; 3]| {
            [
                (a[0] + b[0]) * 0.5,
                (a[1] + b[1]) * 0.5,
                (a[2] + b[2]) * 0.5,
            ]
        };
        // A transmissive section is a thin volume, not a surface: emit the two
        // boundaries at +-half the shell thickness. Then one dielectric law
        // (entry, exit, absorption) serves a water sheet and a glass sphere
        // alike. An opaque section stays one boundary; the shader faces it to
        // the ray, so a second face would only cost triangles.
        let half = if self.material.transmission > 0.0 {
            self.thickness.max(0.0) * 0.5
        } else {
            0.0
        };
        let mut emit = |fragment: bool, anchor: usize, triangle: [[f32; 3]; 3]| {
            if half <= 0.0 {
                visit(fragment, anchor, triangle);
                return;
            }
            let e1 = [
                triangle[1][0] - triangle[0][0],
                triangle[1][1] - triangle[0][1],
                triangle[1][2] - triangle[0][2],
            ];
            let e2 = [
                triangle[2][0] - triangle[0][0],
                triangle[2][1] - triangle[0][1],
                triangle[2][2] - triangle[0][2],
            ];
            let n = [
                e1[1] * e2[2] - e1[2] * e2[1],
                e1[2] * e2[0] - e1[0] * e2[2],
                e1[0] * e2[1] - e1[1] * e2[0],
            ];
            let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            if length <= 1.0e-9 {
                visit(fragment, anchor, triangle);
                return;
            }
            let offset = |point: [f32; 3], sign: f32| {
                [
                    point[0] + n[0] / length * half * sign,
                    point[1] + n[1] / length * half * sign,
                    point[2] + n[2] / length * half * sign,
                ]
            };
            let front = [
                offset(triangle[0], 1.0),
                offset(triangle[1], 1.0),
                offset(triangle[2], 1.0),
            ];
            visit(fragment, anchor, front);
            let back = [
                offset(triangle[2], -1.0),
                offset(triangle[1], -1.0),
                offset(triangle[0], -1.0),
            ];
            visit(fragment, anchor, back);
        };
        for row in 0..self.rows - 1 {
            for column in 0..self.cols - 1 {
                let a = row * self.cols + column;
                let b = a + 1;
                let c = a + self.cols;
                let d = c + 1;
                // Top face: structural edges a-b and a-c share a.
                if !severed[a * 2] && !severed[a * 2 + 1] {
                    emit(false, a, [self.positions[a], self.positions[c], self.positions[b]]);
                } else if shard(a, b, c) {
                    emit(true, a, [self.positions[a], self.positions[c], self.positions[b]]);
                } else {
                    let (p0, p1, p2) = (self.positions[a], self.positions[b], self.positions[c]);
                    let m01 = mid(p0, p1);
                    let m12 = mid(p1, p2);
                    let m20 = mid(p2, p0);
                    let f1 = severed[a * 2];
                    let f2 = severed[a * 2 + 1];
                    if !f1 && !f2 {
                        emit(false, a, [p0, m01, m20]);
                    }
                    if !f1 {
                        emit(false, b, [m01, p1, m12]);
                    }
                    if !f2 {
                        emit(false, c, [m12, p2, m20]);
                    }
                    // The central sub-triangle borders the cut; it belongs to
                    // the side the cut did not sever.
                    let anchor = if f1 {
                        if f2 {
                            b
                        } else {
                            c
                        }
                    } else {
                        b
                    };
                    emit(false, anchor, [m01, m12, m20]);
                }
                // Bottom face: structural edges b-d and c-d share d.
                if !severed[b * 2 + 1] && !severed[c * 2] {
                    emit(false, d, [self.positions[b], self.positions[c], self.positions[d]]);
                } else if shard(b, c, d) {
                    emit(true, d, [self.positions[b], self.positions[c], self.positions[d]]);
                } else {
                    let (p0, p1, p2) = (self.positions[d], self.positions[b], self.positions[c]);
                    let m01 = mid(p0, p1);
                    let m12 = mid(p1, p2);
                    let m20 = mid(p2, p0);
                    let f1 = severed[b * 2 + 1];
                    let f2 = severed[c * 2];
                    if !f1 && !f2 {
                        emit(false, d, [p0, m01, m20]);
                    }
                    if !f1 {
                        emit(false, b, [m01, p1, m12]);
                    }
                    if !f2 {
                        emit(false, c, [m12, p2, m20]);
                    }
                    let anchor = if f1 {
                        if f2 {
                            b
                        } else {
                            c
                        }
                    } else {
                        b
                    };
                    emit(false, anchor, [m01, m12, m20]);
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

    /// `piece_tris` with each piece's component key (its lowest sample index),
    /// so a consumer can bind state to a piece without matching bounds.
    pub fn piece_tris_keyed(&self) -> Vec<(usize, Vec<[[f32; 3]; 3]>, ([f32; 3], [f32; 3]))> {
        let components = self.components();
        let mut label = vec![usize::MAX; self.positions.len()];
        for (index, component) in components.iter().enumerate() {
            for &sample in component {
                label[sample] = index;
            }
        }
        let mut pieces: Vec<(Vec<[[f32; 3]; 3]>, ([f32; 3], [f32; 3]))> = components
            .iter()
            .map(|_| {
                (
                    Vec::new(),
                    ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]),
                )
            })
            .collect();
        self.for_each_face(|fragment, anchor, triangle| {
            if fragment {
                return;
            }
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
    pub fn displacement_outside_band(
        &self,
        center: [f32; 3],
        half: [f32; 3],
        axis: usize,
    ) -> f32 {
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
    fn a_torn_cell_splits_its_boundary_faces_instead_of_dropping_them() {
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
        assert!(!intact.is_empty());
        // A face that still shares a component on one side is split, not
        // discarded; only mutually disconnected shards become fragments.
        let pieces = shell.piece_tris();
        let published: usize = pieces.iter().map(|(triangles, _)| triangles.len()).sum();
        assert_eq!(
            published,
            intact.len(),
            "the piece range dropped the cut-consistent boundary sub-triangles"
        );
        assert!(
            published + shell.fragment_tris().len() <= 8192,
            "the section exceeds the triangle cap"
        );
    }

    #[test]
    fn a_clean_cut_follows_the_cut_line_at_half_cell_depth() {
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
        assert!(fragments.is_empty(), "a clean cut leaves no shards");
        let pieces = shell.piece_tris();
        assert_eq!(pieces.len(), 2, "the cut splits the sheet into two pieces");
        let published: usize = pieces.iter().map(|(triangles, _)| triangles.len()).sum();
        assert_eq!(
            published,
            intact.len(),
            "the piece ranges must cover the intact tessellation"
        );
        assert!(published <= 8192, "{published} triangles over the section cap");
        // The boundary runs through the midpoint between the last intact row
        // and the first released row: half a cell, not the cell centre.
        let upper = cut_row - 1;
        let lower = cut_row;
        let column = 5usize;
        let mid_y = (shell.rest[upper * cols + column][1] + shell.rest[lower * cols + column][1])
            * 0.5;
        let mut reaches = 0usize;
        for (triangles, _) in &pieces {
            for triangle in triangles {
                for point in triangle {
                    if (point[1] - mid_y).abs() < 1.0e-4 {
                        reaches += 1;
                    }
                }
            }
        }
        assert!(
            reaches > 0,
            "no piece face reaches the cut midpoint at y {mid_y}"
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
        assert!(shell.positions.iter().all(|p| p.iter().all(|v| v.is_finite())));
    }

    #[test]
    fn a_clamped_cloth_sags_and_stays_finite() {
        let mut shell = Shell::hanging(cloth(), 16, 0.4);
        for _ in 0..400 {
            shell.step(1.0e-3, [0.0, -9.81, 0.0]);
        }
        assert!(shell.positions.iter().all(|p| p.iter().all(|v| v.is_finite())));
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
        let band_center = [0.2, 0.18, 0.0];
        let pull = shell.displacement_in_band(band_center, [0.14, 0.03, 0.2], 0);
        let out_of_plane = shell.displacement_in_band(band_center, [0.14, 0.03, 0.2], 2);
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
                let a = shell.positions[link.a];
                let b = shell.positions[link.b];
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
            part.iter().map(|&i| shell.positions[i][1] as f64).sum::<f64>() / part.len() as f64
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
        let published: usize = shell
            .piece_tris()
            .iter()
            .map(|(triangles, _)| triangles.len())
            .sum();
        assert_eq!(published, intact, "the slab's ranges cover its tessellation");
        assert!(published <= 8192);
    }

    #[test]
    fn a_free_shell_sample_stops_on_a_blocked_support_cell() {
        let mut support = crate::projection::FieldSupport::new([8, 8, 8], [0.0; 3], 0.25)
            .expect("support");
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
            shell
                .links
                .iter()
                .filter(|link| link.failed)
                .all(|link| {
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
        let far = shell
            .links
            .iter()
            .filter(|link| link.failed)
            .all(|link| {
                let p = shell.positions[link.a];
                (p[0] - 0.2).abs() < 0.5 && (p[1] - 0.2).abs() < 0.5
            });
        assert!(far, "links outside the patch failed");
    }

    #[test]
    fn released_components_lists_the_detached_piece() {
        let mut shell = Shell::slab(cloth(), [12, 10], [2.0, 1.5], 0.15);
        shell.clamped.fill(true);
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
            drifter.positions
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
        assert_eq!(flowed.positions, still.positions, "empty field moved a sample");
        assert_eq!(flowed.previous, still.previous, "empty field changed the clocks");
        assert_eq!(flowed_report, still_report, "empty field changed the solve");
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
}
