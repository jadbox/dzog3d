//! Provenance and authority rules for the continuum field.
//!
//! Observed/mirrored modes are kinematic: the field may push but not rewrite
//! their trajectory. A carried inferred/new projectile reads its position from
//! the field reduction; an impact/none role leaves position integration with
//! `field_law`.

use serde::{Deserialize, Serialize};

/// Where a value came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    Observed,
    Mirrored,
    Inferred,
    Hypothesized,
    Relit,
    Hybrid,
    Imported,
    NewInstance,
    Unsupported,
    Unknown,
}

impl Origin {
    pub fn writes_evidence(self) -> bool {
        matches!(self, Self::Observed | Self::Mirrored)
    }

    pub fn is_dynamic(self) -> bool {
        matches!(
            self,
            Self::Inferred | Self::Hypothesized | Self::NewInstance
        )
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Observed => "observed",
            Self::Mirrored => "mirrored",
            Self::Inferred => "inferred",
            Self::Hypothesized => "hypothesized",
            Self::Relit => "relit",
            Self::Hybrid => "hybrid",
            Self::Imported => "imported",
            Self::NewInstance => "new_instance",
            Self::Unsupported => "unsupported",
            Self::Unknown => "unknown",
        }
    }
}

/// How the continuum participates in an object/event.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Projectile,
    Impact,
    None,
}

/// One position authority per mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Authority {
    /// Observed trajectory wins; the field cannot overwrite it.
    Kinematic,
    /// The mode reads position/velocity from the continuum reduction.
    FieldReduction,
    /// `field_law` integrates the mode; the continuum carries the wake/burst.
    ModeIntegration,
    /// No mode.
    None,
}

/// The general authority relation, not a game/entity branch.
pub fn authority_for(origin: Origin, role: Role) -> Authority {
    if origin.writes_evidence() {
        return Authority::Kinematic;
    }
    if !origin.is_dynamic() {
        return Authority::None;
    }
    match role {
        Role::Projectile => Authority::FieldReduction,
        Role::Impact | Role::None => Authority::ModeIntegration,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn observed_is_always_kinematic() {
        assert_eq!(
            authority_for(Origin::Observed, Role::Projectile),
            Authority::Kinematic
        );
        assert_eq!(
            authority_for(Origin::Mirrored, Role::Impact),
            Authority::Kinematic
        );
    }

    #[test]
    fn dynamic_projectile_reads_the_reduction() {
        assert_eq!(
            authority_for(Origin::Inferred, Role::Projectile),
            Authority::FieldReduction
        );
        assert_eq!(
            authority_for(Origin::NewInstance, Role::Projectile),
            Authority::FieldReduction
        );
    }

    #[test]
    fn impact_and_none_stay_with_field_law() {
        assert_eq!(
            authority_for(Origin::Inferred, Role::Impact),
            Authority::ModeIntegration
        );
        assert_eq!(
            authority_for(Origin::NewInstance, Role::None),
            Authority::ModeIntegration
        );
    }

    #[test]
    fn unknown_has_no_mode() {
        assert_eq!(
            authority_for(Origin::Unknown, Role::Impact),
            Authority::None
        );
    }
}
