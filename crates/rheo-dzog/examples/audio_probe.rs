//! Isolated T4.4 field-probe audio and spectrum probe.
//!
//! `cargo run -p rheo-dzog --release --example audio_probe`

use std::time::Instant;

use rheo_dzog::{
    AudioStream, MaterialRecord, MaterialVoice, Origin, ProbeInput, SAMPLE_RATE, spectrum,
};

fn material(class: &str, density: f32, bulk_modulus: f32, damping: f32) -> MaterialRecord {
    MaterialRecord {
        class: class.into(),
        density,
        bulk_modulus,
        damping,
        cohesion: 1.0,
        provenance: Origin::Observed,
    }
}

fn percentile(sorted: &[f64], fraction: f64) -> f64 {
    let index = (((sorted.len() - 1) as f64) * fraction).round() as usize;
    sorted[index]
}

fn main() {
    for (class, density, bulk_modulus, damping) in [
        ("stone", 2.0, 120.0, 0.8),
        ("wood", 0.6, 40.0, 0.4),
        ("steel", 7.8, 160.0, 0.1),
    ] {
        let voice =
            MaterialVoice::from_material(&material(class, density, bulk_modulus, damping)).unwrap();
        println!(
            "{class}: pitch {:.1} Hz, tone {:.2}, noise {:.2}",
            voice.pitch_hz, voice.tone_mix, voice.noise_mix
        );
    }

    let voice = MaterialVoice::from_material(&material("stone", 2.0, 120.0, 0.8)).unwrap();
    let mut silent = AudioStream::new(voice);
    silent.push_silence(2_400);
    println!(
        "silent-first: {} frames, peak {:.3}, mux-ready {}, i16 samples {}",
        silent.frames.len(),
        silent.peak(),
        silent.is_mp4_ready(),
        silent.interleaved_i16().len()
    );

    let mut stream = AudioStream::new(voice);
    for index in 0..12_000 {
        stream
            .push(ProbeInput {
                density: 0.8,
                phase_rate: if index % 2_400 < 1_200 { 0.5 } else { -0.5 },
                provenance: Origin::Inferred,
            })
            .unwrap();
    }
    let global = stream.spectrum(8_192).unwrap();
    let rms = (stream
        .frames
        .iter()
        .map(|frame| 0.5 * (frame[0] * frame[0] + frame[1] * frame[1]))
        .sum::<f32>()
        / stream.frames.len() as f32)
        .sqrt();
    println!(
        "probe: {} frames at {} Hz, peak {:.3}, rms {:.3}, spectrum peak {:.1} Hz, low {:.4}, high {:.4}, mux-ready {}",
        stream.frames.len(),
        stream.sample_rate,
        stream.peak(),
        rms,
        global.peak_hz().unwrap_or(0.0),
        global.band_energy(100.0, 400.0),
        global.band_energy(1_000.0, 4_000.0),
        stream.is_mp4_ready()
    );

    let samples: Vec<f32> = (0..48_000)
        .map(|index| (std::f32::consts::TAU * 1_000.0 * index as f32 / SAMPLE_RATE as f32).sin())
        .collect();
    let mut costs = Vec::with_capacity(20);
    for _ in 0..20 {
        let start = Instant::now();
        let mut stream = AudioStream::new(voice);
        for _ in 0..48_000 {
            stream
                .push(ProbeInput {
                    density: 0.8,
                    phase_rate: 0.0,
                    provenance: Origin::Inferred,
                })
                .unwrap();
        }
        let value = spectrum(&samples, SAMPLE_RATE).unwrap();
        std::hint::black_box(&value);
        costs.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    costs.sort_by(f64::total_cmp);
    let mean = costs.iter().sum::<f64>() / costs.len() as f64;
    println!(
        "1 s synthesis + 48 kHz spectrum: p50 {:.3} ms, p95 {:.3} ms, mean {:.3} ms, max {:.3} ms",
        percentile(&costs, 0.50),
        percentile(&costs, 0.95),
        mean,
        costs.last().copied().unwrap_or(0.0)
    );
}
