//! Isolated T4.1 portal transport probe.
//!
//! `cargo run -p rheo-dzog --release --example portal_transport`

use std::time::Instant;

use rheo_dzog::{PortalState, ReverbMode, SectorReverb, TwoRoomTransport};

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
            ReverbMode {
                frequency: 320.0,
                amplitude: 0.25,
            },
        ],
    }
}

fn transport(openness: f32) -> TwoRoomTransport {
    TwoRoomTransport {
        source: room(0, 0.6),
        listener: room(1, 1.2),
        portal: PortalState {
            portal: 10,
            openness,
            aperture: 1.0,
            loss: 0.0,
            distance: 12.0,
        },
        sample_rate: 48_000.0,
        seconds: 1.0,
    }
}

fn percentile(sorted: &[f64], fraction: f64) -> f64 {
    let index = (((sorted.len() - 1) as f64) * fraction).round() as usize;
    sorted[index]
}

fn main() {
    let source = room(0, 0.6).assemble(48_000.0, 1.0).unwrap();
    let listener = room(1, 1.2).assemble(48_000.0, 1.0).unwrap();
    println!(
        "sector RT60: source declared 0.6 measured {:.3}, listener declared 1.2 measured {:.3}",
        source.rt60.unwrap_or(0.0),
        listener.rt60.unwrap_or(0.0)
    );
    for openness in [0.0, 1.0e-3, 0.01, 0.5, 1.0] {
        let response = transport(openness).assemble().unwrap();
        println!(
            "door {openness:.3}: transmission {:.4}, delay {} samples, energy {:.6}, RT60 {}",
            response.transmission,
            response.delay_samples,
            response.energy,
            response
                .rt60
                .map_or_else(|| "none".to_string(), |rt60| format!("{rt60:.3}")),
        );
    }
    let closed = transport(0.0).assemble().unwrap();
    let tiny = transport(1.0e-3).assemble().unwrap();
    let open = transport(1.0).assemble().unwrap();
    println!(
        "continuity: closed energy {:.1}, tiny/ open {:.2e}",
        closed.energy,
        tiny.energy / open.energy
    );

    let mut samples = Vec::with_capacity(50);
    for _ in 0..50 {
        let start = Instant::now();
        let response = transport(0.5).assemble().unwrap();
        std::hint::black_box(&response);
        samples.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    samples.sort_by(f64::total_cmp);
    let mean = samples.iter().sum::<f64>() / samples.len() as f64;
    println!(
        "48 kHz / 1 s assembly: p50 {:.3} ms, p95 {:.3} ms, mean {:.3} ms, max {:.3} ms",
        percentile(&samples, 0.50),
        percentile(&samples, 0.95),
        mean,
        samples.last().copied().unwrap_or(0.0)
    );
}
