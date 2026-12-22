//! Cl(3,0,1) left/right ideal density element (HM2).
//!
//! Uses the fixed 16-blade `rheo-algebra::pga::Pga3` layout for the Clifford
//! side of the core: one primitive idempotent `ε = (1 + e1)/2`, left/right
//! ideal factors and the product `ρ = ψ_L ε ψ_R`.

use rheo_algebra::pga::{Pga3, PGA_BLADES, P_E1, P_S};

#[derive(Clone, Debug, PartialEq)]
pub struct PgaDensityElement {
    pub left: Pga3,
    pub epsilon: Pga3,
    pub right: Pga3,
    density: Pga3,
}

fn finite(element: &Pga3) -> bool {
    element.blades.iter().all(|value| value.is_finite())
}

fn close(left: &Pga3, right: &Pga3, tolerance: f32) -> bool {
    left.blades
        .iter()
        .zip(right.blades)
        .all(|(a, b)| (a - b).abs() <= tolerance)
}

pub fn pga_primitive_idempotent() -> Pga3 {
    let mut epsilon = Pga3::zero();
    epsilon.blades[P_S] = 0.5;
    epsilon.blades[P_E1] = 0.5;
    epsilon
}

impl PgaDensityElement {
    pub fn new(left: Pga3, epsilon: Pga3, right: Pga3) -> Result<Self, String> {
        if !finite(&left) || !finite(&epsilon) || !finite(&right) {
            return Err("Cl(3,0,1) density factors must be finite".into());
        }
        let square = epsilon.geo_mul(&epsilon);
        if !close(&square, &epsilon, 1.0e-5) {
            return Err("Cl(3,0,1) density epsilon must be idempotent".into());
        }
        let density = left.geo_mul(&epsilon).geo_mul(&right);
        if !finite(&density) {
            return Err("Cl(3,0,1) density product is not finite".into());
        }
        Ok(Self {
            left,
            epsilon,
            right,
            density,
        })
    }

    pub fn density(&self) -> &Pga3 {
        &self.density
    }

    pub fn scalar_part(&self) -> f32 {
        self.density.scalar_part()
    }

    /// Conjugate the density by an even Clifford rotor/versor (Clifford
    /// propagation).
    pub fn conjugate(&self, rotor: &Pga3) -> Result<Pga3, String> {
        if !finite(rotor) {
            return Err("Cl(3,0,1) rotor is not finite".into());
        }
        Ok(rotor.sandwich(&self.density))
    }

    pub fn blade_count(&self) -> usize {
        PGA_BLADES
    }

    /// Grade-k blades of the density element (`k = 0..=4` in the Cl(3,0,1)
    /// layout: scalar, vector, bivector, trivector, pseudoscalar).
    pub fn grade(&self, grade: usize) -> Vec<f32> {
        let ranges: [std::ops::Range<usize>; 5] = [0..1, 1..5, 5..11, 11..15, 15..16];
        ranges
            .get(grade)
            .map(|range| self.density.blades[range.clone()].to_vec())
            .unwrap_or_default()
    }

    /// Observable projective density/current recovered from the Cl(3,0,1)
    /// density element: `(scalar density, grade-1 current blades)`.
    pub fn current(&self) -> Result<(f32, [f32; 4]), String> {
        if !finite(&self.density) {
            return Err("Cl(3,0,1) density is not finite".into());
        }
        let scalar = self.density.blades[P_S];
        let current = [
            self.density.blades[rheo_algebra::pga::P_E0],
            self.density.blades[rheo_algebra::pga::P_E1],
            self.density.blades[rheo_algebra::pga::P_E2],
            self.density.blades[rheo_algebra::pga::P_E3],
        ];
        Ok((scalar, current))
    }

    /// Grade-resolved observables `(scalar, vector_norm, bivector_norm,
    /// trivector_norm, pseudoscalar)` recovered from the density element.
    pub fn observables(&self) -> [f32; 5] {
        let norm = |grade: usize| {
            self.grade(grade)
                .iter()
                .map(|value| value * value)
                .sum::<f32>()
                .sqrt()
        };
        [
            self.density.blades[P_S],
            norm(1),
            norm(2),
            norm(3),
            self.density.blades[15],
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rheo_algebra::pga::P_E0;

    #[test]
    fn primitive_idempotent_and_density_factorization_hold() {
        let epsilon = pga_primitive_idempotent();
        let square = epsilon.geo_mul(&epsilon);
        assert!(close(&square, &epsilon, 1.0e-6));
        let mut left = Pga3::identity();
        left.blades[P_E0] = 0.1;
        let mut right = Pga3::identity();
        right.blades[P_E1] = -0.2;
        let element = PgaDensityElement::new(left, epsilon, right).unwrap();
        let expected = left.geo_mul(&epsilon).geo_mul(&right);
        assert_eq!(element.density(), &expected);
        assert_eq!(element.blade_count(), 16);
    }

    #[test]
    fn non_idempotent_epsilon_is_rejected_and_rotor_is_finite() {
        let left = Pga3::identity();
        let right = Pga3::identity();
        let bad = Pga3::scalar(2.0);
        assert!(PgaDensityElement::new(left, bad, right).is_err());
        let element = PgaDensityElement::new(left, pga_primitive_idempotent(), right).unwrap();
        let rotor = Pga3::rotor([0.0, 0.0, 1.0], 0.4).unwrap();
        let conjugated = element.conjugate(&rotor).unwrap();
        assert!(conjugated.blades.iter().all(|value| value.is_finite()));
    }

    #[test]
    fn clifford_density_recovers_observables_and_left_right_interference_is_not_a_mixture() {
        use rheo_algebra::pga::P_E0;
        let epsilon = pga_primitive_idempotent();
        let mut left_a = Pga3::identity();
        left_a.blades[P_E0] = 0.3;
        let mut left_b = Pga3::identity();
        left_b.blades[P_E1] = 0.4;
        let mut right_a = Pga3::identity();
        right_a.blades[rheo_algebra::pga::P_E2] = 0.2;
        let mut right_b = Pga3::identity();
        right_b.blades[rheo_algebra::pga::P_E3] = -0.25;
        let a = PgaDensityElement::new(left_a, epsilon, right_a).unwrap();
        let b = PgaDensityElement::new(left_b, epsilon, right_b).unwrap();
        // Coherent superposition in the left/right ideals:
        // (L_a + L_b) epsilon (R_a + R_b). The cross terms are the interference
        // that a positive mixture L_a epsilon R_a + L_b epsilon R_b drops.
        let coherent = PgaDensityElement::new(
            Pga3 {
                blades: std::array::from_fn(|i| left_a.blades[i] + left_b.blades[i]),
            },
            epsilon,
            Pga3 {
                blades: std::array::from_fn(|i| right_a.blades[i] + right_b.blades[i]),
            },
        )
        .unwrap();
        let mixture = Pga3 {
            blades: std::array::from_fn(|i| a.density().blades[i] + b.density().blades[i]),
        };
        let cross = coherent.density().blades.iter().zip(mixture.blades.iter())
            .any(|(c, m)| (c - m).abs() > 1.0e-4);
        assert!(cross, "coherent left/right density must differ from mixture");
        let (density, current) = coherent.current().unwrap();
        assert!(density.is_finite());
        assert!(current.iter().any(|value| value.abs() > 1.0e-4));
        let observables = coherent.observables();
        assert!(observables.iter().all(|value| value.is_finite()));
        assert!(observables[2] > 0.0 || observables[1] > 0.0);
    }
}
