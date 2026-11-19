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
}

impl Residency {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, resident: Resident) {
        self.items.push(resident);
    }

    pub fn extend(&mut self, residents: impl IntoIterator<Item = Resident>) {
        self.items.extend(residents);
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    /// Keep the best `limit` residents under the one order. The returned list
    /// is the active set; the remaining items are the labelled fallback.
    pub fn select(&mut self, limit: usize) -> Vec<Resident> {
        self.items.sort_by(order);
        self.items.truncate(limit);
        self.items.clone()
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
    fn one_order_evicts_the_lowest_priority_then_oldest() {
        let mut residency = Residency::new();
        residency.push(Resident::new(ResidentKind::Material, 10, 0.0, 3));
        residency.push(Resident::new(ResidentKind::Material, 11, 0.0, 1));
        residency.push(Resident::new(ResidentKind::Material, 12, 0.0, 2));
        assert_eq!(residency.lowest().unwrap().key, 11);
    }
}
