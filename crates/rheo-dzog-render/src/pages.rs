//! Field pages: frame-keyed local sections and one active residency set.
//!
//! A page is not a room. Its key is an integer coordinate in the `FieldFrame`;
//! a page may contain several rooms, a doorway, a cave mouth, or open terrain.
//! The table selects which local sections are resident. The renderer still sees
//! one support field, one active set, and one provenance channel.

use std::collections::{BTreeMap, BTreeSet};

/// One world frame. Pages, bricks, charts, probes, and the camera share it.
/// `motor` is a unit quaternion `[w, x, y, z]` plus reserved components; the
/// frame applies rotation, scale, and translation. A rebase is one event.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldFrame {
    pub origin: [f32; 3],
    pub scale: f32,
    pub motor: [f32; 8],
    pub epoch: u64,
}

impl Default for FieldFrame {
    fn default() -> Self {
        Self {
            origin: [0.0; 3],
            scale: 1.0,
            motor: [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            epoch: 0,
        }
    }
}

impl FieldFrame {
    pub fn world_to_frame(&self, p: [f32; 3]) -> [f32; 3] {
        let q = [self.motor[0], self.motor[1], self.motor[2], self.motor[3]];
        let v = [
            p[0] - self.origin[0],
            p[1] - self.origin[1],
            p[2] - self.origin[2],
        ];
        let rotated = rotate_inverse(q, v);
        let scale = self.scale.max(1.0e-6);
        [rotated[0] / scale, rotated[1] / scale, rotated[2] / scale]
    }

    pub fn frame_to_world(&self, p: [f32; 3]) -> [f32; 3] {
        let q = [self.motor[0], self.motor[1], self.motor[2], self.motor[3]];
        let scaled = [p[0] * self.scale, p[1] * self.scale, p[2] * self.scale];
        let rotated = rotate_forward(q, scaled);
        [
            rotated[0] + self.origin[0],
            rotated[1] + self.origin[1],
            rotated[2] + self.origin[2],
        ]
    }

    /// Rebase by an integer page shift. Keys shift by `-delta_pages`; world
    /// geometry is unchanged, so a parity test compares bounds not keys.
    pub fn rebase_pages(&mut self, page_size: f32, delta_pages: [i32; 3]) {
        let shift = [
            delta_pages[0] as f32 * page_size * self.scale,
            delta_pages[1] as f32 * page_size * self.scale,
            delta_pages[2] as f32 * page_size * self.scale,
        ];
        let rotated = rotate_forward(
            [self.motor[0], self.motor[1], self.motor[2], self.motor[3]],
            shift,
        );
        for axis in 0..3 {
            self.origin[axis] += rotated[axis];
        }
        self.epoch = self.epoch.wrapping_add(1);
    }
}

fn rotate_forward(q: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    let u = [q[1], q[2], q[3]];
    let s = q[0];
    let uv = cross(u, v);
    let uuv = cross(u, uv);
    [
        v[0] + 2.0 * (s * uv[0] + uuv[0]),
        v[1] + 2.0 * (s * uv[1] + uuv[1]),
        v[2] + 2.0 * (s * uv[2] + uuv[2]),
    ]
}

fn rotate_inverse(q: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    rotate_forward([q[0], -q[1], -q[2], -q[3]], v)
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Sampling level of a page. LOD is a resolution, not an ontology.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PageLod {
    Near,
    Mid,
    Far,
}

/// A page's residency state. `Stale` is a labelled coarse fallback; `Unknown`
/// is a section that has never been loaded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageProvenance {
    Resident,
    Stale,
    Unknown,
}

/// One local section in the one field frame.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldPage {
    pub key: [i32; 3],
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub lod: PageLod,
    pub priority: f32,
    pub last_used: u64,
    pub provenance: PageProvenance,
}

impl FieldPage {
    pub fn center(&self) -> [f32; 3] {
        [
            0.5 * (self.min[0] + self.max[0]),
            0.5 * (self.min[1] + self.max[1]),
            0.5 * (self.min[2] + self.max[2]),
        ]
    }
}

/// One residency manager over frame-keyed pages. The page set is a projection;
/// eviction is `Stale`, never a hidden second world.
pub struct FieldPageTable {
    page_size: f32,
    budget: usize,
    generation: u64,
    transform: FieldFrame,
    pages: BTreeMap<[i32; 3], FieldPage>,
    occupied: Option<BTreeSet<[i32; 3]>>,
    resident: Vec<[i32; 3]>,
    stale: BTreeSet<[i32; 3]>,
    pending: Option<Vec<FieldPage>>,
    pending_age: u8,
    stream_latency: u8,
}

impl FieldPageTable {
    pub fn new(page_size: f32, budget: usize) -> Result<Self, String> {
        if !page_size.is_finite() || page_size <= 0.0 {
            return Err("field page size must be positive".into());
        }
        if budget == 0 {
            return Err("field page budget must be positive".into());
        }
        Ok(Self {
            page_size,
            budget,
            generation: 0,
            transform: FieldFrame::default(),
            pages: BTreeMap::new(),
            occupied: None,
            resident: Vec::new(),
            stale: BTreeSet::new(),
            pending: None,
            pending_age: 0,
            stream_latency: 1,
        })
    }

    pub fn page_size(&self) -> f32 {
        self.page_size
    }

    pub fn budget(&self) -> usize {
        self.budget
    }

    pub fn frame(&self) -> u64 {
        self.generation
    }

    /// A page selection becomes resident after this many frame boundaries.
    /// `1` is the one-frame deferred path; larger values model streaming.
    pub fn set_stream_latency(&mut self, frames: u8) {
        self.stream_latency = frames.max(1);
    }

    pub fn stream_latency(&self) -> u8 {
        self.stream_latency
    }

    pub fn key_at(&self, p: [f32; 3]) -> [i32; 3] {
        let local = self.transform.world_to_frame(p);
        [
            (local[0] / self.page_size).floor() as i32,
            (local[1] / self.page_size).floor() as i32,
            (local[2] / self.page_size).floor() as i32,
        ]
    }

    pub fn bounds(&self, key: [i32; 3]) -> ([f32; 3], [f32; 3]) {
        let min = self.transform.frame_to_world([
            key[0] as f32 * self.page_size,
            key[1] as f32 * self.page_size,
            key[2] as f32 * self.page_size,
        ]);
        let max = self.transform.frame_to_world([
            (key[0] as f32 + 1.0) * self.page_size,
            (key[1] as f32 + 1.0) * self.page_size,
            (key[2] as f32 + 1.0) * self.page_size,
        ]);
        (min, max)
    }

    /// One key in the occupied relation, in the current frame.
    pub fn occupied_contains(&self, key: [i32; 3]) -> bool {
        self.occupied
            .as_ref()
            .is_none_or(|occupied| occupied.contains(&key))
    }

    /// Restrict residency candidates to pages that actually carry sections.
    /// Empty air pages must not consume the page budget.
    pub fn set_occupied(&mut self, keys: impl IntoIterator<Item = [i32; 3]>) {
        self.occupied = Some(keys.into_iter().collect());
    }

    pub fn clear_occupied(&mut self) {
        self.occupied = None;
    }

    pub fn field_frame(&self) -> FieldFrame {
        self.transform
    }

    /// One rebase event for every page/brick/chart key. World content is
    /// unchanged; keys shift by the integer page delta.
    pub fn rebase_pages(&mut self, delta_pages: [i32; 3]) {
        self.transform.rebase_pages(self.page_size, delta_pages);
        let shift = [
            -delta_pages[0] as f32,
            -delta_pages[1] as f32,
            -delta_pages[2] as f32,
        ];
        let shifted = |key: [i32; 3]| -> [i32; 3] {
            [
                key[0] + shift[0] as i32,
                key[1] + shift[1] as i32,
                key[2] + shift[2] as i32,
            ]
        };
        let old_pages = std::mem::take(&mut self.pages);
        for (key, mut page) in old_pages {
            page.key = shifted(key);
            self.pages.insert(page.key, page);
        }
        for key in &mut self.resident {
            *key = shifted(*key);
        }
        self.stale = self.stale.iter().map(|key| shifted(*key)).collect();
        // The occupied set is the page-key relation the selector reads; it must
        // move with the frame or selection drops every shifted page.
        if let Some(occupied) = &mut self.occupied {
            *occupied = occupied.iter().map(|key| shifted(*key)).collect();
        }
        if let Some(pending) = &mut self.pending {
            for page in pending.iter_mut() {
                page.key = shifted(page.key);
            }
        }
    }

    /// Select the resident set for this frame and apply it immediately. This
    /// is the synchronous path; `begin_update` / `commit_pending` defer the
    /// same selection by one frame.
    pub fn update(&mut self, camera: [f32; 3], forward: [f32; 3], radius: f32) -> &[[i32; 3]] {
        let candidates = self.select(camera, forward, radius);
        self.apply(candidates);
        &self.resident
    }

    /// Select the union of several views as one page set. This is the
    /// split-screen/network-shape path: views are projections over one field,
    /// not separate residency managers.
    pub fn begin_update_views(&mut self, views: &[([f32; 3], [f32; 3], f32)]) -> &[[i32; 3]] {
        if views.is_empty() {
            return &self.resident;
        }
        if self.pending.is_none() {
            self.pending_age = 0;
        }
        let mut merged: std::collections::BTreeMap<[i32; 3], FieldPage> =
            std::collections::BTreeMap::new();
        for (camera, forward, radius) in views {
            for page in self.select(*camera, *forward, *radius) {
                merged
                    .entry(page.key)
                    .and_modify(|existing| {
                        existing.priority = existing.priority.max(page.priority);
                        existing.lod = existing.lod.min(page.lod);
                    })
                    .or_insert(page);
            }
        }
        let mut candidates: Vec<FieldPage> = merged.into_values().collect();
        candidates.sort_by(|a, b| {
            b.priority
                .partial_cmp(&a.priority)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.key.cmp(&b.key))
        });
        candidates.truncate(self.budget);
        self.pending = Some(candidates);
        &self.resident
    }

    /// Select the next resident set without applying it. The current resident
    /// set stays visible; pending pages are `Unknown` until `commit_pending`.
    pub fn begin_update(
        &mut self,
        camera: [f32; 3],
        forward: [f32; 3],
        radius: f32,
    ) -> &[[i32; 3]] {
        if self.pending.is_none() {
            self.pending_age = 0;
        }
        self.pending = Some(self.select(camera, forward, radius));
        &self.resident
    }

    /// Advance the streaming queue at a frame boundary. The selection commits
    /// only after `stream_latency` boundaries; until then its pages are
    /// `Unknown` and the previous resident set remains visible.
    pub fn commit_pending(&mut self) {
        if self.pending.is_some() {
            self.pending_age = self.pending_age.saturating_add(1);
            if self.pending_age >= self.stream_latency
                && let Some(candidates) = self.pending.take()
            {
                self.pending_age = 0;
                self.apply(candidates);
            }
        }
    }

    /// Force the pending selection (door/destruction transition).
    pub fn flush_pending(&mut self) {
        if let Some(candidates) = self.pending.take() {
            self.pending_age = 0;
            self.apply(candidates);
        }
    }

    pub fn pending(&self) -> &[FieldPage] {
        self.pending.as_deref().unwrap_or(&[])
    }

    pub fn pending_count(&self) -> usize {
        self.pending.as_ref().map_or(0, Vec::len)
    }

    /// Per-view visibility over the one resident set. It never mutates the
    /// simulation residency; it is the labelled render projection of a view.
    pub fn view_residency(
        &self,
        camera: [f32; 3],
        forward: [f32; 3],
        radius: f32,
    ) -> Vec<[i32; 3]> {
        let candidates = self.view_candidates(camera, forward, radius, self.generation);
        let resident: std::collections::BTreeSet<[i32; 3]> =
            self.resident.iter().copied().collect();
        let mut pages: Vec<[i32; 3]> = candidates
            .into_iter()
            .filter(|page| resident.contains(&page.key))
            .map(|page| page.key)
            .collect();
        pages.sort();
        pages
    }

    fn select(&mut self, camera: [f32; 3], forward: [f32; 3], radius: f32) -> Vec<FieldPage> {
        self.generation = self.generation.wrapping_add(1);
        let generation = self.generation;
        let mut candidates = self.view_candidates(camera, forward, radius, generation);
        candidates.sort_by(|a, b| {
            b.priority
                .partial_cmp(&a.priority)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.key.cmp(&b.key))
        });
        candidates.truncate(self.budget);
        candidates
    }

    fn view_candidates(
        &self,
        camera: [f32; 3],
        forward: [f32; 3],
        radius: f32,
        generation: u64,
    ) -> Vec<FieldPage> {
        let radius = radius.max(self.page_size);
        let hysteresis = self.page_size * 0.75;
        let lo = self.key_at([
            camera[0] - radius - hysteresis,
            camera[1] - radius - hysteresis,
            camera[2] - radius - hysteresis,
        ]);
        let hi = self.key_at([
            camera[0] + radius + hysteresis,
            camera[1] + radius + hysteresis,
            camera[2] + radius + hysteresis,
        ]);
        let forward_len =
            (forward[0] * forward[0] + forward[1] * forward[1] + forward[2] * forward[2])
                .sqrt()
                .max(1.0e-6);
        let forward = [
            forward[0] / forward_len,
            forward[1] / forward_len,
            forward[2] / forward_len,
        ];
        let mut candidates = Vec::new();
        for z in lo[2]..=hi[2] {
            for y in lo[1]..=hi[1] {
                for x in lo[0]..=hi[0] {
                    let key = [x, y, z];
                    if let Some(occupied) = &self.occupied
                        && !occupied.contains(&key)
                    {
                        continue;
                    }
                    let (min, max) = self.bounds(key);
                    let center = [
                        0.5 * (min[0] + max[0]),
                        0.5 * (min[1] + max[1]),
                        0.5 * (min[2] + max[2]),
                    ];
                    let offset = [
                        center[0] - camera[0],
                        center[1] - camera[1],
                        center[2] - camera[2],
                    ];
                    let distance =
                        (offset[0] * offset[0] + offset[1] * offset[1] + offset[2] * offset[2])
                            .sqrt();
                    let existing = self.pages.contains_key(&key);
                    let reach = if existing {
                        radius + hysteresis
                    } else {
                        radius
                    };
                    if distance > reach {
                        continue;
                    }
                    let facing = if distance > 1.0e-6 {
                        (offset[0] * forward[0] + offset[1] * forward[1] + offset[2] * forward[2])
                            / distance
                    } else {
                        1.0
                    };
                    let priority = (1.0 + 0.25 * facing.max(0.0)) / (1.0 + distance);
                    let lod = if distance <= self.page_size * 1.25 {
                        PageLod::Near
                    } else if distance <= self.page_size * 2.5 {
                        PageLod::Mid
                    } else {
                        PageLod::Far
                    };
                    candidates.push(FieldPage {
                        key,
                        min,
                        max,
                        lod,
                        priority,
                        last_used: generation,
                        provenance: PageProvenance::Resident,
                    });
                }
            }
        }
        candidates
    }

    fn apply(&mut self, candidates: Vec<FieldPage>) {
        let selected: BTreeSet<[i32; 3]> = candidates.iter().map(|page| page.key).collect();
        for key in self.pages.keys() {
            if !selected.contains(key) {
                self.stale.insert(*key);
            }
        }
        while self.stale.len() > 256 {
            if let Some(first) = self.stale.iter().next().copied() {
                self.stale.remove(&first);
            }
        }
        self.pages = candidates
            .into_iter()
            .map(|page| (page.key, page))
            .collect();
        self.resident = self.pages.keys().copied().collect();
        for key in &self.resident {
            self.stale.remove(key);
        }
    }

    pub fn resident(&self) -> &[[i32; 3]] {
        &self.resident
    }

    pub fn pages(&self) -> impl Iterator<Item = &FieldPage> {
        self.pages.values()
    }

    pub fn page(&self, key: [i32; 3]) -> Option<&FieldPage> {
        self.pages.get(&key)
    }

    pub fn stale(&self) -> &BTreeSet<[i32; 3]> {
        &self.stale
    }

    /// A page outside the resident set is `Stale` if it was evicted, otherwise
    /// `Unknown`. Unknown is a valid state, not a black frame.
    pub fn provenance(&self, key: [i32; 3]) -> PageProvenance {
        if let Some(page) = self.pages.get(&key) {
            return page.provenance;
        }
        if self.stale.contains(&key) {
            PageProvenance::Stale
        } else {
            PageProvenance::Unknown
        }
    }

    /// Mark the pages touched by a door/destruction change. Only those pages
    /// are rebuilt; the rest of the resident set keeps its evidence.
    pub fn mark_stale(&mut self, key: [i32; 3]) {
        if let Some(page) = self.pages.get_mut(&key) {
            page.provenance = PageProvenance::Stale;
            page.last_used = self.generation;
        }
        self.stale.insert(key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_keys_are_frame_coordinates() {
        let table = FieldPageTable::new(16.0, 8).unwrap();
        assert_eq!(table.key_at([0.0, 0.0, 0.0]), [0, 0, 0]);
        assert_eq!(table.key_at([-0.1, 0.0, 15.9]), [-1, 0, 0]);
        assert_eq!(table.key_at([16.0, 32.0, -0.1]), [1, 2, -1]);
        let (min, max) = table.bounds([1, 2, -1]);
        assert_eq!(min, [16.0, 32.0, -16.0]);
        assert_eq!(max, [32.0, 48.0, 0.0]);
    }

    #[test]
    fn budget_evicts_by_priority_and_labels_stale() {
        let mut table = FieldPageTable::new(16.0, 4).unwrap();
        let resident = table.update([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 40.0);
        assert_eq!(resident.len(), 4);
        table.update([64.0, 0.0, 0.0], [0.0, 0.0, 1.0], 40.0);
        assert!(!table.stale().is_empty());
        assert_eq!(table.pages().count(), 4);
        assert!(
            table
                .pages()
                .all(|page| page.provenance == PageProvenance::Resident)
        );
    }

    #[test]
    fn hysteresis_keeps_a_near_page() {
        let mut table = FieldPageTable::new(16.0, 8).unwrap();
        table.update([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 32.0);
        let before = table.resident().to_vec();
        table.update([1.0, 0.0, 0.0], [0.0, 0.0, 1.0], 32.0);
        assert!(before.iter().all(|key| table.resident().contains(key)));
    }

    #[test]
    fn lod_is_a_distance_sampling_not_a_type() {
        let mut table = FieldPageTable::new(16.0, 12).unwrap();
        table.update([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 48.0);
        assert!(table.pages().any(|page| page.lod == PageLod::Near));
    }

    #[test]
    fn absent_page_is_unknown_not_black() {
        let table = FieldPageTable::new(16.0, 4).unwrap();
        assert_eq!(table.provenance([100, 100, 100]), PageProvenance::Unknown);
    }

    #[test]
    fn deferred_pages_are_unknown_until_commit() {
        let mut table = FieldPageTable::new(16.0, 4).unwrap();
        table.begin_update([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 40.0);
        let pending = table.pending()[0].key;
        assert!(table.resident().is_empty());
        assert_eq!(table.provenance(pending), PageProvenance::Unknown);
        assert_eq!(table.pending_count(), 4);
        table.commit_pending();
        assert!(table.resident().contains(&pending));
        assert_eq!(table.provenance(pending), PageProvenance::Resident);
        assert_eq!(table.pending_count(), 0);
    }

    #[test]
    fn multi_frame_streaming_waits_for_latency() {
        let mut table = FieldPageTable::new(16.0, 4).unwrap();
        table.set_stream_latency(3);
        table.begin_update([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 40.0);
        table.commit_pending();
        table.commit_pending();
        assert!(table.resident().is_empty());
        assert_eq!(table.pending_count(), 4);
        table.commit_pending();
        assert_eq!(table.resident().len(), 4);
        assert_eq!(table.pending_count(), 0);
    }

    #[test]
    fn streaming_ages_across_begin_updates() {
        let mut table = FieldPageTable::new(16.0, 4).unwrap();
        table.set_stream_latency(3);
        table.begin_update([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 40.0);
        table.commit_pending();
        table.begin_update([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 40.0);
        table.commit_pending();
        table.begin_update([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 40.0);
        assert!(table.resident().is_empty());
        table.commit_pending();
        assert_eq!(table.resident().len(), 4);
    }

    #[test]
    fn deferred_eviction_marks_the_old_set_stale() {
        let mut table = FieldPageTable::new(16.0, 4).unwrap();
        table.update([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 40.0);
        let old = table.resident().to_vec();
        table.begin_update([128.0, 0.0, 0.0], [0.0, 0.0, 1.0], 40.0);
        assert_eq!(table.resident(), old.as_slice());
        table.commit_pending();
        assert!(old.iter().any(|key| table.stale().contains(key)));
        assert!(table.resident().iter().all(|key| !old.contains(key)));
    }

    #[test]
    fn door_change_marks_only_the_touched_page() {
        let mut table = FieldPageTable::new(16.0, 8).unwrap();
        table.update([0.0, 0.0, 0.0], [0.0, 0.0, 1.0], 32.0);
        let key = table.resident()[0];
        table.mark_stale(key);
        assert_eq!(table.page(key).unwrap().provenance, PageProvenance::Stale);
        assert!(table.stale().contains(&key));
        assert_eq!(
            table
                .pages()
                .filter(|page| page.provenance == PageProvenance::Resident)
                .count(),
            table.pages().count() - 1
        );
    }
}

#[cfg(test)]
mod frame_tests {
    use super::*;

    #[test]
    fn frame_roundtrip_and_rebase_preserve_world_bounds() {
        let mut table = FieldPageTable::new(10.0, 4).unwrap();
        let p = [25.0, -7.0, 31.0];
        let key = table.key_at(p);
        let (min, max) = table.bounds(key);
        table.rebase_pages([2, -1, 3]);
        let world = table
            .field_frame()
            .frame_to_world(table.field_frame().world_to_frame(p));
        for axis in 0..3 {
            assert!((world[axis] - p[axis]).abs() < 1.0e-4);
        }
        let shifted = [key[0] - 2, key[1] + 1, key[2] - 3];
        let (min2, max2) = table.bounds(shifted);
        for axis in 0..3 {
            assert!((min2[axis] - min[axis]).abs() < 1.0e-4);
            assert!((max2[axis] - max[axis]).abs() < 1.0e-4);
        }
        assert_eq!(table.field_frame().epoch, 1);
    }

    #[test]
    fn scale_and_motor_roundtrip() {
        let frame = FieldFrame {
            origin: [100.0, -20.0, 5.0],
            scale: 0.5,
            motor: [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            epoch: 0,
        };
        let p = [103.0, 7.0, -4.0];
        let local = frame.world_to_frame(p);
        let back = frame.frame_to_world(local);
        for axis in 0..3 {
            assert!((back[axis] - p[axis]).abs() < 1.0e-4);
        }
    }
    #[test]
    fn rebase_moves_the_occupied_set_with_the_keys() {
        // The selector reads the occupied relation in frame keys; a rebase
        // that moves pages but not occupancy flips every active page to a
        // distant key and selects no roots.
        let mut table = crate::pages::FieldPageTable::new(4.0, 8).unwrap();
        let keys = [[0, 0, 0], [1, 0, 0], [0, 1, 0]];
        table.set_occupied(keys);
        table.rebase_pages([4, -2, 3]);
        for key in keys {
            let shifted = [key[0] - 4, key[1] + 2, key[2] - 3];
            assert!(table.occupied_contains(shifted), "missing {shifted:?}");
        }
    }

}
