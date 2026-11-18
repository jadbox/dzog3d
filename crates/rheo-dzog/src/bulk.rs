//! MLS-MPM bulk projection: one material record, particles as quadrature.
//!
//! This is the CPU reference for the bulk solid (brick, wood). Particles are
//! quadrature samples of the material, not atoms. The grid is a sampling of
//! the one support passed by the caller; it is not a private world. The same
//! step runs for every bulk material; brick and wood differ only by their
//! `MaterialSection` values.
//!
//! Scope: small-strain isotropic elasticity with a J2 return map and damage.
//! The deformation gradient is used for strain only; the plastic part is
//! carried as scalar equivalent plastic strain. The GPU active-set path is
//! P5/U13; this reference certifies the law and the fixture.

use crate::material::MaterialSection;

/// A support sampling: `0` is blocked (wall), non-zero is free.
#[derive(Clone, Debug, PartialEq)]
pub struct BulkSupport {
    pub dims: [usize; 3],
    pub origin: [f32; 3],
    pub cell: f32,
    pub cells: Vec<u8>,
}

impl BulkSupport {
    pub fn blocked(&self, cell: [i32; 3]) -> bool {
        if cell.iter().any(|value| *value < 0) {
            return true;
        }
        let index = self.index(cell);
        match index {
            Some(index) => self.cells.get(index).is_none_or(|value| *value == 0),
            None => true,
        }
    }

    fn index(&self, cell: [i32; 3]) -> Option<usize> {
        if cell[0] as usize >= self.dims[0]
            || cell[1] as usize >= self.dims[1]
            || cell[2] as usize >= self.dims[2]
        {
            return None;
        }
        Some(
            (cell[2] as usize * self.dims[1] + cell[1] as usize) * self.dims[0] + cell[0] as usize,
        )
    }
}

/// One quadrature sample of a bulk body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BulkParticle {
    pub position: [f32; 3],
    pub velocity: [f32; 3],
    /// Affine velocity matrix (APIC).
    pub affine: [[f32; 3]; 3],
    /// Deformation gradient.
    pub deformation: [[f32; 3]; 3],
    pub volume: f32,
    pub mass: f32,
    pub plastic_strain: f32,
    pub damage: f32,
    pub failed: bool,
}

impl BulkParticle {
    pub fn new(position: [f32; 3], volume: f32, density: f32) -> Self {
        Self {
            position,
            velocity: [0.0; 3],
            affine: [[0.0; 3]; 3],
            deformation: identity(),
            volume,
            mass: volume * density,
            plastic_strain: 0.0,
            damage: 0.0,
            failed: false,
        }
    }
}

fn identity() -> [[f32; 3]; 3] {
    let mut value = [[0.0; 3]; 3];
    for (axis, row) in value.iter_mut().enumerate() {
        row[axis] = 1.0;
    }
    value
}

/// One bulk body with one material record.
#[derive(Clone, Debug, PartialEq)]
pub struct BulkBody {
    pub material: MaterialSection,
    pub particles: Vec<BulkParticle>,
}

impl BulkBody {
    pub fn new(material: MaterialSection) -> Self {
        Self {
            material,
            particles: Vec::new(),
        }
    }

    /// Fill an axis-aligned box with particles at `spacing`.
    pub fn add_block(
        &mut self,
        min: [f32; 3],
        max: [f32; 3],
        spacing: f32,
        velocity: [f32; 3],
    ) {
        let counts = [
            (((max[0] - min[0]) / spacing).round() as usize).max(1),
            (((max[1] - min[1]) / spacing).round() as usize).max(1),
            (((max[2] - min[2]) / spacing).round() as usize).max(1),
        ];
        let volume = (max[0] - min[0]) * (max[1] - min[1]) * (max[2] - min[2])
            / (counts[0] * counts[1] * counts[2]) as f32;
        for z in 0..counts[2] {
            for y in 0..counts[1] {
                for x in 0..counts[0] {
                    let position = [
                        min[0] + (x as f32 + 0.5) / counts[0] as f32 * (max[0] - min[0]),
                        min[1] + (y as f32 + 0.5) / counts[1] as f32 * (max[1] - min[1]),
                        min[2] + (z as f32 + 0.5) / counts[2] as f32 * (max[2] - min[2]),
                    ];
                    let mut particle = BulkParticle::new(position, volume, self.material.density);
                    particle.velocity = velocity;
                    self.particles.push(particle);
                }
            }
        }
    }

    /// Fill a sphere with particles at `spacing`.
    pub fn add_sphere(&mut self, center: [f32; 3], radius: f32, spacing: f32, velocity: [f32; 3]) {
        let steps = (2.0 * radius / spacing).ceil() as i32;
        let volume = (4.0 / 3.0) * std::f32::consts::PI * radius.powi(3)
            / (1.5 * steps as f32).powi(3).max(1.0);
        let mut count = 0usize;
        for z in -steps..=steps {
            for y in -steps..=steps {
                for x in -steps..=steps {
                    let offset = [
                        x as f32 * spacing * 0.75,
                        y as f32 * spacing * 0.75,
                        z as f32 * spacing * 0.75,
                    ];
                    if (offset[0] * offset[0] + offset[1] * offset[1] + offset[2] * offset[2])
                        .sqrt()
                        > radius
                    {
                        continue;
                    }
                    let mut particle = BulkParticle::new(
                        [
                            center[0] + offset[0],
                            center[1] + offset[1],
                            center[2] + offset[2],
                        ],
                        volume,
                        self.material.density,
                    );
                    particle.velocity = velocity;
                    self.particles.push(particle);
                    count += 1;
                }
            }
        }
        // Normalize the sampled volume to the sphere's volume.
        if count > 0 {
            let target = (4.0 / 3.0) * std::f32::consts::PI * radius.powi(3);
            let per = target / count as f32;
            let start = self.particles.len() - count;
            for particle in &mut self.particles[start..] {
                particle.volume = per;
                particle.mass = per * self.material.density;
            }
        }
    }

    pub fn failed_mass(&self) -> f32 {
        self.particles
            .iter()
            .filter(|particle| particle.failed)
            .map(|particle| particle.mass)
            .sum()
    }

    pub fn plastic_mass(&self) -> f32 {
        self.particles
            .iter()
            .filter(|particle| particle.plastic_strain > 0.0)
            .map(|particle| particle.mass)
            .sum()
    }

    pub fn kinetic_energy(&self) -> f32 {
        self.particles
            .iter()
            .map(|particle| {
                0.5 * particle.mass
                    * (particle.velocity[0] * particle.velocity[0]
                        + particle.velocity[1] * particle.velocity[1]
                        + particle.velocity[2] * particle.velocity[2])
            })
            .sum()
    }
}

/// The shared grid: mass, momentum, velocity. One grid per field frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BulkGrid {
    pub dims: [usize; 3],
    pub origin: [f32; 3],
    pub cell: f32,
    mass: Vec<f32>,
    momentum: Vec<[f32; 3]>,
    velocity: Vec<[f32; 3]>,
}

impl BulkGrid {
    pub fn new(origin: [f32; 3], cell: f32, dims: [usize; 3]) -> Self {
        let cells = dims[0] * dims[1] * dims[2];
        Self {
            dims,
            origin,
            cell,
            mass: vec![0.0; cells],
            momentum: vec![[0.0; 3]; cells],
            velocity: vec![[0.0; 3]; cells],
        }
    }

    fn index(&self, cell: [isize; 3]) -> Option<usize> {
        if cell.iter().any(|value| *value < 0)
            || cell[0] as usize >= self.dims[0]
            || cell[1] as usize >= self.dims[1]
            || cell[2] as usize >= self.dims[2]
        {
            return None;
        }
        Some(
            (cell[2] as usize * self.dims[1] + cell[1] as usize) * self.dims[0]
                + cell[0] as usize,
        )
    }
}

/// Advance one MLS-MPM step over every body on the one grid.
pub fn step(
    grid: &mut BulkGrid,
    bodies: &mut [BulkBody],
    support: &BulkSupport,
    gravity: [f32; 3],
    dt: f32,
) {
    if dt <= 0.0 {
        return;
    }
    for value in &mut grid.mass {
        *value = 0.0;
    }
    for value in &mut grid.momentum {
        *value = [0.0; 3];
    }
    for value in &mut grid.velocity {
        *value = [0.0; 3];
    }
    // Particle-to-grid: mass, momentum, and the APIC affine term.
    for body in bodies.iter() {
        for particle in &body.particles {
            if particle.failed {
                continue;
            }
            let base = [
                particle.position[0] / grid.cell,
                particle.position[1] / grid.cell,
                particle.position[2] / grid.cell,
            ];
            let (weights, gradients, start) = spline(base);
            let stress = stress(&body.material, particle, grid.cell);
            for z in 0..3 {
                for y in 0..3 {
                    for x in 0..3 {
                        let cell = [start[0] + x as isize, start[1] + y as isize, start[2] + z as isize];
                        let Some(index) = grid.index(cell) else { continue };
                        let weight = weights[0][x] * weights[1][y] * weights[2][z];
                        if weight <= 0.0 {
                            continue;
                        }
                        let delta = [
                            cell[0] as f32 * grid.cell - particle.position[0],
                            cell[1] as f32 * grid.cell - particle.position[1],
                            cell[2] as f32 * grid.cell - particle.position[2],
                        ];
                        let affine = mat_vec(particle.affine, delta);
                        let contribution = weight * particle.mass;
                        grid.mass[index] += contribution;
                        for axis in 0..3 {
                            grid.momentum[index][axis] +=
                                contribution * (particle.velocity[axis] + affine[axis]);
                        }
                        // Internal force: -V sigma grad(w).
                        let inverse = 1.0 / grid.cell;
                        let gradient = [
                            gradients[0][x] * weights[1][y] * weights[2][z] * inverse,
                            weights[0][x] * gradients[1][y] * weights[2][z] * inverse,
                            weights[0][x] * weights[1][y] * gradients[2][z] * inverse,
                        ];
                        let force = mat_vec(stress, gradient);
                        for axis in 0..3 {
                            grid.momentum[index][axis] -= dt * particle.volume * force[axis];
                        }
                    }
                }
            }
        }
    }
    // Grid update: velocity, gravity, and support boundaries.
    for z in 0..grid.dims[2] {
        for y in 0..grid.dims[1] {
            for x in 0..grid.dims[0] {
                let index = (z * grid.dims[1] + y) * grid.dims[0] + x;
                let mass = grid.mass[index];
                if mass <= 0.0 {
                    continue;
                }
                let mut velocity = [
                    grid.momentum[index][0] / mass,
                    grid.momentum[index][1] / mass,
                    grid.momentum[index][2] / mass,
                ];
                for axis in 0..3 {
                    velocity[axis] += gravity[axis] * dt;
                }
                if support.blocked([x as i32, y as i32, z as i32]) {
                    velocity = [0.0; 3];
                }
                grid.velocity[index] = velocity;
            }
        }
    }
    // Grid-to-particle: velocity, APIC affine, deformation, plasticity.
    for body in bodies.iter_mut() {
        let material = body.material;
        for particle in &mut body.particles {
            if particle.failed {
                // Debris keeps its velocity; it is no longer support.
                particle.velocity[1] += gravity[1] * dt;
                for axis in 0..3 {
                    particle.position[axis] += particle.velocity[axis] * dt;
                }
                continue;
            }
            let base = [
                particle.position[0] / grid.cell,
                particle.position[1] / grid.cell,
                particle.position[2] / grid.cell,
            ];
            let (weights, _gradients, start) = spline(base);
            let mut velocity = [0.0; 3];
            let mut affine = [[0.0; 3]; 3];
            let mut weight_sum = 0.0f32;
            for z in 0..3 {
                for y in 0..3 {
                    for x in 0..3 {
                        let cell = [start[0] + x as isize, start[1] + y as isize, start[2] + z as isize];
                        let Some(index) = grid.index(cell) else { continue };
                        let weight = weights[0][x] * weights[1][y] * weights[2][z];
                        if weight <= 0.0 {
                            continue;
                        }
                        let grid_velocity = grid.velocity[index];
                        weight_sum += weight;
                        for axis in 0..3 {
                            velocity[axis] += weight * grid_velocity[axis];
                        }
                        for row in 0..3 {
                            for column in 0..3 {
                                affine[row][column] += weight
                                    * grid_velocity[row]
                                    * (cell[column] as f32 * grid.cell
                                        - particle.position[column]);
                            }
                        }
                    }
                }
            }
            let scale = 4.0 / (grid.cell * grid.cell);
            for row in affine.iter_mut() {
                for value in row.iter_mut() {
                    *value *= scale;
                }
            }
            particle.velocity = velocity;
            particle.affine = affine;
            // F <- (I + dt C) F
            let mut update = identity();
            for row in 0..3 {
                for column in 0..3 {
                    update[row][column] += dt * affine[row][column];
                }
            }
            particle.deformation = mat_mul(update, particle.deformation);
            particle.position[0] += velocity[0] * dt;
            particle.position[1] += velocity[1] * dt;
            particle.position[2] += velocity[2] * dt;
            // Plastic return and damage from the trial stress.
            let trial = stress(&material, particle, grid.cell);
            let (corrected, increment) = return_map(&material, particle, trial);
            if increment > 0.0 {
                particle.plastic_strain += increment;
                let work = material.yield_stress().max(0.0) * increment;
                if material.damage.fracture_energy > 0.0 {
                    particle.damage =
                        (particle.damage + work / material.damage.fracture_energy).clamp(0.0, 1.0);
                }
                if particle.damage >= 1.0 {
                    particle.failed = true;
                }
                // Keep the elastic part of the deformation consistent with
                // the returned stress; the plastic part is the scalar state.
                particle.deformation = elastic_deformation(&material, corrected);
            }
            let _ = weight_sum;
        }
    }
}

/// Quadratic B-spline weights, their gradients, and the first cell index.
/// Node `i-1` has weight `0.5(1-f)^2`, node `i` `0.75-(f-0.5)^2`, node `i+1`
/// `0.5 f^2`, with `f` the fractional particle position in the base cell.
fn spline(position: [f32; 3]) -> ([[f32; 3]; 3], [[f32; 3]; 3], [isize; 3]) {
    let mut weights = [[0.0f32; 3]; 3];
    let mut gradients = [[0.0f32; 3]; 3];
    let mut start = [0isize; 3];
    for axis in 0..3 {
        // Nodes are cell corners. The support of a quadratic B-spline around
        // a particle at u is [base, base+2] with base = floor(u - 0.5).
        let base = (position[axis] - 0.5).floor();
        let d = position[axis] - base;
        start[axis] = base as isize;
        weights[axis] = [
            0.5 * (1.5 - d) * (1.5 - d),
            0.75 - (1.0 - d) * (1.0 - d),
            0.5 * (d - 0.5) * (d - 0.5),
        ];
        // d/df of each node weight; the world gradient divides by the cell.
        gradients[axis] = [-(1.5 - d), 2.0 * (1.0 - d), d - 0.5];
    }
    (weights, gradients, start)
}

fn mat_vec(matrix: [[f32; 3]; 3], vector: [f32; 3]) -> [f32; 3] {
    [
        matrix[0][0] * vector[0] + matrix[0][1] * vector[1] + matrix[0][2] * vector[2],
        matrix[1][0] * vector[0] + matrix[1][1] * vector[1] + matrix[1][2] * vector[2],
        matrix[2][0] * vector[0] + matrix[2][1] * vector[1] + matrix[2][2] * vector[2],
    ]
}

fn mat_mul(left: [[f32; 3]; 3], right: [[f32; 3]; 3]) -> [[f32; 3]; 3] {
    let mut out = [[0.0f32; 3]; 3];
    for row in 0..3 {
        for column in 0..3 {
            out[row][column] = (0..3)
                .map(|k| left[row][k] * right[k][column])
                .sum::<f32>();
        }
    }
    out
}

/// Small-strain stress from the deformation gradient.
fn stress(material: &MaterialSection, particle: &BulkParticle, _cell: f32) -> [[f32; 3]; 3] {
    if particle.failed {
        return [[0.0; 3]; 3];
    }
    let (bulk, shear) = material.elastic_moduli();
    let lambda = bulk - 2.0 * shear / 3.0;
    let mut strain = [[0.0f32; 3]; 3];
    for row in 0..3 {
        for column in 0..3 {
            strain[row][column] =
                0.5 * (particle.deformation[row][column] + particle.deformation[column][row]);
        }
        strain[row][row] -= 1.0;
    }
    let trace = strain[0][0] + strain[1][1] + strain[2][2];
    let mut out = [[0.0f32; 3]; 3];
    for row in 0..3 {
        for column in 0..3 {
            out[row][column] = 2.0 * shear * strain[row][column];
        }
        out[row][row] += lambda * trace;
    }
    out
}

/// The elastic deformation gradient matching a stress.
fn elastic_deformation(material: &MaterialSection, stress: [[f32; 3]; 3]) -> [[f32; 3]; 3] {
    let (bulk, shear) = material.elastic_moduli();
    let lambda = bulk - 2.0 * shear / 3.0;
    let shear = shear.max(1.0e-9);
    let trace = stress[0][0] + stress[1][1] + stress[2][2];
    let mut out = identity();
    for row in 0..3 {
        for column in 0..3 {
            out[row][column] += stress[row][column] / (2.0 * shear);
        }
        out[row][row] -= lambda * trace / (2.0 * shear * (3.0 * lambda + 2.0 * shear));
    }
    out
}

/// J2 return map. Returns the corrected stress and the equivalent plastic
/// strain increment.
fn return_map(
    material: &MaterialSection,
    particle: &BulkParticle,
    stress: [[f32; 3]; 3],
) -> ([[f32; 3]; 3], f32) {
    let trace = stress[0][0] + stress[1][1] + stress[2][2];
    let mut deviator = stress;
    for row in 0..3 {
        deviator[row][row] -= trace / 3.0;
    }
    let magnitude = (deviator
        .iter()
        .enumerate()
        .map(|(row, value)| {
            (0..3)
                .map(|column| value[column] * deviator[column][row] * if row == column { 1.0 } else { 1.0 })
                .sum::<f32>()
        })
        .sum::<f32>())
    .max(0.0)
    .sqrt();
    let von_mises = (1.5f32).sqrt() * magnitude;
    let yield_stress = material.yield_stress() + material.damage.hardening * particle.plastic_strain;
    if von_mises <= yield_stress || von_mises <= 1.0e-9 {
        return (stress, 0.0);
    }
    let scale = yield_stress / von_mises;
    let shear = material.elastic_moduli().1.max(1.0e-6);
    let increment = (von_mises - yield_stress) / (3.0 * shear);
    let mut corrected = [[0.0f32; 3]; 3];
    for row in 0..3 {
        for column in 0..3 {
            corrected[row][column] = deviator[row][column] * scale;
        }
        corrected[row][row] += trace / 3.0;
    }
    (corrected, increment)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn soil() -> MaterialSection {
        MaterialSection {
            density: 1000.0,
            stiffness: 1.0e6,
            damage: crate::material::MaterialDamage {
                shear: 0.6e6,
                yield_strain: 2.0e-3,
                hardening: 0.0,
                fracture_energy: 1.0e6,
                ..Default::default()
            },
            ..MaterialSection::default()
        }
    }

    fn support(dims: [usize; 3]) -> BulkSupport {
        BulkSupport {
            dims,
            origin: [0.0; 3],
            cell: 0.02,
            cells: vec![1u8; dims[0] * dims[1] * dims[2]],
        }
    }

    #[test]
    fn a_resting_block_does_not_launch() {
        let mut grid = BulkGrid::new([0.0; 3], 0.02, [32, 32, 32]);
        let mut body = BulkBody::new(soil());
        body.add_block([0.2, 0.2, 0.2], [0.4, 0.4, 0.4], 0.02, [0.0; 3]);
        let support = support([32, 32, 32]);
        let mass = body.particles.iter().map(|p| p.mass).sum::<f32>();
        let center = body
            .particles
            .iter()
            .map(|p| p.position[1] * p.mass)
            .sum::<f32>()
            / mass;
        for _ in 0..40 {
            step(&mut grid, std::slice::from_mut(&mut body), &support, [0.0; 3], 5.0e-5);
        }
        let moved = body
            .particles
            .iter()
            .map(|p| p.position[1] * p.mass)
            .sum::<f32>()
            / mass;
        assert!((moved - center).abs() < 1.0e-4, "block moved {moved} from {center}");
        assert!(body.particles.iter().all(|p| p.position.iter().all(|v| v.is_finite())));
    }

    #[test]
    fn uniform_translation_has_no_affine_and_no_strain() {
        // The B-spline reproduction property: a rigidly translating body has
        // C = 0 and F = I. Sampling nodes at cell centres instead of corners
        // broke this and made a free-flying ball gain 2000 s^-1 of affine.
        let mut grid = BulkGrid::new([0.0; 3], 0.02, [32, 32, 32]);
        let mut body = BulkBody::new(soil());
        body.add_sphere([0.3, 0.3, 0.3], 0.06, 0.02, [5.0, 0.0, 0.0]);
        let support = support([32, 32, 32]);
        let mut bodies = [body];
        for _ in 0..8 {
            step(&mut grid, &mut bodies, &support, [0.0; 3], 2.0e-5);
        }
        for particle in &bodies[0].particles {
            let affine = particle
                .affine
                .iter()
                .map(|row| row.iter().map(|value| value.abs()).fold(0.0f32, f32::max))
                .fold(0.0f32, f32::max);
            assert!(affine < 1.0e-2, "affine {affine} at {:?}", particle.position);
            for (row, values) in particle.deformation.iter().enumerate() {
                for (column, value) in values.iter().enumerate() {
                    let expected = if row == column { 1.0 } else { 0.0 };
                    assert!((value - expected).abs() < 1.0e-3, "F {row},{column} = {value}");
                }
            }
            assert!(particle.velocity[0] > 4.9);
        }
    }

    #[test]
    fn a_fast_ball_penetrates_and_leaves_plastic_strain() {
        let mut grid = BulkGrid::new([0.0; 3], 0.02, [48, 32, 32]);
        let mut wall = BulkBody::new(soil());
        wall.add_block([0.4, 0.1, 0.2], [0.8, 0.5, 0.4], 0.02, [0.0; 3]);
        let mut ball = BulkBody::new(MaterialSection {
            density: 4000.0,
            stiffness: 6.0e6,
            damage: crate::material::MaterialDamage {
                shear: 3.0e6,
                yield_strain: 0.02,
                hardening: 0.0,
                fracture_energy: 1.0e9,
                ..Default::default()
            },
            ..MaterialSection::default()
        });
        ball.add_sphere([0.2, 0.3, 0.3], 0.06, 0.02, [30.0, 0.0, 0.0]);
        let support = support([48, 32, 32]);
        let start = ball.particles.iter().map(|p| p.position[0]).sum::<f32>()
            / ball.particles.len() as f32;
        let mut bodies = [wall, ball];
        for _ in 0..200 {
            step(&mut grid, &mut bodies, &support, [0.0; 3], 5.0e-5);
        }
        let end = bodies[1].particles.iter().map(|p| p.position[0]).sum::<f32>()
            / bodies[1].particles.len() as f32;
        assert!(end.is_finite());
        assert!(end > start, "ball did not advance: {start} -> {end}");
        assert!(bodies[0].plastic_mass() > 0.0, "wall has no plastic strain");
    }
}

/// Connected failed clusters, by particle spacing. A fragment is a failed
/// component with at least eight quadrature samples; single failed samples are
/// spall, not a fragment.
pub fn failed_clusters(body: &BulkBody, spacing: f32) -> Vec<usize> {
    let failed: Vec<usize> = body
        .particles
        .iter()
        .enumerate()
        .filter_map(|(index, particle)| particle.failed.then_some(index))
        .collect();
    let mut parent: Vec<usize> = (0..failed.len()).collect();
    fn find(parent: &mut [usize], index: usize) -> usize {
        let mut root = index;
        while parent[root] != root {
            root = parent[root];
        }
        let mut cursor = index;
        while parent[cursor] != root {
            let next = parent[cursor];
            parent[cursor] = root;
            cursor = next;
        }
        root
    }
    let cell = spacing * 1.5;
    let key = |position: [f32; 3]| {
        [
            (position[0] / cell).floor() as i32,
            (position[1] / cell).floor() as i32,
            (position[2] / cell).floor() as i32,
        ]
    };
    let mut buckets: std::collections::HashMap<[i32; 3], Vec<usize>> =
        std::collections::HashMap::new();
    for (slot, index) in failed.iter().enumerate() {
        buckets.entry(key(body.particles[*index].position)).or_default().push(slot);
    }
    for (slot, index) in failed.iter().enumerate() {
        let cell = key(body.particles[*index].position);
        for dz in -1..=1 {
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let neighbor = [cell[0] + dx, cell[1] + dy, cell[2] + dz];
                    let Some(entries) = buckets.get(&neighbor) else {
                        continue;
                    };
                    for other in entries {
                        if *other <= slot {
                            continue;
                        }
                        let a = find(&mut parent, slot);
                        let b = find(&mut parent, *other);
                        if a != b {
                            parent[a] = b;
                        }
                    }
                }
            }
        }
    }
    let mut sizes: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
    for slot in 0..failed.len() {
        let root = find(&mut parent, slot);
        *sizes.entry(root).or_default() += 1;
    }
    let mut clusters: Vec<usize> = sizes.into_values().filter(|size| *size >= 8).collect();
    clusters.sort_unstable();
    clusters.reverse();
    clusters
}

impl BulkGrid {
    /// Grid cells that carried mass in the last step: the active set of the
    /// reference grid, not a second residency manager.
    pub fn active_cells(&self) -> usize {
        self.mass.iter().filter(|mass| **mass > 0.0).count()
    }

    /// Bytes held by the grid arrays.
    pub fn memory_bytes(&self) -> usize {
        (self.mass.len() * std::mem::size_of::<f32>())
            + (self.momentum.len() + self.velocity.len())
                * std::mem::size_of::<[f32; 3]>()
    }
}

impl BulkBody {
    pub fn memory_bytes(&self) -> usize {
        self.particles.len() * std::mem::size_of::<BulkParticle>()
    }
}
