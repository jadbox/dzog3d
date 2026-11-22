//! The transport channels on the one support.
//!
//! A channel is a scalar residual per support cell. It decays analytically by
//! the material's `tau` and one sparse neighbour exchange per step carries it to
//! the six adjacent cells. Heat, wetness and fuel differ only in their law:
//! there is no second grid, no particle heat, and no per-object timer — the
//! field is the clock.

/// How a section transports one channel. It travels with the material record;
/// the channel itself is just the residual.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeatLaw {
    /// Analytic decay time constant in seconds. A residual cools toward ambient
    /// with `exp(-dt / tau)`.
    pub tau: f32,
    /// Transport rate in m²/s, as a material property. The per-step exchange is
    /// the Fourier number `alpha·dt/cell²`, derived from it and the clock, so
    /// 30 Hz and 60 Hz carry the same residual: a per-step fraction would drain
    /// a cell faster at a higher frame rate.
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
            tau: if tau.is_finite() && tau > 0.0 {
                tau
            } else {
                30.0
            },
            diffusivity: if diffusivity.is_finite() {
                diffusivity.max(0.0)
            } else {
                0.0
            },
        }
    }
}

/// The channels the one field carries. A channel is data on the material, not a
/// system: adding one extends this list and its law, never the code path.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Channel {
    Heat = 0,
    Wetness = 1,
    Fuel = 2,
    /// Load on the support, in strain: the same residual the material's
    /// damage law reads. It is local and relaxes slowly.
    Stress = 3,
}

impl Channel {
    pub const COUNT: usize = 4;
    pub const ALL: [Channel; Channel::COUNT] = [
        Channel::Heat,
        Channel::Wetness,
        Channel::Fuel,
        Channel::Stress,
    ];

    pub fn as_index(self) -> usize {
        self as usize
    }
}

/// One step's law for every channel. The clock is shared; only the time
/// constants and rates differ.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChannelLaws {
    pub heat: HeatLaw,
    pub wetness: HeatLaw,
    pub fuel: HeatLaw,
    /// Load relaxes slowly and barely spreads: a hit cell stays loaded while
    /// the material's own damage law consumes it.
    pub stress: HeatLaw,
}

impl Default for ChannelLaws {
    fn default() -> Self {
        Self {
            heat: HeatLaw::default(),
            // Water leaves faster than heat and spreads further: a spill dries
            // in seconds and wets its neighbourhood quickly.
            wetness: HeatLaw::new(8.0, 2.0e-2),
            // Fuel is consumed, not transported: short constant, no exchange.
            fuel: HeatLaw::new(6.0, 0.0),
            stress: HeatLaw::new(12.0, 1.0e-3),
        }
    }
}

impl ChannelLaws {
    pub fn law(&self, channel: Channel) -> HeatLaw {
        match channel {
            Channel::Heat => self.heat,
            Channel::Wetness => self.wetness,
            Channel::Fuel => self.fuel,
            Channel::Stress => self.stress,
        }
    }
}

/// The residuals themselves: one ambient-referenced value per channel per cell.
/// One support, one clock, many channels.
#[derive(Clone, Debug, PartialEq)]
pub struct ChannelField {
    pub dims: [usize; 3],
    pub origin: [f32; 3],
    pub cell: f32,
    values: [Vec<f32>; Channel::COUNT],
    scratch: [Vec<f32>; Channel::COUNT],
}

impl ChannelField {
    pub fn new(dims: [usize; 3], origin: [f32; 3], cell: f32) -> Result<Self, String> {
        if dims.iter().any(|value| *value == 0) {
            return Err("channel field dims must be non-zero".into());
        }
        if !origin.iter().all(|value| value.is_finite()) || !cell.is_finite() || cell <= 0.0 {
            return Err("channel field support is invalid".into());
        }
        let cells = dims[0] * dims[1] * dims[2];
        Ok(Self {
            dims,
            origin,
            cell,
            values: std::array::from_fn(|_| vec![0.0; cells]),
            scratch: std::array::from_fn(|_| vec![0.0; cells]),
        })
    }

    pub fn len(&self) -> usize {
        self.values[0].len()
    }

    pub fn is_empty(&self) -> bool {
        self.values[0].is_empty()
    }

    fn index(&self, cell: [usize; 3]) -> Option<usize> {
        if cell[0] >= self.dims[0] || cell[1] >= self.dims[1] || cell[2] >= self.dims[2] {
            return None;
        }
        Some((cell[2] * self.dims[1] + cell[1]) * self.dims[0] + cell[0])
    }

    pub fn set(&mut self, channel: Channel, cell: [usize; 3], value: f32) -> bool {
        match self.index(cell) {
            Some(index) => {
                self.values[channel.as_index()][index] =
                    if value.is_finite() { value } else { 0.0 };
                true
            }
            None => false,
        }
    }

    pub fn get(&self, channel: Channel, cell: [usize; 3]) -> f32 {
        self.index(cell)
            .map(|index| self.values[channel.as_index()][index])
            .unwrap_or(0.0)
    }

    pub fn max(&self, channel: Channel) -> f32 {
        self.values[channel.as_index()]
            .iter()
            .copied()
            .fold(f32::NEG_INFINITY, f32::max)
            .max(0.0)
    }

    pub fn total(&self, channel: Channel) -> f64 {
        self.values[channel.as_index()]
            .iter()
            .map(|value| f64::from(*value))
            .sum()
    }

    /// One step of the one clock for every channel: analytic decay by that
    /// channel's `tau`, then one sparse exchange with the six neighbours at that
    /// channel's Fourier number. The exchange is a convex combination, so no
    /// channel can grow; decay only ever removes residual.
    pub fn step(&mut self, dt: f32, laws: ChannelLaws) {
        if self.is_empty() || !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let [nx, ny, nz] = self.dims;
        for channel in Channel::ALL {
            let law = laws.law(channel);
            let keep = (-(dt / law.tau.max(1.0e-6))).exp();
            let diffusivity = (law.diffusivity * dt / (self.cell * self.cell)).clamp(0.0, 1.0);
            let source = &self.values[channel.as_index()];
            let target = &mut self.scratch[channel.as_index()];
            for z in 0..nz {
                for y in 0..ny {
                    for x in 0..nx {
                        let index = (z * ny + y) * nx + x;
                        let own = source[index] * keep;
                        if diffusivity <= 0.0 {
                            target[index] = own;
                            continue;
                        }
                        let mut sum = 0.0f32;
                        let mut count = 0.0f32;
                        if x > 0 {
                            sum += source[index - 1];
                            count += 1.0;
                        }
                        if x + 1 < nx {
                            sum += source[index + 1];
                            count += 1.0;
                        }
                        if y > 0 {
                            sum += source[index - nx];
                            count += 1.0;
                        }
                        if y + 1 < ny {
                            sum += source[index + nx];
                            count += 1.0;
                        }
                        if z > 0 {
                            sum += source[index - nx * ny];
                            count += 1.0;
                        }
                        if z + 1 < nz {
                            sum += source[index + nx * ny];
                            count += 1.0;
                        }
                        target[index] = if count > 0.0 {
                            own + diffusivity * (sum / count - own)
                        } else {
                            own
                        };
                    }
                }
            }
            self.values[channel.as_index()].copy_from_slice(target);
        }
    }
}

/// The heat channel's own field, for callers that only carry heat.
pub type HeatField = ChannelField;

#[cfg(test)]
mod tests {
    use super::*;

    fn field() -> ChannelField {
        ChannelField::new([5, 5, 5], [0.0; 3], 0.5).unwrap()
    }

    /// F2.1's gate: a hot cell warms a neighbour.
    #[test]
    fn a_hot_cell_warms_a_neighbour() {
        let mut heat = field();
        heat.set(Channel::Heat, [2, 2, 2], 1.0);
        let before = heat.get(Channel::Heat, [3, 2, 2]);
        heat.step(60.0, ChannelLaws::default());
        let after = heat.get(Channel::Heat, [3, 2, 2]);
        assert!(after > before, "neighbour {before} -> {after} did not warm");
        assert!(heat.get(Channel::Heat, [2, 2, 2]) < 1.0);
    }

    /// F2.3's gate: wetness spreads to a neighbour on the same machinery.
    #[test]
    fn a_wet_cell_spreads() {
        let mut wet = field();
        wet.set(Channel::Wetness, [2, 2, 2], 1.0);
        assert_eq!(wet.get(Channel::Wetness, [3, 2, 2]), 0.0);
        wet.step(1.0 / 60.0, ChannelLaws::default());
        let neighbour = wet.get(Channel::Wetness, [3, 2, 2]);
        assert!(neighbour > 0.0, "wetness did not spread");
        // Water carries further than heat at the same instant, because its
        // transport rate is higher.
        let mut hot = field();
        hot.set(Channel::Heat, [2, 2, 2], 1.0);
        hot.step(1.0 / 60.0, ChannelLaws::default());
        assert!(
            neighbour > hot.get(Channel::Heat, [3, 2, 2]),
            "wetness {neighbour} vs heat {}",
            hot.get(Channel::Heat, [3, 2, 2])
        );
    }

    #[test]
    fn decay_follows_the_material_tau() {
        let mut heat = field();
        heat.set(Channel::Heat, [2, 2, 2], 1.0);
        let laws = ChannelLaws {
            heat: HeatLaw::new(10.0, 0.0),
            ..ChannelLaws::default()
        };
        heat.step(5.0, laws);
        let expected = (-5.0f32 / 10.0).exp();
        assert!((heat.get(Channel::Heat, [2, 2, 2]) - expected).abs() < 1.0e-6);
    }

    #[test]
    fn one_step_reaches_only_the_six_neighbours() {
        let mut heat = field();
        heat.set(Channel::Heat, [2, 2, 2], 1.0);
        let laws = ChannelLaws {
            heat: HeatLaw::new(1.0e6, 1.0e-6),
            ..ChannelLaws::default()
        };
        heat.step(1.0e-3, laws);
        assert!(heat.get(Channel::Heat, [3, 2, 2]) > 0.0);
        assert_eq!(heat.get(Channel::Heat, [4, 2, 2]), 0.0);
        assert_eq!(heat.get(Channel::Heat, [2, 2, 4]), 0.0);
    }

    /// The same simulated time must carry the same residual whatever the clock.
    #[test]
    fn the_same_time_carries_the_same_heat_at_any_rate() {
        let laws = ChannelLaws::default();
        let mut fast = field();
        fast.set(Channel::Heat, [2, 2, 2], 1.0);
        for _ in 0..240 {
            fast.step(1.0 / 60.0, laws);
        }
        let mut slow = field();
        slow.set(Channel::Heat, [2, 2, 2], 1.0);
        for _ in 0..120 {
            slow.step(1.0 / 30.0, laws);
        }
        let a = fast.get(Channel::Heat, [2, 2, 2]);
        let b = slow.get(Channel::Heat, [2, 2, 2]);
        assert!(
            (a - b).abs() < 0.01 * a.max(1.0e-6),
            "60 Hz {a} vs 30 Hz {b}"
        );
    }

    #[test]
    fn no_channel_can_grow() {
        let mut heat = field();
        heat.set(Channel::Heat, [2, 2, 2], 1.0);
        heat.set(Channel::Wetness, [2, 2, 2], 1.0);
        let laws = ChannelLaws {
            heat: HeatLaw::new(20.0, 1.0 / 6.0 * heat.cell * heat.cell / 0.05),
            wetness: HeatLaw::new(20.0, 1.0 / 6.0 * heat.cell * heat.cell / 0.05),
            ..ChannelLaws::default()
        };
        let (start_heat, start_wet) = (heat.total(Channel::Heat), heat.total(Channel::Wetness));
        for _ in 0..200 {
            heat.step(0.05, laws);
            assert!(heat.max(Channel::Heat) <= 1.0 + 1.0e-6);
            assert!(heat.max(Channel::Wetness) <= 1.0 + 1.0e-6);
        }
        assert!(heat.total(Channel::Heat) <= start_heat + 1.0e-4);
        assert!(heat.total(Channel::Wetness) <= start_wet + 1.0e-4);
    }

    /// Channels share the support and the clock and never mix.
    #[test]
    fn channels_do_not_mix() {
        let mut heat = field();
        heat.set(Channel::Heat, [1, 1, 1], 0.75);
        heat.set(Channel::Wetness, [1, 1, 1], 0.40);
        heat.step(1.0 / 60.0, ChannelLaws::default());
        assert!(heat.get(Channel::Heat, [1, 1, 1]) > 0.7);
        assert!(heat.get(Channel::Wetness, [1, 1, 1]) < 0.4);
        assert_eq!(heat.get(Channel::Fuel, [1, 1, 1]), 0.0);
        assert!(heat.get(Channel::Heat, [2, 1, 1]) > 0.0);
        assert!(heat.get(Channel::Wetness, [2, 1, 1]) > 0.0);
    }
}
