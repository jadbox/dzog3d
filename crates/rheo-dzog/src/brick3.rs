//! 3D 8x8x8 active-brick table and deterministic compaction (T3.1 reference).
//!
//! Isolated from the engine and from the 2D T1.2 table. It owns keys, slots,
//! sleep/wake, decay, coldest eviction, and the compacted active order. Halo
//! indirection, moving sets, GPU dispatch, and the 1.5M-cell budget are later.

/// Brick edge in cells.
pub const BRICK3_CELLS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Brick3Key {
    pub x: i32,
    pub y: i32,
    pub z: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Brick3State {
    Active,
    Sleeping,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Brick3Slot {
    pub key: Brick3Key,
    pub state: Brick3State,
    pub activity: f32,
    pub age: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Brick3Table {
    cell_dims: [usize; 3],
    bricks: [usize; 3],
    slots: Vec<Brick3Slot>,
    active: Vec<usize>,
    free: Vec<usize>,
    dirty: bool,
}

impl Brick3Table {
    pub fn new(cell_dims: [usize; 3]) -> Result<Self, String> {
        if cell_dims.contains(&0) {
            return Err("cell dimensions must be non-zero".into());
        }
        let bricks = [
            cell_dims[0].div_ceil(BRICK3_CELLS),
            cell_dims[1].div_ceil(BRICK3_CELLS),
            cell_dims[2].div_ceil(BRICK3_CELLS),
        ];
        let mut slots = Vec::with_capacity(bricks[0] * bricks[1] * bricks[2]);
        for z in 0..bricks[2] {
            for y in 0..bricks[1] {
                for x in 0..bricks[0] {
                    slots.push(Brick3Slot {
                        key: Brick3Key {
                            x: x as i32,
                            y: y as i32,
                            z: z as i32,
                        },
                        state: Brick3State::Sleeping,
                        activity: 0.0,
                        age: 0,
                    });
                }
            }
        }
        let free = (0..slots.len()).rev().collect();
        Ok(Self {
            cell_dims,
            bricks,
            slots,
            active: Vec::new(),
            free,
            dirty: false,
        })
    }

    pub fn cell_dims(&self) -> [usize; 3] {
        self.cell_dims
    }

    pub fn bricks(&self) -> [usize; 3] {
        self.bricks
    }

    pub fn slot_count(&self) -> usize {
        self.slots.len()
    }

    pub fn slot_at(&self, index: usize) -> Option<&Brick3Slot> {
        self.slots.get(index)
    }

    pub fn slot(&self, key: Brick3Key) -> Option<&Brick3Slot> {
        self.slot_index(key).map(|index| &self.slots[index])
    }

    pub fn slot_flags(&self) -> Vec<u32> {
        self.slots
            .iter()
            .map(|slot| u32::from(slot.state == Brick3State::Active))
            .collect()
    }

    pub fn active_count(&self) -> usize {
        self.active.len()
    }

    pub fn active_cells(&self) -> usize {
        self.active
            .iter()
            .map(|&index| {
                let key = self.slots[index].key;
                let x0 = key.x as usize * BRICK3_CELLS;
                let y0 = key.y as usize * BRICK3_CELLS;
                let z0 = key.z as usize * BRICK3_CELLS;
                let w = (self.cell_dims[0] - x0).min(BRICK3_CELLS);
                let h = (self.cell_dims[1] - y0).min(BRICK3_CELLS);
                let d = (self.cell_dims[2] - z0).min(BRICK3_CELLS);
                w * h * d
            })
            .sum()
    }

    pub fn activate(&mut self, key: Brick3Key, activity: f32) -> Result<usize, String> {
        if !activity.is_finite() || activity < 0.0 {
            return Err("brick activity must be finite and non-negative".into());
        }
        let index = self
            .slot_index(key)
            .ok_or_else(|| format!("brick key {:?} is outside the table", key))?;
        self.free.retain(|slot| *slot != index);
        let slot = &mut self.slots[index];
        if slot.state != Brick3State::Active {
            slot.state = Brick3State::Active;
            slot.age = 0;
            self.active.push(index);
            self.dirty = true;
        }
        slot.activity = activity;
        Ok(index)
    }

    pub fn wake(&mut self, key: Brick3Key) -> Result<usize, String> {
        self.activate(key, 0.0)
    }

    pub fn sleep(&mut self, key: Brick3Key) -> Result<(), String> {
        let index = self
            .slot_index(key)
            .ok_or_else(|| format!("brick key {:?} is outside the table", key))?;
        if self.slots[index].state == Brick3State::Sleeping {
            return Ok(());
        }
        self.slots[index].state = Brick3State::Sleeping;
        self.slots[index].activity = 0.0;
        self.active.retain(|slot| *slot != index);
        if !self.free.contains(&index) {
            self.free.push(index);
        }
        self.dirty = true;
        Ok(())
    }

    pub fn decay_activity(&mut self, gamma: f32, dt: f32) -> Result<(), String> {
        if !gamma.is_finite() || gamma < 0.0 || !dt.is_finite() || dt < 0.0 {
            return Err("decay gamma/dt must be finite and non-negative".into());
        }
        let factor = (-gamma * dt).exp();
        for slot in &mut self.slots {
            slot.activity = (slot.activity * factor).max(0.0);
        }
        Ok(())
    }

    pub fn coldest_active(&mut self) -> Option<(usize, Brick3Key, f32)> {
        self.compact();
        self.active
            .iter()
            .map(|&index| (index, self.slots[index].key, self.slots[index].activity))
            .min_by(|a, b| a.2.total_cmp(&b.2).then_with(|| a.0.cmp(&b.0)))
    }

    pub fn evict_coldest(&mut self) -> Result<Option<Brick3Key>, String> {
        let Some((_, key, _)) = self.coldest_active() else {
            return Ok(None);
        };
        self.sleep(key)?;
        Ok(Some(key))
    }

    pub fn compact(&mut self) {
        if !self.dirty {
            return;
        }
        let mut flags = vec![0u32; self.slots.len()];
        for (index, slot) in self.slots.iter().enumerate() {
            flags[index] = u32::from(slot.state == Brick3State::Active);
        }
        let mut prefix = vec![0u32; self.slots.len() + 1];
        for index in 0..self.slots.len() {
            prefix[index + 1] = prefix[index] + flags[index];
        }
        let count = prefix[self.slots.len()] as usize;
        let mut active = vec![0usize; count];
        for index in 0..self.slots.len() {
            if flags[index] != 0 {
                active[prefix[index] as usize] = index;
            }
        }
        self.active = active;
        self.dirty = false;
    }

    pub fn active_keys(&mut self) -> Vec<Brick3Key> {
        self.compact();
        self.active
            .iter()
            .map(|&index| self.slots[index].key)
            .collect()
    }

    pub fn active_slots(&mut self) -> &[usize] {
        self.compact();
        &self.active
    }

    fn slot_index(&self, key: Brick3Key) -> Option<usize> {
        if key.x < 0
            || key.y < 0
            || key.z < 0
            || key.x as usize >= self.bricks[0]
            || key.y as usize >= self.bricks[1]
            || key.z as usize >= self.bricks[2]
        {
            return None;
        }
        Some(key.x as usize + self.bricks[0] * (key.y as usize + self.bricks[1] * key.z as usize))
    }
}

/// CPU reference field over the 3D brick table.
#[derive(Clone, Debug, PartialEq)]
pub struct Brick3Field {
    pub table: Brick3Table,
    pub values: Vec<f32>,
}

impl Brick3Field {
    pub fn new(cell_dims: [usize; 3], values: Vec<f32>) -> Result<Self, String> {
        let table = Brick3Table::new(cell_dims)?;
        let expected = cell_dims[0]
            .checked_mul(cell_dims[1])
            .and_then(|value| value.checked_mul(cell_dims[2]))
            .ok_or_else(|| "cell dimensions overflow".to_string())?;
        if values.len() != expected {
            return Err(format!(
                "field has {} cells, expected {expected}",
                values.len()
            ));
        }
        if values.iter().any(|value| !value.is_finite()) {
            return Err("field values must be finite".into());
        }
        Ok(Self { table, values })
    }

    pub fn activate(&mut self, key: Brick3Key, activity: f32) -> Result<(), String> {
        self.table.activate(key, activity).map(|_| ())
    }

    pub fn sleep(&mut self, key: Brick3Key) -> Result<(), String> {
        self.table.sleep(key)
    }

    pub fn wake(&mut self, key: Brick3Key) -> Result<(), String> {
        self.table.wake(key)?;
        let dims = self.table.cell_dims();
        let (x0, y0, z0, x1, y1, z1) = self.brick_cells(key);
        for z in z0..z1 {
            for y in y0..y1 {
                for x in x0..x1 {
                    self.values[(z * dims[1] + y) * dims[0] + x] = 0.0;
                }
            }
        }
        Ok(())
    }

    pub fn step_dense(&mut self, alpha: f32) -> Result<(), String> {
        let dims = self.table.cell_dims();
        let mut next = vec![0.0f32; self.values.len()];
        for z in 0..dims[2] {
            for y in 0..dims[1] {
                for x in 0..dims[0] {
                    let index = (z * dims[1] + y) * dims[0] + x;
                    next[index] = self.update(index, x, y, z, alpha);
                }
            }
        }
        self.values = next;
        Ok(())
    }

    pub fn step_active(&mut self, alpha: f32) -> Result<(), String> {
        let dims = self.table.cell_dims();
        let mut next = self.values.clone();
        let active = self.table.active_keys();
        for key in active {
            let (x0, y0, z0, x1, y1, z1) = self.brick_cells(key);
            for z in z0..z1 {
                for y in y0..y1 {
                    for x in x0..x1 {
                        let index = (z * dims[1] + y) * dims[0] + x;
                        next[index] = self.update(index, x, y, z, alpha);
                    }
                }
            }
        }
        self.values = next;
        Ok(())
    }

    fn update(&self, index: usize, x: usize, y: usize, z: usize, alpha: f32) -> f32 {
        let dims = self.table.cell_dims();
        let left = if x == 0 { dims[0] - 1 } else { x - 1 };
        let right = if x + 1 == dims[0] { 0 } else { x + 1 };
        let down = if y == 0 { dims[1] - 1 } else { y - 1 };
        let up = if y + 1 == dims[1] { 0 } else { y + 1 };
        let back = if z == 0 { dims[2] - 1 } else { z - 1 };
        let front = if z + 1 == dims[2] { 0 } else { z + 1 };
        let lap = self.values[(z * dims[1] + y) * dims[0] + left]
            + self.values[(z * dims[1] + y) * dims[0] + right]
            + self.values[(z * dims[1] + down) * dims[0] + x]
            + self.values[(z * dims[1] + up) * dims[0] + x]
            + self.values[(back * dims[1] + y) * dims[0] + x]
            + self.values[(front * dims[1] + y) * dims[0] + x]
            - 6.0 * self.values[index];
        self.values[index] + alpha * lap
    }

    fn brick_cells(&self, key: Brick3Key) -> (usize, usize, usize, usize, usize, usize) {
        let dims = self.table.cell_dims();
        let x0 = key.x as usize * BRICK3_CELLS;
        let y0 = key.y as usize * BRICK3_CELLS;
        let z0 = key.z as usize * BRICK3_CELLS;
        (
            x0,
            y0,
            z0,
            (x0 + BRICK3_CELLS).min(dims[0]),
            (y0 + BRICK3_CELLS).min(dims[1]),
            (z0 + BRICK3_CELLS).min(dims[2]),
        )
    }
}

/// Moving brick set projected from a capsule/segment.
///
/// The set is data: it owns the current keys and a capacity. `update` activates
/// the projected bricks, sleeps stale ones, and evicts the coldest non-moving
/// slot when the pool is over capacity.
#[derive(Clone, Debug, PartialEq)]
pub struct Brick3MovingSet {
    keys: Vec<Brick3Key>,
    capacity: usize,
}

impl Brick3MovingSet {
    pub fn new(capacity: usize) -> Result<Self, String> {
        if capacity == 0 {
            return Err("moving-set capacity must be non-zero".into());
        }
        Ok(Self {
            keys: Vec::new(),
            capacity,
        })
    }

    pub fn keys(&self) -> &[Brick3Key] {
        &self.keys
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Project a capsule (segment + radius) onto 8x8x8 brick keys.
    ///
    /// Cell coordinates are used directly. The segment-to-brick-AABB distance is
    /// minimized by ternary search, so the result is the set of bricks the
    /// capsule actually touches.
    pub fn project(
        table: &Brick3Table,
        a: [f32; 3],
        b: [f32; 3],
        radius: f32,
    ) -> Result<Vec<Brick3Key>, String> {
        if !a.iter().chain(b.iter()).all(|value| value.is_finite()) {
            return Err("segment endpoints must be finite".into());
        }
        if !radius.is_finite() || radius < 0.0 {
            return Err("capsule radius must be finite and non-negative".into());
        }
        let bricks = table.bricks();
        let mut lo = [0.0f32; 3];
        let mut hi = [0.0f32; 3];
        for axis in 0..3 {
            lo[axis] = a[axis].min(b[axis]) - radius;
            hi[axis] = a[axis].max(b[axis]) + radius;
        }
        let mut range = [[0i32; 2]; 3];
        for axis in 0..3 {
            let min_key = (lo[axis] / 8.0).floor() as i32;
            let max_key = (hi[axis] / 8.0).floor() as i32;
            range[axis][0] = min_key.max(0);
            range[axis][1] = max_key.min(bricks[axis] as i32 - 1);
        }
        if range.iter().any(|axis| axis[0] > axis[1]) {
            return Ok(Vec::new());
        }
        let radius2 = radius * radius;
        let mut keys = Vec::new();
        for z in range[2][0]..=range[2][1] {
            for y in range[1][0]..=range[1][1] {
                for x in range[0][0]..=range[0][1] {
                    let key = Brick3Key { x, y, z };
                    let min = [x as f32 * 8.0, y as f32 * 8.0, z as f32 * 8.0];
                    let max = [min[0] + 8.0, min[1] + 8.0, min[2] + 8.0];
                    if segment_box_distance2(a, b, min, max) <= radius2 + 1.0e-6 {
                        keys.push(key);
                    }
                }
            }
        }
        keys.sort_unstable_by_key(|key| (key.z, key.y, key.x));
        Ok(keys)
    }

    /// Move the set to a new capsule, reusing the table's sleeping slots.
    pub fn update(
        &mut self,
        table: &mut Brick3Table,
        a: [f32; 3],
        b: [f32; 3],
        radius: f32,
        activity: f32,
    ) -> Result<&[Brick3Key], String> {
        let next = Self::project(table, a, b, radius)?;
        if next.len() > self.capacity {
            return Err(format!(
                "capsule needs {} bricks, capacity is {}",
                next.len(),
                self.capacity
            ));
        }
        for key in &self.keys {
            if !next.contains(key) {
                table.sleep(*key)?;
            }
        }
        for key in &next {
            table.activate(*key, activity)?;
        }
        while table.active_count() > self.capacity {
            let Some((_, key, _)) = table.coldest_active() else {
                break;
            };
            if next.contains(&key) {
                return Err("moving set exceeds capacity".into());
            }
            table.sleep(key)?;
        }
        self.keys = next;
        Ok(&self.keys)
    }
}

fn segment_box_distance2(a: [f32; 3], b: [f32; 3], min: [f32; 3], max: [f32; 3]) -> f32 {
    let distance2 = |t: f32| {
        let point = [
            a[0] + (b[0] - a[0]) * t,
            a[1] + (b[1] - a[1]) * t,
            a[2] + (b[2] - a[2]) * t,
        ];
        let clamped = [
            point[0].clamp(min[0], max[0]),
            point[1].clamp(min[1], max[1]),
            point[2].clamp(min[2], max[2]),
        ];
        let dx = point[0] - clamped[0];
        let dy = point[1] - clamped[1];
        let dz = point[2] - clamped[2];
        dx * dx + dy * dy + dz * dz
    };
    let mut lo = 0.0f32;
    let mut hi = 1.0f32;
    for _ in 0..40 {
        let m1 = lo + (hi - lo) / 3.0;
        let m2 = hi - (hi - lo) / 3.0;
        if distance2(m1) < distance2(m2) {
            hi = m2;
        } else {
            lo = m1;
        }
    }
    distance2((lo + hi) * 0.5)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(x: i32, y: i32, z: i32) -> Brick3Key {
        Brick3Key { x, y, z }
    }

    #[test]
    fn dense_and_active_orders_agree() {
        let dims = [16, 16, 16];
        let mut table = Brick3Table::new(dims).unwrap();
        for z in 0..2 {
            for y in 0..2 {
                for x in 0..2 {
                    table.activate(key(x, y, z), 1.0).unwrap();
                }
            }
        }
        let dense: Vec<Brick3Key> = (0..2)
            .flat_map(|z| (0..2).flat_map(move |y| (0..2).map(move |x| key(x, y, z))))
            .collect();
        assert_eq!(table.active_keys(), dense);
        assert_eq!(table.active_count(), 8);
        assert_eq!(
            table.active_cells(),
            8 * BRICK3_CELLS * BRICK3_CELLS * BRICK3_CELLS
        );
    }

    #[test]
    fn clipped_cells_are_counted_exactly() {
        let dims = [17, 9, 10];
        let mut table = Brick3Table::new(dims).unwrap();
        for z in 0..table.bricks()[2] {
            for y in 0..table.bricks()[1] {
                for x in 0..table.bricks()[0] {
                    table
                        .activate(key(x as i32, y as i32, z as i32), 1.0)
                        .unwrap();
                }
            }
        }
        assert_eq!(table.slot_count(), 3 * 2 * 2);
        assert_eq!(table.active_cells(), 17 * 9 * 10);
    }

    #[test]
    fn sleep_removes_and_wake_clears_activity() {
        let mut table = Brick3Table::new([16, 16, 16]).unwrap();
        table.activate(key(0, 0, 0), 2.0).unwrap();
        table.activate(key(1, 1, 1), 3.0).unwrap();
        table.sleep(key(0, 0, 0)).unwrap();
        assert_eq!(table.active_keys(), vec![key(1, 1, 1)]);
        assert_eq!(table.slot(key(0, 0, 0)).unwrap().activity, 0.0);
        table.wake(key(0, 0, 0)).unwrap();
        assert_eq!(table.active_keys(), vec![key(0, 0, 0), key(1, 1, 1)]);
        assert_eq!(table.slot(key(0, 0, 0)).unwrap().activity, 0.0);
    }

    #[test]
    fn compaction_is_order_independent() {
        let mut a = Brick3Table::new([32, 32, 32]).unwrap();
        a.activate(key(3, 1, 2), 1.0).unwrap();
        a.activate(key(0, 0, 0), 1.0).unwrap();
        a.activate(key(1, 2, 1), 1.0).unwrap();
        let mut b = Brick3Table::new([32, 32, 32]).unwrap();
        b.activate(key(1, 2, 1), 1.0).unwrap();
        b.activate(key(3, 1, 2), 1.0).unwrap();
        b.activate(key(0, 0, 0), 1.0).unwrap();
        assert_eq!(a.active_keys(), b.active_keys());
        assert_eq!(
            a.active_keys(),
            vec![key(0, 0, 0), key(1, 2, 1), key(3, 1, 2)]
        );
    }

    #[test]
    fn decay_and_evict_coldest() {
        let mut table = Brick3Table::new([32, 32, 32]).unwrap();
        table.activate(key(0, 0, 0), 4.0).unwrap();
        table.activate(key(1, 1, 1), 1.0).unwrap();
        table.activate(key(2, 2, 2), 2.0).unwrap();
        table.decay_activity(0.5, 2.0).unwrap();
        let factor = (-1.0f32).exp();
        assert!((table.slot(key(1, 1, 1)).unwrap().activity - factor).abs() < 1.0e-6);
        assert_eq!(table.coldest_active().unwrap().1, key(1, 1, 1));
        assert_eq!(table.evict_coldest().unwrap(), Some(key(1, 1, 1)));
        assert_eq!(table.active_count(), 2);
    }

    #[test]
    fn active_and_dense_fields_agree_when_all_bricks_are_active() {
        let dims = [16, 16, 16];
        let values: Vec<f32> = (0..dims[0] * dims[1] * dims[2])
            .map(|index| (index % 7) as f32 * 0.1)
            .collect();
        let mut dense = Brick3Field::new(dims, values.clone()).unwrap();
        let mut active = Brick3Field::new(dims, values).unwrap();
        for z in 0..2 {
            for y in 0..2 {
                for x in 0..2 {
                    dense.activate(key(x, y, z), 1.0).unwrap();
                    active.activate(key(x, y, z), 1.0).unwrap();
                }
            }
        }
        for _ in 0..8 {
            dense.step_dense(0.1).unwrap();
            active.step_active(0.1).unwrap();
            assert_eq!(dense.values, active.values);
        }
    }

    #[test]
    fn sleeping_brick_is_frozen_and_wake_clears() {
        let dims = [16, 8, 8];
        let values: Vec<f32> = (0..dims[0] * dims[1] * dims[2])
            .map(|index| (index % 7) as f32 * 0.1)
            .collect();
        let mut field = Brick3Field::new(dims, values).unwrap();
        field.activate(key(0, 0, 0), 1.0).unwrap();
        field.activate(key(1, 0, 0), 1.0).unwrap();
        field.sleep(key(0, 0, 0)).unwrap();
        let before = field.values.clone();
        field.step_active(0.1).unwrap();
        let mut active_changed = false;
        for z in 0..8 {
            for y in 0..8 {
                for x in 0..8 {
                    assert_eq!(
                        field.values[(z * 8 + y) * 16 + x],
                        before[(z * 8 + y) * 16 + x]
                    );
                }
                for x in 8..16 {
                    active_changed |=
                        field.values[(z * 8 + y) * 16 + x] != before[(z * 8 + y) * 16 + x];
                }
            }
        }
        assert!(active_changed);
        field.wake(key(0, 0, 0)).unwrap();
        for z in 0..8 {
            for y in 0..8 {
                for x in 0..8 {
                    assert_eq!(field.values[(z * 8 + y) * 16 + x], 0.0);
                }
            }
        }
    }

    #[test]
    fn segment_projection_covers_crossed_bricks() {
        let table = Brick3Table::new([64, 16, 16]).unwrap();
        let keys =
            Brick3MovingSet::project(&table, [2.0, 4.0, 4.0], [30.0, 4.0, 4.0], 1.0).unwrap();
        assert_eq!(
            keys,
            vec![key(0, 0, 0), key(1, 0, 0), key(2, 0, 0), key(3, 0, 0)]
        );
    }

    #[test]
    fn capsule_radius_reaches_adjacent_brick() {
        let table = Brick3Table::new([32, 16, 16]).unwrap();
        let keys =
            Brick3MovingSet::project(&table, [2.0, 4.0, 4.0], [20.0, 4.0, 4.0], 5.0).unwrap();
        assert!(keys.contains(&key(0, 1, 0)));
        assert!(keys.contains(&key(2, 0, 0)));
    }

    #[test]
    fn moving_set_follows_and_retires_stale_bricks() {
        let mut table = Brick3Table::new([64, 16, 16]).unwrap();
        let mut set = Brick3MovingSet::new(8).unwrap();
        let first = set
            .update(&mut table, [2.0, 4.0, 4.0], [10.0, 4.0, 4.0], 1.0, 1.0)
            .unwrap()
            .to_vec();
        assert!(!first.is_empty());
        let second = set
            .update(&mut table, [40.0, 4.0, 4.0], [50.0, 4.0, 4.0], 1.0, 1.0)
            .unwrap()
            .to_vec();
        assert!(!second.is_empty());
        for key in &first {
            if !second.contains(key) {
                assert_eq!(table.slot(*key).unwrap().state, Brick3State::Sleeping);
            }
        }
        for key in &second {
            assert_eq!(table.slot(*key).unwrap().state, Brick3State::Active);
        }
        assert_eq!(table.active_count(), second.len());
    }

    #[test]
    fn capacity_evicts_a_cold_non_moving_brick() {
        let mut table = Brick3Table::new([64, 16, 16]).unwrap();
        table.activate(key(0, 1, 0), 0.05).unwrap();
        let mut set = Brick3MovingSet::new(4).unwrap();
        let keys = set
            .update(&mut table, [2.0, 4.0, 4.0], [30.0, 4.0, 4.0], 1.0, 1.0)
            .unwrap()
            .to_vec();
        assert_eq!(keys.len(), 4);
        assert_eq!(table.active_count(), 4);
        assert_eq!(
            table.slot(key(0, 1, 0)).unwrap().state,
            Brick3State::Sleeping
        );
    }

    #[test]
    fn invalid_capsule_is_refused() {
        let table = Brick3Table::new([16, 16, 16]).unwrap();
        assert!(Brick3MovingSet::project(&table, [0.0; 3], [1.0; 3], -1.0).is_err());
        assert!(Brick3MovingSet::project(&table, [0.0; 3], [1.0; 3], f32::NAN).is_err());
        assert!(Brick3MovingSet::new(0).is_err());
    }

    #[test]
    fn invalid_key_or_activity_is_refused() {
        let mut table = Brick3Table::new([8, 8, 8]).unwrap();
        assert!(table.activate(key(1, 0, 0), 1.0).is_err());
        assert!(table.activate(key(0, 0, 0), -1.0).is_err());
        assert!(table.activate(key(0, 0, 0), f32::NAN).is_err());
    }
}
