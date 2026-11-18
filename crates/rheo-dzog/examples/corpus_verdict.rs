//! Isolated T5.4 offline corpus-verdict aggregator.
//!
//! `cargo run -p rheo-dzog --release --example corpus_verdict`

use std::time::Instant;

use rheo_dzog::{BundleVerdict, CorpusPolicy, aggregate_corpus};

fn row(bundle: u64) -> BundleVerdict {
    BundleVerdict {
        bundle,
        field_on: true,
        supported: true,
        rail_parity: true,
        response_gain: 0.2,
        counterfactual_coherence: true,
        form_gain: 0.2,
        null_p95: 0.1,
    }
}

fn percentile(sorted: &[f64], fraction: f64) -> f64 {
    let index = (((sorted.len() - 1) as f64) * fraction).round() as usize;
    sorted[index]
}

fn main() {
    let rows = [
        row(1),
        BundleVerdict {
            rail_parity: false,
            ..row(2)
        },
        BundleVerdict {
            response_gain: 0.0,
            ..row(3)
        },
        BundleVerdict {
            form_gain: 0.11,
            ..row(4)
        },
        BundleVerdict {
            supported: false,
            form_gain: 1.0,
            ..row(5)
        },
        BundleVerdict {
            field_on: false,
            ..row(6)
        },
    ];
    let report = aggregate_corpus(&rows, CorpusPolicy::default()).unwrap();
    println!(
        "corpus: {} bundles, {} supported, {} on/{} off, {} wins, passed {}",
        report.bundles,
        report.supported,
        report.field_on,
        report.field_off,
        report.wins,
        report.passed
    );
    for decision in &report.decisions {
        println!(
            "bundle {:>3}: {:?}, win {}",
            decision.bundle, decision.reason, decision.win
        );
    }
    let json = serde_json::to_string(&report).unwrap();
    let tokens = [
        "game", "pacman", "mario", "raptor", "zelda", "quake", "doom",
    ]
    .iter()
    .filter(|token| json.to_lowercase().contains(**token))
    .count();
    println!(
        "report: {} bytes, hash {:#x}, per-game tokens {}",
        json.len(),
        report.hash,
        tokens
    );

    let many: Vec<BundleVerdict> = (0..1_000).map(row).collect();
    let mut costs = Vec::with_capacity(100);
    for _ in 0..100 {
        let start = Instant::now();
        let report = aggregate_corpus(&many, CorpusPolicy::default()).unwrap();
        std::hint::black_box(&report);
        costs.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    costs.sort_by(f64::total_cmp);
    let mean = costs.iter().sum::<f64>() / costs.len() as f64;
    println!(
        "1000 rows: p50 {:.3} ms, p95 {:.3} ms, mean {:.3} ms, max {:.3} ms",
        percentile(&costs, 0.50),
        percentile(&costs, 0.95),
        mean,
        costs.last().copied().unwrap_or(0.0)
    );
}
