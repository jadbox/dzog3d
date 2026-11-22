//! P4 gate: one coherent projectile and its measured rigid effective limit.
//!
//! `cargo run -p rheo-dzog --profile fast --example projectile_limit`
//!
//! The mode is a relaxed 2D saturable GPE soliton. Its mass is the field's
//! own (`rho * norm * thickness`); the rigid limit is the equal-mass body. The
//! limit is measured by coherence survival under the contact kick, and the
//! contact is one two-way impulse on the same clock. A naive geometric sphere
//! is reported as the counterfactual, not the premise.

use rheo_algebra::FieldFrame;
use rheo_dzog::material::MaterialSection;
use rheo_dzog::projectile::{CoherentMode, ContactTarget, ProjectileSection};
use rheo_dzog::projection::{FieldProjections, FieldSupport, SimClock};

fn material() -> MaterialSection {
    MaterialSection {
        density: 1000.0,
        stiffness: 1.0e6,
        restitution: 0.2,
        ..MaterialSection::default()
    }
}

fn mode() -> CoherentMode {
    CoherentMode::relaxed(
        [96, 96, 1],
        [0.5, 0.5, 0.5],
        0.02,
        1.0,
        1.0,
        [12.0, 12.0, 0.0],
        2.0,
        0.5,
        20.0,
        3000,
    )
    .expect("relaxed soliton")
}

fn main() -> Result<(), String> {
    let mut base = mode();
    let width = [base.field.width(0), base.field.width(1)];
    let norm = base.field.norm();
    base.boost(0.4);
    let velocity = base.measure_velocity(200)?;
    let length_time = base.config.dx[0] / base.config.dt;
    let physical_velocity = velocity * length_time;
    println!(
        "coherent mode: width {:.4}/{:.4} m norm {:.3} velocity {:.3} mode units ({:.2} m/s)",
        width[0], width[1], norm, velocity, physical_velocity
    );

    let section_material = material();
    let thickness = 0.005;
    let target = ContactTarget {
        mass: 50.0,
        position: [0.3, 1.6, 0.0],
        velocity: [0.0; 3],
        material: MaterialSection::default(),
    };
    let mut section = ProjectileSection::new(
        section_material,
        base.clone(),
        [0.0, 1.6, 0.0],
        physical_velocity,
        thickness,
        target,
    );
    let coherent_mass = section.coherent_mass();
    let naive_mass =
        section_material.density * (4.0 / 3.0) * std::f32::consts::PI * width[0].powi(3);
    let (rigid_projectile, rigid_target) = section.rigid_prediction();
    let mut clock = SimClock::new(FieldFrame::identity(3)?, section.mode.config.dt)?;
    let support = rheo_dzog::FieldSupport::new([16, 16, 16], [-2.0, -2.0, -2.0], 0.25)?;
    let mut contact = None;
    for _ in 0..200 {
        section.step(clock.advance(), &support)?;
        if let Some(outcome) = section.contact {
            contact = Some(outcome);
            break;
        }
    }
    let contact = contact.ok_or("the projectile never reached the target")?;
    // The naive geometric sphere: the same mode radius treated as a solid ball.
    let relative = contact.projectile_before - contact.target_before;
    let naive_impulse = (1.0 + 0.2) * relative / (1.0 / naive_mass + 1.0 / target.mass);
    let naive_target = contact.target_before + naive_impulse / target.mass;
    println!(
        "contact: mass {:.3} kg (naive sphere {:.3} kg) impulse {:.1} N s projectile {:.2} -> {:.2} m/s target {:.2} -> {:.2} m/s rigid {:.2}/{:.2} naive target {:.2} energy loss {:.1} J",
        coherent_mass,
        naive_mass,
        contact.impulse,
        contact.projectile_before,
        contact.projectile_after,
        contact.target_before,
        contact.target_after,
        rigid_target,
        rigid_projectile,
        naive_target,
        contact.energy_loss
    );
    if (contact.target_after - rigid_target).abs() > 1.0e-3 {
        return Err("the equal-mass rigid limit does not match the contact".into());
    }
    let naive_error =
        (naive_target - contact.target_after).abs() / contact.target_after.max(1.0e-9);
    if naive_error < 0.05 {
        return Err(
            "the naive geometric sphere is indistinguishable; the limit is not measured".into(),
        );
    }

    // Coherence survival: the same kick applied to a fresh mode.
    let mut limit = 0.0f32;
    for delta in [1.0f32, 5.0, 20.0, 50.0, 100.0] {
        let mut trial = ProjectileSection::new(
            section_material,
            base.clone(),
            [0.0; 3],
            physical_velocity,
            thickness,
            target,
        );
        // The no-kick control carries the mode's own breathing; the kick's
        // effect is the difference. This is the measured limit, not a raw
        // width change that a relaxing soliton would blur.
        let mut control = trial.clone();
        for _ in 0..200 {
            control.mode.integrator.step(&mut control.mode.field)?;
        }
        let baseline = control.mode.coherence();
        let coherence = trial.survival_after_kick(delta, 200)?;
        let width_change = (coherence[0] - baseline[0])
            .abs()
            .max((coherence[1] - baseline[1]).abs());
        let norm_change = (coherence[2] - baseline[2]).abs();
        println!(
            "kick {delta:5.1} m/s: kick width change {:.4} (baseline {:.4}) norm change {:.4}",
            width_change, baseline[0], norm_change
        );
        if width_change < 0.05 && norm_change < 0.01 {
            limit = delta;
        }
    }
    println!(
        "projectile_limit: measured rigid limit {limit:.1} m/s kick; coherent mass {coherent_mass:.2} kg; naive sphere error {:.1}%",
        naive_error * 100.0
    );
    if limit <= 0.0 {
        return Err("no kick kept the mode coherent".into());
    }
    if limit >= 100.0 {
        return Err("the coherence limit was not crossed by 100 m/s".into());
    }

    // The same section joins the one projection set: one clock, one support.
    let support = FieldSupport::new([32, 32, 32], [0.0; 3], 0.02)?;
    let clock = SimClock::new(FieldFrame::identity(3)?, section.mode.config.dt)?;
    let mut projections = FieldProjections::new(support, clock, [0.0; 3]);
    let member = ProjectileSection::new(
        section_material,
        base,
        [0.0; 3],
        physical_velocity,
        thickness,
        target,
    );
    projections.add_projectile(member);
    for _ in 0..8 {
        projections.step()?;
    }
    let reports = projections.reports();
    println!(
        "projection: clock {} reports {} origin {:?}",
        projections.clock.step,
        reports.len(),
        reports.first().map(|report| report.origin)
    );
    if projections.clock.step != 8 || reports.len() != 1 {
        return Err("the projectile did not join the one projection set".into());
    }
    Ok(())
}
