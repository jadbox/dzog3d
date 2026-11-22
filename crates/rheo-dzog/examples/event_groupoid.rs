//! P0 gate: the material process composes without a game label.
//!
//! `cargo run -p rheo-dzog --profile fast --example event_groupoid`
//!
//! One projectile hits one target. Brick, wood, and cloth differ only by the
//! relation the material record supplies (fracture, dent, tear); debris is a
//! spawn. Composition is partial and associative, and a failed material is
//! `Inferred`, never upgraded to `Observed`.

use rheo_dzog::event::{EventGroupoid, Process, Transition, TransitionRelation};
use rheo_dzog::provenance::Origin;

fn process(id: u32, material: &str, provenance: Origin) -> Process {
    Process {
        id,
        region: [id as f32, 0.0, 0.0],
        material: material.into(),
        provenance,
    }
}

fn transition(
    id: u32,
    source: u32,
    target: u32,
    relation: TransitionRelation,
    time: f32,
) -> Transition {
    Transition {
        id,
        source,
        target,
        relation,
        time,
        support: match relation {
            TransitionRelation::Contact => "observed:contact",
            TransitionRelation::Fracture => "inferred:fracture",
            TransitionRelation::Dent => "inferred:dent",
            TransitionRelation::Tear => "inferred:tear",
            TransitionRelation::Spawn => "inferred:debris",
            TransitionRelation::Light => "observed:flash",
            TransitionRelation::Impulse => "observed:launch",
            TransitionRelation::Portal => "observed:portal",
            TransitionRelation::Phase => "observed:phase",
        }
        .into(),
        provenance: if matches!(
            relation,
            TransitionRelation::Fracture | TransitionRelation::Dent | TransitionRelation::Tear
        ) {
            Origin::Inferred
        } else if relation == TransitionRelation::Spawn {
            Origin::NewInstance
        } else {
            Origin::Observed
        },
    }
}

fn main() -> Result<(), String> {
    let processes = vec![
        process(0, "projectile", Origin::Observed),
        process(1, "target", Origin::Observed),
        process(2, "debris", Origin::NewInstance),
        process(3, "room", Origin::Observed),
    ];
    let transitions = vec![
        transition(10, 0, 1, TransitionRelation::Contact, 0.004),
        transition(11, 1, 1, TransitionRelation::Fracture, 0.002),
        transition(12, 1, 1, TransitionRelation::Dent, 0.002),
        transition(13, 1, 1, TransitionRelation::Tear, 0.002),
        transition(14, 1, 2, TransitionRelation::Spawn, 0.001),
        transition(15, 1, 3, TransitionRelation::Light, 0.001),
    ];
    let groupoid = EventGroupoid::new(processes, transitions)?;

    // The three material projections compose on the same chain. The relation
    // is the material's; the target and timing are shared.
    for (id, name) in [
        (11u32, "brick:fracture"),
        (12, "wood:dent"),
        (13, "cloth:tear"),
    ] {
        let path = [10, id, 14];
        let composition = groupoid.compose(&path)?;
        let target = groupoid.outcome(1, &path)?;
        let debris = groupoid.outcome(2, &path)?;
        let room = groupoid.outcome(3, &[15])?;
        if target != Origin::Inferred {
            return Err(format!("{name}: failed target is {target:?}, not Inferred"));
        }
        if debris != Origin::NewInstance {
            return Err(format!("{name}: debris is {debris:?}, not NewInstance"));
        }
        if room != Origin::Observed {
            return Err(format!(
                "{name}: the observed room was rewritten to {room:?}"
            ));
        }
        println!(
            "{name}: source {} target {} relations {:?} duration {:.4}s target {target:?} debris {debris:?} room {room:?}",
            composition.source, composition.target, composition.relations, composition.duration,
        );
    }

    // A transition that writes evidence cannot upgrade the failed material.
    let after_flash = groupoid.outcome(1, &[10, 11, 15])?;
    if after_flash != Origin::Inferred {
        return Err(format!(
            "observed flash upgraded the failed material to {after_flash:?}"
        ));
    }

    // A broken chain is refused; the composition is partial.
    if groupoid.compose(&[14, 10]).is_ok() {
        return Err("a non-chaining path composed".into());
    }
    // An unknown relation is refused by the schema, not mapped to a game verb.
    if serde_json::from_str::<TransitionRelation>("\"shatter\"").is_ok() {
        return Err("an unknown relation was accepted".into());
    }
    println!(
        "event_groupoid: 3 material projections, 1 projectile, 1 target, 1 room; partial composition refused, unknown relation refused"
    );
    Ok(())
}
