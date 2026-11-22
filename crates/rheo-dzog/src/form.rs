//! One normalized form operator for the field.
//!
//! Hiley's active information is form, not magnitude: the response depends on
//! the local shape of a relation and is invariant under a uniform rescaling of
//! its amplitude. Every consumer projects the same operator:
//!
//! - GPE pressure envelope -> Bohm-Hiley form probe and guidance;
//! - refractive boundary height -> caustic focus;
//! - shell strain / medium density / damage gradients -> the same sample.
//!
//! The operator is a measurement. It is not a new field, a pass, or a force.

/// One normalized sample of a scalar relation.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FormSample {
    pub value: f32,
    pub gradient: [f32; 3],
    pub laplacian: f32,
    /// `-laplacian / (|value| + eps)`: the regularized Bohm-Hiley form.
    pub curvature: f32,
}

impl FormSample {
    /// Unit direction of increasing form. Zero at a flat sample.
    pub fn direction(self) -> [f32; 3] {
        let length = (self.gradient[0] * self.gradient[0]
            + self.gradient[1] * self.gradient[1]
            + self.gradient[2] * self.gradient[2])
            .sqrt();
        if length <= 1.0e-12 {
            [0.0; 3]
        } else {
            [
                self.gradient[0] / length,
                self.gradient[1] / length,
                self.gradient[2] / length,
            ]
        }
    }

    /// A scale-free focus weight in `[0.25, 2.0]`. A flat relation is 1;
    /// concentrating curvature brightens, diverging curvature dims.
    pub fn focus(self) -> f32 {
        (1.0 + self.curvature).clamp(0.25, 2.0)
    }
}

/// One axis of a finite-difference form sample. `spacing <= 0` means the axis
/// is a section and does not contribute.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FormAxis {
    pub left: f32,
    pub right: f32,
    pub spacing: f32,
}

impl FormAxis {
    pub fn new(left: f32, right: f32, spacing: f32) -> Self {
        Self {
            left,
            right,
            spacing,
        }
    }
}

/// Sample one scalar relation from three axis stencils. The result is
/// invariant under `value -> c * value` for any `c > 0`.
pub fn sample(center: f32, axes: [Option<FormAxis>; 3], eps: f32) -> FormSample {
    let eps = eps.max(1.0e-12);
    let mut gradient = [0.0; 3];
    let mut laplacian = 0.0;
    let mut count = 0;
    for (index, axis) in axes.into_iter().enumerate() {
        let Some(axis) = axis else {
            continue;
        };
        if !axis.spacing.is_finite() || axis.spacing <= 0.0 {
            continue;
        }
        gradient[index] = (axis.right - axis.left) / (2.0 * axis.spacing);
        laplacian += (axis.left + axis.right - 2.0 * center) / (axis.spacing * axis.spacing);
        count += 1;
    }
    let curvature = if count == 0 {
        0.0
    } else {
        -laplacian / center.abs().max(eps)
    };
    FormSample {
        value: center,
        gradient,
        laplacian,
        curvature,
    }
}

/// Sample a continuous scalar relation by central differences.
pub fn sample_at<F>(p: [f32; 3], spacing: [f32; 3], eps: f32, field: F) -> FormSample
where
    F: Fn([f32; 3]) -> f32,
{
    let mut axes = [None; 3];
    for axis in 0..3 {
        let d = spacing[axis];
        if !d.is_finite() || d <= 0.0 {
            continue;
        }
        let mut lo = p;
        let mut hi = p;
        lo[axis] -= d;
        hi[axis] += d;
        axes[axis] = Some(FormAxis::new(field(lo), field(hi), d));
    }
    sample(field(p), axes, eps)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uniform_amplitude_scaling_leaves_form_invariant() {
        let axes = [
            Some(FormAxis::new(0.8, 1.2, 0.1)),
            Some(FormAxis::new(0.9, 1.1, 0.1)),
            Some(FormAxis::new(0.7, 1.3, 0.1)),
        ];
        let a = sample(1.0, axes, 1.0e-6);
        let b = sample(
            7.0,
            axes.map(|axis| axis.map(|a| FormAxis::new(a.left * 7.0, a.right * 7.0, a.spacing))),
            7.0e-6,
        );
        assert!((a.curvature - b.curvature).abs() < 1.0e-5);
        assert!((a.direction()[0] - b.direction()[0]).abs() < 1.0e-6);
    }

    #[test]
    fn a_flat_relation_has_no_form() {
        let axes = [
            Some(FormAxis::new(2.0, 2.0, 1.0)),
            Some(FormAxis::new(2.0, 2.0, 1.0)),
            None,
        ];
        let form = sample(2.0, axes, 1.0e-6);
        assert_eq!(form.curvature, 0.0);
        assert_eq!(form.direction(), [0.0; 3]);
        assert_eq!(form.focus(), 1.0);
    }

    #[test]
    fn a_quadratic_relation_has_constant_curvature() {
        let field = |p: [f32; 3]| p[0] * p[0];
        let at_origin = sample_at([0.0; 3], [0.25, 0.0, 0.0], 1.0e-6, field);
        let at_one = sample_at([1.0, 0.0, 0.0], [0.25, 0.0, 0.0], 1.0e-6, field);
        assert!(at_origin.curvature.is_finite());
        assert!(at_one.curvature.is_finite());
        assert!(at_one.curvature.abs() < at_origin.curvature.abs());
        assert!((at_origin.gradient[0]).abs() < 1.0e-5);
    }

    #[test]
    fn a_section_axis_is_ignored() {
        let axis = Some(FormAxis::new(1.0, 3.0, 1.0));
        let form = sample(2.0, [axis, None, None], 1.0e-6);
        assert!((form.gradient[0] - 1.0).abs() < 1.0e-6);
        assert_eq!(form.gradient[1], 0.0);
        assert_eq!(form.gradient[2], 0.0);
    }

    #[test]
    fn concentrating_curvature_brightens_focus() {
        let flat = FormSample {
            value: 1.0,
            gradient: [0.0; 3],
            laplacian: 0.0,
            curvature: 0.0,
        };
        let peak = FormSample {
            curvature: 1.0,
            laplacian: -1.0,
            ..flat
        };
        assert_eq!(flat.focus(), 1.0);
        assert!(peak.focus() > flat.focus());
        assert!(peak.focus() <= 2.0);
    }

    #[test]
    fn diverging_curvature_dims_focus() {
        let valley = FormSample {
            value: 1.0,
            gradient: [0.0; 3],
            laplacian: 1.0,
            curvature: -1.0,
        };
        assert!(valley.focus() < 1.0);
        assert!(valley.focus() >= 0.25);
    }
}
