//! Occupancy and geodesic potential over the one support.
//!
//! For each x/z column the vertical fiber is cut at every panel top that
//! leaves body headroom; those cuts are the walkable surfaces. Neighbours are
//! connected when the rise is within one step, the same quantum collision
//! uses. A flat game is the one-cut slice; a crypt is many cuts on the same
//! graph. No stair, lift or level type is named.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use rheo_dzog_render::room::Panel;

const CELL: f32 = 0.25;

/// Maximum rise a body can step onto without a jump. Collision, support and
/// the potential all use this one quantum; none of them names a stair.
pub const STEP_HEIGHT: f32 = 0.35;

/// Standing height of the body, from foot to head.
pub const BODY_HEIGHT: f32 = 1.6;

/// A surface closer than this to the level below is a finish, not a floor.
pub const SURFACE_QUANTUM: f32 = 0.12;

/// A geodesic potential over the same occupancy grid. The goal is the source;
/// following the negative gradient is the whole follower. No waypoints, no
/// per-frame path index, no stuck state.
#[derive(Clone, Debug)]
struct NavNode {
    x: f32,
    y: f32,
    z: f32,
    column: usize,
}

/// One occupancy field with a surface node in each walkable level of an x/z
/// column. In a flat game every column has one node; in a 3-D room the same
/// graph carries the upper platform and its stairs. 2-D is the slice, not a
/// second implementation.
#[derive(Clone, Debug)]
pub struct NavField {
    min_x: f32,
    min_z: f32,
    width: usize,
    height: usize,
    radius: f32,
    step: f32,
    nodes: Vec<NavNode>,
    columns: Vec<Vec<usize>>,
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
        let x_at = |ix: usize| min_x + ix as f32 * CELL;
        let z_at = |iz: usize| min_z + iz as f32 * CELL;
        let mut columns = vec![Vec::new(); width * height];
        let mut nodes = Vec::new();
        for iz in 0..height {
            for ix in 0..width {
                let x = x_at(ix);
                let z = z_at(iz);
                let column = iz * width + ix;
                // Floor tops in this column; the base is a surface only when
                // no thin floor panel covers the column.
                // Every panel top is a candidate distinction; the base is
                // one too. Headroom and collision decide which candidates are
                // surfaces, so a solid box needs no cap and a finish merges
                // into the floor it covers.
                let mut levels: Vec<f32> = std::iter::once(room_min[1])
                    .chain(
                        panels
                            .iter()
                            .filter(|panel| {
                                x >= panel.min[0]
                                    && x <= panel.max[0]
                                    && z >= panel.min[2]
                                    && z <= panel.max[2]
                            })
                            .map(|panel| panel.max[1]),
                    )
                    .filter(|level| *level <= room_max[1] - 0.4)
                    .collect();
                levels.sort_by(f32::total_cmp);
                let mut merged: Vec<f32> = Vec::new();
                for level in levels {
                    if let Some(last) = merged.last_mut()
                        && level - *last < SURFACE_QUANTUM
                    {
                        *last = level.max(*last);
                    } else {
                        merged.push(level);
                    }
                }
                let levels = merged;
                for y in levels {
                    if !clear_at(y, x, z, radius, panels) {
                        continue;
                    }
                    let index = nodes.len();
                    nodes.push(NavNode { x, y, z, column });
                    columns[column].push(index);
                }
            }
        }
        if nodes.is_empty() {
            return None;
        }
        // Clearance per node: the widest body that fits. A geodesic on the bare
        // cell grid takes the straight diagonal through an opening and grazes
        // its jamb, where the body then cannot pass; a clearance-weighted cost
        // makes the centre of the opening the cheapest path, by relation.
        const CLEAR_SAMPLES: [f32; 6] = [0.44, 0.6, 0.8, 1.0, 1.2, 1.5];
        const MAX_CLEAR: f32 = 1.5;
        const CLEAR_WEIGHT: f32 = 10.0;
        let clearance: Vec<f32> = nodes
            .iter()
            .map(|node| {
                CLEAR_SAMPLES
                    .iter()
                    .copied()
                    .filter(|r| clear_at(node.y, node.x, node.z, *r, panels))
                    .fold(0.0f32, f32::max)
            })
            .collect();
        let penalty = |index: usize| -> f32 {
            let slack = (1.0 - clearance[index] / MAX_CLEAR).max(0.0);
            slack * slack * CLEAR_WEIGHT
        };
        let goal_node = nodes
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                ((a.x - goal[0]).powi(2) + (a.z - goal[2]).powi(2) + (a.y - goal[1]).powi(2))
                    .total_cmp(
                        &((b.x - goal[0]).powi(2)
                            + (b.z - goal[2]).powi(2)
                            + (b.y - goal[1]).powi(2)),
                    )
            })
            .map(|(index, _)| index)?;
        let mut distance = vec![f32::INFINITY; nodes.len()];
        distance[goal_node] = 0.0;
        let mut open = BinaryHeap::new();
        open.push((Reverse(0u32), goal_node));
        while let Some((_, current)) = open.pop() {
            let node = &nodes[current];
            let ix = (node.column % width) as i32;
            let iz = (node.column / width) as i32;
            for (dx, dz) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let nx = ix + dx;
                let nz = iz + dz;
                if nx < 0 || nz < 0 || nx >= width as i32 || nz >= height as i32 {
                    continue;
                }
                let next_column = nz as usize * width + nx as usize;
                let nearest = columns[next_column]
                    .iter()
                    .copied()
                    .filter(|index| (nodes[*index].y - node.y).abs() <= step_height)
                    .min_by(|a, b| {
                        (nodes[*a].y - node.y)
                            .abs()
                            .total_cmp(&(nodes[*b].y - node.y).abs())
                    });
                let Some(next) = nearest else {
                    continue;
                };
                let cost = distance[current] + 1.0 + (nodes[next].y - node.y).abs() + penalty(next);
                if cost < distance[next] {
                    distance[next] = cost;
                    open.push((Reverse((cost * 100.0) as u32), next));
                }
            }
            // A step can start up to two cells away because the body radius
            // touches the tread before its centre reaches the next cell.
            for dz in -3i32..=3 {
                for dx in -3i32..=3 {
                    if dx == 0 && dz == 0 {
                        continue;
                    }
                    let nx = ix + dx;
                    let nz = iz + dz;
                    if nx < 0 || nz < 0 || nx >= width as i32 || nz >= height as i32 {
                        continue;
                    }
                    let column = nz as usize * width + nx as usize;
                    for &next in &columns[column] {
                        let rise = (nodes[next].y - node.y).abs();
                        let reach = ((nodes[next].x - node.x).powi(2)
                            + (nodes[next].z - node.z).powi(2))
                        .sqrt();
                        if rise <= 0.02 || rise > step_height || reach > radius * 2.0 + CELL {
                            continue;
                        }
                        let cost = distance[current] + 1.0 + rise + penalty(next);
                        if cost < distance[next] {
                            distance[next] = cost;
                            open.push((Reverse((cost * 100.0) as u32), next));
                        }
                    }
                }
            }
            // Stacked treads/ramps share a column; connect their levels.
            for &next in &columns[node.column] {
                if next == current || (nodes[next].y - node.y).abs() > step_height {
                    continue;
                }
                let cost = distance[current] + (nodes[next].y - node.y).abs() + penalty(next);
                if cost < distance[next] {
                    distance[next] = cost;
                    open.push((Reverse((cost * 100.0) as u32), next));
                }
            }
        }
        Some(Self {
            min_x,
            min_z,
            width,
            height,
            radius,
            step: step_height,
            nodes,
            columns,
            distance,
        })
    }

    fn column(&self, point: [f32; 3]) -> usize {
        let ix = ((point[0] - self.min_x) / CELL)
            .round()
            .clamp(0.0, (self.width - 1) as f32) as usize;
        let iz = ((point[2] - self.min_z) / CELL)
            .round()
            .clamp(0.0, (self.height - 1) as f32) as usize;
        iz * self.width + ix
    }

    fn node_at(&self, point: [f32; 3]) -> Option<usize> {
        let column = self.column(point);
        let score = |index: usize| {
            let node = &self.nodes[index];
            (node.x - point[0]).powi(2)
                + (node.z - point[2]).powi(2)
                + 0.5 * (node.y - point[1]).powi(2)
        };
        if let Some(index) = self.columns[column].iter().copied().min_by(|a, b| {
            (self.nodes[*a].y - point[1])
                .abs()
                .total_cmp(&(self.nodes[*b].y - point[1]).abs())
        }) {
            return Some(index);
        }
        // The body can sit between cells, inside the radius margin of a step.
        // Snap to the nearest surface node instead of losing the field.
        let ix = (column % self.width) as i32;
        let iz = (column / self.width) as i32;
        let mut best: Option<(f32, usize)> = None;
        for ring in 1..=3i32 {
            for dz in -ring..=ring {
                for dx in -ring..=ring {
                    if dx.abs() != ring && dz.abs() != ring {
                        continue;
                    }
                    let nx = ix + dx;
                    let nz = iz + dz;
                    if nx < 0 || nz < 0 || nx >= self.width as i32 || nz >= self.height as i32 {
                        continue;
                    }
                    let next_column = nz as usize * self.width + nx as usize;
                    for &index in &self.columns[next_column] {
                        let value = score(index);
                        if best.map_or(true, |(best_value, _)| value < best_value) {
                            best = Some((value, index));
                        }
                    }
                }
            }
        }
        best.map(|(_, index)| index)
    }

    /// Unit x/z direction down the potential at the nearest surface node.
    pub fn direction(&self, point: [f32; 3]) -> Option<[f32; 3]> {
        self.direction_from(point, &self.distance)
    }

    /// The geodesic potential slice itself — the S a follower consumes via
    /// `direction_from`. Exposed so a product agent steers through the same
    /// generalized law a phase provider would supply.
    pub fn potential(&self) -> &[f32] {
        &self.distance
    }

    /// Wavefront phase potential for a goal: the phase an outgoing
    /// wavefront from the goal carries, `S = k·T`, where T is arrival time
    /// over the walkable columns at unit wave speed — the eikonal limit of
    /// a pilot wavefront (`|∇S| = k` along rays). The front travels the
    /// support only: BFS expands solely through columns carrying a surface
    /// node, never through solid. Any `k > 0` gives the same follower
    /// directions (order only, falsifier #14); unreachable columns keep
    /// infinite phase. `None` for a non-positive/non-finite `k` or a goal
    /// whose column carries no surface node.
    pub fn wavefront_phase(&self, goal: [f32; 3], k: f32) -> Option<Vec<f32>> {
        if !k.is_finite() || k <= 0.0 {
            return None;
        }
        let goal_column = self.column(goal);
        if self.columns[goal_column].is_empty() {
            return None;
        }
        let mut arrival = vec![f32::INFINITY; self.width * self.height];
        let mut queue = std::collections::VecDeque::new();
        arrival[goal_column] = 0.0;
        queue.push_back(goal_column);
        while let Some(column) = queue.pop_front() {
            let ix = (column % self.width) as i32;
            let iz = (column / self.width) as i32;
            for (dx, dz) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let nx = ix + dx;
                let nz = iz + dz;
                if nx < 0 || nz < 0 || nx >= self.width as i32 || nz >= self.height as i32 {
                    continue;
                }
                let next = nz as usize * self.width + nx as usize;
                if self.columns[next].is_empty() || arrival[next].is_finite() {
                    continue;
                }
                arrival[next] = arrival[column] + CELL;
                queue.push_back(next);
            }
        }
        Some(
            self.nodes
                .iter()
                .map(|node| k * arrival[node.column])
                .collect(),
        )
    }

    /// The follower law over any potential `S` on this field's nodes: descent
    /// to the lowest neighbouring surface node. The geodesic distance is the
    /// special case S = distance; a phase potential supplies the same slice
    /// shape. The law reads order only — scaling or offsetting `S` changes
    /// no direction (v3 falsifier #14: form, not magnitude). `None` when the
    /// slice does not cover this field's nodes.
    pub fn direction_from(&self, point: [f32; 3], potential: &[f32]) -> Option<[f32; 3]> {
        if potential.len() != self.nodes.len() {
            return None;
        }
        let Some(current) = self.node_at(point) else {
            return None;
        };
        let mut best = potential[current];
        let mut best_node = None;
        let node = &self.nodes[current];
        let ix = (node.column % self.width) as i32;
        let iz = (node.column / self.width) as i32;
        for (dx, dz) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
            let nx = ix + dx;
            let nz = iz + dz;
            if nx < 0 || nz < 0 || nx >= self.width as i32 || nz >= self.height as i32 {
                continue;
            }
            let column = nz as usize * self.width + nx as usize;
            for &next in &self.columns[column] {
                if (self.nodes[next].y - node.y).abs() > self.step {
                    continue;
                }
                if potential[next] < best {
                    best = potential[next];
                    best_node = Some(next);
                }
            }
        }
        for dz in -3i32..=3 {
            for dx in -3i32..=3 {
                if dx == 0 && dz == 0 {
                    continue;
                }
                let nx = ix + dx;
                let nz = iz + dz;
                if nx < 0 || nz < 0 || nx >= self.width as i32 || nz >= self.height as i32 {
                    continue;
                }
                let column = nz as usize * self.width + nx as usize;
                for &next in &self.columns[column] {
                    let rise = (self.nodes[next].y - node.y).abs();
                    let reach = ((self.nodes[next].x - node.x).powi(2)
                        + (self.nodes[next].z - node.z).powi(2))
                    .sqrt();
                    if rise <= 0.02 || rise > self.step || reach > self.radius * 2.0 + CELL {
                        continue;
                    }
                    if potential[next] < best {
                        best = potential[next];
                        best_node = Some(next);
                    }
                }
            }
        }
        for &next in &self.columns[node.column] {
            if next == current || (self.nodes[next].y - node.y).abs() > self.step {
                continue;
            }
            if potential[next] < best {
                best = potential[next];
                best_node = Some(next);
            }
        }
        if let Some(next) = best_node {
            let target = &self.nodes[next];
            let dx = target.x - point[0];
            let dz = target.z - point[2];
            let length = (dx * dx + dz * dz).sqrt();
            if length > 1.0e-6 {
                return Some([dx / length, 0.0, dz / length]);
            }
        }
        // A body inside a wall margin: step to the nearest reachable surface.
        if !potential[current].is_finite() {
            let mut best: Option<(f32, usize)> = None;
            for ring in 1..=3i32 {
                for dz in -ring..=ring {
                    for dx in -ring..=ring {
                        if dx.abs() != ring && dz.abs() != ring {
                            continue;
                        }
                        let nx = ix + dx;
                        let nz = iz + dz;
                        if nx < 0 || nz < 0 || nx >= self.width as i32 || nz >= self.height as i32 {
                            continue;
                        }
                        let column = nz as usize * self.width + nx as usize;
                        for &next in &self.columns[column] {
                            if potential[next].is_finite()
                                && best.map_or(true, |(value, _)| potential[next] < value)
                            {
                                best = Some((potential[next], next));
                            }
                        }
                    }
                }
            }
            if let Some((_, next)) = best {
                let target = &self.nodes[next];
                let dx = target.x - point[0];
                let dz = target.z - point[2];
                let length = (dx * dx + dz * dz).sqrt();
                return (length > 1.0e-6).then(|| [dx / length, 0.0, dz / length]);
            }
        }
        None
    }
}

/// A body surface is clear when the body's own box, expanded by its radius,
/// does not cross a panel between knee and head. Thin floors above the node
/// count as ceilings; that is what keeps the floor under a platform separate
/// from the platform.
///
/// The box is the *same* one `resolve_panels` resolves: one C-space for the
/// field and the collision. A five-point cross at the radius misses any panel
/// thinner than the sample spacing, so the field routed through a jamb the
/// body could not pass.
fn clear_at(y: f32, x: f32, z: f32, radius: f32, panels: &[Panel]) -> bool {
    for panel in panels {
        // A panel below the foot (the floor) is walked on, and a panel whose
        // bottom is at or above the head is overhead — a lintel, a platform top,
        // never a wall. The strict `>` wrongly fenced the aperture with the
        // platform's top-edge slabs at exactly the head height.
        // Head clearance carries the same vertical quantum the floor law uses:
        // a slab a hair below the head is a soffit the body walks under, not a
        // wall across the room. Without the quantum a 0.06 m floor finish puts
        // the head above a 1.6 m platform edge and fences the whole level.
        if panel.max[1] < y + 0.2 || panel.min[1] >= y + BODY_HEIGHT - SURFACE_QUANTUM {
            continue;
        }
        if x >= panel.min[0] - radius
            && x <= panel.max[0] + radius
            && z >= panel.min[2] - radius
            && z <= panel.max[2] + radius
        {
            return false;
        }
    }
    true
}

/// True when the straight x/z segment from `a` to `b` stays clear of every
/// vertical panel expanded by the body radius.
pub fn clear_segment(a: [f32; 3], b: [f32; 3], panels: &[Panel], radius: f32) -> bool {
    // A panel blocks only where it rises above the lower foot by more than a
    // step and stays below the higher head. Low treads are walked over; high
    // lintels are walked under. 2-D is the one-level slice of the same test.
    let foot = a[1].min(b[1]);
    let head = a[1].max(b[1]) + BODY_HEIGHT - SURFACE_QUANTUM;
    // The slab test lives in the horizontal plane, so its axes are x and z.
    // They are *not* the first two components of a position (y sits between
    // them): indexing `a[axis]` tested the observer's height against a wall's
    // z extent, which made every z-facing panel transparent to the probe while
    // collision still stopped the body.
    for panel in panels {
        if panel.max[1] <= foot + STEP_HEIGHT || panel.min[1] >= head {
            continue;
        }
        let mut enter = 0.0f32;
        let mut exit = 1.0f32;
        let mut hit = true;
        let slabs = [
            (
                a[0],
                b[0] - a[0],
                panel.min[0] - radius,
                panel.max[0] + radius,
            ),
            (
                a[2],
                b[2] - a[2],
                panel.min[2] - radius,
                panel.max[2] + radius,
            ),
        ];
        for (origin, delta, low, high) in slabs {
            if delta.abs() < 1.0e-6 {
                if origin < low || origin > high {
                    hit = false;
                    break;
                }
            } else {
                let t1 = (low - origin) / delta;
                let t2 = (high - origin) / delta;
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

/// The walking support read from the *field itself*: the same occupancy
/// cells the density march samples. This is the one-support law for look and
/// touch — a second panel set would put the body on a different surface than
/// the eye (ledger 9.39 measured exactly that split).
///
/// Reconstruction worlds are Y-down: the floor is the first occupied cell
/// scanning from +Y (the world's bottom) toward -Y (up), and the standing
/// surface is that cell's top (the smaller-Y face). A column is walkable when
/// it has body-height headroom above the surface and its height does not jump
/// more than one step from its neighbours.
#[derive(Clone, Debug)]
pub struct FieldSupport {
    pub min_x: f32,
    pub min_z: f32,
    pub cell: f32,
    pub width: usize,
    pub height: usize,
    /// Standing surface height (world Y) per cell; `None` = no floor.
    pub ground: Vec<Option<f32>>,
    /// Eroded by one cell so a body of `radius` fits.
    pub walkable: Vec<bool>,
    /// Headroom says an obstacle stands here: a hole is filled, a wall is not.
    pub blocked: Vec<bool>,
    /// The voted floor plane and the direction that reads as down (+1 = +Y).
    pub floor_y: f32,
    pub down_y: f32,
    /// The capture's first recorded viewpoint: where a body enters the world.
    pub spawn: [f32; 3],
    pub spawn_yaw: f32,
    /// Recorded viewpoints (pos, yaw, pitch): the gaze the footage had at
    /// each place. The body camera follows them (height and pitch), while
    /// yaw stays the player's.
    pub capture: Vec<([f32; 3], f32, f32)>,
}

impl FieldSupport {
    pub fn at(&self, ix: usize, iz: usize) -> Option<f32> {
        self.ground[iz * self.width + ix]
    }

    /// Move the support and its grounded points by `offset`. The walk grid is
    /// unchanged; a streaming rebase shifts the window, not the walk law.
    pub fn shift(&mut self, offset: [f32; 3]) {
        self.min_x += offset[0];
        self.min_z += offset[2];
        self.floor_y += offset[1];
        for ground in self.ground.iter_mut().flatten() {
            *ground += offset[1];
        }
        self.spawn[0] += offset[0];
        self.spawn[1] += offset[1];
        self.spawn[2] += offset[2];
        for (position, _, _) in &mut self.capture {
            position[0] += offset[0];
            position[1] += offset[1];
            position[2] += offset[2];
        }
    }

    /// Tile the support along +Z: the same walkable module repeated `count`
    /// times, each copy shifted by `step`. This is the walk-planner view of the
    /// sliding window; it keeps the original grid and appends copies.
    pub fn tiled(&self, count: usize, step: [f32; 3]) -> Self {
        if count <= 1 || step[2] <= 0.0 || self.cell <= 0.0 {
            return self.clone();
        }
        let step_cells = (step[2] / self.cell).round() as usize;
        if step_cells == 0 {
            return self.clone();
        }
        let height = self.height + step_cells * (count - 1);
        let mut out = self.clone();
        out.height = height;
        out.ground = vec![None; out.width * height];
        out.walkable = vec![false; out.width * height];
        out.blocked = vec![false; out.width * height];
        for copy in 0..count {
            let z_offset = step_cells * copy;
            let y_offset = step[1] * copy as f32;
            for iz in 0..self.height {
                for ix in 0..self.width {
                    let source = iz * self.width + ix;
                    let dest = (iz + z_offset) * self.width + ix;
                    if dest >= out.walkable.len() {
                        continue;
                    }
                    out.ground[dest] = self.ground[source].map(|y| y + y_offset);
                    out.walkable[dest] = self.walkable[source];
                    out.blocked[dest] = self.blocked[source];
                }
            }
        }
        out
    }

    /// Nearest walkable cell centre to `(x, z)`, in rings. A rebased support
    /// may move the corridor under the actor; this snaps it back to standing
    /// ground instead of stalling.
    pub fn nearest_walkable(&self, x: f32, z: f32) -> Option<(f32, f32)> {
        if self.width == 0 || self.height == 0 {
            return None;
        }
        let sx = ((x - self.min_x) / self.cell)
            .round()
            .clamp(0.0, (self.width - 1) as f32) as i32;
        let sz = ((z - self.min_z) / self.cell)
            .round()
            .clamp(0.0, (self.height - 1) as f32) as i32;
        for radius in 0..self.width.max(self.height) as i32 {
            for dz in -radius..=radius {
                for dx in -radius..=radius {
                    if radius > 0 && dx.abs() != radius && dz.abs() != radius {
                        continue;
                    }
                    let ix = sx + dx;
                    let iz = sz + dz;
                    if ix < 0 || iz < 0 || ix >= self.width as i32 || iz >= self.height as i32 {
                        continue;
                    }
                    if self.walkable[iz as usize * self.width + ix as usize] {
                        return Some((
                            self.min_x + (ix as f32 + 0.5) * self.cell,
                            self.min_z + (iz as f32 + 0.5) * self.cell,
                        ));
                    }
                }
            }
        }
        None
    }

    /// Grow the support forward (toward -Z) by `cells`, copying the existing
    /// grid and carving a fresh corridor in the new rows. This is the window
    /// seam extension: the corridor never runs out behind the actor.
    pub fn extend_min(&mut self, cells: usize, x: f32, half_width: f32, floor: f32) {
        if cells == 0 || self.width == 0 {
            return;
        }
        let old_height = self.height;
        let new_height = old_height + cells;
        let mut ground = vec![None; self.width * new_height];
        let mut walkable = vec![false; self.width * new_height];
        let mut blocked = vec![false; self.width * new_height];
        for iz in 0..old_height {
            for ix in 0..self.width {
                let source = iz * self.width + ix;
                let dest = (iz + cells) * self.width + ix;
                ground[dest] = self.ground[source];
                walkable[dest] = self.walkable[source];
                blocked[dest] = self.blocked[source];
            }
        }
        self.min_z -= cells as f32 * self.cell;
        self.height = new_height;
        self.ground = ground;
        self.walkable = walkable;
        self.blocked = blocked;
        self.carve_corridor(
            x,
            self.min_z,
            self.min_z + cells as f32 * self.cell,
            half_width,
            floor,
        );
    }

    /// Open a straight floor corridor through the support. This is the window
    /// seam: a module boundary that would be a wall becomes a walkable
    /// aperture. The support is the walk authority; the visual wall is opened
    /// by the generator, not by a collision exception.
    pub fn carve_corridor(&mut self, x: f32, z0: f32, z1: f32, half_width: f32, floor: f32) {
        let (lo, hi) = if z0 <= z1 { (z0, z1) } else { (z1, z0) };
        let x0 = ((x - half_width - self.min_x) / self.cell).floor() as i64;
        let x1 = ((x + half_width - self.min_x) / self.cell).ceil() as i64;
        let z0 = ((lo - self.min_z) / self.cell).floor() as i64;
        let z1 = ((hi - self.min_z) / self.cell).ceil() as i64;
        for iz in z0.max(0)..=z1.min(self.height as i64 - 1) {
            for ix in x0.max(0)..=x1.min(self.width as i64 - 1) {
                let index = iz as usize * self.width + ix as usize;
                self.ground[index] = Some(floor);
                self.walkable[index] = true;
                self.blocked[index] = false;
            }
        }
    }

    /// Ground height of the cell under a world point, if any.
    pub fn ground_at(&self, x: f32, z: f32) -> Option<f32> {
        let ix = ((x - self.min_x) / self.cell).floor();
        let iz = ((z - self.min_z) / self.cell).floor();
        if ix < 0.0 || iz < 0.0 || ix >= self.width as f32 || iz >= self.height as f32 {
            return None;
        }
        self.ground[iz as usize * self.width + ix as usize]
    }

    pub fn walkable_at(&self, x: f32, z: f32) -> bool {
        let ix = ((x - self.min_x) / self.cell).floor();
        let iz = ((z - self.min_z) / self.cell).floor();
        if ix < 0.0 || iz < 0.0 || ix >= self.width as f32 || iz >= self.height as f32 {
            return false;
        }
        self.walkable[iz as usize * self.width + ix as usize]
    }

    /// Walk only where the capture walked (plus a margin): the grid's
    /// bounding box includes reconstruction tails, and a path into them is
    /// free space with no observed world in it.
    pub fn restrict_to_path(&mut self, cameras: &[[f32; 3]], radius: f32) {
        if cameras.is_empty() {
            return;
        }
        let r2 = radius * radius;
        for iz in 0..self.height {
            for ix in 0..self.width {
                let index = iz * self.width + ix;
                if !self.walkable[index] {
                    continue;
                }
                let x = self.min_x + (ix as f32 + 0.5) * self.cell;
                let z = self.min_z + (iz as f32 + 0.5) * self.cell;
                let near = cameras
                    .iter()
                    .any(|c| (x - c[0]).powi(2) + (z - c[2]).powi(2) <= r2);
                if !near {
                    self.walkable[index] = false;
                }
            }
        }
    }

    /// A floor is a continuous relation, not a sample: where the field has a
    /// hole, the plane still carries the body inside the observed envelope.
    /// Cells keep their headroom verdict (a wall is not filled).
    pub fn fill_floor(&mut self, floor_y: f32, cameras: &[[f32; 3]], radius: f32) {
        if cameras.is_empty() {
            return;
        }
        let r2 = radius * radius;
        for iz in 0..self.height {
            for ix in 0..self.width {
                let x = self.min_x + (ix as f32 + 0.5) * self.cell;
                let z = self.min_z + (iz as f32 + 0.5) * self.cell;
                let near = cameras
                    .iter()
                    .any(|c| (x - c[0]).powi(2) + (z - c[2]).powi(2) <= r2);
                if near {
                    let index = iz * self.width + ix;
                    if !self.blocked[index] && self.ground[index].is_none() {
                        self.ground[index] = Some(floor_y);
                    }
                }
            }
        }
        self.floor_y = floor_y;
        self.recompute_walkable();
    }

    /// Grow the 2-D support grid to cover a scene/extension rectangle,
    /// preserving the existing cell alignment. The observed density and the
    /// inferred scene share one grid; expansion is not a second support.
    pub fn expand_to(&mut self, min_x: f32, max_x: f32, min_z: f32, max_z: f32) {
        let cell = self.cell.max(1.0e-4);
        let left = (((self.min_x - min_x) / cell).ceil()).max(0.0) as usize;
        let right =
            (((max_x - (self.min_x + self.width as f32 * cell)) / cell).ceil()).max(0.0) as usize;
        let top = (((self.min_z - min_z) / cell).ceil()).max(0.0) as usize;
        let bottom =
            (((max_z - (self.min_z + self.height as f32 * cell)) / cell).ceil()).max(0.0) as usize;
        if left + right + top + bottom == 0 {
            return;
        }
        let width = self.width + left + right;
        let height = self.height + top + bottom;
        let mut ground = vec![None; width * height];
        let mut blocked = vec![false; width * height];
        for iz in 0..self.height {
            for ix in 0..self.width {
                let source = iz * self.width + ix;
                let target = (iz + top) * width + ix + left;
                ground[target] = self.ground[source];
                blocked[target] = self.blocked[source];
            }
        }
        self.min_x -= left as f32 * cell;
        self.min_z -= top as f32 * cell;
        self.width = width;
        self.height = height;
        self.ground = ground;
        self.blocked = blocked;
        self.recompute_walkable();
    }

    /// Add a measured/generated floor rectangle to the one support. Cells keep
    /// their headroom verdict (a wall is not filled); the rectangle is a scene
    /// projection, not a second world. Used to union the seed's floor with the
    /// density support so a walker can leave the observed strip.
    pub fn add_floor_rect(&mut self, min_x: f32, max_x: f32, min_z: f32, max_z: f32, floor_y: f32) {
        for iz in 0..self.height {
            for ix in 0..self.width {
                let x = self.min_x + (ix as f32 + 0.5) * self.cell;
                let z = self.min_z + (iz as f32 + 0.5) * self.cell;
                if x < min_x || x > max_x || z < min_z || z > max_z {
                    continue;
                }
                // A scene floor rectangle is an explicit surface, not a
                // density sample: empty cells are floor, not obstacles. The
                // extension's walls are added separately as blockers.
                let index = iz * self.width + ix;
                self.ground[index] = Some(floor_y);
            }
        }
        self.floor_y = floor_y;
        self.recompute_walkable();
    }

    pub fn recompute_walkable(&mut self) {
        let (w, h) = (self.width, self.height);
        let mut walkable = vec![false; w * h];
        for iz in 0..h {
            for ix in 0..w {
                if self.ground[iz * w + ix].is_none() {
                    continue;
                }
                let mut ok = true;
                for (dx, dz) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                    let nx = ix as i32 + dx;
                    let nz = iz as i32 + dz;
                    if nx < 0
                        || nz < 0
                        || nx >= w as i32
                        || nz >= h as i32
                        || self.ground[nz as usize * w + nx as usize].is_none()
                    {
                        ok = false;
                        break;
                    }
                }
                walkable[iz * w + ix] = ok;
            }
        }
        let erode_k = ((0.35f32 / self.cell).ceil() as usize).clamp(1, 3);
        erode_walkable(&mut walkable, w, h, erode_k);
        self.walkable = walkable;
    }

    /// One support means one player-accessible connected floor from spawn.
    /// Where an observed capture exists, disconnected floor fragments are
    /// bridged through the shortest unblocked missing-support path so a
    /// fragmented 2-D/sparse capture still has one walkable floor; without a
    /// capture, disconnected surface fragments stay labelled ground and are
    /// pruned from the walkable support (returns the pruned cell count).
    pub fn keep_spawn_connected(&mut self) -> usize {
        let w = self.width;
        let h = self.height;
        let n = w * h;
        if n == 0 {
            return 0;
        }
        let label_components = |support: &Self| -> (Vec<usize>, usize) {
            let mut labels = vec![usize::MAX; n];
            let mut count = 0usize;
            let mut queue = std::collections::VecDeque::new();
            for seed in 0..n {
                if !support.walkable[seed] || labels[seed] != usize::MAX {
                    continue;
                }
                let label = count;
                count += 1;
                labels[seed] = label;
                queue.push_back(seed);
                while let Some(index) = queue.pop_front() {
                    let ix = index % w;
                    let iz = index / w;
                    for (dx, dz) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                        let nx = ix as i32 + dx;
                        let nz = iz as i32 + dz;
                        if nx < 0 || nz < 0 || nx >= w as i32 || nz >= h as i32 {
                            continue;
                        }
                        let ni = nz as usize * w + nx as usize;
                        if support.walkable[ni] && labels[ni] == usize::MAX {
                            labels[ni] = label;
                            queue.push_back(ni);
                        }
                    }
                }
            }
            (labels, count)
        };
        let nearest_walkable_cell = |support: &Self, x: f32, z: f32| -> Option<usize> {
            let sx = ((x - support.min_x) / support.cell)
                .round()
                .clamp(0.0, (w - 1) as f32) as i32;
            let sz = ((z - support.min_z) / support.cell)
                .round()
                .clamp(0.0, (h - 1) as f32) as i32;
            let mut best: Option<(i32, usize)> = None;
            for radius in 0..w.max(h) as i32 {
                for dz in -radius..=radius {
                    for dx in -radius..=radius {
                        if radius > 0 && dx.abs() != radius && dz.abs() != radius {
                            continue;
                        }
                        let ix = sx + dx;
                        let iz = sz + dz;
                        if ix < 0 || iz < 0 || ix >= w as i32 || iz >= h as i32 {
                            continue;
                        }
                        let index = iz as usize * w + ix as usize;
                        if support.walkable[index] {
                            let d = dx * dx + dz * dz;
                            if best.is_none_or(|(bd, _)| d < bd) {
                                best = Some((d, index));
                            }
                        }
                    }
                }
                if best.is_some() {
                    break;
                }
            }
            best.map(|(_, index)| index)
        };
        // One support means one connected floor. A sparse observed/pack
        // support can leave the main floor as separate components (2-D or
        // fragmented captures); connect them through the shortest unblocked
        // gap rather than discarding every component except the spawn island.
        // Only captured worlds get this bridge: a bare support without an
        // observed trajectory keeps strict spawn-connected pruning.
        let bridge_rounds = if self.capture.is_empty() { 0 } else { 32 };
        for _ in 0..bridge_rounds {
            let (labels, count) = label_components(self);
            if count <= 1 {
                break;
            }
            let Some(spawn_index) = nearest_walkable_cell(self, self.spawn[0], self.spawn[2]) else {
                break;
            };
            let source_label = labels[spawn_index];
            let mut prev = vec![usize::MAX; n];
            let mut queue = std::collections::VecDeque::new();
            for index in 0..n {
                if labels[index] == source_label {
                    prev[index] = index;
                    queue.push_back(index);
                }
            }
            let mut target: Option<usize> = None;
            while let Some(cur) = queue.pop_front() {
                let ix = cur % w;
                let iz = cur / w;
                for (dx, dz) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                    let nx = ix as i32 + dx;
                    let nz = iz as i32 + dz;
                    if nx < 0 || nz < 0 || nx >= w as i32 || nz >= h as i32 {
                        continue;
                    }
                    let ni = nz as usize * w + nx as usize;
                    if prev[ni] != usize::MAX || self.blocked[ni] {
                        continue;
                    }
                    prev[ni] = cur;
                    if labels[ni] != usize::MAX && labels[ni] != source_label {
                        target = Some(ni);
                        break;
                    }
                    queue.push_back(ni);
                }
                if target.is_some() {
                    break;
                }
            }
            let Some(mut cur) = target else {
                break;
            };
            let floor = self.floor_y;
            loop {
                for dz in -1i32..=1 {
                    for dx in -1i32..=1 {
                        let ix = (cur % w) as i32 + dx;
                        let iz = (cur / w) as i32 + dz;
                        if ix < 0 || iz < 0 || ix >= w as i32 || iz >= h as i32 {
                            continue;
                        }
                        let ni = iz as usize * w + ix as usize;
                        if self.blocked[ni] {
                            continue;
                        }
                        if self.ground[ni].is_none() {
                            self.ground[ni] = Some(floor);
                        }
                        self.walkable[ni] = true;
                    }
                }
                let parent = prev[cur];
                if parent == cur || parent == usize::MAX {
                    break;
                }
                cur = parent;
            }
        }
        let (labels, _) = label_components(self);
        let Some(spawn_index) = nearest_walkable_cell(self, self.spawn[0], self.spawn[2]) else {
            return 0;
        };
        let keep_label = labels[spawn_index];
        let mut pruned = 0usize;
        for (index, cell) in self.walkable.iter_mut().enumerate() {
            if *cell && labels[index] != keep_label {
                *cell = false;
                pruned += 1;
            }
        }
        pruned
    }

    pub fn extent(&self) -> ([f32; 3], [f32; 3]) {
        (
            [self.min_x, 0.0, self.min_z],
            [
                self.min_x + self.width as f32 * self.cell,
                0.0,
                self.min_z + self.height as f32 * self.cell,
            ],
        )
    }
}

/// Build the walking support from a DDENS cell array (`x`-fastest, then `y`,
/// then `z`; each cell is `[r,g,b,mu]` with `occ = mu * voxel`).
/// Erode the walkable mask by `k` cells (the body radius in support cells).
fn erode_walkable(walkable: &mut [bool], w: usize, h: usize, k: usize) {
    for _ in 0..k {
        let solid = walkable.to_vec();
        for iz in 0..h {
            for ix in 0..w {
                let index = iz * w + ix;
                if !solid[index] {
                    continue;
                }
                for (dx, dz) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                    let nx = ix as i32 + dx;
                    let nz = iz as i32 + dz;
                    if nx < 0
                        || nz < 0
                        || nx >= w as i32
                        || nz >= h as i32
                        || !solid[nz as usize * w + nx as usize]
                    {
                        walkable[index] = false;
                        break;
                    }
                }
            }
        }
    }
}

pub fn field_support(
    cells: &[f32],
    dims: [u32; 3],
    lo: [f32; 3],
    voxel: f32,
    gain: f32,
    observer_y: f32,
    cell: f32,
    floor_override: Option<(f32, f32)>,
) -> FieldSupport {
    let (nx, ny, nz) = (dims[0] as usize, dims[1] as usize, dims[2] as usize);
    let thresh = if gain < 0.0 { -gain } else { 0.5 };
    let width = ((nx as f32 * voxel) / cell).floor() as usize + 1;
    let height = ((nz as f32 * voxel) / cell).floor() as usize + 1;
    let occ = |ix: usize, iy: usize, iz: usize| -> f32 {
        cells[((iz * ny + iy) * nx + ix) * 4 + 3] * voxel
    };
    let foot = (cell / voxel).round().max(1.0) as i32;
    let stride = (foot / 4).max(1) as i32;
    // One candidate set per support cell: the faces of every occupied run in
    // the footprint's column. The floor is then a *vote* for the dominant
    // horizontal plane below the observer, not a scan from an arbitrary end
    // (a sparse field's first blob is as often a wall or a ceiling).
    let mut candidates: Vec<Vec<f32>> = vec![Vec::new(); width * height];
    for iz in 0..height {
        let z = lo[2] + (iz as f32 + 0.5) * cell;
        let gz = ((z - lo[2]) / voxel).floor() as i32;
        for ix in 0..width {
            let x = lo[0] + (ix as f32 + 0.5) * cell;
            let gx = ((x - lo[0]) / voxel).floor() as i32;
            if gx < 0 || gz < 0 || gx >= nx as i32 || gz >= nz as i32 {
                continue;
            }
            let mut profile = vec![0.0f32; ny];
            for dy in -foot / 2..=foot / 2 {
                for dx in -foot / 2..=foot / 2 {
                    let sx = gx + dx;
                    let sz = gz + dy;
                    if sx < 0 || sx >= nx as i32 || sz < 0 || sz >= nz as i32 {
                        continue;
                    }
                    for y in (0..ny).step_by(stride as usize) {
                        let v = occ(sx as usize, y, sz as usize);
                        if v > profile[y] {
                            profile[y] = v;
                        }
                    }
                }
            }
            let mut iy = 0;
            while iy < ny {
                if profile[iy] <= thresh {
                    iy += 1;
                    continue;
                }
                let start = iy;
                let mut end = iy;
                let mut gap = 0;
                while iy < ny {
                    if profile[iy] > thresh {
                        end = iy;
                        gap = 0;
                    } else if gap < 2 {
                        gap += 1;
                    } else {
                        break;
                    }
                    iy += 1;
                }
                // Both faces of the run are candidate planes; the vote decides
                // which side is the floor.
                candidates[iz * width + ix].push(lo[1] + start as f32 * voxel);
                candidates[iz * width + ix].push(lo[1] + (end + 1) as f32 * voxel);
            }
        }
    }
    let mut best: Option<(f32, FieldSupport)> = None;
    let hypotheses: Vec<f32> = match floor_override {
        Some((_, down)) => vec![down],
        None => vec![1.0, -1.0],
    };
    for down in hypotheses {
        // Nearest substantial plane below the eye. A lower level or a pit is
        // not the floor the observer stands on; the ceiling is above, so it is
        // outside the depth band. Coverage is per cell, so a run's two faces
        // cannot double-count one observation.
        let mut bins: std::collections::BTreeMap<i32, usize> = std::collections::BTreeMap::new();
        let bin = |h: f32| (h * 4.0).round() as i32;
        let mut with_candidate = 0usize;
        for list in &candidates {
            if list.is_empty() {
                continue;
            }
            with_candidate += 1;
            let mut seen: Vec<i32> = Vec::new();
            for &h in list {
                let depth = (h - observer_y) * down;
                if (0.35..=2.2).contains(&depth) {
                    let b = bin(h);
                    if !seen.contains(&b) {
                        seen.push(b);
                    }
                }
            }
            for b in seen {
                *bins.entry(b).or_default() += 1;
            }
        }
        if bins.is_empty() && floor_override.is_none() {
            continue;
        }
        let need = (with_candidate / 8).max(12);
        // Smallest depth first: the nearest plane the observer can stand on.
        let mut ordered: Vec<(f32, i32, usize)> = bins
            .iter()
            .map(|(&b, &c)| ((b as f32 / 4.0 - observer_y) * down, b, c))
            .collect();
        ordered.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mode = if let Some((fy, _)) = floor_override {
            fy
        } else {
            let Some((_, peak, _)) = ordered.iter().copied().find(|(_, _, c)| *c >= need) else {
                continue;
            };
            peak as f32 / 4.0
        };
        let mut ground = vec![None; width * height];
        let mut blocked = vec![false; width * height];
        let head_start = (0.25 / voxel).ceil() as i32;
        let head_end = (BODY_HEIGHT / voxel).ceil() as i32;
        let mode_iy = ((mode - lo[1]) / voxel).round() as i32;
        for iz in 0..height {
            let z = lo[2] + (iz as f32 + 0.5) * cell;
            let gz = ((z - lo[2]) / voxel).floor() as i32;
            for ix in 0..width {
                let index = iz * width + ix;
                if candidates[index].is_empty() {
                    continue;
                }
                let nearest = candidates[index]
                    .iter()
                    .map(|h| (*h - mode).abs())
                    .fold(f32::INFINITY, f32::min);
                if nearest > 0.35 {
                    continue;
                }
                let x = lo[0] + (ix as f32 + 0.5) * cell;
                let gx = ((x - lo[0]) / voxel).floor() as i32;
                if gx < 0 || gx >= nx as i32 {
                    continue;
                }
                let mut occupied = 0;
                let mut samples = 0;
                for dy in -foot / 2..=foot / 2 {
                    for dx in -foot / 2..=foot / 2 {
                        let sx = gx + dx;
                        let sz = gz + dy;
                        if sx < 0 || sx >= nx as i32 || sz < 0 || sz >= nz as i32 {
                            continue;
                        }
                        for k in (head_start..=head_end).step_by(stride as usize) {
                            // Headroom is toward the up side: opposite the
                            // direction that reads as down.
                            let iy = mode_iy - (down * k as f32) as i32;
                            if iy < 0 || iy >= ny as i32 {
                                continue;
                            }
                            samples += 1;
                            // Half-threshold for obstacles: a post or hedge
                            // is sparse in voxels but solid to a body (film-run
                            // walk measured 12% centre rays inside foliage).
                            if occ(sx as usize, iy as usize, sz as usize) > thresh * 0.5 {
                                occupied += 1;
                            }
                        }
                    }
                }
                if samples > 0 && occupied * 5 > samples {
                    blocked[index] = true;
                    continue;
                }
                ground[index] = Some(mode);
            }
        }
        let mut walkable = vec![false; width * height];
        for iz in 0..height {
            for ix in 0..width {
                if ground[iz * width + ix].is_none() {
                    continue;
                }
                let mut ok = true;
                for (dx, dz) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                    let nx2 = ix as i32 + dx;
                    let nz2 = iz as i32 + dz;
                    if nx2 < 0
                        || nz2 < 0
                        || nx2 >= width as i32
                        || nz2 >= height as i32
                        || ground[nz2 as usize * width + nx2 as usize].is_none()
                    {
                        ok = false;
                        break;
                    }
                }
                walkable[iz * width + ix] = ok;
            }
        }
        let erode_k = ((0.35f32 / cell).ceil() as usize).clamp(1, 3);
        erode_walkable(&mut walkable, width, height, erode_k);
        let walk_n = walkable.iter().filter(|w| **w).count();
        let score = walk_n as f32;
        let support = FieldSupport {
            min_x: lo[0],
            min_z: lo[2],
            cell,
            width,
            height,
            ground,
            walkable,
            blocked,
            floor_y: mode,
            down_y: down,
            spawn: [0.0; 3],
            spawn_yaw: 0.0,
            capture: Vec::new(),
        };
        if best.as_ref().map_or(true, |(s, _)| score > *s) {
            best = Some((score, support));
        }
    }
    best.map(|(_, s)| s).unwrap_or(FieldSupport {
        min_x: lo[0],
        min_z: lo[2],
        cell,
        width,
        height,
        ground: vec![None; width * height],
        walkable: vec![false; width * height],
        blocked: vec![false; width * height],
        floor_y: 0.0,
        down_y: 1.0,
        spawn: [0.0; 3],
        spawn_yaw: 0.0,
        capture: Vec::new(),
    })
}

/// One kinematic body path over a `FieldSupport`: nearest walkable cell to the
/// seed, BFS to the farthest reachable cell, then back. Cells are 4-connected
/// when the rise is within `STEP_HEIGHT`; the gate reports the measured
/// clearance, the largest step and the narrow passages (apertures).
pub struct FieldWalk {
    /// Ground points (x, standing surface, z), start → goal → start.
    pub path: Vec<[f32; 3]>,
    pub length_m: f32,
    pub max_step: f32,
    pub min_clearance: f32,
    pub apertures: u32,
    pub reached: bool,
    pub support_cells: usize,
    pub walkable_cells: usize,
}

/// A walk-planner traversal across shifted support windows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StreamWalk {
    pub steps: usize,
    pub length_m: f32,
    pub apertures: u32,
    pub reached: bool,
    /// World-space forward path points (start to the final goal).
    pub path: Vec<[f32; 3]>,
}

/// Plan forward `steps` times; after each segment shift the support and the
/// cursor by `step` along -Z. This is the walk-support rebase: the win-dow
/// moves, the walk law does not.
pub fn stream_walk(
    mut support: FieldSupport,
    start: [f32; 3],
    steps: usize,
    step: f32,
) -> StreamWalk {
    let mut out = StreamWalk {
        steps,
        reached: true,
        ..StreamWalk::default()
    };
    if steps == 0 || step <= 0.0 {
        return out;
    }
    let mut cursor = start;
    for _ in 0..steps {
        let goal = [cursor[0], cursor[1], cursor[2] - step];
        let Some(walk) = field_walk(&support, cursor, goal) else {
            out.reached = false;
            break;
        };
        if !walk.reached {
            out.reached = false;
            break;
        }
        out.length_m += walk.length_m;
        out.apertures += walk.apertures;
        // Keep the forward half of the path; the return half is the planner's
        // own closure, not traversal distance.
        if let Some(last) = walk.path.last() {
            let _ = last;
        }
        let mut forward = walk.path.clone();
        let split = forward.len() / 2;
        forward.truncate(split.max(1));
        for point in forward {
            out.path.push(point);
        }
        support.shift([0.0, 0.0, step]);
        cursor[2] += step;
    }
    if let Some(last) = out.path.last().copied() {
        out.path.push(last);
    }
    out
}

pub fn field_walk(support: &FieldSupport, seed: [f32; 3], goal: [f32; 3]) -> Option<FieldWalk> {
    let (w, h) = (support.width, support.height);
    if w == 0 || h == 0 {
        return None;
    }
    let nearest = |x: f32, z: f32| -> Option<usize> {
        let sx = ((x - support.min_x) / support.cell)
            .round()
            .clamp(0.0, (w - 1) as f32) as i32;
        let sz = ((z - support.min_z) / support.cell)
            .round()
            .clamp(0.0, (h - 1) as f32) as i32;
        let mut best: Option<(usize, i32)> = None;
        for r in 0..(w.max(h) as i32) {
            for dz in -r..=r {
                for dx in -r..=r {
                    if dx.abs() != r && dz.abs() != r {
                        continue;
                    }
                    let ix = sx + dx;
                    let iz = sz + dz;
                    if ix < 0 || iz < 0 || ix >= w as i32 || iz >= h as i32 {
                        continue;
                    }
                    let index = iz as usize * w + ix as usize;
                    if support.walkable[index] {
                        let d = dx * dx + dz * dz;
                        if best.map_or(true, |(_, bd)| d < bd) {
                            best = Some((index, d));
                        }
                    }
                }
            }
            if best.is_some() {
                break;
            }
        }
        best.map(|(i, _)| i)
    };
    let start = nearest(seed[0], seed[2])?;
    // BFS over walkable cells with a step limit.
    let n = w * h;
    let mut dist = vec![u32::MAX; n];
    let mut prev = vec![usize::MAX; n];
    let mut queue = std::collections::VecDeque::new();
    dist[start] = 0;
    queue.push_back(start);
    while let Some(cur) = queue.pop_front() {
        let ix = (cur % w) as i32;
        let iz = (cur / w) as i32;
        let cy = support.ground[cur].unwrap_or(0.0);
        for (dx, dz) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
            let nx = ix + dx;
            let nz = iz + dz;
            if nx < 0 || nz < 0 || nx >= w as i32 || nz >= h as i32 {
                continue;
            }
            let next = nz as usize * w + nx as usize;
            if !support.walkable[next] {
                continue;
            }
            let ny = support.ground[next].unwrap_or(0.0);
            if (ny - cy).abs() > STEP_HEIGHT {
                continue;
            }
            if dist[next] == u32::MAX {
                dist[next] = dist[cur] + 1;
                prev[next] = cur;
                queue.push_back(next);
            }
        }
    }
    // Clearance to the nearest physical obstacle cell (no ground support or
    // blocked column), not to the eroded walkable mask. The mask is already
    // inset by the body radius; measuring to its edge made the reported
    // clearance shrink with the support cell size (0.5 m support reported
    // 0.5 m where the same obstacle law at 0.125 m reported 0.125 m). Multi-
    // source 4-neighbour BFS keeps the metric deterministic; the metre value
    // subtracts half a cell so it is the gap from the path cell centre to the
    // obstacle cell boundary.
    let mut clear = vec![u32::MAX; n];
    let mut q = std::collections::VecDeque::new();
    for i in 0..n {
        if support.ground[i].is_none() || support.blocked[i] {
            clear[i] = 0;
            q.push_back(i);
        }
    }
    // The grid exterior is an obstacle boundary too (one cell beyond the edge).
    while let Some(cur) = q.pop_front() {
        let ix = (cur % w) as i32;
        let iz = (cur / w) as i32;
        for (dx, dz) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
            let nx = ix + dx;
            let nz = iz + dz;
            if nx < 0 || nz < 0 || nx >= w as i32 || nz >= h as i32 {
                continue;
            }
            let next = nz as usize * w + nx as usize;
            if clear[next] == u32::MAX {
                clear[next] = clear[cur] + 1;
                q.push_back(next);
            }
        }
    }
    // The goal is the capture's own end point when it is reachable; a tour
    // should follow the recorded traversal, not wander to the envelope edge
    // and stare into the last hedge. Farthest-with-clearance remains the
    // fallback when the named goal is outside the support.
    // The named goal is a real target only when the nearest walkable cell is
    // actually near it. A goal beyond the support edge or behind a wall clamps
    // to an arbitrary boundary cell; fall through to the forward-reachable
    // search instead of walking to that clamped cell (Wolf's near-static
    // capture used to snap a 4 m forward goal back into a short 1.2 m creep).
    let named = nearest(goal[0], goal[2]).filter(|i| {
        if dist[*i] == u32::MAX {
            return false;
        }
        let ix = (i % w) as f32;
        let iz = (i / w) as f32;
        let x = support.min_x + (ix + 0.5) * support.cell;
        let z = support.min_z + (iz + 0.5) * support.cell;
        (x - goal[0]).hypot(z - goal[2]) <= support.cell * 2.0
    });
    let goal = named
        .or_else(|| {
            // The named goal can lie outside the support or behind an
            // observed obstacle. Prefer the reachable cell farthest *forward*
            // along the requested direction; never silently walk backwards
            // out of the observed world just because it is farther.
            let dx = goal[0] - seed[0];
            let dz = goal[2] - seed[2];
            let len = (dx * dx + dz * dz).sqrt();
            if len > 1.0e-3 {
                let (ux, uz) = (dx / len, dz / len);
                // Do not run past the requested goal distance when the exact
                // goal cell is blocked/unreachable: cap forward progress to
                // the requested span and prefer the bearing.
                (0..n)
                    .filter(|&i| dist[i] != u32::MAX && clear[i] >= 2)
                    .map(|i| {
                        let ix = i % w;
                        let iz = i / w;
                        let x = support.min_x + (ix as f32 + 0.5) * support.cell;
                        let z = support.min_z + (iz as f32 + 0.5) * support.cell;
                        let px = x - seed[0];
                        let pz = z - seed[2];
                        let along = px * ux + pz * uz;
                        let lateral = (px * uz - pz * ux).abs();
                        (i, along, lateral)
                    })
                    .filter(|(_, along, _)| *along > 0.15 && *along <= len + 0.5)
                    .map(|(i, along, lateral)| (i, along - 0.25 * lateral))
                    .max_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(best, _)| best)
            } else {
                None
            }
        })
        .or_else(|| {
            (0..n)
                .filter(|&i| dist[i] != u32::MAX && clear[i] >= 2)
                .max_by_key(|&i| dist[i])
        })
        .or_else(|| {
            (0..n)
                .filter(|&i| dist[i] != u32::MAX)
                .max_by_key(|&i| dist[i])
        })?;
    let mut path = Vec::new();
    let mut cur = goal;
    while cur != usize::MAX {
        let ix = cur % w;
        let iz = cur / w;
        if let Some(y) = support.ground[cur] {
            path.push([
                support.min_x + (ix as f32 + 0.5) * support.cell,
                y,
                support.min_z + (iz as f32 + 0.5) * support.cell,
            ]);
        }
        cur = prev[cur];
    }
    path.reverse();
    let outbound = path.len();
    // Return leg: the same cells in reverse (a closed tour).
    for i in (0..outbound.saturating_sub(1)).rev() {
        path.push(path[i]);
    }
    let mut max_step: f32 = 0.0;
    let mut min_clear = f32::INFINITY;
    let mut apertures = 0u32;
    let mut in_narrow = false;
    for (i, point) in path.iter().enumerate() {
        let ix = ((point[0] - support.min_x) / support.cell)
            .floor()
            .clamp(0.0, (w - 1) as f32) as usize;
        let iz = ((point[2] - support.min_z) / support.cell)
            .floor()
            .clamp(0.0, (h - 1) as f32) as usize;
        let cells = clear[iz * w + ix];
        // Open support with no obstacle anywhere: distance to the support edge.
        let cells = if cells == u32::MAX {
            (ix + 1)
                .min(iz + 1)
                .min(w - ix)
                .min(h - iz)
        } else {
            cells as usize
        };
        let c = ((cells as f32) - 0.5).max(0.0) * support.cell;
        if c >= 0.0 && c < min_clear {
            min_clear = c;
        }
        let narrow = c <= 1.0;
        if narrow && !in_narrow {
            apertures += 1;
        }
        in_narrow = narrow;
        if i > 0 && i < outbound {
            max_step = max_step.max((point[1] - path[i - 1][1]).abs());
        }
    }
    if !min_clear.is_finite() {
        min_clear = 0.0;
    }
    let mut length = 0.0;
    for pair in path.windows(2) {
        length += (pair[0][0] - pair[1][0]).hypot(pair[0][2] - pair[1][2]);
    }
    let support_cells = support.ground.iter().filter(|g| g.is_some()).count();
    let walkable_cells = support.walkable.iter().filter(|w| **w).count();
    Some(FieldWalk {
        path,
        length_m: length,
        max_step,
        min_clearance: min_clear,
        apertures,
        reached: dist[goal] != u32::MAX && goal != start,
        support_cells,
        walkable_cells,
    })
}

#[cfg(test)]
mod stream_walk_tests {
    use super::*;

    fn corridor() -> FieldSupport {
        FieldSupport {
            min_x: 0.0,
            min_z: 0.0,
            cell: 0.5,
            width: 8,
            height: 40,
            ground: vec![Some(0.0); 8 * 40],
            walkable: vec![true; 8 * 40],
            blocked: vec![false; 8 * 40],
            floor_y: 0.0,
            down_y: 1.0,
            spawn: [2.0, 0.0, 1.0],
            spawn_yaw: 0.0,
            capture: Vec::new(),
        }
    }

    #[test]
    fn stream_walk_shifts_and_reaches_far_goal() {
        let walk = stream_walk(corridor(), [2.0, 0.0, 1.0], 40, 0.5);
        assert!(walk.reached);
        assert_eq!(walk.steps, 40);
        assert!(walk.length_m > 0.0);
        assert!(walk.path.len() > 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walk_clearance_is_physical_and_independent_of_support_cell() {
        let corridor = |cell: f32| -> FieldSupport {
            let width = (8.0f32 / cell).round() as usize;
            let height = width;
            let mut ground = vec![Some(0.0f32); width * height];
            let mut blocked = vec![false; width * height];
            for iz in 0..height {
                for ix in 0..width {
                    let x = (ix as f32 + 0.5) * cell;
                    if x < 2.0 || x > 6.0 {
                        let index = iz * width + ix;
                        ground[index] = None;
                        blocked[index] = true;
                    }
                }
            }
            let mut support = FieldSupport {
                min_x: 0.0,
                min_z: 0.0,
                cell,
                width,
                height,
                ground,
                walkable: vec![true; width * height],
                blocked,
                floor_y: 0.0,
                down_y: 1.0,
                spawn: [4.0, 0.0, 1.0],
                spawn_yaw: 0.0,
                capture: Vec::new(),
            };
            support.recompute_walkable();
            support
        };
        for cell in [0.5f32, 0.25, 0.125] {
            let support = corridor(cell);
            let walk = field_walk(&support, [4.0, 0.0, 1.0], [4.0, 0.0, 7.0]).unwrap();
            assert!(walk.reached, "cell {cell}");
            assert!(
                walk.min_clearance >= 0.5,
                "cell {cell} clearance {:.3}",
                walk.min_clearance
            );
        }
        let fine = field_walk(&corridor(0.125), [4.0, 0.0, 1.0], [4.0, 0.0, 7.0]).unwrap();
        let coarse = field_walk(&corridor(0.5), [4.0, 0.0, 1.0], [4.0, 0.0, 7.0]).unwrap();
        assert!((fine.min_clearance - coarse.min_clearance).abs() <= 0.5);
    }

    #[test]
    fn a_floor_rect_expands_the_one_support() {
        let mut support = FieldSupport {
            min_x: 0.0,
            min_z: 0.0,
            cell: 1.0,
            width: 2,
            height: 2,
            ground: vec![None; 4],
            walkable: vec![false; 4],
            blocked: vec![false; 4],
            floor_y: 0.0,
            down_y: -1.0,
            spawn: [0.0; 3],
            spawn_yaw: 0.0,
            capture: Vec::new(),
        };
        support.expand_to(-2.0, 4.0, -2.0, 4.0);
        assert_eq!((support.width, support.height), (6, 6));
        support.add_floor_rect(-2.0, 4.0, -2.0, 4.0, 0.0);
        assert!(support.walkable.iter().any(|walkable| *walkable));
        assert_eq!(support.floor_y, 0.0);
    }

    /// The support is the field's own occupancy at the measured floor plane,
    /// not a second panel set. A wall column is rejected by headroom; the
    /// floor cells survive and erode by the body radius.
    #[test]
    fn field_support_reads_the_floor_plane_and_rejects_walls() {
        let (nx, ny, nz) = (8usize, 10usize, 8usize);
        let mut cells = vec![0.0f32; nx * ny * nz * 4];
        let set = |cells: &mut [f32], ix: usize, iy: usize, iz: usize, mu: f32| {
            cells[((iz * ny + iy) * nx + ix) * 4 + 3] = mu;
        };
        for iz in 0..nz {
            for ix in 0..nx {
                // Y-down: the floor is the run at iy = 5 (world Y 5.0).
                set(&mut cells, ix, 5, iz, 1.0);
                set(&mut cells, ix, 6, iz, 1.0);
            }
        }
        for iy in 0..ny {
            // A wall column: solid at every height, x = 4.
            set(&mut cells, 4, iy, 4, 1.0);
        }
        let support = field_support(
            &cells,
            [nx as u32, ny as u32, nz as u32],
            [0.0, 0.0, 0.0],
            1.0,
            -0.5,
            1.0,
            1.0,
            Some((5.0, 1.0)),
        );
        assert_eq!(support.floor_y, 5.0);
        assert_eq!(support.down_y, 1.0);
        let wall = 4 * support.width + 4;
        assert!(support.ground[wall].is_none(), "wall column is not floor");
        assert!(
            support.walkable.iter().any(|w| *w),
            "open floor cells are walkable"
        );
        assert!(!support.walkable[wall], "the wall is not walkable");
    }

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
        // Through the wall: blocked.
        assert!(!clear_segment(
            [0.5, 0.0, 1.0],
            [4.0, 0.0, 1.0],
            &panels,
            0.28
        ));
        // Through the 1.0 m doorway at z 2.5..3.5, with a 0.28 m radius: clear.
        // The old assertion called this blocked because the slab test indexed
        // the observer's height as the z coordinate, so it rejected every
        // z-facing entry.
        assert!(clear_segment(
            [0.5, 0.0, 3.0],
            [4.0, 0.0, 3.0],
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
                let idx = field.node_at(point);
                eprintln!(
                    "stall {point:?} node {idx:?} dist {:?}",
                    idx.map(|i| field.distance[i])
                );
                for z in [4.9, 4.7, 4.5, 4.3, 4.1, 3.9] {
                    let col = field.column([2.3, 0.0, z]);
                    let ys: Vec<(f32, f32)> = field.columns[col]
                        .iter()
                        .map(|i| (field.nodes[*i].y, field.distance[*i]))
                        .collect();
                    eprintln!("  z {z}: {ys:?}");
                }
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
    fn guidance_is_invariant_under_potential_scaling() {
        // V3 falsifier #14: guidance reads the potential's form (order), not
        // its magnitude. Scaling S by 2x or offsetting it by +100 changes no
        // direction anywhere, and the follower under the scaled potential
        // still routes through the doorway to the goal.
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
        let scaled: Vec<f32> = field.distance.iter().map(|d| d * 2.0).collect();
        let offset: Vec<f32> = field.distance.iter().map(|d| d + 100.0).collect();
        let squared: Vec<f32> = field.distance.iter().map(|d| d * d).collect();
        for x in [0.5, 1.5, 2.1, 3.0, 5.0] {
            for z in [1.0, 3.0, 5.0] {
                let point = [x, 0.0, z];
                assert_eq!(
                    field.direction_from(point, &scaled),
                    field.direction(point),
                    "scaled at {point:?}"
                );
                assert_eq!(
                    field.direction_from(point, &offset),
                    field.direction(point),
                    "offset at {point:?}"
                );
                assert_eq!(
                    field.direction_from(point, &squared),
                    field.direction(point),
                    "squared (monotone transform) at {point:?}"
                );
            }
        }
        assert!(field.direction_from([0.5, 0.0, 3.0], &[]).is_none());
        let mut point: [f32; 3] = [0.5, 0.0, 3.0];
        for _ in 0..600 {
            if (point[0] - 5.5).hypot(point[2] - 3.0) < 0.3 {
                break;
            }
            let Some(dir) = field.direction_from(point, &scaled) else {
                break;
            };
            point[0] += dir[0] * 0.10;
            point[2] += dir[2] * 0.10;
        }
        assert!(
            (point[0] - 5.5).hypot(point[2] - 3.0) < 0.5,
            "scaled follower never reached the goal: {point:?}"
        );
    }

    #[test]
    fn wavefront_phase_routes_the_follower_through_the_doorway() {
        // V3 P2: the follower law over a wavefront-supplied phase potential
        // (not the geodesic slice) still routes through the doorway, is
        // wavenumber-invariant, and refuses a goal inside solid.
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
        let phase = field.wavefront_phase([5.5, 0.0, 3.0], 2.0).unwrap();
        let phase_low = field.wavefront_phase([5.5, 0.0, 3.0], 0.5).unwrap();
        let phase_high = field.wavefront_phase([5.5, 0.0, 3.0], 7.0).unwrap();
        assert!(field.wavefront_phase([2.1, 0.0, 1.0], 2.0).is_none());
        assert!(field.wavefront_phase([5.5, 0.0, 3.0], 0.0).is_none());
        for x in [0.5, 1.5, 2.1, 3.0, 5.0] {
            for z in [1.0, 3.0, 5.0] {
                let point = [x, 0.0, z];
                assert_eq!(
                    field.direction_from(point, &phase_low),
                    field.direction_from(point, &phase_high),
                    "wavenumber changed direction at {point:?}"
                );
            }
        }
        let mut point: [f32; 3] = [0.5, 0.0, 3.0];
        let mut passed = false;
        for _ in 0..600 {
            if (point[0] - 5.5).hypot(point[2] - 3.0) < 0.3 {
                break;
            }
            let Some(dir) = field.direction_from(point, &phase) else {
                break;
            };
            point[0] += dir[0] * 0.10;
            point[2] += dir[2] * 0.10;
            if (point[0] - 2.1).abs() < 0.3 && (2.5..=3.5).contains(&point[2]) {
                passed = true;
            }
        }
        assert!(passed, "wavefront follower never crossed: {point:?}");
        assert!((point[0] - 5.5).hypot(point[2] - 3.0) < 0.5, "{point:?}");
    }

    #[test]
    fn a_solid_box_top_is_a_surface_without_a_cap() {
        let panels = [
            floor_panel([0.0, 0.0, 0.0], [6.0, 0.05, 6.0]),
            wall([2.0, 0.05, 2.0], [3.0, 0.32, 3.0]),
        ];
        let field = NavField::new(
            [0.0, 0.0, 0.0],
            [6.0, 3.0, 6.0],
            &panels,
            [2.5, 0.32, 2.5],
            0.28,
            STEP_HEIGHT,
        )
        .unwrap();
        let column = field.column([2.5, 0.0, 2.5]);
        let levels: Vec<f32> = field.columns[column]
            .iter()
            .map(|index| field.nodes[*index].y)
            .collect();
        assert!(
            levels.iter().any(|level| (*level - 0.32).abs() < 1.0e-6),
            "no surface on the solid top: {levels:?}"
        );
        let mut point: [f32; 3] = [0.5, 0.05, 0.5];
        for _ in 0..600 {
            if point[0] > 2.2 && point[2] > 2.2 && point[1] > 0.3 {
                break;
            }
            let Some(dir) = field.direction(point) else {
                break;
            };
            point[0] += dir[0] * 0.08;
            point[2] += dir[2] * 0.08;
            if let Some(index) = field.node_at(point) {
                point[1] = field.nodes[index].y;
            }
        }
        assert!(point[1] > 0.3, "box top not climbed: {point:?}");
    }

    #[test]
    fn a_low_platform_removes_the_floor_beneath_it() {
        let panels = [
            floor_panel([0.0, 0.0, 0.0], [6.0, 0.05, 6.0]),
            floor_panel([2.0, 1.2, 2.0], [4.0, 1.25, 4.0]),
        ];
        let field = NavField::new(
            [0.0, 0.0, 0.0],
            [6.0, 3.0, 6.0],
            &panels,
            [3.0, 1.25, 3.0],
            0.28,
            STEP_HEIGHT,
        )
        .unwrap();
        let column = field.column([3.0, 0.0, 3.0]);
        let levels: Vec<f32> = field.columns[column]
            .iter()
            .map(|index| field.nodes[*index].y)
            .collect();
        assert!(
            levels.iter().all(|level| *level > 1.2),
            "headroom law failed: {levels:?}"
        );
    }

    #[test]
    fn a_low_step_is_walked_but_a_wall_blocks() {
        let step = [wall([2.0, 0.0, 0.0], [2.2, 0.30, 6.0])];
        assert!(clear_segment(
            [0.5, 0.05, 3.0],
            [4.0, 0.05, 3.0],
            &step,
            0.28
        ));
        let wallpanels = [wall([2.0, 0.0, 0.0], [2.2, 2.0, 6.0])];
        assert!(!clear_segment(
            [0.5, 0.05, 3.0],
            [4.0, 0.05, 3.0],
            &wallpanels,
            0.28
        ));
    }

    #[test]
    fn a_potential_climbs_to_an_upper_platform() {
        let panels = [
            floor_panel([0.0, 0.0, 0.0], [6.0, 0.05, 6.0]),
            floor_panel([2.0, 0.28, 4.0], [3.0, 0.30, 4.6]),
            floor_panel([2.0, 0.53, 3.4], [3.0, 0.55, 4.0]),
            floor_panel([3.0, 0.78, 0.0], [6.0, 0.80, 3.4]),
        ];
        let field = NavField::new(
            [0.0, 0.0, 0.0],
            [6.0, 3.0, 6.0],
            &panels,
            [5.5, 0.80, 1.5],
            0.28,
            0.35,
        )
        .unwrap();
        let mut point: [f32; 3] = [0.5, 0.05, 5.0];
        for _ in 0..500 {
            if (point[0] - 5.5).hypot(point[2] - 1.5) < 0.35 && point[1] > 0.7 {
                break;
            }
            let Some(dir) = field.direction(point) else {
                break;
            };
            point[0] += dir[0] * 0.08;
            point[2] += dir[2] * 0.08;
            // The support surface under the new x/z; the field's y is the
            // surface, so step up when a higher node becomes current.
            if let Some(index) = field.node_at(point) {
                point[1] = field.nodes[index].y;
            }
        }
        assert!(point[0] > 4.5, "x {point:?}");
        assert!(point[1] > 0.7, "y {point:?}");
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

#[cfg(test)]
mod support_stream_tests {
    use super::*;

    fn tiny() -> FieldSupport {
        FieldSupport {
            min_x: 0.0,
            min_z: 0.0,
            cell: 1.0,
            width: 2,
            height: 2,
            ground: vec![Some(0.0); 4],
            walkable: vec![true; 4],
            blocked: vec![false; 4],
            floor_y: 0.0,
            down_y: 1.0,
            spawn: [0.5, 0.0, 0.5],
            spawn_yaw: 0.0,
            capture: vec![([0.5, 0.0, 0.5], 0.0, 0.0)],
        }
    }

    #[test]
    fn shift_moves_grid_and_grounded_points() {
        let mut support = tiny();
        support.shift([2.0, 1.0, 3.0]);
        assert_eq!(
            (support.min_x, support.min_z, support.floor_y),
            (2.0, 3.0, 1.0)
        );
        assert!(support.walkable_at(2.5, 3.5));
        assert_eq!(support.ground[0], Some(1.0));
        assert_eq!(support.spawn, [2.5, 1.0, 3.5]);
    }

    #[test]
    fn carve_opens_a_corridor() {
        let mut support = tiny();
        support.blocked[0] = true;
        support.walkable[0] = false;
        support.carve_corridor(0.5, 0.0, 1.0, 0.6, 2.0);
        assert!(support.walkable_at(0.5, 0.5));
        assert_eq!(support.ground[0], Some(2.0));
    }

    #[test]
    fn extend_min_grows_and_carves_forward() {
        let mut support = tiny();
        let before = support.height;
        support.extend_min(2, 0.5, 0.6, 0.0);
        assert_eq!(support.height, before + 2);
        assert!(support.walkable_at(0.5, -0.5));
        assert!(support.walkable_at(0.5, 0.5));
    }

    #[test]
    fn tiled_support_repeats_the_module() {
        let support = tiny();
        let tiled = support.tiled(3, [0.0, 0.0, 2.0]);
        assert_eq!(tiled.height, support.height + 2 * 2);
        assert!(tiled.walkable_at(0.5, 0.5));
        assert!(tiled.walkable_at(0.5, 2.5));
        assert!(tiled.walkable_at(0.5, 4.5));
    }
}
