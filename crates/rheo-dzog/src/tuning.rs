//! Validated generic runtime tuning for measured appearance order extraction.
//!
//! These are algorithm knobs, not game/style parameters: defaults live in
//! Rust and are pinned by tests; a dev `--params` file may override them for
//! fast iteration without recompiling. Values are recorded in the run manifest.

use serde::{Deserialize, Serialize};

/// Renderer-side synthesis style for a measured appearance order. Carried on
/// the CPU `SurfaceForm` row into the GPU form; defaults keep the compiled
/// shader behavior, while a dev `--params` file can tune it without rebuilding.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AppearanceOrderStyle {
    /// Cell scale multipliers for the order pattern (x, y); 1.0 = form scale.
    pub cell_scale: [f32; 2],
    /// How deeply mortar/joint seams darken the palette cells (0..1).
    pub seam_darkening: f32,
    /// Strength of the measured 4x4 luminance field modulation (0..2).
    pub field_strength: f32,
    /// Measured tone modulation blended into the synthesized palette (0..1).
    pub tone_mix: f32,
    /// Overall mix gain of the synthesized palette pattern (0..2).
    pub pattern_gain: f32,
    /// Sub-cell texel palette variation (0..1); adds pixel-art mottling.
    pub texel_mix: f32,
    /// Multiplier for measured organic edge/chip/joint irregularity (0..4).
    pub organic_scale: f32,
}

impl Default for AppearanceOrderStyle {
    fn default() -> Self {
        Self {
            cell_scale: [2.0, 2.0],
            seam_darkening: 0.72,
            field_strength: 1.0,
            tone_mix: 0.14,
            pattern_gain: 1.0,
            texel_mix: 0.0,
            organic_scale: 1.0,
        }
    }
}

impl AppearanceOrderStyle {
    pub fn validate(&self) -> Result<(), String> {
        if self
            .cell_scale
            .iter()
            .any(|v| !v.is_finite() || *v < 0.25 || *v > 4.0)
        {
            return Err("order style cell_scale must be finite in [0.25, 4]".into());
        }
        if !self.seam_darkening.is_finite() || !(0.0..=1.0).contains(&self.seam_darkening) {
            return Err("order style seam_darkening must be in [0, 1]".into());
        }
        if !self.field_strength.is_finite() || !(0.0..=2.0).contains(&self.field_strength) {
            return Err("order style field_strength must be in [0, 2]".into());
        }
        if !self.tone_mix.is_finite() || !(0.0..=1.0).contains(&self.tone_mix) {
            return Err("order style tone_mix must be in [0, 1]".into());
        }
        if !self.pattern_gain.is_finite() || !(0.0..=2.0).contains(&self.pattern_gain) {
            return Err("order style pattern_gain must be in [0, 2]".into());
        }
        if !self.texel_mix.is_finite() || !(0.0..=1.0).contains(&self.texel_mix) {
            return Err("order style texel_mix must be in [0, 1]".into());
        }
        if !self.organic_scale.is_finite() || !(0.0..=4.0).contains(&self.organic_scale) {
            return Err("order style organic_scale must be in [0, 4]".into());
        }
        Ok(())
    }

    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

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
    /// Use measured material albedo directly for order-carrying carriers
    /// instead of descriptor level/gain shaping.
    pub measured_order_direct_albedo: bool,
    /// Flat/fullbright captures carry display-referred order palettes; keep
    /// their absolute measured brightness/chroma instead of rescaling the
    /// palette to a de-lit scalar material albedo.
    pub order_palette_absolute: bool,
    /// Shared renderer synthesis style for measured order (copied onto forms).
    pub style: AppearanceOrderStyle,
    /// Normalized vertical band fractions [start, end] inside the world window
    /// for wall, floor and ceiling material/order measurement.
    pub wall_band: [f32; 2],
    pub floor_band: [f32; 2],
    pub ceiling_band: [f32; 2],
    /// Seed-feature-driven console banks, monitor stacks, banners and plinth
    /// dressing in inferred closure. Disable to keep only measured feature
    /// carriers (flush/source-shaped) for fast visual comparison.
    pub closure_dressing: bool,
    /// Measured feature/luminaire carriers. Disable only for surface-isolation
    /// diagnostics (which must never be used for promotion).
    pub feature_carriers: bool,
    /// Maximum wall-feature carrier protrusion in metres (flush/recess test).
    pub feature_wall_depth: f32,
    /// Blend measured support edge/contrast/bands into inferred SurfaceForm
    /// spatial statistics (0 = descriptor prior, 1 = measured).
    pub measured_spatial_blend: f32,
    /// Minimum reflectance roughness for inferred carriers (0 = measured).
    pub roughness_min: f32,
}

impl Default for AppearanceConfig {
    fn default() -> Self {
        Self {
            order_filter_tolerance: 55.0,
            order_normalize_gain: [0.25, 4.0],
            order_contrast_min: 0.05,
            order_nonbase_min: 0.10,
            measured_order_direct_albedo: true,
            order_palette_absolute: false,
            style: AppearanceOrderStyle::default(),
            wall_band: [0.30, 0.70],
            floor_band: [0.88, 1.00],
            ceiling_band: [0.00, 0.10],
            closure_dressing: true,
            feature_carriers: true,
            feature_wall_depth: 0.06,
            measured_spatial_blend: 0.0,
            roughness_min: 0.0,
        }
    }
}

impl AppearanceConfig {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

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
        self.style.validate()?;
        if !self.feature_wall_depth.is_finite()
            || self.feature_wall_depth < 0.002
            || self.feature_wall_depth > 0.25
        {
            return Err("appearance.feature_wall_depth must be in [0.002, 0.25]".into());
        }
        if !self.measured_spatial_blend.is_finite()
            || !(0.0..=1.0).contains(&self.measured_spatial_blend)
        {
            return Err("appearance.measured_spatial_blend must be in [0, 1]".into());
        }
        if !self.roughness_min.is_finite() || !(0.0..=1.0).contains(&self.roughness_min) {
            return Err("appearance.roughness_min must be in [0, 1]".into());
        }
        for (name, band) in [
            ("wall_band", self.wall_band),
            ("floor_band", self.floor_band),
            ("ceiling_band", self.ceiling_band),
        ] {
            if !band[0].is_finite()
                || !band[1].is_finite()
                || band[0] < 0.0
                || band[1] > 1.0
                || band[0] >= band[1]
            {
                return Err(format!(
                    "appearance.{name} must be finite 0 <= start < end <= 1"
                ));
            }
        }
        Ok(())
    }
}
