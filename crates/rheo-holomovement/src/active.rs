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

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct EnergyLedger {
    pub hilbert_energy: f64,
    pub classical_kinetic: f64,
    pub potential_energy: f64,
    pub quantum_energy: f64,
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

    fn periodic_position(&self, position: [usize; 3], axis: usize, offset: isize) -> [usize; 3] {
        let mut next = position;
        let dim = self.dims[axis] as isize;
        next[axis] = ((position[axis] as isize + offset).rem_euclid(dim)) as usize;
        next
    }

    /// Closed-loop phase circulation (wrapped to (-π, π]) along a grid path.
    /// A unit winding gives ±2π; a trivial topology gives 0.
    pub fn loop_phase_circulation(&self, path: &[[usize; 3]]) -> Result<f64, String> {
        if path.len() < 2 {
            return Err("phase loop needs at least two sites".into());
        }
        for position in path {
            if position
                .iter()
                .zip(self.dims)
                .any(|(coordinate, dim)| *coordinate >= dim)
            {
                return Err("phase loop site is outside the field".into());
            }
        }
        let wrap = |mut delta: f64| {
            while delta > std::f64::consts::PI {
                delta -= std::f64::consts::TAU;
            }
            while delta <= -std::f64::consts::PI {
                delta += std::f64::consts::TAU;
            }
            delta
        };
        let mut circulation = 0.0;
        for index in 0..path.len() {
            let current = self.phase_at(path[index]);
            let next = self.phase_at(path[(index + 1) % path.len()]);
            circulation += wrap(next - current);
        }
        Ok(circulation)
    }

    fn periodic_laplacian_complex(&self, position: [usize; 3]) -> Complex {
        let center = self.at(position);
        let mut lap = Complex::ZERO;
        for axis in 0..3 {
            if self.dims[axis] <= 1 {
                continue;
            }
            let step = self.spacing[axis];
            let plus = self.at(self.periodic_position(position, axis, 1));
            let minus = self.at(self.periodic_position(position, axis, -1));
            lap += (plus + minus - center - center) / (step * step);
        }
        lap
    }

    fn periodic_laplacian_real(&self, amplitude: &[f64], position: [usize; 3]) -> f64 {
        let center = amplitude[self.index(position)];
        let mut lap = 0.0;
        for axis in 0..3 {
            if self.dims[axis] <= 1 {
                continue;
            }
            let step = self.spacing[axis];
            let plus = amplitude[self.index(self.periodic_position(position, axis, 1))];
            let minus = amplitude[self.index(self.periodic_position(position, axis, -1))];
            lap += (plus + minus - 2.0 * center) / (step * step);
        }
        lap
    }

    fn periodic_gradient(&self, position: [usize; 3], axis: usize) -> Complex {
        if self.dims[axis] <= 1 {
            return Complex::ZERO;
        }
        let step = 2.0 * self.spacing[axis];
        let plus = self.at(self.periodic_position(position, axis, 1));
        let minus = self.at(self.periodic_position(position, axis, -1));
        (plus - minus) / step
    }

    /// Energy ledger on a periodic cell chart (units ħ = m = 1):
    /// `H = classical kinetic + potential + quantum`, where the discrete
    /// phase-curvature split is exact (`quantum = ∫ρQ`, `classical = phase
    /// current`; §3.7/§4.1). Individual nonstationary beables trade energy
    /// with `Q`; the ensemble Hamiltonian is conserved.
    pub fn energy_ledger(&self, potential: Option<&[f64]>) -> Result<EnergyLedger, String> {
        let cell_volume = self.spacing[0] * self.spacing[1] * self.spacing[2];
        if let Some(values) = potential {
            if values.len() != self.values.len()
                || values.iter().any(|value| !value.is_finite())
            {
                return Err("potential must match field length with finite values".into());
            }
        }
        let amplitude = self.amplitude();
        let density = self.density();
        let mut phase_kinetic = 0.0;
        let mut quantum = 0.0;
        let mut potential_energy = 0.0;
        let mut hilbert_kinetic = 0.0;
        for index in 0..self.values.len() {
            let position = self.coords(index);
            let psi = self.at(position);
            let rho = density[index];
            if let Some(values) = potential {
                potential_energy += values[index] * rho;
            }
            for axis in 0..3 {
                if self.dims[axis] <= 1 {
                    continue;
                }
                let step = self.spacing[axis];
                let plus = self.periodic_position(position, axis, 1);
                let next_index = self.index(plus);
                let psi_next = self.at(plus);
                let r_i = amplitude[index];
                let r_next = amplitude[next_index];
                let delta_phase = self.phase_at(plus) - self.phase_at(position);
                phase_kinetic += r_i * r_next * (1.0 - delta_phase.cos()) / (step * step);
                quantum += 0.5 * (r_next - r_i).powi(2) / (step * step);
                hilbert_kinetic += 0.5 * (psi_next - psi).norm_sq() / (step * step);
            }
        }
        Ok(EnergyLedger {
            hilbert_energy: (hilbert_kinetic + potential_energy) * cell_volume,
            classical_kinetic: phase_kinetic * cell_volume,
            potential_energy: potential_energy * cell_volume,
            quantum_energy: quantum * cell_volume,
        })
    }

    /// One finite-volume stochastic relaxation schedule (`F = P/ρ`,
    /// `∂_t F = D ∇·(ρ ∇F)`, no-flux boundaries, §9.47). It leaves the
    /// specified guidance dynamics untouched and converges `P → ρ = |ψ|²`.
    pub fn stochastic_relax_density(
        &self,
        initial_p: &[f64],
        diffusion: f64,
        dt: f64,
        steps: usize,
    ) -> Result<Vec<f64>, String> {
        if initial_p.len() != self.values.len() {
            return Err("initial P length mismatches field".into());
        }
        if initial_p
            .iter()
            .any(|value| !value.is_finite() || *value < 0.0)
        {
            return Err("initial P must be finite and non-negative".into());
        }
        if !diffusion.is_finite() || diffusion < 0.0 {
            return Err("diffusion must be finite and non-negative".into());
        }
        if !dt.is_finite() || dt <= 0.0 {
            return Err("relaxation dt must be positive and finite".into());
        }
        let density = self.density();
        let max_density = density.iter().copied().fold(0.0f64, f64::max);
        if max_density <= f64::MIN_POSITIVE {
            return Err("zero field has no Born density".into());
        }
        let floor = max_density * 1.0e-12;
        if diffusion == 0.0 || steps == 0 {
            return Ok(initial_p.to_vec());
        }
        let mut p = initial_p.to_vec();
        let mut f = vec![0.0f64; p.len()];
        for index in 0..p.len() {
            let rho = density[index].max(floor);
            f[index] = p[index] / rho;
        }
        let count = self.values.len();
        for _ in 0..steps {
            let mut delta = vec![0.0f64; count];
            for index in 0..count {
                let position = self.coords(index);
                let mut divergence = 0.0;
                for axis in 0..3 {
                    if self.dims[axis] <= 1 {
                        continue;
                    }
                    let step = self.spacing[axis];
                    let coordinate = position[axis];
                    let j_plus = if coordinate + 1 < self.dims[axis] {
                        let mut next = position;
                        next[axis] += 1;
                        let next_index = self.index(next);
                        let rho_face = 0.5 * (density[index].max(floor) + density[next_index].max(floor));
                        diffusion * rho_face * (f[next_index] - f[index]) / step
                    } else {
                        0.0
                    };
                    let j_minus = if coordinate > 0 {
                        let mut prev = position;
                        prev[axis] -= 1;
                        let prev_index = self.index(prev);
                        let rho_face = 0.5 * (density[prev_index].max(floor) + density[index].max(floor));
                        diffusion * rho_face * (f[index] - f[prev_index]) / step
                    } else {
                        0.0
                    };
                    divergence += (j_plus - j_minus) / step;
                }
                delta[index] = divergence;
            }
            for index in 0..count {
                let next_p = p[index] + dt * delta[index];
                if !next_p.is_finite() || next_p < -1.0e-6 {
                    return Err("stochastic relaxation became unstable".into());
                }
                p[index] = next_p.max(0.0);
            }
            for index in 0..count {
                let rho = density[index].max(floor);
                f[index] = p[index] / rho;
            }
        }
        Ok(p)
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
    fn phase_winding_loop_is_quantized_and_trivial_topology_is_zero() {
        let winding_field = |winding: f64| {
            ComplexField::from_fn([21, 21, 1], [0.1, 0.1, 0.1], |[x, y, _]| {
                let dx = (x as f64 - 10.0) * 0.1;
                let dy = (y as f64 - 10.0) * 0.1;
                let theta = dy.atan2(dx);
                Complex::from_polar(1.0, winding * theta)
            })
            .unwrap()
        };
        let mut loop_path = Vec::new();
        for x in 5..=15 {
            loop_path.push([x, 5, 0]);
        }
        for y in 6..=15 {
            loop_path.push([15, y, 0]);
        }
        for x in (5..15).rev() {
            loop_path.push([x, 15, 0]);
        }
        for y in (6..15).rev() {
            loop_path.push([5, y, 0]);
        }
        let trivial = winding_field(0.0).loop_phase_circulation(&loop_path).unwrap();
        let once = winding_field(1.0).loop_phase_circulation(&loop_path).unwrap();
        let twice = winding_field(2.0).loop_phase_circulation(&loop_path).unwrap();
        assert!(trivial.abs() < 1.0e-9);
        assert!((once.abs() - std::f64::consts::TAU).abs() < 1.0e-9);
        assert!((twice.abs() - 2.0 * std::f64::consts::TAU).abs() < 1.0e-9);
    }

    #[test]
    fn stochastic_relaxation_reaches_born_density_and_conserves_mass() {
        let steps_x = 32;
        let spacing = 0.1;
        let field = ComplexField::from_fn([steps_x, 1, 1], [spacing, spacing, spacing], |[x, _, _]| {
            let phase = 0.7 * x as f64 * spacing;
            let amplitude = 1.0 + 0.4 * (std::f64::consts::TAU * x as f64 / steps_x as f64).cos();
            Complex::from_polar(amplitude, phase)
        })
        .unwrap();
        let rho = field.density();
        let total: f64 = rho.iter().sum();
        let initial_p = vec![total / rho.len() as f64; rho.len()];
        let relaxed = field
            .stochastic_relax_density(&initial_p, 0.5, 0.002, 4000)
            .unwrap();
        let initial_l1: f64 = initial_p
            .iter()
            .zip(&rho)
            .map(|(p, r)| (p - r).abs())
            .sum();
        let final_l1: f64 = relaxed
            .iter()
            .zip(&rho)
            .map(|(p, r)| (p - r).abs())
            .sum();
        let mass_before: f64 = initial_p.iter().sum();
        let mass_after: f64 = relaxed.iter().sum();
        assert!((mass_after - mass_before).abs() < 1.0e-9);
        assert!(final_l1 < initial_l1 * 0.2, "relaxation stalled: {initial_l1} -> {final_l1}");
        assert!(relaxed.iter().all(|value| value.is_finite() && *value >= 0.0));
    }

    #[test]
    fn energy_ledger_matches_hamiltonian_decomposition() {
        let field = ComplexField::from_fn([16, 16, 1], [0.2, 0.2, 0.2], |[x, y, _]| {
            let amplitude =
                1.0 + 0.25 * (2.0 * std::f64::consts::PI * x as f64 / 16.0).cos();
            let ax = 2.0 * std::f64::consts::PI * x as f64 / 16.0;
            let ay = 2.0 * std::f64::consts::PI * y as f64 / 16.0;
            let phase = 0.4 * ax.sin() - 0.3 * ay.cos();
            Complex::from_polar(amplitude, phase)
        })
        .unwrap();
        let potential: Vec<f64> = field
            .values()
            .iter()
            .enumerate()
            .map(|(index, _)| 0.1 * (2.0 * std::f64::consts::PI * (index % 16) as f64 / 16.0).cos())
            .collect();
        let ledger = field.energy_ledger(Some(&potential)).unwrap();
        let reconstructed = ledger.classical_kinetic + ledger.potential_energy + ledger.quantum_energy;
        let error = (ledger.hilbert_energy - reconstructed).abs();
        assert!(
            error < 2.0e-2 * ledger.hilbert_energy.abs().max(1.0),
            "energy ledger mismatch: H={} K={} V={} Q={}",
            ledger.hilbert_energy,
            ledger.classical_kinetic,
            ledger.potential_energy,
            ledger.quantum_energy
        );
    }

    #[test]
    fn malformed_fields_are_rejected() {
        assert!(ComplexField::new([0, 1, 1], [1.0, 1.0, 1.0], vec![]).is_err());
        assert!(ComplexField::new([1, 1, 1], [1.0, 1.0, 1.0], vec![]).is_err());
        assert!(ComplexField::new([1, 1, 1], [0.0, 1.0, 1.0], vec![Complex::ONE]).is_err());
    }
}
