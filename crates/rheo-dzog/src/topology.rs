//! Room/portal structural complex for T3.4.
//!
//! Rooms are vertices; traversable portals above the aperture threshold are
//! edges. The complex calls `rheo-algebra::hodge` for Betti numbers and provides
//! a deterministic topology hash. Topology only invalidates transport; it makes
//! no RT60 or acoustic claim by itself.

use std::collections::{BTreeMap, VecDeque};

use rheo_algebra::hodge::ChainComplex;
use serde::{Deserialize, Serialize};

use crate::provenance::Origin;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Room {
    pub id: u32,
    pub volume: f32,
    pub provenance: Origin,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Portal {
    pub id: u32,
    pub a: u32,
    pub b: u32,
    /// Aperture in square world units.
    pub aperture: f32,
    pub traversable: bool,
    pub provenance: Origin,
}

/// Deterministic topology summary used to invalidate transport.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TopologySignature {
    pub betti: Vec<usize>,
    pub portals: usize,
    pub hash: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RoomPortalComplex {
    pub rooms: Vec<Room>,
    pub portals: Vec<Portal>,
    /// Portals below this aperture are treated as dents, not topology changes.
    pub aperture_threshold: f32,
}

impl RoomPortalComplex {
    pub fn new(
        rooms: Vec<Room>,
        portals: Vec<Portal>,
        aperture_threshold: f32,
    ) -> Result<Self, String> {
        if rooms.is_empty() {
            return Err("room/portal complex needs at least one room".into());
        }
        if !aperture_threshold.is_finite() || aperture_threshold < 0.0 {
            return Err("aperture threshold must be finite and non-negative".into());
        }
        for (index, room) in rooms.iter().enumerate() {
            if !room.volume.is_finite() || room.volume <= 0.0 {
                return Err(format!("room {} volume is invalid", room.id));
            }
            if rooms[..index].iter().any(|other| other.id == room.id) {
                return Err(format!("duplicate room id {}", room.id));
            }
        }
        for (index, portal) in portals.iter().enumerate() {
            if !portal.aperture.is_finite() || portal.aperture < 0.0 {
                return Err(format!("portal {} aperture is invalid", portal.id));
            }
            if !rooms.iter().any(|room| room.id == portal.a)
                || !rooms.iter().any(|room| room.id == portal.b)
            {
                return Err(format!("portal {} names an unknown room", portal.id));
            }
            if portals[..index].iter().any(|other| other.id == portal.id) {
                return Err(format!("duplicate portal id {}", portal.id));
            }
        }
        Ok(Self {
            rooms,
            portals,
            aperture_threshold,
        })
    }

    /// Traversable portals that count as topology, in stable order.
    pub fn active_portals(&self) -> Vec<&Portal> {
        let mut active: Vec<&Portal> = self
            .portals
            .iter()
            .filter(|portal| portal.traversable && portal.aperture >= self.aperture_threshold)
            .collect();
        active.sort_unstable_by_key(|portal| portal.id);
        active
    }

    /// Build the `hodge` chain complex: rooms as vertices, active portals as edges.
    pub fn complex(&self) -> Result<ChainComplex, String> {
        let index: BTreeMap<u32, usize> = self
            .rooms
            .iter()
            .enumerate()
            .map(|(position, room)| (room.id, position))
            .collect();
        let edges: Vec<(usize, usize)> = self
            .active_portals()
            .iter()
            .map(|portal| {
                let a = index[&portal.a];
                let b = index[&portal.b];
                (a, b)
            })
            .collect();
        let complex = ChainComplex::from_edges(self.rooms.len(), &edges)?;
        complex.validate()?;
        Ok(complex)
    }

    pub fn betti(&self) -> Result<Vec<usize>, String> {
        Ok(self.complex()?.betti_numbers())
    }

    /// Deterministic hash over room ids, active portal connectivity, and Betti.
    pub fn signature(&self) -> Result<TopologySignature, String> {
        let complex = self.complex()?;
        let betti = complex.betti_numbers();
        let active = self.active_portals();
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        let mut eat = |value: u64| {
            hash ^= value;
            hash = hash.wrapping_mul(0x100_0000_01b3);
        };
        eat(self.rooms.len() as u64);
        let mut room_ids: Vec<u32> = self.rooms.iter().map(|room| room.id).collect();
        room_ids.sort_unstable();
        for id in room_ids {
            eat(u64::from(id));
        }
        eat(active.len() as u64);
        for portal in &active {
            let (a, b) = if portal.a <= portal.b {
                (portal.a, portal.b)
            } else {
                (portal.b, portal.a)
            };
            eat(u64::from(a));
            eat(u64::from(b));
        }
        for value in &betti {
            eat(*value as u64);
        }
        Ok(TopologySignature {
            betti,
            portals: active.len(),
            hash,
        })
    }

    pub fn topology_hash(&self) -> Result<u64, String> {
        Ok(self.signature()?.hash)
    }

    /// True when `previous` no longer describes this complex's topology.
    pub fn invalidates(&self, previous: &TopologySignature) -> Result<bool, String> {
        Ok(self.signature()?.hash != previous.hash)
    }
}

/// One persistent Betti bar over the portal-aperture filtration.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BettiBar {
    pub dimension: u8,
    pub birth: f32,
    pub death: Option<f32>,
}

/// Windowed Betti stability: true when the last `window` observations agree.
#[derive(Clone, Debug, PartialEq)]
pub struct BettiStability {
    window: usize,
    recent: VecDeque<Vec<usize>>,
}

impl BettiStability {
    pub fn new(window: usize) -> Result<Self, String> {
        if window == 0 {
            return Err("Betti stability window must be non-zero".into());
        }
        Ok(Self {
            window,
            recent: VecDeque::new(),
        })
    }

    pub fn observe(&mut self, betti: &[usize]) -> bool {
        if self.recent.len() == self.window {
            self.recent.pop_front();
        }
        self.recent.push_back(betti.to_vec());
        self.stable()
    }

    pub fn stable(&self) -> bool {
        self.recent.len() == self.window
            && self
                .recent
                .iter()
                .all(|value| value == self.recent.front().expect("non-empty"))
    }

    pub fn reset(&mut self) {
        self.recent.clear();
    }
}

impl RoomPortalComplex {
    /// Fundamental-cycle basis of the harmonic 1-forms (graph cycle space).
    ///
    /// Each vector has one entry per active portal edge; `boundary(1) * v = 0`.
    pub fn harmonic_basis(&self) -> Result<Vec<Vec<f32>>, String> {
        let complex = self.complex()?;
        let index: BTreeMap<u32, usize> = self
            .rooms
            .iter()
            .enumerate()
            .map(|(position, room)| (room.id, position))
            .collect();
        let edges: Vec<(usize, usize)> = self
            .active_portals()
            .iter()
            .map(|portal| (index[&portal.a], index[&portal.b]))
            .collect();
        let n = self.rooms.len();
        let mut parent: Vec<usize> = (0..n).collect();
        let find = |parent: &mut Vec<usize>, mut node: usize| {
            while parent[node] != node {
                parent[node] = parent[parent[node]];
                node = parent[node];
            }
            node
        };
        let mut tree: Vec<Vec<(usize, usize)>> = vec![Vec::new(); n];
        let mut basis = Vec::new();
        for (edge_index, &(a, b)) in edges.iter().enumerate() {
            let root_a = find(&mut parent, a);
            let root_b = find(&mut parent, b);
            if root_a == root_b {
                let mut previous: Vec<Option<(usize, usize, f32)>> = vec![None; n];
                previous[a] = Some((a, usize::MAX, 1.0));
                let mut queue = VecDeque::from([a]);
                while let Some(node) = queue.pop_front() {
                    if node == b {
                        break;
                    }
                    for &(next, edge) in &tree[node] {
                        if previous[next].is_none() {
                            let sign = if edges[edge] == (node, next) {
                                1.0
                            } else {
                                -1.0
                            };
                            previous[next] = Some((node, edge, sign));
                            queue.push_back(next);
                        }
                    }
                }
                let mut vector = vec![0.0f32; edges.len()];
                vector[edge_index] = 1.0;
                let mut node = b;
                while node != a {
                    let (prev, edge, sign) =
                        previous[node].ok_or_else(|| "cycle path is disconnected".to_string())?;
                    vector[edge] -= sign;
                    node = prev;
                }
                basis.push(vector);
            } else {
                parent[root_a] = root_b;
                tree[a].push((b, edge_index));
                tree[b].push((a, edge_index));
            }
        }
        let boundary = complex
            .boundary(1)
            .ok_or_else(|| "complex has no edge boundary".to_string())?;
        for vector in &basis {
            let mut out = vec![0.0f64; n];
            let x: Vec<f64> = vector.iter().map(|value| *value as f64).collect();
            boundary.matvec(&x, &mut out)?;
            if out.iter().any(|value| value.abs() > 1.0e-9) {
                return Err("harmonic basis vector is not closed".into());
            }
        }
        Ok(basis)
    }

    /// Persistent H0/H1 bars over ascending portal aperture.
    pub fn persistent_homology(&self) -> Result<Vec<BettiBar>, String> {
        let index: BTreeMap<u32, usize> = self
            .rooms
            .iter()
            .enumerate()
            .map(|(position, room)| (room.id, position))
            .collect();
        let mut portals = self.active_portals();
        portals.sort_by(|a, b| {
            a.aperture
                .total_cmp(&b.aperture)
                .then_with(|| a.id.cmp(&b.id))
        });
        let n = self.rooms.len();
        let mut parent: Vec<usize> = (0..n).collect();
        let find = |parent: &mut Vec<usize>, mut node: usize| {
            while parent[node] != node {
                parent[node] = parent[parent[node]];
                node = parent[node];
            }
            node
        };
        let mut bars = Vec::new();
        let mut components = n;
        for portal in portals {
            let a = index[&portal.a];
            let b = index[&portal.b];
            let root_a = find(&mut parent, a);
            let root_b = find(&mut parent, b);
            if root_a == root_b {
                bars.push(BettiBar {
                    dimension: 1,
                    birth: portal.aperture,
                    death: None,
                });
            } else {
                parent[root_a] = root_b;
                components -= 1;
                bars.push(BettiBar {
                    dimension: 0,
                    birth: 0.0,
                    death: Some(portal.aperture),
                });
            }
        }
        for _ in 0..components {
            bars.push(BettiBar {
                dimension: 0,
                birth: 0.0,
                death: None,
            });
        }
        bars.sort_by(|a, b| {
            a.dimension
                .cmp(&b.dimension)
                .then_with(|| a.birth.total_cmp(&b.birth))
                .then_with(|| {
                    a.death
                        .unwrap_or(f32::INFINITY)
                        .total_cmp(&b.death.unwrap_or(f32::INFINITY))
                })
        });
        Ok(bars)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room(id: u32) -> Room {
        Room {
            id,
            volume: 100.0,
            provenance: Origin::Observed,
        }
    }

    fn portal(id: u32, a: u32, b: u32, aperture: f32) -> Portal {
        Portal {
            id,
            a,
            b,
            aperture,
            traversable: true,
            provenance: Origin::Observed,
        }
    }

    #[test]
    fn disconnected_rooms_have_two_components() {
        let complex = RoomPortalComplex::new(vec![room(0), room(1)], vec![], 0.1).unwrap();
        assert_eq!(complex.betti().unwrap(), vec![2, 0]);
    }

    #[test]
    fn portal_connects_rooms_and_changes_the_hash() {
        let open = RoomPortalComplex::new(vec![room(0), room(1)], vec![portal(10, 0, 1, 2.0)], 0.1)
            .unwrap();
        assert_eq!(open.betti().unwrap(), vec![1, 0]);
        let closed = RoomPortalComplex::new(vec![room(0), room(1)], vec![], 0.1).unwrap();
        assert_ne!(
            open.topology_hash().unwrap(),
            closed.topology_hash().unwrap()
        );
    }

    #[test]
    fn small_dent_does_not_change_topology() {
        let dent =
            RoomPortalComplex::new(vec![room(0), room(1)], vec![portal(10, 0, 1, 0.01)], 0.1)
                .unwrap();
        let plain = RoomPortalComplex::new(vec![room(0), room(1)], vec![], 0.1).unwrap();
        assert_eq!(dent.betti().unwrap(), plain.betti().unwrap());
        assert_eq!(
            dent.topology_hash().unwrap(),
            plain.topology_hash().unwrap()
        );
    }

    #[test]
    fn portal_cycle_raises_betti_one() {
        let triangle = RoomPortalComplex::new(
            vec![room(0), room(1), room(2)],
            vec![
                portal(10, 0, 1, 2.0),
                portal(11, 1, 2, 2.0),
                portal(12, 2, 0, 2.0),
            ],
            0.1,
        )
        .unwrap();
        assert_eq!(triangle.betti().unwrap(), vec![1, 1]);
    }

    #[test]
    fn aperture_above_threshold_does_not_change_topology() {
        let small =
            RoomPortalComplex::new(vec![room(0), room(1)], vec![portal(10, 0, 1, 1.0)], 0.1)
                .unwrap();
        let large =
            RoomPortalComplex::new(vec![room(0), room(1)], vec![portal(10, 0, 1, 9.0)], 0.1)
                .unwrap();
        assert_eq!(
            small.topology_hash().unwrap(),
            large.topology_hash().unwrap()
        );
    }

    #[test]
    fn close_portal_invalidates_the_signature() {
        let open = RoomPortalComplex::new(vec![room(0), room(1)], vec![portal(10, 0, 1, 2.0)], 0.1)
            .unwrap();
        let signature = open.signature().unwrap();
        let mut closed = open.clone();
        closed.portals[0].traversable = false;
        assert!(closed.invalidates(&signature).unwrap());
    }

    #[test]
    fn harmonic_basis_has_betti_one_dimension() {
        let triangle = RoomPortalComplex::new(
            vec![room(0), room(1), room(2)],
            vec![
                portal(10, 0, 1, 1.0),
                portal(11, 1, 2, 2.0),
                portal(12, 2, 0, 3.0),
            ],
            0.1,
        )
        .unwrap();
        let basis = triangle.harmonic_basis().unwrap();
        assert_eq!(basis.len(), triangle.betti().unwrap()[1]);
        assert_eq!(basis[0].len(), 3);
        assert!(basis[0].iter().all(|value| value.abs() > 0.5));
    }

    #[test]
    fn persistent_homology_reports_merges_and_cycle() {
        let triangle = RoomPortalComplex::new(
            vec![room(0), room(1), room(2)],
            vec![
                portal(10, 0, 1, 1.0),
                portal(11, 1, 2, 2.0),
                portal(12, 2, 0, 3.0),
            ],
            0.1,
        )
        .unwrap();
        let bars = triangle.persistent_homology().unwrap();
        let h0: Vec<_> = bars.iter().filter(|bar| bar.dimension == 0).collect();
        let h1: Vec<_> = bars.iter().filter(|bar| bar.dimension == 1).collect();
        assert_eq!(h0.len(), 3);
        assert_eq!(h1.len(), 1);
        assert_eq!(h1[0].birth, 3.0);
        assert_eq!(h0.iter().filter(|bar| bar.death.is_none()).count(), 1);
        assert_eq!(triangle.betti().unwrap(), vec![1, 1]);
    }

    #[test]
    fn betti_stability_needs_a_full_agreeing_window() {
        let mut stability = BettiStability::new(3).unwrap();
        assert!(!stability.observe(&[1, 0]));
        assert!(!stability.observe(&[1, 0]));
        assert!(stability.observe(&[1, 0]));
        assert!(!stability.observe(&[2, 0]));
        stability.reset();
        assert!(!stability.stable());
    }

    #[test]
    fn small_dent_is_not_in_the_persistent_filtration() {
        let dent =
            RoomPortalComplex::new(vec![room(0), room(1)], vec![portal(10, 0, 1, 0.01)], 0.1)
                .unwrap();
        let bars = dent.persistent_homology().unwrap();
        assert!(bars.iter().all(|bar| bar.dimension == 0));
        assert_eq!(bars.iter().filter(|bar| bar.death.is_none()).count(), 2);
        assert_eq!(dent.betti().unwrap(), vec![2, 0]);
    }

    #[test]
    fn invalid_rooms_or_portals_are_refused() {
        assert!(RoomPortalComplex::new(vec![], vec![], 0.1).is_err());
        assert!(RoomPortalComplex::new(vec![room(0), room(0)], vec![], 0.1).is_err());
        assert!(RoomPortalComplex::new(vec![room(0)], vec![portal(1, 0, 9, 1.0)], 0.1).is_err());
        assert!(RoomPortalComplex::new(vec![room(0)], vec![], -1.0).is_err());
    }
}
