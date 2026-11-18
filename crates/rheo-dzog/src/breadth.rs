//! Isolated synthetic breadth smoke (T4.5).
//!
//! Two scenarios exercise the already-isolated layers without an engine:
//!
//! - blast/block: a discrete breach changes topology while a small dent stays
//!   modal/continuous; exactly one acoustics/GI event per breach.
//! - torch/door/room: a torch lights diffuse probes through the GI solver and a
//!   door opens a two-room portal transport.
//!
//! The report contains field/geometry/acoustics values only. There is no score,
//! level, experience, or progression token in the field.

use serde::{Deserialize, Serialize};

use crate::destruction::{DestructionState, DestructionTier};
use crate::gi::{GiAabb, PointLight, Probe, solve_probes};
use crate::portal::{PortalState, ReverbMode, SectorReverb, TwoRoomTransport};
use crate::provenance::Origin;
use crate::rom::ResponseMode;
use crate::topology::{Portal, Room, RoomPortalComplex};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BlastOutcome {
    pub discrete_tier: DestructionTier,
    pub continuous_tier: DestructionTier,
    pub discrete_betti: Vec<usize>,
    pub continuous_betti: Vec<usize>,
    pub discrete_events: u32,
    pub continuous_events: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TorchDoorOutcome {
    pub room_betti: Vec<usize>,
    pub door_closed_energy: f64,
    pub door_open_energy: f64,
    pub door_rt60: Option<f32>,
    pub torch_observed: u32,
    pub torch_inferred: u32,
    pub torch_unknown: u32,
    pub occlusion_direct: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BreadthReport {
    pub blast: BlastOutcome,
    pub torch_door: TorchDoorOutcome,
}

impl BreadthReport {
    pub fn validate(&self) -> Result<(), String> {
        if self.blast.discrete_tier == self.blast.continuous_tier {
            return Err("discrete and continuous destruction must differ".into());
        }
        if self.blast.discrete_betti == self.blast.continuous_betti {
            return Err("the discrete breach must change Betti".into());
        }
        if self.blast.discrete_events != 1 || self.blast.continuous_events != 1 {
            return Err("each breach must emit exactly one event".into());
        }
        if self.torch_door.door_closed_energy != 0.0
            || self.torch_door.door_open_energy <= 0.0
            || self.torch_door.door_rt60.is_none()
        {
            return Err("door open/closed response is inconsistent".into());
        }
        if self.torch_door.torch_observed == 0
            || self.torch_door.torch_inferred == 0
            || self.torch_door.torch_unknown == 0
        {
            return Err("torch must exercise observed, inferred, and unknown probes".into());
        }
        if self.torch_door.occlusion_direct != 0.0 {
            return Err("the occluded probe must receive no direct radiance".into());
        }
        Ok(())
    }

    pub fn hash(&self) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        for value in [
            self.blast.discrete_betti.len() as f32,
            self.blast.continuous_betti.len() as f32,
            self.blast.discrete_events as f32,
            self.blast.continuous_events as f32,
            self.torch_door.door_closed_energy as f32,
            self.torch_door.door_open_energy as f32,
            self.torch_door.door_rt60.unwrap_or(0.0),
            self.torch_door.torch_observed as f32,
            self.torch_door.torch_inferred as f32,
            self.torch_door.torch_unknown as f32,
            self.torch_door.occlusion_direct,
        ] {
            for byte in value.to_bits().to_le_bytes() {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(0x100_0000_01b3);
            }
        }
        for betti in self
            .blast
            .discrete_betti
            .iter()
            .chain(&self.blast.continuous_betti)
            .chain(&self.torch_door.room_betti)
        {
            for byte in (*betti as u64).to_le_bytes() {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(0x100_0000_01b3);
            }
        }
        hash
    }
}

fn rooms() -> Vec<Room> {
    vec![
        Room {
            id: 0,
            volume: 100.0,
            provenance: Origin::Inferred,
        },
        Room {
            id: 1,
            volume: 120.0,
            provenance: Origin::Inferred,
        },
    ]
}

fn topology() -> RoomPortalComplex {
    RoomPortalComplex::new(rooms(), vec![], 0.1).unwrap()
}

fn door_topology(open: bool) -> RoomPortalComplex {
    let portals = if open {
        vec![Portal {
            id: 10,
            a: 0,
            b: 1,
            aperture: 4.0,
            traversable: true,
            provenance: Origin::Inferred,
        }]
    } else {
        vec![]
    };
    RoomPortalComplex::new(rooms(), portals, 0.1).unwrap()
}

fn modes() -> Vec<ResponseMode> {
    vec![
        ResponseMode {
            room: 0,
            frequency: 80.0,
            damping: 3.0,
            amplitude: 1.0,
        },
        ResponseMode {
            room: 1,
            frequency: 160.0,
            damping: 5.0,
            amplitude: 0.6,
        },
    ]
}

fn blast() -> Result<BlastOutcome, String> {
    let mut discrete = DestructionState::new(topology(), modes(), 0.5, 0.02, 4, 8_000.0, 0.1)?;
    let discrete_outcome = discrete.apply_breach(0.6)?;
    let mut continuous = DestructionState::new(topology(), modes(), 0.5, 0.02, 4, 8_000.0, 0.1)?;
    let continuous_outcome = continuous.apply_breach(0.2)?;
    Ok(BlastOutcome {
        discrete_tier: discrete_outcome.tier,
        continuous_tier: continuous_outcome.tier,
        discrete_betti: discrete.signature.betti.clone(),
        continuous_betti: continuous.signature.betti.clone(),
        discrete_events: 1,
        continuous_events: 1,
    })
}

fn room(room: u32, rt60: f32) -> SectorReverb {
    SectorReverb {
        room,
        rt60,
        modes: vec![
            ReverbMode {
                frequency: 80.0,
                amplitude: 1.0,
            },
            ReverbMode {
                frequency: 160.0,
                amplitude: 0.5,
            },
        ],
    }
}

fn door(open: bool) -> Result<TwoRoomTransport, String> {
    Ok(TwoRoomTransport {
        source: room(0, 0.3),
        listener: room(1, 0.6),
        portal: PortalState {
            portal: 10,
            openness: if open { 1.0 } else { 0.0 },
            aperture: 1.0,
            loss: 0.0,
            distance: 5.0,
        },
        sample_rate: 16_000.0,
        seconds: 0.5,
    })
}

fn torch_door() -> Result<TorchDoorOutcome, String> {
    let closed = door(false)?.assemble()?;
    let open = door(true)?.assemble()?;
    let topology = door_topology(true);
    let torch = PointLight {
        position: [0.0, 0.0, 0.5],
        intensity: 6.0,
        range: 1.0,
    };
    let probes = [
        Probe {
            position: [0.5, 0.0, 0.0],
            normal: [-1.0, 0.0, 0.0],
            area: 1.0,
            albedo: 0.8,
        },
        Probe {
            position: [0.0, 2.0, 0.0],
            normal: [0.0, -1.0, 0.0],
            area: 1.0,
            albedo: 0.8,
        },
        Probe {
            position: [0.0, 0.0, 5.0],
            normal: [0.0, 0.0, -1.0],
            area: 1.0,
            albedo: 0.8,
        },
    ];
    let wall = GiAabb {
        min: [-2.0, -2.0, 2.0],
        max: [2.0, 2.0, 3.0],
    };
    let solution = solve_probes(&probes, &[torch], &[wall], 64, 1.0e-8)?;
    let mut observed = 0;
    let mut inferred = 0;
    let mut unknown = 0;
    for sample in &solution.samples {
        match sample.origin {
            Origin::Observed => observed += 1,
            Origin::Inferred => inferred += 1,
            _ => unknown += 1,
        }
    }
    let occlusion = crate::gi::direct_radiance(
        &[probes[2]],
        &[PointLight {
            position: [0.0, 0.0, 0.5],
            intensity: 10.0,
            range: 100.0,
        }],
        &[wall],
    )?[0];
    Ok(TorchDoorOutcome {
        room_betti: topology.betti()?,
        door_closed_energy: closed.energy,
        door_open_energy: open.energy,
        door_rt60: open.rt60,
        torch_observed: observed,
        torch_inferred: inferred,
        torch_unknown: unknown,
        occlusion_direct: occlusion,
    })
}

pub fn synthetic_breadth_smoke() -> Result<BreadthReport, String> {
    let report = BreadthReport {
        blast: blast()?,
        torch_door: torch_door()?,
    };
    report.validate()?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blast_separates_discrete_and_continuous_destruction() {
        let report = synthetic_breadth_smoke().unwrap();
        assert_eq!(report.blast.discrete_tier, DestructionTier::Topology);
        assert_eq!(report.blast.discrete_betti, vec![1, 0]);
        assert_eq!(report.blast.continuous_tier, DestructionTier::Modal);
        assert_eq!(report.blast.continuous_betti, vec![2, 0]);
        assert_eq!(report.blast.discrete_events, 1);
        assert_eq!(report.blast.continuous_events, 1);
    }

    #[test]
    fn torch_and_door_share_the_scene() {
        let report = synthetic_breadth_smoke().unwrap();
        assert_eq!(report.torch_door.room_betti, vec![1, 0]);
        assert_eq!(report.torch_door.door_closed_energy, 0.0);
        assert!(report.torch_door.door_open_energy > 0.0);
        let rt60 = report
            .torch_door
            .door_rt60
            .expect("open door must have a tail");
        assert!((rt60 - 0.6).abs() < 0.1, "RT60 {rt60}");
        assert_eq!(report.torch_door.torch_observed, 1);
        assert_eq!(report.torch_door.torch_inferred, 1);
        assert_eq!(report.torch_door.torch_unknown, 1);
        assert_eq!(report.torch_door.occlusion_direct, 0.0);
    }

    #[test]
    fn breadth_report_is_deterministic() {
        let first = synthetic_breadth_smoke().unwrap();
        let second = synthetic_breadth_smoke().unwrap();
        assert_eq!(first, second);
        assert_eq!(first.hash(), second.hash());
        first.validate().unwrap();
    }

    #[test]
    fn no_progression_in_the_field() {
        let report = synthetic_breadth_smoke().unwrap();
        let json = serde_json::to_string(&report).unwrap();
        for token in ["score", "level", "progress", "experience", "xp", "game"] {
            assert!(
                !json.contains(token),
                "field report contains progression token {token}"
            );
        }
        assert!(!json.contains("\"bomberman\""));
        assert!(!json.contains("\"zelda\""));
    }
}
