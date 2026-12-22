//! Generic relation graph over structural planes.
//!
//! The graph names geometry, not game objects. Gravity comes from fit observer
//! poses; each plane is classified `Ground`/`Overhead`/`Vertical`/`Oblique`,
//! and pair relations are `Parallel`, `Orthogonal` and `Repetition`.
//! `Repetition` needs a run of at least three parallel planes with equal
//! spacing; two parallel planes alone are not a repetition. Every edge carries
//! confidence and provenance. Confidence is a ranking heuristic, not a
//! probability: support share times residual quality at the declared
//! measurement scale.
//!
//! Aperture, containment, connectivity and model selection are later slices.

pub mod unify;

use rheo_evidence::{Evidence, Primitive, Provenance, Split};
use serde::{Deserialize, Serialize};

/// Relation options.
#[derive(Clone, Copy, Debug)]
pub struct RelationOptions {
    /// Residual at which confidence halves; the evidence sampling resolution.
    pub residual_scale_m: f32,
    /// Cosine above which normals are parallel.
    pub parallel_cos: f32,
    /// Cosine below which normals are orthogonal.
    pub orthogonal_cos: f32,
    /// Allowed relative deviation between consecutive repetition gaps.
    pub repetition_tolerance: f32,
}

impl Default for RelationOptions {
    fn default() -> Self {
        Self {
            residual_scale_m: 0.03,
            parallel_cos: 0.98,
            orthogonal_cos: 0.2,
            repetition_tolerance: 0.05,
        }
    }
}

/// Geometric class of a plane relative to gravity.
///
/// `camera_side` says whether the observers are above or below a horizontal
/// plane; that is a measurement, not a second class. `ground` names the chosen
/// support plane among horizontal planes below the observers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlaneClass {
    Horizontal,
    Vertical,
    Oblique,
}

/// One plane node.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlaneNode {
    pub id: usize,
    pub normal: [f32; 3],
    pub offset: f32,
    pub support: usize,
    pub residual: f32,
    pub class: PlaneClass,
    /// Mean signed camera distance along the normal; positive = cameras on
    /// the normal side.
    pub camera_side: f32,
    pub confidence: f32,
    pub provenance: Provenance,
}

/// Relation kind. Names are geometric, never per-game.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RelationKind {
    Parallel,
    Orthogonal,
    Repetition,
}

/// One relation edge.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Relation {
    pub a: usize,
    pub b: usize,
    pub kind: RelationKind,
    pub value: f32,
    pub confidence: f32,
    pub provenance: Provenance,
}

/// The relation graph.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RelationGraph {
    pub gravity: [f32; 3],
    pub ground: Option<usize>,
    pub nodes: Vec<PlaneNode>,
    pub relations: Vec<Relation>,
}

/// Reference edge over the same indexed primitive inventory as the prediction.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct RelationLabel {
    pub a: usize,
    pub b: usize,
    pub kind: RelationKind,
}

/// An exhaustive edge list, or labels restricted to explicitly judged pairs.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum RelationReference {
    Exhaustive(Vec<RelationLabel>),
    Scoped {
        pairs: Vec<[usize; 2]>,
        labels: Vec<RelationLabel>,
    },
}

/// Count true positives, false positives and false negatives for typed,
/// undirected edges. Repeated labels do not count as multiple observations.
pub fn relation_counts(
    graph: &RelationGraph,
    reference: &RelationReference,
) -> Result<(usize, usize, usize), String> {
    use std::collections::BTreeSet;
    let nodes: BTreeSet<_> = graph.nodes.iter().map(|node| node.id).collect();
    let pair = |a: usize, b: usize| [a.min(b), a.max(b)];
    let checked_pair = |a, b| {
        if a == b || !nodes.contains(&a) || !nodes.contains(&b) {
            return Err(format!("relation reference: invalid plane pair {a}--{b}"));
        }
        Ok(pair(a, b))
    };
    let (scope, labels) = match reference {
        RelationReference::Exhaustive(labels) => (None, labels),
        RelationReference::Scoped { pairs, labels } => (
            Some(pairs.iter().map(|&[a, b]| checked_pair(a, b)).collect::<Result<BTreeSet<_>, _>>()?),
            labels,
        ),
    };
    let judged = |p| scope.as_ref().is_none_or(|scope| scope.contains(&p));
    let predicted: BTreeSet<_> = graph.relations.iter().map(|r| (pair(r.a, r.b), r.kind))
        .filter(|&(p, _)| judged(p)).collect();
    let mut expected = BTreeSet::new();
    for &RelationLabel { a, b, kind } in labels {
        let p = checked_pair(a, b)?;
        if !judged(p) {
            return Err(format!("relation reference: label outside scope {a}--{b}"));
        }
        expected.insert((p, kind));
    }
    let tp = predicted.intersection(&expected).count();
    Ok((tp, predicted.len() - tp, expected.len() - tp))
}

/// Build the relation graph from fit-only camera poses and fitted planes.
pub fn build(evidence: &Evidence, planes: &[Primitive]) -> RelationGraph {
    build_with(evidence, planes, RelationOptions::default())
}

/// Build with explicit measurement scale and angular thresholds.
pub fn build_with(
    evidence: &Evidence,
    planes: &[Primitive],
    options: RelationOptions,
) -> RelationGraph {
    let gravity = observer_gravity(evidence);
    let camera_centers: Vec<[f32; 3]> = evidence
        .cameras
        .iter()
        .filter(|camera| camera.split == Split::Fit)
        .map(|camera| camera.center)
        .collect();
    let max_support = planes
        .iter()
        .filter_map(|plane| match plane {
            Primitive::Plane { support, .. } => Some(*support),
            _ => None,
        })
        .max()
        .unwrap_or(0)
        .max(1);
    let nodes: Vec<PlaneNode> = planes
        .iter()
        .enumerate()
        .filter_map(|(id, primitive)| match primitive {
            Primitive::Plane {
                normal,
                offset,
                support,
                residual,
                provenance,
                ..
            } => {
                let camera_side = mean_side(*normal, *offset, &camera_centers);
                let alignment = dot(*normal, gravity).abs();
                let class = if alignment >= 0.85 {
                    PlaneClass::Horizontal
                } else if alignment <= 0.25 {
                    PlaneClass::Vertical
                } else {
                    PlaneClass::Oblique
                };
                let share = *support as f32 / max_support as f32;
                let quality =
                    options.residual_scale_m / (options.residual_scale_m + residual.max(0.0));
                Some(PlaneNode {
                    id,
                    normal: *normal,
                    offset: *offset,
                    support: *support,
                    residual: *residual,
                    class,
                    camera_side,
                    confidence: share * quality,
                    provenance: *provenance,
                })
            }
            _ => None,
        })
        .collect();
    // Ground is the best-supported horizontal plane with cameras above it.
    let ground = nodes
        .iter()
        .filter(|node| node.class == PlaneClass::Horizontal && node.camera_side > 0.0)
        .max_by_key(|node| node.support)
        .map(|node| node.id);
    let mut relations = Vec::new();
    for a in 0..nodes.len() {
        for b in (a + 1)..nodes.len() {
            let alignment = dot(nodes[a].normal, nodes[b].normal);
            let confidence = nodes[a].confidence.min(nodes[b].confidence);
            if alignment.abs() >= options.parallel_cos {
                relations.push(Relation {
                    a: nodes[a].id,
                    b: nodes[b].id,
                    kind: RelationKind::Parallel,
                    value: alignment.abs(),
                    confidence,
                    provenance: Provenance::Inferred,
                });
            } else if alignment.abs() <= options.orthogonal_cos {
                relations.push(Relation {
                    a: nodes[a].id,
                    b: nodes[b].id,
                    kind: RelationKind::Orthogonal,
                    value: alignment.abs(),
                    confidence,
                    provenance: Provenance::Inferred,
                });
            }
        }
    }
    relations.extend(repetition_runs(&nodes, options));
    RelationGraph {
        gravity,
        ground,
        nodes,
        relations,
    }
}

/// Runs of at least three parallel planes with equal consecutive spacing.
fn repetition_runs(nodes: &[PlaneNode], options: RelationOptions) -> Vec<Relation> {
    let mut relations = Vec::new();
    let mut grouped = vec![false; nodes.len()];
    for start in 0..nodes.len() {
        if grouped[start] {
            continue;
        }
        // The normal sign is canonical, so parallel planes share orientation.
        let mut group: Vec<usize> = (start..nodes.len())
            .filter(|&index| dot(nodes[index].normal, nodes[start].normal) >= options.parallel_cos)
            .collect();
        group.sort_by(|&left, &right| {
            nodes[left]
                .offset
                .partial_cmp(&nodes[right].offset)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        if group.len() < 3 {
            continue;
        }
        for index in &group {
            grouped[*index] = true;
        }
        let mut run_start = 0usize;
        while run_start + 2 < group.len() {
            let first = gap(nodes, group[run_start], group[run_start + 1]);
            let second = gap(nodes, group[run_start + 1], group[run_start + 2]);
            if !equal_spacing(first, second, options.repetition_tolerance) {
                run_start += 1;
                continue;
            }
            let mut run_end = run_start + 2;
            while run_end + 1 < group.len() {
                let previous = gap(nodes, group[run_end - 1], group[run_end]);
                let next = gap(nodes, group[run_end], group[run_end + 1]);
                if !equal_spacing(previous, next, options.repetition_tolerance) {
                    break;
                }
                run_end += 1;
            }
            for pair in group[run_start..=run_end].windows(2) {
                let spacing = gap(nodes, pair[0], pair[1]);
                relations.push(Relation {
                    a: nodes[pair[0]].id,
                    b: nodes[pair[1]].id,
                    kind: RelationKind::Repetition,
                    value: spacing,
                    confidence: nodes[pair[0]].confidence.min(nodes[pair[1]].confidence),
                    provenance: Provenance::Inferred,
                });
            }
            run_start = run_end;
        }
    }
    relations
}

fn gap(nodes: &[PlaneNode], a: usize, b: usize) -> f32 {
    (nodes[a].offset - nodes[b].offset).abs()
}

fn equal_spacing(previous: f32, next: f32, tolerance: f32) -> bool {
    let scale = previous.max(next);
    scale > 1.0e-4 && (previous - next).abs() <= tolerance * scale
}

fn mean_side(normal: [f32; 3], offset: f32, centers: &[[f32; 3]]) -> f32 {
    if centers.is_empty() {
        return 0.0;
    }
    centers
        .iter()
        .map(|center| dot(normal, *center) + offset)
        .sum::<f32>()
        / centers.len() as f32
}

/// Gravity from the mean camera axis of fit observers, normalized.
///
/// Open question (Task 6): the camera frame is y-down, so the physical up is
/// `R^T (0,-1,0)`; the scene currently uses `R^T (0,1,0)` and its vertical
/// orientation is not proven. See the sign note below.
pub fn observer_gravity(evidence: &Evidence) -> [f32; 3] {
    let mut sum = [0.0f32; 3];
    let mut count = 0usize;
    for camera in evidence
        .cameras
        .iter()
        .filter(|camera| camera.split == Split::Fit)
    {
        let [w, x, y, z] = camera.quaternion;
        // R^T * (0,1,0): the camera's image-up axis in world coordinates.
        //
        // Measured open question: the projection of the evidence points matches
        // COLMAP's y-down camera frame (median 0.29 px) and not a y-up frame
        // (182 px), so the physical up is R^T(0,-1,0). Flipping this sign
        // improved the Q2 fit (34.23 -> 33.47) but broke the OW seed
        // (55.22 -> 78.14), so the scene's vertical convention is not settled by
        // this sign alone; see tasks.md Task 6 (infer the up from the footage).
        let up = [
            2.0 * (x * y + w * z),
            1.0 - 2.0 * (x * x + z * z),
            2.0 * (y * z - w * x),
        ];
        for axis in 0..3 {
            sum[axis] += up[axis];
        }
        count += 1;
    }
    let length = (sum[0] * sum[0] + sum[1] * sum[1] + sum[2] * sum[2]).sqrt();
    if length > 1.0e-6 && count > 0 {
        [sum[0] / length, sum[1] / length, sum[2] / length]
    } else {
        [0.0, 1.0, 0.0]
    }
}

/// Free-space region options for containment and connectivity.
#[derive(Clone, Copy, Debug)]
pub struct RegionOptions {
    pub voxel_m: f32,
    /// Points within this distance of a plane occupy its voxel.
    pub support_m: f32,
    /// Padding around the observer path.
    pub observer_margin_m: f32,
    /// Voxel cap along the longest axis.
    pub max_axis: usize,
    /// Components smaller than this are ignored as occupancy noise.
    pub min_cells: usize,
}

impl Default for RegionOptions {
    fn default() -> Self {
        Self {
            voxel_m: 0.25,
            support_m: 0.08,
            observer_margin_m: 8.0,
            max_axis: 256,
            min_cells: 8,
        }
    }
}

/// One connected component of free space.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Region {
    pub cells: usize,
    pub observers: usize,
    pub min: [f32; 3],
    pub max: [f32; 3],
    /// Grid-boundary axes the component touches; non-empty means it leaks.
    pub open_axes: Vec<usize>,
}

/// Containment and connectivity over the free-space components.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RegionReport {
    pub voxel_m: f32,
    pub grid: [usize; 3],
    pub occupied_cells: usize,
    pub regions: Vec<Region>,
    /// Region indices that contain at least one fit observer.
    pub observer_regions: Vec<usize>,
    /// A single closed observer region is a contained, connected space.
    pub contained: bool,
    pub connected: bool,
    /// True when the observer region leaks to the grid boundary, so the
    /// evidence cannot distinguish a room from open space.
    pub unknown: bool,
}

/// Flood-fill free space around the observer path.
///
/// Plane support marks occupied voxels. Free components containing observers
/// are the candidate regions. A component touching the grid boundary is open,
/// not a room. This is a measured connectivity statement, not a semantic one.
pub fn regions(evidence: &Evidence, planes: &[Primitive], options: RegionOptions) -> RegionReport {
    let observers: Vec<[f32; 3]> = evidence
        .cameras
        .iter()
        .filter(|camera| camera.split == Split::Fit)
        .map(|camera| camera.center)
        .collect();
    if observers.is_empty() {
        return RegionReport {
            voxel_m: options.voxel_m,
            grid: [0; 3],
            occupied_cells: 0,
            regions: Vec::new(),
            observer_regions: Vec::new(),
            contained: false,
            connected: false,
            unknown: true,
        };
    }
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for observer in &observers {
        for axis in 0..3 {
            min[axis] = min[axis].min(observer[axis] - options.observer_margin_m);
            max[axis] = max[axis].max(observer[axis] + options.observer_margin_m);
        }
    }
    let longest = (0..3)
        .map(|axis| max[axis] - min[axis])
        .fold(0.0f32, f32::max);
    let voxel = options
        .voxel_m
        .max(longest / options.max_axis.max(16) as f32);
    let grid = [
        (((max[0] - min[0]) / voxel).ceil() as usize).max(1),
        (((max[1] - min[1]) / voxel).ceil() as usize).max(1),
        (((max[2] - min[2]) / voxel).ceil() as usize).max(1),
    ];
    let count = grid[0] * grid[1] * grid[2];
    let index = |x: usize, y: usize, z: usize| (z * grid[1] + y) * grid[0] + x;
    let cell_of = |point: [f32; 3]| -> [usize; 3] {
        [
            (((point[0] - min[0]) / voxel).floor() as isize).clamp(0, grid[0] as isize - 1)
                as usize,
            (((point[1] - min[1]) / voxel).floor() as isize).clamp(0, grid[1] as isize - 1)
                as usize,
            (((point[2] - min[2]) / voxel).floor() as isize).clamp(0, grid[2] as isize - 1)
                as usize,
        ]
    };
    let mut occupied = vec![false; count];
    for point in &evidence.points {
        let near = planes.iter().any(|plane| match plane {
            Primitive::Plane { normal, offset, .. } => {
                (dot(*normal, point.xyz) + offset).abs() <= options.support_m
            }
            _ => false,
        });
        if near {
            let cell = cell_of(point.xyz);
            occupied[index(cell[0], cell[1], cell[2])] = true;
        }
    }
    let occupied_cells = occupied.iter().filter(|value| **value).count();
    let mut labels = vec![usize::MAX; count];
    let mut regions: Vec<Region> = Vec::new();
    let mut component_to_region: Vec<Option<usize>> = Vec::new();
    let mut component = 0usize;
    let mut queue = Vec::new();
    for seed in 0..count {
        if occupied[seed] || labels[seed] != usize::MAX {
            continue;
        }
        let region_index = component;
        let mut region = Region {
            cells: 0,
            observers: 0,
            min: [f32::INFINITY; 3],
            max: [f32::NEG_INFINITY; 3],
            open_axes: Vec::new(),
        };
        labels[seed] = region_index;
        queue.push(seed);
        while let Some(cell) = queue.pop() {
            let x = cell % grid[0];
            let y = (cell / grid[0]) % grid[1];
            let z = cell / (grid[0] * grid[1]);
            region.cells += 1;
            let world = [
                min[0] + (x as f32 + 0.5) * voxel,
                min[1] + (y as f32 + 0.5) * voxel,
                min[2] + (z as f32 + 0.5) * voxel,
            ];
            for axis in 0..3 {
                region.min[axis] = region.min[axis].min(world[axis]);
                region.max[axis] = region.max[axis].max(world[axis]);
            }
            for axis in 0..3 {
                if (axis == 0 && (x == 0 || x + 1 == grid[0]))
                    || (axis == 1 && (y == 0 || y + 1 == grid[1]))
                    || (axis == 2 && (z == 0 || z + 1 == grid[2]))
                {
                    if !region.open_axes.contains(&axis) {
                        region.open_axes.push(axis);
                    }
                }
            }
            let neighbours = [
                (x > 0).then(|| index(x - 1, y, z)),
                (x + 1 < grid[0]).then(|| index(x + 1, y, z)),
                (y > 0).then(|| index(x, y - 1, z)),
                (y + 1 < grid[1]).then(|| index(x, y + 1, z)),
                (z > 0).then(|| index(x, y, z - 1)),
                (z + 1 < grid[2]).then(|| index(x, y, z + 1)),
            ];
            for neighbour in neighbours.into_iter().flatten() {
                if !occupied[neighbour] && labels[neighbour] == usize::MAX {
                    labels[neighbour] = region_index;
                    queue.push(neighbour);
                }
            }
        }
        if region.cells >= options.min_cells {
            component_to_region.push(Some(regions.len()));
            regions.push(region);
        } else {
            component_to_region.push(None);
        }
        component += 1;
    }
    let mut observer_regions = Vec::new();
    for observer in &observers {
        let cell = cell_of(*observer);
        let label = labels[index(cell[0], cell[1], cell[2])];
        if label != usize::MAX {
            if let Some(Some(region)) = component_to_region.get(label) {
                if !observer_regions.contains(region) {
                    observer_regions.push(*region);
                }
            }
        }
    }
    for (index, region) in regions.iter_mut().enumerate() {
        region.observers = observer_regions
            .iter()
            .filter(|value| **value == index)
            .count();
    }
    let all_closed = !observer_regions.is_empty()
        && observer_regions
            .iter()
            .all(|index| regions[*index].open_axes.is_empty());
    let contained = all_closed;
    let connected = contained && observer_regions.len() == 1;
    let unknown = observer_regions.is_empty() || !all_closed;
    RegionReport {
        voxel_m: voxel,
        grid,
        occupied_cells,
        contained,
        connected,
        unknown,
        regions,
        observer_regions,
    }
}

/// Structure-preserving null: keep each point's plane and tangential height,
/// but resample its tangential coordinate uniformly over that plane's measured
/// extent. The wall keeps its points and density; gaps are filled.
pub fn plane_support_null(
    evidence: &Evidence,
    planes: &[Primitive],
    distance_m: f32,
    seed: u64,
) -> Evidence {
    let mut shuffled = evidence.clone();
    let mut state = seed;
    let mut unit = || {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        ((state >> 40) as f32) / ((1u64 << 24) as f32)
    };
    for plane in planes {
        let Primitive::Plane { normal, offset, .. } = plane else {
            continue;
        };
        let helper = if normal[0].abs() < 0.9 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 0.0, 1.0]
        };
        let u = normalize(cross(*normal, helper));
        let v = cross(*normal, u);
        let mut members = Vec::new();
        let mut min_u = f32::INFINITY;
        let mut max_u = f32::NEG_INFINITY;
        let mut min_v = f32::INFINITY;
        let mut max_v = f32::NEG_INFINITY;
        for (index, point) in shuffled.points.iter().enumerate() {
            if (dot(*normal, point.xyz) + offset).abs() > distance_m {
                continue;
            }
            let su = dot(point.xyz, u);
            let sv = dot(point.xyz, v);
            min_u = min_u.min(su);
            max_u = max_u.max(su);
            min_v = min_v.min(sv);
            max_v = max_v.max(sv);
            members.push(index);
        }
        if members.len() < 2 || max_u - min_u < 1.0e-3 || max_v - min_v < 1.0e-3 {
            continue;
        }
        for index in members {
            let point = &mut shuffled.points[index];
            let new_u = min_u + unit() * (max_u - min_u);
            let new_v = min_v + unit() * (max_v - min_v);
            for axis in 0..3 {
                point.xyz[axis] = u[axis] * new_u + v[axis] * new_v + normal[axis] * (-offset);
            }
            point.normal = None;
            point.observations.clear();
            point.provenance = Provenance::Inferred;
        }
    }
    shuffled
}

/// Aperture detection options.
#[derive(Clone, Copy, Debug)]
pub struct ApertureOptions {
    /// Maximum distance from the plane for a supporting point.
    pub distance_m: f32,
    /// Tangential bin width.
    pub bin_m: f32,
    /// Minimum points for a bin to count as occupied wall.
    pub min_points: usize,
    /// Minimum clear width for an opening.
    pub min_aperture_m: f32,
    /// Padding beyond the observer path along the wall.
    pub path_margin_m: f32,
    /// Height band below and above the observers that can contain a portal.
    pub below_observers_m: f32,
    pub above_observers_m: f32,
}

impl Default for ApertureOptions {
    fn default() -> Self {
        Self {
            distance_m: 0.06,
            bin_m: 0.25,
            min_points: 3,
            min_aperture_m: 1.0,
            path_margin_m: 1.0,
            below_observers_m: 1.0,
            above_observers_m: 2.5,
        }
    }
}

/// Occupied and empty intervals along one vertical plane.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ApertureReport {
    pub plane: usize,
    pub normal: [f32; 3],
    pub offset: f32,
    pub support: usize,
    /// Tangential window set by the observer path plus margin.
    pub extent: [f32; 2],
    pub occupied: Vec<[f32; 2]>,
    /// Bounded empty intervals: wall on both sides.
    pub apertures: Vec<[f32; 2]>,
    /// Empty intervals touching the extent boundary: edges, not portals.
    pub boundary_gaps: Vec<[f32; 2]>,
}

/// Segment each vertical plane's support along the observer path.
///
/// An aperture is a bounded clear interval: occupied wall on both sides. An
/// empty interval touching the path extent is an edge, not a portal. The
/// detector needs a measured plane; it does not invent one.
pub fn apertures(
    evidence: &Evidence,
    planes: &[Primitive],
    gravity: [f32; 3],
    options: ApertureOptions,
) -> Vec<ApertureReport> {
    let length = dot(gravity, gravity).sqrt();
    if length < 1.0e-9 {
        return Vec::new();
    }
    let gravity = [
        gravity[0] / length,
        gravity[1] / length,
        gravity[2] / length,
    ];
    let cameras: Vec<[f32; 3]> = evidence
        .cameras
        .iter()
        .filter(|camera| camera.split == Split::Fit)
        .map(|camera| camera.center)
        .collect();
    if cameras.is_empty() {
        return Vec::new();
    }
    let camera_h: Vec<f32> = cameras.iter().map(|center| dot(*center, gravity)).collect();
    let h_min = camera_h.iter().copied().fold(f32::INFINITY, f32::min) - options.below_observers_m;
    let h_max =
        camera_h.iter().copied().fold(f32::NEG_INFINITY, f32::max) + options.above_observers_m;
    let mut reports = Vec::new();
    for (id, plane) in planes.iter().enumerate() {
        let Primitive::Plane { normal, offset, .. } = plane else {
            continue;
        };
        if dot(*normal, gravity).abs() > 0.4 {
            continue;
        }
        let u = {
            let value = [
                normal[1] * gravity[2] - normal[2] * gravity[1],
                normal[2] * gravity[0] - normal[0] * gravity[2],
                normal[0] * gravity[1] - normal[1] * gravity[0],
            ];
            let size = dot(value, value).sqrt();
            if size < 1.0e-9 {
                continue;
            }
            [value[0] / size, value[1] / size, value[2] / size]
        };
        let camera_u: Vec<f32> = cameras.iter().map(|center| dot(*center, u)).collect();
        let extent = [
            camera_u.iter().copied().fold(f32::INFINITY, f32::min) - options.path_margin_m,
            camera_u.iter().copied().fold(f32::NEG_INFINITY, f32::max) + options.path_margin_m,
        ];
        if extent[1] - extent[0] < options.bin_m {
            continue;
        }
        let bins = ((extent[1] - extent[0]) / options.bin_m).ceil() as usize;
        let mut counts = vec![0usize; bins];
        let mut support = 0usize;
        let distance = options.distance_m / evidence.gauge.scale_m_per_unit.max(1.0e-6);
        for point in &evidence.points {
            if (dot(*normal, point.xyz) + offset).abs() > distance {
                continue;
            }
            let h = dot(point.xyz, gravity);
            if h < h_min || h > h_max {
                continue;
            }
            let s = dot(point.xyz, u);
            if s < extent[0] || s > extent[1] {
                continue;
            }
            let bin = ((s - extent[0]) / options.bin_m).floor() as usize;
            if let Some(count) = counts.get_mut(bin.min(bins - 1)) {
                *count += 1;
                support += 1;
            }
        }
        if support < options.min_points {
            continue;
        }
        let occupied_mask: Vec<bool> = counts
            .iter()
            .map(|count| *count >= options.min_points)
            .collect();
        let occupied = runs(&occupied_mask, extent[0], options.bin_m, true);
        let empty = runs(&occupied_mask, extent[0], options.bin_m, false);
        let mut apertures = Vec::new();
        let mut boundary_gaps = Vec::new();
        for gap in empty {
            if gap[1] - gap[0] < options.min_aperture_m {
                continue;
            }
            let touches_start = gap[0] <= extent[0] + 1.0e-4;
            let touches_end = gap[1] >= extent[1] - 1.0e-4;
            if touches_start || touches_end {
                boundary_gaps.push(gap);
            } else {
                apertures.push(gap);
            }
        }
        reports.push(ApertureReport {
            plane: id,
            normal: *normal,
            offset: *offset,
            support,
            extent,
            occupied,
            apertures,
            boundary_gaps,
        });
    }
    reports
}

fn runs(mask: &[bool], start: f32, width: f32, value: bool) -> Vec<[f32; 2]> {
    let mut intervals = Vec::new();
    let mut run_start = None;
    for (index, flag) in mask.iter().enumerate() {
        if *flag == value && run_start.is_none() {
            run_start = Some(index);
        }
        if *flag != value {
            if let Some(begin) = run_start.take() {
                intervals.push([start + begin as f32 * width, start + index as f32 * width]);
            }
        }
    }
    if let Some(begin) = run_start {
        intervals.push([
            start + begin as f32 * width,
            start + mask.len() as f32 * width,
        ]);
    }
    intervals
}

/// Ground-support control: the true fit against structureless points.
///
/// Coordinate-wise shuffling is not a valid null: it preserves axis-aligned
/// planes because their degenerate coordinate marginal is unchanged. The null
/// here replaces every point with a uniform draw in the observed bounding box,
/// preserving count and extent while destroying all structure. A support
/// relation that survives this is not evidence.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SupportControl {
    pub true_ground_support: usize,
    pub shuffled_ground_supports: Vec<usize>,
    pub max_shuffled: usize,
    pub ratio: f32,
    /// Axis with extent below the null's usable range; `ratio` is then not
    /// interpretable because the bounding-box null is degenerate.
    pub degenerate_axis: Option<usize>,
}

/// Run the support control over `shuffles` deterministic permutations.
pub fn support_control(
    evidence: &Evidence,
    plane_options: rheo_geometry::primitives::PlaneOptions,
    options: RelationOptions,
    shuffles: usize,
) -> SupportControl {
    let true_planes = rheo_geometry::primitives::fit_planes(evidence, plane_options);
    let true_graph = build_with(evidence, &true_planes, options);
    let true_ground_support = true_graph
        .ground
        .map(|index| true_graph.nodes[index].support)
        .unwrap_or(0);
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for point in &evidence.points {
        for axis in 0..3 {
            min[axis] = min[axis].min(point.xyz[axis]);
            max[axis] = max[axis].max(point.xyz[axis]);
        }
    }
    let usable_extent = plane_options.tolerance_m * 8.0;
    let degenerate_axis = (0..3).find(|&axis| max[axis] - min[axis] < usable_extent);
    let mut shuffled_ground_supports = Vec::new();
    for seed in 0..shuffles as u64 {
        let shuffled = randomize_points(evidence, 0x9e37_79b9_u64 ^ seed);
        let planes = rheo_geometry::primitives::fit_planes(&shuffled, plane_options);
        let graph = build_with(&shuffled, &planes, options);
        shuffled_ground_supports.push(
            graph
                .ground
                .map(|index| graph.nodes[index].support)
                .unwrap_or(0),
        );
    }
    let max_shuffled = shuffled_ground_supports.iter().copied().max().unwrap_or(0);
    let ratio = if max_shuffled > 0 {
        true_ground_support as f32 / max_shuffled as f32
    } else if true_ground_support > 0 {
        f32::INFINITY
    } else {
        0.0
    };
    SupportControl {
        true_ground_support,
        shuffled_ground_supports,
        max_shuffled,
        ratio,
        degenerate_axis,
    }
}

fn randomize_points(evidence: &Evidence, seed: u64) -> Evidence {
    let mut randomized = evidence.clone();
    if randomized.points.is_empty() {
        return randomized;
    }
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for point in &randomized.points {
        for axis in 0..3 {
            min[axis] = min[axis].min(point.xyz[axis]);
            max[axis] = max[axis].max(point.xyz[axis]);
        }
    }
    let mut state = seed;
    let mut unit = || {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        ((state >> 40) as f32) / ((1u64 << 24) as f32)
    };
    for point in &mut randomized.points {
        for axis in 0..3 {
            point.xyz[axis] = min[axis] + unit() * (max[axis] - min[axis]);
        }
        point.normal = None;
    }
    randomized
}

fn normalize(value: [f32; 3]) -> [f32; 3] {
    let length = dot(value, value).sqrt();
    if length < 1.0e-9 {
        [0.0, 0.0, 0.0]
    } else {
        [value[0] / length, value[1] / length, value[2] / length]
    }
}

pub fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[cfg(test)]
mod tests {
    use super::*;
    use rheo_evidence::{CameraPose, EvidencePoint, Gauge};

    fn evidence() -> Evidence {
        let mut evidence = Evidence::new(
            "test",
            "test",
            Gauge {
                scale_m_per_unit: 1.0,
                camera_height_m: 1.6,
            },
        );
        for index in 0..2 {
            evidence.cameras.push(CameraPose {
                name: format!("cam{index}"),
                split: if index == 0 {
                    Split::Fit
                } else {
                    Split::Holdout
                },
                center: [0.0, 1.6, index as f32],
                quaternion: [1.0, 0.0, 0.0, 0.0],
                covariance: None,
                provenance: Provenance::Observed,
            });
        }
        evidence.points.push(EvidencePoint {
            xyz: [0.0, 0.0, 2.0],
            rgb: [0; 3],
            covariance: None,
            observations: Vec::new(),
            reprojection_error: None,
            normal: None,
            provenance: Provenance::Observed,
        });
        evidence
    }

    fn plane(normal: [f32; 3], offset: f32, support: usize) -> Primitive {
        Primitive::Plane {
            normal,
            offset,
            support,
            residual: 0.02,
            covariance: None,
            provenance: Provenance::Inferred,
        }
    }

    #[test]
    fn relation_counts_distinguish_typed_edges_without_double_counting() {
        let graph = build(&evidence(), &[
            plane([0.0, 1.0, 0.0], 0.0, 500),
            plane([1.0, 0.0, 0.0], 2.0, 300),
        ]);
        let matching = RelationLabel { a: 1, b: 0, kind: RelationKind::Orthogonal };
        let counts = |labels: &[RelationLabel]| relation_counts(&graph, &RelationReference::Exhaustive(labels.to_vec()));
        assert_eq!(counts(&[matching, matching]).unwrap(), (1, 0, 0));
        let wrong_kind = RelationLabel { kind: RelationKind::Parallel, ..matching };
        assert_eq!(counts(&[wrong_kind]).unwrap(), (0, 1, 1));
        assert!(counts(&[RelationLabel { a: 2, ..matching }]).is_err());
        let scoped = |pairs, labels| relation_counts(&graph, &RelationReference::Scoped { pairs, labels });
        assert_eq!(scoped(vec![], vec![]).unwrap(), (0, 0, 0));
        assert_eq!(scoped(vec![[1, 0]], vec![]).unwrap(), (0, 1, 0));
        assert!(scoped(vec![], vec![matching]).is_err());
    }

    #[test]
    fn ground_and_vertical_classes_are_geometric() {
        let evidence = evidence();
        let graph = build(
            &evidence,
            &[
                plane([0.0, 1.0, 0.0], 0.0, 500),
                plane([1.0, 0.0, 0.0], 2.0, 300),
            ],
        );
        assert_eq!(graph.ground, Some(0));
        assert_eq!(graph.nodes[0].class, PlaneClass::Horizontal);
        assert_eq!(graph.nodes[1].class, PlaneClass::Vertical);
        assert!(
            graph
                .relations
                .iter()
                .any(|relation| relation.kind == RelationKind::Orthogonal)
        );
        assert!(
            graph
                .relations
                .iter()
                .all(|relation| relation.a != relation.b)
        );
    }

    fn wall_evidence() -> Evidence {
        let mut evidence = Evidence::new(
            "wall",
            "synthetic",
            Gauge {
                scale_m_per_unit: 1.0,
                camera_height_m: 1.6,
            },
        );
        for index in 0..9 {
            evidence.cameras.push(CameraPose {
                name: format!("cam{index}"),
                split: Split::Fit,
                center: [-4.0 + index as f32, 0.0, 3.0],
                quaternion: [1.0, 0.0, 0.0, 0.0],
                covariance: None,
                provenance: Provenance::Observed,
            });
        }
        for index in 0..800 {
            let side = if index % 2 == 0 { -1.0 } else { 1.0 };
            let offset = (index / 2) as f32 / 400.0 * 4.0;
            let x = side * (1.0 + offset);
            let y = (index % 7) as f32 * 0.2;
            evidence.points.push(EvidencePoint {
                xyz: [x, y, 0.0],
                rgb: [0; 3],
                covariance: None,
                observations: Vec::new(),
                reprojection_error: None,
                normal: Some([0.0, 0.0, 1.0]),
                provenance: Provenance::Observed,
            });
        }
        evidence
    }

    fn room_evidence(door: bool) -> (Evidence, Vec<Primitive>) {
        let mut evidence = Evidence::new(
            "rooms",
            "synthetic",
            Gauge {
                scale_m_per_unit: 1.0,
                camera_height_m: 1.6,
            },
        );
        for (name, x) in [("left", -1.5f32), ("right", 2.0)] {
            evidence.cameras.push(CameraPose {
                name: name.into(),
                split: Split::Fit,
                center: [x, 1.0, 0.0],
                quaternion: [1.0, 0.0, 0.0, 0.0],
                covariance: None,
                provenance: Provenance::Observed,
            });
        }
        let mut push = |x: f32, y: f32, z: f32| {
            evidence.points.push(EvidencePoint {
                xyz: [x, y, z],
                rgb: [0; 3],
                covariance: None,
                observations: Vec::new(),
                reprojection_error: None,
                normal: None,
                provenance: Provenance::Observed,
            });
        };
        let step = 0.1f32;
        let mut x = -3.0f32;
        while x <= 4.0 {
            let mut z = -3.0f32;
            while z <= 3.0 {
                push(x, 0.0, z);
                push(x, 2.0, z);
                z += step;
            }
            x += step;
        }
        let mut y = 0.0f32;
        while y <= 2.0 {
            let mut z = -3.0f32;
            while z <= 3.0 {
                push(-3.0, y, z);
                push(4.0, y, z);
                z += step;
            }
            let mut x = -3.0f32;
            while x <= 4.0 {
                push(x, y, -3.0);
                push(x, y, 3.0);
                x += step;
            }
            y += step;
        }
        // Dividing wall at x = 0, with an optional doorway.
        let mut y = 0.0f32;
        while y <= 2.0 {
            let mut z = -3.0f32;
            while z <= 3.0 {
                let in_door = door && z.abs() <= 0.6 && y <= 1.8;
                if !in_door {
                    push(0.0, y, z);
                }
                z += step;
            }
            y += step;
        }
        let plane = |normal: [f32; 3], offset: f32| Primitive::Plane {
            normal,
            offset,
            support: 1000,
            residual: 0.01,
            covariance: None,
            provenance: Provenance::Inferred,
        };
        let planes = vec![
            plane([0.0, 1.0, 0.0], 0.0),
            plane([0.0, -1.0, 0.0], 2.0),
            plane([1.0, 0.0, 0.0], 3.0),
            plane([-1.0, 0.0, 0.0], 4.0),
            plane([0.0, 0.0, 1.0], 3.0),
            plane([0.0, 0.0, -1.0], 3.0),
            plane([1.0, 0.0, 0.0], 0.0),
        ];
        (evidence, planes)
    }

    fn room_options() -> RegionOptions {
        RegionOptions {
            voxel_m: 0.2,
            support_m: 0.06,
            observer_margin_m: 2.5,
            max_axis: 256,
            min_cells: 8,
        }
    }

    #[test]
    fn a_doorway_connects_two_rooms() {
        let (evidence, planes) = room_evidence(true);
        let report = regions(&evidence, &planes, room_options());
        assert!(report.contained, "{report:?}");
        assert!(report.connected, "{report:?}");
        assert!(!report.unknown, "{report:?}");
        assert_eq!(report.observer_regions.len(), 1, "{report:?}");
    }

    #[test]
    fn a_solid_wall_disconnects_two_rooms() {
        let (evidence, planes) = room_evidence(false);
        let report = regions(&evidence, &planes, room_options());
        assert!(report.contained, "{report:?}");
        assert!(!report.connected, "{report:?}");
        assert!(!report.unknown, "{report:?}");
        assert_eq!(report.observer_regions.len(), 2, "{report:?}");
    }

    #[test]
    fn plane_support_null_fills_a_wall_gap() {
        let evidence = wall_evidence();
        let wall = Primitive::Plane {
            normal: [0.0, 0.0, 1.0],
            offset: 0.0,
            support: 800,
            residual: 0.0,
            covariance: None,
            provenance: Provenance::Inferred,
        };
        let options = ApertureOptions {
            distance_m: 0.05,
            bin_m: 0.25,
            min_points: 3,
            min_aperture_m: 1.0,
            path_margin_m: 0.5,
            below_observers_m: 2.0,
            above_observers_m: 2.0,
        };
        let null = plane_support_null(&evidence, &[wall], 0.05, 11);
        let reports = apertures(
            &null,
            &[Primitive::Plane {
                normal: [0.0, 0.0, 1.0],
                offset: 0.0,
                support: 800,
                residual: 0.0,
                covariance: None,
                provenance: Provenance::Inferred,
            }],
            [0.0, 1.0, 0.0],
            options,
        );
        assert_eq!(reports.len(), 1);
        assert!(reports[0].apertures.is_empty(), "{:?}", reports[0]);
    }

    #[test]
    fn wall_gap_is_an_aperture_and_shuffling_closes_it() {
        let evidence = wall_evidence();
        let wall = Primitive::Plane {
            normal: [0.0, 0.0, 1.0],
            offset: 0.0,
            support: 800,
            residual: 0.0,
            covariance: None,
            provenance: Provenance::Inferred,
        };
        let options = ApertureOptions {
            distance_m: 0.05,
            bin_m: 0.25,
            min_points: 3,
            min_aperture_m: 1.0,
            path_margin_m: 0.5,
            below_observers_m: 2.0,
            above_observers_m: 2.0,
        };
        let reports = apertures(&evidence, &[wall.clone()], [0.0, 1.0, 0.0], options);
        assert_eq!(reports.len(), 1);
        assert_eq!(reports[0].apertures.len(), 1, "{:?}", reports[0]);
        let aperture = reports[0].apertures[0];
        assert!((aperture[0] + 1.0).abs() < 0.3, "{aperture:?}");
        assert!((aperture[1] - 1.0).abs() < 0.3, "{aperture:?}");

        // Control: fill the same wall uniformly across its extent. Permuting
        // x cannot work: the gap is a property of the x marginal, and a
        // permutation preserves it.
        let mut shuffled = evidence.clone();
        let mut state = 7u64;
        for point in &mut shuffled.points {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            let unit = ((state >> 40) as f32) / ((1u64 << 24) as f32);
            point.xyz[0] = -5.0 + 10.0 * unit;
        }
        let reports = apertures(&shuffled, &[wall], [0.0, 1.0, 0.0], options);
        assert_eq!(reports.len(), 1);
        assert!(reports[0].apertures.is_empty(), "{:?}", reports[0]);
    }

    #[test]
    fn shuffled_points_lose_ground_support() {
        let mut evidence = evidence();
        let mut state = 11u64;
        for _ in 0..600 {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            let x = (state >> 33) as f32 / 1.0e9 * 8.0 - 4.0;
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            let z = (state >> 33) as f32 / 1.0e9 * 8.0;
            evidence.points.push(EvidencePoint {
                xyz: [x, 0.0, z],
                rgb: [0; 3],
                covariance: None,
                observations: Vec::new(),
                reprojection_error: None,
                normal: None,
                provenance: Provenance::Observed,
            });
        }
        for index in 0..50 {
            let x = index as f32 * 0.1;
            let z = index as f32 * 0.07;
            evidence.points.push(EvidencePoint {
                xyz: [x, 0.5 + index as f32 * 0.03, z],
                rgb: [0; 3],
                covariance: None,
                observations: Vec::new(),
                reprojection_error: None,
                normal: None,
                provenance: Provenance::Observed,
            });
        }
        let control = support_control(
            &evidence,
            rheo_geometry::primitives::PlaneOptions {
                max_planes: 4,
                tolerance_m: 0.05,
                min_support: 32,
                iterations: 400,
                ..Default::default()
            },
            RelationOptions::default(),
            3,
        );
        assert!(control.true_ground_support >= 600, "{control:?}");
        assert!(
            control.max_shuffled < control.true_ground_support,
            "{control:?}"
        );
        assert!(control.degenerate_axis.is_none(), "{control:?}");
        assert!(control.ratio > 2.0, "{control:?}");
    }

    #[test]
    fn repetition_needs_three_equal_gaps() {
        let evidence = evidence();
        let posts: Vec<Primitive> = [0.0f32, 2.0, 4.0]
            .iter()
            .map(|offset| plane([1.0, 0.0, 0.0], *offset, 200))
            .collect();
        let graph = build(&evidence, &posts);
        assert_eq!(
            graph
                .relations
                .iter()
                .filter(|relation| relation.kind == RelationKind::Repetition)
                .count(),
            2
        );
        let uneven: Vec<Primitive> = [0.0f32, 2.0, 5.0]
            .iter()
            .map(|offset| plane([1.0, 0.0, 0.0], *offset, 200))
            .collect();
        let graph = build(&evidence, &uneven);
        assert!(
            !graph
                .relations
                .iter()
                .any(|relation| relation.kind == RelationKind::Repetition)
        );
    }
}
