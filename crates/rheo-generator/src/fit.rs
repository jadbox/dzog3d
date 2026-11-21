//! Coarse-to-fine fitting: the image is the evidence, the renderer is the
//! oracle, the seed is the hypothesis.
//!
//! The search is deliberately simple and inspectable: coordinate descent with
//! a shrinking step. Each accepted move is recorded, so the demo can show what
//! the image actually constrained.

use crate::image::{Score, Target};
use crate::render::Oracle;
use crate::seed::{CorridorSeed, FIT_PARAMS};

pub const FIT_W: u32 = 320;
pub const FIT_H: u32 = 180;

#[derive(Clone, Debug)]
pub struct FitResult {
    pub seed: CorridorSeed,
    pub initial: Score,
    pub fitted: Score,
    /// One line per accepted move: parameter name and new total.
    pub history: Vec<(String, f64)>,
}

pub fn fit(
    oracle: &mut Oracle,
    target: &Target,
    start: &CorridorSeed,
    passes: u32,
) -> Result<FitResult, String> {
    let mut seed = *start;
    let initial = evaluate(oracle, target, &seed)?;
    let mut best = initial;
    let mut history = Vec::new();
    for pass in 0..passes {
        let shrink = 0.5f32.powi(pass as i32);
        for param in FIT_PARAMS {
            let step = param.step() * shrink;
            let base = seed.get(param);
            for sign in [-1.0f32, 1.0] {
                let mut candidate = seed;
                candidate.set(param, base + sign * step);
                if (candidate.get(param) - base).abs() < 1.0e-6 {
                    continue;
                }
                let score = evaluate(oracle, target, &candidate)?;
                if score.total < best.total {
                    best = score;
                    seed = candidate;
                    history.push((param.name().to_string(), score.total));
                }
            }
        }
    }
    Ok(FitResult {
        seed,
        initial,
        fitted: best,
        history,
    })
}

fn evaluate(
    oracle: &mut Oracle,
    target: &Target,
    seed: &CorridorSeed,
) -> Result<Score, String> {
    let pixels = oracle.render(seed, FIT_W, FIT_H)?;
    Ok(target.score(&pixels, FIT_W, FIT_H))
}

/// One-line description of the fitted seed, for the metrics file.
pub fn describe(seed: &CorridorSeed) -> String {
    FIT_PARAMS
        .iter()
        .map(|param| format!("{}={:.4}", param.name(), seed.get(*param)))
        .collect::<Vec<_>>()
        .join(" ")
}
