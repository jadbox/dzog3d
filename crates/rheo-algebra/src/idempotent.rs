//! Idempotent/projector checks for the algebra layer.
//!
//! A primitive idempotent `ε² = ε` is Hiley's algebraic marker of a stable
//! distinction/process. This module keeps only the reusable predicate; field
//! core-coherence semantics stay in the Dzog project (`../dzog3d`).

use crate::cl4::Cl4_0;
use crate::pga::Pga3;

/// A geometric element that can be tested for idempotence.
pub trait Idempotent {
    /// True when `self² ≈ self` within `eps`.
    fn is_idempotent(&self, eps: f32) -> bool;
}

impl Idempotent for Cl4_0 {
    fn is_idempotent(&self, eps: f32) -> bool {
        let square = self.geo_mul(self);
        (*self - square).norm() <= eps.max(0.0)
    }
}

impl Idempotent for Pga3 {
    fn is_idempotent(&self, eps: f32) -> bool {
        let square = self.geo_mul(self);
        (*self - square).norm() <= eps.max(0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl4::{B_E1, B_S};
    use crate::pga::{P_E1, P_S};

    #[test]
    fn primitive_projector_is_idempotent() {
        let mut blades = [0.0; 16];
        blades[B_S] = 0.5;
        blades[B_E1] = 0.5;
        let projector = Cl4_0 { blades };
        assert!(projector.is_idempotent(1.0e-5));
    }

    #[test]
    fn non_idempotent_is_rejected() {
        let projector = Cl4_0::basis(B_E1, 1.0);
        assert!(!projector.is_idempotent(1.0e-5));
    }

    #[test]
    fn pga_projector_is_idempotent() {
        let projector = Pga3::basis(P_S, 0.5) + Pga3::basis(P_E1, 0.5);
        assert!(projector.is_idempotent(1.0e-5));
    }
}
