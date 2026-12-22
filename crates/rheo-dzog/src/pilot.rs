//! One guidance law for matter: the field carries form, the body carries its
//! own energy. A body's velocity is `∇S` (m = 1); a shared phase field is the
//! only steering input. The two-slit pilot and the swarm carrier both implement
//! `PilotField`, so formation and fringe bunching are the same law at different
//! scales, not two steering systems.
//!
//! The field is 3D. A 2D carrier is a projection: the swarm lives on its x/z
//! plane, the two-slit pilot on its y/z plane. There is no separate 2D body
//! type and no second guidance law.

use rheo_holomovement::two_slit::guidance;

/// A shared phase field that guides matter by `∇S`. The field is 3D; a 2D
/// carrier embeds as a fixed-axis projection.
pub trait PilotField {
    fn guidance(&self, position: [f32; 3]) -> [f32; 3];
}

/// One guided body. Its path is recorded; its mass and energy are its own. The
/// field never transfers energy, it only carries the guidance.
#[derive(Clone, Debug)]
pub struct GuidedBody {
    pub position: [f32; 3],
    pub velocity: [f32; 3],
    pub path: Vec<[f32; 3]>,
}

impl GuidedBody {
    pub fn new(position: [f32; 3]) -> Self {
        Self {
            position,
            velocity: [0.0; 3],
            path: vec![position],
        }
    }

    /// RK2 advection under `∇S` until the body reaches `stop_z` (world z). The
    /// velocity is the guidance velocity; the body's energy is `½ m |v|²`.
    pub fn advect_to<F: PilotField + ?Sized>(
        &mut self,
        field: &F,
        stop_z: f32,
        dt: f32,
        max_steps: usize,
    ) {
        for _ in 0..max_steps {
            if self.position[2] >= stop_z {
                break;
            }
            let first = field.guidance(self.position);
            if !first.iter().all(|value| value.is_finite()) {
                break;
            }
            let mid = [
                self.position[0] + 0.5 * dt * first[0],
                self.position[1] + 0.5 * dt * first[1],
                self.position[2] + 0.5 * dt * first[2],
            ];
            let second = field.guidance(mid);
            if !second.iter().all(|value| value.is_finite()) {
                break;
            }
            self.velocity = second;
            for axis in 0..3 {
                self.position[axis] += dt * second[axis];
            }
            self.path.push(self.position);
        }
    }
}

/// The two-slit pilot as a `PilotField`. `amplitude` is carried explicitly to
/// exercise the degree-0 law: scaling ψ leaves every phase, hence every path,
/// unchanged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TwoSlitPilot {
    pub separation: f32,
    pub k: f32,
    pub h: f32,
    pub amplitude: f32,
}

impl Default for TwoSlitPilot {
    fn default() -> Self {
        Self {
            separation: 2.0,
            k: 3.0,
            h: 0.02,
            amplitude: 1.0,
        }
    }
}

/// Score one projectile with the field's guidance. The projectile keeps its
/// own velocity and energy; the field supplies only the direction.
pub fn guide_projectile<F: PilotField + ?Sized>(
    projectile: &mut crate::projectile::ProjectileSection,
    field: &F,
) -> Result<(), String> {
    projectile.set_guidance(field.guidance(projectile.position))
}

impl PilotField for TwoSlitPilot {
    fn guidance(&self, position: [f32; 3]) -> [f32; 3] {
        // The two-slit plane is (z, y); x is the invariant normal.
        let velocity = guidance(
            position[2] as f64,
            position[1] as f64,
            self.separation as f64,
            self.k as f64,
            self.h.max(1.0e-6) as f64,
            self.amplitude as f64,
            0.0,
        )
        .unwrap_or([0.0, 0.0]);
        [0.0, velocity[1] as f32, velocity[0] as f32]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rheo_holomovement::two_slit::fringe_contrast_f32;

    #[test]
    fn a_body_guided_by_phase_bunches_into_fringes() {
        let field = TwoSlitPilot::default();
        let n = 240;
        let mut guided = Vec::with_capacity(n);
        let mut classical = Vec::with_capacity(n);
        for i in 0..n {
            let y0 = -5.4 + 10.8 * (i as f32 + 0.5) / n as f32;
            let mut body = GuidedBody::new([0.0, y0, 0.3]);
            body.advect_to(&field, 14.0, 0.02, 4000);
            guided.push(body.position[1]);
            classical.push(y0);
        }
        let range = (-5.4, 5.4);
        let guided_contrast = fringe_contrast_f32(&guided, range, 48);
        let classical_contrast = fringe_contrast_f32(&classical, range, 48);
        println!(
            "pilot body: guided contrast {guided_contrast:.3} classical {classical_contrast:.3}"
        );
        assert!(
            guided_contrast > 0.45,
            "guided body did not bunch: {guided_contrast:.3}"
        );
        assert!(
            guided_contrast > classical_contrast + 0.25,
            "guided {guided_contrast:.3} not above classical {classical_contrast:.3}"
        );
    }

    #[test]
    fn doubling_the_amplitude_leaves_the_guided_path_unchanged() {
        let first = TwoSlitPilot::default();
        let second = TwoSlitPilot {
            amplitude: 2.0,
            ..first
        };
        let start = [0.0, 0.7, 0.3];
        let mut a = GuidedBody::new(start);
        let mut b = GuidedBody::new(start);
        a.advect_to(&first, 14.0, 0.02, 4000);
        b.advect_to(&second, 14.0, 0.02, 4000);
        assert_eq!(a.path.len(), b.path.len(), "path length changed");
        for (left, right) in a.path.iter().zip(&b.path) {
            assert!(
                (left[0] - right[0]).abs() < 1.0e-5 && (left[1] - right[1]).abs() < 1.0e-5,
                "amplitude changed the path: {left:?} vs {right:?}"
            );
        }
    }
}
