//! `rheo.event/1`: a groupoid of distinctions and transitions.
//!
//! The producer emits relations between local processes, not game labels.
//! `Contact`, `Impulse`, `Fracture`, `Light`, `Portal`, `Spawn`, and `Phase`
//! are the reusable transition grammar.

use serde::{Deserialize, Serialize};

use crate::provenance::Origin;

pub const SCHEMA: &str = "rheo.event/1";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Process {
    pub id: u32,
    pub region: [f32; 3],
    pub material: String,
    pub provenance: Origin,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransitionRelation {
    Contact,
    Impulse,
    /// A permanent indentation: plastic strain without support removal.
    Dent,
    /// A shell separation: a thin section's damage, not a bulk fracture.
    Tear,
    Fracture,
    Light,
    Portal,
    Spawn,
    Phase,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Transition {
    pub id: u32,
    pub source: u32,
    pub target: u32,
    pub relation: TransitionRelation,
    pub time: f32,
    pub support: String,
    pub provenance: Origin,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EventGroupoid {
    pub schema: String,
    pub processes: Vec<Process>,
    pub transitions: Vec<Transition>,
}

/// A composed path, not a new stored transition.
#[derive(Clone, Debug, PartialEq)]
pub struct Composition {
    pub source: u32,
    pub target: u32,
    pub relations: Vec<TransitionRelation>,
    pub duration: f32,
}

impl EventGroupoid {
    pub fn new(processes: Vec<Process>, transitions: Vec<Transition>) -> Result<Self, String> {
        let groupoid = Self {
            schema: SCHEMA.into(),
            processes,
            transitions,
        };
        groupoid.validate()?;
        Ok(groupoid)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.schema != SCHEMA {
            return Err(format!("schema {:?} is not {SCHEMA}", self.schema));
        }
        if self.processes.is_empty() {
            return Err("event groupoid has no processes".into());
        }
        for (index, process) in self.processes.iter().enumerate() {
            if self.processes[..index]
                .iter()
                .any(|other| other.id == process.id)
            {
                return Err(format!("duplicate process id {}", process.id));
            }
            if !process.region.iter().all(|v| v.is_finite()) || process.material.is_empty() {
                return Err(format!(
                    "process {} has invalid region/material",
                    process.id
                ));
            }
        }
        for (index, transition) in self.transitions.iter().enumerate() {
            if self.transitions[..index]
                .iter()
                .any(|other| other.id == transition.id)
            {
                return Err(format!("duplicate transition id {}", transition.id));
            }
            if !self.processes.iter().any(|p| p.id == transition.source)
                || !self.processes.iter().any(|p| p.id == transition.target)
            {
                return Err(format!(
                    "transition {} names an unknown process",
                    transition.id
                ));
            }
            if !transition.time.is_finite() || transition.support.is_empty() {
                return Err(format!(
                    "transition {} has invalid time/support",
                    transition.id
                ));
            }
        }
        Ok(())
    }

    pub fn transition(&self, id: u32) -> Option<&Transition> {
        self.transitions.iter().find(|t| t.id == id)
    }

    /// Compose a sequence of transition ids when endpoints chain.
    pub fn compose(&self, path: &[u32]) -> Result<Composition, String> {
        let Some(first) = path.first() else {
            return Err("empty path".into());
        };
        let mut current = self
            .transition(*first)
            .ok_or_else(|| format!("unknown transition {first}"))?;
        let mut relations = vec![current.relation];
        let mut duration = current.time;
        for id in &path[1..] {
            let next = self
                .transition(*id)
                .ok_or_else(|| format!("unknown transition {id}"))?;
            if current.target != next.source {
                return Err(format!(
                    "transition {} ends at {}, transition {id} starts at {}",
                    current.id, current.target, next.source
                ));
            }
            relations.push(next.relation);
            duration += next.time;
            current = next;
        }
        Ok(Composition {
            source: self
                .transition(*first)
                .expect("first transition exists")
                .source,
            target: current.target,
            relations,
            duration,
        })
    }

    /// The provenance of one process after composing `path`.
    ///
    /// A relation may lower a process's provenance but never raise it. A
    /// material that fractures under an inferred impulse is `Inferred`
    /// afterwards, however the failure was observed; an `Observed` transition
    /// adds no evidence to the target's origin. `Stale` and `Unknown` are
    /// residency labels on the frame, not origins, so an evicted section keeps
    /// its origin and is labelled `Stale` by the active set.
    pub fn outcome(&self, process: u32, path: &[u32]) -> Result<Origin, String> {
        let mut origin = self
            .processes
            .iter()
            .find(|value| value.id == process)
            .ok_or_else(|| format!("unknown process {process}"))?
            .provenance;
        for id in path {
            let transition = self
                .transition(*id)
                .ok_or_else(|| format!("unknown transition {id}"))?;
            if transition.target == process && !transition.provenance.writes_evidence() {
                origin = transition.provenance;
            }
        }
        Ok(origin)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn groupoid() -> EventGroupoid {
        let process = |id, material: &str| Process {
            id,
            region: [id as f32, 0.0, 0.0],
            material: material.into(),
            provenance: Origin::Observed,
        };
        EventGroupoid::new(
            vec![process(0, "hand"), process(1, "wall"), process(2, "air")],
            vec![
                Transition {
                    id: 10,
                    source: 0,
                    target: 1,
                    relation: TransitionRelation::Contact,
                    time: 0.1,
                    support: "observed:contact".into(),
                    provenance: Origin::Observed,
                },
                Transition {
                    id: 11,
                    source: 1,
                    target: 2,
                    relation: TransitionRelation::Light,
                    time: 0.2,
                    support: "observed:flash".into(),
                    provenance: Origin::Observed,
                },
                Transition {
                    id: 12,
                    source: 2,
                    target: 0,
                    relation: TransitionRelation::Fracture,
                    time: 0.3,
                    support: "inferred:fracture".into(),
                    provenance: Origin::Inferred,
                },
            ],
        )
        .unwrap()
    }

    #[test]
    fn path_composes_without_a_game_label() {
        let g = groupoid();
        let composition = g.compose(&[10, 11, 12]).unwrap();
        assert_eq!(composition.source, 0);
        assert_eq!(composition.target, 0);
        assert_eq!(
            composition.relations,
            vec![
                TransitionRelation::Contact,
                TransitionRelation::Light,
                TransitionRelation::Fracture
            ]
        );
    }

    #[test]
    fn broken_chain_is_refused() {
        let g = groupoid();
        assert!(g.compose(&[10, 12]).is_err());
    }

    #[test]
    fn unknown_process_is_refused() {
        let result = EventGroupoid::new(
            vec![Process {
                id: 0,
                region: [0.0; 3],
                material: "air".into(),
                provenance: Origin::Observed,
            }],
            vec![Transition {
                id: 1,
                source: 0,
                target: 9,
                relation: TransitionRelation::Spawn,
                time: 0.0,
                support: "observed".into(),
                provenance: Origin::Observed,
            }],
        );
        assert!(result.is_err());
    }
}

#[cfg(test)]
mod material_process_tests {
    use super::*;

    fn impact_groupoid() -> EventGroupoid {
        let process = |id, material: &str, provenance| Process {
            id,
            region: [id as f32, 0.0, 0.0],
            material: material.into(),
            provenance,
        };
        EventGroupoid::new(
            vec![
                process(0, "arrow", Origin::Observed),
                process(1, "brick", Origin::Observed),
                process(2, "debris", Origin::NewInstance),
                process(3, "room", Origin::Observed),
            ],
            vec![
                Transition {
                    id: 10,
                    source: 0,
                    target: 1,
                    relation: TransitionRelation::Contact,
                    time: 0.004,
                    support: "observed:contact".into(),
                    provenance: Origin::Observed,
                },
                Transition {
                    id: 11,
                    source: 1,
                    target: 1,
                    relation: TransitionRelation::Fracture,
                    time: 0.002,
                    support: "inferred:fracture".into(),
                    provenance: Origin::Inferred,
                },
                Transition {
                    id: 12,
                    source: 1,
                    target: 2,
                    relation: TransitionRelation::Spawn,
                    time: 0.001,
                    support: "inferred:debris".into(),
                    provenance: Origin::NewInstance,
                },
                Transition {
                    id: 13,
                    source: 1,
                    target: 3,
                    relation: TransitionRelation::Light,
                    time: 0.001,
                    support: "observed:flash".into(),
                    provenance: Origin::Observed,
                },
            ],
        )
        .unwrap()
    }

    #[test]
    fn the_failed_material_is_inferred_and_never_upgraded() {
        let g = impact_groupoid();
        // Contact -> fracture -> spawn composes on one path.
        let path = [10, 11, 12];
        let composition = g.compose(&path).unwrap();
        assert_eq!(
            composition.relations,
            vec![
                TransitionRelation::Contact,
                TransitionRelation::Fracture,
                TransitionRelation::Spawn
            ]
        );
        assert_eq!(g.outcome(1, &[10, 11]).unwrap(), Origin::Inferred);
        // A later observed flash does not rewrite the failed material.
        assert_eq!(g.outcome(1, &[10, 11, 13]).unwrap(), Origin::Inferred);
        assert_eq!(g.outcome(0, &path).unwrap(), Origin::Observed);
        assert_eq!(g.outcome(2, &path).unwrap(), Origin::NewInstance);
    }

    #[test]
    fn each_material_projection_has_its_own_relation() {
        // Brick fracture, wood dent, cloth tear: three relations of one
        // material process, no game label.
        for relation in [
            TransitionRelation::Fracture,
            TransitionRelation::Dent,
            TransitionRelation::Tear,
        ] {
            let json = serde_json::to_string(&relation).unwrap();
            assert_eq!(
                serde_json::from_str::<TransitionRelation>(&json).unwrap(),
                relation
            );
        }
        let unknown = serde_json::from_str::<TransitionRelation>("\"shatter\"");
        assert!(unknown.is_err(), "an unknown relation must be refused");
    }

    #[test]
    fn composition_does_not_depend_on_storage_order() {
        let g = impact_groupoid();
        let mut reversed = g.clone();
        reversed.processes.reverse();
        reversed.transitions.reverse();
        reversed.validate().unwrap();
        let a = g.compose(&[10, 11, 12]).unwrap();
        let b = reversed.compose(&[10, 11, 12]).unwrap();
        assert_eq!(a, b);
        assert_eq!(
            g.outcome(1, &[10, 11]).unwrap(),
            reversed.outcome(1, &[10, 11]).unwrap()
        );
    }
}
