//! 2D 16x16 active-brick table and deterministic active-list compaction.
//!
//! This is the CPU reference for T1.2. It owns keys, slots, sleep/wake, and the
//! compacted active order; indirect GPU dispatch and field-state parity are
//! later steps. A brick is active when its activity is above the wake
//! threshold; sleeping bricks carry no stale energy.

/// Brick edge in cells.
pub const BRICK_CELLS: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BrickKey {
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrickState {
    Active,
    Sleeping,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BrickSlot {
    pub key: BrickKey,
    pub state: BrickState,
    pub activity: f32,
    pub age: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BrickTable {
    cell_dims: [usize; 2],
    bricks: [usize; 2],
    slots: Vec<BrickSlot>,
    active: Vec<usize>,
    free: Vec<usize>,
    dirty: bool,
}

impl BrickTable {
    /// Build a table covering `cell_dims` cells with 16x16 bricks.
    pub fn new(cell_dims: [usize; 2]) -> Result<Self, String> {
        if cell_dims[0] == 0 || cell_dims[1] == 0 {
            return Err("cell dimensions must be non-zero".into());
        }
        let bricks = [
            cell_dims[0].div_ceil(BRICK_CELLS),
            cell_dims[1].div_ceil(BRICK_CELLS),
        ];
        let mut slots = Vec::with_capacity(bricks[0] * bricks[1]);
        for y in 0..bricks[1] {
            for x in 0..bricks[0] {
                slots.push(BrickSlot {
                    key: BrickKey {
                        x: x as i32,
                        y: y as i32,
                    },
                    state: BrickState::Sleeping,
                    activity: 0.0,
                    age: 0,
                });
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

    pub fn cell_dims(&self) -> [usize; 2] {
        self.cell_dims
    }

    pub fn bricks(&self) -> [usize; 2] {
        self.bricks
    }

    pub fn slot(&self, key: BrickKey) -> Option<&BrickSlot> {
        self.slot_index(key).map(|index| &self.slots[index])
    }

    pub fn active_slots(&mut self) -> &[usize] {
        self.compact();
        &self.active
    }

    pub fn active_keys(&mut self) -> Vec<BrickKey> {
        self.compact();
        self.active
            .iter()
            .map(|&index| self.slots[index].key)
            .collect()
    }

    pub fn active_count(&self) -> usize {
        self.active.len()
    }

    /// Slot flags in slot order: `1` for active, `0` for sleeping.
    pub fn slot_flags(&self) -> Vec<u32> {
        self.slots
            .iter()
            .map(|slot| u32::from(slot.state == BrickState::Active))
            .collect()
    }

    pub fn active_cells(&self) -> usize {
        self.active
            .iter()
            .map(|&index| {
                let key = self.slots[index].key;
                let x0 = key.x as usize * BRICK_CELLS;
                let y0 = key.y as usize * BRICK_CELLS;
                let w = (self.cell_dims[0] - x0).min(BRICK_CELLS);
                let h = (self.cell_dims[1] - y0).min(BRICK_CELLS);
                w * h
            })
            .sum()
    }

    /// Activate a key, or update its activity if already active.
    pub fn activate(&mut self, key: BrickKey, activity: f32) -> Result<usize, String> {
        if !activity.is_finite() || activity < 0.0 {
            return Err("brick activity must be finite and non-negative".into());
        }
        let index = self
            .slot_index(key)
            .ok_or_else(|| format!("brick key {:?} is outside the table", key))?;
        self.free.retain(|slot| *slot != index);
        let slot = &mut self.slots[index];
        if slot.state != BrickState::Active {
            slot.state = BrickState::Active;
            slot.age = 0;
            self.active.push(index);
            self.dirty = true;
        }
        slot.activity = activity;
        Ok(index)
    }

    /// Wake a sleeping key with zero activity; no stale energy is carried.
    pub fn wake(&mut self, key: BrickKey) -> Result<usize, String> {
        self.activate(key, 0.0)
    }

    /// Sleep a key; its activity resets to zero and its slot returns to the pool.
    pub fn sleep(&mut self, key: BrickKey) -> Result<(), String> {
        let index = self
            .slot_index(key)
            .ok_or_else(|| format!("brick key {:?} is outside the table", key))?;
        if self.slots[index].state == BrickState::Sleeping {
            return Ok(());
        }
        self.slots[index].state = BrickState::Sleeping;
        self.slots[index].activity = 0.0;
        self.active.retain(|slot| *slot != index);
        if !self.free.contains(&index) {
            self.free.push(index);
        }
        self.dirty = true;
        Ok(())
    }

    pub fn slot_count(&self) -> usize {
        self.slots.len()
    }

    pub fn slot_at(&self, index: usize) -> Option<&BrickSlot> {
        self.slots.get(index)
    }

    /// Decay every slot's activity: `a *= exp(-gamma dt)`.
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

    /// Active slot with the lowest activity; ties choose the lowest slot index.
    pub fn coldest_active(&mut self) -> Option<(usize, BrickKey, f32)> {
        self.compact();
        self.active
            .iter()
            .map(|&index| (index, self.slots[index].key, self.slots[index].activity))
            .min_by(|a, b| a.2.total_cmp(&b.2).then_with(|| a.0.cmp(&b.0)))
    }

    /// Sleep the coldest active slot and return its key.
    pub fn evict_coldest(&mut self) -> Result<Option<BrickKey>, String> {
        let Some((_, key, _)) = self.coldest_active() else {
            return Ok(None);
        };
        self.sleep(key)?;
        Ok(Some(key))
    }

    /// Deterministic active order via a CPU prefix sum over slot flags.
    ///
    /// The GPU path will replace this with a parallel prefix sum; the order is
    /// the same row-major slot order.
    pub fn compact(&mut self) {
        if !self.dirty {
            return;
        }
        let mut flags = vec![0u32; self.slots.len()];
        for (index, slot) in self.slots.iter().enumerate() {
            flags[index] = u32::from(slot.state == BrickState::Active);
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

    fn slot_index(&self, key: BrickKey) -> Option<usize> {
        if key.x < 0
            || key.y < 0
            || key.x as usize >= self.bricks[0]
            || key.y as usize >= self.bricks[1]
        {
            return None;
        }
        Some(key.y as usize * self.bricks[0] + key.x as usize)
    }
}

/// CPU reference field over the brick table.
///
/// `step_dense` updates every cell; `step_active` updates only active bricks and
/// freezes sleeping ones. With all bricks active the two paths must agree
/// bit-for-bit.
#[derive(Clone, Debug, PartialEq)]
pub struct BrickField {
    pub table: BrickTable,
    pub values: Vec<f32>,
}

impl BrickField {
    pub fn new(cell_dims: [usize; 2], values: Vec<f32>) -> Result<Self, String> {
        let table = BrickTable::new(cell_dims)?;
        let expected = cell_dims[0]
            .checked_mul(cell_dims[1])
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

    pub fn activate(&mut self, key: BrickKey, activity: f32) -> Result<(), String> {
        self.table.activate(key, activity).map(|_| ())
    }

    pub fn sleep(&mut self, key: BrickKey) -> Result<(), String> {
        self.table.sleep(key)
    }

    /// Wake a brick and clear its cells; no stale energy survives sleep.
    pub fn wake(&mut self, key: BrickKey) -> Result<(), String> {
        self.table.wake(key)?;
        let dims = self.table.cell_dims();
        let (x0, y0, x1, y1) = self.brick_cells(key);
        for y in y0..y1 {
            for x in x0..x1 {
                let index = y * dims[0] + x;
                self.values[index] = 0.0;
            }
        }
        Ok(())
    }

    pub fn step_dense(&mut self, alpha: f32) -> Result<(), String> {
        let dims = self.table.cell_dims();
        let mut next = vec![0.0f32; self.values.len()];
        for y in 0..dims[1] {
            for x in 0..dims[0] {
                let index = y * dims[0] + x;
                next[index] = self.update(index, x, y, alpha);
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
            let (x0, y0, x1, y1) = self.brick_cells(key);
            for y in y0..y1 {
                for x in x0..x1 {
                    let index = y * dims[0] + x;
                    next[index] = self.update(index, x, y, alpha);
                }
            }
        }
        self.values = next;
        Ok(())
    }

    fn update(&self, index: usize, x: usize, y: usize, alpha: f32) -> f32 {
        let dims = self.table.cell_dims();
        let left = if x == 0 { dims[0] - 1 } else { x - 1 };
        let right = if x + 1 == dims[0] { 0 } else { x + 1 };
        let down = if y == 0 { dims[1] - 1 } else { y - 1 };
        let up = if y + 1 == dims[1] { 0 } else { y + 1 };
        let lap = self.values[y * dims[0] + left]
            + self.values[y * dims[0] + right]
            + self.values[down * dims[0] + x]
            + self.values[up * dims[0] + x]
            - 4.0 * self.values[index];
        self.values[index] + alpha * lap
    }

    fn brick_cells(&self, key: BrickKey) -> (usize, usize, usize, usize) {
        let dims = self.table.cell_dims();
        let x0 = key.x as usize * BRICK_CELLS;
        let y0 = key.y as usize * BRICK_CELLS;
        let x1 = (x0 + BRICK_CELLS).min(dims[0]);
        let y1 = (y0 + BRICK_CELLS).min(dims[1]);
        (x0, y0, x1, y1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(x: i32, y: i32) -> BrickKey {
        BrickKey { x, y }
    }

    #[test]
    fn dense_and_active_orders_agree() {
        let mut table = BrickTable::new([64, 32]).unwrap();
        for y in 0..2 {
            for x in 0..2 {
                table.activate(key(x, y), 1.0).unwrap();
            }
        }
        let keys = table.active_keys();
        let dense: Vec<BrickKey> = (0..2)
            .flat_map(|y| (0..2).map(move |x| key(x, y)))
            .collect();
        assert_eq!(keys, dense);
        assert_eq!(table.active_count(), 4);
        assert_eq!(table.active_cells(), 4 * BRICK_CELLS * BRICK_CELLS);
    }

    #[test]
    fn sleep_removes_and_wake_clears_activity() {
        let mut table = BrickTable::new([32, 32]).unwrap();
        table.activate(key(0, 0), 2.0).unwrap();
        table.activate(key(1, 0), 3.0).unwrap();
        table.sleep(key(0, 0)).unwrap();
        assert_eq!(table.active_keys(), vec![key(1, 0)]);
        assert_eq!(table.slot(key(0, 0)).unwrap().activity, 0.0);
        table.wake(key(0, 0)).unwrap();
        assert_eq!(table.active_keys(), vec![key(0, 0), key(1, 0)]);
        assert_eq!(table.slot(key(0, 0)).unwrap().activity, 0.0);
    }

    #[test]
    fn activation_is_idempotent_and_updates_activity() {
        let mut table = BrickTable::new([32, 32]).unwrap();
        table.activate(key(0, 0), 1.0).unwrap();
        table.activate(key(0, 0), 4.0).unwrap();
        assert_eq!(table.active_count(), 1);
        assert_eq!(table.active_keys(), vec![key(0, 0)]);
        assert_eq!(table.slot(key(0, 0)).unwrap().activity, 4.0);
    }

    #[test]
    fn compaction_is_order_independent() {
        let mut a = BrickTable::new([64, 64]).unwrap();
        a.activate(key(2, 1), 1.0).unwrap();
        a.activate(key(0, 0), 1.0).unwrap();
        a.activate(key(1, 2), 1.0).unwrap();
        let mut b = BrickTable::new([64, 64]).unwrap();
        b.activate(key(1, 2), 1.0).unwrap();
        b.activate(key(2, 1), 1.0).unwrap();
        b.activate(key(0, 0), 1.0).unwrap();
        assert_eq!(a.active_keys(), b.active_keys());
        assert_eq!(a.active_keys(), vec![key(0, 0), key(2, 1), key(1, 2)]);
    }

    #[test]
    fn active_and_dense_fields_agree_when_all_bricks_are_active() {
        let dims = [32, 32];
        let values: Vec<f32> = (0..dims[0] * dims[1])
            .map(|index| (index % 7) as f32 * 0.1)
            .collect();
        let mut dense = BrickField::new(dims, values.clone()).unwrap();
        let mut active = BrickField::new(dims, values).unwrap();
        for y in 0..2 {
            for x in 0..2 {
                dense.activate(key(x, y), 1.0).unwrap();
                active.activate(key(x, y), 1.0).unwrap();
            }
        }
        for _ in 0..16 {
            dense.step_dense(0.1).unwrap();
            active.step_active(0.1).unwrap();
            assert_eq!(dense.values, active.values);
        }
    }

    #[test]
    fn sleeping_brick_is_frozen_and_wake_clears() {
        let dims = [32, 16];
        let values: Vec<f32> = (0..dims[0] * dims[1])
            .map(|index| (index % 7) as f32 * 0.1)
            .collect();
        let mut field = BrickField::new(dims, values).unwrap();
        field.activate(key(0, 0), 1.0).unwrap();
        field.activate(key(1, 0), 1.0).unwrap();
        field.sleep(key(0, 0)).unwrap();
        let before = field.values.clone();
        field.step_active(0.1).unwrap();
        let mut active_changed = false;
        for y in 0..16 {
            for x in 0..16 {
                assert_eq!(field.values[y * 32 + x], before[y * 32 + x]);
            }
            for x in 16..32 {
                active_changed |= field.values[y * 32 + x] != before[y * 32 + x];
            }
        }
        assert!(active_changed);
        field.wake(key(0, 0)).unwrap();
        for y in 0..16 {
            for x in 0..16 {
                assert_eq!(field.values[y * 32 + x], 0.0);
            }
        }
    }

    #[test]
    fn prefix_compaction_is_row_major() {
        let mut table = BrickTable::new([64, 64]).unwrap();
        table.activate(key(2, 2), 1.0).unwrap();
        table.activate(key(0, 0), 1.0).unwrap();
        table.activate(key(1, 1), 1.0).unwrap();
        assert_eq!(table.active_keys(), vec![key(0, 0), key(1, 1), key(2, 2)]);
    }

    #[test]
    fn decay_and_evict_coldest() {
        let mut table = BrickTable::new([64, 64]).unwrap();
        table.activate(key(0, 0), 4.0).unwrap();
        table.activate(key(1, 1), 1.0).unwrap();
        table.activate(key(2, 2), 2.0).unwrap();
        table.decay_activity(0.5, 2.0).unwrap();
        let factor = (-1.0f32).exp();
        assert!((table.slot(key(1, 1)).unwrap().activity - factor).abs() < 1.0e-6);
        let coldest = table.coldest_active().unwrap();
        assert_eq!(coldest.1, key(1, 1));
        assert_eq!(table.evict_coldest().unwrap(), Some(key(1, 1)));
        assert_eq!(table.active_count(), 2);
        assert!(table.slot(key(1, 1)).unwrap().state == BrickState::Sleeping);
    }

    #[test]
    fn invalid_key_or_activity_is_refused() {
        let mut table = BrickTable::new([16, 16]).unwrap();
        assert!(table.activate(key(1, 0), 1.0).is_err());
        assert!(table.activate(key(0, 0), -1.0).is_err());
        assert!(table.activate(key(0, 0), f32::NAN).is_err());
    }
}
