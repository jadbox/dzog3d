//! Active information / quantum potential reference (HM3 seed).
//!
//! From a complex field `ψ = R e^{iS/ħ}` (units ħ = m = 1):
//! - guidance velocity `v = Im(ψ* ∇ψ)/|ψ|² = ∇S`;
//! - quantum potential `Q = -½ ∇²R/R`, form-only under `ψ → cψ`;
//! - optional stochastic osmotic velocity `u₀ = D ∇ρ/ρ`.
//! Nodes use a relative amplitude floor so the result is gauge/scale invariant.

use serde::{Deserialize, Serialize};

use crate::complex::Complex;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ComplexField {
    dims: [usize; 3],
    spacing: [f64; 3],
    values: Vec<Complex>,
}

impl ComplexField {
    pub fn new(
        dims: [usize; 3],
        spacing: [f64; 3],
        values: Vec<Complex>,
    ) -> Result<Self, String> {
        if dims.iter().any(|dim| *dim == 0) {
            return Err("field dimensions must be non-zero".into());
        }
        if spacing.iter().any(|step| !step.is_finite() || *step <= 0.0) {
            return Err("field spacing must be positive and finite".into());
        }
        let count = dims[0]
            .checked_mul(dims[1])
            .and_then(|v| v.checked_mul(dims[2]))
            .ok_or_else(|| "field dimensions overflow".to_string())?;
        if values.len() != count {
            return Err(format!(
                "field has {} values, expected {count}",
                values.len()
            ));
        }
        if values.iter().any(|value| !value.is_finite()) {
            return Err("field contains a non-finite component".into());
        }
        Ok(Self {
            dims,
            spacing,
            values,
        })
    }

    pub fn from_fn<F>(
        dims: [usize; 3],
        spacing: [f64; 3],
        mut sample: F,
    ) -> Result<Self, String>
    where
        F: FnMut([usize; 3]) -> Complex,
    {
        if dims.iter().any(|dim| *dim == 0) {
            return Err("field dimensions must be non-zero".into());
        }
        let count = dims[0] * dims[1] * dims[2];
        let mut values = Vec::with_capacity(count);
        for z in 0..dims[2] {
            for y in 0..dims[1] {
                for x in 0..dims[0] {
                    values.push(sample([x, y, z]));
                }
            }
        }
        Self::new(dims, spacing, values)
    }

    pub fn dims(&self) -> [usize; 3] {
        self.dims
    }

    pub fn spacing(&self) -> [f64; 3] {
        self.spacing
    }

    pub fn values(&self) -> &[Complex] {
        &self.values
    }

    pub fn index(&self, position: [usize; 3]) -> usize {
        (position[2] * self.dims[1] + position[1]) * self.dims[0] + position[0]
    }

    pub fn coords(&self, index: usize) -> [usize; 3] {
        let x = index % self.dims[0];
        let y = (index / self.dims[0]) % self.dims[1];
        let z = index / (self.dims[0] * self.dims[1]);
        [x, y, z]
    }

    pub fn at(&self, position: [usize; 3]) -> Complex {
        self.values[self.index(position)]
    }

    pub fn density(&self) -> Vec<f64> {
        self.values.iter().map(|value| value.norm_sq()).collect()
    }

    pub fn amplitude(&self) -> Vec<f64> {
        self.values.iter().map(|value| value.norm()).collect()
    }

    pub fn phase_at(&self, position: [usize; 3]) -> f64 {
        let value = self.at(position);
        value.im.atan2(value.re)
    }

    fn step(&self, position: [usize; 3], axis: usize, advance: bool) -> [usize; 3] {
        let mut next = position;
        let max = self.dims[axis].saturating_sub(1);
        next[axis] = if advance {
            (position[axis] + 1).min(max)
        } else {
            position[axis].saturating_sub(1)
        };
        next
    }

    fn derivative(&self, position: [usize; 3], axis: usize) -> Complex {
        if self.dims[axis] <= 1 {
            return Complex::ZERO;
        }
        let step = self.spacing[axis];
        let center = self.at(position);
        let plus = self.at(self.step(position, axis, true));
        let minus = self.at(self.step(position, axis, false));
        if position[axis] == 0 {
            (plus - center) / step
        } else if position[axis] == self.dims[axis] - 1 {
            (center - minus) / step
        } else {
            (plus - minus) / (2.0 * step)
        }
    }

    /// Guidance velocity `v = Im(ψ* ∇ψ)/|ψ|² = ∇S` at one site. Gauge/scale
    /// invariant and zero at a zero-density node.
    pub fn guidance_velocity_at(&self, position: [usize; 3], density_floor: f64) -> [f64; 3] {
        let value = self.at(position);
        let density = value.norm_sq();
        let max_density = self
            .values
            .iter()
            .map(|sample| sample.norm_sq())
            .fold(0.0f64, f64::max);
        if density <= (density_floor * max_density).max(f64::MIN_POSITIVE) {
            return [0.0; 3];
        }
        let mut out = [0.0; 3];
        for axis in 0..3 {
            if self.dims[axis] <= 1 {
                continue;
            }
            let gradient = self.derivative(position, axis);
            out[axis] = (value.conj() * gradient).im / density;
        }
        out
    }

    /// Quantum potential `Q = -½ ∇²R/R` with a relative amplitude floor.
    pub fn quantum_potential(&self, relative_floor: f64) -> Result<Vec<f64>, String> {
        if !relative_floor.is_finite() || relative_floor < 0.0 {
            return Err("quantum potential floor must be finite and non-negative".into());
        }
        let amplitude = self.amplitude();
        let max_amplitude = amplitude.iter().copied().fold(0.0f64, f64::max);
        if max_amplitude <= f64::MIN_POSITIVE {
            return Ok(vec![0.0; self.values.len()]);
        }
        let floor = (relative_floor * max_amplitude).max(f64::MIN_POSITIVE);
        let mut out = vec![0.0; self.values.len()];
        for index in 0..self.values.len() {
            let position = self.coords(index);
            let center = amplitude[index];
            if center <= floor {
                continue;
            }
            let mut laplacian = 0.0f64;
            let mut safe = true;
            for axis in 0..3 {
                if self.dims[axis] <= 1 {
                    continue;
                }
                let plus_index = self.index(self.step(position, axis, true));
                let minus_index = self.index(self.step(position, axis, false));
                let left = amplitude[minus_index];
                let right = amplitude[plus_index];
                if left <= floor || right <= floor {
                    safe = false;
                    break;
                }
                let step = self.spacing[axis];
                laplacian += (left + right - 2.0 * center) / (step * step);
            }
            if safe {
                out[index] = -0.5 * laplacian / center;
            }
        }
        Ok(out)
    }

    /// Stochastic extension osmotic velocity `u₀ = D ∇ρ/ρ` (§9.6; labelled
    /// extension). `D` must be non-negative finite.
    pub fn osmotic_velocity(&self, diffusion: f64, relative_floor: f64) -> Result<Vec<[f64; 3]>, String> {
        if !diffusion.is_finite() || diffusion < 0.0 {
            return Err("diffusion must be finite and non-negative".into());
        }
        if !relative_floor.is_finite() || relative_floor < 0.0 {
            return Err("osmotic floor must be finite and non-negative".into());
        }
        let density = self.density();
        let max_density = density.iter().copied().fold(0.0f64, f64::max);
        let floor = (relative_floor * max_density).max(f64::MIN_POSITIVE);
        let mut out = vec![[0.0; 3]; self.values.len()];
        for index in 0..self.values.len() {
            if density[index] <= floor {
                continue;
            }
            let position = self.coords(index);
            for axis in 0..3 {
                if self.dims[axis] <= 1 {
                    continue;
                }
                let step = self.spacing[axis];
                let plus = density[self.index(self.step(position, axis, true))];
                let minus = density[self.index(self.step(position, axis, false))];
                let gradient = if position[axis] == 0 {
                    (plus - density[index]) / step
                } else if position[axis] == self.dims[axis] - 1 {
                    (density[index] - minus) / step
                } else {
                    (plus - minus) / (2.0 * step)
                };
                out[index][axis] = diffusion * gradient / density[index];
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::complex::Complex;

    fn test_field(scale: f64, phase: f64, form: f64) -> ComplexField {
        ComplexField::from_fn([9, 9, 1], [0.25, 0.25, 0.25], |[x, y, _]| {
            let px = x as f64 * 0.25;
            let py = y as f64 * 0.25;
            let base = Complex::new(
                1.0 + 0.3 * (std::f64::consts::PI * form * px).sin(),
                0.2 * (std::f64::consts::PI * py).cos(),
            );
            base * Complex::from_polar(scale, phase)
        })
        .unwrap()
    }

    #[test]
    fn active_information_is_projective_not_amplitude_driven() {
        let base = test_field(1.0, 0.0, 1.0);
        let scaled = test_field(4.7, 1.9, 1.0);
        let q_base = base.quantum_potential(1.0e-12).unwrap();
        let q_scaled = scaled.quantum_potential(1.0e-12).unwrap();
        for (a, b) in q_base.iter().zip(&q_scaled) {
            assert!((a - b).abs() < 1.0e-10, "Q changed under scale/phase: {a} vs {b}");
        }
        let v_base = base.guidance_velocity_at([4, 4, 0], 1.0e-12);
        let v_scaled = scaled.guidance_velocity_at([4, 4, 0], 1.0e-12);
        for axis in 0..3 {
            assert!((v_base[axis] - v_scaled[axis]).abs() < 1.0e-10);
        }
        // Changing the spatial form changes Q (form does work).
        let changed = test_field(1.0, 0.0, 2.0);
        let q_changed = changed.quantum_potential(1.0e-12).unwrap();
        let delta = q_base
            .iter()
            .zip(&q_changed)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f64, f64::max);
        assert!(delta > 1.0e-3);
    }

    #[test]
    fn guidance_matches_phase_gradient_and_zero_density_is_safe() {
        let step = 0.01;
        let field = ComplexField::from_fn([5, 5, 1], [step, step, step], |[x, y, _]| {
            let px = x as f64 * step;
            let py = y as f64 * step;
            Complex::from_polar(1.0 + 0.1 * px, 1.3 * px - 0.4 * py)
        })
        .unwrap();
        let velocity = field.guidance_velocity_at([2, 2, 0], 1.0e-12);
        assert!((velocity[0] - 1.3).abs() < 1.0e-4);
        assert!((velocity[1] + 0.4).abs() < 1.0e-4);
        let zero_field =
            ComplexField::from_fn([3, 3, 1], [1.0, 1.0, 1.0], |_| Complex::ZERO).unwrap();
        assert_eq!(zero_field.guidance_velocity_at([1, 1, 0], 1.0e-12), [0.0; 3]);
        assert_eq!(zero_field.quantum_potential(1.0e-12).unwrap(), vec![0.0; 9]);
    }

    #[test]
    fn osmotic_velocity_is_proportional_to_diffusion() {
        let field = ComplexField::from_fn([7, 1, 1], [0.5, 0.5, 0.5], |[x, _, _]| {
            Complex::from_polar((x as f64 * 0.2).exp(), 0.7 * x as f64)
        })
        .unwrap();
        let u1 = field.osmotic_velocity(0.25, 1.0e-12).unwrap();
        let u2 = field.osmotic_velocity(0.5, 1.0e-12).unwrap();
        for (a, b) in u1.iter().zip(&u2) {
            assert!((b[0] - 2.0 * a[0]).abs() < 1.0e-10);
        }
        assert!(u1.iter().any(|value| value[0].abs() > 1.0e-6));
    }

    #[test]
    fn malformed_fields_are_rejected() {
        assert!(ComplexField::new([0, 1, 1], [1.0, 1.0, 1.0], vec![]).is_err());
        assert!(ComplexField::new([1, 1, 1], [1.0, 1.0, 1.0], vec![]).is_err());
        assert!(ComplexField::new([1, 1, 1], [0.0, 1.0, 1.0], vec![Complex::ONE]).is_err());
    }
}
