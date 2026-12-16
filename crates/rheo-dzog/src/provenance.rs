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

    /// Evidence rank: 0 is strongest. The join keeps the weaker evidence, so a
    /// contact between observed and inferred material is labelled inferred.
    pub const fn rank(self) -> u8 {
        match self {
            Self::Observed => 0,
            Self::Mirrored => 1,
            Self::Relit => 2,
            Self::Hybrid => 3,
            Self::Inferred => 4,
            Self::Hypothesized => 5,
            Self::Imported => 6,
            Self::NewInstance => 7,
            Self::Unsupported => 8,
            Self::Unknown => 9,
        }
    }

    /// The weaker of two evidence labels. Never upgrades.
    pub const fn join(self, other: Self) -> Self {
        if self.rank() >= other.rank() {
            self
        } else {
            other
        }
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

/// Producer relation: which part of the one order produced a primitive.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProducerRelation {
    /// Measured directly from source evidence.
    ObservedEvidence,
    /// Projected from observed seed contact records.
    SeedContact,
    /// Maximum-entropy inference closure over seed invariants.
    InferredClosure,
    /// Hand-authored parametric grammar/template (never observed).
    TemplateGrammar,
    /// Observer-attached viewport support (HUD/UI).
    ObserverViewport,
    /// Observer-attached camera-local support (held viewmodel/item).
    ObserverHeld,
}

impl ProducerRelation {
    pub fn label(self) -> &'static str {
        match self {
            Self::ObservedEvidence => "observed_evidence",
            Self::SeedContact => "seed_contact",
            Self::InferredClosure => "inferred_closure",
            Self::TemplateGrammar => "template_grammar",
            Self::ObserverViewport => "observer_viewport",
            Self::ObserverHeld => "observer_held",
        }
    }

    /// Template grammar can never claim observed origin.
    pub fn allows_observed(self) -> bool {
        matches!(self, Self::ObservedEvidence | Self::SeedContact)
    }

    pub const fn code(self) -> u8 {
        match self {
            Self::ObservedEvidence => 0,
            Self::SeedContact => 1,
            Self::InferredClosure => 2,
            Self::TemplateGrammar => 3,
            Self::ObserverViewport => 4,
            Self::ObserverHeld => 5,
        }
    }

    pub fn from_code(code: u8) -> Option<Self> {
        Some(match code {
            0 => Self::ObservedEvidence,
            1 => Self::SeedContact,
            2 => Self::InferredClosure,
            3 => Self::TemplateGrammar,
            4 => Self::ObserverViewport,
            5 => Self::ObserverHeld,
            _ => return None,
        })
    }
}

/// Explicit provenance record carried by every renderable primitive/carrier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProvenanceRecord {
    pub origin: Origin,
    pub producer: ProducerRelation,
    pub generation: u32,
}

impl ProvenanceRecord {
    pub const fn new(origin: Origin, producer: ProducerRelation, generation: u32) -> Self {
        Self {
            origin,
            producer,
            generation,
        }
    }

    /// Pure inferred projection from the current inferred closure.
    pub const fn inferred_closure(generation: u32) -> Self {
        Self::new(Origin::Inferred, ProducerRelation::InferredClosure, generation)
    }

    /// Current production grammar templates are explicitly labelled inferred.
    pub const fn template_grammar(generation: u32) -> Self {
        Self::new(Origin::Inferred, ProducerRelation::TemplateGrammar, generation)
    }

    /// Validate that origin and producer relation cannot upgrade each other.
    pub fn validate(&self) -> Result<(), String> {
        if self.origin == Origin::Observed && !self.producer.allows_observed() {
            return Err(format!(
                "provenance: producer {} cannot claim observed origin",
                self.producer.label()
            ));
        }
        if self.producer == ProducerRelation::TemplateGrammar && self.origin == Origin::Observed {
            return Err("provenance: template grammar cannot be observed".into());
        }
        Ok(())
    }
}

/// How the continuum participates in an object/event./// How the continuum participates in an object/event.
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
    fn provenance_join_never_upgrades() {
        assert_eq!(Origin::Observed.join(Origin::Inferred), Origin::Inferred);
        assert_eq!(Origin::Inferred.join(Origin::Observed), Origin::Inferred);
        assert_eq!(Origin::Observed.join(Origin::Observed), Origin::Observed);
        assert_eq!(Origin::Unknown.join(Origin::Observed), Origin::Unknown);
    }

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
    #[test]
    fn provenance_record_blocks_unlawful_origin_producer_pairs() {
        let grammar = ProvenanceRecord::template_grammar(0);
        assert_eq!(grammar.origin, Origin::Inferred);
        assert!(grammar.validate().is_ok());
        let bad = ProvenanceRecord::new(Origin::Observed, ProducerRelation::TemplateGrammar, 0);
        assert!(bad.validate().is_err());
        let bad_closure = ProvenanceRecord::new(Origin::Observed, ProducerRelation::InferredClosure, 0);
        assert!(bad_closure.validate().is_err());
        let observed = ProvenanceRecord::new(Origin::Observed, ProducerRelation::ObservedEvidence, 1);
        assert!(observed.validate().is_ok());
    }
}
