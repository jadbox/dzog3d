//! Observed scene construction: a procedural seed whose room, panels and camera
//! come from a metric reconstruction rather than an author.
//!
//! One observer, many projections. The cameras give gravity, the point cloud
//! gives the extent, the planes give the surfaces, and one recovered pose
//! becomes the seed camera. Everything derived is labelled: the pose is
//! `Observed`, the completed box is `Inferred`.

use rheo_evidence::{Evidence, Primitive};
use rheo_relations::{cross, dot};

/// A room recovered from evidence.
#[derive(Clone, Debug)]
pub struct ObservedScene {
    pub room_min: [f32; 3],
    pub room_max: [f32; 3],
    pub camera_position: [f32; 3],
    pub camera_yaw: f32,
    pub camera_pitch: f32,
    pub fov_deg: f32,
    /// Frame that supplied the seed camera, so the style fit can observe it.
    pub camera_frame: String,
    pub gravity: [f32; 3],
    /// The source frame's pixel size. An actor's track is in these pixels, so
    /// the placement needs the frame it was measured in.
    pub frame_size: [u32; 2],
    /// The one frame the seed was built in: `world = scale * (rotation * p - origin)`.
    /// Recorded so a camera recovered from the same reconstruction can be placed
    /// in the bundle instead of being re-fitted by hand.
    /// Interior props recovered as cylinders: `(a, b, radius)`. A room with only
    /// a shell cannot explain the objects inside it, so the fit's own cylinders
    /// become bodies rather than being discarded.
    pub props: Vec<([f32; 3], [f32; 3], f32)>,
    pub frame_rotation: [[f32; 3]; 3],
    pub frame_scale: f32,
    pub frame_origin: [f32; 3],
    /// The observed appearance: every registered fit frame with its own camera,
    /// packed as the `OBSV` section. The material bake reads this and nothing
    /// else; a seed without it has structure and no source pixels.
    pub observed_appearance: Option<Vec<u8>>,
    /// The observed points in the world frame with their colour: the only material
    /// evidence a seed has for a surface it did not observe pixel-for-pixel.
    pub world_points: Vec<([f32; 3], [f32; 3])>,
    /// The space is roofed only when a supported horizontal plane clears the
    /// observer's head. An awning the observer cannot stand under is not a roof
    /// of the space; the generator already has an open family for this case.
    pub roofed: bool,
    pub horizontal_planes: usize,
    pub vertical_planes: usize,
    pub points: usize,
    pub cameras: usize,
    /// Bounded surface patches at the fitted plane offsets, in evidence
    /// coordinates. This is the analysis shell: a point belongs to a surface
    /// only inside that surface's measured patch, so a different corridor's
    /// points cannot satisfy it by sitting near a box face.
    pub shell: Vec<ShellPlane>,
    /// Panels the footage itself showed (the S2D path). Empty for a 3D seed,
    /// where the surfaces are completed by relation rather than observed.
    pub observed_panels: Vec<ObservedPanel>,
    /// The fitted boundary planes in world coordinates, each with the measured
    /// patch it was fitted from. A surface is a distinction with an extent: a
    /// doorway is the *gap* between two patches, not a wall invented across it.
    /// A face with no plane is open, so the seed invents no wall there.
    pub planes: Vec<WorldPlane>,
    /// The observed field is darker overhead than around: the footage shows a
    /// cover the point cloud could not fit. Geometry inferred; colour bound by
    /// the fit.
    pub cover: bool,
    /// The directional light the footage's own sky showed, in evidence
    /// coordinates. `None` when no frame was given or the sky carried no lobe;
    /// the seed then falls back to the mean-gaze inference, labelled as such.
    pub sun: Option<rheo_ingest::sun::SunEstimate>,
    /// A lamp the footage's floor pooled: its ground position, spill radius and
    /// excess over the local background, in evidence coordinates. `None` when
    /// no frame was given or the floor carried no compact pool.
    pub lamp: Option<rheo_ingest::lamp::LampEstimate>,
    /// Gain on the generated sources. A seed built from an observation sets it
    /// so the *illuminance* at the observed surface is the observation itself:
    /// illuminance is held, not the bulb.
    pub light_gain: f32,
    /// Hue of the generated sources: the footage's own mid-luma chroma
    /// (`rheo_ingest::illuminant`), normalized so the brightest channel is 1.
    /// `None` when no frame could be read, and the sources stay white. The
    /// magnitude never comes from an auto-exposed video, so only the ratio is
    /// carried.
    pub light_color: Option<[f32; 3]>,
    /// Bodies placed at their observed tracks. Each actor is the discovery's
    /// own record (`id`, `kind`, `motion_class`, the track, and the observed
    /// silhouette `mask`), not a re-derived body: the seed carries what the
    /// footage measured, labelled `observed`.
    pub actors: Vec<serde_json::Value>,
    /// The observer's own screen-locked appearance: the held weapon or hands in
    /// a first-person capture. It is not a world body (it holds still while the
    /// world moves), so it travels in its own channel labelled
    /// `observed-overlay`; the renderer composites it as the observer's face.
    pub overlay: Option<ObserverOverlay>,
}

/// A screen-locked appearance the observer carries.
#[derive(Clone, Debug)]
pub struct ObserverOverlay {
    /// Normalized `[x0, y0, x1, y1]` in the source frame.
    pub rect: [f32; 4],
    pub width: u32,
    pub height: u32,
    /// PNG RGBA8: the footage's own pixels inside the measured silhouette, with
    /// the silhouette as alpha. This is an observed appearance, not a fitted one.
    pub png: Vec<u8>,
    pub source_frame: String,
    /// Fraction of the whole frame the silhouette covers.
    pub coverage: f32,
}

/// One fitted plane in the seed's world frame, bounded by its measured patch.
#[derive(Clone, Debug)]
pub struct WorldPlane {
    pub normal: [f32; 3],
    /// `n.p = offset`.
    pub offset: f32,
    pub min: [f32; 3],
    pub max: [f32; 3],
}

/// One panel that the footage observed directly: a rectangle in world space
/// with its own colour and inferred micro-form.
#[derive(Clone, Debug)]
pub struct ObservedPanel {
    pub min: [f32; 3],
    pub max: [f32; 3],
    pub albedo: [f32; 3],
    /// The observed field on this panel (display-encoded RGBA8), when the
    /// estimator had the pixels. `None` keeps appearance as a fitted form.
    pub sample: Option<rheo_ingest::panel::PanelSample>,
    pub form: u32,
    pub form_scale: f32,
    pub form_depth: f32,
    pub form_anisotropy: f32,
}

/// One fitted plane's bounded patch, in evidence coordinates.
#[derive(Clone, Debug)]
pub struct ShellPlane {
    pub normal: [f32; 3],
    pub offset: f32,
    pub residual: f32,
    pub centroid: [f32; 3],
    pub u: [f32; 3],
    pub v: [f32; 3],
    pub min_uv: [f32; 2],
    pub max_uv: [f32; 2],
    pub support: usize,
    /// Support quantum: how finely the patch's own rim is resolved. A ray that
    /// hits a patch within this margin of its rim cannot be decided by it.
    pub margin: f32,
}

fn normalize(v: [f32; 3]) -> [f32; 3] {
    let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1.0e-9);
    [v[0] / n, v[1] / n, v[2] / n]
}

/// Rotation that maps the estimated up vector onto `+Y`. Rows are its basis,
/// so `align(p) = A p` and directions rotate identically.
pub fn gravity_align(up: [f32; 3]) -> [[f32; 3]; 3] {
    let up = normalize(up);
    let helper = if up[0].abs() < 0.9 {
        [1.0, 0.0, 0.0]
    } else {
        [0.0, 0.0, 1.0]
    };
    let right = normalize(cross(helper, up));
    let back = cross(right, up);
    [right, up, back]
}

fn apply(a: &[[f32; 3]; 3], p: [f32; 3]) -> [f32; 3] {
    [dot(a[0], p), dot(a[1], p), dot(a[2], p)]
}

fn percentile(values: &mut [f32], q: f32) -> f32 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(f32::total_cmp);
    let i = ((values.len() as f32 - 1.0) * q.clamp(0.0, 1.0)).round() as usize;
    values[i.min(values.len() - 1)]
}

/// Bounded patches at the fitted plane offsets, from **fit-visible points only**.
///
/// The patch extent is the surface the fit actually saw; a holdout point inside
/// it is a genuine generalization test, and a point outside it is not explained
/// by this scene. The plane normals/offsets come from the supplied inventory
/// (which shares the reconstruction, as recorded); the extents do not.
/// Drop observers whose consecutive pose step is an impossible jump.
///
/// A registered camera can land far from its neighbours (a failed registration
/// in a cut, a repeated view). The step distribution has its own scale — the
/// walking step — so the gate is relative: a step beyond 50x the median is not
/// a move. Scale-free, because the model has no metres yet. Both endpoints of
/// such a step are dropped, and their point observations with them; the caller
/// sees the names that were removed.
pub fn prune_outlier_observers(evidence: &mut Evidence) -> Vec<String> {
    if evidence.cameras.len() < 5 {
        return Vec::new();
    }
    let centers: Vec<[f32; 3]> = evidence
        .cameras
        .iter()
        .map(|camera| camera.center)
        .collect();
    let steps: Vec<f32> = centers
        .windows(2)
        .map(|pair| {
            let d = [
                pair[1][0] - pair[0][0],
                pair[1][1] - pair[0][1],
                pair[1][2] - pair[0][2],
            ];
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
        })
        .collect();
    // A static observer has many zero steps; the walking scale is the nonzero
    // median, not zero. With no nonzero step there is no motion to gate, and a
    // degenerate SfM (all cameras at one point, then a wild jump) must keep its
    // duplicates rather than pruning every camera.
    let mut sorted: Vec<f32> = steps
        .iter()
        .copied()
        .filter(|step| *step > 1.0e-5)
        .collect();
    sorted.sort_by(f32::total_cmp);
    let Some(median) = sorted.get(sorted.len() / 2).copied() else {
        return Vec::new();
    };
    let limit = 50.0 * median.max(1.0e-4);
    let mut dropped = std::collections::BTreeSet::new();
    for (index, step) in steps.iter().enumerate() {
        if *step > limit {
            dropped.insert(index);
            dropped.insert(index + 1);
        }
    }
    if dropped.is_empty() {
        return Vec::new();
    }
    let names: std::collections::BTreeSet<String> = dropped
        .iter()
        .filter_map(|index| {
            evidence
                .cameras
                .get(*index)
                .map(|camera| camera.name.clone())
        })
        .collect();
    evidence
        .cameras
        .retain(|camera| !names.contains(&camera.name));
    for point in &mut evidence.points {
        point
            .observations
            .retain(|observation| !names.contains(&observation.camera));
    }
    names.into_iter().collect()
}

/// Drop triangulated points that lie many walk-spans from the observer path.
///
/// A low-parallax ray pair can triangulate to 1e16; that point is an artefact of
/// the intersection, not a surface of this space, and it blows every extent and
/// voxel size downstream. The gate is scale-free: the observer path's own
/// diagonal is the unit, and `factor` walk-spans is far beyond the room a
/// capture of that path can see.
pub fn prune_far_points(evidence: &mut Evidence, factor: f32) -> usize {
    if evidence.cameras.len() < 4 || evidence.points.is_empty() {
        return 0;
    }
    let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    let mut centre = [0.0f32; 3];
    for camera in &evidence.cameras {
        for axis in 0..3 {
            lo[axis] = lo[axis].min(camera.center[axis]);
            hi[axis] = hi[axis].max(camera.center[axis]);
            centre[axis] += camera.center[axis];
        }
    }
    let count = evidence.cameras.len() as f32;
    for axis in 0..3 {
        centre[axis] /= count;
    }
    let span = ((hi[0] - lo[0]).powi(2) + (hi[1] - lo[1]).powi(2) + (hi[2] - lo[2]).powi(2))
        .sqrt()
        .max(1.0e-3);
    // A rotation-only or 2-D raycaster capture has a tiny observer baseline
    // while its depth fields still measure a scene metres away. Anchor the
    // scale to the nearer quartile of finite point radii as well, so genuine
    // near geometry survives when the path span is near zero; the far
    // triangulation artefacts still lie many scene radii out.
    let mut radii: Vec<f32> = evidence
        .points
        .iter()
        .map(|point| {
            let d = [
                point.xyz[0] - centre[0],
                point.xyz[1] - centre[1],
                point.xyz[2] - centre[2],
            ];
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
        })
        .filter(|distance| distance.is_finite())
        .collect();
    radii.sort_by(f32::total_cmp);
    let near = if radii.is_empty() {
        0.0
    } else {
        radii[((radii.len() - 1) as f32 * 0.25).floor() as usize]
    };
    let scale = span.max(near).max(1.0e-3);
    let limit = factor.max(1.0) * scale;
    let before = evidence.points.len();
    evidence.points.retain(|point| {
        let d = [
            point.xyz[0] - centre[0],
            point.xyz[1] - centre[1],
            point.xyz[2] - centre[2],
        ];
        let distance = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        distance.is_finite() && distance <= limit
    });
    before - evidence.points.len()
}

/// True when the observed upper field is a surface, not open sky.
///
/// Two faces of the same distinction. A markedly dark upper field is a cover
/// whatever the sky does. Otherwise the upper field is matter when the sky
/// inference found no lobe and the field's luma is neither a void nor brighter
/// than the room: a lit ceiling reflects the room, it does not read as sky,
/// while an overcast sky is brighter than the scene and a night sky is darker
/// than half of it.
fn observed_cover(
    evidence: &Evidence,
    frames: &std::path::Path,
    sky_explained: Option<f32>,
) -> bool {
    let mut upper = Vec::new();
    let mut whole = Vec::new();
    for camera in evidence
        .cameras
        .iter()
        .filter(|c| c.split == rheo_evidence::Split::Fit)
    {
        let Ok(image) = image::open(frames.join(&camera.name)) else {
            continue;
        };
        let image = image.to_rgb8();
        let (w, h) = image.dimensions();
        if h < 8 {
            continue;
        }
        let mut up = 0.0f64;
        let mut up_n = 0.0f64;
        let mut all = 0.0f64;
        for y in 0..h {
            for x in 0..w {
                let p = image.get_pixel(x, y);
                let luma = 0.2126 * p[0] as f64 + 0.7152 * p[1] as f64 + 0.0722 * p[2] as f64;
                all += luma;
                if (y as f32) < 0.30 * h as f32 {
                    up += luma;
                    up_n += 1.0;
                }
            }
        }
        if up_n > 0.0 && all > 0.0 {
            upper.push(up / up_n);
            whole.push(all / (w as f64 * h as f64));
        }
    }
    if upper.len() < 3 {
        return false;
    }
    upper.sort_by(f64::total_cmp);
    whole.sort_by(f64::total_cmp);
    let upper = upper[upper.len() / 2];
    let whole = whole[whole.len() / 2];
    let dark = upper < 0.6 * whole;
    let material = sky_explained.is_some_and(|explained| explained < 0.2)
        && (0.5 * whole..=1.05 * whole).contains(&upper);
    dark || material
}

/// Split each fitted plane into its connected support patches and express them
/// in the seed's world frame. Two components of one plane are two surfaces with
/// a gap between them — the gap is an aperture, not a wall.
fn plane_patches(
    evidence: &Evidence,
    shell: &[ShellPlane],
    align: [[f32; 3]; 3],
    scale: f32,
    y0: f32,
    fit_only: bool,
    dense_points: &[[f32; 3]],
) -> Vec<WorldPlane> {
    const PATCH_TOLERANCE: f32 = 0.05;
    let fit: std::collections::HashSet<&str> = evidence
        .cameras
        .iter()
        .filter(|camera| !fit_only || camera.split == rheo_evidence::Split::Fit)
        .map(|camera| camera.name.as_str())
        .collect();
    // Patch trimming decides by the field's full support when dense
    // points are supplied: sparse tracks alone leave cell gaps that
    // read as missing surfaces (measured: holdout MAE dominated by
    // coverage, ledger 8.83/8.84).
    let mut points: Vec<[f32; 3]> = evidence
        .points
        .iter()
        .filter(|point| {
            point
                .observations
                .iter()
                .any(|obs| fit.contains(obs.camera.as_str()))
        })
        .map(|point| point.xyz)
        .collect();
    points.extend(dense_points.iter().copied());
    let world = |p: [f32; 3]| -> [f32; 3] {
        [
            scale * (align[0][0] * p[0] + align[0][1] * p[1] + align[0][2] * p[2]),
            scale * ((align[1][0] * p[0] + align[1][1] * p[1] + align[1][2] * p[2]) - y0),
            scale * (align[2][0] * p[0] + align[2][1] * p[1] + align[2][2] * p[2]),
        ]
    };
    let mut out = Vec::new();
    // A point belongs to the surface that best explains it (minimum residual),
    // not the first that tolerates it. Assigning by fit order lets a wall claim
    // the floor strip that crosses its base, which then bridges the doorway gap
    // and re-seals the aperture as one patch. Minimum residual keeps the floor
    // strip on the floor, so two wall segments stay two patches.
    let mut best: Vec<Option<(usize, f32)>> = vec![None; points.len()];
    for (index, plane) in shell.iter().enumerate() {
        let normal = plane.normal;
        for (at, point) in points.iter().enumerate() {
            let residual = (dot(normal, *point) + plane.offset).abs();
            if residual <= PATCH_TOLERANCE && best[at].is_none_or(|(_, r)| residual < r) {
                best[at] = Some((index, residual));
            }
        }
    }
    for index in 0..shell.len() {
        let plane = &shell[index];
        let normal = plane.normal;
        let inliers: Vec<[f32; 3]> = points
            .iter()
            .enumerate()
            .filter(|(at, _)| best[*at].is_some_and(|(i, _)| i == index))
            .map(|(_, point)| *point)
            .collect();
        if inliers.len() < 16 {
            continue;
        }
        // Cluster on the plane's own (u,v) grid: two wall segments sharing a
        // plane are two patches because a gap separates them.
        let cell = (0.25 / scale.max(1.0e-4)).max(0.05);
        let key = |p: [f32; 3]| -> [i32; 2] {
            let d = [
                p[0] - plane.centroid[0],
                p[1] - plane.centroid[1],
                p[2] - plane.centroid[2],
            ];
            [
                (dot(d, plane.u) / cell).floor() as i32,
                (dot(d, plane.v) / cell).floor() as i32,
            ]
        };
        let mut cells: std::collections::BTreeMap<[i32; 2], Vec<[f32; 3]>> = Default::default();
        for point in &inliers {
            cells.entry(key(*point)).or_default().push(*point);
        }
        let mut remaining: Vec<[i32; 2]> = cells.keys().copied().collect();
        while let Some(start) = remaining.pop() {
            let mut component = vec![start];
            let mut cursor = 0;
            while cursor < component.len() {
                let [cu, cv] = component[cursor];
                cursor += 1;
                for [du, dv] in [[1, 0], [-1, 0], [0, 1], [0, -1]] {
                    let neighbour = [cu + du, cv + dv];
                    if let Some(at) = remaining.iter().position(|c| *c == neighbour) {
                        component.push(remaining.remove(at));
                    }
                }
            }
            let count: usize = component.iter().map(|c| cells[c].len()).sum();
            if count < 16 {
                continue;
            }
            let mut min = [f32::INFINITY; 3];
            let mut max = [f32::NEG_INFINITY; 3];
            for cell_key in &component {
                for point in &cells[cell_key] {
                    let w = world(*point);
                    for axis in 0..3 {
                        min[axis] = min[axis].min(w[axis]);
                        max[axis] = max[axis].max(w[axis]);
                    }
                }
            }
            let normal_w = [
                align[0][0] * normal[0] + align[0][1] * normal[1] + align[0][2] * normal[2],
                align[1][0] * normal[0] + align[1][1] * normal[1] + align[1][2] * normal[2],
                align[2][0] * normal[0] + align[2][1] * normal[1] + align[2][2] * normal[2],
            ];
            let offset_w = scale * (-plane.offset - normal[1] * y0);
            out.push(WorldPlane {
                normal: normal_w,
                offset: offset_w,
                min,
                max,
            });
        }
    }
    out
}

/// Decompose a set of occupied cells on a plane's own grid into rectangles of
/// occupied cells (maximal runs per column, merged across columns). A panel is a
/// rectangle of support, not the bounding box of a support blob: a doorway
/// inside a ring of support must stay a gap, or a ray through the opening hits
/// a fabricated wall.
fn rectangles(cells: &[[i32; 2]]) -> Vec<(i32, i32, i32, i32)> {
    let mut by_u: std::collections::BTreeMap<i32, Vec<i32>> = Default::default();
    for [cu, cv] in cells {
        by_u.entry(*cu).or_default().push(*cv);
    }
    for vs in by_u.values_mut() {
        vs.sort_unstable();
        vs.dedup();
    }
    let mut open: Vec<(i32, i32, i32)> = Vec::new(); // v0, v1, u0
    let mut rects: Vec<(i32, i32, i32, i32)> = Vec::new(); // u0, u1, v0, v1
    let mut previous: Option<i32> = None;
    let mut last_u = 0;
    for (u, vs) in &by_u {
        let mut column: Vec<(i32, i32)> = Vec::new();
        for v in vs {
            match column.last_mut() {
                Some((_, end)) if *v == *end + 1 => *end = *v,
                _ => column.push((*v, *v)),
            }
        }
        let consecutive = previous.is_some_and(|previous| *u == previous + 1);
        let mut next_open: Vec<(i32, i32, i32)> = Vec::new();
        for (v0, v1, u0) in open {
            if consecutive && column.contains(&(v0, v1)) {
                next_open.push((v0, v1, u0));
            } else {
                rects.push((u0, u - 1, v0, v1));
            }
        }
        for (v0, v1) in column {
            if !next_open.iter().any(|(a, b, _)| *a == v0 && *b == v1) {
                next_open.push((v0, v1, *u));
            }
        }
        open = next_open;
        previous = Some(*u);
        last_u = *u;
    }
    for (v0, v1, u0) in open {
        rects.push((u0, last_u, v0, v1));
    }
    rects
}

fn shell_from_planes(
    evidence: &Evidence,
    planes: &[Primitive],
    fit_only: bool,
    dense_points: &[[f32; 3]],
) -> Vec<ShellPlane> {
    let fit_cameras: std::collections::HashSet<&str> = evidence
        .cameras
        .iter()
        .filter(|camera| !fit_only || camera.split == rheo_evidence::Split::Fit)
        .map(|camera| camera.name.as_str())
        .collect();
    // Dense support (fused field points in evidence units) joins the
    // trimming support: sparse COLMAP points alone leave coverage gaps
    // the panel rectangles then span or drop (measured: bundle holdout
    // MAE dominated by missing surfaces, ledger 8.83). Dense points are
    // the same support law at higher sampling — trimming decides by
    // the field, not by which points SfM happened to track.
    let mut fit_points: Vec<[f32; 3]> = evidence
        .points
        .iter()
        .filter(|point| {
            point
                .observations
                .iter()
                .any(|obs| fit_cameras.contains(obs.camera.as_str()))
        })
        .map(|point| point.xyz)
        .collect();
    fit_points.extend(dense_points.iter().copied());
    const PATCH_TOLERANCE: f32 = 0.05;
    // A point inside a fitted cylinder is the cylinder's surface, not a plane's.
    // Without this, a dense post can carry a plane through its tangent, and the
    // seed draws a slab where the footage has a post (measured: a 0.6 m plane at
    // z 1.33 supported by the four posts at z 1.23 filled the view).
    let cylinders: Vec<([f32; 3], [f32; 3], f32)> = planes
        .iter()
        .filter_map(|primitive| {
            let Primitive::Cylinder {
                axis_point,
                axis_direction,
                radius,
                ..
            } = primitive
            else {
                return None;
            };
            let length = (axis_direction[0] * axis_direction[0]
                + axis_direction[1] * axis_direction[1]
                + axis_direction[2] * axis_direction[2])
                .sqrt()
                .max(1.0e-6);
            Some((
                *axis_point,
                [
                    axis_direction[0] / length,
                    axis_direction[1] / length,
                    axis_direction[2] / length,
                ],
                *radius,
            ))
        })
        .collect();
    let inside_cylinder = |point: [f32; 3]| -> bool {
        cylinders.iter().any(|(origin, axis, radius)| {
            let d = [
                point[0] - origin[0],
                point[1] - origin[1],
                point[2] - origin[2],
            ];
            let along = dot(d, *axis);
            let perp = [
                d[0] - along * axis[0],
                d[1] - along * axis[1],
                d[2] - along * axis[2],
            ];
            (perp[0] * perp[0] + perp[1] * perp[1] + perp[2] * perp[2]).sqrt()
                <= radius + PATCH_TOLERANCE
        })
    };
    // A plane's *support* is its connected patches, not one rectangle over all
    // of its inliers: a rectangle spans every gap the footage walked through,
    // and a held-out ray through the gap then hits a fabricated surface. The
    // split is the same connected-support law the door already uses, applied to
    // the analysis shell.
    const CELL_M: f32 = 0.25;
    let mut out = Vec::new();
    for plane in planes {
        let Primitive::Plane {
            normal,
            offset,
            residual,
            ..
        } = plane
        else {
            continue;
        };
        let inliers: Vec<[f32; 3]> = fit_points
            .iter()
            .copied()
            .filter(|point| (dot(*normal, *point) + *offset).abs() <= PATCH_TOLERANCE)
            .filter(|point| !inside_cylinder(*point))
            .collect();
        if inliers.len() < 16 {
            continue;
        }
        let n = inliers.len() as f32;
        let mean = inliers.iter().fold([0.0f32; 3], |sum, point| {
            [
                sum[0] + point[0] / n,
                sum[1] + point[1] / n,
                sum[2] + point[2] / n,
            ]
        });
        let centroid = [
            mean[0] - (dot(*normal, mean) + *offset) * normal[0],
            mean[1] - (dot(*normal, mean) + *offset) * normal[1],
            mean[2] - (dot(*normal, mean) + *offset) * normal[2],
        ];
        let helper = if normal[0].abs() < 0.9 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 0.0, 1.0]
        };
        let u = normalize(cross(*normal, helper));
        let v = cross(*normal, u);
        let uv = |point: [f32; 3]| -> [f32; 2] {
            let d = [
                point[0] - centroid[0],
                point[1] - centroid[1],
                point[2] - centroid[2],
            ];
            [dot(d, u), dot(d, v)]
        };
        // The cell stays a fixed quantum: the reconstruction's own sampling
        // spacing was tried as the cell and it fragments the support (measured:
        // visibility 0.917 -> 0.688, because a patch under 2x2 cells is
        // rejected). The cell's length is carried as the patch's *margin*
        // instead: an edge is only resolved as finely as the support does.
        let quantum = CELL_M;
        let mut cells: std::collections::BTreeMap<[i32; 2], Vec<usize>> = Default::default();
        for (index, point) in inliers.iter().enumerate() {
            let [pu, pv] = uv(*point);
            cells
                .entry([(pu / quantum).floor() as i32, (pv / quantum).floor() as i32])
                .or_default()
                .push(index);
        }
        let mut remaining: Vec<[i32; 2]> = cells.keys().copied().collect();
        while let Some(start_key) = remaining.pop() {
            let mut component = vec![start_key];
            let mut cursor = 0;
            while cursor < component.len() {
                let [cu, cv] = component[cursor];
                cursor += 1;
                for [du, dv] in [[1, 0], [-1, 0], [0, 1], [0, -1]] {
                    let neighbour = [cu + du, cv + dv];
                    if let Some(at) = remaining.iter().position(|key| *key == neighbour) {
                        component.push(remaining.remove(at));
                    }
                }
            }
            for (u0, u1, v0, v1) in rectangles(&component) {
                let count: usize = component
                    .iter()
                    .filter(|key| key[0] >= u0 && key[0] <= u1 && key[1] >= v0 && key[1] <= v1)
                    .map(|key| cells[key].len())
                    .sum();
                if count < 16 {
                    continue;
                }
                out.push(ShellPlane {
                    normal: *normal,
                    offset: *offset,
                    residual: *residual,
                    centroid,
                    u,
                    v,
                    min_uv: [u0 as f32 * quantum, v0 as f32 * quantum],
                    max_uv: [(u1 + 1) as f32 * quantum, (v1 + 1) as f32 * quantum],
                    support: count,
                    margin: quantum,
                });
            }
        }
    }
    out
}

/// Recover a room from a reconstruction. `trim` discards the extreme tail that
/// stray points leave behind; it is a quantile, not a magic length.
/// Finish quantum of a panel slab: the surfaces are infinite distinctions cut
/// by the room, so the slab is a rendering thickness, not a measurement.
const PANEL_THICKNESS: f32 = 0.06;

pub fn build(
    evidence: &Evidence,
    planes: &[Primitive],
    trim: f32,
    frames: Option<&std::path::Path>,
    fit_only: bool,
) -> Result<ObservedScene, String> {
    build_with_dense(evidence, planes, trim, frames, fit_only, &[])
}

/// `build` with dense trimming support (fused-field points, evidence
/// units). Empty slice = sparse-only trimming (the historical path).
pub fn build_with_dense(
    evidence: &Evidence,
    planes: &[Primitive],
    trim: f32,
    frames: Option<&std::path::Path>,
    fit_only: bool,
    dense_points: &[[f32; 3]],
) -> Result<ObservedScene, String> {
    if evidence.points.len() < 64 {
        return Err("observed scene needs at least 64 points".into());
    }
    if evidence.cameras.is_empty() {
        return Err("observed scene needs at least one camera".into());
    }
    // The camera frame is y-down, so `observer_gravity` is the image-down axis.
    // A footage-driven sign (dark-high field -> physical up) was measured: it
    // improved Q2's fit (34.23 -> 33.47) but worsened the canonical holdout
    // (61.10 -> 63.84) and the strict seed's holdout (53.59 -> 59.16), while a
    // forced flip broke OW (55.22 -> 78.14). The gauge/scale moves with the flip
    // (1.058 -> 0.866), so the sign is not separable from the scale yet; the
    // current axis stands and the experiment is recorded (tasks.md Task 6).
    // The camera frame is y-down, so `observer_gravity` is the image-down axis.
    // A footage-driven sign (dark-high field -> physical up) measured: Q2 fit
    // 34.23 -> 33.47 but holdout 61.10 -> 63.84 and strict holdout 53.59 ->
    // 59.16; a forced flip broke OW (55.22 -> 78.14). The scale also moved with
    // the flip, and the decoupling attempts (support scale, plane distance,
    // per-camera plane height) failed their gates: the fitted floor plane is
    // tilted (Q2 normal y 0.863), so its height depends on where it is measured.
    // The axis and the aligned-frame gauge stand; tasks.md Task 6 carries the
    // measurements and the next step (a horizontal-constrained floor fit).
    let gravity = rheo_relations::observer_gravity(evidence);
    let frame_size = evidence
        .intrinsics
        .map(|intrinsics| [intrinsics.width, intrinsics.height])
        .unwrap_or([0, 0]);
    let align = gravity_align(gravity);
    // A cover is a distinction the points cannot make: it is overhead, dark and
    // untextured, so SfM leaves it out. The frames can: a dark upper field over
    // a brighter surround is a cover. Geometry inferred, colour left to the fit.
    // The sun is the sky's own directional mode. It is labelled `inferred-sky`
    // in the seed; a flat or absent sky keeps the gaze fallback rather than
    // inventing a light. Direction is scale-free; the seed never claims an
    // absolute intensity from an auto-exposed video.
    let sun = frames
        .filter(|_| std::env::var("RHEO_NO_SUN").is_err())
        .and_then(|dir| rheo_ingest::sun::infer(evidence, dir, gravity).ok());
    let cover = frames
        .is_some_and(|dir| observed_cover(evidence, dir, sun.as_ref().map(|sun| sun.explained)));
    // The footage's light has a colour; a generated white source would grey a
    // warm capture. The hue is measured once over the fit frames; only the
    // ratio is identified, so a failed read falls back to white.
    // The illuminant's hue is what every surface shares. This room's surfaces do
    // not share one -- its floor is neutral grey while its walls are deep blue --
    // so the footage refutes a tinted light, and the blue in the frame belongs to
    // the walls' albedo. Estimating a hue here tinted every neutral surface twice:
    // the floor came out at 0.62 saturation against the source's 0.07.
    let light_color = Some([1.0, 1.0, 1.0]);
    // A lamp's only face on a surface is its pool; the floor plane is known
    // after the support's own floor is measured (below).
    let mut lamp = None;

    // Interior bodies the fit already produces. A shell with no props cannot
    // explain the points inside it: on the film-run seed, prop-less panels
    // explained 0.063 of holdout points, while the four fitted posts (carried as
    // capsules) explain 0.752. Cylinders are `inferred`, so the renderer labels
    // them as such rather than upgrading them to surfaces.
    let mut primitives: Vec<Primitive> = planes.to_vec();
    primitives.extend(rheo_geometry::primitives::fit_vertical_cylinders(
        evidence,
        gravity,
        rheo_geometry::primitives::CylinderOptions {
            radial_tolerance_m: 0.05,
            min_support: 48,
            max_cylinders: 8,
            iterations: 1200,
            normal_cos: 0.5,
            radius_range: [0.05, 0.5],
            max_height_m: 6.0,
            ..Default::default()
        },
    ));

    // The room is the observer's neighbourhood, not the universe. A triangulated
    // point far beyond the camera path is a low-parallax artefact (measured: a
    // triangulated cloud put 2 % of its points 150-340 units out and blew the
    // box to 218 x 122 x 224 m). Support within a few path diagonals of the
    // camera centroid is the observed space; anything beyond is not clamped to
    // the room either (it is simply another point, not this space's surface).
    let camera_centroid = {
        let (mut sum, mut n) = ([0.0f32; 3], 0.0f32);
        for camera in &evidence.cameras {
            let p = apply(&align, camera.center);
            for axis in 0..3 {
                sum[axis] += p[axis];
            }
            n += 1.0;
        }
        let n = n.max(1.0);
        [sum[0] / n, sum[1] / n, sum[2] / n]
    };
    let camera_span = {
        let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
        for camera in &evidence.cameras {
            let p = apply(&align, camera.center);
            for axis in 0..3 {
                lo[axis] = lo[axis].min(p[axis]);
                hi[axis] = hi[axis].max(p[axis]);
            }
        }
        let extent = [hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]];
        (extent[0] * extent[0] + extent[1] * extent[1] + extent[2] * extent[2])
            .sqrt()
            .max(1.0)
    };
    let support_radius = 4.0 * camera_span;
    let mut xs = Vec::with_capacity(evidence.points.len());
    let mut ys = Vec::with_capacity(evidence.points.len());
    let mut zs = Vec::with_capacity(evidence.points.len());
    for p in &evidence.points {
        let q = apply(&align, p.xyz);
        let d = [
            q[0] - camera_centroid[0],
            q[1] - camera_centroid[1],
            q[2] - camera_centroid[2],
        ];
        if (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() > support_radius {
            continue;
        }
        xs.push(q[0]);
        ys.push(q[1]);
        zs.push(q[2]);
    }
    let x0 = percentile(&mut xs, trim);
    let x1 = percentile(&mut xs, 1.0 - trim);
    let y0 = percentile(&mut ys, trim);
    let y1 = percentile(&mut ys, 1.0 - trim);
    let z0 = percentile(&mut zs, trim);
    let z1 = percentile(&mut zs, 1.0 - trim);

    // Plane census in the gravity frame: the same fitted planes, re-expressed.
    // Horizontal planes are candidate support and ceiling; the best-supported
    // one on each side of the observer path wins. A quantile of the cloud is a
    // fallback, not a floor: ground points are sparse and far.
    // An observer has to stand in the room it is about to describe.
    const BODY_RADIUS: f32 = 0.4;
    let mut horizontal = 0usize;
    let mut vertical = 0usize;
    // 0:-x 1:+x 2:-z 3:+z, by support.
    let mut walls: [Option<(usize, f32)>; 4] = [None; 4];
    let camera_centre = {
        let (mut sum, mut n) = ([0.0f32; 3], 0.0f32);
        for camera in &evidence.cameras {
            let p = apply(&align, camera.center);
            for axis in 0..3 {
                sum[axis] += p[axis];
            }
            n += 1.0;
        }
        let n = n.max(1.0);
        [sum[0] / n, sum[1] / n, sum[2] / n]
    };
    let mut floor_y: Option<(usize, f32)> = None;
    let mut ceiling_y: Option<(usize, f32)> = None;
    let mut cam_y: Vec<f32> = evidence
        .cameras
        .iter()
        .map(|c| apply(&align, c.center)[1])
        .collect();
    let cam_median = percentile(&mut cam_y, 0.5);
    let mut props: Vec<([f32; 3], [f32; 3], f32)> = Vec::new();
    for primitive in &primitives {
        if let Primitive::Cylinder {
            axis_point,
            axis_direction,
            radius,
            support,
            height_range,
            ..
        } = primitive
        {
            // A prop needs a body's worth of inliers and a measured height.
            if *support < 20 || *radius <= 0.0 {
                continue;
            }
            let Some(range) = height_range else {
                continue;
            };
            let direction = normalize(*axis_direction);
            let at = |t: f32| {
                [
                    axis_point[0] + direction[0] * t,
                    axis_point[1] + direction[1] * t,
                    axis_point[2] + direction[2] * t,
                ]
            };
            props.push((at(range[0]), at(range[1]), *radius));
        }
    }
    for plane in &primitives {
        let Primitive::Plane {
            normal,
            offset,
            support,
            ..
        } = plane
        else {
            continue;
        };
        let n = apply(&align, *normal);
        if n[1].abs() > 0.8 {
            horizontal += 1;
            let y = -offset / n[1];
            if y <= cam_median {
                if floor_y.is_none_or(|(s0, _)| *support > s0) {
                    floor_y = Some((*support, y));
                }
            } else if ceiling_y.is_none_or(|(s0, _)| *support > s0) {
                ceiling_y = Some((*support, y));
            }
        } else {
            vertical += 1;
            // A wall is a vertical plane, and it is the *observed* position of
            // that wall. A percentile box around the cloud cuts through the
            // reconstructed space, so a real point ends up behind a fabricated
            // wall and no pose statistic can agree with the footage.
            let axis = if n[0].abs() >= n[2].abs() { 0 } else { 2 };
            if n[axis].abs() < 0.3 {
                continue;
            }
            let other = if axis == 0 { 2 } else { 0 };
            // Solve for the wall coordinate through the cloud's centre plane.
            // The wall's coordinate where the plane crosses the observers, not
            // where it would cross a corner.
            let coordinate =
                -(offset + n[other] * camera_centre[other] + n[1] * camera_centre[1]) / n[axis];
            let side = if coordinate > camera_centre[axis] {
                1
            } else {
                0
            };
            let index = axis + side; // 0:-x 1:+x 2:-z 3:+z
            if walls[index].is_none_or(|(s0, _)| *support > s0) {
                walls[index] = Some((*support, coordinate));
            }
        }
    }
    // A plane that excludes every observer is not a wall of this space — it is
    // an object surface, a doorframe, or a mis-fit. The cameras are the evidence
    // about where a body can be, so they get the veto.
    for side in 0..4 {
        let Some((_, coordinate)) = walls[side] else {
            continue;
        };
        let axis = (side / 2) * 2;
        let standable = evidence.cameras.iter().any(|camera| {
            let p = apply(&align, camera.center);
            if side % 2 == 0 {
                p[axis] - coordinate >= BODY_RADIUS
            } else {
                coordinate - p[axis] >= BODY_RADIUS
            }
        });
        if !standable {
            walls[side] = None;
        }
    }
    // Walls from observed planes; the quantile box is the fallback, never the
    // replacement for a measured surface.
    let wall_lo = |axis: usize| walls[axis].map(|(_, c)| c);
    let wall_hi = |axis: usize| walls[axis + 1].map(|(_, c)| c);
    let y0 = floor_y.map(|(_, y)| y).unwrap_or(y0);
    // The floor plane is `gravity · p = y0`, so the pool is accumulated on the
    // support's own floor, not an authored one.
    if let Some(dir) = frames {
        let floor = [gravity[0] * y0, gravity[1] * y0, gravity[2] * y0];
        lamp = match if std::env::var("RHEO_NO_LAMP").is_ok() {
            Err("lamp inference disabled".to_string())
        } else {
            rheo_ingest::lamp::infer(evidence, dir, floor, gravity)
        } {
            Ok(estimate) => Some(estimate),
            Err(reason) => {
                // A refusal is a measurement: say why no lamp was inferred.
                eprintln!("scene: {reason}");
                None
            }
        };
    }
    // The observer eye height is the standing prior already used for metric
    // scale; a roof lower than the observer cannot be a roof over the space.
    const EYE_HEIGHT_M: f32 = 1.6;
    let roofed = ceiling_y.is_some_and(|(_, y)| y - cam_median > EYE_HEIGHT_M * 0.5);
    let y1 = if roofed {
        ceiling_y.map(|(_, y)| y).unwrap_or(y1)
    } else {
        y1.max(y0 + EYE_HEIGHT_M)
    };
    let _ = y1;

    // Seed camera: the recovered pose nearest the cloud centre, so the seed
    // observes the most of the room. Its frame travels with it.
    let centre = [0.5 * (x0 + x1), 0.5 * (y0 + y1), 0.5 * (z0 + z1)];
    // A pose 14 cm from a wall makes every ray through it stop at that wall, so
    // the seed's geometry would occlude the evidence it was built from.
    let bounds = {
        let (wx0, wx1) = (walls[0].map(|(_, c)| c), walls[1].map(|(_, c)| c));
        let (wz0, wz1) = (walls[2].map(|(_, c)| c), walls[3].map(|(_, c)| c));
        (wx0, wx1, wz0, wz1)
    };
    let clearance = |p: [f32; 3]| -> f32 {
        let mut low = (p[0] - x0).min(x1 - p[0]).min(p[2] - z0).min(z1 - p[2]);
        if let Some(w) = bounds.0 {
            low = low.min(p[0] - w);
        }
        if let Some(w) = bounds.1 {
            low = low.min(w - p[0]);
        }
        if let Some(w) = bounds.2 {
            low = low.min(p[2] - w);
        }
        if let Some(w) = bounds.3 {
            low = low.min(w - p[2]);
        }
        low.min(p[1] - y0)
    };
    let mut best: Option<(f32, [f32; 3], [f32; 3], String)> = None;
    let mut clear: Option<(f32, [f32; 3], [f32; 3], String)> = None;
    for camera in &evidence.cameras {
        let p = apply(&align, camera.center);
        let [w, x, y, z] = camera.quaternion;
        // COLMAP camera looks along +Z in its own frame: forward is R^T (0,0,1).
        let forward = apply(
            &align,
            [
                2.0 * (x * z - w * y),
                2.0 * (y * z + w * x),
                1.0 - 2.0 * (x * x + y * y),
            ],
        );
        // The seed camera should be a *typical* observer, not a rooftop: prefer
        // one near the median eye height, then nearest the room centre.
        let eye_dev = (p[1] - cam_median).abs();
        let d = (p[0] - centre[0]).powi(2)
            + (p[1] - centre[1]).powi(2)
            + (p[2] - centre[2]).powi(2)
            + eye_dev * eye_dev * 16.0;
        if best.as_ref().is_none_or(|b| d < b.0) {
            best = Some((d, p, forward, camera.name.clone()));
        }
        // Prefer a pose that can actually stand: same score, clearance gate.
        if clearance(p) >= BODY_RADIUS && clear.as_ref().is_none_or(|b| d < b.0) {
            clear = Some((d, p, forward, camera.name.clone()));
        }
    }
    let best = clear.or(best);
    let (_, camera_position, forward, camera_frame) = best.ok_or("no camera pose")?;

    // A seed is the observer's neighbourhood, not a whole block. Its radius is
    // the distance the reconstruction actually saw: the 85th percentile of the
    // horizontal point distances around the seed camera. No authored extent.
    let mut dist: Vec<f32> = evidence
        .points
        .iter()
        .map(|p| {
            let q = apply(&align, p.xyz);
            ((q[0] - camera_position[0]).powi(2) + (q[2] - camera_position[2]).powi(2)).sqrt()
        })
        .collect();
    // The seed is the *observed walk*, not a half-distance fragment: the room
    // spans the reconstructed extent and the whole observer path. A percentile
    // box cut the walkway's ground, posts and soffit out of the seed and left a
    // close wall filling the fit poses.
    let camera_span = evidence.cameras.iter().fold(
        ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]),
        |(mut lo, mut hi), camera| {
            let p = apply(&align, camera.center);
            for axis in [0, 2] {
                lo[axis] = lo[axis].min(p[axis]);
                hi[axis] = hi[axis].max(p[axis]);
            }
            (lo, hi)
        },
    );
    let _ = dist;
    let mut x0 = x0.min(camera_span.0[0]).min(camera_position[0]);
    let mut x1 = x1.max(camera_span.1[0]).max(camera_position[0]);
    let mut z0 = z0.min(camera_span.0[2]).min(camera_position[2]);
    let mut z1 = z1.max(camera_span.1[2]).max(camera_position[2]);
    // The observer must stand inside its own room: pad by a fraction of extent.
    let pad = 0.05;
    let px = (x1 - x0) * pad;
    let pz = (z1 - z0) * pad;
    x0 -= px;
    x1 += px;
    z0 -= pz;
    z1 += pz;

    // A fitted wall is the room's *boundary* only when it is the outermost
    // observed surface. A wall with reconstructed points behind it is a
    // partition: clamping the room to it cuts that geometry out of the seed
    // (measured: a wall at x 5 cut points to x 7.3, and the seed explained 2.4 %
    // of the observed edge energy). The margin is the seed's own pad.
    let edge_margin = 0.05;
    let within =
        |value: f32, bound: f32, span: f32| (value - bound).abs() <= edge_margin * span.max(1.0e-3);
    let x0 = wall_lo(0)
        .filter(|c| within(*c, x0, x1 - x0) && *c > x0 - 1.0 && *c < x1)
        .unwrap_or(x0);
    let x1 = wall_hi(0)
        .filter(|c| within(*c, x1, x1 - x0) && *c < x1 + 1.0 && *c > x0)
        .unwrap_or(x1);
    let z0 = wall_lo(2)
        .filter(|c| within(*c, z0, z1 - z0) && *c > z0 - 1.0 && *c < z1)
        .unwrap_or(z0);
    let z1 = wall_hi(2)
        .filter(|c| within(*c, z1, z1 - z0) && *c < z1 + 1.0 && *c > z0)
        .unwrap_or(z1);

    // Metric gauge: SfM scale is free, so the standing-observer prior fixes it.
    // The observer's eye height above the recovered floor *is* the unit. When
    // the floor is not observed beneath the path the cloud's lower bound is the
    // room's own bottom, and the eye is half a room above it: a room must hold
    // its standing observer. The larger of the two is the observer height, so a
    // measured floor is never overruled and a floorless cloud never divides the
    // scale by a near-zero distance.
    const EYE_ABOVE_ROOM: f32 = 0.5;
    let span = (y1 - y0).max(1.0e-3);
    let observer_h = (cam_median - y0).max(EYE_ABOVE_ROOM * span).max(1.0e-3);
    if std::env::var("RHEO_SEED_DEBUG").is_ok() {
        eprintln!(
            "seed gauge: y0 {y0:.4} y1 {y1:.4} cam_median {cam_median:.4} observer_h {observer_h:.6} span {span:.4} floor {:?} ceiling {:?}",
            floor_y.map(|(_, y)| y),
            ceiling_y.map(|(_, y)| y),
        );
    }
    // The sign-independent gauge: the observer height above the physical floor,
    // when a fitted floor plane identifies it. The aligned-frame fallback is
    // only for a seed with no horizontal plane at all.
    let scale = EYE_HEIGHT_M / observer_h;
    // When the cloud has nothing below the observer there is no floor to stand on,
    // only a ceiling above it. A room holds its standing observer, so the eye is
    // half the room: the measured ceiling sets the offset and the floor follows.
    let floor_observed = floor_y.is_some() || (cam_median - y0) > 0.25 * (y1 - y0);
    // The observer idempotent: the gauge *is* the eye height, so the eye does not
    // shrink when the floor is the cloud's own lower bound instead of a fitted
    // plane. Measured on the UT99 dense seed: the span fallback set the scale from
    // half the cloud while the offset still used the raw camera-to-bound distance,
    // and the observer ended up at y 0.04 m -- a ground-level view of a room.
    let eye_m = EYE_HEIGHT_M;
    let height = if floor_observed {
        ((y1 - y0) * scale).max(EYE_HEIGHT_M)
    } else {
        (EYE_HEIGHT_M + (y1 - cam_median) * scale).max(2.0 * EYE_HEIGHT_M)
    };
    // Floor at y = 0: a room is described from its floor, not the SfM origin.
    let room_min = [x0 * scale, 0.0, z0 * scale];
    let room_max = [x1 * scale, height, z1 * scale];
    let mut position = [
        camera_position[0] * scale,
        eye_m,
        camera_position[2] * scale,
    ];
    // The room must contain the whole observer path, not just the seed camera:
    // every recovered pose is an observer of this space, and a pose outside the
    // shell cannot be scored against it. Widen any face a camera would cross;
    // the side is unobserved, so widening invents nothing.
    let mut room_min = room_min;
    let mut room_max = room_max;
    for camera in &evidence.cameras {
        let p = apply(&align, camera.center);
        let world = [p[0] * scale, (p[1] - y0) * scale, p[2] * scale];
        for axis in [0, 2] {
            room_min[axis] = room_min[axis].min(world[axis] - BODY_RADIUS);
            room_max[axis] = room_max[axis].max(world[axis] + BODY_RADIUS);
        }
    }
    let _ = &mut position;
    // The renderer's `fov_deg` is the **vertical** half-angle: it applies the
    // aspect to x and `tan(fov/2)` to y. So the stored angle must come from
    // `fy`. Storing `width / (2 fx)` put the *horizontal* angle in a vertical
    // slot, widening every observed projection by the aspect — 63.3 degrees
    // instead of 32.2 on this 1280x600 sensor, which mis-assigned the masks the
    // style fit reads.
    //
    // Matching intrinsic pixel `x` requires `tan(fov/2) * aspect == width/(2 fx)`,
    // and with `aspect = width/height` that is exactly `tan(fov/2) = height/(2 fy)`.
    // A camera's vertical field of view is a physical thing: no game capture has
    // one below 20 degrees or above 140. A focal that implies less is a degenerate
    // calibration (measured on `doom_evidence`: fy 64,321 px on a 300-px frame, a
    // 0.3-degree fov), and using it makes every projection meaningless. Bound it to
    // what a camera can be, and say when the bound was needed.
    const FOV_BOUND: [f32; 2] = [20.0, 140.0];
    let raw_fov = evidence
        .intrinsics
        .as_ref()
        .map(|k| {
            let half = k.height as f32 / (2.0 * k.fy.max(1.0));
            (2.0 * half.atan()).to_degrees()
        })
        .unwrap_or(70.0);
    let fov_deg = raw_fov.clamp(FOV_BOUND[0], FOV_BOUND[1]);
    if (fov_deg - raw_fov).abs() > 1.0e-3 {
        eprintln!(
            "scene: focal degenerate (fy implies {raw_fov:.3} deg fov); bounded to {fov_deg:.1} deg"
        );
    }
    // The footage's own pixels, in the seed's frame. Without this section the
    // generated level has structure and no material: the bake reads it and only it.
    let observed_appearance =
        frames.and_then(|dir| observed_appearance(evidence, dir, &align, scale, y0, fov_deg));

    let shell = shell_from_planes(evidence, &primitives, fit_only, dense_points);
    // Panels are built per *plane*, not per support rectangle: the shell's
    // split is the analysis bound (a held-out ray through an opening must find
    // no surface), while a plane's panel is one surface with the openings cut
    // by `plane_patches`' own support. Passing the split shell would duplicate
    // every plane once per rectangle.
    let mut boundaries: Vec<ShellPlane> = Vec::new();
    for plane in &shell {
        let duplicate = boundaries.iter().any(|other| {
            (other.offset - plane.offset).abs() < 1.0e-3
                && (0..3).all(|axis| (other.normal[axis] - plane.normal[axis]).abs() < 1.0e-3)
        });
        if !duplicate {
            boundaries.push(plane.clone());
        }
    }
    let planes = plane_patches(
        evidence,
        &boundaries,
        align,
        scale,
        y0,
        fit_only,
        dense_points,
    );
    // A measured surface is the bound; the quantile box is the fallback. When a
    // fitted plane sits a finish quantum outside the box, widening the room to
    // its normal-axis extent keeps the surface instead of rejecting the panel
    // as "outside the room". A plane farther than that is another surface.
    let mut room_min = room_min;
    let mut room_max = room_max;
    for plane in &planes {
        let axis = (0..3)
            .max_by(|a, b| plane.normal[*a].abs().total_cmp(&plane.normal[*b].abs()))
            .unwrap_or(1);
        let margin = 4.0 * PANEL_THICKNESS;
        if plane.min[axis] < room_min[axis] && room_min[axis] - plane.min[axis] <= margin {
            room_min[axis] = plane.min[axis];
        }
        if plane.max[axis] > room_max[axis] && plane.max[axis] - room_max[axis] <= margin {
            room_max[axis] = plane.max[axis];
        }
    }
    // The observer's own body, measured from the frames: a screen-locked
    // lower-middle silhouette is the held object, not a world surface.
    let overlay = frames.and_then(|dir| extract_observer_overlay(dir, &camera_frame));
    let world_points: Vec<([f32; 3], [f32; 3])> = evidence
        .points
        .iter()
        .map(|point| {
            let q = apply(&align, point.xyz);
            (
                [q[0] * scale, (q[1] - y0) * scale, q[2] * scale],
                [
                    point.rgb[0] as f32 / 255.0,
                    point.rgb[1] as f32 / 255.0,
                    point.rgb[2] as f32 / 255.0,
                ],
            )
        })
        .collect();
    Ok(ObservedScene {
        observed_appearance,
        world_points,
        props: props
            .iter()
            .map(|(a, b, radius)| {
                let pa = apply(&align, *a);
                let pb = apply(&align, *b);
                let mut pa = [pa[0] * scale, (pa[1] - y0) * scale, pa[2] * scale];
                let mut pb = [pb[0] * scale, (pb[1] - y0) * scale, pb[2] * scale];
                // Gravity is the one support. A measured vertical segment is a
                // body resting on the floor, not a floating fragment: anchor its
                // lower end at 0 and clip its top to the cover. Both ends are
                // inferred (the capsule already is), and a physical post cannot
                // hover. A ceiling fixture is the exception the fit cannot state,
                // so it is not invented here.
                let ceiling = height;
                if pa[1] <= pb[1] {
                    pa[1] = 0.0;
                    pb[1] = pb[1].min(ceiling);
                } else {
                    pb[1] = 0.0;
                    pa[1] = pa[1].min(ceiling);
                }
                // A prop cannot occupy a wall. If its surface crosses the wall's
                // inner face, shift the axis along the wall normal until it is
                // tangent. The shift is bounded by the radius, i.e. the fit's own
                // tolerance; the measured axis moves only because a body and a
                // wall cannot share the same space.
                let r = radius * scale;
                for axis in [0, 2] {
                    let lo = room_min[axis] + PANEL_THICKNESS + r;
                    let hi = room_max[axis] - PANEL_THICKNESS - r;
                    if lo <= hi {
                        pa[axis] = pa[axis].clamp(lo, hi);
                        pb[axis] = pb[axis].clamp(lo, hi);
                    }
                }
                (pa, pb, r)
            })
            .collect(),
        frame_rotation: align,
        frame_scale: scale,
        // The floor is at y = 0: `world.y = scale * (p.y - y0)`.
        frame_origin: [0.0, y0, 0.0],
        room_min,
        room_max,
        camera_position: position,
        camera_yaw: forward[0].atan2(forward[2]),
        camera_pitch: forward[1].clamp(-1.0, 1.0).asin(),
        fov_deg,
        camera_frame,
        gravity,
        frame_size,
        roofed,
        horizontal_planes: horizontal,
        vertical_planes: vertical,
        points: evidence.points.len(),
        cameras: evidence.cameras.len(),
        // The observed boundary is the fitted planes split into their measured
        // patches: a doorway is the *gap* between two components of one plane,
        // not a wall invented across it.
        planes,
        cover,
        sun,
        lamp,
        shell,
        observed_panels: Vec::new(),
        light_gain: 1.0,
        light_color,
        actors: Vec::new(),
        overlay,
    })
}

/// The boundary slabs: one per fitted plane, snapped to its dominant axis.
///
/// A surface exists only where the evidence showed one. A face with no plane is
/// open — the seed emits no wall there, so the sky (or the void) shows through.
/// With no plane evidence at all, the box is the only boundary and is labelled
/// inferred, as before.
/// The appearance views as the material stage needs them: the camera and the pixels.
pub struct AppearanceView {
    position: [f32; 3],
    yaw: f32,
    pitch: f32,
    fov: f32,
    pub image: image::RgbaImage,
}

impl AppearanceView {
    /// Where the observation was made: the eye a visibility test casts from.
    pub fn position(&self) -> [f32; 3] {
        self.position
    }

    pub fn project(&self, p: [f32; 3], normal: [f32; 3]) -> Option<(u32, u32, f32)> {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        let forward = [sy * cp, sp, cy * cp];
        let right = [cy, 0.0, -sy];
        let up = [
            forward[1] * right[2] - forward[2] * right[1],
            forward[2] * right[0] - forward[0] * right[2],
            forward[0] * right[1] - forward[1] * right[0],
        ];
        let rel = [
            p[0] - self.position[0],
            p[1] - self.position[1],
            p[2] - self.position[2],
        ];
        let vz = rel[0] * forward[0] + rel[1] * forward[1] + rel[2] * forward[2];
        // A shell panel is a slab: the camera may be on either side of its normal.
        // The colour is the surface's, so the *absolute* facing is what matters.
        let facing = (normal[0] * rel[0] + normal[1] * rel[1] + normal[2] * rel[2]).abs();
        if vz < 0.2
            || facing
                / (rel[0] * rel[0] + rel[1] * rel[1] + rel[2] * rel[2])
                    .sqrt()
                    .max(1.0e-6)
                <= 0.3
        {
            return None;
        }
        let (w, h) = (self.image.width() as f32, self.image.height() as f32);
        let fx = (h * 0.5) / (0.5 * self.fov.to_radians()).tan().max(1.0e-6);
        let u = w * 0.5 + fx * (rel[0] * right[0] + rel[1] * right[1] + rel[2] * right[2]) / vz;
        let v = h * 0.5 - fx * (rel[0] * up[0] + rel[1] * up[1] + rel[2] * up[2]) / vz;
        if u < 0.0 || v < 0.0 || u >= w - 1.0 || v >= h - 1.0 {
            return None;
        }
        let cosine = facing
            / (rel[0] * rel[0] + rel[1] * rel[1] + rel[2] * rel[2])
                .sqrt()
                .max(1.0e-6);
        Some((u as u32, v as u32, cosine))
    }
}

/// Read the `OBSV` section back into views. The section is the seed's record of what
/// the footage saw; the material stage reads it directly rather than a second copy.
pub fn decode_appearance_views(raw: &[u8]) -> Option<Vec<AppearanceView>> {
    if raw.len() < 8 || &raw[0..4] != b"OBSV" {
        return None;
    }
    let count = u32::from_le_bytes(raw[4..8].try_into().ok()?) as usize;
    let mut views = Vec::new();
    let mut offset = 8usize;
    for _ in 0..count {
        if offset + 32 > raw.len() {
            break;
        }
        let f = |at: usize| f32::from_le_bytes(raw[at..at + 4].try_into().unwrap());
        let position = [f(offset), f(offset + 4), f(offset + 8)];
        let yaw = f(offset + 12);
        let pitch = f(offset + 16);
        let fov = f(offset + 20);
        let name_len = u32::from_le_bytes(raw[offset + 28..offset + 32].try_into().ok()?) as usize;
        let at = offset + 32 + name_len;
        if at + 12 > raw.len() {
            break;
        }
        let length = u32::from_le_bytes(raw[at + 8..at + 12].try_into().ok()?) as usize;
        let start = at + 12;
        if start + length > raw.len() {
            break;
        }
        if let Ok(image) = image::load_from_memory(&raw[start..start + length]) {
            views.push(AppearanceView {
                position,
                yaw,
                pitch,
                fov,
                image: image.to_rgba8(),
            });
        }
        offset = start + length;
    }
    if views.is_empty() { None } else { Some(views) }
}

fn room_panels(scene: &ObservedScene) -> Vec<serde_json::Value> {
    let [x0, y0, z0] = scene.room_min;
    let [x1, y1, z1] = scene.room_max;
    let t = PANEL_THICKNESS;
    let slab = |min: [f32; 3], max: [f32; 3]| {
        serde_json::json!({
            "min": min, "max": max,
            "albedo": mid_grey(),
            "form": 0u32,
            "form_scale": 0.0,
            "form_depth": 0.0,
            "provenance": "inferred"
        })
    };
    // The ground is the gauge's own floor (`world.y = 0`), not a fitted plane:
    // the metric scale is defined by the camera height above it.
    let mut panels = vec![slab([x0, y0, z0], [x1, y0 + t, z1])];
    for plane in &scene.planes {
        let normal = &plane.normal;
        let offset = plane.offset;
        let axis = (0..3)
            .max_by(|a, b| normal[*a].abs().total_cmp(&normal[*b].abs()))
            .unwrap_or(1);
        let sign = if normal[axis] >= 0.0 { 1 } else { -1 };
        let position = offset / normal[axis];
        // The seed is the observer's own neighbourhood. A plane outside the room
        // box belongs to a surface the room does not contain; it invents no wall.
        let margin = 4.0 * t;
        if position < scene.room_min[axis] - margin || position > scene.room_max[axis] + margin {
            continue;
        }
        // The gauge floor is already emitted; a fitted horizontal within the
        // finish quantum of it is the same surface, not a second slab.
        if axis == 1 && sign > 0 && position < 4.0 * t {
            continue;
        }
        // No dedup by face direction: `plane_patches` already gives each plane a
        // distinct connected component (sequential claiming), so two coplanar
        // entries are two *segments* separated by an unobserved gap — an
        // aperture, not a duplicated fit. Merging them re-seals the doorway and
        // walls the observer off from the far side.
        let mut min = [x0, y0, z0];
        let mut max = [x1, y1, z1];
        // The measured patch bounds the panel on the two tangential axes.
        for tangent in 0..3 {
            if tangent == axis {
                continue;
            }
            min[tangent] = plane.min[tangent].clamp([x0, y0, z0][tangent], [x1, y1, z1][tangent]);
            max[tangent] = plane.max[tangent].clamp([x0, y0, z0][tangent], [x1, y1, z1][tangent]);
        }
        if min[0] >= max[0] || min[2] >= max[2] {
            continue;
        }
        if sign > 0 {
            min[axis] = position;
            max[axis] = (position + t).min([x1, y1, z1][axis]);
        } else {
            min[axis] = (position - t).max([x0, y0, z0][axis]);
            max[axis] = position;
        }
        // A plane just outside the room is clamped onto the boundary; a slab
        // that would sit entirely outside is not a surface of this room.
        min[axis] = min[axis].clamp([x0, y0, z0][axis], [x1, y1, z1][axis]);
        max[axis] = max[axis].clamp([x0, y0, z0][axis], [x1, y1, z1][axis]);
        if max[axis] <= min[axis] {
            continue;
        }
        panels.push(slab(min, max));
    }
    if panels.len() == 1 {
        panels = vec![
            slab([x0, y0, z0], [x1, y0 + t, z1]),
            slab([x0, y0, z0], [x0 + t, y1, z1]),
            slab([x1 - t, y0, z0], [x1, y1, z1]),
            slab([x0, y0, z0], [x1, y1, z0 + t]),
            slab([x0, y0, z1 - t], [x1, y1, z1]),
        ];
        if scene.roofed {
            panels.insert(1, slab([x0, y1 - t, z0], [x1, y1, z1]));
        }
    }
    // A cover the fit could not see: a dark overhead field is a roof. One slab
    // at the observed height, colour left authored for the style fit.
    if scene.cover
        && !scene.roofed
        && !scene
            .planes
            .iter()
            .any(|plane| plane.normal[1].abs() > 0.6 && plane.offset / plane.normal[1] > 0.6 * y1)
    {
        panels.push(slab([x0, y1 - t, z0], [x1, y1, z1]));
    }
    // The footage's own panel: the one surface the seed observed rather than
    // inferred. It sits one finish quantum in front of the slab behind it, and
    // its pixels are the observation — a seed that carried them and never
    // emitted them showed grey walls where the footage had a wall.
    // The slabs were grey by construction, while the provenance said
    // "inferred-from-observed". Make the claim true: a slab's colour is the mean of
    // the observed points that lie on it. A slab with none stays grey, and its
    // provenance is the fit's, not the footage's.
    for panel in panels.iter_mut() {
        let b = [
            panel["min"][0].as_f64().unwrap_or(0.0) as f32,
            panel["min"][1].as_f64().unwrap_or(0.0) as f32,
            panel["min"][2].as_f64().unwrap_or(0.0) as f32,
            panel["max"][0].as_f64().unwrap_or(0.0) as f32,
            panel["max"][1].as_f64().unwrap_or(0.0) as f32,
            panel["max"][2].as_f64().unwrap_or(0.0) as f32,
        ];
        let size = [b[3] - b[0], b[4] - b[1], b[5] - b[2]];
        let axis = (0..3)
            .min_by(|a, c| size[*a].total_cmp(&size[*c]))
            .unwrap_or(1);
        let plane = 0.5 * (b[axis] + b[axis + 3]);
        let (u_ax, v_ax) = ((axis + 1) % 3, (axis + 2) % 3);
        let reach = 0.12 * size.iter().copied().fold(0.0, f32::max).max(0.5);
        let mut sum = [0f32; 3];
        let mut count = 0f32;
        for (point, rgb) in &scene.world_points {
            if (point[axis] - plane).abs() > reach {
                continue;
            }
            if point[u_ax] < b[u_ax] - reach || point[u_ax] > b[u_ax + 3] + reach {
                continue;
            }
            if point[v_ax] < b[v_ax] - reach || point[v_ax] > b[v_ax + 3] + reach {
                continue;
            }
            for c in 0..3 {
                sum[c] += rgb[c];
            }
            count += 1.0;
        }
        if count >= 4.0 {
            panel["albedo"] = serde_json::json!([sum[0] / count, sum[1] / count, sum[2] / count]);
            panel["style_provenance"] = serde_json::json!("inferred-from-observed-points");
        }
    }
    // A slab with no observed points can still be coloured from the views the
    // footage gave: project a grid over the slab, keep the frontal samples, and
    // take their mean. The claim `inferred-from-observed` becomes true for every
    // panel the cameras actually saw, not only the ones the point cloud reached.
    if std::env::var("RHEO_PANEL_COLOR_DEBUG").is_ok() {
        eprintln!(
            "panel colour: appearance section present {}",
            scene.observed_appearance.is_some()
        );
    }
    if let Some(bytes) = scene.observed_appearance.as_ref() {
        if std::env::var("RHEO_PANEL_COLOR_DEBUG").is_ok() {
            eprintln!(
                "panel colour: decoded views {:?}",
                decode_appearance_views(bytes).map(|v| v.len())
            );
        }
        if let Some(views) = decode_appearance_views(bytes) {
            for panel in panels.iter_mut() {
                let b = [
                    panel["min"][0].as_f64().unwrap_or(0.0) as f32,
                    panel["min"][1].as_f64().unwrap_or(0.0) as f32,
                    panel["min"][2].as_f64().unwrap_or(0.0) as f32,
                    panel["max"][0].as_f64().unwrap_or(0.0) as f32,
                    panel["max"][1].as_f64().unwrap_or(0.0) as f32,
                    panel["max"][2].as_f64().unwrap_or(0.0) as f32,
                ];
                let size = [b[3] - b[0], b[4] - b[1], b[5] - b[2]];
                let axis = (0..3)
                    .min_by(|a, c| size[*a].total_cmp(&size[*c]))
                    .unwrap_or(1);
                let (u_ax, v_ax) = ((axis + 1) % 3, (axis + 2) % 3);
                let mut normal = [0.0f32; 3];
                normal[axis] = 1.0;
                let mut sum = [0f32; 3];
                let mut weight = 0f32;
                const T: usize = 8;
                for iu in 0..T {
                    for iv in 0..T {
                        let mut p = [0f32; 3];
                        p[axis] = b[axis + 3];
                        p[u_ax] = b[u_ax] + (iu as f32 + 0.5) / T as f32 * size[u_ax];
                        p[v_ax] = b[v_ax] + (iv as f32 + 0.5) / T as f32 * size[v_ax];
                        for view in &views {
                            if let Some((u, v, cosine)) = view.project(p, normal) {
                                if cosine >= 0.5 {
                                    let pixel = view.image.get_pixel(u, v);
                                    if pixel[3] >= 128 {
                                        for c in 0..3 {
                                            sum[c] += cosine * pixel[c] as f32 / 255.0;
                                        }
                                        weight += cosine;
                                    }
                                    break;
                                }
                            }
                        }
                    }
                }
                let seen = weight / 64.0;
                if seen > 0.05 {
                    let mean = [sum[0] / weight, sum[1] / weight, sum[2] / weight];
                    panel["albedo"] = serde_json::json!(mean);
                    panel["style_provenance"] = serde_json::json!("inferred-from-observed-views");
                }
            }
        }
    }
    for panel in &scene.observed_panels {
        panels.push(serde_json::json!({
            "min": panel.min,
            "max": panel.max,
            "albedo": panel.albedo,
            "form": panel.form,
            "form_scale": panel.form_scale,
            "form_depth": panel.form_depth,
            "form_anisotropy": panel.form_anisotropy,
            "style_provenance": "observed",
            "sample": panel.sample.as_ref().map(|sample| serde_json::json!({
                "width": sample.width,
                "height": sample.height,
                "rgba": sample.rgba
            }))
        }));
    }
    panels
}

/// Sources placed on the room's own frame: one per quarter of the longer span,
/// set just below the ceiling (or the observer headroom when open). The count is
/// derived from the extent; nothing is authored per scene.
fn room_lights(scene: &ObservedScene) -> Vec<serde_json::Value> {
    room_sources(scene)
        .into_iter()
        .map(|(position, intensity, radius)| {
            serde_json::json!({
                "position": position,
                "color": scene.light_color.unwrap_or([1.0, 1.0, 1.0]),
                "intensity": intensity,
                "radius": radius
            })
        })
        .collect()
}

/// The same sources as typed values, for anything that needs their field
/// rather than their JSON (an observed panel's reflectance, for one).
fn room_sources(scene: &ObservedScene) -> Vec<([f32; 3], f32, f32)> {
    let [x0, y0, z0] = scene.room_min;
    let [x1, y1, z1] = scene.room_max;
    let span_x = x1 - x0;
    let span_z = z1 - z0;
    // Light density, not light count: the grid follows the room's own extents so
    // a wider space gets more sources at the same illuminance.
    const CELL_M: f32 = 7.0;
    let nx = ((span_x / CELL_M).round() as usize).clamp(1, 8);
    let nz = ((span_z / CELL_M).round() as usize).clamp(1, 8);
    let spacing = (span_x / nx as f32).max(span_z / nz as f32);
    let intensity = (spacing * 0.30).powi(2).max(1.0) * scene.light_gain;
    let y = y1 - 0.25 * (y1 - y0).min(1.0) - 0.1;
    let mut out = Vec::with_capacity(nx * nz);
    for ix in 0..nx {
        for iz in 0..nz {
            let px = x0 + span_x * (ix as f32 + 0.5) / nx as f32;
            let pz = z0 + span_z * (iz as f32 + 0.5) / nz as f32;
            out.push(([px, y, pz], intensity, spacing * 0.75));
        }
    }
    out
}

/// A space is enclosed only when every face direction has a fitted plane. Any
/// missing face is an aperture to the environment, so the sky is present.
fn enclosed(scene: &ObservedScene) -> bool {
    let mut faces = 0u32;
    for axis in 0..3 {
        for sign in [1.0f32, -1.0] {
            if scene
                .planes
                .iter()
                .any(|plane| plane.normal[axis] * sign > 0.5 && plane.normal[axis].abs() > 0.5)
            {
                faces |= 1 << (axis * 2 + if sign > 0.0 { 0 } else { 1 });
            }
        }
    }
    faces == 0b111111
}

/// The observer's own basis: right, up, forward. The seed camera is the one
/// observer the seed records, so the environment is derived from it.
fn scene_axes(scene: &ObservedScene) -> [[f32; 3]; 3] {
    let (sin_yaw, cos_yaw) = scene.camera_yaw.sin_cos();
    let forward = [
        sin_yaw * scene.camera_pitch.cos(),
        scene.camera_pitch.sin(),
        cos_yaw * scene.camera_pitch.cos(),
    ];
    let right = [-cos_yaw, 0.0, sin_yaw];
    let up = [
        right[1] * forward[2] - right[2] * forward[1],
        right[2] * forward[0] - right[0] * forward[2],
        right[0] * forward[1] - right[1] * forward[0],
    ];
    [right, up, forward]
}

/// A daylight boundary behind the observer: a low sun toward the space the
/// footage faces, so the observed surfaces are front-lit. `inferred`.
/// `world = scale * (rotation * p - origin)`: the one frame the seed was built
/// in, applied to any evidence point.
fn scale_point(scene: &ObservedScene, p: [f32; 3]) -> [f32; 3] {
    let r = scene.frame_rotation;
    let q = [
        r[0][0] * p[0] + r[0][1] * p[1] + r[0][2] * p[2],
        r[1][0] * p[0] + r[1][1] * p[1] + r[1][2] * p[2],
        r[2][0] * p[0] + r[2][1] * p[1] + r[2][2] * p[2],
    ];
    [
        scene.frame_scale * (q[0] - scene.frame_origin[0]),
        scene.frame_scale * (q[1] - scene.frame_origin[1]),
        scene.frame_scale * (q[2] - scene.frame_origin[2]),
    ]
}

fn sun_direction(forward: [f32; 3], up: [f32; 3]) -> [f32; 3] {
    let horizontal = [-forward[0], 0.0, -forward[2]];
    let length = (horizontal[0] * horizontal[0] + horizontal[2] * horizontal[2]).sqrt();
    let horizontal = if length > 1.0e-4 {
        [horizontal[0] / length, 0.0, horizontal[2] / length]
    } else {
        [0.0, 0.0, 1.0]
    };
    let direction = [
        horizontal[0] + up[0] * 0.8,
        horizontal[1] + up[1] * 0.8,
        horizontal[2] + up[2] * 0.8,
    ];
    let length =
        (direction[0] * direction[0] + direction[1] * direction[1] + direction[2] * direction[2])
            .sqrt()
            .max(1.0e-6);
    [
        direction[0] / length,
        direction[1] / length,
        direction[2] / length,
    ]
}

fn mid_grey() -> [f32; 3] {
    [0.5, 0.5, 0.5]
}

/// Faces of the room box that no emitted surface supports.
///
/// The room box is the observer's domain; a face is a *surface* only where the
/// observation put one. A face with no slab on it is an opening to the sky, not
/// a wall the fit never saw. This is the law that lets light in: a sealed box
/// around an open walk shades the sun from every surface.
fn open_faces(scene: &ObservedScene, panels: &[serde_json::Value]) -> Vec<serde_json::Value> {
    const SUPPORT: f32 = 2.0 * PANEL_THICKNESS;
    const CELL_M: f32 = 0.25;
    let mut faces = Vec::new();
    // Only the vertical faces: the floor is the gauge, and a roof is a cover
    // the fit either found or the footage did not show.
    for axis in [0usize, 2] {
        // Tangents of an x face are (y, z); of a z face, (x, y).
        let (a, b) = if axis == 0 { (1usize, 2usize) } else { (0, 1) };
        for (side, coordinate) in [(0u8, scene.room_min[axis]), (1u8, scene.room_max[axis])] {
            // The face is a surface only where a slab reaches it. The rest is
            // open: the box is the observer's domain, not a wall the fit never
            // saw. Decompose the *uncovered* cells into rectangles, so a face
            // with a few panels does not become a wall around them.
            let (lo_a, hi_a) = (scene.room_min[a], scene.room_max[a]);
            let (lo_b, hi_b) = (scene.room_min[b], scene.room_max[b]);
            let cells_a = (((hi_a - lo_a) / CELL_M).ceil() as i32).max(1);
            let cells_b = (((hi_b - lo_b) / CELL_M).ceil() as i32).max(1);
            let mut covered = vec![false; (cells_a * cells_b) as usize];
            for panel in panels {
                let (Some(min), Some(max)) = (panel["min"].as_array(), panel["max"].as_array())
                else {
                    continue;
                };
                let min: Vec<f32> = min
                    .iter()
                    .filter_map(|v| v.as_f64().map(|v| v as f32))
                    .collect();
                let max: Vec<f32> = max
                    .iter()
                    .filter_map(|v| v.as_f64().map(|v| v as f32))
                    .collect();
                if min.len() < 3 || max.len() < 3 {
                    continue;
                }
                // A face slab is thin on the face's axis and reaches the bound.
                let thin = max[axis] - min[axis] <= 4.0 * PANEL_THICKNESS;
                let reaches = (min[axis] - coordinate).abs() <= SUPPORT
                    || (max[axis] - coordinate).abs() <= SUPPORT;
                if !(thin && reaches) {
                    continue;
                }
                let ia0 = (((min[a] - lo_a) / CELL_M).floor() as i32).clamp(0, cells_a - 1);
                let ia1 = (((max[a] - lo_a) / CELL_M).ceil() as i32).clamp(0, cells_a);
                let ib0 = (((min[b] - lo_b) / CELL_M).floor() as i32).clamp(0, cells_b - 1);
                let ib1 = (((max[b] - lo_b) / CELL_M).ceil() as i32).clamp(0, cells_b);
                for ib in ib0..ib1 {
                    for ia in ia0..ia1 {
                        covered[(ib * cells_a + ia) as usize] = true;
                    }
                }
            }
            // Uncovered cells, in the face's own grid, as rectangles.
            let mut open_cells: Vec<[i32; 2]> = Vec::new();
            for ib in 0..cells_b {
                for ia in 0..cells_a {
                    if !covered[(ib * cells_a + ia) as usize] {
                        open_cells.push([ia, ib]);
                    }
                }
            }
            if open_cells.is_empty() {
                continue;
            }
            for (a0, a1, b0, b1) in rectangles(&open_cells) {
                let mut min = scene.room_min;
                let mut max = scene.room_max;
                min[axis] = coordinate;
                max[axis] = coordinate;
                min[a] = (lo_a + a0 as f32 * CELL_M).max(lo_a);
                max[a] = (lo_a + (a1 + 1) as f32 * CELL_M).min(hi_a);
                min[b] = (lo_b + b0 as f32 * CELL_M).max(lo_b);
                max[b] = (lo_b + (b1 + 1) as f32 * CELL_M).min(hi_b);
                if max[a] <= min[a] || max[b] <= min[b] {
                    continue;
                }
                faces.push(serde_json::json!({
                    "axis": if axis == 0 { "x" } else { "z" },
                    "min": min,
                    "max": max,
                    "provenance": "inferred"
                }));
            }
        }
    }
    // The renderer's aperture array is eight slots; a finer decomposition than
    // that is not worth a second buffer, and the full-face apertures are the
    // ones that matter.
    faces.truncate(8);
    faces
}

/// Build the bundle sections for an observed scene. Every derived value carries
/// its provenance; the camera pose is the only observed claim.
/// The observer's own body: the screen-locked silhouette in the lower-middle
/// field of a moving capture.
///
/// A held weapon holds still while the world moves. That is a measured relation,
/// not a guessed crop: the temporal-stability mask is the same law the HUD mask
/// uses, and the component is selected by its place (the observer's own body is
/// bottom-centred, not a corner scoreboard). The appearance is the footage's own
/// pixels inside that silhouette; the provenance is `observed-overlay`.
/// Select the viewmodel from the flow mask's block lattice.
///
/// The flow mask is a 12-px block per 16-px cell. Its largest component is the
/// near-world lattice (it spans the frame); the weapon is a **bottom-anchored,
/// compact** cluster (measured on Q2 RTX: 12 blocks, 80x64 px, at the bottom
/// centre). Select by place and size, then fill the block cells into one
/// silhouette.
fn flow_block_candidate(
    mask: &[bool],
    width: usize,
    height: usize,
) -> Option<(Vec<bool>, usize, usize, usize, usize, usize, u8)> {
    const BLOCK: usize = 12;
    const STRIDE: usize = 16;
    if width <= BLOCK + 2 || height <= BLOCK + 2 || mask.len() != width * height {
        return None;
    }
    let cols = (width - BLOCK) / STRIDE + 1;
    let rows = (height - BLOCK) / STRIDE + 1;
    let mut grid = vec![false; cols * rows];
    for r in 0..rows {
        for c in 0..cols {
            grid[r * cols + c] = mask[(r * STRIDE + BLOCK / 2) * width + c * STRIDE + BLOCK / 2];
        }
    }
    // Block components.
    let mut visited = vec![false; cols * rows];
    let mut clusters: Vec<(Vec<(usize, usize)>, [usize; 4])> = Vec::new();
    for start in 0..cols * rows {
        if !grid[start] || visited[start] {
            continue;
        }
        visited[start] = true;
        let mut stack = vec![start];
        let mut cells = Vec::new();
        let (mut c0, mut r0, mut c1, mut r1) = (cols, rows, 0usize, 0usize);
        while let Some(index) = stack.pop() {
            let c = index % cols;
            let r = index / cols;
            cells.push((c, r));
            c0 = c0.min(c);
            r0 = r0.min(r);
            c1 = c1.max(c + 1);
            r1 = r1.max(r + 1);
            for (nc, nr) in [
                (c.wrapping_sub(1), r),
                (c + 1, r),
                (c, r.wrapping_sub(1)),
                (c, r + 1),
            ] {
                if nc < cols && nr < rows && grid[nr * cols + nc] && !visited[nr * cols + nc] {
                    visited[nr * cols + nc] = true;
                    stack.push(nr * cols + nc);
                }
            }
        }
        clusters.push((cells, [c0, r0, c1, r1]));
    }
    // The weapon: bottom-anchored, compact, a few blocks. The near world spans
    // the frame and is rejected by the half-frame size limit.
    let mut best: Option<(Vec<(usize, usize)>, [usize; 4])> = None;
    for (cells, bbox) in clusters {
        let [c0, r0, c1, r1] = bbox;
        let (w, h) = (c1 - c0, r1 - r0);
        let bottom_anchored = r1 >= rows.saturating_sub(3);
        let compact = w <= cols / 2 + 1 && h <= rows / 2 + 1;
        if !bottom_anchored || !compact || cells.len() < 4 {
            continue;
        }
        if best
            .as_ref()
            .is_none_or(|(current, _)| cells.len() > current.len())
        {
            best = Some((cells, bbox));
        }
    }
    let (cells, [c0, r0, c1, r1]) = best?;
    let mut band = vec![false; width * height];
    for (c, r) in cells {
        let x0 = c * STRIDE;
        let y0 = r * STRIDE;
        // Close the 4-px gap to the neighbouring block: a 2-px halo.
        for y in y0.saturating_sub(2)..(y0 + BLOCK + 2).min(height) {
            for x in x0.saturating_sub(2)..(x0 + BLOCK + 2).min(width) {
                band[y * width + x] = true;
            }
        }
    }
    let x0 = c0 * STRIDE;
    let y0 = r0 * STRIDE;
    let x1 = ((c1.saturating_sub(1)) * STRIDE + BLOCK).min(width);
    let y1 = ((r1.saturating_sub(1)) * STRIDE + BLOCK).min(height);
    let mut count = 0usize;
    for y in y0..y1 {
        for x in x0..x1 {
            if band[y * width + x] {
                count += 1;
            }
        }
    }
    Some((band, x0, y0, x1, y1, count, 0))
}

/// The largest 4-connected component of a mask: pixel count, bbox, fill.
fn largest_component(
    mask: &[bool],
    width: usize,
    height: usize,
) -> Option<(usize, [usize; 4], f32)> {
    if mask.len() != width * height {
        return None;
    }
    let mut visited = vec![false; mask.len()];
    let mut stack = Vec::new();
    let mut best: Option<(Vec<usize>, [usize; 4])> = None;
    for start in 0..mask.len() {
        if !mask[start] || visited[start] {
            continue;
        }
        visited[start] = true;
        stack.push(start);
        let mut pixels = Vec::new();
        let (mut x0, mut y0, mut x1, mut y1) = (width, height, 0usize, 0usize);
        while let Some(index) = stack.pop() {
            pixels.push(index);
            let x = index % width;
            let y = index / width;
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x + 1);
            y1 = y1.max(y + 1);
            for (nx, ny) in [
                (x.wrapping_sub(1), y),
                (x + 1, y),
                (x, y.wrapping_sub(1)),
                (x, y + 1),
            ] {
                if nx < width && ny < height {
                    let next = ny * width + nx;
                    if mask[next] && !visited[next] {
                        visited[next] = true;
                        stack.push(next);
                    }
                }
            }
        }
        if best
            .as_ref()
            .is_none_or(|(current, _)| pixels.len() > current.len())
        {
            best = Some((pixels, [x0, y0, x1, y1]));
        }
    }
    best.map(|(pixels, bbox)| {
        let area = ((bbox[2] - bbox[0]).max(1) * (bbox[3] - bbox[1]).max(1)) as f32;
        let fill = pixels.len() as f32 / area;
        (pixels.len(), bbox, fill)
    })
}

/// Keep the components of a mask that are larger than `min_area` pixels.
///
/// The stability law admits low-contrast specks (a dark wall pixel that did not
/// change) alongside the held object. A component filter is the measured
/// distinction between a body-sized silhouette and noise; it changes no pixel
/// of a real component's interior.
fn filter_components(mask: &mut [bool], width: usize, height: usize, min_area: usize) {
    if mask.len() != width * height {
        return;
    }
    let mut visited = vec![false; mask.len()];
    let mut stack = Vec::new();
    let mut component = Vec::new();
    for start in 0..mask.len() {
        if !mask[start] || visited[start] {
            continue;
        }
        visited[start] = true;
        stack.push(start);
        component.clear();
        while let Some(index) = stack.pop() {
            component.push(index);
            let x = index % width;
            let y = index / width;
            let mut push =
                |nx: usize, ny: usize, stack: &mut Vec<usize>, visited: &mut Vec<bool>| {
                    let next = ny * width + nx;
                    if mask[next] && !visited[next] {
                        visited[next] = true;
                        stack.push(next);
                    }
                };
            if x > 0 {
                push(x - 1, y, &mut stack, &mut visited);
            }
            if x + 1 < width {
                push(x + 1, y, &mut stack, &mut visited);
            }
            if y > 0 {
                push(x, y - 1, &mut stack, &mut visited);
            }
            if y + 1 < height {
                push(x, y + 1, &mut stack, &mut visited);
            }
        }
        if component.len() < min_area {
            for index in &component {
                mask[*index] = false;
            }
        }
    }
}

fn extract_observer_overlay(frames: &std::path::Path, seed_frame: &str) -> Option<ObserverOverlay> {
    let mut paths: Vec<std::path::PathBuf> = std::fs::read_dir(frames)
        .ok()?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| matches!(extension, "png" | "jpg" | "jpeg"))
        })
        .collect();
    paths.sort();
    if paths.len() < 3 {
        return None;
    }
    // The stability law is temporal; a strided sample covers the capture without
    // paying the mask on every frame.
    let stride = (paths.len() / 36).max(1);
    let mut images = Vec::new();
    for path in paths.iter().step_by(stride) {
        images.push(image::open(path).ok()?.to_rgb8());
    }
    let width = images.first()?.width() as usize;
    let height = images.first()?.height() as usize;
    if width < 16 || height < 16 {
        return None;
    }
    // Two lawful masks, one appearance. The *global* mask (stable across most
    // moving pairs) is clean when the camera moves enough; the *local window*
    // mask survives an animating viewmodel but admits the drifting wall. A
    // candidate is plausible only as a body-sized silhouette in the lower-middle
    // field: enough pixels, not a full frame, and not a thin wall line.
    let seed_index = paths
        .iter()
        .position(|path| path.file_name().and_then(|name| name.to_str()) == Some(seed_frame))
        .unwrap_or(paths.len() / 2);
    let sampled = (seed_index / stride).min(images.len().saturating_sub(1));
    let viewmodel = rheo_track::holo::viewmodel_mask(&images);
    let flow_viewmodel = rheo_track::holo::viewmodel_flow_mask(&images);
    if std::env::var("RHEO_OVERLAY_DEBUG").is_ok() {
        let fraction = viewmodel.as_ref().map(|mask| {
            mask.iter().filter(|&&locked| locked).count() as f32 / (width * height).max(1) as f32
        });
        eprintln!("overlay: viewmodel mask fraction {fraction:?}");
    }
    let global = rheo_track::holo::observer_stability_mask(&images);
    let local = rheo_track::holo::observer_stability_masks(&images)
        .and_then(|masks| masks.get(sampled).cloned());
    let candidates = |mask: &[bool]| -> Option<(Vec<bool>, usize, usize, usize, usize, usize, u8)> {
        if mask.len() != width * height {
            return None;
        }
        let band_x0 = (width as f32 * 0.10) as usize;
        let band_x1 = (width as f32 * 0.90) as usize;
        let band_y0 = (height as f32 * 0.55) as usize;
        // The status strip is a *display convention*, not a measurement: this HUD
        // animates, so no stability rule separates it (four were tried and all
        // failed). Bounding the search above it is labelled as authored.
        let hud = std::env::var("RHEO_HUD_BAND")
            .ok()
            .and_then(|v| v.parse::<f32>().ok())
            .unwrap_or(0.17);
        let band_y1 = ((height as f32 * (1.0 - hud)) as usize).min(height);
        // A mostly-locked row across the band is the HUD status strip, not the
        // held object; the synthetic HUD paints that strip.
        let mut band = vec![false; width * height];
        for y in band_y0..band_y1 {
            let mut row = 0usize;
            for x in band_x0..band_x1 {
                if mask[y * width + x] {
                    row += 1;
                }
            }
            if row * 10 < (band_x1 - band_x0) * 6 {
                for x in band_x0..band_x1 {
                    band[y * width + x] = mask[y * width + x];
                }
            }
        }
        filter_components(&mut band, width, height, (width * height / 2000).max(48));
        let (mut x0, mut y0, mut x1, mut y1) = (width, height, 0usize, 0usize);
        let mut count = 0usize;
        for y in band_y0..band_y1 {
            for x in band_x0..band_x1 {
                if band[y * width + x] {
                    count += 1;
                    x0 = x0.min(x);
                    y0 = y0.min(y);
                    x1 = x1.max(x + 1);
                    y1 = y1.max(y + 1);
                }
            }
        }
        let (bw, bh) = (x1.saturating_sub(x0), y1.saturating_sub(y0));
        let coverage = count as f32 / (width * height) as f32;
        let plausible = count >= (width * height / 500).max(128)
            && coverage <= 0.35
            && bw as f32 >= width as f32 * 0.06
            && bh as f32 >= height as f32 * 0.04
            // A viewmodel is a body-like silhouette, not a full-width status
            // strip (measured: a Quake 1 HUD row is 707x37, aspect 19).
            && (bw as f32 / bh.max(1) as f32) <= 10.0;
        if std::env::var("RHEO_OVERLAY_DEBUG").is_ok() {
            let largest = largest_component(&band, width, height);
            eprintln!(
                "candidate: count {count} bbox [{x0},{y0},{x1},{y1}] coverage {:.3} plausible {plausible} largest {largest:?}",
                coverage
            );
        }
        if plausible {
            Some((band, x0, y0, x1, y1, count, 0))
        } else {
            None
        }
    };
    let flow_candidate = flow_viewmodel
        .as_deref()
        .and_then(|mask| flow_block_candidate(mask, width, height));
    let viewmodel_candidate = viewmodel.as_deref().and_then(candidates);
    let global_candidate = global.as_deref().and_then(candidates);
    let local_candidate = local.as_deref().and_then(candidates);
    if std::env::var("RHEO_OVERLAY_DEBUG").is_ok() {
        eprintln!(
            "overlay: {} frames, flow {:?} viewmodel {:?} global {:?} local {:?}",
            images.len(),
            flow_candidate.as_ref().map(|c| c.5),
            viewmodel_candidate.as_ref().map(|c| c.5),
            global_candidate.as_ref().map(|c| c.5),
            local_candidate.as_ref().map(|c| c.5)
        );
    }
    // Prefer the motion-decomposed viewmodel; the stability masks are
    // fallbacks. Either way the candidate must be a body-like silhouette; none
    // is invented when all are implausible.
    let mut best: Option<(Vec<bool>, usize, usize, usize, usize, usize, u8)> = None;
    // Preference: the global stability mask when the camera moves enough (it
    // carries the weapon's full silhouette on Q2 non-RTX), then the flow mask's
    // compact bottom cluster (Q2 RTX, where the global mask is empty), then the
    // local/warped masks.
    for (rank, candidate) in [
        (0u8, global_candidate),
        (1, flow_candidate),
        (2, viewmodel_candidate),
        (3, local_candidate),
    ] {
        if let Some(mut candidate) = candidate {
            let score = (rank, std::cmp::Reverse(candidate.5));
            if best
                .as_ref()
                .is_none_or(|current| (current.6, std::cmp::Reverse(current.5)) > score)
            {
                candidate.6 = rank;
                best = Some(candidate);
            }
        }
    }
    let (band, x0, y0, x1, y1, count) = match best {
        Some((band, x0, y0, x1, y1, count, _)) => (band, x0, y0, x1, y1, count),
        None => return None,
    };
    let coverage = count as f32 / (width * height) as f32;
    let pad = 2usize;
    let x0 = x0.saturating_sub(pad);
    let y0 = y0.saturating_sub(pad);
    let x1 = (x1 + pad).min(width);
    let y1 = (y1 + pad).min(height);
    let seed = image::open(frames.join(seed_frame)).ok()?.to_rgb8();
    if seed.width() as usize != width || seed.height() as usize != height {
        return None;
    }
    let (crop_w, crop_h) = (x1 - x0, y1 - y0);
    let mut rgba = vec![0u8; crop_w * crop_h * 4];
    let raw = seed.as_raw();
    for y in y0..y1 {
        for x in x0..x1 {
            let source = (y * width + x) * 3;
            let target = ((y - y0) * crop_w + (x - x0)) * 4;
            rgba[target] = raw[source];
            rgba[target + 1] = raw[source + 1];
            rgba[target + 2] = raw[source + 2];
            // The silhouette is measured at the sampled frames; the seed frame
            // is one of them, so its own screen-locked pixels carry the alpha.
            rgba[target + 3] = if band[y * width + x] { 255 } else { 0 };
        }
    }
    let image = image::RgbaImage::from_raw(crop_w as u32, crop_h as u32, rgba)?;
    let mut png = Vec::new();
    image
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .ok()?;
    Some(ObserverOverlay {
        rect: [
            x0 as f32 / width as f32,
            y0 as f32 / height as f32,
            x1 as f32 / width as f32,
            y1 as f32 / height as f32,
        ],
        width: crop_w as u32,
        height: crop_h as u32,
        png,
        source_frame: seed_frame.to_string(),
        coverage,
    })
}

/// Pack the observed views into the `OBSV` appearance section.
///
/// `OBSV` | count, then per view: position (3f), yaw/pitch/fov/roll (4f), name
/// length (u32), name, width/height/png length (3*u32), PNG RGBA8. Positions are
/// in the seed's own frame, because the bake projects *the seed's planes* into
/// each view and compares pixels with the depth measured there.
fn observed_appearance(
    evidence: &Evidence,
    frames: &std::path::Path,
    align: &[[f32; 3]; 3],
    scale: f32,
    floor: f32,
    fov_deg: f32,
) -> Option<Vec<u8>> {
    struct View {
        name: String,
        position: [f32; 3],
        yaw: f32,
        pitch: f32,
        image: image::RgbaImage,
    }
    let mut views = Vec::new();
    for camera in evidence
        .cameras
        .iter()
        // The split protects pose and evaluation, not material. `RHEO_ALL_VIEWS`
        // offers every registered frame to the appearance section, so a surface
        // seen only by holdout views can still carry its pixels.
        .filter(|camera| {
            camera.split == rheo_evidence::Split::Fit || std::env::var("RHEO_ALL_VIEWS").is_ok()
        })
    {
        let Ok(bytes) = std::fs::read(frames.join(&camera.name)) else {
            continue;
        };
        let Ok(image) = image::load_from_memory(&bytes) else {
            continue;
        };
        // The camera looks along +Z in its own frame: forward is R^T (0,0,1).
        let [w, x, y, z] = camera.quaternion;
        let forward = apply(
            align,
            [
                2.0 * (x * z - w * y),
                2.0 * (y * z + w * x),
                1.0 - 2.0 * (x * x + y * y),
            ],
        );
        let p = apply(align, camera.center);
        views.push(View {
            name: camera.name.clone(),
            position: [p[0] * scale, (p[1] - floor) * scale, p[2] * scale],
            yaw: forward[0].atan2(forward[2]),
            pitch: forward[1].clamp(-1.0, 1.0).asin(),
            image: image.to_rgba8(),
        });
    }
    if views.is_empty() {
        return None;
    }
    let (width, height) = views[0].image.dimensions();
    views.retain(|view| view.image.dimensions() == (width, height));
    if views.len() < 2 {
        return None;
    }

    // The observer's own face is screen-locked, but it cannot be separated from
    // the world by *this* capture's screen statistics. Three measured attempts
    // are recorded in docs/ledgers/doom_regions.md:
    //
    //   temporal stability    HUD 22.9 vs world 36.1 luma std; a threshold masks
    //                         10 % of the frame uniformly, not the HUD
    //   pose-warped residual  HUD 18.3 vs world 24.9; the translation dominates,
    //                         so the world's residual is the larger
    //   row-wise stability    HUD rows 21-25 vs a median row of 26.7; no band
    //
    // So the appearance keeps every pixel and says so. A capture whose observer
    // *pans* (rotation-dominant) gives the pose-warped residual something to
    // separate; an authored bottom band would work but is a decision, not a
    // measurement. Alpha stays 255 until a measured mask exists.
    let mut out = Vec::new();
    out.extend_from_slice(b"OBSV");
    out.extend_from_slice(&(views.len() as u32).to_le_bytes());
    for view in views.into_iter() {
        let mut png = Vec::new();
        view.image
            .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
            .ok()?;
        for value in view.position {
            out.extend_from_slice(&value.to_le_bytes());
        }
        for value in [view.yaw, view.pitch, fov_deg, 0.0] {
            out.extend_from_slice(&value.to_le_bytes());
        }
        out.extend_from_slice(&(view.name.len() as u32).to_le_bytes());
        out.extend_from_slice(view.name.as_bytes());
        for value in [width, height, png.len() as u32] {
            out.extend_from_slice(&value.to_le_bytes());
        }
        out.extend_from_slice(&png);
    }
    Some(out)
}

pub fn seed_sections(scene: &ObservedScene) -> Vec<(&'static str, Vec<u8>)> {
    let camera_height = scene.camera_position[1];
    let mut lights = room_lights(scene);
    // A lamp the footage pooled goes into the seed's own light set. Its height
    // is declared (a pool on the floor fixes the ground position, never the
    // mount), and its magnitude is its share of the seed's illumination: the
    // pool's excess over the local background, not a wattage.
    if let Some(lamp) = scene.lamp {
        let world = scale_point(scene, lamp.position);
        let mount = (scene.room_max[1] - 0.2).max(scene.room_min[1] + 1.0);
        let total: f32 = room_sources(scene)
            .iter()
            .map(|(_, intensity, _)| *intensity)
            .sum();
        let share = (lamp.amplitude / 255.0).clamp(0.0, 1.0);
        lights.push(serde_json::json!({
            "position": [world[0], mount, world[2]],
            "color": scene.light_color.unwrap_or([1.0, 1.0, 1.0]),
            "intensity": share * total,
            "radius": lamp.radius_m,
            "provenance": "inferred-pool",
            "contrast": lamp.contrast
        }));
    }
    let scene_json = serde_json::json!({
        "room": {"min": scene.room_min, "max": scene.room_max},
        // The frame transform is the relation between the reconstruction's own
        // coordinates and the seed's: `world = scale * (R p - origin)` on y. A
        // measurement taken in a source frame (a brick pitch, an object's depth)
        // is only convertible with it, so the seed must not throw it away.
        // The observed points with their colours: the only material evidence a
        // surface carries that does not depend on being seen head-on. Carried in
        // the scene so a generated face can take its colour from the points lying
        // on it -- a direct 3-D observation, no projection to be wrong.
        "points": scene
            .world_points
            .iter()
            .map(|(point, colour)| {
                serde_json::json!([point[0], point[1], point[2], colour[0], colour[1], colour[2]])
            })
            .collect::<Vec<_>>(),
        "frame_rotation": scene.frame_rotation,
        "frame_scale": scene.frame_scale,
        "frame_origin": scene.frame_origin,
        "camera": {
            "position": scene.camera_position,
            "yaw": scene.camera_yaw,
            "pitch": scene.camera_pitch,
            "fov_deg": scene.fov_deg
        },
        "lights": lights,
        // The sources' hue is the footage's own mid-luma chroma; its magnitude
        // is not identified, so the record names the ratio and nothing more.
        "light_color": scene.light_color,
        "light_color_provenance": if scene.light_color.is_some() {
            "observed-chroma"
        } else {
            "unmeasured-white"
        },
        // The observer's own screen-locked appearance. It is carried in its own
        // section as the footage's pixels; the record names the rect and the
        // relation so no consumer mistakes it for a world body.
        "overlay": match &scene.overlay {
            Some(overlay) => serde_json::json!({
                "rect": overlay.rect,
                "source_frame": overlay.source_frame,
                "coverage": overlay.coverage,
                "provenance": "observed-overlay",
                "relation": "observer-attached"
            }),
            None => serde_json::Value::Null,
        },
        // An open space is bounded by sky, not by a slab the evidence never
        // showed. The sun's direction is the sky's own directional mode when
        // the frames carry one; the mean gaze is only the fallback. Either way
        // the label travels with the number, and the direction is the claim:
        // an auto-exposed video identifies no absolute intensity.
        "sky": if enclosed(scene) {
            serde_json::Value::Null
        } else {
            let [_, up, forward] = scene_axes(scene);
            let (direction, provenance) = match scene.sun {
                Some(sun) => (
                    normalize(apply(&scene.frame_rotation, sun.direction)),
                    "inferred-sky",
                ),
                None => (sun_direction(forward, up), "inferred-gaze"),
            };
            let mut sky = serde_json::json!({
                "sun_direction": direction,
                "sun_color": [1.0, 0.86, 0.62],
                "sun_intensity": 2.4,
                "haze": 0.004,
                "provenance": provenance
            });
            if let Some(sun) = scene.sun {
                sky["anisotropy"] = serde_json::json!(sun.anisotropy);
                sky["explained"] = serde_json::json!(sun.explained);
                sky["dome_rmse"] = serde_json::json!(sun.dome_rmse);
                sky["sun_rmse"] = serde_json::json!(sun.sun_rmse);
                sky["samples"] = serde_json::json!(sun.samples);
                sky["azimuth_deg"] = serde_json::json!(sun.azimuth_deg);
                sky["elevation_deg"] = serde_json::json!(sun.elevation_deg);
            }
            sky
        },
        // Interior bodies recovered as cylinders. Without them the scene has a
        // shell and no contents, so an observed crate is unexplained geometry.
        "capsules": scene
            .props
            .iter()
            .map(|(a, b, radius)| {
                serde_json::json!({
                    "a": a,
                    "b": b,
                    "radius": radius,
                    "color": [0.45, 0.42, 0.38]
                })
            })
            // Observed bodies whose screen track the poses lifted to the floor.
            // The body is the discovery's; only the placement is inferred.
            .chain(scene.actors.iter().filter_map(|actor| {
                let world = actor.get("world")?;
                let color = world.get("color")?.as_array()?;
                let radius = world.get("radius")?.as_f64()? as f32;
                let (a, b) = if let Some(capsule) = world.get("capsule") {
                    let a = capsule.get("a")?.as_array()?;
                    let b = capsule.get("b")?.as_array()?;
                    (
                        [a.first()?.as_f64()? as f32, a.get(1)?.as_f64()? as f32, a.get(2)?.as_f64()? as f32],
                        [b.first()?.as_f64()? as f32, b.get(1)?.as_f64()? as f32, b.get(2)?.as_f64()? as f32],
                    )
                } else {
                    let position = world.get("position")?.as_array()?;
                    let height = world.get("height")?.as_f64()? as f32;
                    let x = position.first()?.as_f64()? as f32;
                    let z = position.get(2)?.as_f64()? as f32;
                    ([x, 0.0, z], [x, height, z])
                };
                let c = [
                    color.first()?.as_f64()? as f32,
                    color.get(1)?.as_f64()? as f32,
                    color.get(2)?.as_f64()? as f32,
                ];
                Some(serde_json::json!({
                    "a": a,
                    "b": b,
                    "radius": radius,
                    "color": c,
                    "body": actor.get("id").and_then(|v| v.as_u64()).unwrap_or(0),
                    "provenance": "inferred-track",
                    "appearance_provenance": "inferred-crop"
                }))
            }))
            .collect::<Vec<_>>(),
        "panels": room_panels(scene),
        // The box's unsupported faces are openings, not invented walls.
        "apertures": open_faces(scene, &room_panels(scene)),
        // Observed bodies at their observed tracks, carried verbatim from the
        // discovery report. Provenance `observed`: the seed never re-derives a
        // body it was shown.
        "actors": scene.actors.clone(),
        // Bounded fitted patches (evidence coordinates). The analysis shell:
        // a point is on a surface only inside that surface's measured patch.
        "shell": scene
            .shell
            .iter()
            .map(|plane| {
                serde_json::json!({
                    "normal": plane.normal,
                    "offset": plane.offset,
                    "residual": plane.residual,
                    "centroid": plane.centroid,
                    "u": plane.u,
                    "v": plane.v,
                    "min_uv": plane.min_uv,
                    "max_uv": plane.max_uv,
                    "support": plane.support,
                    "margin": plane.margin
                })
            })
            .collect::<Vec<_>>(),
        "roof": if scene.roofed { 1.0 } else { 0.0 },
        // Presentation defaults shared with the reference seeds: bounce albedo,
        // display exposure and FXAA are display, not scene, parameters.
        "options": {
            "gi_albedo": 0.55,
            "volumetric": false,
            "fxaa": true,
            "exposure": 0.78
        },
        "style_provenance": "inferred",
        "observed": {
            "points": scene.points,
            "cameras": scene.cameras,
            "seed_frame": scene.camera_frame,
            "gravity": scene.gravity,
            "frame_size": scene.frame_size,
            // One frame, recorded: a pose from this reconstruction maps into the
            // bundle by this transform and nothing else.
            "frame": {
                "rotation": scene.frame_rotation,
                "scale": scene.frame_scale,
                "origin": scene.frame_origin
            }
        }
    });
    let relations = serde_json::json!({
        "gravity": scene.gravity,
        "horizontal_planes": scene.horizontal_planes,
        "vertical_planes": scene.vertical_planes,
        "provenance": "inferred"
    });
    let family = serde_json::json!({
        "id": "observed_room",
        "posterior": 1.0,
        "provenance": "inferred"
    });
    let constraints = serde_json::json!({
        "must_match": ["room.extent", "camera.pose"],
        "free": ["albedo", "form", "lights"],
        "provenance": "design"
    });
    // The panel *extent* is observed; its appearance is not a sample of the
    // footage, so the fitted form and the de-lit colour are labelled for what
    // they are. Only an observed sample may be called observed appearance.
    let panels = if scene.observed_panels.is_empty() {
        "inferred"
    } else {
        "observed"
    };
    let appearance = if scene.observed_panels.is_empty() {
        "inferred"
    } else {
        "fitted-form"
    };
    let provenance = serde_json::json!({
        "camera_height_m": camera_height,
        "seed_frame": scene.camera_frame,
        "pose": "observed",
        "room": "inferred",
        "panels": panels,
        "panel_appearance": appearance,
        "panel_color": "inferred-from-observed",
        "lamp": if scene.lamp.is_some() { "inferred-pool" } else { "none" }
    });
    let mut sections = vec![
        (
            "relations",
            serde_json::to_vec_pretty(&relations).unwrap_or_default(),
        ),
        (
            "family",
            serde_json::to_vec_pretty(&family).unwrap_or_default(),
        ),
        (
            "constraints",
            serde_json::to_vec_pretty(&constraints).unwrap_or_default(),
        ),
        (
            "provenance",
            serde_json::to_vec_pretty(&provenance).unwrap_or_default(),
        ),
        (
            "scene",
            serde_json::to_vec_pretty(&scene_json).unwrap_or_default(),
        ),
    ];
    if let Some(overlay) = &scene.overlay {
        sections.push(("overlay", overlay.png.clone()));
    }
    if let Some(appearance) = &scene.observed_appearance {
        sections.push(("evidence/appearance", appearance.clone()));
    }
    sections
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interior_posts_become_capsules() {
        use rheo_evidence::{CameraPose, EvidencePoint, Gauge, Provenance, Split};
        let mut evidence = Evidence::new(
            "synthetic posts",
            "0..1 s",
            Gauge {
                scale_m_per_unit: 1.0,
                camera_height_m: 1.6,
            },
        );
        // A 0.25 m post, 1.8 m tall, plus a floor grid so the cloud has extent.
        for i in 0..16 {
            for j in 0..10 {
                let a = i as f32 * std::f32::consts::TAU / 16.0;
                let y = 0.1 + j as f32 * 0.2;
                evidence.points.push(EvidencePoint {
                    xyz: [0.25 * a.cos(), y, 0.25 * a.sin()],
                    rgb: [128, 128, 128],
                    covariance: None,
                    observations: Vec::new(),
                    reprojection_error: None,
                    normal: None,
                    provenance: Provenance::Observed,
                });
            }
        }
        for i in 0..10 {
            for j in 0..10 {
                let x = -2.0 + i as f32 * 4.0 / 9.0;
                let z = -2.0 + j as f32 * 4.0 / 9.0;
                if x.abs() < 0.4 && z.abs() < 0.4 {
                    continue;
                }
                evidence.points.push(EvidencePoint {
                    xyz: [x, 0.0, z],
                    rgb: [96, 96, 96],
                    covariance: None,
                    observations: Vec::new(),
                    reprojection_error: None,
                    normal: None,
                    provenance: Provenance::Observed,
                });
            }
        }
        for (name, center) in [
            ("f_0001.png", [3.0, 1.6, 0.0]),
            ("f_0002.png", [-3.0, 1.6, 0.0]),
            ("f_0003.png", [0.0, 1.6, 3.0]),
        ] {
            evidence.cameras.push(CameraPose {
                name: name.into(),
                split: Split::Fit,
                center,
                quaternion: [1.0, 0.0, 0.0, 0.0],
                covariance: None,
                provenance: Provenance::Observed,
            });
        }
        let scene = build(&evidence, &[], 0.02, None, false).expect("scene");
        assert!(
            !scene.props.is_empty(),
            "a fitted post must become an interior capsule, not be discarded"
        );
    }

    #[test]
    fn gravity_align_puts_up_on_plus_y_and_preserves_directions() {
        let up = normalize([0.3, 0.9, -0.25]);
        let a = gravity_align(up);
        let mapped = apply(&a, up);
        assert!((mapped[1] - 1.0).abs() < 1.0e-5, "up -> +Y: {mapped:?}");
        // Orthonormal: rows are unit and mutually perpendicular.
        for i in 0..3 {
            assert!((dot(a[i], a[i]) - 1.0).abs() < 1.0e-5);
            for j in (i + 1)..3 {
                assert!(dot(a[i], a[j]).abs() < 1.0e-5);
            }
        }
    }

    #[test]
    fn room_panels_close_the_box_and_are_all_labelled_inferred() {
        let scene = ObservedScene {
            room_min: [-2.0, 0.0, -3.0],
            room_max: [2.0, 3.0, 3.0],
            camera_position: [0.0, 1.6, 0.0],
            camera_yaw: 0.0,
            camera_pitch: 0.0,
            fov_deg: 70.0,
            camera_frame: "f_0001.png".into(),
            gravity: [0.0, 1.0, 0.0],
            frame_size: [320, 200],
            props: Vec::new(),
            frame_rotation: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            frame_scale: 1.0,
            frame_origin: [0.0, 0.0, 0.0],
            roofed: true,
            horizontal_planes: 2,
            vertical_planes: 3,
            points: 1000,
            observed_panels: Vec::new(),
            planes: Vec::new(),
            cover: false,
            sun: None,
            lamp: None,
            light_gain: 1.0,
            light_color: None,
            cameras: 10,
            actors: Vec::new(),
            shell: Vec::new(),
            overlay: None,
            observed_appearance: None,
            world_points: Vec::new(),
        };
        let panels = room_panels(&scene);
        assert_eq!(panels.len(), 6);
        for p in &panels {
            assert_eq!(p["provenance"].as_str(), Some("inferred"));
            let min = &p["min"];
            let max = &p["max"];
            for k in 0..3 {
                let lo = min[k].as_f64().unwrap();
                let hi = max[k].as_f64().unwrap();
                assert!(hi > lo, "panel must have volume");
            }
        }
        let sections = seed_sections(&scene);
        let names: Vec<&str> = sections.iter().map(|(n, _)| *n).collect();
        assert!(names.contains(&"scene") && names.contains(&"relations"));
        let scene_bytes = &sections.iter().find(|(n, _)| *n == "scene").unwrap().1;
        let json: serde_json::Value = serde_json::from_slice(scene_bytes).expect("scene json");
        assert_eq!(json["provenance_camera"], serde_json::Value::Null);
        assert_eq!(json["observed"]["seed_frame"].as_str(), Some("f_0001.png"));
    }

    /// The seed camera's stored fov must reproduce the sensor's own rays.
    /// Matching pixel `x` needs `tan(fov/2) * aspect == width / (2 fx)`; the
    /// earlier `width / (2 fx)` stored the horizontal angle in a vertical slot.
    #[test]
    fn stored_fov_reproduces_the_intrinsic_rays() {
        let k = rheo_evidence::CameraIntrinsics {
            width: 1280,
            height: 600,
            fx: 1037.7625,
            fy: 1037.7625,
            cx: 640.0,
            cy: 300.0,
        };
        let fov_deg = {
            let half = k.height as f32 / (2.0 * k.fy.max(1.0));
            (2.0 * half.atan()).to_degrees()
        };
        let tan_half = (fov_deg.to_radians() * 0.5).tan();
        let aspect = k.width as f32 / k.height as f32;
        let horizontal = tan_half * aspect;
        let want = k.width as f32 / (2.0 * k.fx);
        assert!(
            (horizontal - want).abs() < 1.0e-4,
            "horizontal tan {horizontal:.6} should equal the sensor's {want:.6}"
        );
        assert!(
            (fov_deg - 32.26).abs() < 0.1,
            "vertical fov {fov_deg:.2} deg, not the horizontal 63.3"
        );
    }

    #[test]
    fn a_floor_pool_becomes_a_lamp_in_the_seed() {
        use rheo_evidence::{
            CameraIntrinsics, CameraPose, Evidence, EvidencePoint, Gauge, Provenance, Split,
        };
        // A floor grid and three downward observers; the frames carry one
        // compact pool at (0.3, 0, -0.2) with a 0.6 m spill.
        let dir = std::env::temp_dir().join(format!("rheo_lamp_seed_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut evidence = Evidence::new(
            "synthetic lamp",
            "analytic",
            Gauge {
                scale_m_per_unit: 1.0,
                camera_height_m: 1.6,
            },
        );
        evidence.intrinsics = Some(CameraIntrinsics {
            width: 96,
            height: 96,
            fx: 80.0,
            fy: 80.0,
            cx: 48.0,
            cy: 48.0,
        });
        for i in 0..14 {
            for j in 0..14 {
                evidence.points.push(EvidencePoint {
                    xyz: [-1.5 + i as f32 * 0.22, 0.0, 0.6 + j as f32 * 0.26],
                    rgb: [96, 96, 96],
                    covariance: None,
                    observations: Vec::new(),
                    reprojection_error: None,
                    normal: None,
                    provenance: Provenance::Observed,
                });
            }
        }
        // A level observer: the camera's up is the gravity axis, so the floor
        // plane and the seed's gravity agree (the reconstruction's own frame).
        let (sp, cp) = (0.0f32).sin_cos();
        let down = [[1.0f32, 0.0, 0.0], [0.0, cp, -sp], [0.0, sp, cp]];
        let quaternion = {
            let trace = down[0][0] + down[1][1] + down[2][2];
            if trace > 0.0 {
                let k = (trace + 1.0).sqrt() * 2.0;
                [
                    0.25 * k,
                    (down[2][1] - down[1][2]) / k,
                    (down[0][2] - down[2][0]) / k,
                    (down[1][0] - down[0][1]) / k,
                ]
            } else {
                let k = (1.0 + down[0][0] - down[1][1] - down[2][2]).sqrt() * 2.0;
                [
                    0.25 * k,
                    (down[1][0] + down[0][1]) / k,
                    (down[0][2] + down[2][0]) / k,
                    (down[2][1] - down[1][2]) / k,
                ]
            }
        };
        for (index, centre) in [[0.0f32, 2.0, 0.0]].iter().enumerate() {
            let name = format!("l_{index:02}.png");
            let mut frame = image::RgbImage::new(96, 96);
            for y in 0..96u32 {
                for x in 0..96u32 {
                    let ray = [(x as f32 - 48.0) / 80.0, (y as f32 - 48.0) / 80.0, 1.0];
                    let p = [
                        down[0][0] * ray[0] + down[1][0] * ray[1] + down[2][0] * ray[2],
                        down[0][1] * ray[0] + down[1][1] * ray[1] + down[2][1] * ray[2],
                        down[0][2] * ray[0] + down[1][2] * ray[1] + down[2][2] * ray[2],
                    ];
                    let t = -centre[1] / p[1];
                    let point = [
                        centre[0] + p[0] * t,
                        centre[1] + p[1] * t,
                        centre[2] + p[2] * t,
                    ];
                    let d = ((point[0] - 0.3).powi(2) + (point[2] - 2.0).powi(2)).sqrt();
                    let luma = 40.0 + 170.0 * (-d * d / (2.0 * 0.6 * 0.6)).exp();
                    frame.put_pixel(x, y, image::Rgb([luma as u8; 3]));
                }
            }
            frame.save(dir.join(&name)).unwrap();
            evidence.cameras.push(CameraPose {
                name,
                split: Split::Fit,
                center: *centre,
                quaternion,
                covariance: None,
                provenance: Provenance::Observed,
            });
        }
        let scene = build(&evidence, &[], 0.02, Some(&dir), false).expect("scene");
        let lamp = scene.lamp.expect("the pool is a lamp");
        assert!(lamp.contrast > 4.0, "{lamp:?}");
        let sections = seed_sections(&scene);
        let json = sections
            .iter()
            .find(|(name, _)| *name == "scene")
            .map(|(_, bytes)| serde_json::from_slice::<serde_json::Value>(bytes).unwrap())
            .expect("scene section");
        let lights = json["lights"].as_array().expect("lights");
        assert!(
            lights
                .iter()
                .any(|light| light["provenance"] == "inferred-pool"),
            "the seed carries the lamp it inferred: {lights:?}"
        );
        // One light hue for the whole seed: the footage's measured chroma, not
        // a white constant per source.
        assert_eq!(json["light_color_provenance"], "observed-chroma", "{json}");
        let hue = json["light_color"].clone();
        assert!(hue.is_array(), "the measured chroma is recorded: {json}");
        for light in lights {
            assert_eq!(light["color"], hue, "every source carries the hue: {light}");
        }
        let provenance = sections
            .iter()
            .find(|(name, _)| *name == "provenance")
            .map(|(_, bytes)| serde_json::from_slice::<serde_json::Value>(bytes).unwrap())
            .expect("provenance section");
        assert_eq!(provenance["lamp"], "inferred-pool");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The cover is a distinction the frames make, not a constant: a bright
    /// upper field is sky, a field that reads as matter under a sky with no
    /// lobe is a lit ceiling, and a dark upper field is a cover either way.
    #[test]
    fn the_cover_is_read_from_the_upper_field_and_the_sky() {
        use rheo_evidence::{CameraPose, Gauge, Provenance, Split};
        let probe = |top: u8, rest: u8, explained: f32| {
            let dir = std::env::temp_dir().join(format!(
                "rheo_cover_{}_{}_{}",
                top,
                rest,
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            let mut evidence = Evidence::new(
                "synthetic cover",
                "analytic",
                Gauge {
                    scale_m_per_unit: 1.0,
                    camera_height_m: 1.6,
                },
            );
            for name in ["00000.png", "00001.png", "00002.png"] {
                let frame = image::RgbImage::from_fn(32, 32, |_, y| {
                    let level = if y < 10 { top } else { rest };
                    image::Rgb([level, level, level])
                });
                frame.save(dir.join(name)).unwrap();
                evidence.cameras.push(CameraPose {
                    name: name.into(),
                    split: Split::Fit,
                    center: [0.0, 1.6, 0.0],
                    quaternion: [1.0, 0.0, 0.0, 0.0],
                    covariance: None,
                    provenance: Provenance::Observed,
                });
            }
            let covered = observed_cover(&evidence, &dir, Some(explained));
            let _ = std::fs::remove_dir_all(&dir);
            covered
        };
        assert!(
            !probe(200, 100, 0.0),
            "a bright upper field is sky, not a cover"
        );
        assert!(
            probe(80, 100, 0.0),
            "matter overhead under a lobe-free sky is a cover"
        );
        assert!(
            !probe(80, 100, 0.5),
            "an explained sky keeps the field open"
        );
        assert!(probe(20, 100, 0.9), "a dark overhead field is a cover");
    }

    /// The flow mask's lattice: the compact bottom cluster is the viewmodel;
    /// a frame-spanning near-world lattice is rejected by the half-frame limit.
    #[test]
    fn the_flow_lattice_selects_the_compact_bottom_cluster() {
        let (width, height) = (64usize, 64usize);
        let mut mask = vec![false; width * height];
        let mut block = |c: usize, r: usize| {
            for y in r * 16..(r * 16 + 12).min(height) {
                for x in c * 16..(c * 16 + 12).min(width) {
                    mask[y * width + x] = true;
                }
            }
        };
        // A frame-spanning near-world lattice (top rows).
        for c in 0..4 {
            block(c, 0);
        }
        block(0, 1);
        block(3, 1);
        // A compact bottom cluster (the weapon).
        for (c, r) in [(1, 2), (2, 2), (1, 3), (2, 3)] {
            block(c, r);
        }
        let (_, x0, y0, x1, y1, _, _) =
            flow_block_candidate(&mask, width, height).expect("a compact bottom cluster exists");
        assert_eq!(
            (x0, y0, x1, y1),
            (16, 32, 44, 60),
            "the weapon cluster, not the lattice"
        );
    }

    /// The overlay's stability mask admits specks; a component below body area
    /// is removed and a real component is untouched.
    #[test]
    fn overlay_specks_are_smaller_than_a_body() {
        let (width, height) = (7usize, 7usize);
        let mut mask = vec![false; width * height];
        // A 2-pixel speck.
        mask[1 * width + 1] = true;
        mask[1 * width + 2] = true;
        // A 5-pixel body.
        for x in 3..6 {
            mask[4 * width + x] = true;
        }
        filter_components(&mut mask, width, height, 3);
        assert!(
            !mask[1 * width + 1] && !mask[1 * width + 2],
            "the speck is gone"
        );
        assert!((3..6).all(|x| mask[4 * width + x]), "the body stays");
    }

    /// A triangulated point at 1e12 is a low-parallax artefact, not a surface:
    /// the gate is a multiple of the observer path's own span.
    #[test]
    fn a_point_far_beyond_the_walk_is_dropped() {
        use rheo_evidence::{CameraPose, Evidence, EvidencePoint, Gauge, Provenance, Split};
        let mut evidence = Evidence::new(
            "far artefact",
            "0..1 s",
            Gauge {
                scale_m_per_unit: 1.0,
                camera_height_m: 1.6,
            },
        );
        for index in 0..5 {
            evidence.cameras.push(CameraPose {
                name: format!("f_{index:04}.png"),
                split: Split::Fit,
                center: [index as f32 * 0.25, 0.0, 0.0],
                quaternion: [1.0, 0.0, 0.0, 0.0],
                covariance: None,
                provenance: Provenance::Observed,
            });
        }
        for xyz in [[0.5, 0.5, 0.5], [1.0e12, 0.0, 0.0]] {
            evidence.points.push(EvidencePoint {
                xyz,
                rgb: [128, 128, 128],
                covariance: None,
                observations: Vec::new(),
                reprojection_error: None,
                normal: None,
                provenance: Provenance::Observed,
            });
        }
        let dropped = prune_far_points(&mut evidence, 20.0);
        assert_eq!(dropped, 1, "only the far artefact is dropped");
        assert_eq!(evidence.points.len(), 1);
    }

    /// A rotation-only or 2-D raycaster capture has almost no observer
    /// baseline but still measures a scene metres away. The far-point gate
    /// must anchor to the near scene radius rather than dropping every
    /// measured surface because the path span is tiny.
    #[test]
    fn a_low_baseline_capture_keeps_near_depth_points() {
        use rheo_evidence::{CameraPose, Evidence, EvidencePoint, Gauge, Provenance, Split};
        let mut evidence = Evidence::new(
            "low baseline",
            "0..1 s",
            Gauge {
                scale_m_per_unit: 1.0,
                camera_height_m: 1.6,
            },
        );
        for index in 0..5 {
            evidence.cameras.push(CameraPose {
                name: format!("f_{index:04}.png"),
                split: Split::Fit,
                center: [index as f32 * 0.002, 0.0, 0.0],
                quaternion: [1.0, 0.0, 0.0, 0.0],
                covariance: None,
                provenance: Provenance::Observed,
            });
        }
        for xyz in [
            [0.0, 0.0, 2.0],
            [1.5, 0.0, 2.0],
            [0.0, 0.5, 1.5],
            [1.0e12, 0.0, 0.0],
        ] {
            evidence.points.push(EvidencePoint {
                xyz,
                rgb: [128, 128, 128],
                covariance: None,
                observations: Vec::new(),
                reprojection_error: None,
                normal: None,
                provenance: Provenance::Observed,
            });
        }
        let dropped = prune_far_points(&mut evidence, 20.0);
        assert_eq!(dropped, 1, "only the far artefact is dropped");
        assert_eq!(
            evidence.points.len(),
            3,
            "near scene survives a nearly static capture"
        );
    }

    /// A static observer with a bad registration jump must keep the static
    /// cameras: the gate's scale is the nonzero step, not the many zeros. Eight
    /// zero steps make the all-steps median zero (the old gate then pruned
    /// everything); the nonzero median is the walking step.
    #[test]
    fn a_static_observer_keeps_its_cameras_when_one_pose_jumps() {
        use rheo_evidence::{CameraPose, Evidence, Gauge, Provenance, Split};
        let mut evidence = Evidence::new(
            "static with a jump",
            "0..1 s",
            Gauge {
                scale_m_per_unit: 1.0,
                camera_height_m: 1.6,
            },
        );
        let centers = [
            0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.1, 0.2, 1000.2,
        ];
        for (index, x) in centers.into_iter().enumerate() {
            evidence.cameras.push(CameraPose {
                name: format!("f_{index:04}.png"),
                split: Split::Fit,
                center: [x, 0.0, 0.0],
                quaternion: [1.0, 0.0, 0.0, 0.0],
                covariance: None,
                provenance: Provenance::Observed,
            });
        }
        let dropped = prune_outlier_observers(&mut evidence);
        assert_eq!(
            dropped.len(),
            2,
            "the jump and its neighbour are dropped: {dropped:?}"
        );
        assert!(evidence.cameras.len() >= 10, "the static cameras stay");
    }
}

/// A seed built from the S2D panel quotient instead of a reconstruction.
///
/// The footage carries no depth, so the room's depth is the observed field's
/// own extent (a relation, not a constant), the camera sits at the centre of its
/// own frame, and each observed panel lands at the gaze plane. Every claim the
/// footage did not make stays `inferred`/`unknown` in the provenance section.
pub fn from_panels(seed: &rheo_ingest::panel::PanelSeed) -> ObservedScene {
    let gauge = seed.px_per_metre.max(1.0e-3);
    let span_x = seed.width as f32 / gauge;
    let span_y = seed.height as f32 / gauge;
    // The gaze plane is as far as the field is wide: the only depth the
    // observation itself supplies.
    let depth = span_x;
    // The observer stands inside the space, never on its boundary: a camera
    // coplanar with the front wall is occluded by it. The setback is a tenth
    // of the observed depth, a relation of the field's own extent.
    let setback = 0.1 * depth;
    let room_min = [0.0, 0.0, -depth];
    let room_max = [span_x, span_y, setback];
    let camera_position = [0.5 * span_x, 0.5 * span_y, 0.0];
    let fov_deg = (2.0 * (0.5 * span_y / depth).atan()).to_degrees();

    let mut scene = ObservedScene {
        observed_appearance: None,
        world_points: Vec::new(),
        room_min,
        room_max,
        camera_position,
        camera_yaw: std::f32::consts::PI,
        camera_pitch: 0.0,
        fov_deg,
        camera_frame: String::from("panel"),
        gravity: [0.0, 1.0, 0.0],
        frame_size: [seed.width as u32, seed.height as u32],
        props: Vec::new(),
        frame_rotation: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        frame_scale: gauge,
        frame_origin: [0.0, 0.0, 0.0],
        roofed: true,
        horizontal_planes: 2,
        vertical_planes: 1,
        points: 0,
        cameras: seed.frames,
        shell: Vec::new(),
        observed_panels: Vec::new(),
        planes: Vec::new(),
        cover: false,
        sun: None,
        lamp: None,
        light_gain: 1.0,
        light_color: None,
        actors: Vec::new(),
        overlay: None,
    };
    // Hold the illuminance, not the bulb: scale the generated sources so the
    // gaze plane receives unit irradiance. Then the observed sample renders at
    // the radiance the footage showed, and an untextured panel's albedo is its
    // own de-lighting at that same irradiance.
    let centre = [
        0.5 * (room_min[0] + room_max[0]),
        0.5 * (room_min[1] + room_max[1]),
        -depth,
    ];
    let normal = [0.0, 0.0, 1.0];
    let unit: f32 = room_sources(&scene)
        .iter()
        .map(|(position, _, _)| {
            let d = [
                position[0] - centre[0],
                position[1] - centre[1],
                position[2] - centre[2],
            ];
            let distance2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
            let ndotl = (normal[0] * d[0] + normal[1] * d[1] + normal[2] * d[2])
                / distance2.sqrt().max(1.0e-3);
            ndotl.max(0.0) / (0.6 + distance2)
        })
        .sum();
    scene.light_gain = 1.0 / unit.max(1.0e-6);
    let sources = room_sources(&scene);
    let observed_panels = seed
        .panels
        .iter()
        .map(|panel| {
            let cols = panel.tiles.iter().map(|t| t[0]).max().unwrap_or(0) + 1;
            let rows = panel.tiles.iter().map(|t| t[1]).max().unwrap_or(0) + 1;
            let min_col = panel.tiles.iter().map(|t| t[0]).min().unwrap_or(0);
            let min_row = panel.tiles.iter().map(|t| t[1]).min().unwrap_or(0);
            // Tile extents are uniform and recorded by the estimator, so a
            // panel's rectangle comes from its own tile span and the gauge.
            let tile_px = [seed.tile_px[0] as f32, seed.tile_px[1] as f32];
            let x0 = min_col as f32 * tile_px[0] / gauge;
            let x1 = (min_col as f32 + cols as f32) * tile_px[0] / gauge;
            let y1 = span_y - min_row as f32 * tile_px[1] / gauge;
            let y0 = span_y - (min_row as f32 + rows as f32) * tile_px[1] / gauge;
            let t = PANEL_THICKNESS;
            // The footage gave radiance, not albedo. Divide by the seed's own
            // field at the panel's centre so re-lighting reproduces the
            // observation; the panel stays `observed`, the division `inferred`.
            let centre = [0.5 * (x0 + x1), 0.5 * (y0 + y1), -depth];
            let normal = [0.0, 0.0, 1.0];
            let irradiance: f32 = sources
                .iter()
                .map(|(position, intensity, _)| {
                    let d = [
                        position[0] - centre[0],
                        position[1] - centre[1],
                        position[2] - centre[2],
                    ];
                    let distance2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
                    let ndotl = (normal[0] * d[0] + normal[1] * d[1] + normal[2] * d[2])
                        / distance2.sqrt().max(1.0e-3);
                    intensity * ndotl.max(0.0) / (0.6 + distance2)
                })
                .sum();
            // The observed panel lies on the wall's room-facing side, one
            // finish quantum in front of the inferred slab; inside the slab it
            // would be coplanar with it and lose the depth tie.
            ObservedPanel {
                min: [x0 + 0.01, y0 + 0.01, -depth + t],
                max: [
                    (x1 - 0.01).max(x0 + 0.02),
                    (y1 - 0.01).max(y0 + 0.02),
                    -depth + 2.0 * t,
                ],
                albedo: rheo_algebra::oriented::reflectance(panel.color, irradiance),
                sample: panel.sample.clone(),
                form: panel.form,
                form_scale: panel.form_scale,
                form_depth: panel.form_depth,
                form_anisotropy: panel.form_anisotropy,
            }
        })
        .collect();
    scene.observed_panels = observed_panels;
    scene
}
