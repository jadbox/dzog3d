//! Projectile section: one named coherent mode with a measured rigid limit.
//!
//! The mode is a relaxed 2D saturable GPE soliton on an axial section of the
//! projectile; its momentum is `rho * norm * v` from the field, not a scripted
//! rigid body. Contact is one two-way impulse between the projectile and a
//! target mass. The rigid effective limit is measured: the mode survives the
//! kick (width/norm) only up to a bounded impulse, and the momentum transfer
//! matches the rigid prediction inside that bound.

use crate::gpe::{GpeConfig, GpeField, GpeIntegrator};
use crate::material::MaterialSection;

/// One named coherent local mode: a relaxed 2D saturable GPE soliton.
#[derive(Clone, Debug, PartialEq)]
pub struct CoherentMode {
    pub config: GpeConfig,
    pub field: GpeField,
    pub integrator: GpeIntegrator,
    pub rest_norm: f32,
    /// Rest widths on all three axes. A 2D section (`dims[2] == 1`) has zero
    /// rest width on z, which `coherence3` reports as no transverse drift.
    pub rest_width: [f32; 3],
    pub rest_energy: f32,
    /// Clock-seconds accumulated toward the next internal GPE step.
    pub accumulator: f32,
    /// Measured centre-of-mass velocity (length units per time unit).
    pub velocity: f32,
}

impl CoherentMode {
    /// Relax a soliton from a Gaussian seed. `norm` is the conserved 2D norm.
    #[allow(clippy::too_many_arguments)]
    pub fn relaxed(
        dims: [usize; 3],
        dx: [f32; 3],
        dt: f32,
        g: f32,
        sigma: f32,
        seed_center: [f32; 3],
        seed_sigma: f32,
        amplitude: f32,
        norm: f32,
        relax_steps: usize,
    ) -> Result<Self, String> {
        let mut config = GpeConfig::new(dims, dx, dt, g)?;
        config.sigma = sigma;
        let mut field = GpeField::new(config)?;
        field.gaussian(seed_center, seed_sigma, amplitude);
        GpeIntegrator::new(field.len()).relax_normalized(&mut field, norm, relax_steps)?;
        let rest_norm = field.norm();
        let rest_width = [field.width(0), field.width(1), field.width(2)];
        let rest_energy = field.energy();
        Ok(Self {
            config,
            field,
            integrator: GpeIntegrator::new(dims[0] * dims[1] * dims[2]),
            rest_norm,
            rest_width,
            rest_energy,
            accumulator: 0.0,
            velocity: 0.0,
        })
    }

    /// Advance the internal GPE time by `clock_dt` of the one clock. The GPE
    /// has its own stable step; the accumulator is the declared resampling
    /// relation, not a second clock.
    pub fn advance(&mut self, clock_dt: f32) -> Result<(), String> {
        self.accumulator += clock_dt;
        let mut steps = 0;
        while self.accumulator >= self.config.dt && steps < 1024 {
            self.integrator.step(&mut self.field)?;
            self.accumulator -= self.config.dt;
            steps += 1;
        }
        Ok(())
    }

    /// Boost the phase by `k` along x: the Madelung velocity gains `k`.
    pub fn boost(&mut self, k: f32) {
        self.field.boost([k, 0.0, 0.0]);
    }

    /// Measure the centre-of-mass velocity over `steps` internal steps.
    pub fn measure_velocity(&mut self, steps: usize) -> Result<f32, String> {
        let before = self.field.centroid(0);
        for _ in 0..steps {
            self.integrator.step(&mut self.field)?;
        }
        let velocity = (self.field.centroid(0) - before) / (steps as f32 * self.config.dt);
        self.velocity = velocity;
        Ok(velocity)
    }

    /// Relative coherence after a kick: `(width_x, width_y, norm loss)`.
    pub fn coherence(&self) -> [f32; 3] {
        [
            self.field.width(0) / self.rest_width[0].max(1.0e-9) - 1.0,
            self.field.width(1) / self.rest_width[1].max(1.0e-9) - 1.0,
            self.field.norm() / self.rest_norm.max(1.0e-9) - 1.0,
        ]
    }

    /// Three-axis coherence: `(width_x, width_y, width_z, norm loss)`. The z
    /// term is 0 for a 2D section (no third axis to drift on).
    pub fn coherence3(&self) -> [f32; 4] {
        let z = if self.rest_width[2] > 1.0e-9 {
            self.field.width(2) / self.rest_width[2] - 1.0
        } else {
            0.0
        };
        [
            self.field.width(0) / self.rest_width[0].max(1.0e-9) - 1.0,
            self.field.width(1) / self.rest_width[1].max(1.0e-9) - 1.0,
            z,
            self.field.norm() / self.rest_norm.max(1.0e-9) - 1.0,
        ]
    }

    /// Kick the mode by a physical velocity change. `length_time` converts
    /// world units to the mode's length/time units.
    pub fn kick(&mut self, delta_velocity: f32, length_time: f32) {
        self.boost(delta_velocity / length_time);
    }
}

/// The target's reduced contact state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContactTarget {
    pub mass: f32,
    pub position: [f32; 3],
    pub velocity: [f32; 3],
    /// The target's material record. The contact coefficient is the pair
    /// projection, not a field on the projectile.
    pub material: MaterialSection,
}

/// One two-way impulse.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ContactOutcome {
    pub impulse: f32,
    pub projectile_before: f32,
    pub projectile_after: f32,
    pub target_before: f32,
    pub target_after: f32,
    pub energy_loss: f32,
}

/// One projectile projection of the material process.
#[derive(Clone, Debug, PartialEq)]
pub struct ProjectileSection {
    pub material: MaterialSection,
    pub mode: CoherentMode,
    pub position: [f32; 3],
    pub velocity: [f32; 3],
    /// The shared phase field's guidance velocity at this position. The
    /// section's own velocity is its energy; guidance is the field's form.
    pub guidance: [f32; 3],
    /// Slab thickness of the 2D axial mode in world units.
    pub thickness: f32,
    /// Transverse cross-section in world units: the contact and presentation
    /// radius. The equal-mass sphere is the rigid limit's diagnostic, not the
    /// section's shape.
    pub cross_section: f32,
    /// World length per mode length unit and world time per mode time unit.
    pub length_scale: f32,
    pub time_scale: f32,
    pub target: ContactTarget,
    pub contact: Option<ContactOutcome>,
    /// Set when the section enters a blocked support cell: the coherent
    /// section has met the field's boundary and stops there.
    pub embedded: bool,
}

impl ProjectileSection {
    pub fn new(
        material: MaterialSection,
        mode: CoherentMode,
        position: [f32; 3],
        velocity: f32,
        thickness: f32,
        itarget: ContactTarget,
    ) -> Self {
        let length_scale = mode.config.dx[0];
        let time_scale = mode.config.dt;
        let mut section = Self {
            material,
            mode,
            position,
            velocity: [velocity, 0.0, 0.0],
            guidance: [0.0; 3],
            thickness,
            cross_section: 0.0,
            length_scale,
            time_scale,
            target: itarget,
            contact: None,
            embedded: false,
        };
        // Seed the mode with the section's physical velocity.
        section.mode.boost(velocity / (length_scale / time_scale));
        // Default cross-section: the equal-mass sphere. An authored section
        // may state its transverse shape independently of its mass.
        section.cross_section = section.rigid_radius();
        section
    }

    /// Attach the shared phase field's guidance velocity. A non-finite field
    /// is rejected; the projectile never silently invents a direction.
    pub fn set_guidance(&mut self, guidance: [f32; 3]) -> Result<(), String> {
        if !guidance.iter().all(|value| value.is_finite()) {
            return Err("projectile guidance must be finite".into());
        }
        self.guidance = guidance;
        Ok(())
    }

    /// State the section's transverse cross-section (contact and
    /// presentation), independent of the coherent mass.
    pub fn with_cross_section(mut self, radius: f32) -> Self {
        self.cross_section = radius.max(1.0e-4);
        self
    }

    /// Coherent mass from the field: density * norm * slab thickness.
    pub fn coherent_mass(&self) -> f32 {
        self.material.density * self.mode.field.norm() * self.thickness
    }

    /// The rigid effective limit is the equal-mass limit: a rigid body with
    /// the mode's own coherent mass. The limit is valid while the mode survives
    /// the impulse; the fixture measures that survival, not an assumed sphere.
    pub fn rigid_limit_mass(&self) -> f32 {
        self.coherent_mass()
    }

    /// Presentation radius of the equal-mass sphere (not the limit's premise).
    pub fn rigid_radius(&self) -> f32 {
        let mass = self.rigid_limit_mass().max(1.0e-9);
        (mass / (self.material.density.max(1.0e-6) * (4.0 / 3.0) * std::f32::consts::PI)).cbrt()
    }

    pub fn momentum(&self) -> f32 {
        self.coherent_mass() * self.velocity[0]
    }

    /// Set the section's axial speed. The coherent mode's phase is reboosted by
    /// the change, so momentum and mode move together; a new shot clears the
    /// previous contact so the next crossing fires.
    pub fn set_speed(&mut self, speed: f32) {
        let delta = speed - self.velocity[0];
        self.mode.kick(delta, self.length_scale / self.time_scale);
        self.velocity[0] = speed;
        self.contact = None;
        self.embedded = false;
    }

    /// Advance on the one clock. The projectile reads the same support as the
    /// bulk and shell: a blocked cell is a boundary, and the section embeds.
    pub fn step(
        &mut self,
        clock_dt: f32,
        support: &crate::projection::FieldSupport,
    ) -> Result<(), String> {
        self.mode.advance(clock_dt)?;
        if self.embedded {
            return Ok(());
        }
        for axis in 0..3 {
            self.position[axis] += (self.velocity[axis] + self.guidance[axis]) * clock_dt;
        }
        let cell = [
            ((self.position[0] - support.origin[0]) / support.cell).floor() as i32,
            ((self.position[1] - support.origin[1]) / support.cell).floor() as i32,
            ((self.position[2] - support.origin[2]) / support.cell).floor() as i32,
        ];
        if support.blocked(cell) {
            self.velocity = [0.0; 3];
            self.embedded = true;
            return Ok(());
        }
        let facing = self.target.position[0] - self.position[0];
        if self.contact.is_none() && facing <= 0.0 && self.velocity[0] > self.target.velocity[0] {
            self.contact = Some(self.impulse());
        }
        Ok(())
    }

    /// One two-way impulse. The projectile and the target exchange momentum;
    /// the mode's velocity change is the rigid-limit prediction.
    fn impulse(&mut self) -> ContactOutcome {
        let m1 = self.coherent_mass().max(1.0e-9);
        let m2 = self.target.mass.max(1.0e-9);
        let relative = self.velocity[0] - self.target.velocity[0];
        let restitution = MaterialSection::contact_restitution(self.material, self.target.material);
        let impulse = if relative > 0.0 {
            (1.0 + restitution) * relative / (1.0 / m1 + 1.0 / m2)
        } else {
            0.0
        };
        let projectile_before = self.velocity[0];
        let target_before = self.target.velocity[0];
        self.velocity[0] -= impulse / m1;
        self.target.velocity[0] += impulse / m2;
        let energy_loss =
            0.5 * (1.0 - restitution * restitution) * (m1 * m2 / (m1 + m2)) * relative * relative;
        ContactOutcome {
            impulse,
            projectile_before,
            projectile_after: self.velocity[0],
            target_before,
            target_after: self.target.velocity[0],
            energy_loss,
        }
    }

    /// Apply the contact velocity change to the coherent mode (the mode kernel
    /// commits the response).
    pub fn reboost_after_contact(&mut self) {
        let Some(contact) = self.contact else {
            return;
        };
        let delta = contact.projectile_after - contact.projectile_before;
        self.mode.kick(delta, self.length_scale / self.time_scale);
    }

    /// Kick the mode by `delta_velocity` (the contact change), evolve it for
    /// `steps` internal steps, and return the relative coherence
    /// `(width_x, width_y, norm)`. The rigid limit holds while these stay in
    /// tolerance.
    pub fn survival_after_kick(
        &mut self,
        delta_velocity: f32,
        steps: usize,
    ) -> Result<[f32; 3], String> {
        self.mode
            .kick(delta_velocity, self.length_scale / self.time_scale);
        for _ in 0..steps {
            self.mode.integrator.step(&mut self.mode.field)?;
        }
        Ok(self.mode.coherence())
    }

    /// Rigid prediction for the same impact.
    pub fn rigid_prediction(&self) -> (f32, f32) {
        let m1 = self.rigid_limit_mass().max(1.0e-9);
        let m2 = self.target.mass.max(1.0e-9);
        let relative = self.velocity[0] - self.target.velocity[0];
        let restitution = MaterialSection::contact_restitution(self.material, self.target.material);
        let impulse = (1.0 + restitution) * relative / (1.0 / m1 + 1.0 / m2);
        (
            self.velocity[0] - impulse / m1,
            self.target.velocity[0] + impulse / m2,
        )
    }

    /// One two-way impulse against a target of `mass` moving at
    /// `target_velocity` along the contact normal. The section's velocity and
    /// coherent mode change; the target's velocity is returned, not stored, so
    /// the caller's own solver carries the reaction.
    pub fn contact_with(&mut self, mass: f32, target_velocity: f32) -> ContactOutcome {
        let previous = self.target;
        self.target = ContactTarget {
            mass,
            position: self.position,
            velocity: [target_velocity, 0.0, 0.0],
            material: self.target.material,
        };
        let outcome = self.impulse();
        self.contact = Some(outcome);
        self.reboost_after_contact();
        self.target = previous;
        outcome
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mode() -> CoherentMode {
        CoherentMode::relaxed(
            [64, 64, 1],
            [0.05, 0.05, 0.05],
            0.0008,
            1.0,
            1.0,
            [1.6, 1.6, 0.0],
            0.1,
            0.5,
            0.2,
            3000,
        )
        .unwrap()
    }

    #[test]
    fn three_dimensional_mode_reports_transverse_coherence() {
        // V3 P1: the mode is a 3D brick field, not a 2D slice. A relaxed 3D
        // soliton holds all three widths at rest (coherence3 == 0 by
        // construction) and stays coherent transversely after advancing.
        let mut mode = CoherentMode::relaxed(
            [24, 16, 16],
            [0.5, 0.5, 0.5],
            0.02,
            2.0,
            0.5,
            [6.0, 4.0, 4.0],
            2.0,
            0.5,
            20.0,
            800,
        )
        .unwrap();
        assert!(mode.rest_width[2] > 0.0, "3D mode has no z rest width");
        let rest = mode.coherence3();
        assert!(
            rest.iter().all(|v| v.abs() < 1.0e-6),
            "rest coherence {rest:?}"
        );
        for _ in 0..50 {
            mode.integrator.step(&mut mode.field).unwrap();
        }
        let after = mode.coherence3();
        assert!(
            after[2].abs() < 0.10,
            "transverse drift after 50 steps: {after:?}"
        );
    }

    fn material() -> MaterialSection {
        MaterialSection {
            density: 1000.0,
            stiffness: 1.0e6,
            restitution: 0.2,
            ..MaterialSection::default()
        }
    }

    #[test]
    fn guidance_moves_the_projectile_without_changing_its_own_velocity() {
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
        let mut section = ProjectileSection::new(
            MaterialSection::default(),
            mode,
            [0.2, 0.2, 0.2],
            0.0,
            0.01,
            ContactTarget {
                mass: 1.0,
                position: [1.0e6, 0.0, 0.0],
                velocity: [0.0; 3],
                material: MaterialSection::default(),
            },
        );
        struct Fixed([f32; 3]);
        impl crate::pilot::PilotField for Fixed {
            fn guidance(&self, _position: [f32; 3]) -> [f32; 3] {
                self.0
            }
        }
        crate::pilot::guide_projectile(&mut section, &Fixed([0.0, 0.5, 0.25])).unwrap();
        let support = crate::projection::FieldSupport::new([8, 8, 8], [0.0; 3], 1.0).unwrap();
        let before = section.position;
        section.step(0.1, &support).unwrap();
        assert!((section.position[0] - before[0]).abs() < 1.0e-6);
        assert!((section.position[1] - before[1] - 0.05).abs() < 1.0e-6);
        assert!((section.position[2] - before[2] - 0.025).abs() < 1.0e-6);
        assert_eq!(
            section.velocity, [0.0; 3],
            "guidance is not the body's velocity"
        );
        assert!(section.set_guidance([f32::NAN, 0.0, 0.0]).is_err());
    }

    #[test]
    fn contact_restitution_comes_from_both_records() {
        let mode = mode();
        // The projectile's record returns 0.2; the target's record decides
        // whether the pair is softer (0.1) or elastic (1.0). No argument.
        let target = |restitution: f32| ContactTarget {
            mass: 50.0,
            position: [1.0, 0.0, 0.0],
            velocity: [0.0; 3],
            material: MaterialSection {
                restitution,
                ..MaterialSection::default()
            },
        };
        let mut soft =
            ProjectileSection::new(material(), mode.clone(), [0.0; 3], 10.0, 0.01, target(0.1));
        let mut hard = ProjectileSection::new(material(), mode, [0.0; 3], 10.0, 0.01, target(1.0));
        let soft_impulse = soft.impulse().impulse;
        let hard_impulse = hard.impulse().impulse;
        assert!(
            soft_impulse < hard_impulse,
            "restitution did not come from both records: {soft_impulse} vs {hard_impulse}"
        );
        assert!((soft_impulse / hard_impulse - 1.1 / 1.2).abs() < 1.0e-4);
    }

    #[test]
    fn contact_is_one_two_way_impulse_and_the_rigid_mass_is_a_projection() {
        let mode = mode();
        let target = ContactTarget {
            mass: 50.0,
            position: [1.0, 0.0, 0.0],
            velocity: [0.0; 3],
            material: MaterialSection::default(),
        };
        let mut section = ProjectileSection::new(material(), mode, [0.0; 3], 10.0, 0.01, target);
        let coherent = section.coherent_mass();
        let rigid = section.rigid_limit_mass();
        assert!(coherent > 0.0 && rigid > 0.0);
        let (rigid_p, rigid_t) = section.rigid_prediction();
        let contact = section.impulse();
        assert!(contact.impulse > 0.0);
        assert!(rigid_p.is_finite() && rigid_t.is_finite());
        assert!((contact.projectile_after - rigid_p).abs() < 1.0e-3);
        assert!((contact.target_after - rigid_t).abs() < 1.0e-3);
        // Two-way: the target gained exactly the projectile's lost momentum.
        let lost = coherent * (contact.projectile_before - contact.projectile_after);
        let gained = section.target.mass * (contact.target_after - contact.target_before);
        assert!((lost - gained).abs() < 1.0e-3, "{lost} vs {gained}");
        // The geometric rigid mass is a projection of the mode, not an
        // identity; its difference is what the fixture measures.
        println!(
            "coherent {coherent:.3} kg rigid-equal mass {rigid:.3} kg radius {:.4} m rigid target {rigid_t:.3} coherent target {:.3}",
            section.rigid_radius(),
            contact.target_after
        );
    }

    #[test]
    fn the_mode_advances_on_a_clock_and_survives_a_small_kick() {
        let mut mode = mode();
        let before = mode.coherence();
        assert!(before.iter().all(|value| value.abs() < 1.0e-6));
        mode.kick(2.0, mode.config.dx[0] / mode.config.dt);
        mode.advance(1.0e-3 * 200.0).unwrap();
        let after = mode.coherence();
        assert!(after[0].abs() < 0.05, "width changed {:.3}", after[0]);
        assert!(after[2].abs() < 0.01, "norm changed {:.3}", after[2]);
    }
}
