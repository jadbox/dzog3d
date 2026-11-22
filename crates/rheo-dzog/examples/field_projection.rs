//! One frame, one support, one clock, one provenance across projections.
//!
//! `cargo run -p rheo-dzog --profile fast --example field_projection`
//!
//! A bulk body and a thin shell are different equations of the same material
//! record. They advance on the one `SimClock` over the one `FieldSupport`, and
//! both report `Inferred` simulated state. Neither owns a private dt, support,
//! or residency.

use rheo_algebra::FieldFrame;
use rheo_dzog::bulk::BulkBody;
use rheo_dzog::material::{MaterialDamage, MaterialSection};
use rheo_dzog::projection::{FieldProjections, FieldSupport, Projection, SimClock};
use rheo_dzog::provenance::Origin;
use rheo_dzog::shell::Shell;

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

fn main() -> Result<(), String> {
    let dims = [40, 32, 32];
    let cell = 0.02;
    let mut support = FieldSupport::new(dims, [0.0; 3], cell)?;
    for z in 0..dims[2] {
        for y in 0..dims[1] {
            for x in 0..dims[0] {
                if y < 2 || x == 0 || x + 1 == dims[0] || z == 0 || z + 1 == dims[2] {
                    support.set_blocked([x, y, z], true);
                }
            }
        }
    }
    let frame = FieldFrame::identity(3)?;
    let clock = SimClock::new(frame, 2.0e-4)?;
    let mut projections = FieldProjections::new(support, clock, [0.0, -9.81, 0.0]);

    let brick = record(1.0e6, 0.6e6, 2.0e-3, 0.0, 50.0, 1000.0);
    let steel = record(6.0e7, 3.0e7, 2.0e-2, 0.0, 1.0e9, 4000.0);
    let cloth = record(0.5e9, 0.2e9, 2.0e-2, 1.0e7, 2.0e5, 200.0);
    let mut wall = BulkBody::new(brick);
    wall.add_block([0.4, 0.04, 0.2], [0.7, 0.4, 0.4], cell, [0.0; 3]);
    let mut ball = BulkBody::new(steel);
    ball.add_sphere([0.2, 0.24, 0.3], 0.05, cell, [4.0, 0.0, 0.0]);
    // Two material records, one bulk projection, one grid.
    projections.add_bulk(vec![wall, ball]);
    let mut sheet = Shell::hanging(cloth, 12, 0.3);
    sheet.clamp_columns();
    projections.add_shell(sheet);

    let ticks = 400u32;
    for tick in 0..ticks {
        // The arrow is an authored source relation on the shell, not a solver.
        for projection in &mut projections.projections {
            if let Projection::Shell(shell) = projection {
                let arrow_x = -0.1 + tick as f32 * 4.0e-4;
                shell.contact_capsule(
                    [arrow_x, 0.14, 0.0],
                    [arrow_x + 0.06, 0.14, 0.0],
                    0.06,
                    [2.0, 0.0, 0.0],
                    0.0,
                    projections.clock.dt,
                );
            }
        }
        projections.step()?;
    }
    let reports = projections.reports();
    for report in &reports {
        println!(
            "{:?}: origin {:?} samples {} active_cells {} failed {}",
            report.kind, report.origin, report.samples, report.active_cells, report.failed
        );
    }
    println!(
        "field_projection: clock step {} dt {:.1e} support cells {} projections {}",
        projections.clock.step,
        projections.clock.dt,
        projections.support.active_cells(),
        reports.len()
    );
    if projections.clock.step != u64::from(ticks) {
        return Err("projects did not share the one clock".into());
    }
    if reports.len() != 2 {
        return Err("expected one bulk and one shell projection".into());
    }
    if reports
        .iter()
        .any(|report| report.origin != Origin::Inferred)
    {
        return Err("a simulated projection wrote evidence".into());
    }
    if reports.iter().any(|report| report.samples == 0) {
        return Err("a projection has no samples".into());
    }
    if reports[0].active_cells == 0 {
        return Err("the bulk projection has no active cells".into());
    }
    Ok(())
}
