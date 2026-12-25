//! ZogCraft headless runner and showcase video recorder.
//!
//! Usage:
//! `zogcraft --scenario <seed.json> --script <script.json> --ticks <N> [--manifest <out.json>]`
//! `zogcraft --scenario <seed.json> [--script <script.json>] --video <out.mp4> [--frames <N>] [--fps <f32>]`

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command as ProcessCommand, ExitCode, Stdio};
use std::time::Instant;
use zogcraft::audio;
use zogcraft::hud::{caption as hud_caption, title_layers, video_layers};
use zogcraft::seed::ValleySeed;
use zogcraft::sim::{
    Command as MatchCommand, Event, Match, MatchManifest, MatchRules, Script,
    run_script_with_match_rules,
};
use zogcraft::view::{ViewBench, VideoView, establishing_camera, render_still, showcase_camera};

#[derive(Default)]
struct Args {
    scenario: Option<PathBuf>,
    script: Option<PathBuf>,
    ticks: Option<u64>,
    manifest: Option<PathBuf>,
    still: Option<PathBuf>,
    window: bool,
    war: bool,
    video: Option<PathBuf>,
    fps: Option<f32>,
    frames: Option<u32>,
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
            "--video" => args.video = Some(PathBuf::from(value()?)),
            "--fps" => {
                let raw = value()?;
                args.fps = Some(
                    raw.parse::<f32>()
                        .map_err(|e| format!("invalid --fps {raw}: {e}"))?,
                );
            }
            "--frames" => {
                let raw = value()?;
                args.frames = Some(
                    raw.parse::<u32>()
                        .map_err(|e| format!("invalid --frames {raw}: {e}"))?,
                );
            }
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
                    "zogcraft --scenario <seed.json> [--script <script.json>] --ticks <N> [--manifest <out.json>] [--still <out.png>] [--window] [--war] [--video <out.mp4>] [--frames <N>] [--fps <f32>] [--bench-frames <N>] [--width <px>] [--height <px>]"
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

fn run_video(seed: ValleySeed, script: &Script, args: &Args, out_mp4: &PathBuf) -> Result<(), String> {
    let fps = args.fps.unwrap_or(30.0);
    let frames = args.frames.unwrap_or(720);
    let width = if args.width == 0 { 1280 } else { args.width };
    let height = if args.height == 0 { 720 } else { args.height };
    if !fps.is_finite() || fps <= 0.0 || frames == 0 {
        return Err("video fps and frames must be positive".into());
    }
    if let Some(parent) = out_mp4.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| format!("out dir: {e}"))?;
        }
    }
    let duration_s = frames as f32 / fps;
    // First pass: run the deterministic match to collect the event ledger for
    // the procedural soundtrack on the same timeline.
    let mut sim = Match::new_with_rules(seed.clone(), MatchRules::war())?;
    let steps_per_frame = ((1.0 / sim.dt as f64) / f64::from(fps))
        .round()
        .max(1.0) as u64;
    for _ in 0..frames as u64 * steps_per_frame {
        let commands: Vec<MatchCommand> = script
            .commands
            .iter()
            .filter(|c| c.at_tick == sim.tick)
            .map(|c| c.command.clone())
            .collect();
        sim.step(&commands);
    }
    let pcm = audio::showcase_pcm(&sim.events, duration_s);
    let wav_path = std::env::temp_dir().join(format!(
        "zogcraft_showcase_{}.wav",
        std::process::id()
    ));
    audio::write_wav(&wav_path, &pcm)?;
    let wav_arg = wav_path.to_string_lossy().to_string();
    let fade_out = (duration_s - 0.9).max(0.0);
    let video_filter = format!(
        "eq=contrast=1.07:brightness=-0.015:saturation=1.28,vignette=angle=PI/5.5,fade=t=in:st=0:d=0.6,fade=t=out:st={fade_out:.2}:d=0.9"
    );
    let fps_arg = fps.to_string();
    let mut ffmpeg = ProcessCommand::new("ffmpeg")
        .args([
            "-y",
            "-loglevel",
            "error",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "-s",
            &format!("{width}x{height}"),
            "-r",
            &fps_arg,
            "-i",
            "-",
            "-i",
            &wav_arg,
            "-vf",
            &video_filter,
            "-c:v",
            "libsvtav1",
            "-preset",
            "7",
            "-crf",
            "22",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-b:a",
            "128k",
            "-ar",
            "44100",
            "-ac",
            "2",
            "-shortest",
            out_mp4
                .to_str()
                .ok_or_else(|| "non-utf8 video path".to_string())?,
        ])
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| format!("ffmpeg spawn: {e}"))?;
    let mut stdin = ffmpeg
        .stdin
        .take()
        .ok_or_else(|| "ffmpeg stdin unavailable".to_string())?;

    let mut game = Match::new_with_rules(seed, MatchRules::war())?;
    let camera0 = showcase_camera(&game.world, 0.0);
    let mut view = VideoView::new(&game, camera0, width, height)?;
    let title_hold = 1.05f32;
    let title_fade = 0.55f32;
    let title_end = title_hold + title_fade;
    let mut last_layer_key = u64::MAX;
    let mut layers = Vec::new();
    for frame in 0..frames {
        for _ in 0..steps_per_frame {
            let commands: Vec<MatchCommand> = script
                .commands
                .iter()
                .filter(|c| c.at_tick == game.tick)
                .map(|c| c.command.clone())
                .collect();
            game.step(&commands);
        }
        let u = if frames <= 1 {
            1.0
        } else {
            frame as f32 / (frames - 1) as f32
        };
        let camera = showcase_camera(&game.world, u);
        let collapses = game
            .events
            .iter()
            .filter(|e| matches!(e, Event::Collapse { .. }))
            .count();
        let refolds = game
            .events
            .iter()
            .filter(|e| matches!(e, Event::Refold { .. }))
            .count();
        let beat = hud_caption(u);
        let stat_tick = game.tick / 15 * 15;
        let t_sec = frame as f32 / fps;
        let title_alpha = if t_sec < title_hold {
            1.0
        } else if t_sec < title_end {
            1.0 - (t_sec - title_hold) / title_fade
        } else {
            0.0
        };
        let title_q = (title_alpha.clamp(0.0, 1.0) * 24.0).round() as u64;
        let layer_key = ((beat.0 as u64) << 60)
            ^ (title_q << 54)
            ^ ((collapses as u64) << 48)
            ^ ((stat_tick / 15) << 39)
            ^ ((game.units.len() as u64) << 24)
            ^ ((game.bodies.len() as u64) << 8)
            ^ (refolds as u64);
        if layer_key != last_layer_key {
            let mut next = video_layers(
                beat,
                stat_tick,
                game.units.len(),
                game.bodies.len(),
                collapses,
                refolds,
                width,
                height,
            )?;
            if title_alpha > 0.0 {
                // Title card renders last (topmost): it hides the HUD while
                // opaque and reveals the live HUD as it fades out.
                next.extend(title_layers(title_q as f32 / 24.0, width, height)?);
            }
            layers = next;
            last_layer_key = layer_key;
        }
        let rgba = view.render_frame(&game, camera, Some(&layers), layer_key)?;
        stdin
            .write_all(&rgba)
            .map_err(|e| format!("ffmpeg pipe frame {frame}: {e}"))?;
        if frame % 60 == 0 || frame + 1 == frames {
            eprintln!(
                "zogcraft video: frame {}/{} ticks={} units={} bodies={}",
                frame + 1,
                frames,
                game.tick,
                game.units.len(),
                game.bodies.len()
            );
        }
    }
    drop(stdin);
    let status = ffmpeg.wait().map_err(|e| format!("ffmpeg wait: {e}"))?;
    let _ = std::fs::remove_file(&wav_path);
    if !status.success() {
        return Err(format!("ffmpeg failed with {status}"));
    }
    let collapses = game
        .events
        .iter()
        .filter(|e| matches!(e, zogcraft::sim::Event::Collapse { .. }))
        .count();
    let refolds = game
        .events
        .iter()
        .filter(|e| matches!(e, zogcraft::sim::Event::Refold { .. }))
        .count();
    let outcome = game
        .outcome
        .as_ref()
        .map(|o| format!("{:?} ({})", o.winner, o.reason))
        .unwrap_or_else(|| "running".to_string());
    println!(
        "zogcraft video: {frames} frames ({width}x{height} @ {fps} fps, {:.1}s) -> {} | ticks={} events={} collapses={} refolds={} outcome={} final_digest={}",
        frames as f32 / fps,
        out_mp4.display(),
        game.tick,
        game.events.len(),
        collapses,
        refolds,
        outcome,
        game.state_digest(),
    );
    Ok(())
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
    let Some(scenario) = args.scenario.clone() else {
        eprintln!("zogcraft: --scenario is required");
        return ExitCode::from(2);
    };
    let seed: ValleySeed = match load_json(&scenario) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("zogcraft: {e}");
            return ExitCode::from(2);
        }
    };
    let script: Script = match &args.script {
        Some(path) => match load_json(path) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("zogcraft: {e}");
                return ExitCode::from(2);
            }
        },
        None => Script::empty(),
    };
    if let Some(video) = args.video.clone() {
        return match run_video(seed, &script, &args, &video) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("zogcraft video: {e}");
                ExitCode::from(1)
            }
        };
    }
    let Some(ticks) = args.ticks else {
        eprintln!("zogcraft: --ticks is required");
        return ExitCode::from(2);
    };
    let rules = if args.war || args.window {
        MatchRules::war()
    } else {
        MatchRules::default()
    };
    let start = Instant::now();
    let (game, mut manifest): (Match, MatchManifest) =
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
    if let Some(still) = &args.still {
        let width = if args.width == 0 { 1280 } else { args.width };
        let height = if args.height == 0 { 720 } else { args.height };
        let camera = establishing_camera(&game.world);
        let view_start = Instant::now();
        match render_still(&game, camera, width, height, still) {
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
    if let Some(out) = &args.manifest {
        if let Some(parent) = out.parent() {
            if let Err(e) = std::fs::create_dir_all(parent) {
                eprintln!("zogcraft: create {}: {e}", parent.display());
                return ExitCode::from(1);
            }
        }
        match serde_json::to_vec_pretty(&manifest) {
            Ok(bytes) => {
                if let Err(e) = std::fs::write(out, bytes) {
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
