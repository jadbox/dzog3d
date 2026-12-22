//! One residency manager for the field's bounded caches.
//!
//! Pages, charts, materials, atlas tiles, shadow slots, and lights are
//! different sampling resolutions of the same active set. Their capacities may
//! differ, but the eviction order is one relation: higher priority survives,
//! then newer stamp, then kind/key for determinism.

use std::cmp::Ordering;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ResidentKind {
    Page = 0,
    Chart = 1,
    Material = 2,
    Texture = 3,
    Shadow = 4,
    Light = 5,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Resident {
    pub kind: ResidentKind,
    pub key: u64,
    pub priority: f32,
    /// Recency within the kind; zero when priority alone orders it.
    pub stamp: u64,
}

impl Resident {
    pub fn new(kind: ResidentKind, key: u64, priority: f32, stamp: u64) -> Self {
        Self {
            kind,
            key,
            priority,
            stamp,
        }
    }
}

/// The one eviction order. `a` before `b` means `a` survives an eviction.
pub fn order(a: &Resident, b: &Resident) -> Ordering {
    b.priority
        .total_cmp(&a.priority)
        .then(b.stamp.cmp(&a.stamp))
        .then(a.kind.cmp(&b.kind))
        .then(a.key.cmp(&b.key))
}

/// A bounded set of residents selected by one order. The manager does not own
/// the caches; it owns their selection law.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Residency {
    pub items: Vec<Resident>,
    /// How many of the sorted `items` the last selection kept. Selection is a
    /// projection of the candidate set, not an edit of it: a later, different
    /// limit must be able to re-project the same candidates.
    active: usize,
}

impl Residency {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, resident: Resident) {
        self.items.push(resident);
        self.active = 0;
    }

    pub fn extend(&mut self, residents: impl IntoIterator<Item = Resident>) {
        self.items.extend(residents);
        self.active = 0;
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.active = 0;
    }

    /// The best `limit` residents under the one order. The returned list is the
    /// active set; the remainder stays as the labelled fallback. Selecting
    /// twice is idempotent, and selecting a *larger* limit after a smaller one
    /// re-projects the same candidates rather than the truncated survivors.
    pub fn select(&mut self, limit: usize) -> Vec<Resident> {
        self.items.sort_by(order);
        self.items.dedup_by(|a, b| a == b);
        self.active = limit.min(self.items.len());
        self.items[..self.active].to_vec()
    }

    /// The active set as of the last selection.
    pub fn active(&self) -> &[Resident] {
        &self.items[..self.active.min(self.items.len())]
    }

    /// The labelled fallback: candidates the last selection did not keep.
    pub fn fallback(&self) -> &[Resident] {
        let active = self.active.min(self.items.len());
        &self.items[active..]
    }

    /// The first resident an eviction would remove.
    pub fn lowest(&self) -> Option<Resident> {
        self.items.iter().copied().max_by(order)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_order_spans_pages_charts_materials_textures_and_shadows() {
        let mut residency = Residency::new();
        residency.push(Resident::new(ResidentKind::Page, 1, 0.5, 10));
        residency.push(Resident::new(ResidentKind::Chart, 2, 0.9, 0));
        residency.push(Resident::new(ResidentKind::Material, 3, 0.9, 4));
        residency.push(Resident::new(ResidentKind::Texture, 4, 0.2, 99));
        residency.push(Resident::new(ResidentKind::Shadow, 5, 0.9, 4));
        assert_eq!(residency.lowest().unwrap().kind, ResidentKind::Texture);
        let selected = residency.select(3);
        assert_eq!(selected[0].kind, ResidentKind::Material);
        assert_eq!(selected[1].kind, ResidentKind::Shadow);
        assert_eq!(selected[2].kind, ResidentKind::Chart);
    }

    #[test]
    fn selection_is_idempotent_and_reprojectable() {
        let mut residency = Residency::new();
        for (key, priority) in [(1u64, 0.2f32), (2, 0.9), (3, 0.5), (4, 0.7)] {
            residency.push(Resident::new(ResidentKind::Chart, key, priority, 0));
        }
        let once = residency.select(2);
        let twice = residency.select(2);
        assert_eq!(once, twice, "select(select(S)) = select(S)");
        // A larger limit after a smaller one must see the same candidate set.
        let mut wide = Residency::new();
        for (key, priority) in [(1u64, 0.2f32), (2, 0.9), (3, 0.5), (4, 0.7)] {
            wide.push(Resident::new(ResidentKind::Chart, key, priority, 0));
        }
        let direct = wide.select(4);
        assert_eq!(
            residency.select(4),
            direct,
            "re-projection after a narrow select"
        );
        assert_eq!(residency.fallback().len(), 0);
    }

    #[test]
    fn one_order_is_total_so_a_permutation_cannot_move_the_set() {
        let pairs = [(1u64, 0.5f32, 3u64), (2, 0.5, 1), (3, 0.9, 0), (4, 0.1, 9)];
        let mut forward = Residency::new();
        for (key, priority, stamp) in pairs {
            forward.push(Resident::new(ResidentKind::Chart, key, priority, stamp));
        }
        let mut reversed = Residency::new();
        for (key, priority, stamp) in pairs.iter().rev() {
            reversed.push(Resident::new(ResidentKind::Chart, *key, *priority, *stamp));
        }
        let key_set = |selected: Vec<Resident>| {
            let mut keys: Vec<u64> = selected.into_iter().map(|r| r.key).collect();
            keys.sort_unstable();
            keys
        };
        assert_eq!(
            key_set(forward.select(2)),
            key_set(reversed.select(2)),
            "a priority permutation cannot move the selected set"
        );
    }

    #[test]
    fn one_order_evicts_the_lowest_priority_then_oldest() {
        let mut residency = Residency::new();
        residency.push(Resident::new(ResidentKind::Material, 10, 0.0, 3));
        residency.push(Resident::new(ResidentKind::Material, 11, 0.0, 1));
        residency.push(Resident::new(ResidentKind::Material, 12, 0.0, 2));
        assert_eq!(residency.lowest().unwrap().key, 11);
    }
}
