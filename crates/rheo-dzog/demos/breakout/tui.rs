//! Terminal input and ASCII rendering for the Breakout demo.

use std::io::{self, IsTerminal, Read, Write};
use std::process::Command;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use rheo_dzog::breakout::{Breakout, DT, PaddleInput, Phase, WORLD_H, WORLD_W};

#[derive(Clone, Copy, Debug)]
pub enum Key {
    Left,
    Right,
    Launch,
    Quit,
}

pub fn spawn_input() -> Result<(Receiver<Key>, thread::JoinHandle<()>), String> {
    let (sender, receiver) = mpsc::channel();
    let handle = thread::spawn(move || {
        let mut stdin = io::stdin();
        loop {
            let mut byte = [0u8; 1];
            if stdin.read(&mut byte).unwrap_or(0) == 0 {
                break;
            }
            let key = match byte[0] {
                b'a' | b'A' => Some(Key::Left),
                b'd' | b'D' => Some(Key::Right),
                b' ' => Some(Key::Launch),
                b'q' | b'Q' | 3 => Some(Key::Quit),
                0x1b => {
                    let mut sequence = [0u8; 2];
                    if stdin.read_exact(&mut sequence).is_ok() {
                        match sequence {
                            [b'[', b'D'] => Some(Key::Left),
                            [b'[', b'C'] => Some(Key::Right),
                            _ => None,
                        }
                    } else {
                        None
                    }
                }
                _ => None,
            };
            if let Some(key) = key
                && sender.send(key).is_err()
            {
                break;
            }
        }
    });
    Ok((receiver, handle))
}

pub struct Terminal {
    raw: bool,
    width: usize,
    height: usize,
}

impl Terminal {
    pub fn new() -> Result<Self, String> {
        if !io::stdin().is_terminal() {
            return Err("stdin is not a terminal".into());
        }
        let status = Command::new("stty")
            .args(["raw", "-echo"])
            .status()
            .map_err(|error| format!("stty failed: {error}"))?;
        if !status.success() {
            return Err("stty could not set raw mode".into());
        }
        print!("\x1b[?25l\x1b[2J\x1b[H");
        io::stdout().flush().ok();
        let (width, height) = terminal_size();
        Ok(Self {
            raw: true,
            width,
            height,
        })
    }

    pub fn size(&self) -> (usize, usize) {
        (self.width, self.height)
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        print!("\x1b[?25h\x1b[0m\x1b[2J\x1b[H");
        io::stdout().flush().ok();
        if self.raw {
            let _ = Command::new("stty").arg("sane").status();
        }
    }
}

fn terminal_size() -> (usize, usize) {
    let output = Command::new("stty").arg("size").output();
    if let Ok(output) = output
        && output.status.success()
    {
        let text = String::from_utf8_lossy(&output.stdout);
        let mut parts = text.split_whitespace();
        if let (Some(rows), Some(cols)) = (parts.next(), parts.next())
            && let (Ok(rows), Ok(cols)) = (rows.parse(), cols.parse())
        {
            return (cols, rows);
        }
    }
    (80, 24)
}

pub fn run(game: &mut Breakout, keys: &Receiver<Key>, terminal: &Terminal) -> Result<(), String> {
    let mut input = PaddleInput::default();
    let mut quit = false;
    let mut accumulator = 0.0f64;
    let mut last = Instant::now();
    let mut last_render = Instant::now() - Duration::from_secs(1);
    let mut finished_at: Option<Instant> = None;
    while !quit {
        while let Ok(key) = keys.try_recv() {
            match key {
                Key::Left => input.direction = -1.0,
                Key::Right => input.direction = 1.0,
                Key::Launch => input.launch = true,
                Key::Quit => quit = true,
            }
        }
        let now = Instant::now();
        accumulator += (now - last).as_secs_f64();
        last = now;
        while accumulator >= f64::from(DT) {
            game.step(input)
                .map_err(|error| format!("step failed: {error}"))?;
            input.launch = false;
            accumulator -= f64::from(DT);
        }
        if now.duration_since(last_render) >= Duration::from_millis(33) {
            render(game, terminal)?;
            last_render = now;
        }
        if matches!(game.phase, Phase::Won | Phase::Lost) {
            if let Some(finished) = finished_at {
                if now.duration_since(finished) > Duration::from_secs(2) {
                    quit = true;
                }
            } else {
                finished_at = Some(now);
            }
        }
        thread::sleep(Duration::from_millis(1));
    }
    Ok(())
}

fn render(game: &Breakout, terminal: &Terminal) -> Result<(), String> {
    let (cols, rows) = terminal.size();
    let cols = cols.max(40);
    let rows = rows.max(16);
    let play_w = cols - 2;
    let play_h = rows - 3;
    let mut canvas = vec![vec![' '; play_w]; play_h];

    for (sy, row) in canvas.iter_mut().enumerate() {
        for (sx, cell) in row.iter_mut().enumerate() {
            let x = (sx as f32 + 0.5) / play_w as f32 * WORLD_W;
            let y = (sy as f32 + 0.5) / play_h as f32 * WORLD_H;
            let density = game.density_at(x, y);
            *cell = if density > 0.2 {
                '*'
            } else if density > 0.03 {
                ':'
            } else {
                ' '
            };
        }
    }

    let to_cell = |x: f32, y: f32| -> (usize, usize) {
        let sx = ((x / WORLD_W) * play_w as f32).clamp(0.0, (play_w - 1) as f32) as usize;
        let sy = ((y / WORLD_H) * play_h as f32).clamp(0.0, (play_h - 1) as f32) as usize;
        (sx, sy)
    };
    for brick in &game.bricks {
        if !brick.alive {
            continue;
        }
        let (x0, y0) = to_cell(brick.min[0], brick.min[1]);
        let (x1, y1) = to_cell(brick.max[0], brick.max[1]);
        for row in &mut canvas[y0..=y1] {
            for cell in &mut row[x0..=x1] {
                *cell = '#';
            }
        }
    }
    let (paddle_min, paddle_max) = game.paddle_rect();
    let (px0, py0) = to_cell(paddle_min[0], paddle_min[1]);
    let (px1, py1) = to_cell(paddle_max[0], paddle_max[1]);
    for row in &mut canvas[py0..=py1] {
        for cell in &mut row[px0..=px1] {
            *cell = '=';
        }
    }
    let (bx, by) = to_cell(game.ball[0], game.ball[1]);
    canvas[by][bx.min(play_w - 1)] = '@';

    let status = match game.phase {
        Phase::Ready => "READY",
        Phase::Playing => "PLAY",
        Phase::Won => "WIN",
        Phase::Lost => "LOSE",
    };
    let mut output = String::new();
    output.push_str("\x1b[H");
    output.push_str(&format!(
        "BREAKOUT {status}  score {}/{}  lives {}  bounces {}  peak {:.2}\r\n",
        game.score,
        game.bricks.len(),
        game.lives,
        game.bounces,
        game.last_peak()
    ));
    output.push_str(&format!(
        "norm {:.3}  energy {:.3}  field {:#x}  [a/d] move  [space] launch  [q] quit\r\n",
        game.norm(),
        game.energy(),
        game.field_digest
    ));
    for row in canvas {
        for cell in row {
            match cell {
                '#' => output.push_str("\x1b[32m#\x1b[0m"),
                '=' => output.push_str("\x1b[36m=\x1b[0m"),
                '@' => output.push_str("\x1b[33m@\x1b[0m"),
                '*' => output.push_str("\x1b[34m*\x1b[0m"),
                ':' => output.push_str("\x1b[90m:\x1b[0m"),
                other => output.push(other),
            }
        }
        output.push_str("\x1b[K\r\n");
    }
    output.push_str("\x1b[J");
    print!("{output}");
    io::stdout().flush().map_err(|error| error.to_string())
}
