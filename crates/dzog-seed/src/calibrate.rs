//! Per-view depth scale calibration from multi-view range consensus.
//!
//! Monocular metric depth carries a per-view multiplicative bias: two views
//! of the same surface disagree by a scale ratio. We solve one log-scale per
//! view over a nearest-neighbour view graph (mean-zero gauge, robust Huber
//! weights) and apply it to the dense ranges. No pixels are warped and the
//! pose/world frame is unchanged; only the relative range gauge of each view
//! is aligned to the others.

use std::collections::{BTreeMap, BTreeSet};

use crate::evidence::{
    DepthView, ObservedView, alpha_observed_at, camera_basis, camera_ray_at, parse_dnsv, parse_obsv,
};

/// Calibration parameters. Defaults are dimensionless capture settings, not
/// per-game constants.
#[derive(Clone, Debug)]
pub struct CalibrationOptions {
    /// Nearest camera poses considered for each view.
    pub max_neighbors: usize,
    /// Dense-pixel stride sampled per view.
    pub stride: usize,
    /// Minimum projected samples for a pair to vote.
    pub min_overlap: usize,
    /// Plausible relative range ratios (dimensionless).
    pub ratio_min: f32,
    pub ratio_max: f32,
    /// Huber threshold on log-scale pair residual.
    pub huber_delta: f32,
    /// IRLS passes.
    pub iterations: usize,
}

impl Default for CalibrationOptions {
    fn default() -> Self {
        Self {
            max_neighbors: 3,
            stride: 2,
            min_overlap: 64,
            ratio_min: 0.25,
            ratio_max: 4.0,
            huber_delta: 0.05,
            iterations: 3,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct CalibrationReport {
    pub views: usize,
    pub pairs: usize,
    pub edges_used: usize,
    pub components: usize,
    pub scale_min: f32,
    pub scale_max: f32,
    /// Median |log ratio| before calibration.
    pub before_median_abs_log_ratio: f32,
    /// Median |log(s_b/s_a) - log ratio| after calibration.
    pub median_abs_log_residual: f32,
    pub rms_log_residual: f32,
}

#[derive(Clone, Debug)]
pub struct DepthCalibration {
    /// Multiplicative scale per view name (`calibrated = scale * dense`).
    pub scales: BTreeMap<String, f32>,
    pub report: CalibrationReport,
}

#[derive(Clone, Copy, Debug)]
struct Edge {
    a: usize,
    b: usize,
    log_ratio: f64,
    base_weight: f64,
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn sample_depth_bilinear(depth: &DepthView, fx: f32, fy: f32) -> Option<f32> {
    if !fx.is_finite() || !fy.is_finite() || depth.width == 0 || depth.height == 0 {
        return None;
    }
    let w = depth.width as usize;
    let h = depth.height as usize;
    let x = fx.clamp(0.0, w as f32 - 1.0);
    let y = fy.clamp(0.0, h as f32 - 1.0);
    let x0 = x.floor() as usize;
    let y0 = y.floor() as usize;
    let x1 = (x0 + 1).min(w - 1);
    let y1 = (y0 + 1).min(h - 1);
    let tx = x - x0 as f32;
    let ty = y - y0 as f32;
    let at = |ix: usize, iy: usize| depth.depth[iy * w + ix];
    let a = at(x0, y0) * (1.0 - tx) + at(x1, y0) * tx;
    let b = at(x0, y1) * (1.0 - tx) + at(x1, y1) * tx;
    let value = a * (1.0 - ty) + b * ty;
    if value.is_finite() && value > 0.0 {
        Some(value)
    } else {
        None
    }
}

/// Median log(z_projected / z_measured_B) over A's dense samples projected into
/// B. Uses axial depth (camera forward component), matching `camera_ray` and
/// `DNSV`.
fn pair_log_ratio(
    view_a: &ObservedView,
    depth_a: &DepthView,
    view_b: &ObservedView,
    depth_b: &DepthView,
    options: &CalibrationOptions,
) -> Option<(f64, usize)> {
    if depth_a.width == 0 || depth_a.height == 0 || depth_b.width == 0 || depth_b.height == 0 {
        return None;
    }
    let (fwd_a, _, _) = camera_basis(view_a);
    let (fwd_b, right_b, up_b) = camera_basis(view_b);
    let tan_half_b = (0.5 * view_b.fov_deg.to_radians()).tan();
    let aspect_b = view_b.width as f32 / view_b.height.max(1) as f32;
    if !tan_half_b.is_finite() || tan_half_b <= 1.0e-6 {
        return None;
    }
    let dw = depth_a.width as usize;
    let dh = depth_a.height as usize;
    let stride = options.stride.max(1);
    let mut logs: Vec<f32> = Vec::new();
    for iy in (0..dh).step_by(stride) {
        let py_a = (iy as f32 + 0.5) * view_a.height as f32 / dh as f32;
        for ix in (0..dw).step_by(stride) {
            let depth = depth_a.depth[iy * dw + ix];
            if !depth.is_finite() || depth <= 0.05 || depth > 1.0e4 {
                continue;
            }
            let px_a = (ix as f32 + 0.5) * view_a.width as f32 / dw as f32;
            if !alpha_observed_at(view_a, px_a, py_a) {
                continue;
            }
            let ray = camera_ray_at(view_a, px_a, py_a);
            let denominator = dot(ray, fwd_a).max(1.0e-4);
            let dir = [
                ray[0] / denominator,
                ray[1] / denominator,
                ray[2] / denominator,
            ];
            let point = [
                view_a.position[0] + dir[0] * depth,
                view_a.position[1] + dir[1] * depth,
                view_a.position[2] + dir[2] * depth,
            ];
            if point.iter().any(|value| !value.is_finite()) {
                continue;
            }
            let delta = [
                point[0] - view_b.position[0],
                point[1] - view_b.position[1],
                point[2] - view_b.position[2],
            ];
            let z = dot(delta, fwd_b);
            if z <= 0.05 || !z.is_finite() {
                continue;
            }
            let sx = dot(delta, right_b) / (z * tan_half_b * aspect_b);
            let sy = dot(delta, up_b) / (z * tan_half_b);
            let px_b = (sx * 0.5 + 0.5) * view_b.width as f32;
            let py_b = (0.5 - sy * 0.5) * view_b.height as f32;
            if px_b < 0.0
                || py_b < 0.0
                || px_b >= view_b.width as f32
                || py_b >= view_b.height as f32
            {
                continue;
            }
            if !alpha_observed_at(view_b, px_b, py_b) {
                continue;
            }
            let fx = (px_b / view_b.width as f32) * depth_b.width as f32 - 0.5;
            let fy = (py_b / view_b.height as f32) * depth_b.height as f32 - 0.5;
            let Some(measured) = sample_depth_bilinear(depth_b, fx, fy) else {
                continue;
            };
            let ratio = z / measured;
            if !ratio.is_finite() || !(options.ratio_min..=options.ratio_max).contains(&ratio) {
                continue;
            }
            logs.push(ratio.ln());
        }
    }
    if logs.len() < options.min_overlap {
        return None;
    }
    logs.sort_unstable_by(f32::total_cmp);
    let mid = logs.len() / 2;
    let median = if logs.len() % 2 == 0 {
        0.5 * (logs[mid - 1] as f64 + logs[mid] as f64)
    } else {
        logs[mid] as f64
    };
    Some((median, logs.len()))
}

fn solve_linear(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for col in 0..n {
        let mut pivot = col;
        for row in col + 1..n {
            if a[row][col].abs() > a[pivot][col].abs() {
                pivot = row;
            }
        }
        if a[pivot][col].abs() < 1.0e-12 {
            return None;
        }
        if pivot != col {
            a.swap(pivot, col);
            b.swap(pivot, col);
        }
        let pv = a[col][col];
        for row in col + 1..n {
            let factor = a[row][col] / pv;
            if factor == 0.0 {
                continue;
            }
            for c in col..n {
                a[row][c] -= factor * a[col][c];
            }
            b[row] -= factor * b[col];
        }
    }
    let mut x = vec![0.0f64; n];
    for i in (0..n).rev() {
        let mut sum = b[i];
        for j in i + 1..n {
            sum -= a[i][j] * x[j];
        }
        x[i] = sum / a[i][i];
    }
    if x.iter().all(|value| value.is_finite()) {
        Some(x)
    } else {
        None
    }
}

/// Solve log-scale `x_b - x_a = log_ratio` over one connected component with
/// mean-zero gauge and robust Huber weights.
fn solve_component(nodes: &[usize], edges: &[Edge], options: &CalibrationOptions) -> Option<Vec<f64>> {
    let k = nodes.len();
    if k < 2 || edges.is_empty() {
        return None;
    }
    let local: BTreeMap<usize, usize> = nodes
        .iter()
        .enumerate()
        .map(|(i, global)| (*global, i))
        .collect();
    let mut weights: Vec<f64> = edges.iter().map(|edge| edge.base_weight).collect();
    let mut last: Option<Vec<f64>> = None;
    for iteration in 0..options.iterations.max(1) {
        let mut m = vec![vec![0.0f64; k]; k];
        let mut rhs = vec![0.0f64; k];
        for (edge, weight) in edges.iter().zip(weights.iter().copied()) {
            let (Some(&ia), Some(&ib)) = (local.get(&edge.a), local.get(&edge.b)) else {
                continue;
            };
            m[ia][ia] += weight;
            m[ib][ib] += weight;
            m[ia][ib] -= weight;
            m[ib][ia] -= weight;
            rhs[ia] -= weight * edge.log_ratio;
            rhs[ib] += weight * edge.log_ratio;
        }
        let mut aug = vec![vec![0.0f64; k + 1]; k + 1];
        let mut b = vec![0.0f64; k + 1];
        for row in 0..k {
            aug[row][..k].copy_from_slice(&m[row]);
            aug[row][k] = 1.0;
            aug[k][row] = 1.0;
            b[row] = rhs[row];
        }
        let solution = solve_linear(aug, b)?;
        let x: Vec<f64> = solution[..k].to_vec();
        last = Some(x.clone());
        if iteration + 1 >= options.iterations.max(1) {
            break;
        }
        let mut changed = false;
        for (edge, weight) in edges.iter().zip(weights.iter_mut()) {
            let (Some(&ia), Some(&ib)) = (local.get(&edge.a), local.get(&edge.b)) else {
                continue;
            };
            let residual = (x[ib] - x[ia] - edge.log_ratio).abs();
            let delta = options.huber_delta.max(1.0e-6) as f64;
            let huber = if residual <= delta {
                1.0
            } else {
                delta / residual
            };
            let next = edge.base_weight * huber;
            if (next - *weight).abs() > 1.0e-9 {
                changed = true;
                *weight = next;
            }
        }
        if !changed {
            break;
        }
    }
    last
}

fn median_abs(values: &mut Vec<f64>) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_unstable_by(|a, b| a.abs().total_cmp(&b.abs()));
    values[values.len() / 2].abs()
}

/// Metres per dense range unit from the bundle's scene frame.
pub fn bundle_depth_scale(bundle: &[u8]) -> Option<f32> {
    let scene = rheo_bundle::read_section(bundle, "scene").ok()?;
    let value: serde_json::Value = serde_json::from_slice(&scene).ok()?;
    value
        .get("frame_scale")
        .and_then(|value| value.as_f64())
        .map(|value| value as f32)
        .filter(|value| value.is_finite() && *value > 0.0)
}

/// Scale all finite dense ranges by a constant (scene frame or world gauge).
pub fn scale_depth_views(depths: &mut BTreeMap<String, DepthView>, scale: f32) {
    if !scale.is_finite() || scale <= 0.0 || (scale - 1.0).abs() <= 1.0e-7 {
        return;
    }
    for view in depths.values_mut() {
        for value in &mut view.depth {
            if value.is_finite() {
                *value *= scale;
            }
        }
    }
}

/// Parse one bundle's OBSV/DNSV, scale to world units, and calibrate per-view
/// depth scales. Diagnostic entry point; the enfolder uses the same functions.
pub fn calibrate_bundle(bundle: &[u8]) -> Result<DepthCalibration, String> {
    let appearance = rheo_bundle::read_section(bundle, "evidence/appearance")
        .map_err(|error| format!("seed: no evidence/appearance section: {error}"))?;
    let dense = rheo_bundle::read_section(bundle, "evidence/dense")
        .map_err(|error| format!("seed: no evidence/dense section: {error}"))?;
    let views = parse_obsv(&appearance)?;
    let mut depths = parse_dnsv(&dense)?;
    scale_depth_views(&mut depths, bundle_depth_scale(bundle).unwrap_or(1.0));
    Ok(calibrate_depths(&views, &depths))
}

/// Solve per-view multiplicative depth scales from pairwise range consensus.
pub fn calibrate_depths(
    views: &[ObservedView],
    depths: &BTreeMap<String, DepthView>,
) -> DepthCalibration {
    calibrate_depths_with_options(views, depths, &CalibrationOptions::default())
}

pub fn calibrate_depths_with_options(
    views: &[ObservedView],
    depths: &BTreeMap<String, DepthView>,
    options: &CalibrationOptions,
) -> DepthCalibration {
    let items: Vec<(&ObservedView, &DepthView)> = views
        .iter()
        .filter_map(|view| depths.get(&view.name).map(|depth| (view, depth)))
        .collect();
    let mut scales: BTreeMap<String, f32> = depths.keys().map(|name| (name.clone(), 1.0)).collect();
    let mut report = CalibrationReport {
        views: items.len(),
        ..Default::default()
    };
    if items.len() < 2 {
        report.scale_min = 1.0;
        report.scale_max = 1.0;
        return DepthCalibration { scales, report };
    }
    // Nearest-neighbour camera pose graph: capture order is not assumed.
    let mut pairs: BTreeSet<(usize, usize)> = BTreeSet::new();
    for i in 0..items.len() {
        let mut order: Vec<(f32, usize)> = (0..items.len())
            .filter(|&j| j != i)
            .map(|j| {
                let a = items[i].0.position;
                let b = items[j].0.position;
                let dx = a[0] - b[0];
                let dy = a[1] - b[1];
                let dz = a[2] - b[2];
                (dx * dx + dy * dy + dz * dz, j)
            })
            .collect();
        order.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        for &(_, j) in order.iter().take(options.max_neighbors) {
            let pair = if i < j { (i, j) } else { (j, i) };
            pairs.insert(pair);
        }
    }
    report.pairs = pairs.len();
    let mut edges: Vec<Edge> = Vec::new();
    for &(a, b) in &pairs {
        let forward = pair_log_ratio(items[a].0, items[a].1, items[b].0, items[b].1, options);
        let reverse = pair_log_ratio(items[b].0, items[b].1, items[a].0, items[a].1, options);
        let (log_ratio, overlap) = match (forward, reverse) {
            (Some((lf, nf)), Some((lr, nr))) => (0.5 * (lf - lr), nf + nr),
            (Some((lf, nf)), None) => (lf, nf),
            (None, Some((lr, nr))) => (-lr, nr),
            (None, None) => continue,
        };
        if !log_ratio.is_finite() {
            continue;
        }
        edges.push(Edge {
            a,
            b,
            log_ratio,
            base_weight: (overlap as f64).min(4096.0).sqrt(),
        });
    }
    report.edges_used = edges.len();
    if edges.is_empty() {
        report.scale_min = 1.0;
        report.scale_max = 1.0;
        return DepthCalibration { scales, report };
    }
    // Connected components; every component gets its own mean-zero gauge.
    let mut adjacent: Vec<Vec<usize>> = vec![Vec::new(); items.len()];
    for edge in &edges {
        adjacent[edge.a].push(edge.b);
        adjacent[edge.b].push(edge.a);
    }
    let mut visited = vec![false; items.len()];
    let mut log_scales = vec![0.0f64; items.len()];
    for start in 0..items.len() {
        if visited[start] {
            continue;
        }
        let mut component = Vec::new();
        let mut queue = std::collections::VecDeque::new();
        queue.push_back(start);
        visited[start] = true;
        while let Some(node) = queue.pop_front() {
            component.push(node);
            for &next in &adjacent[node] {
                if !visited[next] {
                    visited[next] = true;
                    queue.push_back(next);
                }
            }
        }
        if component.len() < 2 {
            continue;
        }
        component.sort_unstable();
        let member: BTreeSet<usize> = component.iter().copied().collect();
        let component_edges: Vec<Edge> = edges
            .iter()
            .copied()
            .filter(|edge| member.contains(&edge.a) && member.contains(&edge.b))
            .collect();
        if component_edges.is_empty() {
            continue;
        }
        report.components += 1;
        if let Some(solution) = solve_component(&component, &component_edges, options) {
            for (slot, &node) in component.iter().enumerate() {
                log_scales[node] = solution[slot];
            }
        }
    }
    for (item, &log_scale) in items.iter().zip(log_scales.iter()) {
        scales.insert(item.0.name.clone(), log_scale.exp() as f32);
    }
    let min_scale = scales.values().copied().fold(f32::INFINITY, f32::min);
    let max_scale = scales.values().copied().fold(f32::NEG_INFINITY, f32::max);
    report.scale_min = min_scale;
    report.scale_max = max_scale;
    let mut before: Vec<f64> = edges.iter().map(|edge| edge.log_ratio).collect();
    let mut residuals: Vec<f64> = edges
        .iter()
        .map(|edge| log_scales[edge.b] - log_scales[edge.a] - edge.log_ratio)
        .collect();
    report.before_median_abs_log_ratio = median_abs(&mut before) as f32;
    report.median_abs_log_residual = median_abs(&mut residuals) as f32;
    let rms = residuals
        .iter()
        .map(|value| value * value)
        .sum::<f64>()
        / residuals.len().max(1) as f64;
    report.rms_log_residual = rms.sqrt() as f32;
    DepthCalibration { scales, report }
}

/// Apply solved scales in place to finite dense ranges.
pub fn apply_depth_calibration(
    depths: &mut BTreeMap<String, DepthView>,
    scales: &BTreeMap<String, f32>,
) {
    for (name, view) in depths.iter_mut() {
        let Some(&scale) = scales.get(name) else {
            continue;
        };
        if !scale.is_finite() || scale <= 0.0 || (scale - 1.0).abs() <= 1.0e-7 {
            continue;
        }
        for value in &mut view.depth {
            if value.is_finite() {
                *value *= scale;
            }
        }
    }
}

/// Calibrate and apply in one call, returning the report.
pub fn calibrate_and_apply(
    views: &[ObservedView],
    depths: &mut BTreeMap<String, DepthView>,
) -> CalibrationReport {
    let calibration = calibrate_depths(views, depths);
    apply_depth_calibration(depths, &calibration.scales);
    calibration.report
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::evidence::lift_depth;

    fn view(name: &str, position: [f32; 3], yaw: f32, pitch: f32, size: u32) -> ObservedView {
        ObservedView {
            name: name.into(),
            position,
            yaw,
            pitch,
            fov_deg: 60.0,
            roll: 0.0,
            width: size,
            height: size,
            rgb: vec![[128; 3]; (size * size) as usize],
            alpha: vec![255; (size * size) as usize],
        }
    }

    fn uniform_depth(size: u32, value: f32) -> DepthView {
        DepthView {
            width: size,
            height: size,
            depth: vec![value; (size * size) as usize],
        }
    }

    #[test]
    fn recovers_relative_scale_between_two_views() {
        let size = 32;
        let views = vec![
            view("a", [0.0, 0.0, 0.0], 0.0, 0.0, size),
            view("b", [0.2, 0.0, 0.0], 0.0, 0.0, size),
        ];
        let mut depths = BTreeMap::new();
        depths.insert("a".into(), uniform_depth(size, 3.0));
        depths.insert("b".into(), uniform_depth(size, 3.75));
        let calibration = calibrate_depths(&views, &depths);
        assert_eq!(calibration.report.edges_used, 1);
        assert!(calibration.report.scale_min < 1.0);
        assert!(calibration.report.scale_max > 1.0);
        let sa = calibration.scales["a"];
        let sb = calibration.scales["b"];
        assert!((sa / sb - 1.25).abs() < 0.02, "scales {sa} {sb}");
        assert!(calibration.report.median_abs_log_residual < 0.02);
        let mut calibrated = depths.clone();
        apply_depth_calibration(&mut calibrated, &calibration.scales);
        let da = calibrated["a"].depth[0];
        let db = calibrated["b"].depth[0];
        assert!((da - db).abs() < 0.02 * da, "calibrated {da} {db}");
    }

    #[test]
    fn three_views_with_known_scales_align() {
        let size = 24;
        let views = vec![
            view("a", [0.0, 0.0, 0.0], 0.0, 0.0, size),
            view("b", [0.15, 0.0, 0.0], 0.0, 0.0, size),
            view("c", [0.3, 0.0, 0.0], 0.0, 0.0, size),
        ];
        let mut depths = BTreeMap::new();
        depths.insert("a".into(), uniform_depth(size, 4.0));
        depths.insert("b".into(), uniform_depth(size, 5.0));
        depths.insert("c".into(), uniform_depth(size, 3.2));
        let calibration = calibrate_depths(&views, &depths);
        assert!(calibration.report.edges_used >= 2);
        let mut calibrated = depths.clone();
        apply_depth_calibration(&mut calibrated, &calibration.scales);
        let values: Vec<f32> = ["a", "b", "c"]
            .iter()
            .map(|name| calibrated[*name].depth[0])
            .collect();
        let mean = values.iter().sum::<f32>() / values.len() as f32;
        for value in &values {
            assert!((*value - mean).abs() < 0.03 * mean, "values {values:?}");
        }
    }

    #[test]
    fn no_overlap_keeps_identity_scales() {
        let size = 16;
        let views = vec![
            view("a", [0.0, 0.0, 0.0], 0.0, 0.0, size),
            view("b", [0.0, 0.0, 0.0], std::f32::consts::PI, 0.0, size),
        ];
        let mut depths = BTreeMap::new();
        depths.insert("a".into(), uniform_depth(size, 2.0));
        depths.insert("b".into(), uniform_depth(size, 3.0));
        let calibration = calibrate_depths(&views, &depths);
        assert_eq!(calibration.report.edges_used, 0);
        assert_eq!(calibration.scales["a"], 1.0);
        assert_eq!(calibration.scales["b"], 1.0);
    }

    #[test]
    fn masked_pixels_do_not_vote() {
        let size = 16;
        let mut a = view("a", [0.0; 3], 0.0, 0.0, size);
        a.alpha.fill(0);
        let b = view("b", [0.0; 3], 0.0, 0.0, size);
        let views = vec![a, b];
        let mut depths = BTreeMap::new();
        depths.insert("a".into(), uniform_depth(size, 2.0));
        depths.insert("b".into(), uniform_depth(size, 4.0));
        let calibration = calibrate_depths(&views, &depths);
        assert_eq!(calibration.report.edges_used, 0);
    }

    #[test]
    fn lifted_synthetic_depth_round_trips() {
        let depth = uniform_depth(8, 2.0);
        let lifted = lift_depth(&depth, 32, 32);
        assert_eq!(lifted.len(), 32 * 32);
        assert!((lifted[0] - 2.0).abs() < 1e-6);
    }
}
