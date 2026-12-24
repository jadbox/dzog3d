//! ZogCraft headless runner.
//!
//! Usage:
//! `zogcraft --scenario <seed.json> --script <script.json> --ticks <N> [--manifest <out.json>]`

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;
use zogcraft::seed::ValleySeed;
use zogcraft::sim::{MatchManifest, MatchRules, Script, run_script_with_match_rules};
use zogcraft::view::{ViewBench, establishing_camera, render_still};

#[derive(Default)]
struct Args {
    scenario: Option<PathBuf>,
    script: Option<PathBuf>,
    ticks: Option<u64>,
    manifest: Option<PathBuf>,
    still: Option<PathBuf>,
    window: bool,
    war: bool,
    bench_frames: u32,
    width: u32,
    height: u32,
}

fn parse_args() -> Result<Args, String> {
    let mut args = Args::default();
    let mut iter = std::env::args().skip(1);
    while let Some(flag) = iter.next() {
        let mut value = || iter.next().ok_or_else(|| format!("missing value for {flag}"));
        match flag.as_str() {
            "--scenario" => args.scenario = Some(PathBuf::from(value()?)),
            "--script" => args.script = Some(PathBuf::from(value()?)),
            "--ticks" => {
                let raw = value()?;
                args.ticks = Some(
                    raw.parse::<u64>()
                        .map_err(|e| format!("invalid --ticks {raw}: {e}"))?,
                );
            }
            "--manifest" => args.manifest = Some(PathBuf::from(value()?)),
            "--still" => args.still = Some(PathBuf::from(value()?)),
            "--window" => args.window = true,
            "--war" => args.war = true,
            "--bench-frames" => {
                let raw = value()?;
                args.bench_frames = raw
                    .parse::<u32>()
                    .map_err(|e| format!("invalid --bench-frames {raw}: {e}"))?;
            }
            "--width" => {
                let raw = value()?;
                args.width = raw
                    .parse::<u32>()
                    .map_err(|e| format!("invalid --width {raw}: {e}"))?;
            }
            "--height" => {
                let raw = value()?;
                args.height = raw
                    .parse::<u32>()
                    .map_err(|e| format!("invalid --height {raw}: {e}"))?;
            }
            "--help" | "-h" => {
                println!(
                    "zogcraft --scenario <seed.json> --script <script.json> --ticks <N> [--manifest <out.json>] [--still <out.png>] [--window] [--war] [--bench-frames <N>] [--width <px>] [--height <px>]"
                );
                return Err(String::new());
            }
            other => return Err(format!("unknown argument {other}")),
        }
    }
    Ok(args)
}

fn load_json<T: serde::de::DeserializeOwned>(path: &PathBuf) -> Result<T, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    serde_json::from_slice(&bytes).map_err(|e| format!("parse {}: {e}", path.display()))
}

fn main() -> ExitCode {
    let args = match parse_args() {
        Ok(args) => args,
        Err(msg) => {
            if !msg.is_empty() {
                eprintln!("zogcraft: {msg}");
                return ExitCode::from(2);
            }
            return ExitCode::SUCCESS;
        }
    };
    let Some(scenario) = args.scenario else {
        eprintln!("zogcraft: --scenario is required");
        return ExitCode::from(2);
    };
    let Some(script_path) = args.script else {
        eprintln!("zogcraft: --script is required");
        return ExitCode::from(2);
    };
    let Some(ticks) = args.ticks else {
        eprintln!("zogcraft: --ticks is required");
        return ExitCode::from(2);
    };
    let seed: ValleySeed = match load_json(&scenario) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("zogcraft: {e}");
            return ExitCode::from(2);
        }
    };
    let script: Script = match load_json(&script_path) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("zogcraft: {e}");
            return ExitCode::from(2);
        }
    };
    let rules = if args.war || args.window {
        MatchRules::war()
    } else {
        MatchRules::default()
    };
    let start = Instant::now();
    let (game, mut manifest): (zogcraft::sim::Match, MatchManifest) =
        match run_script_with_match_rules(seed, &script, ticks, rules) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("zogcraft: {e}");
                return ExitCode::from(1);
            }
        };
    let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
    manifest.metrics.sim_ms = elapsed_ms;
    manifest.metrics.ms_per_tick = if ticks > 0 {
        elapsed_ms / ticks as f64
    } else {
        0.0
    };
    if args.window {
        if let Err(e) = zogcraft::window::run_window(game) {
            eprintln!("zogcraft window: {e}");
            return ExitCode::from(1);
        }
        return ExitCode::SUCCESS;
    }
    if let Some(still) = args.still {
        let width = if args.width == 0 { 1280 } else { args.width };
        let height = if args.height == 0 { 720 } else { args.height };
        let camera = establishing_camera(&game.world);
        let view_start = Instant::now();
        match render_still(&game, camera, width, height, &still) {
            Ok(report) => {
                println!(
                    "zogcraft view: {width}x{height} panels={} lights={} field_on={} ms={:.1}",
                    report.panels,
                    report.lights,
                    report.field_on,
                    view_start.elapsed().as_secs_f64() * 1000.0,
                );
            }
            Err(e) => {
                eprintln!("zogcraft view: {e}");
                return ExitCode::from(1);
            }
        }
    }
    if args.bench_frames > 0 {
        let width = if args.width == 0 { 1280 } else { args.width };
        let height = if args.height == 0 { 720 } else { args.height };
        let camera = establishing_camera(&game.world);
        let mut bench = match ViewBench::new(&game, camera, width, height) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("zogcraft bench: {e}");
                return ExitCode::from(1);
            }
        };
        let _ = bench.render(camera);
        let mut times = Vec::with_capacity(args.bench_frames as usize);
        for i in 0..args.bench_frames {
            let mut cam = camera;
            cam.yaw += 0.003 * i as f32;
            let start = Instant::now();
            if let Err(e) = bench.render(cam) {
                eprintln!("zogcraft bench: {e}");
                return ExitCode::from(1);
            }
            times.push(start.elapsed().as_secs_f64() * 1000.0);
        }
        times.sort_by(|a, b| a.total_cmp(b));
        let p50 = times[times.len() / 2];
        let p95 = times[((times.len() as f32 * 0.95).ceil() as usize).saturating_sub(1).min(times.len() - 1)];
        println!(
            "zogcraft bench: frames={} {width}x{height} p50={p50:.2} ms p95={p95:.2} ms max={:.2} ms",
            args.bench_frames,
            times.last().copied().unwrap_or(0.0)
        );
    }
    if let Some(out) = args.manifest {
        if let Some(parent) = out.parent() {
            if let Err(e) = std::fs::create_dir_all(parent) {
                eprintln!("zogcraft: create {}: {e}", parent.display());
                return ExitCode::from(1);
            }
        }
        match serde_json::to_vec_pretty(&manifest) {
            Ok(bytes) => {
                if let Err(e) = std::fs::write(&out, bytes) {
                    eprintln!("zogcraft: write {}: {e}", out.display());
                    return ExitCode::from(1);
                }
            }
            Err(e) => {
                eprintln!("zogcraft: encode manifest: {e}");
                return ExitCode::from(1);
            }
        }
    }
    let outcome = manifest
        .replay
        .outcome
        .as_ref()
        .map(|o| format!("{:?} ({})", o.winner, o.reason))
        .unwrap_or_else(|| "running".to_string());
    println!(
        "zogcraft: ticks={} events={} collapses={} refolds={} units_spawned={} outcome={} final_digest={} sim_ms={:.2} ms_per_tick={:.3}",
        manifest.metrics.ticks,
        manifest.metrics.events,
        manifest.metrics.collapses,
        manifest.metrics.refolds,
        manifest.metrics.units_spawned,
        outcome,
        manifest.replay.final_digest,
        manifest.metrics.sim_ms,
        manifest.metrics.ms_per_tick,
    );
    ExitCode::SUCCESS
}
