//! 2-D occupancy and A* over the one support.
//!
//! The grid is a projection of the same panels the renderer and collision use:
//! a cell is walkable when no vertical panel crosses the body at that cell,
//! and a neighbour is reachable when its floor rise is within step height.
//! It knows nothing about actors or games.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use rheo_dzog_render::room::Panel;

const CELL: f32 = 0.25;

/// A geodesic potential over the same occupancy grid. The goal is the source;
/// following the negative gradient is the whole follower. No waypoints, no
/// per-frame path index, no stuck state.
#[derive(Clone, Debug)]
pub struct NavField {
    min_x: f32,
    min_z: f32,
    width: usize,
    height: usize,
    blocked: Vec<bool>,
    floor: Vec<f32>,
    distance: Vec<f32>,
}

impl NavField {
    pub fn new(
        room_min: [f32; 3],
        room_max: [f32; 3],
        panels: &[Panel],
        goal: [f32; 3],
        radius: f32,
        step_height: f32,
    ) -> Option<Self> {
        let min_x = room_min[0] + radius;
        let max_x = room_max[0] - radius;
        let min_z = room_min[2] + radius;
        let max_z = room_max[2] - radius;
        if max_x <= min_x || max_z <= min_z {
            return None;
        }
        let width = ((max_x - min_x) / CELL).floor() as usize + 1;
        let height = ((max_z - min_z) / CELL).floor() as usize + 1;
        let at = |ix: usize, iz: usize| iz * width + ix;
        let x_at = |ix: usize| min_x + ix as f32 * CELL;
        let z_at = |iz: usize| min_z + iz as f32 * CELL;
        let mut floor = vec![room_min[1]; width * height];
        let mut blocked = vec![false; width * height];
        for iz in 0..height {
            for ix in 0..width {
                let x = x_at(ix);
                let z = z_at(iz);
                let mut level = room_min[1];
                for panel in panels {
                    if panel.max[1] - panel.min[1] <= 0.12
                        && x >= panel.min[0]
                        && x <= panel.max[0]
                        && z >= panel.min[2]
                        && z <= panel.max[2]
                    {
                        level = level.max(panel.max[1]);
                    }
                }
                let index = at(ix, iz);
                floor[index] = level;
                for panel in panels {
                    if panel.max[1] - panel.min[1] <= 0.12 {
                        continue;
                    }
                    if x >= panel.min[0] - radius
                        && x <= panel.max[0] + radius
                        && z >= panel.min[2] - radius
                        && z <= panel.max[2] + radius
                        && panel.max[1] > level + 0.2
                        && panel.min[1] < level + 1.6
                        && panel.max[1] > level + step_height
                    {
                        blocked[index] = true;
                        break;
                    }
                }
            }
        }
        let nearest = |index: usize| -> Option<usize> {
            if !blocked[index] {
                return Some(index);
            }
            let ix = index % width;
            let iz = index / width;
            for ring in 1..=8usize {
                for dz in -(ring as i32)..=ring as i32 {
                    for dx in -(ring as i32)..=ring as i32 {
                        if dx.abs() as usize != ring && dz.abs() as usize != ring {
                            continue;
                        }
                        let nx = ix as i32 + dx;
                        let nz = iz as i32 + dz;
                        if nx < 0 || nz < 0 || nx >= width as i32 || nz >= height as i32 {
                            continue;
                        }
                        let candidate = at(nx as usize, nz as usize);
                        if !blocked[candidate] {
                            return Some(candidate);
                        }
                    }
                }
            }
            None
        };
        let goal_index = nearest(
            ((goal[0] - min_x) / CELL)
                .round()
                .clamp(0.0, (width - 1) as f32) as usize
                + ((goal[2] - min_z) / CELL)
                    .round()
                    .clamp(0.0, (height - 1) as f32) as usize
                    * width,
        )?;
        let mut distance = vec![f32::INFINITY; width * height];
        distance[goal_index] = 0.0;
        let mut open = BinaryHeap::new();
        open.push((Reverse(0u32), goal_index));
        while let Some((_, current)) = open.pop() {
            let ix = current % width;
            let iz = current / width;
            let neighbours = [
                (ix.wrapping_sub(1), iz),
                (ix + 1, iz),
                (ix, iz.wrapping_sub(1)),
                (ix, iz + 1),
            ];
            for (nx, nz) in neighbours {
                if nx >= width || nz >= height {
                    continue;
                }
                let next = at(nx, nz);
                if blocked[next] || (floor[next] - floor[current]).abs() > step_height {
                    continue;
                }
                let cost = distance[current] + 1.0;
                if cost < distance[next] {
                    distance[next] = cost;
                    let priority = (cost * 100.0) as u32;
                    open.push((Reverse(priority), next));
                }
            }
        }
        Some(Self {
            min_x,
            min_z,
            width,
            height,
            blocked,
            floor,
            distance,
        })
    }

    fn cell(&self, point: [f32; 3]) -> usize {
        let ix = ((point[0] - self.min_x) / CELL)
            .round()
            .clamp(0.0, (self.width - 1) as f32) as usize;
        let iz = ((point[2] - self.min_z) / CELL)
            .round()
            .clamp(0.0, (self.height - 1) as f32) as usize;
        iz * self.width + ix
    }

    /// Unit x/z direction down the potential, or None at the goal / no route.
    pub fn direction(&self, point: [f32; 3]) -> Option<[f32; 3]> {
        let index = self.cell(point);
        if self.blocked[index] || !self.distance[index].is_finite() {
            // The body can be inside a wall margin after a collision. Leave
            // toward the nearby cell that is closest to the goal, not the
            // first ring cell. This is the corner escape; no watchdog.
            let ix = index % self.width;
            let iz = index / self.width;
            let mut best: Option<(f32, usize)> = None;
            // A body only needs to leave a margin (<= 0.45 m); do not jump
            // across a wall to the goal side.
            for ring in 1..=3usize {
                for dz in -(ring as i32)..=ring as i32 {
                    for dx in -(ring as i32)..=ring as i32 {
                        if dx.abs() as usize != ring && dz.abs() as usize != ring {
                            continue;
                        }
                        let nx = ix as i32 + dx;
                        let nz = iz as i32 + dz;
                        if nx < 0 || nz < 0 || nx >= self.width as i32 || nz >= self.height as i32 {
                            continue;
                        }
                        let next = nz as usize * self.width + nx as usize;
                        if self.blocked[next] || !self.distance[next].is_finite() {
                            continue;
                        }
                        if best.map_or(true, |(value, _)| self.distance[next] < value) {
                            best = Some((self.distance[next], next));
                        }
                    }
                }
            }
            let next = best?.1;
            let nx = next % self.width;
            let nz = next / self.width;
            let target = [
                self.min_x + nx as f32 * CELL,
                point[1],
                self.min_z + nz as f32 * CELL,
            ];
            let dx = target[0] - point[0];
            let dz = target[2] - point[2];
            let length = (dx * dx + dz * dz).sqrt();
            return (length > 1.0e-6).then(|| [dx / length, 0.0, dz / length]);
        }
        let ix = index % self.width;
        let iz = index / self.width;
        let mut best = self.distance[index];
        let mut best_cell = None;
        for dz in -1i32..=1 {
            for dx in -1i32..=1 {
                if dx == 0 && dz == 0 {
                    continue;
                }
                let nx = ix as i32 + dx;
                let nz = iz as i32 + dz;
                if nx < 0 || nz < 0 || nx >= self.width as i32 || nz >= self.height as i32 {
                    continue;
                }
                let next = nz as usize * self.width + nx as usize;
                if self.blocked[next] {
                    continue;
                }
                if (self.floor[next] - self.floor[index]).abs() > 0.35 {
                    continue;
                }
                if self.distance[next] < best {
                    best = self.distance[next];
                    best_cell = Some((nx, nz));
                }
            }
        }
        let (nx, nz) = best_cell?;
        let target = [
            self.min_x + nx as f32 * CELL,
            point[1],
            self.min_z + nz as f32 * CELL,
        ];
        let dx = target[0] - point[0];
        let dz = target[2] - point[2];
        let length = (dx * dx + dz * dz).sqrt();
        (length > 1.0e-6).then(|| [dx / length, 0.0, dz / length])
    }
}

/// True when the straight x/z segment from `a` to `b` stays clear of every
/// vertical panel expanded by the body radius.
pub fn clear_segment(a: [f32; 3], b: [f32; 3], panels: &[Panel], radius: f32) -> bool {
    let d = [b[0] - a[0], b[2] - a[2]];
    for panel in panels {
        if panel.max[1] - panel.min[1] <= 0.12 {
            continue;
        }
        let min = [panel.min[0] - radius, panel.min[2] - radius];
        let max = [panel.max[0] + radius, panel.max[2] + radius];
        let mut enter = 0.0f32;
        let mut exit = 1.0f32;
        let mut hit = true;
        for axis in 0..2 {
            if d[axis].abs() < 1.0e-6 {
                if a[axis] < min[axis] || a[axis] > max[axis] {
                    hit = false;
                    break;
                }
            } else {
                let t1 = (min[axis] - a[axis]) / d[axis];
                let t2 = (max[axis] - a[axis]) / d[axis];
                enter = enter.max(t1.min(t2));
                exit = exit.min(t1.max(t2));
                if enter > exit {
                    hit = false;
                    break;
                }
            }
        }
        if hit && exit >= 0.0 && enter <= 1.0 {
            return false;
        }
    }
    true
}

/// Push a waypoint out of the wall margin. A cell centre can sit exactly on
/// a margin after quantisation; the follower then presses into the panel and
/// stops. Two passes handle a corner.
fn push_out(mut point: [f32; 3], panels: &[Panel], radius: f32) -> [f32; 3] {
    for _ in 0..2 {
        for panel in panels {
            if panel.max[1] - panel.min[1] <= 0.12 {
                continue;
            }
            let min_x = panel.min[0] - radius;
            let max_x = panel.max[0] + radius;
            let min_z = panel.min[2] - radius;
            let max_z = panel.max[2] + radius;
            if point[0] <= min_x || point[0] >= max_x || point[2] <= min_z || point[2] >= max_z {
                continue;
            }
            let left = point[0] - min_x;
            let right = max_x - point[0];
            let back = point[2] - min_z;
            let front = max_z - point[2];
            let nearest = left.min(right).min(back).min(front);
            if nearest == left {
                point[0] = min_x - 0.01;
            } else if nearest == right {
                point[0] = max_x + 0.01;
            } else if nearest == back {
                point[2] = min_z - 0.01;
            } else {
                point[2] = max_z + 0.01;
            }
        }
    }
    point
}

/// Plan a path in the x/z plane. Returns floor points, or an empty path when
/// no route exists. `radius` keeps the path off walls; `step_height` is the
/// maximum rise between neighbours.
pub fn plan(
    room_min: [f32; 3],
    room_max: [f32; 3],
    panels: &[Panel],
    start: [f32; 3],
    goal: [f32; 3],
    radius: f32,
    step_height: f32,
) -> Vec<[f32; 3]> {
    let min_x = room_min[0] + radius;
    let max_x = room_max[0] - radius;
    let min_z = room_min[2] + radius;
    let max_z = room_max[2] - radius;
    if max_x <= min_x || max_z <= min_z {
        return Vec::new();
    }
    let width = ((max_x - min_x) / CELL).floor() as usize + 1;
    let height = ((max_z - min_z) / CELL).floor() as usize + 1;
    let at = |ix: usize, iz: usize| iz * width + ix;
    let x_at = |ix: usize| min_x + ix as f32 * CELL;
    let z_at = |iz: usize| min_z + iz as f32 * CELL;

    let mut floor = vec![room_min[1]; width * height];
    let mut blocked = vec![false; width * height];
    for iz in 0..height {
        for ix in 0..width {
            let x = x_at(ix);
            let z = z_at(iz);
            let mut level = room_min[1];
            for panel in panels {
                let thin = panel.max[1] - panel.min[1] <= 0.12;
                if thin
                    && x >= panel.min[0]
                    && x <= panel.max[0]
                    && z >= panel.min[2]
                    && z <= panel.max[2]
                {
                    level = level.max(panel.max[1]);
                }
            }
            let index = at(ix, iz);
            floor[index] = level;
            for panel in panels {
                let thin = panel.max[1] - panel.min[1] <= 0.12;
                if thin {
                    continue;
                }
                if x >= panel.min[0] - radius
                    && x <= panel.max[0] + radius
                    && z >= panel.min[2] - radius
                    && z <= panel.max[2] + radius
                    && panel.max[1] > level + 0.2
                    && panel.min[1] < level + 1.6
                    && panel.max[1] > level + step_height
                {
                    blocked[index] = true;
                    break;
                }
            }
        }
    }

    let cell_of = |point: [f32; 3]| {
        let ix = ((point[0] - min_x) / CELL)
            .round()
            .clamp(0.0, (width - 1) as f32) as usize;
        let iz = ((point[2] - min_z) / CELL)
            .round()
            .clamp(0.0, (height - 1) as f32) as usize;
        at(ix, iz)
    };
    // When a cell is blocked, choose the nearest walkable cell on the side
    // that faces the other endpoint, not the first ring cell. This keeps a
    // body that grazed a door frame from routing backwards around it.
    let nearest = |index: usize, toward: usize| -> Option<usize> {
        if !blocked[index] {
            return Some(index);
        }
        let ix = index % width;
        let iz = index / width;
        let tx = toward % width;
        let tz = toward / width;
        let mut best: Option<(usize, usize)> = None;
        for ring in 1..=8usize {
            for dz in -(ring as i32)..=ring as i32 {
                for dx in -(ring as i32)..=ring as i32 {
                    if dx.abs() as usize != ring && dz.abs() as usize != ring {
                        continue;
                    }
                    let nx = ix as i32 + dx;
                    let nz = iz as i32 + dz;
                    if nx < 0 || nz < 0 || nx >= width as i32 || nz >= height as i32 {
                        continue;
                    }
                    let candidate = at(nx as usize, nz as usize);
                    if blocked[candidate] {
                        continue;
                    }
                    let score = (nx as usize).abs_diff(tx) + (nz as usize).abs_diff(tz);
                    if best.map_or(true, |(best_score, _)| score < best_score) {
                        best = Some((score, candidate));
                    }
                }
            }
        }
        best.map(|(_, candidate)| candidate)
    };
    let Some(goal_index) = nearest(cell_of(goal), cell_of(start)) else {
        return Vec::new();
    };
    let Some(start_index) = nearest(cell_of(start), goal_index) else {
        return Vec::new();
    };

    let mut best = vec![f32::INFINITY; width * height];
    let mut came = vec![usize::MAX; width * height];
    best[start_index] = 0.0;
    let mut open = BinaryHeap::new();
    let heuristic = |index: usize| {
        let ix = index % width;
        let iz = index / width;
        let gx = goal_index % width;
        let gz = goal_index / width;
        (ix.abs_diff(gx) + iz.abs_diff(gz)) as f32
    };
    open.push((Reverse(0u32), start_index));
    while let Some((_, current)) = open.pop() {
        if current == goal_index {
            break;
        }
        let ix = current % width;
        let iz = current / width;
        let neighbours = [
            (ix.wrapping_sub(1), iz),
            (ix + 1, iz),
            (ix, iz.wrapping_sub(1)),
            (ix, iz + 1),
        ];
        for (nx, nz) in neighbours {
            if nx >= width || nz >= height {
                continue;
            }
            let next = at(nx, nz);
            if blocked[next] || floor[next] > floor[current] + step_height {
                continue;
            }
            let cost = best[current] + 1.0;
            if cost < best[next] {
                best[next] = cost;
                came[next] = current;
                let priority = (cost + heuristic(next)) as u32;
                open.push((Reverse(priority), next));
            }
        }
    }
    if start_index != goal_index && came[goal_index] == usize::MAX {
        return Vec::new();
    }
    let mut cells = Vec::new();
    let mut current = goal_index;
    loop {
        cells.push(current);
        if current == start_index {
            break;
        }
        current = came[current];
        if current == usize::MAX {
            return Vec::new();
        }
    }
    cells.reverse();
    let mut path: Vec<[f32; 3]> = cells
        .into_iter()
        .map(|index| {
            let ix = index % width;
            let iz = index / width;
            [x_at(ix), floor[index], z_at(iz)]
        })
        .collect();
    for point in &mut path {
        *point = push_out(*point, panels, radius);
    }
    if let Some(last) = path.last_mut() {
        last[0] = goal[0];
        last[2] = goal[2];
        *last = push_out(*last, panels, radius);
    }
    path
}

#[cfg(test)]
mod tests {
    use super::*;
    use rheo_dzog_render::room::{Panel, PanelKind};

    fn wall(a: [f32; 3], b: [f32; 3]) -> Panel {
        Panel::new(a, b, PanelKind::Plain, [0.4; 3], [0.4; 3], 0.0)
    }

    fn floor_panel(a: [f32; 3], b: [f32; 3]) -> Panel {
        wall(a, b)
    }

    #[test]
    fn a_wall_with_a_doorway_is_routed_through_it() {
        let panels = [
            wall([2.0, 0.0, 0.0], [2.2, 2.0, 2.5]),
            wall([2.0, 0.0, 3.5], [2.2, 2.0, 6.0]),
        ];
        let path = plan(
            [0.0, 0.0, 0.0],
            [6.0, 2.0, 6.0],
            &panels,
            [0.5, 0.0, 3.0],
            [5.5, 0.0, 3.0],
            0.28,
            0.35,
        );
        assert!(!path.is_empty());
        assert!(
            path.iter()
                .any(|point| (point[0] - 2.1).abs() < 0.4 && (2.5..=3.5).contains(&point[2])),
            "{path:?}"
        );
        for point in &path {
            for panel in &panels {
                assert!(
                    !(point[0] > panel.min[0] - 0.28
                        && point[0] < panel.max[0] + 0.28
                        && point[2] > panel.min[2] - 0.28
                        && point[2] < panel.max[2] + 0.28),
                    "waypoint {point:?} inside wall margin"
                );
            }
        }
    }

    #[test]
    fn line_of_sight_is_blocked_by_a_wall_but_not_a_doorway() {
        let panels = [
            wall([2.0, 0.0, 0.0], [2.2, 2.0, 2.5]),
            wall([2.0, 0.0, 3.5], [2.2, 2.0, 6.0]),
        ];
        assert!(!clear_segment(
            [0.5, 0.0, 3.0],
            [4.0, 0.0, 3.0],
            &panels,
            0.28
        ));
        assert!(clear_segment(
            [0.5, 0.0, 3.0],
            [1.0, 0.0, 5.0],
            &panels,
            0.28
        ));
    }

    #[test]
    fn a_potential_routes_through_the_doorway() {
        let panels = [
            wall([2.0, 0.0, 0.0], [2.2, 2.0, 2.5]),
            wall([2.0, 0.0, 3.5], [2.2, 2.0, 6.0]),
        ];
        let field = NavField::new(
            [0.0, 0.0, 0.0],
            [6.0, 2.0, 6.0],
            &panels,
            [5.5, 0.0, 3.0],
            0.28,
            0.35,
        )
        .unwrap();
        let mut point: [f32; 3] = [0.5, 0.0, 3.0];
        let mut passed = false;
        for _ in 0..600 {
            if (point[0] - 5.5).hypot(point[2] - 3.0) < 0.3 {
                break;
            }
            let Some(dir) = field.direction(point) else {
                break;
            };
            point[0] += dir[0] * 0.10;
            point[2] += dir[2] * 0.10;
            if (point[0] - 2.1).abs() < 0.3 && (2.5..=3.5).contains(&point[2]) {
                passed = true;
            }
        }
        assert!(passed, "field never crossed the doorway: {point:?}");
        assert!((point[0] - 5.5).hypot(point[2] - 3.0) < 0.5, "{point:?}");
    }

    #[test]
    fn a_potential_has_no_direction_through_a_solid_wall() {
        let panels = [wall([2.0, 0.0, 0.0], [2.2, 2.0, 6.0])];
        let field = NavField::new(
            [0.0, 0.0, 0.0],
            [6.0, 2.0, 6.0],
            &panels,
            [5.5, 0.0, 3.0],
            0.28,
            0.35,
        )
        .unwrap();
        assert!(field.direction([0.5, 0.0, 3.0]).is_none());
    }

    #[test]
    fn a_solid_wall_has_no_path() {
        let panels = [wall([2.0, 0.0, 0.0], [2.2, 2.0, 6.0])];
        let path = plan(
            [0.0, 0.0, 0.0],
            [6.0, 2.0, 6.0],
            &panels,
            [0.5, 0.0, 3.0],
            [5.5, 0.0, 3.0],
            0.28,
            0.35,
        );
        assert!(path.is_empty(), "{path:?}");
    }

    #[test]
    fn step_height_gates_a_raised_floor() {
        let mut panels = vec![
            floor_panel([0.0, 0.0, 0.0], [6.0, 0.05, 6.0]),
            floor_panel([3.0, 0.30, 0.0], [6.0, 0.35, 6.0]),
        ];
        let low = plan(
            [0.0, 0.0, 0.0],
            [6.0, 1.0, 6.0],
            &panels,
            [0.5, 0.0, 3.0],
            [5.5, 0.35, 3.0],
            0.28,
            0.35,
        );
        assert!(!low.is_empty(), "0.30 rise must pass");
        panels[1] = floor_panel([3.0, 0.50, 0.0], [6.0, 0.55, 6.0]);
        let high = plan(
            [0.0, 0.0, 0.0],
            [6.0, 1.0, 6.0],
            &panels,
            [0.5, 0.0, 3.0],
            [5.5, 0.55, 3.0],
            0.28,
            0.35,
        );
        assert!(high.is_empty(), "0.50 rise must fail: {high:?}");
    }
}
