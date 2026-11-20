//! Residual persistence across eviction.
//!
//! The active set is a *selection*; it is not the memory of the world. A
//! section that leaves the active set keeps its residual in this compact store,
//! labelled `Stale`, and the one clock keeps decaying it. Returning re-observes
//! the same residual instead of starting from ambient. The store holds data
//! only — no roots, no selection, no second active set — and it is bounded by a
//! cell budget, evicting the lowest priority first.

use crate::heat::HeatLaw;

/// One section's residual: sparse cells, a priority, and whether the section is
/// currently out of the active set.
#[derive(Clone, Debug, PartialEq)]
pub struct SectionResidual {
    pub section: u64,
    /// The same priority the active set's order uses.
    pub priority: f32,
    /// Sparse `cell -> value`; a compact record, not a field copy.
    pub cells: Vec<(u32, f32)>,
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

    pub fn sample(&self, cell: u32) -> f32 {
        self.cells
            .iter()
            .find(|(index, _)| *index == cell)
            .map(|(_, value)| *value)
            .unwrap_or(0.0)
    }

    /// Cells that still carry heat above the given floor.
    pub fn live_cells(&self, floor: f32) -> usize {
        self.cells
            .iter()
            .filter(|(_, value)| *value > floor)
            .count()
    }
}

/// The compact store. Bounded by cells, ordered by priority then key, so the
/// same section keeps its place and the same section leaves first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ResidualStore {
    records: Vec<SectionResidual>,
    capacity: usize,
    clock: u64,
    dropped: u64,
}

impl ResidualStore {
    pub fn new(capacity: usize) -> Self {
        Self {
            records: Vec::new(),
            capacity: capacity.max(1),
            clock: 0,
            dropped: 0,
        }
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
    }

    fn record_mut(&mut self, section: u64, priority: f32) -> &mut SectionResidual {
        if let Some(index) = self
            .records
            .iter()
            .position(|record| record.section == section)
        {
            self.records[index].priority = priority;
            return &mut self.records[index];
        }
        self.records.push(SectionResidual::new(section, priority));
        self.records.last_mut().expect("just pushed")
    }

    /// Write one cell's residual. Observing a section clears its `Stale` label.
    pub fn deposit(&mut self, section: u64, priority: f32, cell: u32, value: f32) {
        let record = self.record_mut(section, priority);
        record.stale = false;
        if let Some(entry) = record.cells.iter_mut().find(|(index, _)| *index == cell) {
            entry.1 = value;
            return;
        }
        record.cells.push((cell, value));
        self.compact();
    }

    pub fn sample(&self, section: u64, cell: u32) -> f32 {
        self.record(section)
            .map(|record| record.sample(cell))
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
            record.stale = true;
        }
    }

    pub fn is_stale(&self, section: u64) -> bool {
        self.record(section).map(|record| record.stale).unwrap_or(true)
    }

    /// One clock step over every record, evicted or not: the analytic decay is
    /// the same law the active field uses.
    pub fn step(&mut self, dt: f32, law: HeatLaw) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let keep = (-(dt / law.tau.max(1.0e-6))).exp();
        self.clock = self.clock.wrapping_add(1);
        for record in &mut self.records {
            for (_, value) in &mut record.cells {
                *value *= keep;
            }
            record.cells.retain(|(_, value)| *value > 1.0e-4);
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
        let law = HeatLaw::new(30.0, 0.0);
        store.deposit(7, 1.0, 42, 1.0);
        assert!(!store.is_stale(7));

        // The section leaves the active set: labelled stale, still decaying.
        store.evict(7);
        assert!(store.is_stale(7));
        for _ in 0..120 {
            store.step(1.0 / 60.0, law);
        }
        let kept = store.sample(7, 42);
        let expected = (-(120.0f32 / 60.0) / 30.0).exp();
        assert!(kept > 0.0, "the residual reset on eviction");
        assert!(
            (kept - expected).abs() < 1.0e-3,
            "evicted decay {kept} vs {expected}"
        );

        // Returning re-observes it instead of starting from ambient.
        store.deposit(7, 1.0, 42, kept);
        assert!(!store.is_stale(7));
        assert!((store.sample(7, 42) - kept).abs() < 1.0e-6);
    }

    /// The clock decays while evicted even if nothing re-observes the section.
    #[test]
    fn an_evicted_record_keeps_a_clock() {
        let mut store = ResidualStore::new(16);
        store.deposit(3, 1.0, 1, 0.5);
        store.evict(3);
        for _ in 0..10 {
            store.step(0.1, HeatLaw::new(10.0, 0.0));
        }
        assert_eq!(store.clock(), 10);
        assert_eq!(store.record(3).unwrap().clock, 10);
        assert!(store.sample(3, 1) < 0.5);
    }

    /// The store is bounded: the lowest priority leaves first and the count
    /// cannot grow without limit.
    #[test]
    fn the_store_is_bounded_by_its_cell_budget() {
        let mut store = ResidualStore::new(8);
        for step in 0..20u32 {
            store.deposit(1, 0.2, step, 1.0);
            store.deposit(2, 0.9, step, 1.0);
            assert!(store.cells() <= 8, "cells {}", store.cells());
            assert!(store.sections() <= 2);
        }
        assert!(store.dropped() > 0, "nothing was ever evicted");
        // The high-priority section kept its cells; the low one lost most.
        assert_eq!(store.sample(2, 19), 1.0);
    }

    /// A tiny residual is reclaimed rather than stored forever.
    #[test]
    fn decayed_cells_are_reclaimed() {
        let mut store = ResidualStore::new(64);
        store.deposit(5, 1.0, 9, 1.0);
        for _ in 0..2000 {
            store.step(1.0, HeatLaw::new(1.0, 0.0));
        }
        assert_eq!(store.sample(5, 9), 0.0);
        assert_eq!(store.sections(), 1, "the section record itself is kept");
    }
}
