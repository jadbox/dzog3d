//! One frame, one support, one clock, one provenance for every projection.
//!
//! Bulk (MLS-MPM) and shell (thin sheet) are projections of the same
//! `MaterialSection` on the same support and clock. Their equations differ;
//! their frame, support sampling, step, and provenance do not. A projection
//! never owns a private world: it is a set of quadrature samples over the one
//! support, and its simulated state is `Inferred`.

use rheo_algebra::FieldFrame;

use crate::bulk::{BulkBody, BulkGrid, step as bulk_step};
use crate::flow::VelocityField;
use crate::projectile::ProjectileSection;
use crate::provenance::Origin;
use crate::shell::Shell;

/// The one support occupancy. A cell is a wall, free space, or an aperture
/// with the fraction of its boundary that is open. Physics reads the record;
/// the renderer projects it per stratum (GI fraction, optics/scatter mask).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Occupancy {
    Blocked,
    Free,
    Aperture(f32),
}

impl Occupancy {
    pub fn from_projection(open: u8, fraction: f32) -> Self {
        if open == 0 {
            Self::Blocked
        } else if fraction >= 1.0 {
            Self::Free
        } else {
            Self::Aperture(fraction.clamp(0.0, 1.0))
        }
    }

    pub fn byte(self) -> u8 {
        match self {
            Self::Blocked => 0,
            Self::Free => 1,
            Self::Aperture(_) => 2,
        }
    }

    pub fn transmission(self) -> f32 {
        match self {
            Self::Blocked => 0.0,
            Self::Free => 1.0,
            Self::Aperture(fraction) => fraction.clamp(0.0, 1.0),
        }
    }

    pub fn is_open(self) -> bool {
        !matches!(self, Self::Blocked)
    }

    pub fn is_aperture(self) -> bool {
        matches!(self, Self::Aperture(_))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FieldSupport {
    pub dims: [usize; 3],
    pub origin: [f32; 3],
    pub cell: f32,
    pub cells: Vec<Occupancy>,
}

impl FieldSupport {
    pub fn new(dims: [usize; 3], origin: [f32; 3], cell: f32) -> Result<Self, String> {
        if dims.iter().any(|value| *value == 0)
            || !origin.iter().all(|value| value.is_finite())
            || !cell.is_finite()
            || cell <= 0.0
        {
            return Err("field support is invalid".into());
        }
        Ok(Self {
            dims,
            origin,
            cell,
            cells: vec![Occupancy::Free; dims[0] * dims[1] * dims[2]],
        })
    }

    /// A released component is no longer support: clear the cells its rest
    /// surface occupied, so the one support does not hold the debris it lost.
    pub fn clear_shell_component(&mut self, shell: &Shell, component: &[usize]) {
        let radius = (shell.thickness * 0.5).max(self.cell * 0.55);
        for &sample in component {
            let point = shell.positions[sample];
            let low = [
                ((point[0] - radius - self.origin[0]) / self.cell).floor() as i32,
                ((point[1] - radius - self.origin[1]) / self.cell).floor() as i32,
                ((point[2] - radius - self.origin[2]) / self.cell).floor() as i32,
            ];
            let high = [
                ((point[0] + radius - self.origin[0]) / self.cell).floor() as i32,
                ((point[1] + radius - self.origin[1]) / self.cell).floor() as i32,
                ((point[2] + radius - self.origin[2]) / self.cell).floor() as i32,
            ];
            for z in low[2]..=high[2] {
                for y in low[1]..=high[1] {
                    for x in low[0]..=high[0] {
                        if x >= 0 && y >= 0 && z >= 0 {
                            self.set_blocked([x as usize, y as usize, z as usize], false);
                        }
                    }
                }
            }
        }
    }

    pub fn set_blocked(&mut self, cell: [usize; 3], blocked: bool) {
        if cell[0] < self.dims[0] && cell[1] < self.dims[1] && cell[2] < self.dims[2] {
            let index = (cell[2] * self.dims[1] + cell[1]) * self.dims[0] + cell[0];
            if blocked {
                self.cells[index] = Occupancy::Blocked;
            } else if !self.cells[index].is_open() {
                self.cells[index] = Occupancy::Free;
            }
        }
    }

    /// Open a cell as a breach aperture. The projectile sees it as free; the
    /// renderer projects it as a portal. An already-aperture cell stays so.
    pub fn set_aperture(&mut self, cell: [usize; 3], open: bool) {
        if open {
            self.set_aperture_fraction(cell, 1.0);
        } else if cell[0] < self.dims[0] && cell[1] < self.dims[1] && cell[2] < self.dims[2] {
            let index = (cell[2] * self.dims[1] + cell[1]) * self.dims[0] + cell[0];
            if self.cells[index].is_aperture() {
                self.cells[index] = Occupancy::Free;
            }
        }
    }

    /// A fractional breach aperture. Direct shadows and GI read this same
    /// record, so a 0.5 cell transmits 0.5 in both.
    pub fn set_aperture_fraction(&mut self, cell: [usize; 3], fraction: f32) {
        if cell[0] < self.dims[0] && cell[1] < self.dims[1] && cell[2] < self.dims[2] {
            let index = (cell[2] * self.dims[1] + cell[1]) * self.dims[0] + cell[0];
            self.cells[index] = Occupancy::Aperture(fraction.clamp(0.0, 1.0));
        }
    }

    /// Stamp a shell section's rest boundary into the one support. The section
    /// owns its geometry; a caller must not repeat its AABB. Cells within the
    /// section thickness (or one support cell) of a triangle are blocked.
    pub fn stamp_shell(&mut self, shell: &Shell) {
        let radius = (shell.thickness * 0.5).max(self.cell * 0.55);
        for (_, triangles, _) in shell.piece_tris_keyed() {
            for triangle in triangles {
                let mut lo = [usize::MAX; 3];
                let mut hi = [0usize; 3];
                for axis in 0..3 {
                    let min = triangle
                        .iter()
                        .map(|point| point[axis])
                        .fold(f32::INFINITY, f32::min);
                    let max = triangle
                        .iter()
                        .map(|point| point[axis])
                        .fold(f32::NEG_INFINITY, f32::max);
                    let first = ((min - radius - self.origin[axis]) / self.cell)
                        .floor()
                        .max(0.0) as usize;
                    let last = ((max + radius - self.origin[axis]) / self.cell)
                        .ceil()
                        .min(self.dims[axis] as f32 - 1.0) as usize;
                    lo[axis] = first;
                    hi[axis] = last;
                }
                for z in lo[2]..=hi[2] {
                    for y in lo[1]..=hi[1] {
                        for x in lo[0]..=hi[0] {
                            let center = [
                                self.origin[0] + (x as f32 + 0.5) * self.cell,
                                self.origin[1] + (y as f32 + 0.5) * self.cell,
                                self.origin[2] + (z as f32 + 0.5) * self.cell,
                            ];
                            if point_triangle_distance(center, triangle) <= radius {
                                self.set_blocked([x, y, z], true);
                            }
                        }
                    }
                }
            }
        }
    }

    /// Project the one fine support into a coarser GI support. A coarse cell
    /// is blocked if any fine cell in its footprint is blocked, an aperture if
    /// any fine cell is an aperture, and free otherwise. This is a sampling
    /// resolution, not a second support authority.
    pub fn project_to(
        &self,
        min: [f32; 3],
        max: [f32; 3],
        dims: [usize; 3],
    ) -> (Vec<u8>, [usize; 3]) {
        let mut bytes = vec![1u8; dims[0] * dims[1] * dims[2]];
        let extent = [
            (max[0] - min[0]).max(1.0e-6),
            (max[1] - min[1]).max(1.0e-6),
            (max[2] - min[2]).max(1.0e-6),
        ];
        for z in 0..self.dims[2] {
            for y in 0..self.dims[1] {
                for x in 0..self.dims[0] {
                    let index = (z * self.dims[1] + y) * self.dims[0] + x;
                    let occupancy = self.cells[index];
                    let center = [
                        self.origin[0] + (x as f32 + 0.5) * self.cell,
                        self.origin[1] + (y as f32 + 0.5) * self.cell,
                        self.origin[2] + (z as f32 + 0.5) * self.cell,
                    ];
                    let mut coarse = [0usize; 3];
                    let mut inside = true;
                    for axis in 0..3 {
                        let t = (center[axis] - min[axis]) / extent[axis];
                        if !(0.0..1.0).contains(&t) {
                            inside = false;
                            break;
                        }
                        coarse[axis] =
                            (t * dims[axis] as f32).floor().min(dims[axis] as f32 - 1.0) as usize;
                    }
                    if !inside {
                        continue;
                    }
                    let target = (coarse[2] * dims[1] + coarse[1]) * dims[0] + coarse[0];
                    match occupancy {
                        Occupancy::Blocked => bytes[target] = 0,
                        Occupancy::Aperture(_) => {
                            if bytes[target] != 0 {
                                bytes[target] = 2;
                            }
                        }
                        Occupancy::Free => {}
                    }
                }
            }
        }
        let mut counts = [0usize; 3];
        for &value in &bytes {
            match value {
                0 => counts[2] += 1,
                2 => counts[1] += 1,
                _ => counts[0] += 1,
            }
        }
        (bytes, counts)
    }

    pub fn is_aperture(&self, cell: [usize; 3]) -> bool {
        if cell[0] >= self.dims[0] || cell[1] >= self.dims[1] || cell[2] >= self.dims[2] {
            return false;
        }
        let index = (cell[2] * self.dims[1] + cell[1]) * self.dims[0] + cell[0];
        self.cells.get(index).is_some_and(|cell| cell.is_aperture())
    }

    pub fn aperture_cells(&self) -> Vec<[usize; 3]> {
        let mut cells = Vec::new();
        for z in 0..self.dims[2] {
            for y in 0..self.dims[1] {
                for x in 0..self.dims[0] {
                    let index = (z * self.dims[1] + y) * self.dims[0] + x;
                    if self.cells[index].is_aperture() {
                        cells.push([x, y, z]);
                    }
                }
            }
        }
        cells
    }

    pub fn blocked(&self, cell: [i32; 3]) -> bool {
        if cell.iter().any(|value| *value < 0) {
            return true;
        }
        if cell[0] as usize >= self.dims[0]
            || cell[1] as usize >= self.dims[1]
            || cell[2] as usize >= self.dims[2]
        {
            return true;
        }
        let index =
            (cell[2] as usize * self.dims[1] + cell[1] as usize) * self.dims[0] + cell[0] as usize;
        self.cells.get(index).is_none_or(|value| !value.is_open())
    }

    pub fn active_cells(&self) -> usize {
        self.cells.iter().filter(|value| value.is_open()).count()
    }

    pub fn apertures(&self) -> usize {
        self.cells
            .iter()
            .filter(|value| value.is_aperture())
            .count()
    }
}

/// The one clock. Every projection advances by the same fixed step; no
/// projection keeps a private dt or step counter.
#[derive(Clone, Debug, PartialEq)]
pub struct SimClock {
    pub frame: FieldFrame,
    pub dt: f32,
    pub step: u64,
}

impl SimClock {
    pub fn new(frame: FieldFrame, dt: f32) -> Result<Self, String> {
        if !dt.is_finite() || dt <= 0.0 {
            return Err("clock dt must be positive and finite".into());
        }
        Ok(Self { frame, dt, step: 0 })
    }

    pub fn advance(&mut self) -> f32 {
        self.step = self.step.wrapping_add(1);
        self.dt
    }
}

/// One projection of the material process. The variants keep their own
/// equations; the frame, support, clock, and provenance are shared.
#[derive(Clone, Debug, PartialEq)]
pub enum Projection {
    Bulk {
        bodies: Vec<BulkBody>,
        grid: BulkGrid,
    },
    Shell(Shell),
    Projectile(ProjectileSection),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProjectionReport {
    pub kind: ProjectionKind,
    pub origin: Origin,
    pub samples: usize,
    pub active_cells: usize,
    pub failed: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectionKind {
    Bulk,
    Shell,
    Projectile,
}

/// The one projection set: it owns the support sampling and the clock, steps
/// every projection once per clock tick, and reports one provenance channel.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldProjections {
    pub support: FieldSupport,
    pub clock: SimClock,
    pub gravity: [f32; 3],
    /// The one velocity field. Empty is still air; every shell projection
    /// samples it through `Shell::step_with_flow`.
    pub flow: VelocityField,
    /// The one pilot phase field, when the scene supplies it. Projectile
    /// guidance is read from this section on every clock tick.
    pub pilot: Option<crate::pilot::TwoSlitPilot>,
    pub projections: Vec<Projection>,
    /// Solver cost history for the shell projections: sweeps per step and the
    /// residual left. Diagnostics are not state; they never feed the solve.
    pub solver: SolverStats,
}

/// Aggregated shell solver cost over the projection set's steps.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SolverStats {
    pub steps: u64,
    pub sweeps: u64,
    pub max_sweeps: u32,
    pub residual_sum: f64,
    pub max_residual: f32,
    pub structural_residual_sum: f64,
    pub shear_residual_sum: f64,
    /// Steps that hit the sweep cap.
    pub at_cap: u64,
}

impl SolverStats {
    pub fn average_sweeps(&self) -> f32 {
        if self.steps == 0 {
            return 0.0;
        }
        self.sweeps as f32 / self.steps as f32
    }

    pub fn mean_residual(&self) -> f32 {
        if self.steps == 0 {
            return 0.0;
        }
        (self.residual_sum / self.steps as f64) as f32
    }

    pub fn mean_structural_residual(&self) -> f32 {
        if self.steps == 0 {
            return 0.0;
        }
        (self.structural_residual_sum / self.steps as f64) as f32
    }

    pub fn mean_shear_residual(&self) -> f32 {
        if self.steps == 0 {
            return 0.0;
        }
        (self.shear_residual_sum / self.steps as f64) as f32
    }
}

impl FieldProjections {
    pub fn new(support: FieldSupport, clock: SimClock, gravity: [f32; 3]) -> Self {
        Self {
            support,
            clock,
            gravity,
            flow: VelocityField::default(),
            pilot: None,
            projections: Vec::new(),
            solver: SolverStats::default(),
        }
    }

    /// Install the one pilot phase field for the projectile projections. The
    /// field carries form only; each projectile keeps its own velocity/energy.
    pub fn set_pilot(&mut self, pilot: Option<crate::pilot::TwoSlitPilot>) -> &mut Self {
        self.pilot = pilot;
        self
    }

    /// Install the one velocity field every shell samples. Empty clears it.
    pub fn set_flow(&mut self, flow: VelocityField) -> &mut Self {
        self.flow = flow;
        self
    }

    /// Still air: every shell steps exactly as `Shell::step`.
    pub fn clear_flow(&mut self) -> &mut Self {
        self.flow = VelocityField::default();
        self
    }

    /// Attach a bulk body, sampling the one support with a grid of the same
    /// dims/origin/cell.
    pub fn add_bulk(&mut self, bodies: Vec<BulkBody>) -> &mut Self {
        let grid = BulkGrid::new(self.support.origin, self.support.cell, self.support.dims);
        self.projections.push(Projection::Bulk { bodies, grid });
        self
    }

    pub fn add_shell(&mut self, shell: Shell) -> &mut Self {
        self.projections.push(Projection::Shell(shell));
        self
    }

    pub fn add_projectile(&mut self, section: ProjectileSection) -> &mut Self {
        self.projections.push(Projection::Projectile(section));
        self
    }

    /// Apply the one pilot field as common-mode guidance. Bulk bodies and
    /// shells are translated by `∇S` at their section centre; internal
    /// positions/previous move together, so the solver sees the same internal
    /// velocity and the body's energy is not rewritten. Projectiles read the
    /// field at their own position. A section whose target centre is blocked
    /// is left to its own support boundary.
    fn apply_pilot(&mut self, dt: f32) -> Result<(), String> {
        use crate::pilot::PilotField;
        let Some(pilot) = self.pilot else {
            return Ok(());
        };
        let support = &self.support;
        let cell_of = |point: [f32; 3]| -> [i32; 3] {
            [
                ((point[0] - support.origin[0]) / support.cell).floor() as i32,
                ((point[1] - support.origin[1]) / support.cell).floor() as i32,
                ((point[2] - support.origin[2]) / support.cell).floor() as i32,
            ]
        };
        for projection in &mut self.projections {
            match projection {
                Projection::Bulk { bodies, .. } => {
                    for body in bodies {
                        let count = body.particles.len();
                        if count == 0 {
                            continue;
                        }
                        let mut center = [0.0f32; 3];
                        for particle in &body.particles {
                            for axis in 0..3 {
                                center[axis] += particle.position[axis];
                            }
                        }
                        for axis in 0..3 {
                            center[axis] /= count as f32;
                        }
                        let guidance = pilot.guidance(center);
                        if !guidance.iter().all(|value| value.is_finite()) {
                            return Err("pilot guidance is not finite".into());
                        }
                        let target = [
                            center[0] + guidance[0] * dt,
                            center[1] + guidance[1] * dt,
                            center[2] + guidance[2] * dt,
                        ];
                        if support.blocked(cell_of(target)) {
                            continue;
                        }
                        for particle in &mut body.particles {
                            for axis in 0..3 {
                                particle.position[axis] += guidance[axis] * dt;
                            }
                        }
                    }
                }
                Projection::Shell(shell) => {
                    let free: Vec<usize> = (0..shell.positions.len())
                        .filter(|index| !shell.clamped[*index])
                        .collect();
                    if free.is_empty() {
                        continue;
                    }
                    let mut center = [0.0f32; 3];
                    for &index in &free {
                        for axis in 0..3 {
                            center[axis] += shell.positions[index][axis];
                        }
                    }
                    for axis in 0..3 {
                        center[axis] /= free.len() as f32;
                    }
                    let guidance = pilot.guidance(center);
                    if !guidance.iter().all(|value| value.is_finite()) {
                        return Err("pilot guidance is not finite".into());
                    }
                    let target = [
                        center[0] + guidance[0] * dt,
                        center[1] + guidance[1] * dt,
                        center[2] + guidance[2] * dt,
                    ];
                    if support.blocked(cell_of(target)) {
                        continue;
                    }
                    for &index in &free {
                        for axis in 0..3 {
                            // positions and previous move together: the solver
                            // sees the same internal velocity; the field has
                            // supplied displacement, not energy.
                            shell.positions[index][axis] += guidance[axis] * dt;
                            shell.previous[index][axis] += guidance[axis] * dt;
                        }
                    }
                }
                Projection::Projectile(section) => {
                    crate::pilot::guide_projectile(section, &pilot)?;
                }
            }
        }
        Ok(())
    }

    /// One clock tick for every projection. The same support and gravity are
    /// supplied to each; no projection advances on its own.
    pub fn step(&mut self) -> Result<(), String> {
        let dt = self.clock.advance();
        self.apply_pilot(dt)?;
        let support = &self.support;
        let gravity = self.gravity;
        let flow = &self.flow;
        for projection in &mut self.projections {
            match projection {
                Projection::Bulk { bodies, grid } => {
                    bulk_step(grid, bodies.as_mut_slice(), support, gravity, dt);
                }
                Projection::Shell(shell) => {
                    // One projection step: flow + solver + the one support.
                    // A torn component lands on the same boundary as every
                    // other projection; there is no debris-only floor.
                    let report = shell.step_in_field(dt, gravity, flow, Some(support));
                    self.solver.steps += 1;
                    self.solver.sweeps += u64::from(report.sweeps);
                    self.solver.max_sweeps = self.solver.max_sweeps.max(report.sweeps);
                    self.solver.residual_sum += f64::from(report.residual);
                    self.solver.structural_residual_sum += f64::from(report.structural_residual);
                    self.solver.shear_residual_sum += f64::from(report.shear_residual);
                    self.solver.max_residual = self.solver.max_residual.max(report.residual);
                    if report.sweeps >= shell.iterations as u32 {
                        self.solver.at_cap += 1;
                    }
                }
                Projection::Projectile(section) => {
                    section.step(dt, support)?;
                }
            }
        }
        Ok(())
    }

    /// One report per projection. A simulated sample is `Inferred`; failed
    /// samples are counted, not relabelled `Observed`.
    pub fn reports(&self) -> Vec<ProjectionReport> {
        self.projections
            .iter()
            .map(|projection| match projection {
                Projection::Bulk { bodies, grid } => ProjectionReport {
                    kind: ProjectionKind::Bulk,
                    origin: Origin::Inferred,
                    samples: bodies.iter().map(|body| body.particles.len()).sum(),
                    active_cells: grid.active_cells(),
                    failed: bodies
                        .iter()
                        .flat_map(|body| body.particles.iter())
                        .filter(|particle| particle.failed)
                        .count(),
                },
                Projection::Shell(shell) => ProjectionReport {
                    kind: ProjectionKind::Shell,
                    origin: Origin::Inferred,
                    samples: shell.positions.len(),
                    active_cells: self.support.active_cells(),
                    failed: shell.failed_links(),
                },
                Projection::Projectile(section) => ProjectionReport {
                    kind: ProjectionKind::Projectile,
                    origin: Origin::Inferred,
                    samples: section.mode.field.len(),
                    active_cells: self.support.active_cells(),
                    failed: 0,
                },
            })
            .collect()
    }
}

/// One audit of the one field process: one support, one clock, one
/// provenance. It reads the projections' own state, not a second copy.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldAudit {
    pub support: [usize; 3],
    pub cell: f32,
    pub active_cells: usize,
    pub clock_step: u64,
    pub dt: f32,
    pub projections: Vec<ProjectionReport>,
    pub inferred: usize,
    pub failed: usize,
}

impl FieldProjections {
    /// Audit the process with no second support, clock, or provenance.
    ///
    /// A projection may be finer than the support quadrature, but it may not
    /// carry its own grid, its own step, or a simulated `Observed` label. Bulk
    /// grids are the support itself; a shell fits the support's extent; a
    /// coherent projectile's internal time is a declared resampling residue
    /// (accumulator below its own step), not a clock. Debris (failed links or
    /// particles) stays `Inferred`.
    pub fn audit(&self) -> Result<FieldAudit, Vec<String>> {
        let mut issues = Vec::new();
        let support = &self.support;
        let cells = support.dims[0] * support.dims[1] * support.dims[2];
        if support.dims.iter().any(|value| *value == 0) {
            issues.push("support has a zero dimension".into());
        }
        if support.cells.len() != cells {
            issues.push(format!(
                "support cells {} do not fill dims {:?}",
                support.cells.len(),
                support.dims
            ));
        }
        if !support.cell.is_finite() || support.cell <= 0.0 {
            issues.push("support cell is not positive".into());
        }
        if !self.clock.dt.is_finite() || self.clock.dt <= 0.0 {
            issues.push("clock dt is not positive".into());
        }
        let extent = [
            support.dims[0] as f32 * support.cell,
            support.dims[1] as f32 * support.cell,
            support.dims[2] as f32 * support.cell,
        ];
        for projection in &self.projections {
            match projection {
                Projection::Bulk { bodies, grid } => {
                    if grid.dims != support.dims
                        || (0..3)
                            .any(|axis| (grid.origin[axis] - support.origin[axis]).abs() > 1.0e-6)
                        || (grid.cell - support.cell).abs() > 1.0e-6
                    {
                        issues.push(format!(
                            "bulk grid {:?}/{} is not the one support {:?}/{}",
                            grid.dims, grid.cell, support.dims, support.cell
                        ));
                    }
                    for body in bodies {
                        for particle in &body.particles {
                            if !particle.position.iter().all(|value| value.is_finite()) {
                                issues.push("bulk particle is not finite".into());
                                break;
                            }
                        }
                    }
                }
                Projection::Shell(shell) => {
                    let mut min = [f32::INFINITY; 3];
                    let mut max = [f32::NEG_INFINITY; 3];
                    for position in &shell.positions {
                        if !position.iter().all(|value| value.is_finite()) {
                            issues.push("shell sample is not finite".into());
                            break;
                        }
                        for axis in 0..3 {
                            min[axis] = min[axis].min(position[axis]);
                            max[axis] = max[axis].max(position[axis]);
                        }
                    }
                    for axis in 0..3 {
                        if max[axis] - min[axis] > extent[axis] + 1.0e-4 {
                            issues.push(format!(
                                "shell span {:.4} on axis {axis} exceeds support {:.4}",
                                max[axis] - min[axis],
                                extent[axis]
                            ));
                        }
                    }
                }
                Projection::Projectile(section) => {
                    if !section.position.iter().all(|value| value.is_finite())
                        || !section.velocity.iter().all(|value| value.is_finite())
                    {
                        issues.push("projectile state is not finite".into());
                    }
                    if section.coherent_mass() <= 0.0 || !section.coherent_mass().is_finite() {
                        issues.push("projectile has no coherent mass".into());
                    }
                    if section.mode.config.dt <= 0.0 || !section.mode.config.dt.is_finite() {
                        issues.push("projectile mode has no local step".into());
                    }
                    if section.mode.accumulator >= section.mode.config.dt {
                        issues.push(format!(
                            "projectile carries a step backlog {:.5} >= {:.5}",
                            section.mode.accumulator, section.mode.config.dt
                        ));
                    }
                }
            }
        }
        let reports = self.reports();
        let mut inferred = 0;
        let mut failed = 0;
        for report in &reports {
            if report.origin != Origin::Inferred {
                issues.push(format!(
                    "projection {:?} claims {} provenance",
                    report.kind,
                    report.origin.label()
                ));
            } else {
                inferred += report.samples;
            }
            failed += report.failed;
        }
        if issues.is_empty() {
            Ok(FieldAudit {
                support: support.dims,
                cell: support.cell,
                active_cells: support.active_cells(),
                clock_step: self.clock.step,
                dt: self.clock.dt,
                projections: reports,
                inferred,
                failed,
            })
        } else {
            Err(issues)
        }
    }
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn mul(a: [f32; 3], s: f32) -> [f32; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn length_squared(a: [f32; 3]) -> f32 {
    dot(a, a)
}

/// Closest distance from a point to a triangle (Ericson, Real-Time
/// Collision Detection). Used by the section's support stamp, not per frame.
pub(crate) fn point_triangle_distance(p: [f32; 3], triangle: [[f32; 3]; 3]) -> f32 {
    let [a, b, c] = triangle;
    let ab = sub(b, a);
    let ac = sub(c, a);
    let ap = sub(p, a);
    let d1 = dot(ab, ap);
    let d2 = dot(ac, ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return length_squared(ap).sqrt();
    }
    let bp = sub(p, b);
    let d3 = dot(ab, bp);
    let d4 = dot(ac, bp);
    if d3 >= 0.0 && d4 <= d3 {
        return length_squared(bp).sqrt();
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return length_squared(sub(p, add(a, mul(ab, v)))).sqrt();
    }
    let cp = sub(p, c);
    let d5 = dot(ab, cp);
    let d6 = dot(ac, cp);
    if d6 >= 0.0 && d5 <= d6 {
        return length_squared(cp).sqrt();
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return length_squared(sub(p, add(a, mul(ac, w)))).sqrt();
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return length_squared(sub(p, add(b, mul(sub(c, b), w)))).sqrt();
    }
    let denom = 1.0 / (va + vb + vc);
    let v = vb * denom;
    let w = vc * denom;
    length_squared(sub(p, add(a, add(mul(ab, v), mul(ac, w))))).sqrt()
}

#[cfg(test)]
mod tests {

    /// F0: the support projection is a projection. At the same resolution it is
    /// the identity on occupancy class, and re-projecting its own result is a
    /// no-op.
    #[test]
    fn project_to_same_resolution_is_idempotent() {
        let dims = [4usize, 3, 2];
        let origin = [0.0f32, 0.0, 0.0];
        let cell = 0.5f32;
        let mut support = FieldSupport::new(dims, origin, cell).unwrap();
        support.set_blocked([1, 1, 0], true);
        support.set_blocked([3, 0, 1], true);
        support.set_aperture([2, 2, 0], true);

        let max = [
            origin[0] + dims[0] as f32 * cell,
            origin[1] + dims[1] as f32 * cell,
            origin[2] + dims[2] as f32 * cell,
        ];
        let (once, counts) = support.project_to(origin, max, dims);
        assert_eq!(once.len(), dims[0] * dims[1] * dims[2]);
        assert_eq!(
            counts[2], 2,
            "two blocked cells survive at the same resolution"
        );
        assert_eq!(counts[1], 1, "one aperture survives at the same resolution");

        // Re-build a support from the projection and project it again: the same
        // resolution must be unchanged.
        let mut rebuilt = FieldSupport::new(dims, origin, cell).unwrap();
        for z in 0..dims[2] {
            for y in 0..dims[1] {
                for x in 0..dims[0] {
                    let index = (z * dims[1] + y) * dims[0] + x;
                    match once[index] {
                        0 => rebuilt.set_blocked([x, y, z], true),
                        2 => rebuilt.set_aperture([x, y, z], true),
                        _ => {}
                    }
                }
            }
        }
        let (twice, _) = rebuilt.project_to(origin, max, dims);
        assert_eq!(
            once, twice,
            "project_to twice at the same resolution is unchanged"
        );
    }
    use super::*;
    use crate::material::{MaterialDamage, MaterialSection};

    fn material() -> MaterialSection {
        MaterialSection {
            stiffness: 1.0e6,
            density: 1000.0,
            damage: MaterialDamage {
                shear: 0.6e6,
                yield_strain: 2.0e-3,
                hardening: 0.0,
                fracture_energy: 50.0,
                ..Default::default()
            },
            ..MaterialSection::default()
        }
    }

    fn support() -> FieldSupport {
        FieldSupport::new([32, 32, 32], [0.0; 3], 0.02).unwrap()
    }

    #[test]
    fn fractional_aperture_is_one_transmission_record() {
        let mut support = support();
        support.set_aperture_fraction([4, 5, 6], 0.5);
        let index = (6 * 32 + 5) * 32 + 4;
        assert!(support.cells[index].is_aperture());
        assert!((support.cells[index].transmission() - 0.5).abs() < 1.0e-6);
    }

    #[test]
    fn a_projectile_reads_the_projection_sets_pilot_field() {
        use crate::pilot::{PilotField, TwoSlitPilot};
        let mut projections = all_three();
        let pilot = TwoSlitPilot::default();
        projections.set_pilot(Some(pilot));
        let before = match &projections.projections[2] {
            Projection::Projectile(section) => section.position,
            _ => panic!("third projection is not the projectile"),
        };
        projections.step().expect("pilot step");
        let after = match &projections.projections[2] {
            Projection::Projectile(section) => section.guidance,
            _ => panic!("third projection is not the projectile"),
        };
        assert_eq!(after, pilot.guidance(before));
    }

    #[test]
    fn pilot_advects_bulk_and_cloth_as_common_mode_guidance() {
        use crate::pilot::{PilotField, TwoSlitPilot};
        let pilot = TwoSlitPilot::default();
        let mut control = all_three();
        let mut guided = all_three();
        guided.set_pilot(Some(pilot));
        let dt = control.clock.dt;

        let bulk_center = match &control.projections[0] {
            Projection::Bulk { bodies, .. } => {
                let mut center = [0.0f32; 3];
                let count = bodies
                    .iter()
                    .map(|body| body.particles.len())
                    .sum::<usize>();
                for body in bodies {
                    for particle in &body.particles {
                        for axis in 0..3 {
                            center[axis] += particle.position[axis];
                        }
                    }
                }
                for axis in 0..3 {
                    center[axis] /= count.max(1) as f32;
                }
                center
            }
            _ => panic!("first projection is not bulk"),
        };
        let (shell_center, free) = match &control.projections[1] {
            Projection::Shell(shell) => {
                let free: Vec<usize> = (0..shell.positions.len())
                    .filter(|index| !shell.clamped[*index])
                    .collect();
                let mut center = [0.0f32; 3];
                for &index in &free {
                    for axis in 0..3 {
                        center[axis] += shell.positions[index][axis];
                    }
                }
                for axis in 0..3 {
                    center[axis] /= free.len().max(1) as f32;
                }
                (center, free)
            }
            _ => panic!("second projection is not a shell"),
        };
        let bulk_guidance = pilot.guidance(bulk_center);
        let shell_guidance = pilot.guidance(shell_center);

        control.step().expect("control step");
        guided.step().expect("guided step");

        match (&control.projections[0], &guided.projections[0]) {
            (Projection::Bulk { bodies: c, .. }, Projection::Bulk { bodies: g, .. }) => {
                for (control_body, guided_body) in c.iter().zip(g) {
                    for (control, guided) in
                        control_body.particles.iter().zip(&guided_body.particles)
                    {
                        for axis in 0..3 {
                            assert!(
                                (guided.position[axis]
                                    - control.position[axis]
                                    - bulk_guidance[axis] * dt)
                                    .abs()
                                    < 1.0e-4,
                                "bulk axis {axis} did not follow the common-mode guidance"
                            );
                            assert!(
                                (guided.velocity[axis] - control.velocity[axis]).abs() < 1.0e-4,
                                "bulk axis {axis} internal velocity changed"
                            );
                        }
                    }
                }
            }
            _ => panic!("bulk projections changed shape"),
        }

        match (&control.projections[1], &guided.projections[1]) {
            (Projection::Shell(c), Projection::Shell(g)) => {
                for &index in &free {
                    for axis in 0..3 {
                        assert!(
                            (g.positions[index][axis]
                                - c.positions[index][axis]
                                - shell_guidance[axis] * dt)
                                .abs()
                                < 1.0e-3,
                            "cloth axis {axis} did not follow the common-mode guidance"
                        );
                        assert!(
                            ((g.positions[index][axis] - g.previous[index][axis])
                                - (c.positions[index][axis] - c.previous[index][axis]))
                                .abs()
                                < 1.0e-3,
                            "cloth axis {axis} internal velocity changed"
                        );
                    }
                }
            }
            _ => panic!("shell projections changed shape"),
        }
    }

    fn projectile() -> crate::projectile::ProjectileSection {
        use crate::projectile::{CoherentMode, ContactTarget, ProjectileSection};
        let mode = CoherentMode::relaxed(
            [16, 16, 1],
            [0.1, 0.1, 0.1],
            1.0e-3,
            1.0,
            1.0,
            [0.8, 0.8, 0.0],
            0.2,
            0.5,
            0.2,
            200,
        )
        .unwrap();
        ProjectileSection::new(
            material(),
            mode,
            [0.2, 0.2, 0.2],
            1.0,
            0.01,
            ContactTarget {
                mass: 1.0,
                position: [1.0e6, 0.0, 0.0],
                velocity: [0.0; 3],
                material: MaterialSection::default(),
            },
        )
    }

    fn all_three() -> FieldProjections {
        let frame = FieldFrame::identity(3).unwrap();
        let clock = SimClock::new(frame, 2.0e-5).unwrap();
        let mut projections = FieldProjections::new(support(), clock, [0.0, 0.0, -9.81]);
        let mut body = BulkBody::new(material());
        body.add_block([0.2, 0.2, 0.2], [0.38, 0.38, 0.38], 0.02, [0.0; 3]);
        projections
            .add_bulk(vec![body])
            .add_shell(Shell::hanging(material(), 8, 0.2))
            .add_projectile(projectile());
        for _ in 0..4 {
            projections.step().unwrap();
        }
        projections
    }

    #[test]
    fn audit_passes_with_bulk_shell_and_projectile() {
        let projections = all_three();
        let audit = projections.audit().expect("one process");
        assert_eq!(audit.projections.len(), 3);
        assert_eq!(audit.clock_step, 4);
        assert!(audit.inferred > 0);
        assert!(
            audit
                .projections
                .iter()
                .all(|report| report.origin == Origin::Inferred)
        );
        assert_eq!(audit.support, [32, 32, 32]);
    }

    #[test]
    fn audit_rejects_a_private_support() {
        let mut projections = all_three();
        if let Projection::Bulk { grid, .. } = &mut projections.projections[0] {
            grid.cell *= 2.0;
        }
        let issues = projections.audit().expect_err("a private grid");
        assert!(
            issues.iter().any(|issue| issue.contains("one support")),
            "{issues:?}"
        );
    }

    #[test]
    fn audit_rejects_a_second_step() {
        let mut projections = all_three();
        if let Projection::Projectile(section) = &mut projections.projections[2] {
            section.mode.accumulator = section.mode.config.dt;
        }
        let issues = projections.audit().expect_err("a step backlog");
        assert!(
            issues.iter().any(|issue| issue.contains("backlog")),
            "{issues:?}"
        );
    }

    #[test]
    fn one_clock_steps_every_projection() {
        let frame = FieldFrame::identity(3).unwrap();
        let clock = SimClock::new(frame, 2.0e-5).unwrap();
        let mut projections = FieldProjections::new(support(), clock, [0.0; 3]);
        let mut body = BulkBody::new(material());
        body.add_block([0.2, 0.2, 0.2], [0.4, 0.4, 0.4], 0.02, [0.0; 3]);
        let shell = Shell::hanging(material(), 8, 0.2);
        projections.add_bulk(vec![body]).add_shell(shell);
        for _ in 0..4 {
            projections.step().unwrap();
        }
        assert_eq!(projections.clock.step, 4);
        let reports = projections.reports();
        assert_eq!(reports.len(), 2);
        assert!(
            reports
                .iter()
                .all(|report| report.origin == Origin::Inferred)
        );
        assert!(reports.iter().all(|report| report.samples > 0));
    }

    #[test]
    fn the_one_field_carries_the_shells_of_a_projection_set() {
        let frame = FieldFrame::identity(3).unwrap();
        let mut sets: Vec<FieldProjections> = (0..2)
            .map(|_| {
                let clock = SimClock::new(frame, 1.0 / 120.0).unwrap();
                let mut set = FieldProjections::new(support(), clock, [0.0; 3]);
                set.add_shell(Shell::slab(material(), [6, 6], [0.5, 0.5], 0.05));
                set
            })
            .collect();
        sets[1].set_flow(crate::flow::VelocityField {
            charts: vec![crate::flow::FlowChart {
                min: [-100.0; 3],
                max: [100.0; 3],
                velocity: [2.0, 0.0, 0.0],
                drag: 1.0,
                priority: 1.0,
                ..crate::flow::FlowChart::default()
            }],
        });
        for _ in 0..120 {
            for set in &mut sets {
                set.step().unwrap();
            }
        }
        let mean_x = |set: &FieldProjections| match &set.projections[0] {
            Projection::Shell(shell) => {
                shell.positions.iter().map(|point| point[0]).sum::<f32>()
                    / shell.positions.len() as f32
            }
            _ => unreachable!("the set holds one shell"),
        };
        let drift = mean_x(&sets[1]) - mean_x(&sets[0]);
        assert!(
            drift > 0.2,
            "the projection clock did not carry the one flow: drift {drift}"
        );
        sets[1].clear_flow();
        assert!(sets[1].flow.is_empty(), "clear_flow left charts behind");
    }
    #[test]
    fn a_fine_support_projects_to_one_gi_support() {
        let mut support = FieldSupport::new([4, 1, 4], [0.0; 3], 1.0).expect("support");
        support.set_blocked([1, 0, 1], true);
        support.set_aperture([2, 0, 2], true);
        let (bytes, counts) = support.project_to([0.0; 3], [4.0, 1.0, 4.0], [2, 1, 2]);
        assert_eq!(bytes[0], 0, "a blocked fine cell blocks its coarse cell");
        assert_eq!(
            bytes[3], 2,
            "an aperture fine cell marks the coarse aperture"
        );
        assert_eq!(counts, [2, 1, 1]);
    }

    #[test]
    fn a_section_stamps_its_own_support() {
        let shell = Shell::slab(
            crate::material::MaterialSection::default(),
            [4, 4],
            [4.0, 4.0],
            0.2,
        );
        let mut support = FieldSupport::new([8, 8, 8], [0.0; 3], 1.0).expect("support");
        support.stamp_shell(&shell);
        assert!(support.blocked([2, 2, 0]), "the shell plane is support");
        assert!(!support.blocked([2, 2, 4]), "free air stays free");
    }

    #[test]
    fn a_released_component_frees_its_support_cells() {
        let mut support = FieldSupport::new([8, 8, 8], [0.0; 3], 0.5).expect("support");
        support.set_blocked([4, 4, 4], true);
        let mut shell = Shell::slab(
            crate::material::MaterialSection::default(),
            [2, 2],
            [0.5, 0.5],
            0.1,
        );
        shell.positions[0] = [2.25, 2.25, 2.25];
        support.clear_shell_component(&shell, &[0]);
        assert!(
            !support.blocked([4, 4, 4]),
            "the released component still occupied its cells"
        );
    }

    #[test]
    fn an_aperture_is_free_counted_and_not_downgraded() {
        let mut support = FieldSupport::new([4, 4, 4], [0.0; 3], 1.0).expect("support");
        support.set_blocked([1, 1, 1], true);
        assert!(support.blocked([1, 1, 1]));
        support.set_aperture([1, 1, 1], true);
        assert!(!support.blocked([1, 1, 1]));
        assert!(support.is_aperture([1, 1, 1]));
        assert_eq!(support.apertures(), 1);
        support.set_blocked([1, 1, 1], false);
        assert!(
            support.is_aperture([1, 1, 1]),
            "a free write downgraded the aperture"
        );
        support.set_aperture([1, 1, 1], false);
        assert!(!support.is_aperture([1, 1, 1]));
        assert_eq!(support.apertures(), 0);
    }
}
