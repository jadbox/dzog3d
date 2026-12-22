//! Living transitions over the residual channels.
//!
//! `Ignite`, `Wet`, `Dry` and `Consume` are not types: they are reads and writes
//! of the same three residuals the transport carries. A burning cell is a *dry,
//! fuelled, hot* cell — a source on the existing heat channel — so fire spreads
//! by warming neighbours, stops where the surface is wet, and dies when the fuel
//! runs out. There is no `Flame` or `Water` engine type anywhere below.

use crate::heat::{Channel, ChannelField, ChannelLaws};
use crate::residual::IgnitionLaw;

/// Every channel is normalized to `[0, 1]`: "form, not magnitude". A burning
/// cell holds the ceiling instead of accumulating heat, so the field cannot
/// diverge however long the fire burns.
pub const RESIDUAL_CEILING: f32 = 1.0;

/// What one transition step reads and writes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TransitionLaw {
    /// The ignition predicate shared with F2.3.
    pub ignition: IgnitionLaw,
    /// Heat a burning cell adds to itself per second, so the burn holds itself.
    pub burn_gain: f32,
    /// Heat a burning cell adds to each neighbour per second: this is spread.
    pub spread_gain: f32,
    /// Fuel a burning cell consumes per second.
    pub fuel_burn: f32,
}

impl Default for TransitionLaw {
    fn default() -> Self {
        Self {
            ignition: IgnitionLaw::default(),
            burn_gain: 2.0,
            spread_gain: 0.9,
            fuel_burn: 0.25,
        }
    }
}

/// What a step did, for the gate and for telemetry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TransitionReport {
    /// Cells that were sources before the step.
    pub burning: usize,
    /// Cells that are sources after the step and were not before.
    pub ignited: usize,
    /// Cells that were sources and are not any more.
    pub extinguished: usize,
}

impl TransitionLaw {
    /// Ignite / Consume read: a cell burns when it is hot enough, dry enough and
    /// still has fuel. This is the same predicate every caller uses.
    pub fn is_burning(&self, field: &ChannelField, cell: [usize; 3]) -> bool {
        self.ignition.ignites(
            field.get(Channel::Heat, cell),
            field.get(Channel::Wetness, cell),
            field.get(Channel::Fuel, cell),
        )
    }

    /// A shot's charge: the three residuals an impact deposits. It is payload
    /// data, not an arrow type — the engine never learns what kind of arrow it
    /// was, only what the field received.
    pub fn apply_charge(
        &self,
        field: &mut ChannelField,
        cell: [usize; 3],
        charge: ArrowCharge,
        radius: usize,
    ) {
        let dims = field.dims;
        for dz in -(radius as i32)..=(radius as i32) {
            for dy in -(radius as i32)..=(radius as i32) {
                for dx in -(radius as i32)..=(radius as i32) {
                    let x = (cell[0] as i32 + dx).clamp(0, dims[0] as i32 - 1) as usize;
                    let y = (cell[1] as i32 + dy).clamp(0, dims[1] as i32 - 1) as usize;
                    let z = (cell[2] as i32 + dz).clamp(0, dims[2] as i32 - 1) as usize;
                    let at = [x, y, z];
                    // Heat may be negative: water absorbs it. Clamped at zero,
                    // so a douse cools rather than creating a cold hole.
                    if charge.heat != 0.0 {
                        let heat = (field.get(Channel::Heat, at) + charge.heat)
                            .clamp(0.0, RESIDUAL_CEILING);
                        field.set(Channel::Heat, at, heat);
                    }
                    if charge.fuel > 0.0 {
                        let fuel =
                            (field.get(Channel::Fuel, at) + charge.fuel).min(RESIDUAL_CEILING);
                        field.set(Channel::Fuel, at, fuel);
                    }
                    if charge.wetness > 0.0 {
                        let wet = (field.get(Channel::Wetness, at) + charge.wetness)
                            .min(RESIDUAL_CEILING);
                        field.set(Channel::Wetness, at, wet);
                    }
                }
            }
        }
    }

    /// Dry: remove wetness at a cell. One write, not a state transition.
    pub fn dry(&self, field: &mut ChannelField, cell: [usize; 3]) {
        field.set(Channel::Wetness, cell, 0.0);
    }

    /// Wet: add wetness at a cell. The same channel the rain and a splash use.
    pub fn wet(&self, field: &mut ChannelField, cell: [usize; 3], amount: f32) {
        let wetness = (field.get(Channel::Wetness, cell) + amount.max(0.0)).min(1.0);
        field.set(Channel::Wetness, cell, wetness);
    }

    /// One transition step: read the residuals, write the next state. Every
    /// write is collected first and applied together, so the result does not
    /// depend on the iteration order.
    pub fn step(&self, field: &mut ChannelField, dt: f32) -> TransitionReport {
        if !dt.is_finite() || dt <= 0.0 || field.is_empty() {
            return TransitionReport::default();
        }
        let [nx, ny, nz] = field.dims;
        let cells = field.len();
        let mut heat_delta = vec![0.0f32; cells];
        let mut fuel_delta = vec![0.0f32; cells];
        let mut burning = 0usize;
        for z in 0..nz {
            for y in 0..ny {
                for x in 0..nx {
                    let cell = [x, y, z];
                    if !self.is_burning(field, cell) {
                        continue;
                    }
                    burning += 1;
                    let index = (z * ny + y) * nx + x;
                    heat_delta[index] += self.burn_gain.max(0.0) * dt;
                    fuel_delta[index] -= self.fuel_burn.max(0.0) * dt;
                    // Spread: the source warms the six neighbours. A wet
                    // neighbour absorbs it and does not ignite, which is what
                    // stops fire at water without a special case.
                    // `then`, not `then_some`: the closure must be lazy, or
                    // `x - 1` underflows at the boundary even when unused.
                    let neighbours = [
                        (x > 0).then(|| (x - 1, y, z)),
                        (x + 1 < nx).then(|| (x + 1, y, z)),
                        (y > 0).then(|| (x, y - 1, z)),
                        (y + 1 < ny).then(|| (x, y + 1, z)),
                        (z > 0).then(|| (x, y, z - 1)),
                        (z + 1 < nz).then(|| (x, y, z + 1)),
                    ];
                    for neighbour in neighbours.into_iter().flatten() {
                        let neighbour_index = (neighbour.2 * ny + neighbour.1) * nx + neighbour.0;
                        heat_delta[neighbour_index] += self.spread_gain.max(0.0) * dt;
                    }
                }
            }
        }
        if burning == 0 {
            return TransitionReport::default();
        }
        // Write the next state.
        for i in 0..cells {
            let x = i % nx;
            let y = (i / nx) % ny;
            let z = i / (nx * ny);
            let cell = [x, y, z];
            if heat_delta[i] != 0.0 {
                let heat =
                    (field.get(Channel::Heat, cell) + heat_delta[i]).clamp(0.0, RESIDUAL_CEILING);
                field.set(Channel::Heat, cell, heat);
            }
            if fuel_delta[i] != 0.0 {
                let fuel = (field.get(Channel::Fuel, cell) + fuel_delta[i]).clamp(0.0, 1.0);
                field.set(Channel::Fuel, cell, fuel);
            }
        }
        let after = (0..cells)
            .filter(|i| {
                let x = i % nx;
                let y = (i / nx) % ny;
                let z = i / (nx * ny);
                self.is_burning(field, [x, y, z])
            })
            .count();
        TransitionReport {
            burning,
            ignited: after.saturating_sub(burning),
            extinguished: burning.saturating_sub(after),
        }
    }
}

/// One clock step: transport, then transitions. Transport moves the residuals;
/// transitions read them and write the next state. This is the whole order.
pub fn step(
    field: &mut ChannelField,
    laws: ChannelLaws,
    transitions: TransitionLaw,
    dt: f32,
) -> TransitionReport {
    field.step(dt, laws);
    transitions.step(field, dt)
}

/// What one impact deposits. The three "arrow types" are these three values.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ArrowCharge {
    pub heat: f32,
    pub fuel: f32,
    pub wetness: f32,
}

impl ArrowCharge {
    pub const REGULAR: Self = Self {
        heat: 0.0,
        fuel: 0.0,
        wetness: 0.0,
    };
    pub const FIRE: Self = Self {
        heat: 1.0,
        fuel: 1.0,
        wetness: 0.0,
    };
    /// A water balloon: it wets the impact and *absorbs* heat, which is why a
    /// doused burn goes dark instead of leaving a warm patch behind.
    pub const WATER: Self = Self {
        heat: -1.0,
        fuel: 0.0,
        wetness: 1.0,
    };
    pub const SPLASH_RADIUS: usize = 1;

    pub fn is_noop(&self) -> bool {
        self.heat <= 0.0 && self.fuel <= 0.0 && self.wetness <= 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::heat::HeatLaw;

    fn line() -> ChannelField {
        ChannelField::new([6, 1, 1], [0.0; 3], 0.5).unwrap()
    }

    fn hot(field: &mut ChannelField, x: usize) {
        field.set(Channel::Heat, [x, 0, 0], 1.0);
        field.set(Channel::Fuel, [x, 0, 0], 1.0);
    }

    fn fuelled(field: &mut ChannelField, x: usize) {
        field.set(Channel::Fuel, [x, 0, 0], 1.0);
    }

    /// F4.1's gate: fire spreads along fuel.
    #[test]
    fn fire_spreads_along_fuel() {
        let mut field = line();
        hot(&mut field, 1);
        fuelled(&mut field, 2);
        let law = TransitionLaw::default();
        assert!(!law.is_burning(&field, [2, 0, 0]));
        let mut ignited = 0;
        for _ in 0..240 {
            let report = law.step(&mut field, 1.0 / 60.0);
            ignited += report.ignited;
        }
        assert!(
            law.is_burning(&field, [2, 0, 0]),
            "the fuelled neighbour never ignited: heat {}",
            field.get(Channel::Heat, [2, 0, 0])
        );
        assert!(ignited > 0, "no ignition was reported");
    }

    /// F4.1's gate: fire stops at a wet cell — until it dries.
    #[test]
    fn fire_stops_at_a_wet_cell_until_it_dries() {
        let mut field = line();
        hot(&mut field, 1);
        fuelled(&mut field, 2);
        field.set(Channel::Wetness, [2, 0, 0], 0.9);
        let law = TransitionLaw::default();
        let laws = ChannelLaws::default();
        // While wet, the neighbour must not ignite even though it is warmed.
        let mut wet_ignitions = 0usize;
        for _ in 0..120 {
            wet_ignitions += law.step(&mut field, 1.0 / 60.0).ignited;
        }
        assert_eq!(wet_ignitions, 0, "a wet cell ignited");
        assert!(!law.is_burning(&field, [2, 0, 0]));

        // Let it dry on the one clock, then it takes. A thin fuel load burns
        // out in seconds, so ignition is the gate; a permanent flame is not.
        for _ in 0..900 {
            field.step(1.0 / 60.0, laws);
        }
        assert!(
            field.get(Channel::Wetness, [2, 0, 0]) < law.ignition.wet_block,
            "the cell did not dry"
        );
        // The predicate *is* the state: the cell is a source the moment it is
        // dry enough, not one step later.
        assert!(
            law.is_burning(&field, [2, 0, 0]),
            "the dried cell is not a source: heat {} wet {} fuel {}",
            field.get(Channel::Heat, [2, 0, 0]),
            field.get(Channel::Wetness, [2, 0, 0]),
            field.get(Channel::Fuel, [2, 0, 0])
        );
        let fuel_before = field.get(Channel::Fuel, [2, 0, 0]);
        for _ in 0..30 {
            law.step(&mut field, 1.0 / 60.0);
        }
        assert!(
            field.get(Channel::Fuel, [2, 0, 0]) < fuel_before,
            "burning did not consume fuel"
        );
    }

    /// Consume: fuel burns down, and a spent cell stops burning.
    #[test]
    fn fuel_is_consumed_and_the_burn_dies() {
        let mut field = line();
        hot(&mut field, 1);
        let law = TransitionLaw::default();
        assert!(law.is_burning(&field, [1, 0, 0]));
        for _ in 0..400 {
            law.step(&mut field, 1.0 / 60.0);
        }
        let fuel = field.get(Channel::Fuel, [1, 0, 0]);
        assert!(fuel < 0.05, "fuel {fuel} was not consumed");
        assert!(
            !law.is_burning(&field, [1, 0, 0]),
            "a spent cell is still burning"
        );
    }

    /// Wet and Dry are writes of the same channel, not a state machine.
    #[test]
    fn wet_and_dry_move_one_channel() {
        let mut field = line();
        let law = TransitionLaw::default();
        law.wet(&mut field, [0, 0, 0], 0.4);
        assert!((field.get(Channel::Wetness, [0, 0, 0]) - 0.4).abs() < 1.0e-6);
        law.wet(&mut field, [0, 0, 0], 0.9);
        assert_eq!(field.get(Channel::Wetness, [0, 0, 0]), 1.0, "clamped");
        law.dry(&mut field, [0, 0, 0]);
        assert_eq!(field.get(Channel::Wetness, [0, 0, 0]), 0.0);
    }

    /// The order is transport then transitions, and transport can extinguish.
    #[test]
    fn transport_then_transitions_is_one_step() {
        let mut field = line();
        hot(&mut field, 1);
        let laws = ChannelLaws {
            heat: HeatLaw::new(0.2, 0.0), // cool fast
            ..ChannelLaws::default()
        };
        let transitions = TransitionLaw::default();
        let mut reports = TransitionReport::default();
        for _ in 0..120 {
            reports = step(&mut field, laws, transitions, 1.0 / 60.0);
        }
        assert!(
            reports.burning == 0 || reports.extinguished > 0,
            "cooling did not extinguish: {reports:?}"
        );
        assert!(!transitions.is_burning(&field, [1, 0, 0]));
    }
}
