//! One appearance relation for every channel.
//!
//! A channel is a residual on the support (heat, wetness, fuel, stress, damage,
//! charge, radiation). The renderer must not learn about channels: it learns
//! about *a projection* from a normalized residual to an emission addition and
//! an albedo multiplier. Each channel supplies its own law as data; the code
//! path is the same, so a new channel never adds a shading branch.

/// How one channel looks. Heat, wetness and damage differ only here.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AppearanceLaw {
    /// Emission added at full residual, in the same units the material's own
    /// emission uses.
    pub emission: [f32; 3],
    /// Albedo multiplier at full residual. `[1, 1, 1]` leaves the surface's
    /// colour untouched.
    pub tint: [f32; 3],
    /// Residual below this is invisible, so a barely-conditioned cell does not
    /// shimmer. Residual above `1` saturates.
    pub floor: f32,
}

impl Default for AppearanceLaw {
    fn default() -> Self {
        Self {
            emission: [0.0; 3],
            tint: [1.0; 3],
            floor: 0.02,
        }
    }
}

impl AppearanceLaw {
    /// The neutral law: a channel that is tracked but not shown.
    pub const HIDDEN: Self = Self {
        emission: [0.0; 3],
        tint: [1.0; 3],
        floor: 1.0,
    };

    /// A hot section glows and darkens its own colour: emission rises with the
    /// residual while the albedo keeps its hue.
    pub fn heat(emission: [f32; 3], tint: [f32; 3]) -> Self {
        Self {
            emission,
            tint,
            floor: 0.02,
        }
    }
}

/// The projected appearance of one surface sample.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Appearance {
    pub emission: [f32; 3],
    pub albedo: [f32; 3],
}

impl Appearance {
    pub const NEUTRAL: Self = Self {
        emission: [0.0; 3],
        albedo: [1.0; 3],
    };
}

/// Project one normalized residual through one law. This is the whole relation:
/// no channel name, no per-channel branch, no second accumulator.
pub fn project(residual: f32, law: AppearanceLaw) -> Appearance {
    if !residual.is_finite() || residual <= law.floor {
        return Appearance::NEUTRAL;
    }
    let weight = ((residual - law.floor) / (1.0 - law.floor).max(1.0e-6)).clamp(0.0, 1.0);
    Appearance {
        emission: [
            law.emission[0].max(0.0) * weight,
            law.emission[1].max(0.0) * weight,
            law.emission[2].max(0.0) * weight,
        ],
        albedo: [
            1.0 + (law.tint[0].max(0.0) - 1.0) * weight,
            1.0 + (law.tint[1].max(0.0) - 1.0) * weight,
            1.0 + (law.tint[2].max(0.0) - 1.0) * weight,
        ],
    }
}

/// Apply a projected appearance to one observed surface record. The albedo and
/// emission are the fields the renderer already reads, so every channel writes
/// through the same two channels of appearance.
pub fn apply(appearance: Appearance, albedo: [f32; 3], emission: f32) -> ([f32; 3], f32) {
    (
        [
            (albedo[0] * appearance.albedo[0]).clamp(0.0, 1.0),
            (albedo[1] * appearance.albedo[1]).clamp(0.0, 1.0),
            (albedo[2] * appearance.albedo[2]).clamp(0.0, 1.0),
        ],
        (emission
            + (appearance.emission[0] + appearance.emission[1] + appearance.emission[2]) / 3.0)
            .clamp(0.0, 64.0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zero_residual_is_the_identity() {
        let law = AppearanceLaw::heat([1.0, 0.4, 0.1], [0.9, 0.9, 0.9]);
        assert_eq!(project(0.0, law), Appearance::NEUTRAL);
        assert_eq!(project(0.5 * law.floor, law), Appearance::NEUTRAL);
    }

    #[test]
    fn the_projection_is_monotone_and_saturates() {
        let law = AppearanceLaw::heat([1.0, 0.4, 0.1], [0.9, 0.9, 0.9]);
        let warm = project(0.5, law);
        let hot = project(1.0, law);
        assert!(hot.emission[0] > warm.emission[0]);
        assert_eq!(
            project(2.0, law),
            project(1.0, law),
            "residual above one saturates"
        );
        assert!(hot.albedo[0] < 1.0, "the tint darkens toward the law");
    }

    #[test]
    fn one_law_serves_every_channel() {
        // The same projection call, two laws: no channel branch in the path.
        let heat = AppearanceLaw::heat([1.0, 0.3, 0.0], [1.0, 0.8, 0.6]);
        let wet = AppearanceLaw::heat([0.0, 0.0, 0.05], [0.7, 0.8, 1.0]);
        let a = project(0.6, heat);
        let b = project(0.6, wet);
        assert_ne!(a, b, "laws differ");
        assert!(a.emission[0] > b.emission[0]);
        assert!(b.albedo[2] > a.albedo[2]);
    }

    #[test]
    fn the_hidden_law_never_shows() {
        let hidden = AppearanceLaw::HIDDEN;
        assert_eq!(project(1.0, hidden), Appearance::NEUTRAL);
    }

    #[test]
    fn apply_stays_inside_the_renderer_channels() {
        let law = AppearanceLaw::heat([2.0, 1.0, 0.5], [0.5, 0.5, 0.5]);
        let (albedo, emission) = apply(project(1.0, law), [0.8, 0.8, 0.8], 0.0);
        assert!(albedo.iter().all(|value| (0.0..=1.0).contains(value)));
        assert!(emission > 0.0);
    }
}
