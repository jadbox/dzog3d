//! One display-budget controller.
//!
//! The renderer's scene, support, active set and provenance do not change with
//! the budget; only the number of field samples changes. The controller picks
//! the largest internal scale whose measured frame fits the target, so a
//! display tier is a consequence of the measured cost, not a second scene.

/// Adaptive internal-scale controller with multiplicative hysteresis.
///
/// A frame is observed in milliseconds. The scale moves by `sqrt(target / ema)`
/// once the smoothed error leaves a dead band, quantised to 1/32 so noise does
/// not shuffle the render target every frame.
#[derive(Clone, Debug)]
pub struct FrameBudget {
    target_ms: f64,
    scale: f32,
    min_scale: f32,
    max_scale: f32,
    ema_ms: f64,
    samples: u32,
    settle: u32,
    changes: u32,
}

impl FrameBudget {
    pub fn new(target_ms: f64) -> Self {
        Self {
            target_ms: target_ms.max(0.1),
            scale: 1.0,
            min_scale: 0.5,
            max_scale: 1.0,
            ema_ms: 0.0,
            samples: 0,
            settle: 0,
            changes: 0,
        }
    }

    /// The current scale, in `[min_scale, max_scale]`.
    pub fn scale(&self) -> f32 {
        self.scale
    }

    pub fn target_ms(&self) -> f64 {
        self.target_ms
    }

    /// Smoothed frame cost, or zero before the first sample.
    pub fn ema_ms(&self) -> f64 {
        self.ema_ms
    }

    pub fn changes(&self) -> u32 {
        self.changes
    }

    /// True when the smoothed cost is at or under the target, within the dead
    /// band. The band is one-sided: a frame above the deadline is never
    /// accepted as converged.
    pub fn converged(&self) -> bool {
        self.samples >= 8 && (1.0..=1.10).contains(&(self.target_ms / self.ema_ms.max(1e-6)))
    }

    /// Record one frame rendered at the current scale.
    pub fn observe(&mut self, frame_ms: f64) {
        if !frame_ms.is_finite() || frame_ms <= 0.0 {
            return;
        }
        if self.settle > 0 {
            self.settle -= 1;
            return;
        }
        let alpha = if self.samples < 8 { 0.5 } else { 0.15 };
        self.ema_ms = if self.samples == 0 {
            frame_ms
        } else {
            self.ema_ms * (1.0 - alpha) + frame_ms * alpha
        };
        self.samples += 1;
        if self.samples < 8 {
            return;
        }
        let ratio = self.target_ms / self.ema_ms.max(1e-6);
        if (1.0..=1.10).contains(&ratio) {
            return;
        }
        let next = (f64::from(self.scale) * ratio.sqrt())
            .clamp(f64::from(self.min_scale), f64::from(self.max_scale));
        let quantized = ((next * 32.0).round() / 32.0) as f32;
        if (quantized - self.scale).abs() < 1.0 / 64.0 {
            return;
        }
        self.scale = quantized;
        self.settle = 2;
        self.samples = 0;
        self.changes += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn budget_lowers_scale_when_frames_exceed_target() {
        let mut budget = FrameBudget::new(16.7);
        for _ in 0..40 {
            let scale = f64::from(budget.scale());
            budget.observe(26.0 * scale * scale);
        }
        assert!(budget.scale() < 1.0, "scale {}", budget.scale());
        assert_eq!(budget.scale(), 0.8125, "quantised step");
    }

    #[test]
    fn budget_does_not_churn_inside_the_dead_band() {
        let mut budget = FrameBudget::new(16.7);
        for _ in 0..120 {
            budget.observe(16.7);
        }
        assert_eq!(budget.scale(), 1.0);
        assert_eq!(budget.changes(), 0);
        assert!(budget.converged());
    }

    #[test]
    fn budget_raises_scale_when_frames_are_cheap() {
        let mut budget = FrameBudget::new(16.7);
        for _ in 0..40 {
            let scale = f64::from(budget.scale());
            budget.observe(26.0 * scale * scale);
        }
        let lowered = budget.scale();
        for _ in 0..240 {
            let scale = f64::from(budget.scale());
            budget.observe(9.0 * scale * scale);
        }
        assert!(
            budget.scale() > lowered,
            "{} -> {}",
            lowered,
            budget.scale()
        );
        assert!(budget.scale() <= 1.0);
    }
}
