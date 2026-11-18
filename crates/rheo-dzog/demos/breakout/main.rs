//! Isolated dzog Breakout demo.
//!
//! `cargo run -p rheo-dzog --example breakout`
//! `cargo run -p rheo-dzog --example breakout -- --bot --headless --frames 20000`

mod tui;

use std::io::IsTerminal;
use std::process::ExitCode;

use rheo_dzog::breakout::{Breakout, PaddleInput, Phase, bot_input};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let headless = args.iter().any(|arg| arg == "--headless");
    let bot_mode = args.iter().any(|arg| arg == "--bot");
    let frames = args
        .iter()
        .position(|arg| arg == "--frames")
        .and_then(|index| args.get(index + 1))
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(if bot_mode { 20_000 } else { 0 });

    if headless || (bot_mode && !std::io::stdin().is_terminal()) {
        return run_headless(bot_mode, frames);
    }
    if bot_mode {
        return run_headless(true, frames);
    }
    run_tui()
}

fn run_headless(bot_mode: bool, max_frames: u64) -> ExitCode {
    let mut game = match Breakout::new() {
        Ok(game) => game,
        Err(error) => {
            eprintln!("breakout: {error}");
            return ExitCode::from(2);
        }
    };
    let mut ticks = 0u64;
    while ticks < max_frames && !matches!(game.phase, Phase::Won | Phase::Lost) {
        let input = if bot_mode {
            bot_input(&game)
        } else {
            PaddleInput::default()
        };
        if let Err(error) = game.step(input) {
            eprintln!("breakout: {error}");
            return ExitCode::from(2);
        }
        ticks += 1;
    }
    println!(
        "breakout {}: score {}/{} lives {} ticks {} bounces {} phase {:?} field {:#x}",
        if bot_mode { "bot" } else { "idle" },
        game.score,
        game.bricks.len(),
        game.lives,
        ticks,
        game.bounces,
        game.phase,
        game.field_digest
    );
    match game.phase {
        Phase::Won => ExitCode::SUCCESS,
        Phase::Lost => ExitCode::from(1),
        _ => ExitCode::from(3),
    }
}

fn run_tui() -> ExitCode {
    let mut game = match Breakout::new() {
        Ok(game) => game,
        Err(error) => {
            eprintln!("breakout: {error}");
            return ExitCode::from(2);
        }
    };
    let terminal = match tui::Terminal::new() {
        Ok(terminal) => terminal,
        Err(error) => {
            eprintln!("breakout: {error}; falling back to headless bot");
            return run_headless(true, 20_000);
        }
    };
    let (keys, _reader) = match tui::spawn_input() {
        Ok(pair) => pair,
        Err(error) => {
            eprintln!("breakout: {error}");
            return ExitCode::from(2);
        }
    };
    let result = tui::run(&mut game, &keys, &terminal);
    drop(terminal);
    match result {
        Ok(()) => match game.phase {
            Phase::Won => ExitCode::SUCCESS,
            Phase::Lost => ExitCode::from(1),
            _ => ExitCode::SUCCESS,
        },
        Err(error) => {
            eprintln!("breakout: {error}");
            ExitCode::from(2)
        }
    }
}
