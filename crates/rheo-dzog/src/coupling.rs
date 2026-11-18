//! Mode-coupling record (`docs/dzogplan.md` §4.4).
//!
//! A mode may couple to the continuum as a source, a moving boundary, a probe,
//! or a dynamic carrier. The coupling is data: the kernel never branches on a
//! mode type. `position_authority` decides whether a dynamic mode reads its
//! position from the field or integrates it with `field_law`.

use serde::{Deserialize, Serialize};

use crate::provenance::{Authority, Origin};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CouplingRole {
    /// Injects an impulse or oscillation.
    Source,
    /// A moving hull/wall the field sees.
    Boundary,
    /// A virtual pressure/audio sample.
    Probe,
    /// A carried or driven mode.
    Dynamic,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ContinuumCoupling {
    pub mode_id: u32,
    pub role: CouplingRole,
    pub position_authority: Authority,
    pub radius: f32,
    pub strength: f32,
    pub provenance: Origin,
}

impl ContinuumCoupling {
    /// One authority per mode and no field-driven observed mode.
    pub fn validate(&self) -> Result<(), String> {
        if !self.radius.is_finite() || self.radius <= 0.0 {
            return Err("coupling radius must be positive and finite".into());
        }
        if !self.strength.is_finite() || self.strength < 0.0 {
            return Err("coupling strength must be finite and non-negative".into());
        }
        if self.role != CouplingRole::Dynamic {
            if self.position_authority != Authority::None {
                return Err(format!(
                    "mode {} is not dynamic but has a position authority",
                    self.mode_id
                ));
            }
            return Ok(());
        }
        if self.provenance.writes_evidence() {
            if self.position_authority != Authority::Kinematic {
                return Err(format!(
                    "observed mode {} must stay kinematic",
                    self.mode_id
                ));
            }
        } else if self.provenance.is_dynamic() {
            if !matches!(
                self.position_authority,
                Authority::FieldReduction | Authority::ModeIntegration
            ) {
                return Err(format!(
                    "dynamic mode {} needs field reduction or mode integration",
                    self.mode_id
                ));
            }
        } else if self.position_authority != Authority::None {
            return Err(format!(
                "mode {} has no dynamic provenance and cannot carry a position",
                self.mode_id
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn coupling(role: CouplingRole, authority: Authority, provenance: Origin) -> ContinuumCoupling {
        ContinuumCoupling {
            mode_id: 7,
            role,
            position_authority: authority,
            radius: 0.5,
            strength: 1.0,
            provenance,
        }
    }

    #[test]
    fn observed_dynamic_mode_stays_kinematic() {
        let c = coupling(
            CouplingRole::Dynamic,
            Authority::Kinematic,
            Origin::Observed,
        );
        c.validate().unwrap();
    }

    #[test]
    fn inferred_dynamic_mode_reads_the_reduction_or_integrates() {
        for authority in [Authority::FieldReduction, Authority::ModeIntegration] {
            coupling(CouplingRole::Dynamic, authority, Origin::Inferred)
                .validate()
                .unwrap();
        }
        let bad = coupling(
            CouplingRole::Dynamic,
            Authority::Kinematic,
            Origin::Inferred,
        );
        assert!(bad.validate().is_err());
    }

    #[test]
    fn non_dynamic_roles_have_no_position_authority() {
        for role in [
            CouplingRole::Source,
            CouplingRole::Boundary,
            CouplingRole::Probe,
        ] {
            coupling(role, Authority::None, Origin::Observed)
                .validate()
                .unwrap();
            assert!(
                coupling(role, Authority::Kinematic, Origin::Observed)
                    .validate()
                    .is_err()
            );
        }
    }

    #[test]
    fn invalid_radius_or_strength_is_refused() {
        let mut c = coupling(CouplingRole::Source, Authority::None, Origin::Observed);
        c.radius = 0.0;
        assert!(c.validate().is_err());
        c.radius = 0.5;
        c.strength = -1.0;
        assert!(c.validate().is_err());
    }

    #[test]
    fn coupling_roundtrips_through_json() {
        let c = coupling(
            CouplingRole::Dynamic,
            Authority::FieldReduction,
            Origin::Inferred,
        );
        let json = serde_json::to_string(&c).unwrap();
        let back: ContinuumCoupling = serde_json::from_str(&json).unwrap();
        assert_eq!(back, c);
    }
}
