//! Residual persistence across eviction.
//!
//! The active set is a *selection*; it is not the memory of the world. A
//! section that leaves the active set keeps its residual in this compact store,
//! labelled `Stale`, and the one clock keeps decaying it. Returning re-observes
//! the same residual instead of starting from ambient. The store holds data
//! only — no roots, no selection, no second active set — and it is bounded by a
//! cell budget, evicting the lowest priority first.

use std::sync::Arc;

use crate::heat::{Channel, ChannelLaws};

/// When a cell starts to burn: enough heat, a dry enough surface, and fuel.
/// A transition reads the residuals; it does not own a timer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IgnitionLaw {
    pub heat: f32,
    pub wet_block: f32,
    pub min_fuel: f32,
}

impl Default for IgnitionLaw {
    fn default() -> Self {
        Self {
            heat: 0.5,
            wet_block: 0.25,
            min_fuel: 0.05,
        }
    }
}

impl IgnitionLaw {
    pub fn ignites(&self, heat: f32, wetness: f32, fuel: f32) -> bool {
        heat >= self.heat && wetness < self.wet_block && fuel >= self.min_fuel
    }
}

/// One section's residual: sparse cells, a priority, and whether the section is
/// currently out of the active set.
#[derive(Clone, Debug, PartialEq)]
pub struct SectionResidual {
    pub section: u64,
    /// The same priority the active set's order uses.
    pub priority: f32,
    /// Sparse `(channel, cell) -> value`; a compact record, not a field copy.
    pub cells: Vec<(Channel, u32, f32)>,
    /// True while the section is out of the active set. It is decayed, not
    /// reset, and it is re-observed on return.
    pub stale: bool,
    /// The clock step this record last advanced on.
    pub clock: u64,
}

impl SectionResidual {
    fn new(section: u64, priority: f32) -> Self {
        Self {
            section,
            priority,
            cells: Vec::new(),
            stale: true,
            clock: 0,
        }
    }

    pub fn sample(&self, channel: Channel, cell: u32) -> f32 {
        self.cells
            .iter()
            .find(|(key, index, _)| *key == channel && *index == cell)
            .map(|(_, _, value)| *value)
            .unwrap_or(0.0)
    }

    /// Cells of one channel that still carry a residual above the floor.
    pub fn live_cells(&self, channel: Channel, floor: f32) -> usize {
        self.cells
            .iter()
            .filter(|(key, _, value)| *key == channel && *value > floor)
            .count()
    }
}

/// One compact re-enfolded rubble record: the minimal data needed to unfold a
/// settled brick again. Geometry/shape/material details live in the template
/// table keyed by `template_id`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RubbleRecord {
    pub template_id: u32,
    /// Current settled pose: `[x, y, z, qx, qy, qz, qw]`.
    pub pose: [f32; 7],
    /// Original rest anchor `[x, y, z]` for zero-seam re-unfolding.
    pub rest_p: [f32; 3],
    /// Material slot/style id shared by the template and wall relations.
    pub material_id: u32,
}

/// The compact store. Bounded by cells, ordered by priority then key, so the
/// same section keeps its place and the same section leaves first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ResidualStore {
    records: Vec<Arc<SectionResidual>>,
    rubble: Vec<RubbleRecord>,
    capacity: usize,
    clock: u64,
    dropped: u64,
}

impl ResidualStore {
    pub fn new(capacity: usize) -> Self {
        Self {
            records: Vec::new(),
            rubble: Vec::new(),
            capacity: capacity.max(1),
            clock: 0,
            dropped: 0,
        }
    }

    /// Re-enfolded rubble records, oldest first. Bounded by the same capacity
    /// budget; pushing past it evicts the oldest settled record.
    pub fn rubble(&self) -> &[RubbleRecord] {
        &self.rubble
    }

    pub fn rubble_len(&self) -> usize {
        self.rubble.len()
    }

    pub fn push_rubble(&mut self, record: RubbleRecord) -> usize {
        if self.rubble.len() >= self.capacity {
            self.rubble.remove(0);
        }
        self.rubble.push(record);
        self.rubble.len()
    }

    pub fn remove_rubble(&mut self, index: usize) -> Option<RubbleRecord> {
        (index < self.rubble.len()).then(|| self.rubble.remove(index))
    }

    pub fn clear_rubble(&mut self) {
        self.rubble.clear();
    }

    pub fn sections(&self) -> usize {
        self.records.len()
    }

    pub fn cells(&self) -> usize {
        self.records.iter().map(|record| record.cells.len()).sum()
    }

    pub fn dropped(&self) -> u64 {
        self.dropped
    }

    pub fn clock(&self) -> u64 {
        self.clock
    }

    pub fn record(&self, section: u64) -> Option<&SectionResidual> {
        self.records
            .iter()
            .find(|record| record.section == section)
            .map(|record| record.as_ref())
    }

    /// A counterfactual branch. Records are shared until the branch writes one
    /// section; `Arc::make_mut` then copies only that section.
    pub fn branch(&self) -> Self {
        self.clone()
    }

    /// Number of records still structurally shared with another branch.
    pub fn shared_sections(&self, other: &Self) -> usize {
        self.records
            .iter()
            .filter(|record| other.records.iter().any(|other| Arc::ptr_eq(record, other)))
            .count()
    }

    fn record_mut(&mut self, section: u64, priority: f32) -> &mut SectionResidual {
        if let Some(index) = self
            .records
            .iter()
            .position(|record| record.section == section)
        {
            let record = Arc::make_mut(&mut self.records[index]);
            record.priority = priority;
            return record;
        }
        self.records
            .push(Arc::new(SectionResidual::new(section, priority)));
        Arc::make_mut(self.records.last_mut().expect("just pushed"))
    }

    /// Write one cell's residual. Observing a section clears its `Stale` label.
    pub fn deposit(
        &mut self,
        section: u64,
        priority: f32,
        channel: Channel,
        cell: u32,
        value: f32,
    ) {
        let record = self.record_mut(section, priority);
        record.stale = false;
        if let Some(entry) = record
            .cells
            .iter_mut()
            .find(|(key, index, _)| *key == channel && *index == cell)
        {
            entry.2 = value;
            return;
        }
        record.cells.push((channel, cell, value));
        self.compact();
    }

    pub fn sample(&self, section: u64, channel: Channel, cell: u32) -> f32 {
        self.record(section)
            .map(|record| record.sample(channel, cell))
            .unwrap_or(0.0)
    }

    /// The section left the active set. Its residual stays; only the label
    /// changes, and the clock keeps decaying it.
    pub fn evict(&mut self, section: u64) {
        if let Some(record) = self
            .records
            .iter_mut()
            .find(|record| record.section == section)
        {
            Arc::make_mut(record).stale = true;
        }
    }

    pub fn is_stale(&self, section: u64) -> bool {
        self.record(section)
            .map(|record| record.stale)
            .unwrap_or(true)
    }

    /// One clock step over every record, evicted or not: the analytic decay is
    /// the same law the active field uses.
    pub fn step(&mut self, dt: f32, laws: ChannelLaws) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let keep: [f32; Channel::COUNT] = Channel::ALL.map(|channel| {
            let law = laws.law(channel);
            (-(dt / law.tau.max(1.0e-6))).exp()
        });
        self.clock = self.clock.wrapping_add(1);
        for record in &mut self.records {
            let record = Arc::make_mut(record);
            for (channel, _, value) in &mut record.cells {
                *value *= keep[channel.as_index()];
            }
            record.cells.retain(|(_, _, value)| *value > 1.0e-4);
            record.clock = self.clock;
        }
    }

    /// Keep the store inside its cell budget: the lowest priority leaves first,
    /// and the same priority leaves the larger section key first, matching the
    /// active set's total order.
    pub fn compact(&mut self) {
        while self.cells() > self.capacity && !self.records.is_empty() {
            let victim = self
                .records
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| {
                    a.priority
                        .total_cmp(&b.priority)
                        .then(b.section.cmp(&a.section))
                })
                .map(|(index, _)| index);
            if let Some(index) = victim {
                self.records.remove(index);
                self.dropped += 1;
            } else {
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The gate: heat survives eviction and does not reset on return.
    #[test]
    fn leave_and_return_does_not_reset_the_residual() {
        let mut store = ResidualStore::new(64);
        let laws = ChannelLaws::default();
        store.deposit(7, 1.0, Channel::Heat, 42, 1.0);
        assert!(!store.is_stale(7));

        store.evict(7);
        assert!(store.is_stale(7));
        for _ in 0..120 {
            store.step(1.0 / 60.0, laws);
        }
        let kept = store.sample(7, Channel::Heat, 42);
        let expected = (-(120.0f32 / 60.0) / laws.heat.tau).exp();
        assert!(kept > 0.0, "the residual reset on eviction");
        assert!(
            (kept - expected).abs() < 1.0e-3,
            "evicted decay {kept} vs {expected}"
        );

        store.deposit(7, 1.0, Channel::Heat, 42, kept);
        assert!(!store.is_stale(7));
        assert!((store.sample(7, Channel::Heat, 42) - kept).abs() < 1.0e-6);
    }

    #[test]
    fn cow_branch_shares_until_a_section_is_touched() {
        let mut base = ResidualStore::new(64);
        base.deposit(1, 1.0, Channel::Heat, 10, 0.8);
        base.deposit(2, 1.0, Channel::Heat, 20, 0.6);
        let mut branch = base.branch();
        assert_eq!(base.shared_sections(&branch), 2);
        branch.deposit(1, 1.0, Channel::Heat, 10, 0.2);
        assert_eq!(base.sample(1, Channel::Heat, 10), 0.8);
        assert_eq!(branch.sample(1, Channel::Heat, 10), 0.2);
        assert_eq!(base.sample(2, Channel::Heat, 20), 0.6);
        assert_eq!(branch.sample(2, Channel::Heat, 20), 0.6);
        assert_eq!(base.shared_sections(&branch), 1);
    }

    #[test]
    fn an_evicted_record_keeps_a_clock() {
        let mut store = ResidualStore::new(16);
        store.deposit(3, 1.0, Channel::Heat, 1, 0.5);
        store.evict(3);
        for _ in 0..10 {
            store.step(0.1, ChannelLaws::default());
        }
        assert_eq!(store.clock(), 10);
        assert_eq!(store.record(3).unwrap().clock, 10);
        assert!(store.sample(3, Channel::Heat, 1) < 0.5);
    }

    #[test]
    fn the_store_is_bounded_by_its_cell_budget() {
        let mut store = ResidualStore::new(8);
        for step in 0..20u32 {
            store.deposit(1, 0.2, Channel::Heat, step, 1.0);
            store.deposit(2, 0.9, Channel::Heat, step, 1.0);
            assert!(store.cells() <= 8, "cells {}", store.cells());
        }
        assert!(store.dropped() > 0, "nothing was ever evicted");
        assert_eq!(store.sample(2, Channel::Heat, 19), 1.0);
    }

    #[test]
    fn decayed_cells_are_reclaimed() {
        let mut store = ResidualStore::new(64);
        store.deposit(5, 1.0, Channel::Heat, 9, 1.0);
        for _ in 0..2000 {
            store.step(1.0, ChannelLaws::default());
        }
        assert_eq!(store.sample(5, Channel::Heat, 9), 0.0);
        assert_eq!(store.sections(), 1, "the section record itself is kept");
    }

    /// F2.3's gate: a wet cell does not ignite while a dry one does.
    #[test]
    fn water_blocks_ignition() {
        let law = IgnitionLaw::default();
        let mut store = ResidualStore::new(64);
        // Two cells of one section, both hot and fuelled; one is soaked.
        store.deposit(11, 1.0, Channel::Heat, 1, 0.9);
        store.deposit(11, 1.0, Channel::Fuel, 1, 1.0);
        store.deposit(11, 1.0, Channel::Heat, 2, 0.9);
        store.deposit(11, 1.0, Channel::Fuel, 2, 1.0);
        store.deposit(11, 1.0, Channel::Wetness, 2, 0.8);

        let ignites = |store: &ResidualStore, cell: u32| {
            law.ignites(
                store.sample(11, Channel::Heat, cell),
                store.sample(11, Channel::Wetness, cell),
                store.sample(11, Channel::Fuel, cell),
            )
        };
        assert!(ignites(&store, 1), "the dry cell must ignite");
        assert!(!ignites(&store, 2), "the wet cell must not ignite");

        // A wet cell dries, and then it ignites: the same residuals, later.
        // Drying from 0.8 past the 0.25 block takes tau*ln(0.8/0.25) ~ 9.3 s,
        // so fifteen seconds is the honest horizon, not four.
        for _ in 0..900 {
            store.step(1.0 / 60.0, ChannelLaws::default());
        }
        let wetness = store.sample(11, Channel::Wetness, 2);
        assert!(wetness < law.wet_block, "wetness {wetness} did not dry");
        assert!(ignites(&store, 2), "the dried cell must ignite");
    }

    /// F2.3: fuel burns down — the channel is consumed on the same clock.
    #[test]
    fn fuel_burns_down() {
        let mut store = ResidualStore::new(32);
        let laws = ChannelLaws::default();
        store.deposit(4, 1.0, Channel::Fuel, 3, 1.0);
        for _ in 0..180 {
            store.step(1.0 / 60.0, laws);
        }
        let fuel = store.sample(4, Channel::Fuel, 3);
        let expected = (-3.0f32 / laws.fuel.tau).exp();
        assert!(
            (fuel - expected).abs() < 1.0e-3,
            "fuel {fuel} vs {expected}"
        );
        assert!(fuel < 1.0, "fuel was not consumed");
    }

    /// Channels share the store and the clock, and do not leak into each other.
    #[test]
    fn channels_share_the_store_without_mixing() {
        let mut store = ResidualStore::new(32);
        store.deposit(1, 1.0, Channel::Heat, 5, 0.75);
        store.deposit(1, 1.0, Channel::Wetness, 5, 0.40);
        assert_eq!(store.sample(1, Channel::Heat, 5), 0.75);
        assert_eq!(store.sample(1, Channel::Wetness, 5), 0.40);
        assert_eq!(store.sample(1, Channel::Fuel, 5), 0.0);
        assert_eq!(store.sections(), 1, "one record carries both channels");
        assert_eq!(store.cells(), 2);
        // One clock, two time constants.
        store.step(1.0, ChannelLaws::default());
        let heat = store.sample(1, Channel::Heat, 5);
        let wet = store.sample(1, Channel::Wetness, 5);
        assert!(
            wet < heat,
            "wetness ({wet}) must decay faster than heat ({heat})"
        );
    }

    #[test]
    fn rubble_records_are_compact_and_bounded() {
        let mut store = ResidualStore::new(2);
        let record = |i: u32| RubbleRecord {
            template_id: i,
            pose: [i as f32; 7],
            rest_p: [0.25; 3],
            material_id: i % 3,
        };
        store.push_rubble(record(0));
        store.push_rubble(record(1));
        assert_eq!(store.rubble_len(), 2);
        store.push_rubble(record(2));
        assert_eq!(store.rubble_len(), 2, "oldest rubble evicted at capacity");
        assert_eq!(store.rubble()[0].template_id, 1);
        let removed = store.remove_rubble(0).expect("remove rubble");
        assert_eq!(removed.template_id, 1);
        assert_eq!(store.rubble_len(), 1);
        store.clear_rubble();
        assert!(store.rubble().is_empty());
    }
}
