//! Minimal conformal geometric algebra for the sphere query used by the field.
//!
//! A point is encoded as `p + 0.5|p|² e∞ + e0`; a sphere is a point encoding
//! shifted by `-0.5 r² e∞`. The Minkowski inner product gives an inside/outside
//! sign. This is the reusable operation-count path, not the domain body model.

use serde::{Deserialize, Serialize};

/// A minimal 5-D conformal model: `e1, e2, e3, e+, e-`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CgaCompiler {
    /// The null radius used to probe; the compiler is only a sphere query.
    pub probe_radius: f32,
}

impl CgaCompiler {
    /// Encode a point: `p + 0.5|p|² e∞ + e0`.
    pub fn point(point: [f32; 3]) -> [f32; 5] {
        let square = point[0] * point[0] + point[1] * point[1] + point[2] * point[2];
        [
            point[0],
            point[1],
            point[2],
            0.5 * square - 0.5,
            0.5 * square + 0.5,
        ]
    }

    /// Encode a sphere: `P(c) - 0.5 r² e∞`.
    pub fn sphere(centre: [f32; 3], radius: f32) -> [f32; 5] {
        let mut point = Self::point(centre);
        let half = 0.5 * radius * radius;
        point[3] -= half;
        point[4] -= half;
        point
    }

    /// Minkowski inner product of a point and a sphere.
    /// Inside is positive, on the surface zero, outside negative.
    pub fn relation(point: [f32; 5], sphere: [f32; 5]) -> f32 {
        point[0] * sphere[0] + point[1] * sphere[1] + point[2] * sphere[2] + point[3] * sphere[3]
            - point[4] * sphere[4]
    }

    /// Deterministic operation count for one sphere query.
    pub fn cost() -> AlgebraCost {
        AlgebraCost {
            mult: 8,
            add: 8,
            sqrt: 0,
        }
    }
}

/// Operation counts, with `sqrt` weighted as four multiplies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlgebraCost {
    pub mult: u32,
    pub add: u32,
    pub sqrt: u32,
}

impl AlgebraCost {
    pub fn weighted(&self) -> u32 {
        self.mult + self.add / 2 + self.sqrt * 4
    }
}

/// The SDF sphere cost for the same query.
pub fn sdf_sphere_cost() -> AlgebraCost {
    AlgebraCost {
        mult: 3,
        add: 4,
        sqrt: 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inside_and_outside_have_opposite_signs() {
        let sphere = CgaCompiler::sphere([0.0, 0.0, 0.0], 1.0);
        let inside = CgaCompiler::relation(CgaCompiler::point([0.2, 0.3, -0.1]), sphere);
        let outside = CgaCompiler::relation(CgaCompiler::point([1.5, 0.3, -0.1]), sphere);
        assert!(inside > 0.0);
        assert!(outside < 0.0);
    }

    #[test]
    fn surface_is_zero() {
        let sphere = CgaCompiler::sphere([1.0, 2.0, -3.0], 0.75);
        let surface = CgaCompiler::point([1.75, 2.0, -3.0]);
        assert!(CgaCompiler::relation(surface, sphere).abs() < 1.0e-4);
    }
}
