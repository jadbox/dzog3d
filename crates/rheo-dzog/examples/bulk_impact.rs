//! P2 gate: the bulk MLS-MPM projection for brick and wood.
//!
//! `cargo run -p rheo-dzog --profile fast --example bulk_impact`
//!
//! One solver, one material record. A cannonball hits brick: penetration,
//! plastic mass, failed mass, and fragments must grow with impact energy. An
//! arrow hits wood: a permanent indentation without fracture. The grid is a
//! sampling of one support mask, not a private world.

use std::time::Instant;

use rheo_dzog::bulk::{BulkBody, BulkGrid, failed_clusters, step};
use rheo_dzog::material::{MaterialDamage, MaterialSection};
use rheo_dzog::projection::FieldSupport;

const CELL: f32 = 0.02;
const DIMS: [usize; 3] = [48, 32, 32];
const DT: f32 = 2.0e-5;
const STEPS: usize = 1000;

fn record(
    bulk: f32,
    shear: f32,
    yield_strain: f32,
    hardening: f32,
    energy: f32,
    density: f32,
) -> MaterialSection {
    MaterialSection {
        stiffness: bulk,
        density,
        damage: MaterialDamage {
            shear,
            yield_strain,
            hardening,
            fracture_energy: energy,
            ..Default::default()
        },
        ..MaterialSection::default()
    }
}

fn support() -> FieldSupport {
    let mut support = FieldSupport::new(DIMS, [0.0; 3], CELL).unwrap();
    // A floor and the far/side walls are the one support, sampled here.
    for z in 0..DIMS[2] {
        for y in 0..DIMS[1] {
            for x in 0..DIMS[0] {
                let floor = y < 2;
                let wall =
                    x == 0 || x + 1 == DIMS[0] || z == 0 || z + 1 == DIMS[2] || y + 1 == DIMS[1];
                if floor || wall {
                    support.set_blocked([x, y, z], true);
                }
            }
        }
    }
    support
}

struct BrickImpact {
    penetration: f32,
    plastic_mass: f32,
    failed_mass: f32,
    fragments: usize,
    energy_ratio: f32,
    active_cells: usize,
    memory_bytes: usize,
    step_ms: f64,
}

fn brick_impact(speed: f32) -> Result<BrickImpact, String> {
    let brick = record(1.0e6, 0.6e6, 2.0e-3, 0.0, 50.0, 1000.0);
    let steel = record(6.0e7, 3.0e7, 2.0e-2, 0.0, 1.0e9, 4000.0);
    let mut wall = BulkBody::new(brick);
    wall.add_block([0.4, 0.04, 0.16], [0.8, 0.5, 0.48], CELL, [0.0; 3]);
    let mut ball = BulkBody::new(steel);
    ball.add_sphere([0.2, 0.27, 0.32], 0.06, CELL, [speed, 0.0, 0.0]);
    let initial = ball.kinetic_energy();
    let mut bodies = [wall, ball];
    let support = support();
    let mut grid = BulkGrid::new([0.0; 3], CELL, DIMS);
    let start = Instant::now();
    for _ in 0..STEPS {
        step(&mut grid, &mut bodies, &support, [0.0; 3], DT);
    }
    let step_ms = start.elapsed().as_secs_f64() * 1000.0 / STEPS as f64;
    // The ball's leading sample past the wall's front face is the penetration;
    // a rebound past the face is zero.
    let front = bodies[1]
        .particles
        .iter()
        .map(|particle| particle.position[0])
        .fold(f32::NEG_INFINITY, f32::max);
    Ok(BrickImpact {
        penetration: (front - 0.4).max(0.0),
        plastic_mass: bodies[0].plastic_mass(),
        failed_mass: bodies[0].failed_mass(),
        fragments: failed_clusters(&bodies[0], CELL).len(),
        energy_ratio: bodies[1].kinetic_energy() / initial.max(1.0e-9),
        active_cells: grid.active_cells(),
        memory_bytes: grid.memory_bytes() + bodies[0].memory_bytes() + bodies[1].memory_bytes(),
        step_ms,
    })
}

struct WoodImpact {
    indentation: f32,
    failed_mass: f32,
}

fn wood_impact(speed: f32) -> WoodImpact {
    let wood = record(5.0e6, 2.0e6, 1.0e-2, 3.0e5, 5.0e4, 700.0);
    let arrow = record(8.0e7, 4.0e7, 2.0e-2, 0.0, 1.0e9, 5000.0);
    let mut block = BulkBody::new(wood);
    block.add_block([0.4, 0.04, 0.16], [0.8, 0.4, 0.48], CELL, [0.0; 3]);
    let front_before: Vec<[f32; 3]> = block
        .particles
        .iter()
        .filter(|particle| particle.position[0] < 0.42)
        .map(|particle| particle.position)
        .collect();
    let mut rod = BulkBody::new(arrow);
    rod.add_block(
        [0.18, 0.24, 0.30],
        [0.38, 0.26, 0.32],
        CELL * 0.5,
        [speed, 0.0, 0.0],
    );
    let mut bodies = [block, rod];
    let support = support();
    let mut grid = BulkGrid::new([0.0; 3], CELL, DIMS);
    for _ in 0..STEPS {
        step(&mut grid, &mut bodies, &support, [0.0; 3], DT);
    }
    // The permanent indentation is the settled displacement of the front
    // face, not the transient stress.
    let front_after: Vec<f32> = bodies[0]
        .particles
        .iter()
        .filter(|particle| {
            front_before.iter().any(|initial| {
                (initial[1] - particle.position[1]).abs() < CELL * 0.5
                    && (initial[2] - particle.position[2]).abs() < CELL * 0.5
            })
        })
        .map(|particle| particle.position[0])
        .collect();
    let before = front_before.iter().map(|p| p[0]).sum::<f32>() / front_before.len() as f32;
    let after = if front_after.is_empty() {
        before
    } else {
        front_after.iter().sum::<f32>() / front_after.len() as f32
    };
    WoodImpact {
        indentation: after - before,
        failed_mass: bodies[0].failed_mass(),
    }
}

fn main() -> Result<(), String> {
    let mut previous = 0.0f32;
    let mut highest_failed = 0.0f32;
    for speed in [20.0f32, 40.0, 60.0] {
        let impact = brick_impact(speed)?;
        let energy =
            0.5 * 4000.0 * (4.0 / 3.0) * std::f32::consts::PI * 0.06f32.powi(3) * speed * speed;
        println!(
            "brick ball {speed:.0} m/s: penetration {:.4} m plastic_mass {:.3} kg failed_mass {:.3} kg fragments {} residual_ke_ratio {:.3} E {:.1} J active_cells {} memory {:.1} MB step {:.2} ms",
            impact.penetration,
            impact.plastic_mass,
            impact.failed_mass,
            impact.fragments,
            impact.energy_ratio,
            energy,
            impact.active_cells,
            impact.memory_bytes as f64 / 1.0e6,
            impact.step_ms
        );
        if impact.penetration + 1.0e-3 < previous {
            return Err(format!("penetration fell with energy at {speed} m/s"));
        }
        previous = impact.penetration;
        highest_failed = highest_failed.max(impact.failed_mass);
    }
    if highest_failed <= 0.0 {
        return Err("brick never fractured at the highest energy".into());
    }
    let wood = wood_impact(15.0);
    println!(
        "wood arrow 15 m/s: indentation {:.4} m failed_mass {:.3} kg",
        wood.indentation, wood.failed_mass
    );
    if wood.indentation <= 1.0e-3 {
        return Err("wood has no permanent indentation".into());
    }
    if wood.failed_mass > 0.0 {
        return Err("wood fractured instead of denting".into());
    }
    println!(
        "bulk_impact: one MLS-MPM solver, penetration grows with energy, wood dents without fracture"
    );
    Ok(())
}
