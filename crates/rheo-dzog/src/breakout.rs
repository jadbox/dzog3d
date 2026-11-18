//! Breakout game state over one dzog GPE field.
//!
//! The ball is a wave packet carried by a `GpeField`. Brick collisions are
//! accepted only when the field density inside the brick exceeds a threshold;
//! a destroyed brick removes its region from the field and reflects the ball.
//! Presentation owns the window; this module owns the game law.

use crate::{GpeConfig, GpeField, GpeIntegrator};

pub const WORLD_W: f32 = 16.0;
pub const WORLD_H: f32 = 12.0;
pub const DT: f32 = 1.0 / 120.0;
pub const BALL_RADIUS: f32 = 0.16;
pub const BALL_SPEED: f32 = 7.0;
pub const PADDLE_W: f32 = 2.6;
pub const PADDLE_H: f32 = 0.35;
pub const PADDLE_Y: f32 = 11.0;
pub const PADDLE_SPEED: f32 = 15.0;
pub const BRICK_COLS: usize = 10;
pub const BRICK_ROWS: usize = 5;

const DIMS: [usize; 3] = [80, 60, 1];
const DX: f32 = WORLD_W / DIMS[0] as f32;
const FIELD_DT: f32 = 0.008;
const SUBSTEPS: usize = 1;
const PACKET_SIGMA: f32 = 0.5;
const PACKET_AMPLITUDE: f32 = 0.8;
const BRICK_DENSITY_THRESHOLD: f32 = 0.05;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Ready,
    Playing,
    Won,
    Lost,
}

#[derive(Clone, Copy, Debug)]
pub struct Brick {
    pub min: [f32; 2],
    pub max: [f32; 2],
    pub alive: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PaddleInput {
    /// -1 left, +1 right.
    pub direction: f32,
    pub launch: bool,
}

pub struct Breakout {
    pub field: GpeField,
    integrator: GpeIntegrator,
    pub ball: [f32; 2],
    pub velocity: [f32; 2],
    pub paddle_x: f32,
    pub bricks: Vec<Brick>,
    pub score: usize,
    pub lives: u8,
    pub phase: Phase,
    pub tick: u64,
    pub bounces: u32,
    pub launch_at: u64,
    pub field_digest: u64,
    last_peak: f32,
}

impl Breakout {
    pub fn new() -> Result<Self, String> {
        let mut config = GpeConfig::new(DIMS, [DX; 3], FIELD_DT, 1.0)?;
        config.periodic = false;
        let field = GpeField::new(config)?;
        let integrator = GpeIntegrator::new(field.len());
        let paddle_x = WORLD_W / 2.0 - PADDLE_W / 2.0;
        let bricks = Self::make_bricks();
        let mut game = Self {
            field,
            integrator,
            ball: [WORLD_W / 2.0, PADDLE_Y - 0.45],
            velocity: [0.0, 0.0],
            paddle_x,
            bricks,
            score: 0,
            lives: 3,
            phase: Phase::Ready,
            tick: 0,
            bounces: 0,
            launch_at: 120,
            field_digest: 0,
            last_peak: 0.0,
        };
        game.set_border_potential();
        game.advance_field()?;
        Ok(game)
    }

    fn make_bricks() -> Vec<Brick> {
        let mut bricks = Vec::with_capacity(BRICK_COLS * BRICK_ROWS);
        let width = 1.35;
        let height = 0.5;
        let gap_x = 0.12;
        let gap_y = 0.16;
        let start_x = 0.55;
        let start_y = 1.0;
        for row in 0..BRICK_ROWS {
            for col in 0..BRICK_COLS {
                let x = start_x + col as f32 * (width + gap_x);
                let y = start_y + row as f32 * (height + gap_y);
                bricks.push(Brick {
                    min: [x, y],
                    max: [x + width, y + height],
                    alive: true,
                });
            }
        }
        bricks
    }

    fn set_border_potential(&mut self) {
        let dims = self.field.config.dims;
        for y in 0..dims[1] {
            for x in 0..dims[0] {
                let border = x < 2 || y < 2 || x + 2 >= dims[0] || y + 2 >= dims[1];
                let index = (y * dims[0] + x) * dims[2];
                self.field.potential[index] = if border { 20.0 } else { 0.0 };
            }
        }
    }

    fn advance_field(&mut self) -> Result<(), String> {
        self.field.gaussian(
            [self.ball[0], self.ball[1], 0.0],
            PACKET_SIGMA,
            PACKET_AMPLITUDE,
        );
        self.field.boost([self.velocity[0], self.velocity[1], 0.0]);
        for _ in 0..SUBSTEPS {
            self.integrator.step(&mut self.field)?;
        }
        self.field_digest = self.field.digest();
        Ok(())
    }

    pub fn field_peak(&self, min: [f32; 2], max: [f32; 2]) -> f32 {
        let dims = self.field.config.dims;
        let x0 = ((min[0] / DX).floor() as i64).clamp(0, dims[0] as i64 - 1) as usize;
        let x1 = ((max[0] / DX).ceil() as i64).clamp(0, dims[0] as i64 - 1) as usize;
        let y0 = ((min[1] / DX).floor() as i64).clamp(0, dims[1] as i64 - 1) as usize;
        let y1 = ((max[1] / DX).ceil() as i64).clamp(0, dims[1] as i64 - 1) as usize;
        let mut peak = 0.0f32;
        for y in y0..=y1 {
            for x in x0..=x1 {
                let index = (y * dims[0] + x) * dims[2];
                let density = self.field.re[index] * self.field.re[index]
                    + self.field.im[index] * self.field.im[index];
                peak = peak.max(density);
            }
        }
        peak
    }

    pub fn density_at(&self, x: f32, y: f32) -> f32 {
        let dims = self.field.config.dims;
        let ix = ((x / DX) as i64).clamp(0, dims[0] as i64 - 1) as usize;
        let iy = ((y / DX) as i64).clamp(0, dims[1] as i64 - 1) as usize;
        let index = (iy * dims[0] + ix) * dims[2];
        self.field.re[index] * self.field.re[index] + self.field.im[index] * self.field.im[index]
    }

    pub fn paddle_rect(&self) -> ([f32; 2], [f32; 2]) {
        (
            [self.paddle_x, PADDLE_Y],
            [self.paddle_x + PADDLE_W, PADDLE_Y + PADDLE_H],
        )
    }

    pub fn step(&mut self, input: PaddleInput) -> Result<(), String> {
        if matches!(self.phase, Phase::Won | Phase::Lost) {
            return Ok(());
        }
        self.tick += 1;
        let direction = input.direction.clamp(-1.0, 1.0);
        self.paddle_x =
            (self.paddle_x + direction * PADDLE_SPEED * DT).clamp(0.0, WORLD_W - PADDLE_W);

        if self.phase == Phase::Ready {
            self.ball = [self.paddle_x + PADDLE_W / 2.0, PADDLE_Y - 0.45];
            self.velocity = [0.0, 0.0];
            if input.launch || self.tick >= self.launch_at {
                self.phase = Phase::Playing;
                self.velocity = [0.0, -BALL_SPEED];
            } else {
                self.advance_field()?;
                return Ok(());
            }
        }

        self.ball[0] += self.velocity[0] * DT;
        self.ball[1] += self.velocity[1] * DT;

        if self.ball[0] < BALL_RADIUS {
            self.ball[0] = BALL_RADIUS;
            self.velocity[0] = self.velocity[0].abs();
            self.bounces += 1;
        } else if self.ball[0] > WORLD_W - BALL_RADIUS {
            self.ball[0] = WORLD_W - BALL_RADIUS;
            self.velocity[0] = -self.velocity[0].abs();
            self.bounces += 1;
        }
        if self.ball[1] < BALL_RADIUS {
            self.ball[1] = BALL_RADIUS;
            self.velocity[1] = self.velocity[1].abs();
            self.bounces += 1;
        }

        self.advance_field()?;

        let mut hits = Vec::new();
        for (index, brick) in self.bricks.iter().enumerate() {
            if !brick.alive {
                continue;
            }
            let overlaps = self.ball[0] + BALL_RADIUS > brick.min[0]
                && self.ball[0] - BALL_RADIUS < brick.max[0]
                && self.ball[1] + BALL_RADIUS > brick.min[1]
                && self.ball[1] - BALL_RADIUS < brick.max[1];
            if overlaps && self.field_peak(brick.min, brick.max) > BRICK_DENSITY_THRESHOLD {
                hits.push(index);
            }
        }
        if !hits.is_empty() {
            let first = hits[0];
            let rect = self.bricks[first];
            for index in hits {
                self.bricks[index].alive = false;
                self.score += 1;
            }
            self.reflect_from_rect(rect);
            self.bounces += 1;
            self.advance_field()?;
        }

        let (paddle_min, paddle_max) = self.paddle_rect();
        let paddle_overlap = self.ball[0] + BALL_RADIUS > paddle_min[0]
            && self.ball[0] - BALL_RADIUS < paddle_max[0]
            && self.ball[1] + BALL_RADIUS >= paddle_min[1]
            && self.ball[1] - BALL_RADIUS < paddle_max[1];
        if paddle_overlap
            && self.velocity[1] > 0.0
            && self.field_peak(
                [paddle_min[0], PADDLE_Y - 0.2],
                [paddle_max[0], paddle_max[1]],
            ) > BRICK_DENSITY_THRESHOLD
        {
            let center = self.paddle_x + PADDLE_W / 2.0;
            let offset = ((self.ball[0] - center) / (PADDLE_W / 2.0)).clamp(-1.0, 1.0);
            let mut angle = offset * 0.95;
            if angle.abs() < 0.12 {
                angle = if self.bounces.is_multiple_of(2) {
                    0.12
                } else {
                    -0.12
                };
            }
            self.velocity = [BALL_SPEED * angle.sin(), -BALL_SPEED * angle.cos()];
            self.ball[1] = PADDLE_Y - BALL_RADIUS - 0.001;
            self.bounces += 1;
            self.advance_field()?;
        }

        if self.ball[1] > WORLD_H + 0.5 {
            self.lives = self.lives.saturating_sub(1);
            if self.lives == 0 {
                self.phase = Phase::Lost;
            } else {
                self.phase = Phase::Ready;
                self.ball = [self.paddle_x + PADDLE_W / 2.0, PADDLE_Y - 0.45];
                self.velocity = [0.0, 0.0];
                self.launch_at = self.tick + 120;
                self.advance_field()?;
            }
        }

        if self.score == self.bricks.len() {
            self.phase = Phase::Won;
        }
        self.last_peak = self.field_peak(
            [self.ball[0] - 0.5, self.ball[1] - 0.5],
            [self.ball[0] + 0.5, self.ball[1] + 0.5],
        );
        Ok(())
    }

    fn reflect_from_rect(&mut self, rect: Brick) {
        let center = [
            (rect.min[0] + rect.max[0]) / 2.0,
            (rect.min[1] + rect.max[1]) / 2.0,
        ];
        let half = [
            (rect.max[0] - rect.min[0]) / 2.0 + BALL_RADIUS,
            (rect.max[1] - rect.min[1]) / 2.0 + BALL_RADIUS,
        ];
        let dx = self.ball[0] - center[0];
        let dy = self.ball[1] - center[1];
        let overlap_x = half[0] - dx.abs();
        let overlap_y = half[1] - dy.abs();
        if overlap_x < overlap_y {
            let sign = if dx >= 0.0 { 1.0 } else { -1.0 };
            self.velocity[0] = sign * BALL_SPEED;
            self.ball[0] = center[0] + sign * half[0];
        } else {
            let sign = if dy >= 0.0 { 1.0 } else { -1.0 };
            self.velocity[1] = sign * BALL_SPEED;
            self.ball[1] = center[1] + sign * half[1];
        }
        let speed = (self.velocity[0] * self.velocity[0] + self.velocity[1] * self.velocity[1])
            .sqrt()
            .max(1.0e-6);
        self.velocity[0] *= BALL_SPEED / speed;
        self.velocity[1] *= BALL_SPEED / speed;
    }

    pub fn norm(&self) -> f32 {
        self.field.norm()
    }

    pub fn energy(&self) -> f32 {
        self.field.energy()
    }

    pub fn last_peak(&self) -> f32 {
        self.last_peak
    }
}

/// Deterministic paddle policy for the Breakout demo.
pub fn bot_input(game: &Breakout) -> PaddleInput {
    if game.phase == Phase::Ready {
        return PaddleInput {
            direction: 0.0,
            launch: true,
        };
    }
    let target = if game.velocity[1] > 0.1 {
        let ticks = (PADDLE_Y - game.ball[1]) / game.velocity[1];
        let mut x = game.ball[0] + game.velocity[0] * ticks;
        let span = 2.0 * WORLD_W;
        x = x.rem_euclid(span);
        if x > WORLD_W {
            x = span - x;
        }
        x - PADDLE_W / 2.0
    } else {
        WORLD_W / 2.0 - PADDLE_W / 2.0
    };
    PaddleInput {
        direction: ((target - game.paddle_x) / 0.4).clamp(-1.0, 1.0),
        launch: false,
    }
}
