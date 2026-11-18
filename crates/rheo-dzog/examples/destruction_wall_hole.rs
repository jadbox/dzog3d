//! Isolated T4.3 wall-hole destruction probe.
//!
//! `cargo run -p rheo-dzog --release --example destruction_wall_hole`

use std::time::Instant;

use rheo_dzog::{DestructionState, Origin, ResponseMode, Room, RoomPortalComplex};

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

fn percentile(sorted: &[f64], fraction: f64) -> f64 {
    let index = (((sorted.len() - 1) as f64) * fraction).round() as usize;
    sorted[index]
}

fn main() {
    let mut state =
        DestructionState::new(topology(), modes(), 0.5, 0.02, 4, 48_000.0, 0.1).unwrap();
    println!(
        "wall hole: Betti {:?}, topology {:#x}",
        state.signature.betti, state.signature.hash
    );
    let initial_hash = state.signature.hash;
    for aperture in [0.2, 0.21, 0.22, 0.23, 0.24] {
        let before = state.assembly.hash;
        let outcome = state.apply_breach(aperture).unwrap();
        println!(
            "aperture {:.3}: {:?}, dlambda {:.5}, changed {}, stale {}, Betti {:?}, assembly {}",
            aperture,
            outcome.tier,
            outcome.event.delta_lambda,
            outcome.assembly_changed,
            outcome.event.stale_frames,
            state.signature.betti,
            if before == state.assembly.hash {
                "unchanged"
            } else {
                "rebuilt"
            }
        );
    }
    let pre_breach_certificate = state.certificate.clone();
    let outcome = state.apply_breach(0.6).unwrap();
    println!(
        "aperture 0.600: {:?}, dlambda {:.5}, changed {}, Betti {:?}",
        outcome.tier, outcome.event.delta_lambda, outcome.assembly_changed, state.signature.betti
    );
    println!(
        "topology changed: {}, pre-breach certificate invalidated: {}",
        state.signature.hash != initial_hash,
        pre_breach_certificate
            .verify_topology(&state.signature)
            .is_err()
    );

    let mut samples = Vec::with_capacity(100);
    let mut aperture = 0.6;
    let mut events = 0;
    for _ in 0..100 {
        aperture += 0.002;
        let start = Instant::now();
        let outcome = state.apply_breach(aperture).unwrap();
        std::hint::black_box(&outcome);
        events += 1;
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    samples.sort_by(f64::total_cmp);
    let mean = samples.iter().sum::<f64>() / samples.len() as f64;
    println!(
        "100 growth steps, {events} acoustics/GI events: p50 {:.3} ms, p95 {:.3} ms, mean {:.3} ms, max {:.3} ms",
        percentile(&samples, 0.50),
        percentile(&samples, 0.95),
        mean,
        samples.last().copied().unwrap_or(0.0)
    );
}
