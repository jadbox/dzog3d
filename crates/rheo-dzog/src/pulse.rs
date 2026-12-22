//! One field excitation and its lawful projections.
//!
//! The pulse is a scalar radial relation on the one support. It has a phase,
//! an arrival, a front width and a form. Its amplitude is normalized: the
//! response depends on the shape, not on the magnitude, which is the
//! active-information gate. Every projection reads the same [`PulseSample`]:
//! the shader's emissive front, the dust's arrival, the cloth's strain, and
//! the light's phase are one measure, not per-material timers.

use core::f32::consts::PI;

/// A single radial excitation on the one support.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldPulse {
    pub origin: [f32; 3],
    /// Front speed in metres per second of the one clock.
    pub speed: f32,
    /// Front thickness in metres. A form width, not a fade.
    pub width: f32,
    /// Dimensionless form parameter in `[0, 1]`; the response reads this.
    pub form: f32,
    /// Source magnitude. Normalized in [`FieldPulse::sample`]; doubling it
    /// changes no sample.
    pub amplitude: f32,
}

/// One sample of the pulse at a point and a time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PulseSample {
    /// Signed distance behind the front in metres: negative has passed.
    pub front: f32,
    /// The dimensionless phase `front / width`.
    pub phase: f32,
    /// The front's normalized profile in `[0, 1]`.
    pub band: f32,
    /// Time in seconds when the front reached this point.
    pub arrival: f32,
    /// Strain projection, `band * form`.
    pub strain: f32,
    /// Illumination projection, the normalized band.
    pub illumination: f32,
}

impl FieldPulse {
    pub fn new(origin: [f32; 3], speed: f32, width: f32) -> Self {
        Self {
            origin,
            speed: speed.max(1.0e-6),
            width: width.max(1.0e-6),
            form: 1.0,
            amplitude: 1.0,
        }
    }

    pub fn with_form(mut self, form: f32) -> Self {
        self.form = form.clamp(0.0, 1.0);
        self
    }

    /// Record a source magnitude. It is normalized by [`sample`]; this is the
    /// counterfactual field for the scientist cut, never a force.
    pub fn with_amplitude(mut self, amplitude: f32) -> Self {
        self.amplitude = amplitude.max(1.0e-6);
        self
    }

    /// Front radius on the one clock.
    pub fn radius(&self, time: f32) -> f32 {
        self.speed * time.max(0.0)
    }

    /// Phase, arrival, strain and illumination at one point.
    ///
    /// The amplitude cancels: `a / a = 1`. A projection that wants a larger
    /// response must change `form`, not `amplitude`.
    pub fn sample(&self, point: [f32; 3], time: f32) -> PulseSample {
        let dx = point[0] - self.origin[0];
        let dy = point[1] - self.origin[1];
        let dz = point[2] - self.origin[2];
        let distance = (dx * dx + dy * dy + dz * dz).sqrt();
        let front = distance - self.radius(time);
        let phase = front / self.width;
        // A Gaussian front is the normalized profile: amplitude is a scale
        // factor that cancels, so the band is invariant under `a -> c a`.
        let band = (-phase * phase).exp();
        let arrival = time + front / self.speed;
        let strain = band * self.form;
        PulseSample {
            front,
            phase,
            band,
            arrival,
            strain,
            illumination: band,
        }
    }

    /// The front's phase at a point, wrapped to `[-0.5, 0.5]` for a periodic
    /// projection (silk, water, dust). The unwrapped phase is the transport.
    pub fn wrapped_phase(&self, point: [f32; 3], time: f32) -> f32 {
        let sample = self.sample(point, time);
        let turns = sample.phase / (2.0 * PI);
        (turns - turns.round()) * 2.0 * PI
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pulse() -> FieldPulse {
        FieldPulse::new([0.0, 0.0, 0.0], 3.0, 0.4).with_form(0.7)
    }

    #[test]
    fn doubling_the_amplitude_changes_no_sample() {
        let a = pulse().with_amplitude(1.0);
        let b = pulse().with_amplitude(2.0);
        for point in [[0.0, 0.0, 0.0], [1.0, 2.0, -3.0], [8.0, -1.0, 2.0]] {
            for time in [0.0, 0.25, 1.5, 4.0] {
                assert_eq!(a.sample(point, time), b.sample(point, time));
            }
        }
    }

    #[test]
    fn one_front_is_shared_by_points_at_equal_radius() {
        let p = pulse();
        let a = p.sample([1.0, 0.0, 0.0], 1.0);
        let b = p.sample([0.0, 1.0, 0.0], 1.0);
        let c = p.sample([0.0, 0.0, 1.0], 1.0);
        assert!((a.front - b.front).abs() < 1.0e-6);
        assert!((b.front - c.front).abs() < 1.0e-6);
        assert!((a.band - b.band).abs() < 1.0e-6);
    }

    #[test]
    fn arrival_is_the_same_clock_for_every_projection() {
        let p = pulse();
        let a = p.sample([3.0, 0.0, 0.0], 1.0);
        let b = p.sample([0.0, 3.0, 0.0], 1.0);
        assert!((a.arrival - b.arrival).abs() < 1.0e-6);
        assert!((a.arrival - (1.0 + a.front / 3.0)).abs() < 1.0e-6);
        assert!(a.front.abs() < 1.0e-6);
    }

    #[test]
    fn there_is_no_response_before_the_front_arrives() {
        let p = pulse();
        let sample = p.sample([10.0, 0.0, 0.0], 1.0);
        assert!(sample.front > 6.9);
        assert!(sample.illumination < 1.0e-30);
        assert!(sample.arrival > 1.0);
    }

    #[test]
    fn radius_is_speed_times_time() {
        let p = pulse();
        assert!((p.radius(0.0) - 0.0).abs() < 1.0e-6);
        assert!((p.radius(2.0) - 6.0).abs() < 1.0e-6);
        assert!((p.radius(-1.0) - 0.0).abs() < 1.0e-6);
    }

    #[test]
    fn form_is_the_only_strength_parameter() {
        let weak = pulse().with_form(0.2).sample([1.5, 0.0, 0.0], 0.5);
        let strong = pulse().with_form(0.9).sample([1.5, 0.0, 0.0], 0.5);
        assert!((weak.band - strong.band).abs() < 1.0e-6);
        assert!(strong.strain > weak.strain);
    }
}
