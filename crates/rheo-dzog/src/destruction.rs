//! Isolated tiered destruction (T4.3).
//!
//! A wall-hole fixture grows an aperture through a dividing wall. The update is
//! chosen tier-first:
//!
//! 1. `Topology`: the hole crosses the topology threshold and adds a portal.
//!    The signature changes, the assembly is rebuilt, and exactly one
//!    acoustics/GI event is emitted.
//! 2. `Modal`: topology is unchanged but `Δλ/λ` exceeds the declared threshold
//!    (or the stale budget expires). The assembly is patched on the same
//!    topology and one event is emitted.
//! 3. `Stale`: the change is below both thresholds. The previous assembly is
//!    kept unchanged and labelled `Stale` until the budget or accumulated
//!    `Δλ/λ` forces a refresh.
//!
//! The stale path is intentionally zero-touch on the response: no pop, no
//! rebuild. Costs are measured per step so a refresh cannot hide a stall.

use serde::{Deserialize, Serialize};

use crate::portal::{RoomResponse, SectorReverb, measure_rt60};
use crate::provenance::Origin;
use crate::rom::{AssemblyCertificate, ResponseAssembly, ResponseMode};
use crate::topology::{Portal, RoomPortalComplex, TopologySignature};

pub const BREACH_PORTAL: u32 = 99;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DestructionTier {
    Topology,
    Modal,
    Stale,
}

/// The single event consumed by both acoustics and GI.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AcousticsGiEvent {
    pub tier: DestructionTier,
    pub topology_hash: u64,
    pub assembly_hash: u64,
    pub delta_lambda: f32,
    pub stale_frames: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DestructionOutcome {
    pub tier: DestructionTier,
    pub event: AcousticsGiEvent,
    pub assembly_changed: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DestructionState {
    pub topology: RoomPortalComplex,
    pub signature: TopologySignature,
    pub base_modes: Vec<ResponseMode>,
    pub modes: Vec<ResponseMode>,
    pub assembly: ResponseAssembly,
    pub certificate: AssemblyCertificate,
    pub aperture: f32,
    pub topology_threshold: f32,
    pub delta_lambda_threshold: f32,
    pub stale_budget: u32,
    pub stale_frames: u32,
    pub sample_rate: f64,
    pub seconds: f64,
}

/// Maximum relative eigenvalue change between matching modes.
pub fn relative_eigenvalue_change(old: &[ResponseMode], new: &[ResponseMode]) -> f32 {
    if old.len() != new.len() || old.is_empty() {
        return f32::INFINITY;
    }
    old.iter()
        .zip(new)
        .map(|(old, new)| {
            let old_lambda = old.frequency * old.frequency;
            if old_lambda <= 0.0 {
                return f32::INFINITY;
            }
            (((new.frequency * new.frequency - old_lambda) / old_lambda).abs()) as f32
        })
        .fold(0.0f32, f32::max)
}

fn shifted_modes(base: &[ResponseMode], aperture: f32) -> Vec<ResponseMode> {
    let factor = 1.0 - 0.1 * f64::from(aperture);
    base.iter()
        .map(|mode| ResponseMode {
            frequency: mode.frequency * factor,
            ..*mode
        })
        .collect()
}

fn relative_energy_change(old: &ResponseAssembly, new: &ResponseAssembly) -> f64 {
    let old_energy: f64 = old.ir.iter().map(|value| value * value).sum();
    let new_energy: f64 = new.ir.iter().map(|value| value * value).sum();
    if old_energy <= 0.0 {
        return if new_energy <= 0.0 {
            0.0
        } else {
            f64::INFINITY
        };
    }
    ((new_energy - old_energy).abs() / old_energy).min(1.0)
}

impl DestructionState {
    pub fn new(
        topology: RoomPortalComplex,
        base_modes: Vec<ResponseMode>,
        topology_threshold: f32,
        delta_lambda_threshold: f32,
        stale_budget: u32,
        sample_rate: f64,
        seconds: f64,
    ) -> Result<Self, String> {
        if base_modes.is_empty() {
            return Err("destruction needs at least one mode".into());
        }
        if !topology_threshold.is_finite() || topology_threshold <= 0.0 {
            return Err("topology threshold must be positive and finite".into());
        }
        if !delta_lambda_threshold.is_finite() || delta_lambda_threshold <= 0.0 {
            return Err("delta-lambda threshold must be positive and finite".into());
        }
        if stale_budget == 0 {
            return Err("stale budget must be non-zero".into());
        }
        let signature = topology.signature()?;
        let assembly = ResponseAssembly::assemble(&signature, &base_modes, sample_rate, seconds)?;
        let certificate = AssemblyCertificate::new(&assembly);
        Ok(Self {
            topology,
            signature,
            modes: base_modes.clone(),
            base_modes,
            assembly,
            certificate,
            aperture: 0.0,
            topology_threshold,
            delta_lambda_threshold,
            stale_budget,
            stale_frames: 0,
            sample_rate,
            seconds,
        })
    }

    /// Grow the wall hole and choose the destruction tier.
    pub fn apply_breach(&mut self, aperture: f32) -> Result<DestructionOutcome, String> {
        if !aperture.is_finite() || aperture < 0.0 || aperture > 1.0 {
            return Err("breach aperture must be finite and in 0..=1".into());
        }
        if aperture <= self.aperture {
            return Err("breach aperture must grow".into());
        }
        let candidate = shifted_modes(&self.base_modes, aperture);
        let delta_lambda = relative_eigenvalue_change(&self.modes, &candidate);
        let mut next_topology = self.topology.clone();
        let mut added_portal = false;
        if aperture >= self.topology_threshold
            && !next_topology
                .portals
                .iter()
                .any(|portal| portal.id == BREACH_PORTAL)
        {
            next_topology.portals.push(Portal {
                id: BREACH_PORTAL,
                a: 0,
                b: 1,
                aperture,
                traversable: true,
                provenance: Origin::Inferred,
            });
            added_portal = true;
        } else if let Some(portal) = next_topology
            .portals
            .iter_mut()
            .find(|portal| portal.id == BREACH_PORTAL)
        {
            portal.aperture = aperture;
        }
        self.aperture = aperture;

        if added_portal {
            let signature = next_topology.signature()?;
            if signature.hash == self.signature.hash {
                return Err("breach did not change the topology hash".into());
            }
            let assembly =
                ResponseAssembly::assemble(&signature, &candidate, self.sample_rate, self.seconds)?;
            let certificate = AssemblyCertificate::new(&assembly);
            self.topology = next_topology;
            self.signature = signature;
            self.modes = candidate;
            self.assembly = assembly;
            self.certificate = certificate;
            self.stale_frames = 0;
            return Ok(self.outcome(DestructionTier::Topology, delta_lambda, true));
        }

        let refreshed = delta_lambda > self.delta_lambda_threshold
            || self.stale_frames + 1 >= self.stale_budget;
        if refreshed {
            let assembly = self.assembly.patch(&self.signature, &candidate)?;
            let certificate = AssemblyCertificate::new(&assembly);
            self.assembly = assembly;
            self.certificate = certificate;
            self.modes = candidate;
            self.stale_frames = 0;
            Ok(self.outcome(DestructionTier::Modal, delta_lambda, true))
        } else {
            self.stale_frames += 1;
            Ok(self.outcome(DestructionTier::Stale, delta_lambda, false))
        }
    }

    fn outcome(
        &self,
        tier: DestructionTier,
        delta_lambda: f32,
        assembly_changed: bool,
    ) -> DestructionOutcome {
        DestructionOutcome {
            tier,
            event: AcousticsGiEvent {
                tier,
                topology_hash: self.signature.hash,
                assembly_hash: self.assembly.hash,
                delta_lambda,
                stale_frames: self.stale_frames,
            },
            assembly_changed,
        }
    }

    /// Relative IR energy change from one assembly to another.
    pub fn energy_change(old: &ResponseAssembly, new: &ResponseAssembly) -> f64 {
        relative_energy_change(old, new)
    }

    /// Room-level reverb summary for the fixture's two sectors.
    pub fn sector_response(&self, room: SectorReverb) -> Result<RoomResponse, String> {
        room.assemble(self.sample_rate, self.seconds)
    }

    /// Measured RT60 of the current assembly.
    pub fn rt60(&self) -> Option<f32> {
        measure_rt60(&self.assembly.ir, self.sample_rate)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::topology::Room;

    fn topology() -> RoomPortalComplex {
        RoomPortalComplex::new(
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
            ],
            vec![],
            0.1,
        )
        .unwrap()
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

    fn state() -> DestructionState {
        DestructionState::new(topology(), modes(), 0.5, 0.02, 4, 8_000.0, 0.1).unwrap()
    }

    #[test]
    fn wall_hole_topology_tier_invalidates_the_certificate() {
        let mut state = state();
        assert_eq!(state.signature.betti, vec![2, 0]);
        let old_certificate = state.certificate.clone();
        let old_hash = state.signature.hash;
        let outcome = state.apply_breach(0.6).unwrap();
        assert_eq!(outcome.tier, DestructionTier::Topology);
        assert!(outcome.assembly_changed);
        assert_eq!(state.signature.betti, vec![1, 0]);
        assert_ne!(state.signature.hash, old_hash);
        assert!(old_certificate.verify_topology(&state.signature).is_err());
        assert!(state.certificate.verify_topology(&state.signature).is_ok());
        assert_eq!(outcome.event.topology_hash, state.signature.hash);
        assert_eq!(outcome.event.assembly_hash, state.assembly.hash);
        assert_eq!(outcome.event.stale_frames, 0);
        assert_eq!(outcome.event.tier, DestructionTier::Topology);
    }

    #[test]
    fn delta_lambda_selects_modal_then_stale() {
        let mut state = state();
        let modal = state.apply_breach(0.2).unwrap();
        assert_eq!(modal.tier, DestructionTier::Modal);
        assert!(modal.event.delta_lambda > 0.02);
        let stale = state.apply_breach(0.21).unwrap();
        assert_eq!(stale.tier, DestructionTier::Stale);
        assert!(!stale.assembly_changed);
        assert!(stale.event.delta_lambda < 0.02);
        assert_eq!(stale.event.stale_frames, 1);
    }

    #[test]
    fn stale_steps_leave_the_response_untouched() {
        let mut state = state();
        state.apply_breach(0.2).unwrap();
        let hash = state.assembly.hash;
        let ir = state.assembly.ir.clone();
        let outcome = state.apply_breach(0.21).unwrap();
        assert_eq!(outcome.tier, DestructionTier::Stale);
        assert_eq!(state.assembly.hash, hash);
        assert_eq!(state.assembly.ir, ir);
    }

    #[test]
    fn stale_budget_forces_a_refresh() {
        let mut state =
            DestructionState::new(topology(), modes(), 0.5, 0.02, 3, 8_000.0, 0.1).unwrap();
        state.apply_breach(0.2).unwrap();
        assert_eq!(
            state.apply_breach(0.21).unwrap().tier,
            DestructionTier::Stale
        );
        assert_eq!(
            state.apply_breach(0.22).unwrap().tier,
            DestructionTier::Stale
        );
        let refreshed = state.apply_breach(0.23).unwrap();
        assert_eq!(refreshed.tier, DestructionTier::Modal);
        assert!(refreshed.assembly_changed);
        assert_eq!(refreshed.event.stale_frames, 0);
    }

    #[test]
    fn refresh_energy_is_continuous_and_steps_do_not_stall() {
        let mut state = state();
        state.apply_breach(0.2).unwrap();
        let old = state.assembly.clone();
        let refreshed = state.apply_breach(0.21).unwrap();
        assert_eq!(refreshed.tier, DestructionTier::Stale);
        let old_energy = DestructionState::energy_change(&old, &state.assembly);
        assert_eq!(old_energy, 0.0, "stale must not change the IR");

        let mut samples = Vec::with_capacity(100);
        let mut aperture = 0.21;
        for _ in 0..100 {
            aperture += 0.002;
            let start = std::time::Instant::now();
            state.apply_breach(aperture).unwrap();
            samples.push(start.elapsed().as_secs_f64() * 1000.0);
        }
        samples.sort_by(f64::total_cmp);
        let p95 = samples[((samples.len() - 1) as f64 * 0.95).round() as usize];
        assert!(p95 < 5.0, "destruction step p95 {p95:.3} ms");
        let change = DestructionState::energy_change(&old, &state.assembly);
        assert!(change < 0.05, "refresh energy jumped {change}");
    }

    #[test]
    fn one_event_per_breach_and_invalid_inputs_refused() {
        let mut state = state();
        for aperture in [0.2, 0.3, 0.6] {
            let outcome = state.apply_breach(aperture).unwrap();
            let event = outcome.event;
            assert_eq!(event.tier, outcome.tier);
            assert!(event.topology_hash != 0 && event.assembly_hash != 0);
        }
        assert!(state.apply_breach(0.5).is_err());
        assert!(state.apply_breach(f32::NAN).is_err());
        assert!(DestructionState::new(topology(), modes(), 0.0, 0.02, 4, 8_000.0, 0.1).is_err());
        assert!(DestructionState::new(topology(), modes(), 0.5, 0.0, 4, 8_000.0, 0.1).is_err());
        assert!(DestructionState::new(topology(), modes(), 0.5, 0.02, 0, 8_000.0, 0.1).is_err());
        assert!(
            DestructionState::new(topology(), modes(), 0.5, 0.02, 4, 8_000.0, 0.1)
                .unwrap()
                .apply_breach(1.5)
                .is_err()
        );
        assert!(
            ResponseAssembly::assemble(&state.signature, &mode_with_bad_frequency(), 8_000.0, 0.1)
                .is_err()
        );
    }

    fn mode_with_bad_frequency() -> Vec<ResponseMode> {
        vec![ResponseMode {
            room: 0,
            frequency: f64::NAN,
            damping: 1.0,
            amplitude: 1.0,
        }]
    }
}
