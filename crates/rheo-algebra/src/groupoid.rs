//! Generic finite groupoid algebra bookkeeping.
//!
//! Events are arrows between local objects; composition is defined only when
//! the target of the first matches the source of the second. This is the
//! reusable algebra layer; `rheo.event/1` owns the field/event schema.

use serde::{Deserialize, Serialize};

/// Stable object identifier.
pub type ObjectId = u32;

/// One directed transition in a groupoid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Arrow {
    pub id: u32,
    pub source: ObjectId,
    pub target: ObjectId,
}

/// A groupoid with a finite object/arrow set.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FiniteGroupoid {
    objects: Vec<ObjectId>,
    arrows: Vec<Arrow>,
}

impl FiniteGroupoid {
    /// Build and validate endpoints and composition closure.
    pub fn new(objects: Vec<ObjectId>, mut arrows: Vec<Arrow>) -> Result<Self, String> {
        if objects.is_empty() {
            return Err("groupoid has no objects".into());
        }
        arrows.sort_by_key(|arrow| arrow.id);
        for (index, arrow) in arrows.iter().enumerate() {
            if !objects.contains(&arrow.source) || !objects.contains(&arrow.target) {
                return Err(format!("arrow {} names an unknown object", arrow.id));
            }
            if arrows[..index].iter().any(|other| other.id == arrow.id) {
                return Err(format!("duplicate arrow id {}", arrow.id));
            }
        }
        for a in &arrows {
            for b in &arrows {
                if a.target != b.source {
                    continue;
                }
                if !arrows
                    .iter()
                    .any(|c| c.source == a.source && c.target == b.target)
                {
                    return Err(format!("composition {} then {} is not closed", a.id, b.id));
                }
            }
        }
        Ok(Self { objects, arrows })
    }

    pub fn objects(&self) -> &[ObjectId] {
        &self.objects
    }

    pub fn arrows(&self) -> &[Arrow] {
        &self.arrows
    }

    pub fn arrow(&self, id: u32) -> Option<&Arrow> {
        self.arrows.iter().find(|arrow| arrow.id == id)
    }

    pub fn identity(&self, object: ObjectId) -> Option<Arrow> {
        self.arrows
            .iter()
            .copied()
            .find(|arrow| arrow.source == object && arrow.target == object)
    }

    pub fn compose(&self, first: Arrow, second: Arrow) -> Option<Arrow> {
        if first.target != second.source {
            return None;
        }
        self.arrows
            .iter()
            .copied()
            .find(|candidate| candidate.source == first.source && candidate.target == second.target)
    }

    pub fn compose_path(&self, path: &[Arrow]) -> Option<Arrow> {
        let mut iter = path.iter().copied();
        let mut current = iter.next()?;
        for next in iter {
            current = self.compose(current, next)?;
        }
        Some(current)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn triangle() -> FiniteGroupoid {
        FiniteGroupoid::new(
            vec![0, 1, 2],
            vec![
                Arrow {
                    id: 0,
                    source: 0,
                    target: 0,
                },
                Arrow {
                    id: 1,
                    source: 1,
                    target: 1,
                },
                Arrow {
                    id: 2,
                    source: 2,
                    target: 2,
                },
                Arrow {
                    id: 3,
                    source: 0,
                    target: 1,
                },
                Arrow {
                    id: 4,
                    source: 1,
                    target: 2,
                },
                Arrow {
                    id: 5,
                    source: 0,
                    target: 2,
                },
            ],
        )
        .unwrap()
    }

    #[test]
    fn composition_requires_matching_endpoints() {
        let g = triangle();
        let a = *g.arrow(3).unwrap();
        let b = *g.arrow(4).unwrap();
        assert_eq!(g.compose(a, b).unwrap().id, 5);
        assert!(g.compose(b, a).is_none());
    }

    #[test]
    fn path_composes() {
        let g = triangle();
        let path = [*g.arrow(3).unwrap(), *g.arrow(4).unwrap()];
        assert_eq!(g.compose_path(&path).unwrap().id, 5);
    }

    #[test]
    fn missing_composite_is_refused() {
        let result = FiniteGroupoid::new(
            vec![0, 1, 2],
            vec![
                Arrow {
                    id: 0,
                    source: 0,
                    target: 1,
                },
                Arrow {
                    id: 1,
                    source: 1,
                    target: 2,
                },
            ],
        );
        assert!(result.is_err());
    }
}
