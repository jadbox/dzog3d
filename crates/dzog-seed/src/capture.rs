//! Bundle adapter for the unified PGA capture assessor.
//!
//! Reads the same `OBSV`/`DNSV` evidence sections as the enfolder, excludes
//! observer/actor masked pixels, samples depth-lifted points with local normals,
//! and hands one `CaptureEvidence` to `rheo_dzog::capture::assess_capture`.
//! No game or projection-type branch appears here.

use std::collections::BTreeMap;

use rheo_dzog::capture::{
    CaptureEvidence, CaptureModel, CaptureObservation, CapturePoint, CaptureView, assess_capture,
};
use rheo_dzog::plane_fit::fit_plane_positions;

use crate::calibrate::{bundle_depth_scale, calibrate_and_apply, scale_depth_views};
use crate::evidence::{
    DepthView, ObservedView, alpha_observed_at, camera_basis, camera_ray_at, parse_dnsv,
    parse_obsv,
};

/// Named prior: neighborhood radius (pixels) for robust local plane normal
/// fitting on depth-lifted samples.
pub const ROBUST_NORMAL_RADIUS: i32 = 2;
/// Named prior: minimum valid neighborhood samples before PCA plane fit.
pub const ROBUST_NORMAL_MIN_SAMPLES: usize = 6;
/// Named prior: relative depth band around the center sample that excludes
/// foreground/background discontinuities from one local plane normal.
pub const ROBUST_NORMAL_DEPTH_BAND: f32 = 0.25;

/// Sampling options for one bundle assessment.
#[derive(Clone, Debug)]
pub struct CaptureAssessOptions {
    /// Total point budget across all views.
    pub max_points: usize,
    pub min_depth: f32,
    pub max_depth: f32,
    /// Run the same depth calibration as the enfolder before sampling.
    pub calibrate: bool,
}

impl Default for CaptureAssessOptions {
    fn default() -> Self {
        Self {
            max_points: 1024,
            min_depth: 0.05,
            max_depth: 40.0,
            calibrate: true,
        }
    }
}

/// Assess a bundle's appearance + dense evidence.
pub fn evidence_bundle(
    bundle: &[u8],
    options: &CaptureAssessOptions,
) -> Result<CaptureEvidence, String> {
    let appearance = rheo_bundle::read_section(bundle, "evidence/appearance")
        .map_err(|error| format!("capture: no evidence/appearance section: {error}"))?;
    let dense = rheo_bundle::read_section(bundle, "evidence/dense")
        .map_err(|error| format!("capture: no evidence/dense section: {error}"))?;
    let views = parse_obsv(&appearance)?;
    let mut depths = parse_dnsv(&dense)?;
    if let Some(scale) = bundle_depth_scale(bundle) {
        scale_depth_views(&mut depths, scale);
    }
    if options.calibrate {
        calibrate_and_apply(&views, &mut depths);
    }
    capture_evidence(&views, &depths, options)
}

pub fn assess_bundle(
    bundle: &[u8],
    options: &CaptureAssessOptions,
) -> Result<CaptureModel, String> {
    let evidence = evidence_bundle(bundle, options)?;
    assess_capture(&evidence)
}

pub(crate) fn capture_view(view: &ObservedView) -> CaptureView {
    let (forward, right, up) = camera_basis(view);
    CaptureView {
        center: view.position,
        right,
        up,
        forward,
        fov_y: view.fov_deg.to_radians(),
        width: view.width,
        height: view.height,
    }
}

/// Back-project a pixel at axial depth `z` along the camera forward axis.
/// Native DepthPro2/motor_chain/density use axial depth; unit-ray scaling
/// would bend a flat depth plane into a sphere and falsely raise geometry rank.
fn point_at_axial_depth(view: &ObservedView, px: f32, py: f32, z: f32) -> [f32; 3] {
    let ray = camera_ray_at(view, px, py);
    let (forward, _, _) = camera_basis(view);
    let axial = ray[0] * forward[0] + ray[1] * forward[1] + ray[2] * forward[2];
    let scale = z / axial.max(1.0e-6);
    [
        view.position[0] + ray[0] * scale,
        view.position[1] + ray[1] * scale,
        view.position[2] + ray[2] * scale,
    ]
}

/// Assess already-parsed views and depths.
pub fn assess_views(
    views: &[ObservedView],
    depths: &BTreeMap<String, DepthView>,
    options: &CaptureAssessOptions,
) -> Result<CaptureModel, String> {
    let evidence = capture_evidence(views, depths, options)?;
    assess_capture(&evidence)
}

/// Build the capture evidence without fitting the algebraic model.
pub fn capture_evidence(
    views: &[ObservedView],
    depths: &BTreeMap<String, DepthView>,
    options: &CaptureAssessOptions,
) -> Result<CaptureEvidence, String> {
    if options.max_points == 0 {
        return Err("capture: max_points must be non-zero".into());
    }
    if !options.min_depth.is_finite()
        || !options.max_depth.is_finite()
        || options.min_depth < 0.0
        || options.max_depth <= options.min_depth
    {
        return Err("capture: depth interval is invalid".into());
    }
    let capture_views: Vec<CaptureView> = views.iter().map(capture_view).collect();
    let per_view_budget = (options.max_points / views.len().max(1)).max(1);
    let mut points = Vec::new();
    for (view_index, view) in views.iter().enumerate() {
        let Some(depth) = depths.get(&view.name) else {
            continue;
        };
        let width = view.width as usize;
        let height = view.height as usize;
        if width == 0 || height == 0 {
            continue;
        }
        let pixels = width.saturating_mul(height);
        let stride = ((pixels as f64 / per_view_budget as f64).sqrt().ceil() as usize).max(1);
        let dw = depth.width.max(1) as usize;
        let dh = depth.height.max(1) as usize;
        for y in (stride / 2..height).step_by(stride) {
            for x in (stride / 2..width).step_by(stride) {
                let px = x as f32 + 0.5;
                let py = y as f32 + 0.5;
                if !alpha_observed_at(view, px, py) {
                    continue;
                }
                let z = depth.at((x * dw / width).min(dw - 1), (y * dh / height).min(dh - 1));
                if !z.is_finite() || z < options.min_depth || z > options.max_depth {
                    continue;
                }
                let point = point_at_axial_depth(view, px, py, z);
                let normal = local_normal(view, depth, x, y, width, height, point);
                points.push(CapturePoint {
                    xyz: point,
                    normal,
                    observations: vec![CaptureObservation {
                        view: view_index,
                        uv: [px, py],
                    }],
                });
            }
        }
    }
    let raw = CaptureEvidence {
        views: capture_views,
        points,
    };
    // Associate per-view depth samples into multi-view landmark tracks before
    // hypothesis/observability scoring: single-view samples are self-consistent
    // by construction and cannot validate projection models.
    let (evidence, _) = rheo_dzog::capture::associate_capture_landmarks(
        &raw,
        &rheo_dzog::capture::LandmarkAssociationOptions::default(),
    )?;
    Ok(evidence)
}

fn local_normal(
    view: &ObservedView,
    depth: &DepthView,
    x: usize,
    y: usize,
    width: usize,
    height: usize,
    point: [f32; 3],
) -> Option<[f32; 3]> {
    let dw = depth.width.max(1) as usize;
    let dh = depth.height.max(1) as usize;
    let center_z = depth.at((x * dw / width).min(dw - 1), (y * dh / height).min(dh - 1));
    // Robust local PCA plane over the depth neighborhood (P1): raw neighbour
    // crosses amplify depth quantization/noise; the covariance-fit plane is
    // stable and rejects depth-discontinuity samples outside the local band.
    if center_z.is_finite() && center_z > 0.05 {
        let band = (center_z * ROBUST_NORMAL_DEPTH_BAND).max(0.02);
        let mut points = Vec::new();
        for dy in -ROBUST_NORMAL_RADIUS..=ROBUST_NORMAL_RADIUS {
            let ny = y as i32 + dy;
            if ny < 0 || ny >= height as i32 {
                continue;
            }
            for dx in -ROBUST_NORMAL_RADIUS..=ROBUST_NORMAL_RADIUS {
                let nx = x as i32 + dx;
                if nx < 0 || nx >= width as i32 {
                    continue;
                }
                let z = depth.at(
                    ((nx as usize) * dw / width).min(dw - 1),
                    ((ny as usize) * dh / height).min(dh - 1),
                );
                if !z.is_finite() || z <= 0.05 || (z - center_z).abs() > band {
                    continue;
                }
                points.push(point_at_axial_depth(view, nx as f32 + 0.5, ny as f32 + 0.5, z));
            }
        }
        if points.len() >= ROBUST_NORMAL_MIN_SAMPLES {
            let ray = camera_ray_at(view, x as f32 + 0.5, y as f32 + 0.5);
            let (normal, _, _) = fit_plane_positions(&points, Some(ray))?;
            if normal.iter().all(|v| v.is_finite()) {
                return Some(normal);
            }
        }
    }
    // Fallback to the raw neighbour cross normal when the neighborhood is
    // degenerate or too small.
    let sx = ((x + 1).min(width - 1) * dw / width).min(dw - 1);
    let sy = ((y + 1).min(height - 1) * dh / height).min(dh - 1);
    let zx = depth.at(sx, (y * dh / height).min(dh - 1));
    let zy = depth.at((x * dw / width).min(dw - 1), sy);
    if !zx.is_finite() || !zy.is_finite() || zx <= 0.05 || zy <= 0.05 {
        return None;
    }
    let rx = camera_ray_at(view, (x + 1).min(width - 1) as f32 + 0.5, y as f32 + 0.5);
    let ry = camera_ray_at(view, x as f32 + 0.5, (y + 1).min(height - 1) as f32 + 0.5);
    let px = point_at_axial_depth(view, (x + 1).min(width - 1) as f32 + 0.5, y as f32 + 0.5, zx);
    let py = point_at_axial_depth(view, x as f32 + 0.5, (y + 1).min(height - 1) as f32 + 0.5, zy);
    let ax = [px[0] - point[0], px[1] - point[1], px[2] - point[2]];
    let ay = [py[0] - point[0], py[1] - point[1], py[2] - point[2]];
    let n = [
        ax[1] * ay[2] - ax[2] * ay[1],
        ax[2] * ay[0] - ax[0] * ay[2],
        ax[0] * ay[1] - ax[1] * ay[0],
    ];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if !len.is_finite() || len <= 1.0e-8 {
        return None;
    }
    Some([n[0] / len, n[1] / len, n[2] / len])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(name: &str, position: [f32; 3]) -> ObservedView {
        let width = 64u32;
        let height = 48u32;
        ObservedView {
            name: name.into(),
            position,
            yaw: 0.0,
            pitch: 0.0,
            fov_deg: 70.0,
            roll: 0.0,
            width,
            height,
            rgb: vec![[0, 0, 0]; (width * height) as usize],
            alpha: vec![255; (width * height) as usize],
        }
    }

    fn slanted_depth() -> DepthView {
        let width = 64usize;
        let height = 48usize;
        let mut depth = Vec::with_capacity(width * height);
        for y in 0..height {
            for x in 0..width {
                let u = x as f32 / (width - 1) as f32;
                let v = y as f32 / (height - 1) as f32;
                depth.push(4.0 + 1.8 * u + 0.6 * v);
            }
        }
        DepthView {
            width: width as u32,
            height: height as u32,
            depth,
        }
    }

    #[test]
    fn synthetic_views_assess_as_inferred_finite_center() {
        let views = vec![
            view("a", [0.0, 1.6, 0.0]),
            view("b", [0.4, 1.6, 0.0]),
            view("c", [-0.4, 1.6, 0.0]),
        ];
        let mut depths = BTreeMap::new();
        for view in &views {
            depths.insert(view.name.clone(), slanted_depth());
        }
        let options = CaptureAssessOptions {
            max_points: 600,
            calibrate: false,
            ..CaptureAssessOptions::default()
        };
        let model = assess_views(&views, &depths, &options).unwrap();
        assert!(model.refusal.is_none(), "{:?}", model.refusal);
        assert_eq!(model.views, 3);
        assert!(model.points > 100, "points={}", model.points);
        assert!(model.center_w > 0.5, "center_w={}", model.center_w);
        assert!(model.plane_rank >= 1, "plane_rank={}", model.plane_rank);
        assert!(model.geometry_rank >= 2, "geometry_rank={}", model.geometry_rank);
        assert!(model.incidence_rms_m < 0.1, "incidence={}", model.incidence_rms_m);
        assert!(model.motor_closure < 1.0e-3);
        assert!(
            model.confidence > 0.3,
            "confidence={} depth_spread={} baseline={} points={} full3d={}",
            model.confidence,
            model.depth_spread_ratio,
            model.baseline_ratio,
            model.points,
            model.full3d_observable
        );
        // Deterministic repeat.
        let again = assess_views(&views, &depths, &options).unwrap();
        assert_eq!(model, again);
    }

    #[test]
    fn robust_local_normal_filters_depth_noise_on_slanted_plane() {
        let view = view("slanted", [0.0, 0.0, 0.0]);
        let width = view.width as usize;
        let height = view.height as usize;
        let true_normal_raw = [0.18f32, -0.12, 1.0];
        let len = (true_normal_raw[0] * true_normal_raw[0]
            + true_normal_raw[1] * true_normal_raw[1]
            + true_normal_raw[2] * true_normal_raw[2])
            .sqrt();
        let true_normal = [
            true_normal_raw[0] / len,
            true_normal_raw[1] / len,
            true_normal_raw[2] / len,
        ];
        let plane_distance = 3.0f32;
        let mut state = 0xabcdef01u64;
        let mut next = || {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            ((state >> 33) as f32 / (1u64 << 31) as f32) * 2.0 - 1.0
        };
        let mut values = Vec::with_capacity(width * height);
        for y in 0..height {
            for x in 0..width {
                let ray = camera_ray_at(&view, x as f32 + 0.5, y as f32 + 0.5);
                let along = ray[0] * true_normal[0]
                    + ray[1] * true_normal[1]
                    + ray[2] * true_normal[2];
                // Depth is axial z (native convention): point = ray_chart * z,
                // where the chart ray (x/z, y/z, 1) has z = 1.
                let forward = [0.0, 0.0, 1.0];
                let axial_component = ray[0] * forward[0]
                    + ray[1] * forward[1]
                    + ray[2] * forward[2];
                let depth = (plane_distance * axial_component / along
                    + next() * 0.03 * axial_component)
                    .max(0.1);
                values.push(depth);
            }
        }
        let depth_view = DepthView {
            width: view.width,
            height: view.height,
            depth: values,
        };
        let cx = width / 2;
        let cy = height / 2;
        let z = depth_view.at(cx, cy);
        let point = point_at_axial_depth(&view, cx as f32 + 0.5, cy as f32 + 0.5, z);
        let normal = local_normal(&view, &depth_view, cx, cy, width, height, point)
            .expect("robust normal");
        let dot = (normal[0] * true_normal[0]
            + normal[1] * true_normal[1]
            + normal[2] * true_normal[2])
            .abs();
        assert!(dot > 0.995, "robust normal dot {dot}, normal {normal:?}");
        // A single noisy depth outlier inside the band must not destroy the
        // local plane fit (median-like least-squares stability).
        let mut perturbed = depth_view.clone();
        perturbed.depth[cy * width + cx + 1] += 0.015;
        let normal2 = local_normal(&view, &perturbed, cx, cy, width, height, point)
            .expect("perturbed normal");
        let dot2 = (normal2[0] * true_normal[0]
            + normal2[1] * true_normal[1]
            + normal2[2] * true_normal[2])
            .abs();
        assert!(dot2 > 0.995, "perturbed robust normal dot {dot2}");
        // Assessor consumes the robust normal path with one algebraic model.
        let mut depths = BTreeMap::new();
        depths.insert("slanted".into(), depth_view);
        let options = CaptureAssessOptions {
            max_points: 300,
            calibrate: false,
            ..CaptureAssessOptions::default()
        };
        let mut visible = view.clone();
        visible.name = "slanted".into();
        let model = assess_views(&[visible], &depths, &options).unwrap();
        assert!(model.refusal.is_none(), "{:?}", model.refusal);
        assert_eq!(model.plane_rank, 1, "planar noisy wall rank");
        let axis_dot = (model.plane_normal[0] * true_normal[0]
            + model.plane_normal[1] * true_normal[1]
            + model.plane_normal[2] * true_normal[2])
            .abs();
        assert!(axis_dot > 0.98, "model plane normal dot {axis_dot}");
    }

    #[test]
    fn single_view_and_flat_depth_do_not_claim_full3d() {
        let options = CaptureAssessOptions {
            max_points: 400,
            calibrate: false,
            ..CaptureAssessOptions::default()
        };
        let mut single_depths = BTreeMap::new();
        single_depths.insert("solo".to_string(), slanted_depth());
        let single = assess_views(&[view("solo", [0.0, 0.0, 0.0])], &single_depths, &options).unwrap();
        assert!(single.refusal.is_none(), "{:?}", single.refusal);
        assert_eq!(single.views, 1);
        assert!(!single.full3d_observable);
        assert!(single.multi_view_tracks == 0);
        let subspace = rheo_dzog::capture::ProjectionSubspace::from_model(&single);
        assert_ne!(subspace.kind, rheo_dzog::capture::ProjectionSubspaceKind::Full3D);

        let flat_views = vec![
            view("f0", [0.0, 1.6, 0.0]),
            view("f1", [0.4, 1.6, 0.0]),
            view("f2", [-0.4, 1.6, 0.0]),
        ];
        let flat = DepthView {
            width: 64,
            height: 48,
            depth: vec![4.0; 64 * 48],
        };
        let mut flat_depths = BTreeMap::new();
        for v in &flat_views {
            flat_depths.insert(v.name.clone(), flat.clone());
        }
        let flat_model = assess_views(&flat_views, &flat_depths, &options).unwrap();
        assert!(flat_model.refusal.is_none(), "{:?}", flat_model.refusal);
        assert!(flat_model.depth_spread_ratio < 0.05);
        assert!(!flat_model.full3d_observable);
        let flat_subspace = rheo_dzog::capture::ProjectionSubspace::from_model(&flat_model);
        assert_ne!(
            flat_subspace.kind,
            rheo_dzog::capture::ProjectionSubspaceKind::Full3D
        );
        assert!(
            flat_model.confidence < 0.55,
            "flat-depth confidence={} spread={}",
            flat_model.confidence,
            flat_model.depth_spread_ratio
        );
        assert!(
            single.confidence > flat_model.confidence,
            "depth spread should raise confidence above flat-depth floor: {} vs {}",
            single.confidence,
            flat_model.confidence
        );
    }

    #[test]
    fn masked_pixels_are_excluded_from_observation() {
        let mut hidden = view("hidden", [0.0, 1.6, 0.0]);
        hidden.alpha.fill(0);
        let visible = view("visible", [0.0, 1.6, 0.0]);
        let mut depths = BTreeMap::new();
        depths.insert("hidden".into(), slanted_depth());
        depths.insert("visible".into(), slanted_depth());
        let options = CaptureAssessOptions {
            max_points: 200,
            calibrate: false,
            ..CaptureAssessOptions::default()
        };
        let model = assess_views(&[hidden, visible], &depths, &options).unwrap();
        assert!(model.points > 0);
        // Only the visible view contributes one point per sample.
        assert_eq!(model.views, 2);
    }
}
