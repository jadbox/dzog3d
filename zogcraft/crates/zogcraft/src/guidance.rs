//! Guidance potential over the shared support.
//!
//! Units read one continuous gradient over a walkable grid derived from the
//! same structural members and voids as the field law. There is no waypoint
//! list and no baked path: a breach changes the support, the potential
//! recomputes, and the next step follows the new gradient.

use crate::seed::{MemberRole, World};
use std::collections::VecDeque;

/// Grid quantum for the guidance potential (metres).
pub const GUIDANCE_CELL: f32 = 0.5;
/// Height band a walking unit occupies above the valley floor.
pub const BODY_BAND_LO: f32 = 0.05;
pub const BODY_BAND_HI: f32 = 1.6;

/// A guidance potential over one flat valley support slice.
#[derive(Clone, Debug)]
pub struct GuidanceField {
    origin: [f32; 2],
    cell: f32,
    width: usize,
    height: usize,
    potential: Vec<f32>,
    goal: [f32; 3],
    snapped_goal: [f32; 3],
    reachable: usize,
}

impl GuidanceField {
    /// Build from plain blocker boxes (already clipped to `body_band`) plus
    /// missing `voids` that carve openings through them.
    pub fn from_blockers(
        bounds_min: [f32; 3],
        bounds_max: [f32; 3],
        ground_y: f32,
        blockers: &[([f32; 3], [f32; 3])],
        voids: &[([f32; 3], [f32; 3])],
        goal: [f32; 3],
    ) -> Self {
        Self::from_blockers_inner(bounds_min, bounds_max, ground_y, blockers, voids, goal, None)
    }

    fn from_blockers_inner(
        bounds_min: [f32; 3],
        bounds_max: [f32; 3],
        ground_y: f32,
        blockers: &[([f32; 3], [f32; 3])],
        voids: &[([f32; 3], [f32; 3])],
        goal: [f32; 3],
        origin_hint: Option<[f32; 3]>,
    ) -> Self {
        let width = ((bounds_max[0] - bounds_min[0]) / GUIDANCE_CELL)
            .ceil()
            .max(1.0) as usize;
        let height = ((bounds_max[2] - bounds_min[2]) / GUIDANCE_CELL)
            .ceil()
            .max(1.0) as usize;
        let origin = [bounds_min[0], bounds_min[2]];
        let total = width * height;
        let mut blocked = vec![false; total];
        let band_lo = ground_y + BODY_BAND_LO;
        let band_hi = ground_y + BODY_BAND_HI;

        for &(bmin, bmax) in blockers {
            if bmax[1] < band_lo || bmin[1] > band_hi {
                continue;
            }
            let x0 = ((bmin[0] - origin[0]) / GUIDANCE_CELL).floor().max(0.0) as usize;
            let x1 = (((bmax[0] - origin[0]) / GUIDANCE_CELL).ceil() as usize).min(width);
            let z0 = ((bmin[2] - origin[1]) / GUIDANCE_CELL).floor().max(0.0) as usize;
            let z1 = (((bmax[2] - origin[1]) / GUIDANCE_CELL).ceil() as usize).min(height);
            let sample_y = (band_lo + 0.5 * (band_hi - band_lo))
                .clamp(bmin[1] + 0.01, (bmax[1] - 0.01).max(bmin[1] + 0.01));
            for iz in z0..z1 {
                let cz = origin[1] + (iz as f32 + 0.5) * GUIDANCE_CELL;
                for ix in x0..x1 {
                    let cx = origin[0] + (ix as f32 + 0.5) * GUIDANCE_CELL;
                    let i = iz * width + ix;
                    if ix >= width || iz >= height {
                        continue;
                    }
                    // The cell is blocked by this member unless a cut void
                    // removes the sample point at unit torso height.
                    let carved = voids
                        .iter()
                        .any(|&(vmin, vmax)| point_in_box([cx, sample_y, cz], vmin, vmax));
                    if !carved {
                        blocked[i] = true;
                    }
                }
            }
        }

        // Which free component can the given start actually reach? This keeps
        // a goal inside a sealed keep from snapping to an unreachable interior
        // pocket; a breach that opens the wall joins the interior to the start
        // component and can move the goal through the new opening.
        let component: Option<Vec<bool>> = origin_hint.and_then(|hint| {
            let fx = (hint[0] - origin[0]) / GUIDANCE_CELL;
            let fz = (hint[2] - origin[1]) / GUIDANCE_CELL;
            if !fx.is_finite() || !fz.is_finite() || fx < 0.0 || fz < 0.0 {
                return None;
            }
            let sx = (fx.floor() as usize).min(width - 1);
            let sz = (fz.floor() as usize).min(height - 1);
            let start = sz * width + sx;
            if blocked[start] {
                return None;
            }
            let mut seen = vec![false; total];
            let mut q = VecDeque::new();
            seen[start] = true;
            q.push_back(start);
            while let Some(cur) = q.pop_front() {
                let cx = cur % width;
                let cz = cur / width;
                for (dx, dz) in [(0isize, -1isize), (-1, 0), (1, 0), (0, 1)] {
                    let nx = cx as isize + dx;
                    let nz = cz as isize + dz;
                    if nx < 0 || nz < 0 || nx >= width as isize || nz >= height as isize {
                        continue;
                    }
                    let ni = nz as usize * width + nx as usize;
                    if blocked[ni] || seen[ni] {
                        continue;
                    }
                    seen[ni] = true;
                    q.push_back(ni);
                }
            }
            Some(seen)
        });

        // Snap the goal to the nearest reachable unblocked cell centre
        // (deterministic ties).
        let mut goal_cell = None;
        let mut best_d2 = f32::INFINITY;
        for iz in 0..height {
            for ix in 0..width {
                let i = iz * width + ix;
                if blocked[i] {
                    continue;
                }
                if component.as_ref().is_some_and(|seen| !seen[i]) {
                    continue;
                }
                let cx = origin[0] + (ix as f32 + 0.5) * GUIDANCE_CELL;
                let cz = origin[1] + (iz as f32 + 0.5) * GUIDANCE_CELL;
                let d2 = (cx - goal[0]).powi(2) + (cz - goal[2]).powi(2);
                if d2 < best_d2 - 1.0e-6 {
                    best_d2 = d2;
                    goal_cell = Some((ix, iz, i));
                }
            }
        }
        let snapped_goal = goal_cell
            .map(|(ix, iz, _)| {
                [
                    origin[0] + (ix as f32 + 0.5) * GUIDANCE_CELL,
                    goal[1],
                    origin[1] + (iz as f32 + 0.5) * GUIDANCE_CELL,
                ]
            })
            .unwrap_or(goal);
        let mut potential = vec![f32::INFINITY; total];
        let mut reachable = 0usize;
        if let Some((_, _, start)) = goal_cell {
            let mut queue: VecDeque<usize> = VecDeque::new();
            potential[start] = 0.0;
            queue.push_back(start);
            while let Some(cur) = queue.pop_front() {
                let cur_d = potential[cur];
                let cx = cur % width;
                let cz = cur / width;
                for (dx, dz) in [(0isize, -1isize), (-1, 0), (1, 0), (0, 1)] {
                    let nx = cx as isize + dx;
                    let nz = cz as isize + dz;
                    if nx < 0 || nz < 0 || nx >= width as isize || nz >= height as isize {
                        continue;
                    }
                    let ni = nz as usize * width + nx as usize;
                    if blocked[ni] || potential[ni].is_finite() {
                        continue;
                    }
                    potential[ni] = cur_d + 1.0;
                    reachable += 1;
                    queue.push_back(ni);
                }
            }
        }
        Self {
            origin,
            cell: GUIDANCE_CELL,
            width,
            height,
            potential,
            goal,
            snapped_goal,
            reachable,
        }
    }

    /// Build guidance for one faction from the world's current support.
    pub fn build(
        world: &World,
        voids: &[([f32; 3], [f32; 3])],
        collapsed_members: &[usize],
        goal: [f32; 3],
        from: [f32; 3],
    ) -> Self {
        let blockers: Vec<([f32; 3], [f32; 3])> = world
            .members
            .iter()
            .enumerate()
            .filter(|(i, m)| {
                m.role != MemberRole::Bridge && !collapsed_members.contains(i)
            })
            .map(|(_, m)| (m.min, m.max))
            .collect();
        Self::from_blockers_inner(
            world.bounds_min,
            world.bounds_max,
            world.ground_y,
            &blockers,
            voids,
            goal,
            Some(from),
        )
    }

    pub fn goal(&self) -> [f32; 3] {
        self.goal
    }

    /// Cell centre the raw goal snapped to in the start-reachable component.
    pub fn snapped_goal(&self) -> [f32; 3] {
        self.snapped_goal
    }

    pub fn reachable_cells(&self) -> usize {
        self.reachable
    }

    fn cell_at(&self, pos: [f32; 3]) -> Option<(usize, usize, usize)> {
        let fx = (pos[0] - self.origin[0]) / self.cell;
        let fz = (pos[2] - self.origin[1]) / self.cell;
        if !fx.is_finite() || !fz.is_finite() || fx < 0.0 || fz < 0.0 {
            return None;
        }
        let ix = (fx.floor() as usize).min(self.width - 1);
        let iz = (fz.floor() as usize).min(self.height - 1);
        Some((ix, iz, iz * self.width + ix))
    }

    fn cell_center(&self, ix: usize, iz: usize) -> [f32; 2] {
        [
            self.origin[0] + (ix as f32 + 0.5) * self.cell,
            self.origin[1] + (iz as f32 + 0.5) * self.cell,
        ]
    }

    /// Remaining gradient cost in metres (cell count × cell size), or `None`
    /// when the cell is unreachable or outside the valley.
    pub fn remaining_cost(&self, pos: [f32; 3]) -> Option<f32> {
        let (_, _, i) = self.cell_at(pos)?;
        let p = self.potential[i];
        p.is_finite().then_some(p * self.cell)
    }

    /// Unit direction (xz, y = 0) toward the lower neighbouring potential.
    /// `None` at the goal, unreachable, or outside the valley.
    pub fn direction(&self, pos: [f32; 3]) -> Option<[f32; 3]> {
        let (ix, iz, i) = self.cell_at(pos)?;
        let cur = self.potential[i];
        if !cur.is_finite() || cur <= 0.0 {
            return None;
        }
        let mut best = u32::MAX as f32;
        let mut best_cell = None;
        for (dx, dz) in [(0isize, -1isize), (-1, 0), (1, 0), (0, 1)] {
            let nx = ix as isize + dx;
            let nz = iz as isize + dz;
            if nx < 0 || nz < 0 || nx >= self.width as isize || nz >= self.height as isize {
                continue;
            }
            let ni = nz as usize * self.width + nx as usize;
            let p = self.potential[ni];
            if p < best {
                best = p;
                best_cell = Some((nx as usize, nz as usize));
            }
        }
        let (bx, bz) = best_cell?;
        if !(best < cur) {
            return None;
        }
        let target = self.cell_center(bx, bz);
        let dx = target[0] - pos[0];
        let dz = target[1] - pos[2];
        let len = (dx * dx + dz * dz).sqrt();
        if len <= 1.0e-6 {
            return None;
        }
        Some([dx / len, 0.0, dz / len])
    }
}

fn point_in_box(p: [f32; 3], min: [f32; 3], max: [f32; 3]) -> bool {
    p[0] > min[0] && p[0] < max[0] && p[1] > min[1] && p[1] < max[1] && p[2] > min[2] && p[2] < max[2]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn barrier_blocks_route_and_breach_opens_it() {
        let bounds_min = [0.0, 0.0, 0.0];
        let bounds_max = [10.0, 4.0, 10.0];
        let blockers = [([4.0, 0.0, 0.0], [6.0, 3.0, 5.0])];
        let goal = [8.0, 0.0, 2.0];
        let start = [1.0, 0.0, 2.0];
        let intact = GuidanceField::from_blockers(
            bounds_min,
            bounds_max,
            0.0,
            &blockers,
            &[],
            goal,
        );
        let route_intact = intact.remaining_cost(start);
        // The barrier stops short of the z=10 boundary: the intact route must
        // walk around its free end, a long detour from the straight line.
        assert!(route_intact.unwrap() > 10.0);
        let dir_intact = intact.direction(start).unwrap();
        assert_eq!(dir_intact[1], 0.0);

        // Breach a hole straight through the barrier at z=2.
        let breach = [([4.0, 0.0, 1.5], [6.0, 2.0, 2.5])];
        let open = GuidanceField::from_blockers(
            bounds_min,
            bounds_max,
            0.0,
            &blockers,
            &breach,
            goal,
        );
        let route_open = open.remaining_cost(start).unwrap();
        assert!(route_open < route_intact.unwrap(), "breach must shorten the route");
        assert!(open.reachable_cells() >= intact.reachable_cells());
    }
}
