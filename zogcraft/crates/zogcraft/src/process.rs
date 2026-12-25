//! ZogCraft process projection (`rheo-process/1`) over the one clock.
//!
//! Units and castle Loom sources are emitted as engine `ProcessRecord`s in one
//! `ProcessSet` on a `ProcessClock` derived from the fixed simulation tick.
//! The viewport projects `ProcessSet` into capsules; the renderer receives
//! geometry and material, never game types.

use crate::law::UnitForm;
use crate::seed::{Faction, MaterialKind};
use crate::sim::Match;
use rheo_dzog::observed_world::{ObjectAttachment, ObjectDetail, TemporalMode};
use rheo_dzog::process::{ProcessClock, ProcessRecord, ProcessSet};
use rheo_dzog::provenance::{Origin, ProducerRelation, ProvenanceRecord};

/// Explicit build provenance: declared by the valley seed grammar and unit
/// law, never observed evidence.
pub fn built_provenance(generation: u32) -> ProvenanceRecord {
    ProvenanceRecord::new(
        Origin::NewInstance,
        ProducerRelation::TemplateGrammar,
        generation,
    )
}

pub const FORM_THRALL: u32 = 0;
pub const FORM_SAPPER: u32 = 1;
pub const FORM_MENDER: u32 = 2;
pub const FORM_LOOM: u32 = 100;

/// Stable process form code for one unit role.
pub fn unit_form_code(form: UnitForm) -> u32 {
    match form {
        UnitForm::Thrall => FORM_THRALL,
        UnitForm::Sapper => FORM_SAPPER,
        UnitForm::Mender => FORM_MENDER,
    }
}

/// Process material index: faction × 3 + unit form (appearance relation only).
pub fn unit_material_index(faction: Faction, form: UnitForm) -> u16 {
    let fi = match faction {
        Faction::Amber => 0u16,
        Faction::Cobalt => 1u16,
    };
    fi * 3 + unit_form_code(form) as u16
}

/// One fixed-step process clock derived from the simulation tick.
pub fn process_clock(game: &Match) -> Result<ProcessClock, String> {
    let frame_hz = 1.0 / f64::from(game.dt.max(1.0e-6));
    ProcessClock::new(game.tick as f64 * frame_hz.recip(), frame_hz, 0)
}

/// Project the live match into one engine process set: free unit actors plus
/// each intact castle's Loom excitation. Deterministic and timer-free.
pub fn process_set(game: &Match) -> Result<ProcessSet, String> {
    let clock = process_clock(game)?;
    let world = &game.world;
    let span_x = (world.bounds_max[0] - world.bounds_min[0]).max(1.0e-6);
    let span_z = (world.bounds_max[2] - world.bounds_min[2]).max(1.0e-6);
    let mut processes = Vec::with_capacity(game.units.len() + 2);

    for unit in &game.units {
        let form_code = unit_form_code(unit.form);
        let half = [0.34f32, 0.68, 0.34];
        let anchor = [
            ((unit.pos[0] - world.bounds_min[0]) / span_x).clamp(0.0, 1.0),
            ((unit.pos[2] - world.bounds_min[2]) / span_z).clamp(0.0, 1.0),
        ];
        let emission = match unit.form {
            UnitForm::Thrall => 0.35,
            UnitForm::Sapper => 0.18,
            UnitForm::Mender => 0.45,
        };
        let detail = ObjectDetail {
            anchor_world: Some(unit.pos),
            orientation: Some([0.0, 0.0, 0.0]),
            extent_world: Some(half),
            depth: None,
            relief: None,
            attachment: ObjectAttachment::Free,
            temporal: TemporalMode::Moving,
            lifetime_s: None,
            cadence_hz: Some(2.2),
            observer_attached: false,
            silhouette: None,
        };
        let mut record = ProcessRecord::from_object_detail(
            unit.id,
            0,
            0,
            unit_material_index(unit.faction, unit.form),
            anchor,
            [half[0] / span_x, half[2] / span_z],
            emission,
            built_provenance(0),
            &detail,
        )
        .with_form(form_code);
        record.weight = unit.form.coherence_weight();
        record.confidence = 1.0;
        processes.push(record);
    }

    for (index, castle) in game.castles.iter().enumerate() {
        if castle.defeated {
            continue;
        }
        let Some(seed) = world.castle(castle.faction) else {
            continue;
        };
        let loom = &world.members[seed.members.loom];
        let center = loom.center();
        let anchor_world = [center[0], loom.max[1] + 0.15, center[2]];
        let anchor = [
            ((anchor_world[0] - world.bounds_min[0]) / span_x).clamp(0.0, 1.0),
            ((anchor_world[2] - world.bounds_min[2]) / span_z).clamp(0.0, 1.0),
        ];
        let half = [0.30f32, 0.45, 0.30];
        let material = 20 + MaterialKind::from_section(&loom.material).index() as u16;
        let detail = ObjectDetail {
            anchor_world: Some(anchor_world),
            orientation: Some([0.0, 0.0, 0.0]),
            extent_world: Some(half),
            depth: None,
            relief: None,
            attachment: ObjectAttachment::Surface,
            temporal: TemporalMode::Animated,
            lifetime_s: None,
            cadence_hz: Some(1.1),
            observer_attached: false,
            silhouette: None,
        };
        let mut record = ProcessRecord::from_object_detail(
            10_000 + index as u32,
            0,
            0,
            material,
            anchor,
            [half[0] / span_x, half[2] / span_z],
            0.55 * castle.coherence.clamp(0.0, 1.0),
            built_provenance(castle.lifecycle.wakes as u32),
            &detail,
        )
        .with_form(FORM_LOOM);
        record.weight = castle.coherence;
        record.confidence = 1.0;
        processes.push(record);
    }

    ProcessSet::new(clock, processes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::seed::tests::two_keeps_seed;
    use crate::sim::MatchRules;

    #[test]
    fn process_projection_validates_encodes_and_replays_deterministically() {
        let seed = two_keeps_seed();
        let mut game = Match::new_with_rules(seed.clone(), MatchRules::war()).unwrap();
        let first = process_set(&game).expect("process set validates");
        assert_eq!(first.processes.len(), game.units.len() + 2);
        assert!(first.processes.iter().all(|p| p.provenance.validate().is_ok()));
        let bytes = first.encode().expect("process set encodes");
        let decoded = ProcessSet::decode(&bytes).expect("process set decodes");
        assert_eq!(decoded, first);

        let mut other = Match::new_with_rules(seed, MatchRules::war()).unwrap();
        let again = process_set(&other).expect("process set validates");
        assert_eq!(first, again, "same tick -> identical process set");

        game.step(&[]);
        other.step(&[]);
        let next = process_set(&game).unwrap();
        let next_other = process_set(&other).unwrap();
        assert_eq!(next, next_other);
        assert!(next.clock.time_s > first.clock.time_s);
        let unit_process = next
            .processes
            .iter()
            .find(|p| p.attachment == ObjectAttachment::Free)
            .expect("unit process");
        let phase_0 = first.clock.phase_at(unit_process);
        let phase_1 = next.clock.phase_at(unit_process);
        assert!((phase_1 - phase_0).abs() > 1.0e-5, "phase advances on one clock");
    }
}
