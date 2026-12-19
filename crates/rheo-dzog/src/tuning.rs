//! Validated generic runtime tuning for measured appearance order extraction.
//!
//! These are algorithm knobs, not game/style parameters: defaults live in
//! Rust and are pinned by tests; a dev `--params` file may override them for
//! fast iteration without recompiling. Values are recorded in the run manifest.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AppearanceConfig {
    /// Maximum per-channel distance from the modal material colour when
    /// sampling a support band for its appearance order (0..255 units).
    pub order_filter_tolerance: f32,
    /// Clamp range for the 4x4 low-frequency field normalization gain.
    pub order_normalize_gain: [f32; 2],
    /// Minimum palette contrast (mean channel spread) for order activation.
    pub order_contrast_min: f32,
    /// Minimum non-dominant palette weight for order activation.
    pub order_nonbase_min: f32,
}

impl Default for AppearanceConfig {
    fn default() -> Self {
        Self {
            order_filter_tolerance: 55.0,
            order_normalize_gain: [0.25, 4.0],
            order_contrast_min: 0.05,
            order_nonbase_min: 0.10,
        }
    }
}

impl AppearanceConfig {
    pub fn validate(&self) -> Result<(), String> {
        if !self.order_filter_tolerance.is_finite() || self.order_filter_tolerance <= 0.0 {
            return Err("appearance.order_filter_tolerance must be finite and positive".into());
        }
        let [lo, hi] = self.order_normalize_gain;
        if !lo.is_finite() || !hi.is_finite() || lo <= 0.0 || hi < lo {
            return Err("appearance.order_normalize_gain must be finite 0 < min <= max".into());
        }
        if !self.order_contrast_min.is_finite() || self.order_contrast_min < 0.0 {
            return Err("appearance.order_contrast_min must be finite and non-negative".into());
        }
        if !self.order_nonbase_min.is_finite()
            || self.order_nonbase_min < 0.0
            || self.order_nonbase_min > 1.0
        {
            return Err("appearance.order_nonbase_min must be in [0, 1]".into());
        }
        Ok(())
    }
}
