//! The heat channel on the one support.
//!
//! Heat is a scalar residual per support cell, not a simulation of its own: it
//! decays analytically by the material's `tau`, and one sparse neighbour
//! exchange per step carries it to the six adjacent cells. There is no second
//! grid, no particle heat, and no per-object timer — the field is the clock.

/// How a section transports heat. It travels with the material record; the
/// channel itself is just the residual.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeatLaw {
    /// Analytic decay time constant in seconds. A hot cell cools toward the
    /// ambient residual with `exp(-dt / tau)`.
    pub tau: f32,
    /// Thermal diffusivity in m²/s, as a material property. The per-step
    /// exchange is derived from it and the clock, so 30 Hz and 60 Hz carry the
    /// same heat: a per-step fraction would drain a cell faster at a higher
    /// frame rate.
    pub diffusivity: f32,
}

impl Default for HeatLaw {
    fn default() -> Self {
        Self {
            tau: 30.0,
            diffusivity: 5.0e-3,
        }
    }
}

impl HeatLaw {
    pub fn new(tau: f32, diffusivity: f32) -> Self {
        Self {
            tau: if tau.is_finite() && tau > 0.0 { tau } else { 30.0 },
            diffusivity: if diffusivity.is_finite() {
                diffusivity.max(0.0)
            } else {
                0.0
            },
        }
    }
}

/// The residual itself: one ambient-referenced temperature per support cell.
#[derive(Clone, Debug, PartialEq)]
pub struct HeatField {
    pub dims: [usize; 3],
    pub origin: [f32; 3],
    pub cell: f32,
    temperature: Vec<f32>,
    scratch: Vec<f32>,
}

impl HeatField {
    pub fn new(dims: [usize; 3], origin: [f32; 3], cell: f32) -> Result<Self, String> {
        if dims.iter().any(|value| *value == 0) {
            return Err("heat field dims must be non-zero".into());
        }
        if !origin.iter().all(|value| value.is_finite()) || !cell.is_finite() || cell <= 0.0 {
            return Err("heat field support is invalid".into());
        }
        let cells = dims[0] * dims[1] * dims[2];
        Ok(Self {
            dims,
            origin,
            cell,
            temperature: vec![0.0; cells],
            scratch: vec![0.0; cells],
        })
    }

    pub fn len(&self) -> usize {
        self.temperature.len()
    }

    pub fn is_empty(&self) -> bool {
        self.temperature.is_empty()
    }

    fn index(&self, cell: [usize; 3]) -> Option<usize> {
        if cell[0] >= self.dims[0] || cell[1] >= self.dims[1] || cell[2] >= self.dims[2] {
            return None;
        }
        Some((cell[2] * self.dims[1] + cell[1]) * self.dims[0] + cell[0])
    }

    pub fn set(&mut self, cell: [usize; 3], value: f32) -> bool {
        match self.index(cell) {
            Some(index) => {
                self.temperature[index] = if value.is_finite() { value } else { 0.0 };
                true
            }
            None => false,
        }
    }

    pub fn get(&self, cell: [usize; 3]) -> f32 {
        self.index(cell)
            .map(|index| self.temperature[index])
            .unwrap_or(0.0)
    }

    pub fn max(&self) -> f32 {
        self.temperature
            .iter()
            .copied()
            .fold(f32::NEG_INFINITY, f32::max)
            .max(0.0)
    }

    pub fn total(&self) -> f64 {
        self.temperature.iter().map(|value| f64::from(*value)).sum()
    }

    /// One step of the one clock: analytic decay by `tau`, then one sparse
    /// exchange with the six neighbours. The exchange is a convex combination,
    /// so the field cannot blow up; the decay only ever removes heat.
    pub fn step(&mut self, dt: f32, law: HeatLaw) {
        if self.temperature.is_empty() || !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let keep = (-(dt / law.tau.max(1.0e-6))).exp();
        // Fourier number for this step, from the material rate and the clock.
        let diffusivity = (law.diffusivity * dt / (self.cell * self.cell)).clamp(0.0, 1.0);
        let [nx, ny, nz] = self.dims;
        for z in 0..nz {
            for y in 0..ny {
                for x in 0..nx {
                    let index = (z * ny + y) * nx + x;
                    let mut sum = 0.0f32;
                    let mut count = 0.0f32;
                    if x > 0 {
                        sum += self.temperature[index - 1];
                        count += 1.0;
                    }
                    if x + 1 < nx {
                        sum += self.temperature[index + 1];
                        count += 1.0;
                    }
                    if y > 0 {
                        sum += self.temperature[index - nx];
                        count += 1.0;
                    }
                    if y + 1 < ny {
                        sum += self.temperature[index + nx];
                        count += 1.0;
                    }
                    if z > 0 {
                        sum += self.temperature[index - nx * ny];
                        count += 1.0;
                    }
                    if z + 1 < nz {
                        sum += self.temperature[index + nx * ny];
                        count += 1.0;
                    }
                    let own = self.temperature[index] * keep;
                    let exchanged = if count > 0.0 {
                        own + diffusivity * (sum / count - own)
                    } else {
                        own
                    };
                    self.scratch[index] = exchanged;
                }
            }
        }
        std::mem::swap(&mut self.temperature, &mut self.scratch);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field() -> HeatField {
        HeatField::new([5, 5, 5], [0.0; 3], 0.5).unwrap()
    }

    /// F2.1's gate: a hot cell warms a neighbour.
    #[test]
    fn a_hot_cell_warms_a_neighbour() {
        let mut heat = field();
        heat.set([2, 2, 2], 1.0);
        let before = heat.get([3, 2, 2]);
        heat.step(60.0, HeatLaw::new(30.0, 0.25));
        let after = heat.get([3, 2, 2]);
        assert!(
            after > before,
            "neighbour {before} -> {after} did not warm"
        );
        assert!(after > 0.0);
        assert!(
            heat.get([2, 2, 2]) < 1.0,
            "the source did not cool at all"
        );
    }

    /// Decay is analytic in the material's tau.
    #[test]
    fn decay_follows_the_material_tau() {
        let mut heat = field();
        heat.set([2, 2, 2], 1.0);
        heat.step(5.0, HeatLaw::new(10.0, 0.0));
        let expected = (-5.0f32 / 10.0).exp();
        assert!(
            (heat.get([2, 2, 2]) - expected).abs() < 1.0e-6,
            "{} vs {}",
            heat.get([2, 2, 2]),
            expected
        );
    }

    /// One exchange reaches the six neighbours and no further in one step.
    #[test]
    fn one_step_reaches_only_the_six_neighbours() {
        let mut heat = field();
        heat.set([2, 2, 2], 1.0);
        heat.step(1.0e-6, HeatLaw::new(1.0e6, 0.25));
        assert!(heat.get([3, 2, 2]) > 0.0);
        assert!(heat.get([2, 3, 2]) > 0.0);
        assert_eq!(heat.get([4, 2, 2]), 0.0, "two cells away must stay ambient");
        assert_eq!(heat.get([2, 2, 4]), 0.0);
    }

    /// The same simulated time must carry the same heat whatever the clock:
    /// 240 steps at 60 Hz and 120 at 30 Hz agree. A per-step exchange fraction
    /// would fail this.
    #[test]
    fn the_same_time_carries_the_same_heat_at_any_rate() {
        let law = HeatLaw::new(30.0, 5.0e-3);
        let mut fast = field();
        fast.set([2, 2, 2], 1.0);
        for _ in 0..240 {
            fast.step(1.0 / 60.0, law);
        }
        let mut slow = field();
        slow.set([2, 2, 2], 1.0);
        for _ in 0..120 {
            slow.step(1.0 / 30.0, law);
        }
        let a = fast.get([2, 2, 2]);
        let b = slow.get([2, 2, 2]);
        assert!(
            (a - b).abs() < 0.01 * a.max(1.0e-6),
            "60 Hz {a} vs 30 Hz {b}"
        );
    }

    /// The convex exchange cannot create heat, and decay only removes it.
    #[test]
    fn the_field_cannot_grow() {
        let mut heat = field();
        heat.set([2, 2, 2], 1.0);
        let start = heat.total();
        // A Fourier number at the stability limit: the convex exchange must
        // still not grow the field.
        let stiff = HeatLaw::new(20.0, 1.0 / 6.0 * heat.cell * heat.cell / 0.05);
        for _ in 0..200 {
            heat.step(0.05, stiff);
            assert!(heat.max() <= 1.0 + 1.0e-6, "max {}", heat.max());
        }
        assert!(heat.total() <= start + 1.0e-4);
        assert!(heat.get([2, 2, 2]).is_finite());
    }
}
