//! Projective geometric algebra capture assessment.
//!
//! One `Cℓ(3,0,1)` layer represents cameras, rays, contacts and motions for
//! every capture family. A finite projection center is a perspective camera;
//! an ideal center is a parallel/orthographic projection. Those are continuous
//! distinctions in the same algebra (`center_w`), never a game-type branch.
//!
//! The assessor measures what the evidence supports:
//! - Plücker ray incidence residual (`Line3::distance_to_point`);
//! - perspective vs affine reprojection residuals and the continuous
//!   `center_w` (1 = finite center, 0 = ideal center, 0.5 = ambiguous);
//! - plane-normal span rank and point-geometry rank from symmetric
//!   covariance eigen-decomposition;
//! - camera motion rank/span and PGA motor chain closure;
//! - explicit refusal when observations are insufficient.
//!
//! The model is a fitted relation over observed evidence (`Origin::Inferred`);
//! it never upgrades or invents unknown inputs.

use rheo_algebra::pga::{Line3, Pga3};
use serde::{Deserialize, Serialize};

use crate::provenance::Origin;

/// Minimum observations before an assessment is attempted.
pub const MIN_CAPTURE_OBSERVATIONS: usize = 6;
/// Named prior for the incidence fit confidence (metres).
pub const INCIDENCE_PRIOR_M: f32 = 0.05;
/// Named prior for observation-count saturation.
pub const OBSERVATION_PRIOR: f32 = 24.0;
/// Relative eigenvalue tolerance for pose-information observability rank.
pub const OBSERVABILITY_REL_TOL: f32 = 1.0e-6;
/// Named prior: minimum capture confidence for a lawful projection subspace;
/// below it the assessor refuses rather than selecting a subspace.
pub const SUBSPACE_CONFIDENCE_PRIOR: f32 = 0.02;
/// Named prior: minimum plane-tangent motion component for orthogonal
/// extrusion selection (otherwise the capture is treated as planar).
pub const EXTRUSION_TANGENT_PRIOR: f32 = 0.25;
/// Named priors for a Full3D capture claim: at least two views, measurable
/// parallax relative to scene depth, and genuine depth variation.
pub const FULL3D_MIN_VIEWS: usize = 2;
pub const FULL3D_MIN_BASELINE_RATIO: f32 = 0.05;
pub const FULL3D_MIN_DEPTH_SPREAD_RATIO: f32 = 0.10;
/// Confidence multiplier floor when the measured depth field is flat.
pub const DEPTH_FLAT_CONFIDENCE_FLOOR: f32 = 0.35;

/// Minimal lawful projection/inference subspace selected from assessed
/// capture algebra. One path for 2D, 2.5D and 3D; no genre/game branch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProjectionSubspaceKind {
    /// Coplanar observed geometry with no out-of-plane motion span.
    Planar,
    /// Coplanar/parallel-plane geometry with a motion/excursion axis to
    /// extrude along (orthogonal to the observed plane normal).
    OrthogonalExtrusion,
    /// Rank-3 geometry/plane capture; full 3D inference.
    Full3D,
    /// Assessment refused or confidence below the named prior.
    Refused,
}

/// Selected projection subspace with continuous confidence and refusal
/// reason, derived from the unified PGA `CaptureModel`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProjectionSubspace {
    pub kind: ProjectionSubspaceKind,
    pub confidence: f32,
    /// Dominant observed plane normal (unit, fallback z).
    pub plane_normal: [f32; 3],
    /// Orthogonal extrusion axis when `OrthogonalExtrusion`; for planar /
    /// full 3D this equals the plane normal as the neutral axis.
    pub extrusion_axis: [f32; 3],
    pub plane_rank: usize,
    pub geometry_rank: usize,
    pub motion_rank: usize,
}

impl ProjectionSubspace {
    pub fn refused(model: &CaptureModel) -> Self {
        let plane_normal = normalize(model.plane_normal).unwrap_or([0.0, 0.0, 1.0]);
        Self {
            kind: ProjectionSubspaceKind::Refused,
            confidence: 0.0,
            plane_normal,
            extrusion_axis: plane_normal,
            plane_rank: model.plane_rank,
            geometry_rank: model.geometry_rank,
            motion_rank: model.motion_rank,
        }
    }

    /// Select the minimal lawful projection/inference subspace from the
    /// measured capture algebra. Uses only rank/span/confidence and the
    /// named priors above; no game/video-type condition.
    pub fn from_model(model: &CaptureModel) -> Self {
        if model.refusal.is_some() {
            return Self::refused(model);
        }
        if !model.confidence.is_finite() || model.confidence < SUBSPACE_CONFIDENCE_PRIOR {
            return Self::refused(model);
        }
        let plane_normal = normalize(model.plane_normal).unwrap_or([0.0, 0.0, 1.0]);
        let base = Self {
            kind: ProjectionSubspaceKind::Planar,
            confidence: model.confidence.clamp(0.0, 1.0),
            plane_normal,
            extrusion_axis: plane_normal,
            plane_rank: model.plane_rank,
            geometry_rank: model.geometry_rank,
            motion_rank: model.motion_rank,
        };
        if model.geometry_rank <= 2 {
            if model.motion_rank == 1 {
                if let Some(motion) = normalize(model.motion_axis) {
                    let along = motion[0] * plane_normal[0]
                        + motion[1] * plane_normal[1]
                        + motion[2] * plane_normal[2];
                    let tangent = [
                        motion[0] - plane_normal[0] * along,
                        motion[1] - plane_normal[1] * along,
                        motion[2] - plane_normal[2] * along,
                    ];
                    let tangent_len = (tangent[0] * tangent[0]
                        + tangent[1] * tangent[1]
                        + tangent[2] * tangent[2])
                        .sqrt();
                    if tangent_len >= EXTRUSION_TANGENT_PRIOR {
                        if let Some(axis) = normalize(tangent) {
                            return Self {
                                kind: ProjectionSubspaceKind::OrthogonalExtrusion,
                                extrusion_axis: axis,
                                ..base
                            };
                        }
                    }
                }
            }
            return base;
        }
        if model.plane_rank <= 1 {
            // Parallel-plane (layered) capture: extrude orthogonally to the
            // shared plane normal rather than inferring full 3D structure.
            return Self {
                kind: ProjectionSubspaceKind::OrthogonalExtrusion,
                extrusion_axis: plane_normal,
                ..base
            };
        }
        if !model.full3d_observable {
            // Rank-3 geometry without enough baseline or depth variation
            // (single view / flat depth / near-static sheet) is a 2.5D
            // capture, not Full3D.
            return Self {
                kind: ProjectionSubspaceKind::OrthogonalExtrusion,
                extrusion_axis: plane_normal,
                ..base
            };
        }
        Self {
            kind: ProjectionSubspaceKind::Full3D,
            ..base
        }
    }
}

/// One observed camera in world space.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CaptureView {
    pub center: [f32; 3],
    pub right: [f32; 3],
    pub up: [f32; 3],
    pub forward: [f32; 3],
    /// Full vertical field of view in radians.
    pub fov_y: f32,
    pub width: u32,
    pub height: u32,
}

impl CaptureView {
    pub fn validate(&self) -> Result<(), String> {
        if !self.center.iter().all(|v| v.is_finite()) {
            return Err("capture view center is not finite".into());
        }
        for (name, axis) in [
            ("right", self.right),
            ("up", self.up),
            ("forward", self.forward),
        ] {
            if !axis.iter().all(|v| v.is_finite()) {
                return Err(format!("capture view {name} basis is not finite"));
            }
            let len = axis.iter().map(|v| v * v).sum::<f32>().sqrt();
            if (len - 1.0).abs() > 1.0e-2 {
                return Err(format!("capture view {name} basis is not unit"));
            }
        }
        if !self.fov_y.is_finite() || !(self.fov_y > 0.0 && self.fov_y < std::f32::consts::PI) {
            return Err("capture view fov is invalid".into());
        }
        if self.width == 0 || self.height == 0 {
            return Err("capture view extent is zero".into());
        }
        Ok(())
    }

    /// Normalized world ray for continuous pixel coordinates `(px, py)`.
    pub fn pixel_ray(&self, uv: [f32; 2]) -> Option<[f32; 3]> {
        let width = self.width as f32;
        let height = self.height as f32;
        let tan_half = (0.5 * self.fov_y).tan();
        let aspect = width / height;
        let sx = (2.0 * uv[0] / width - 1.0) * tan_half * aspect;
        let sy = (1.0 - 2.0 * uv[1] / height) * tan_half;
        let ray = [
            self.forward[0] + sx * self.right[0] + sy * self.up[0],
            self.forward[1] + sx * self.right[1] + sy * self.up[1],
            self.forward[2] + sx * self.right[2] + sy * self.up[2],
        ];
        normalize(ray)
    }

    /// Perspective projection of a world point into continuous pixels.
    pub fn project_perspective(&self, point: [f32; 3]) -> Option<[f32; 2]> {
        let delta = sub(point, self.center);
        let depth = dot(delta, self.forward);
        if depth <= 1.0e-3 || !depth.is_finite() {
            return None;
        }
        let width = self.width as f32;
        let height = self.height as f32;
        let tan_half = (0.5 * self.fov_y).tan();
        let aspect = width / height;
        let sx = dot(delta, self.right) / (depth * tan_half * aspect);
        let sy = dot(delta, self.up) / (depth * tan_half);
        Some([(sx * 0.5 + 0.5) * width, (0.5 - sy * 0.5) * height])
    }
}

/// One 2D observation of a world point in a capture view.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CaptureObservation {
    pub view: usize,
    pub uv: [f32; 2],
}

/// One observed 3D point with optional unit normal and image observations.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CapturePoint {
    pub xyz: [f32; 3],
    #[serde(default)]
    pub normal: Option<[f32; 3]>,
    #[serde(default)]
    pub observations: Vec<CaptureObservation>,
}

/// Observed capture evidence fed to the algebraic assessor.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CaptureEvidence {
    pub views: Vec<CaptureView>,
    pub points: Vec<CapturePoint>,
}

/// Algebraic capture model. No game/video type enum appears here: the
/// continuous `center_w` and span ranks describe the projective capture.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CaptureModel {
    pub views: usize,
    pub points: usize,
    pub observations: usize,
    /// 1 = finite perspective center, 0 = ideal/parallel center.
    pub center_w: f32,
    pub perspective_rms_px: f32,
    pub affine_rms_px: f32,
    pub incidence_rms_m: f32,
    pub plane_rank: usize,
    pub normal_span: [f32; 3],
    /// Dominant normal eigenvector (unit) supporting the plane-normal span.
    #[serde(default)]
    pub plane_normal: [f32; 3],
    pub geometry_rank: usize,
    pub geometry_span: [f32; 3],
    pub motion_rank: usize,
    pub motion_span: [f32; 3],
    /// Dominant camera-motion eigenvector (unit).
    #[serde(default)]
    pub motion_axis: [f32; 3],
    /// Sequential relative-motor composition error (should be near zero).
    pub motor_closure: f32,
    /// First-to-last camera motor distance (zero for a closed loop).
    pub route_closure: f32,
    /// Translation/rotation parts of the route relative pose.
    pub route_translation_m: f32,
    pub route_rotation_rad: f32,
    /// (p95-p5)/p50 of observed axial depths: flat depth fields (screens /
    /// constant monocular depth) sit near zero.
    #[serde(default)]
    pub depth_spread_ratio: f32,
    /// Route translation divided by median observed depth (parallax witness).
    #[serde(default)]
    pub baseline_ratio: f32,
    /// Number of associated landmark tracks observed from >=2 views.
    #[serde(default)]
    pub multi_view_tracks: usize,
    /// True only when views, parallax and depth spread support a Full3D claim.
    #[serde(default)]
    pub full3d_observable: bool,
    /// Per-view pose-information diagnostics from the whitened reprojection
    /// Jacobian w.r.t. camera rotation/translation (6 DOF).
    pub pose_observability_rank: usize,
    pub pose_min_singular_value: f32,
    pub pose_condition_number: f32,
    pub depth_observability: f32,
    /// Global whitened reprojection-Jacobian pose observability (singular
    /// values, observable-quotient covariance, gauge nullspace basis).
    #[serde(default)]
    pub whitened_observability: Option<WhitenedObservability>,
    /// Ranked projection model hypotheses (perspective / affine / planar
    /// homography) over the same observations with held-out scoring.
    #[serde(default)]
    pub projection_hypotheses: Vec<ProjectionHypothesis>,
    /// Deterministic bootstrap CIs for held-out projection hypothesis RMS.
    #[serde(default)]
    pub projection_hypothesis_bootstrap: Vec<ProjectionHypothesisBootstrap>,
    /// Shared pinhole focal length estimated from planar homographies, when
    /// the observed geometry supports the calibrating constraints.
    #[serde(default)]
    pub estimated_focal_px: Option<f32>,
    pub confidence: f32,
    pub provenance: Origin,
    pub refusal: Option<String>,
}

impl CaptureModel {
    fn refused(evidence: &CaptureEvidence, reason: impl Into<String>) -> Self {
        let observations = evidence
            .points
            .iter()
            .map(|point| point.observations.len())
            .sum();
        Self {
            views: evidence.views.len(),
            points: evidence.points.len(),
            observations,
            center_w: 0.5,
            perspective_rms_px: 0.0,
            affine_rms_px: 0.0,
            incidence_rms_m: 0.0,
            plane_rank: 0,
            normal_span: [0.0; 3],
            plane_normal: [0.0, 0.0, 1.0],
            geometry_rank: 0,
            geometry_span: [0.0; 3],
            motion_rank: 0,
            motion_span: [0.0; 3],
            motion_axis: [0.0; 3],
            motor_closure: 0.0,
            route_closure: 0.0,
            route_translation_m: 0.0,
            route_rotation_rad: 0.0,
            depth_spread_ratio: 0.0,
            baseline_ratio: 0.0,
            multi_view_tracks: 0,
            full3d_observable: false,
            pose_observability_rank: 0,
            pose_min_singular_value: 0.0,
            pose_condition_number: 0.0,
            depth_observability: 0.0,
            whitened_observability: None,
            projection_hypotheses: Vec::new(),
            projection_hypothesis_bootstrap: Vec::new(),
            estimated_focal_px: None,
            confidence: 0.0,
            provenance: Origin::Inferred,
            refusal: Some(reason.into()),
        }
    }
}

/// Seed bundle section carrying the persisted `CaptureModel` assessment.
pub const ASSESSMENT_SECTION: &str = "observed/assessment";

/// Encode the capture model for the `observed/assessment` bundle section.
pub fn encode_assessment(model: &CaptureModel) -> Result<Vec<u8>, String> {
    serde_json::to_vec_pretty(model).map_err(|error| format!("capture assessment encode: {error}"))
}

/// Decode a persisted `observed/assessment` section.
pub fn decode_assessment(bytes: &[u8]) -> Result<CaptureModel, String> {
    serde_json::from_slice(bytes).map_err(|error| format!("capture assessment decode: {error}"))
}

/// Build the PGA motor mapping a canonical camera frame
/// `(x=right, y=up, z=forward)` at the origin to the observed view.
pub fn view_motor(view: &CaptureView) -> Option<Pga3> {
    view.validate().ok()?;
    let rotation = quaternion_from_axes(view.right, view.up, view.forward)?;
    let rotor = rotor_from_quaternion(rotation)?;
    let translator = Pga3::translator(view.center)?;
    Some(translator.geo_mul(&rotor))
}

/// Assess one capture on the unified projective algebra path.
pub fn assess_capture(evidence: &CaptureEvidence) -> Result<CaptureModel, String> {
    for view in &evidence.views {
        view.validate()?;
    }
    for point in &evidence.points {
        if !point.xyz.iter().all(|v| v.is_finite()) {
            return Err("capture point xyz is not finite".into());
        }
        if let Some(normal) = point.normal {
            if !normal.iter().all(|v| v.is_finite()) {
                return Err("capture point normal is not finite".into());
            }
            let len = norm(normal);
            if (len - 1.0).abs() > 1.0e-2 {
                return Err("capture point normal is not unit".into());
            }
        }
        for observation in &point.observations {
            if observation.view >= evidence.views.len() {
                return Err("capture observation view index is out of range".into());
            }
            if !observation.uv.iter().all(|v| v.is_finite()) {
                return Err("capture observation uv is not finite".into());
            }
        }
    }

    let observations: usize = evidence
        .points
        .iter()
        .map(|point| point.observations.len())
        .sum();
    if evidence.views.is_empty() {
        return Ok(CaptureModel::refused(evidence, "no observed views"));
    }
    if evidence.points.is_empty() || observations == 0 {
        return Ok(CaptureModel::refused(evidence, "no observed points"));
    }
    if observations < MIN_CAPTURE_OBSERVATIONS {
        return Ok(CaptureModel::refused(
            evidence,
            format!(
                "insufficient observations: {observations} < {MIN_CAPTURE_OBSERVATIONS}"
            ),
        ));
    }

    // Plücker ray incidence and perspective reprojection residual.
    let mut incidence_sq = 0.0f64;
    let mut perspective_sq = 0.0f64;
    let mut residual_count = 0usize;
    let mut affine_obs: Vec<Vec<([f32; 2], [f32; 3])>> =
        vec![Vec::new(); evidence.views.len()];
    for point in &evidence.points {
        for observation in &point.observations {
            let view = &evidence.views[observation.view];
            if let Some(direction) = view.pixel_ray(observation.uv) {
                let origin = view.center;
                let end = add(origin, direction);
                if let Some(line) = Line3::through(origin, end) {
                    let distance = line.distance_to_point(point.xyz) as f64;
                    incidence_sq += distance * distance;
                }
            }
            if let Some([u, v]) = view.project_perspective(point.xyz) {
                let du = (u - observation.uv[0]) as f64;
                let dv = (v - observation.uv[1]) as f64;
                perspective_sq += du * du + dv * dv;
                residual_count += 1;
            }
            let delta = sub(point.xyz, view.center);
            affine_obs[observation.view].push((observation.uv, delta));
        }
    }

    // Per-view affine (ideal center) fit: u = a0 + a1*ax, v = b0 + b1*ay.
    let mut affine_sq = 0.0f64;
    let mut affine_count = 0usize;
    for (view_index, view) in evidence.views.iter().enumerate() {
        let samples = &affine_obs[view_index];
        if samples.len() < 2 {
            continue;
        }
        let mut ax = Vec::with_capacity(samples.len());
        let mut ay = Vec::with_capacity(samples.len());
        let mut u_values = Vec::with_capacity(samples.len());
        let mut v_values = Vec::with_capacity(samples.len());
        for (uv, delta) in samples {
            let rx = dot(*delta, view.right);
            let uy = dot(*delta, view.up);
            ax.push(rx);
            ay.push(uy);
            u_values.push(uv[0]);
            v_values.push(uv[1]);
        }
        let (u0, u1) = fit_line(&ax, &u_values);
        let (v0, v1) = fit_line(&ay, &v_values);
        for index in 0..samples.len() {
            let pu = u0 + u1 * ax[index];
            let pv = v0 + v1 * ay[index];
            let du = (pu - u_values[index]) as f64;
            let dv = (pv - v_values[index]) as f64;
            affine_sq += du * du + dv * dv;
            affine_count += 1;
        }
    }

    let incidence_rms_m = (incidence_sq / observations.max(1) as f64).sqrt() as f32;
    let perspective_rms_px = (perspective_sq / residual_count.max(1) as f64).sqrt() as f32;
    let affine_rms_px = (affine_sq / affine_count.max(1) as f64).sqrt() as f32;
    let center_w = (affine_rms_px / (perspective_rms_px + affine_rms_px + 1.0e-6)).clamp(0.0, 1.0);

    // Plane-normal span.
    let mut normal_cov = [[0.0f32; 3]; 3];
    let mut normal_count = 0usize;
    for point in &evidence.points {
        if let Some(normal) = point.normal {
            let n = normalize(normal).unwrap_or(normal);
            for i in 0..3 {
                for j in 0..3 {
                    normal_cov[i][j] += n[i] * n[j];
                }
            }
            normal_count += 1;
        }
    }
    if normal_count > 0 {
        let inv = 1.0 / normal_count as f32;
        for row in &mut normal_cov {
            for value in row {
                *value *= inv;
            }
        }
    }
    let normal_eigen = symmetric_eigen(normal_cov);
    let normal_span = normal_eigen.0;
    let plane_rank = eigen_rank(&normal_span);
    let dominant_normal = normalize(normal_eigen.1[0]).unwrap_or([0.0, 0.0, 1.0]);

    // Geometry span of the observed points.
    let mut centroid = [0.0f32; 3];
    for point in &evidence.points {
        centroid = add(centroid, point.xyz);
    }
    let inv_points = 1.0 / evidence.points.len() as f32;
    centroid = scale(centroid, inv_points);
    let mut geometry_cov = [[0.0f32; 3]; 3];
    for point in &evidence.points {
        let d = sub(point.xyz, centroid);
        for i in 0..3 {
            for j in 0..3 {
                geometry_cov[i][j] += d[i] * d[j];
            }
        }
    }
    for row in &mut geometry_cov {
        for value in row {
            *value *= inv_points;
        }
    }
    let geometry_eigen = symmetric_eigen(geometry_cov);
    let geometry_span = geometry_eigen.0;
    let geometry_rank = eigen_rank(&geometry_span);
    // The least-variance geometry eigenvector is the plane normal of a
    // coplanar capture; for full-3D captures it is the neutral thinnest axis.
    let plane_normal = if geometry_rank <= 2 {
        normalize(geometry_eigen.1[2]).unwrap_or(dominant_normal)
    } else {
        dominant_normal
    };

    // Camera motion span.
    let mut motion_centroid = [0.0f32; 3];
    for view in &evidence.views {
        motion_centroid = add(motion_centroid, view.center);
    }
    motion_centroid = scale(motion_centroid, 1.0 / evidence.views.len() as f32);
    let mut motion_cov = [[0.0f32; 3]; 3];
    for view in &evidence.views {
        let d = sub(view.center, motion_centroid);
        for i in 0..3 {
            for j in 0..3 {
                motion_cov[i][j] += d[i] * d[j];
            }
        }
    }
    for row in &mut motion_cov {
        for value in row {
            *value *= 1.0 / evidence.views.len() as f32;
        }
    }
    let motion_eigen = symmetric_eigen(motion_cov);
    let motion_span = motion_eigen.0;
    let motion_rank = eigen_rank(&motion_span);
    let motion_axis = normalize(motion_eigen.1[0]).unwrap_or([0.0; 3]);

    // PGA motor chain closure.
    let mut motors = Vec::with_capacity(evidence.views.len());
    for view in &evidence.views {
        if let Some(motor) = view_motor(view) {
            motors.push(motor);
        }
    }
    let (motor_closure, route_closure) = if motors.len() >= 2 {
        let mut product = Pga3::identity();
        for index in 0..motors.len() - 1 {
            let relative = motors[index].reverse().geo_mul(&motors[index + 1]);
            product = product.geo_mul(&relative);
        }
        let expected = motors[0].reverse().geo_mul(motors.last().unwrap());
        let chain = (product - expected).norm();
        let route = (motors[0].reverse().geo_mul(motors.last().unwrap()) - Pga3::identity()).norm();
        (chain, route)
    } else {
        (0.0, 0.0)
    };

    // Pose observability: per-view whitened reprojection Jacobian J (2N x 6)
    // with respect to camera rotation then translation; report the weakest
    // observable rank/condition rather than a single scene-wide guess.
    let mut pose_observability_rank = 6usize;
    let mut pose_min_singular_value = f32::INFINITY;
    let mut pose_condition_number = 0.0f32;
    let mut have_pose_view = false;
    for (view_index, view) in evidence.views.iter().enumerate() {
        let mut info = [[0.0f64; 6]; 6];
        let mut rows = 0usize;
        let fx = 0.5 * view.height as f64 / (0.5 * view.fov_y as f64).tan();
        let fy = fx;
        for point in &evidence.points {
            for observation in &point.observations {
                if observation.view != view_index {
                    continue;
                }
                let delta = sub(point.xyz, view.center);
                let z = dot(delta, view.forward) as f64;
                if z <= 1.0e-3 || !z.is_finite() {
                    continue;
                }
                let a = dot(delta, view.right) as f64;
                let b = dot(delta, view.up) as f64;
                let right = view.right.map(|v| v as f64);
                let up = view.up.map(|v| v as f64);
                let forward = view.forward.map(|v| v as f64);
                let delta64 = [delta[0] as f64, delta[1] as f64, delta[2] as f64];
                let cross64 = |x: [f64; 3], y: [f64; 3]| {
                    [
                        x[1] * y[2] - x[2] * y[1],
                        x[2] * y[0] - x[0] * y[2],
                        x[0] * y[1] - x[1] * y[0],
                    ]
                };
                let rxd = cross64(right, delta64);
                let uxd = cross64(up, delta64);
                let fxd = cross64(forward, delta64);
                let dpx_d_delta = [
                    fx * (right[0] / z - a * forward[0] / (z * z)),
                    fx * (right[1] / z - a * forward[1] / (z * z)),
                    fx * (right[2] / z - a * forward[2] / (z * z)),
                ];
                let dpy_d_delta = [
                    -fy * (up[0] / z - b * forward[0] / (z * z)),
                    -fy * (up[1] / z - b * forward[1] / (z * z)),
                    -fy * (up[2] / z - b * forward[2] / (z * z)),
                ];
                let mut row_x = [0.0f64; 6];
                let mut row_y = [0.0f64; 6];
                for axis in 0..3 {
                    // Rotation perturbation (then translation) in pixel error.
                    row_x[axis] = fx * (rxd[axis] / z - a * fxd[axis] / (z * z));
                    row_y[axis] = -fy * (uxd[axis] / z - b * fxd[axis] / (z * z));
                    row_x[3 + axis] = -dpx_d_delta[axis];
                    row_y[3 + axis] = -dpy_d_delta[axis];
                }
                for i in 0..6 {
                    for j in 0..6 {
                        info[i][j] += row_x[i] * row_x[j] + row_y[i] * row_y[j];
                    }
                }
                rows += 1;
            }
        }
        if rows < 3 {
            continue;
        }
        have_pose_view = true;
        let eigen = symmetric_eigen_6(info);
        let max_eig = eigen[0].max(0.0) as f32;
        let tolerance = max_eig * OBSERVABILITY_REL_TOL;
        let rank = eigen.iter().filter(|v| **v as f32 > tolerance && **v > 0.0).count();
        pose_observability_rank = pose_observability_rank.min(rank);
        let min_sv = eigen[5].max(0.0).sqrt() as f32;
        pose_min_singular_value = pose_min_singular_value.min(min_sv);
        if rank == 6 && eigen[5] > tolerance as f64 {
            let condition = (eigen[0] / eigen[5]).max(1.0).sqrt() as f32;
            pose_condition_number = pose_condition_number.max(condition);
        } else {
            pose_condition_number = 0.0;
        }
    }
    if !have_pose_view {
        pose_observability_rank = 0;
        pose_min_singular_value = 0.0;
        pose_condition_number = 0.0;
    } else if !pose_min_singular_value.is_finite() {
        pose_min_singular_value = 0.0;
    }

    let (route_translation_m, route_rotation_rad) = if evidence.views.len() >= 2 {
        let first = &evidence.views[0];
        let last = evidence.views.last().unwrap();
        let delta = [
            last.center[0] - first.center[0],
            last.center[1] - first.center[1],
            last.center[2] - first.center[2],
        ];
        let translation = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
        let trace = dot(first.right, last.right) + dot(first.up, last.up) + dot(first.forward, last.forward);
        let cosine = ((trace - 1.0) * 0.5).clamp(-1.0, 1.0);
        (translation, cosine.acos())
    } else {
        (0.0, 0.0)
    };

    let depth_observability = geometry_rank as f32 / 3.0;
    // Depth spread and parallax witnesses: flat depth fields (e.g. screen
    // recordings or constant monocular depth) and single/near-static views
    // cannot support a Full3D claim even when noise inflates rank to 3.
    let mut axial_depths = Vec::with_capacity(observations);
    for point in &evidence.points {
        for obs in &point.observations {
            let Some(view) = evidence.views.get(obs.view) else {
                continue;
            };
            let z = dot(sub(point.xyz, view.center), view.forward) as f32;
            if z.is_finite() && z > 0.05 {
                axial_depths.push(z);
            }
        }
    }
    axial_depths.sort_by(f32::total_cmp);
    let (depth_spread_ratio, median_depth) = if axial_depths.is_empty() {
        (0.0, 0.0)
    } else {
        let at = |q: f32| -> f32 {
            let idx = ((axial_depths.len() - 1) as f32 * q).round() as usize;
            axial_depths[idx.min(axial_depths.len() - 1)]
        };
        let p50 = at(0.50).max(1.0e-6);
        (((at(0.95) - at(0.05)) / p50).max(0.0), p50)
    };
    let baseline_ratio = if median_depth > 0.0 {
        route_translation_m / median_depth
    } else {
        0.0
    };
    let multi_view_tracks = evidence
        .points
        .iter()
        .filter(|point| point_distinct_views(point) >= 2)
        .count();
    let full3d_observable = evidence.views.len() >= FULL3D_MIN_VIEWS
        && multi_view_tracks > 0
        && motion_rank >= 1
        && baseline_ratio >= FULL3D_MIN_BASELINE_RATIO
        && depth_spread_ratio >= FULL3D_MIN_DEPTH_SPREAD_RATIO;
    let depth_confidence = (DEPTH_FLAT_CONFIDENCE_FLOOR
        + (1.0 - DEPTH_FLAT_CONFIDENCE_FLOOR)
            * (depth_spread_ratio / FULL3D_MIN_DEPTH_SPREAD_RATIO).clamp(0.0, 1.0))
    .clamp(0.0, 1.0);
    let count_factor = (observations as f32 / (observations as f32 + OBSERVATION_PRIOR)).clamp(0.0, 1.0);
    let fit_factor = 1.0 / (1.0 + incidence_rms_m / INCIDENCE_PRIOR_M);
    let closure_factor = 1.0 / (1.0 + motor_closure.max(0.0));
    let confidence = (count_factor * fit_factor * closure_factor * depth_confidence).clamp(0.0, 1.0);
    let whitened_observability =
        Some(observability_from_reprojection(evidence, OBSERVATION_SIGMA_PRIOR_PX)?);
    let projection_hypotheses = rank_projection_hypotheses(evidence).unwrap_or_default();
    let projection_hypothesis_bootstrap = bootstrap_projection_hypotheses(
        evidence,
        HYPOTHESIS_BOOTSTRAP_RESAMPLES,
        0x51ed_270b_9a3c_4d11,
    )
    .unwrap_or_default();
    let estimated_focal_px = estimate_focal_from_homographies(evidence)
        .ok()
        .flatten();

    Ok(CaptureModel {
        views: evidence.views.len(),
        points: evidence.points.len(),
        observations,
        center_w,
        perspective_rms_px,
        affine_rms_px,
        incidence_rms_m,
        plane_rank,
        normal_span,
        plane_normal,
        geometry_rank,
        geometry_span,
        motion_rank,
        motion_span,
        motion_axis,
        motor_closure,
        route_closure,
        route_translation_m,
        route_rotation_rad,
        depth_spread_ratio,
        baseline_ratio,
        multi_view_tracks,
        full3d_observable,
        pose_observability_rank,
        pose_min_singular_value,
        pose_condition_number,
        depth_observability,
        whitened_observability,
        projection_hypotheses,
        projection_hypothesis_bootstrap,
        estimated_focal_px,
        confidence,
        provenance: Origin::Inferred,
        refusal: None,
    })
}

/// Synthetic algebraic controls for the unified capture assessor (A3).
/// Every control returns a `CaptureEvidence` consumed by the same
/// `assess_capture` path; labels are diagnostic only, never game/genre
/// branches. Covers planar 2D, moving planar 2.5D, perspective 3D,
/// orthographic layered, frame-shuffle, static-clip and refusal controls.
pub fn synthetic_capture_controls() -> Vec<(&'static str, CaptureEvidence)> {
    fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    }
    fn look_at(center: [f32; 3], target: [f32; 3]) -> CaptureView {
        let forward = normalize(sub(target, center)).unwrap();
        let world_up = [0.0, 1.0, 0.0];
        let right = normalize(cross(world_up, forward))
            .unwrap_or_else(|| normalize(cross(forward, [1.0, 0.0, 0.0])).unwrap_or([1.0, 0.0, 0.0]));
        let up = normalize(cross(forward, right)).unwrap();
        CaptureView {
            center,
            right,
            up,
            forward,
            fov_y: 70.0f32.to_radians(),
            width: 640,
            height: 360,
        }
    }
    let make_planar = |moving: bool| -> CaptureEvidence {
        let views = if moving {
            vec![
                look_at([0.0, 1.5, 0.0], [0.0, 1.5, 4.0]),
                look_at([1.0, 1.5, 0.0], [0.0, 1.5, 4.0]),
                look_at([2.0, 1.5, 0.0], [0.0, 1.5, 4.0]),
            ]
        } else {
            vec![look_at([0.0, 1.5, 0.0], [0.0, 1.5, 4.0])]
        };
        let mut points = Vec::new();
        for ix in 0..4 {
            for iy in 0..3 {
                let xyz = [ix as f32 - 1.5, iy as f32 * 0.8 - 0.5, 4.0];
                let mut observations = Vec::new();
                for (index, view) in views.iter().enumerate() {
                    if let Some(uv) = view.project_perspective(xyz) {
                        observations.push(CaptureObservation { view: index, uv });
                    }
                }
                points.push(CapturePoint {
                    xyz,
                    normal: Some([0.0, 0.0, 1.0]),
                    observations,
                });
            }
        }
        CaptureEvidence { views, points }
    };
    let make_box = || -> CaptureEvidence {
        let points = [
            ([1.0, 1.0, 4.0], [0.0, 0.0, -1.0]),
            ([2.0, 1.0, 4.0], [0.0, 0.0, -1.0]),
            ([3.0, 1.0, 4.0], [0.0, 0.0, -1.0]),
            ([1.0, 2.0, 4.0], [0.0, 1.0, 0.0]),
            ([2.0, 2.0, 4.0], [0.0, 1.0, 0.0]),
            ([3.0, 2.0, 4.0], [1.0, 0.0, 0.0]),
            ([1.0, 1.0, 5.0], [1.0, 0.0, 0.0]),
            ([2.0, 1.0, 5.0], [0.0, 0.0, 1.0]),
            ([3.0, 1.0, 5.0], [0.0, 1.0, 0.0]),
            ([1.0, 2.0, 5.0], [1.0, 0.0, 0.0]),
            ([2.0, 2.0, 5.0], [0.0, 0.0, 1.0]),
            ([3.0, 2.0, 5.0], [0.0, 1.0, 0.0]),
        ];
        let views = vec![
            look_at([2.0, 1.5, 0.0], [2.0, 1.5, 4.5]),
            look_at([0.0, 1.5, 1.0], [2.0, 1.5, 4.5]),
            look_at([4.0, 1.5, 1.0], [2.0, 1.5, 4.5]),
        ];
        let mut out = Vec::new();
        for (xyz, normal) in points {
            let mut observations = Vec::new();
            for (index, view) in views.iter().enumerate() {
                if let Some(uv) = view.project_perspective(xyz) {
                    observations.push(CaptureObservation { view: index, uv });
                }
            }
            out.push(CapturePoint {
                xyz,
                normal: Some(normal),
                observations,
            });
        }
        CaptureEvidence { views, points: out }
    };
    let make_ortho = || -> CaptureEvidence {
        let view = CaptureView {
            center: [0.0, 0.0, 0.0],
            right: [1.0, 0.0, 0.0],
            up: [0.0, 1.0, 0.0],
            forward: [0.0, 0.0, 1.0],
            fov_y: 60.0f32.to_radians(),
            width: 320,
            height: 240,
        };
        let mut points = Vec::new();
        for z in [2.0f32, 4.0] {
            for ix in 0..4 {
                for iy in 0..3 {
                    let xyz = [ix as f32 - 1.5, iy as f32 - 1.0, z];
                    let uv = [
                        view.width as f32 * 0.5 + xyz[0] * 40.0,
                        view.height as f32 * 0.5 - xyz[1] * 40.0,
                    ];
                    points.push(CapturePoint {
                        xyz,
                        normal: Some([0.0, 0.0, 1.0]),
                        observations: vec![CaptureObservation { view: 0, uv }],
                    });
                }
            }
        }
        CaptureEvidence { views: vec![view], points }
    };
    let boxed = make_box();
    // Frame-shuffle control: reorder views [2,0,1] and remap observations.
    let order = [2usize, 0, 1];
    let shuffled = CaptureEvidence {
        views: order.iter().map(|i| boxed.views[*i].clone()).collect(),
        points: boxed
            .points
            .iter()
            .map(|point| {
                let mut next = point.clone();
                for obs in &mut next.observations {
                    obs.view = order
                        .iter()
                        .position(|old| *old == obs.view)
                        .unwrap_or(obs.view);
                }
                next
            })
            .collect(),
    };
    // Static-clip control: repeated single view with motion span zero.
    let first = boxed.views[0].clone();
    let static_clip = CaptureEvidence {
        views: vec![first.clone(), first.clone(), first],
        points: boxed
            .points
            .iter()
            .map(|point| {
                let mut next = point.clone();
                for obs in &mut next.observations {
                    obs.view = 0;
                }
                next
            })
            .collect(),
    };
    vec![
        ("synthetic_2d_planar", make_planar(false)),
        ("synthetic_2d_2p5d_moving", make_planar(true)),
        ("synthetic_3d_perspective_box", boxed),
        ("synthetic_affine_orthographic_grid", make_ortho()),
        ("control_frame_shuffle", shuffled),
        ("control_static_clip", static_clip),
        ("control_refusal_insufficient", CaptureEvidence::default()),
    ]
}

/// Named prior: default per-observation pixel standard deviation for the
/// whitened reprojection Jacobian.
pub const OBSERVATION_SIGMA_PRIOR_PX: f32 = 1.0;

/// Observability diagnostics from the whitened reprojection Jacobian
/// `J_w = Sigma^{-1/2} dr/dtheta` (pose 6 DOF). Reports singular values,
/// condition number, observable-quotient covariance, and explicit gauge
/// nullspace directions for unobservable DOF.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WhitenedObservability {
    pub sigma_px: f32,
    pub observations: usize,
    pub rank: usize,
    pub singular_values: [f32; 6],
    pub condition_number: f32,
    /// Pseudoinverse covariance on the observable quotient (6x6, zero on
    /// gauge directions).
    pub covariance: [[f32; 6]; 6],
    /// Orthonormal tangent-space directions in the nullspace (gauge/unobservable).
    pub gauge_basis: Vec<[f32; 6]>,
    pub provenance: Origin,
}

/// Compute whitened pose observability from the same reprojection evidence
/// used by `assess_capture`: one factor graph over every view/observation,
/// whitened by `sigma_px`. Gauge directions are the unobservable subspace of
/// the 6-DOF pose Jacobian; the covariance is the pseudoinverse on the
/// observable quotient (Schur-free direct pose block).
pub fn observability_from_reprojection(
    evidence: &CaptureEvidence,
    sigma_px: f32,
) -> Result<WhitenedObservability, String> {
    if !sigma_px.is_finite() || sigma_px <= 0.0 {
        return Err("observability: sigma_px must be finite and positive".into());
    }
    for (idx, view) in evidence.views.iter().enumerate() {
        view.validate()
            .map_err(|error| format!("observability: view {idx}: {error}"))?;
    }
    for (idx, point) in evidence.points.iter().enumerate() {
        if !point.xyz.iter().all(|v| v.is_finite()) {
            return Err(format!("observability: point {idx} is not finite"));
        }
        for obs in &point.observations {
            if obs.view >= evidence.views.len() {
                return Err(format!(
                    "observability: point {idx} references missing view {}",
                    obs.view
                ));
            }
            if !obs.uv.iter().all(|v| v.is_finite()) {
                return Err(format!("observability: point {idx} uv is not finite"));
            }
        }
    }
    let mut info = [[0.0f64; 6]; 6];
    let mut observations = 0usize;
    let inv_sigma2 = 1.0 / ((sigma_px as f64) * (sigma_px as f64));
    for (view_index, view) in evidence.views.iter().enumerate() {
        let fx = 0.5 * view.height as f64 / (0.5 * view.fov_y as f64).tan();
        let fy = fx;
        for point in &evidence.points {
            for obs in &point.observations {
                if obs.view != view_index {
                    continue;
                }
                let delta = sub(point.xyz, view.center);
                let z = dot(delta, view.forward) as f64;
                if z <= 1.0e-3 || !z.is_finite() {
                    continue;
                }
                let a = dot(delta, view.right) as f64;
                let b = dot(delta, view.up) as f64;
                let right = view.right.map(|v| v as f64);
                let up = view.up.map(|v| v as f64);
                let forward = view.forward.map(|v| v as f64);
                let delta64 = [delta[0] as f64, delta[1] as f64, delta[2] as f64];
                let cross64 = |x: [f64; 3], y: [f64; 3]| {
                    [
                        x[1] * y[2] - x[2] * y[1],
                        x[2] * y[0] - x[0] * y[2],
                        x[0] * y[1] - x[1] * y[0],
                    ]
                };
                let rxd = cross64(right, delta64);
                let uxd = cross64(up, delta64);
                let fxd = cross64(forward, delta64);
                let dpx_d_delta = [
                    fx * (right[0] / z - a * forward[0] / (z * z)),
                    fx * (right[1] / z - a * forward[1] / (z * z)),
                    fx * (right[2] / z - a * forward[2] / (z * z)),
                ];
                let dpy_d_delta = [
                    -fy * (up[0] / z - b * forward[0] / (z * z)),
                    -fy * (up[1] / z - b * forward[1] / (z * z)),
                    -fy * (up[2] / z - b * forward[2] / (z * z)),
                ];
                let mut row_x = [0.0f64; 6];
                let mut row_y = [0.0f64; 6];
                for axis in 0..3 {
                    row_x[axis] = fx * (rxd[axis] / z - a * fxd[axis] / (z * z));
                    row_y[axis] = -fy * (uxd[axis] / z - b * fxd[axis] / (z * z));
                    row_x[3 + axis] = -dpx_d_delta[axis];
                    row_y[3 + axis] = -dpy_d_delta[axis];
                }
                for i in 0..6 {
                    for j in 0..6 {
                        info[i][j] += inv_sigma2
                            * (row_x[i] * row_x[j] + row_y[i] * row_y[j]);
                    }
                }
                observations += 2;
            }
        }
    }
    let (eigenvalues, eigenvectors) = eigen_6x6_with_vectors(info);
    let max_eigen = eigenvalues[0].max(0.0);
    let tolerance = (max_eigen * OBSERVABILITY_REL_TOL as f64).max(1.0e-12);
    let mut singular_values = [0.0f32; 6];
    let mut covariance = [[0.0f32; 6]; 6];
    let mut gauge_basis = Vec::new();
    let mut rank = 0usize;
    for (index, value) in eigenvalues.iter().enumerate() {
        let value = value.max(0.0);
        let singular = value.sqrt() as f32;
        singular_values[index] = singular;
        if value > tolerance {
            rank += 1;
            for i in 0..6 {
                for j in 0..6 {
                    covariance[i][j] +=
                        (eigenvectors[index][i] * eigenvectors[index][j] / value) as f32;
                }
            }
        } else {
            gauge_basis.push([
                eigenvectors[index][0] as f32,
                eigenvectors[index][1] as f32,
                eigenvectors[index][2] as f32,
                eigenvectors[index][3] as f32,
                eigenvectors[index][4] as f32,
                eigenvectors[index][5] as f32,
            ]);
        }
    }
    let condition_number = if rank == 0 {
        0.0
    } else {
        let largest = singular_values[0];
        let smallest_observable = singular_values[rank - 1];
        if smallest_observable > 0.0 {
            largest / smallest_observable
        } else {
            0.0
        }
    };
    Ok(WhitenedObservability {
        sigma_px,
        observations,
        rank,
        singular_values,
        condition_number,
        covariance,
        gauge_basis,
        provenance: Origin::Inferred,
    })
}

fn eigen_6x6_with_vectors(
    mut a: [[f64; 6]; 6],
) -> ([f64; 6], [[f64; 6]; 6]) {
    let mut v = [[0.0f64; 6]; 6];
    for i in 0..6 {
        v[i][i] = 1.0;
    }
    for _ in 0..96 {
        let mut p = 0usize;
        let mut q = 1usize;
        let mut max = 0.0f64;
        for i in 0..6 {
            for j in (i + 1)..6 {
                let value = a[i][j].abs();
                if value > max {
                    max = value;
                    p = i;
                    q = j;
                }
            }
        }
        if max < 1.0e-13 {
            break;
        }
        let theta = 0.5 * (2.0 * a[p][q]).atan2(a[q][q] - a[p][p]);
        let (s, c) = theta.sin_cos();
        let mpp = a[p][p];
        let mqq = a[q][q];
        let mpq = a[p][q];
        for k in 0..6 {
            if k == p || k == q {
                continue;
            }
            let mkp = a[k][p];
            let mkq = a[k][q];
            a[k][p] = c * mkp - s * mkq;
            a[p][k] = a[k][p];
            a[k][q] = s * mkp + c * mkq;
            a[q][k] = a[k][q];
        }
        a[p][p] = c * c * mpp - 2.0 * s * c * mpq + s * s * mqq;
        a[q][q] = s * s * mpp + 2.0 * s * c * mpq + c * c * mqq;
        a[p][q] = 0.0;
        a[q][p] = 0.0;
        for k in 0..6 {
            let vkp = v[k][p];
            let vkq = v[k][q];
            v[k][p] = c * vkp - s * vkq;
            v[k][q] = s * vkp + c * vkq;
        }
    }
    let mut order: Vec<usize> = (0..6).collect();
    order.sort_by(|left, right| a[*right][*right].total_cmp(&a[*left][*left]));
    let mut values = [0.0f64; 6];
    let mut vectors = [[0.0f64; 6]; 6];
    for (out, &index) in order.iter().enumerate() {
        values[out] = a[index][index];
        for row in 0..6 {
            vectors[out][row] = v[row][index];
        }
    }
    (values, vectors)
}

/// Ranked projection-model hypothesis kind for the capture assessor (P1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProjectionModelKind {
    Perspective,
    AffineOrthographic,
    PlanarHomography,
    /// Uncalibrated epipolar relation fitted by normalized 8-point.
    Fundamental,
    /// Calibrated essential epipolar relation using known view intrinsics.
    Essential,
}

/// One scored projection hypothesis. `score` is the selection criterion
/// (lower is better): BIC on train points plus held-out reprojection error.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProjectionHypothesis {
    pub kind: ProjectionModelKind,
    pub train_rms_px: f32,
    pub heldout_rms_px: f32,
    pub bic: f32,
    pub parameter_count: u32,
    pub score: f32,
    pub confidence: f32,
    pub selected: bool,
    pub provenance: Origin,
}

/// Estimate a shared pinhole focal length from planar homographies of the
/// observed points (Zhang constraints on centered image coordinates). Returns
/// `Ok(None)` when no view has enough planar correspondences or the constraints
/// are degenerate (e.g. rank-3 geometry / pure affine capture).
/// Named pinhole sanity bounds relative to image width: focal below 2% of
/// width is a >177 deg lens, above 12x width is a <4.8 deg lens. Rejects
/// near-affine/degenerate homography solves (e.g. flat depth Wolf evidence
/// returned 28925 px instead of None).
pub const FOCAL_ESTIMATE_MIN_WIDTH_FRAC: f32 = 0.02;
pub const FOCAL_ESTIMATE_MAX_WIDTH_FRAC: f32 = 12.0;

pub fn estimate_focal_from_homographies(
    evidence: &CaptureEvidence,
) -> Result<Option<f32>, String> {
    if evidence.views.len() < 1 || evidence.points.len() < 4 {
        return Err("intrinsics estimation needs views and >=4 points".into());
    }
    for view in &evidence.views {
        view.validate()?;
    }
    // PCA plane basis over all points (smallest eigenvalue axis is plane normal).
    let mut centroid = [0.0f32; 3];
    for point in &evidence.points {
        centroid = add(centroid, point.xyz);
    }
    centroid = scale(centroid, 1.0 / evidence.points.len() as f32);
    let mut cov = [[0.0f32; 3]; 3];
    for point in &evidence.points {
        let d = sub(point.xyz, centroid);
        for i in 0..3 {
            for j in 0..3 {
                cov[i][j] += d[i] * d[j];
            }
        }
    }
    let (eigenvalues, axes) = symmetric_eigen(cov);
    // Homography intrinsics constraints require a genuinely planar capture;
    // rank-3 geometry cannot calibrate a plane homography.
    if eigenvalues[0] <= 0.0 || eigenvalues[2] > eigenvalues[0] * 0.05 {
        return Ok(None);
    }
    let plane_coord = |p: [f32; 3]| -> [f32; 2] {
        let d = sub(p, centroid);
        [dot(d, axes[0]), dot(d, axes[1])]
    };
    let mut w_constraints: Vec<(f64, f64)> = Vec::new();
    for (view_index, view) in evidence.views.iter().enumerate() {
        let cx = 0.5 * view.width as f32;
        let cy = 0.5 * view.height as f32;
        let mut corr = Vec::new();
        for point in &evidence.points {
            for obs in &point.observations {
                if obs.view == view_index {
                    corr.push((
                        plane_coord(point.xyz),
                        [obs.uv[0] - cx, obs.uv[1] - cy],
                    ));
                }
            }
        }
        if corr.len() < 4 {
            continue;
        }
        let Some(h) = fit_homography(&corr) else { continue };
        let h1 = [h[0], h[3], h[6]];
        let h2 = [h[1], h[4], h[7]];
        let denom1 = h1[0] * h2[0] + h1[1] * h2[1];
        let rhs1 = -(h1[2] * h2[2]);
        let denom2 = h1[0] * h1[0] + h1[1] * h1[1] - h2[0] * h2[0] - h2[1] * h2[1];
        let rhs2 = -(h1[2] * h1[2] - h2[2] * h2[2]);
        let scale = h.iter().map(|v| v * v).sum::<f64>().max(1.0e-12);
        let threshold = scale * 1.0e-5;
        if denom1.abs() > threshold && rhs1.is_finite() {
            w_constraints.push((denom1, rhs1));
        }
        if denom2.abs() > threshold && rhs2.is_finite() {
            w_constraints.push((denom2, rhs2));
        }
    }
    if w_constraints.is_empty() {
        return Ok(None);
    }
    let mut num = 0.0f64;
    let mut den = 0.0f64;
    for (d, r) in &w_constraints {
        num += d * r;
        den += d * d;
    }
    if den <= 1.0e-14 {
        return Ok(None);
    }
    let w = num / den;
    if w <= 1.0e-9 || !w.is_finite() {
        return Ok(None);
    }
    let focal = (1.0 / w.sqrt()) as f32;
    let min_width = evidence.views.iter().map(|v| v.width as f32).fold(f32::INFINITY, f32::min);
    let max_width = evidence.views.iter().map(|v| v.width as f32).fold(0.0f32, f32::max);
    if !focal.is_finite()
        || focal < min_width * FOCAL_ESTIMATE_MIN_WIDTH_FRAC
        || focal > max_width * FOCAL_ESTIMATE_MAX_WIDTH_FRAC
    {
        return Ok(None);
    }
    Ok(Some(focal))
}

/// Named prior: default 3D association radius for merging depth-lifted
/// per-view observations into multi-view landmarks (metres).
pub const LANDMARK_ASSOCIATION_RADIUS_M: f32 = 0.25;
/// Named prior: maximum number of points a landmark may average without
/// collapsing dense surface samples (bounds chain merging).
pub const LANDMARK_ASSOCIATION_MAX_MEMBERS: usize = 16;
/// Named prior: maximum bidirectional reprojection error (pixels) for two
/// depth-lifted observations to join the same landmark track.
pub const LANDMARK_ASSOCIATION_REPROJECTION_PX: f32 = 12.0;

/// Options for deterministic multi-view landmark association.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LandmarkAssociationOptions {
    pub radius_m: f32,
    pub max_members: usize,
    pub reprojection_tol_px: f32,
}

impl Default for LandmarkAssociationOptions {
    fn default() -> Self {
        Self {
            radius_m: LANDMARK_ASSOCIATION_RADIUS_M,
            max_members: LANDMARK_ASSOCIATION_MAX_MEMBERS,
            reprojection_tol_px: LANDMARK_ASSOCIATION_REPROJECTION_PX,
        }
    }
}

/// Summary of depth-lifted point association into multi-view landmarks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LandmarkAssociationSummary {
    pub input_points: usize,
    pub output_landmarks: usize,
    pub linked_landmarks: usize,
    pub max_views_per_landmark: usize,
    pub max_association_distance_m: f32,
    pub reprojection_rejections: usize,
    pub provenance: Origin,
}

/// Merge observed points from disjoint views into multi-view landmarks by
/// deterministic 3D centroid proximity. Each landmark holds at most one
/// point per view; all observations and provenance remain observed inputs.
pub fn associate_capture_landmarks(
    evidence: &CaptureEvidence,
    options: &LandmarkAssociationOptions,
) -> Result<(CaptureEvidence, LandmarkAssociationSummary), String> {
    if !options.radius_m.is_finite() || options.radius_m <= 0.0 {
        return Err("landmark association: radius_m must be finite and positive".into());
    }
    if options.max_members == 0 {
        return Err("landmark association: max_members must be non-zero".into());
    }
    if !options.reprojection_tol_px.is_finite() || options.reprojection_tol_px < 0.0 {
        return Err(
            "landmark association: reprojection_tol_px must be finite and non-negative".into(),
        );
    }
    for (idx, view) in evidence.views.iter().enumerate() {
        view.validate()
            .map_err(|error| format!("landmark association: view {idx}: {error}"))?;
    }
    struct Group {
        points: Vec<usize>,
        views: Vec<usize>,
        sum: [f64; 3],
        centroid: [f32; 3],
    }
    let mut groups: Vec<Group> = Vec::new();
    let mut max_distance = 0.0f32;
    let mut reprojection_rejections = 0usize;
    for (point_index, point) in evidence.points.iter().enumerate() {
        if !point.xyz.iter().all(|v| v.is_finite()) {
            return Err(format!("landmark association: point {point_index} is not finite"));
        }
        let mut point_views = Vec::new();
        for obs in &point.observations {
            if obs.view >= evidence.views.len() {
                return Err(format!(
                    "landmark association: point {point_index} references missing view {}",
                    obs.view
                ));
            }
            if !obs.uv.iter().all(|v| v.is_finite()) {
                return Err(format!("landmark association: point {point_index} uv is not finite"));
            }
            if !point_views.contains(&obs.view) {
                point_views.push(obs.view);
            }
        }
        let mut best: Option<(usize, f32)> = None;
        for (group_index, group) in groups.iter().enumerate() {
            if group.points.len() >= options.max_members {
                continue;
            }
            if point_views.iter().any(|view| group.views.contains(view)) {
                continue;
            }
            let dx = point.xyz[0] - group.centroid[0];
            let dy = point.xyz[1] - group.centroid[1];
            let dz = point.xyz[2] - group.centroid[2];
            let distance = (dx * dx + dy * dy + dz * dz).sqrt();
            if distance > options.radius_m
                || !best.is_none_or(|(_, best_distance)| distance < best_distance)
            {
                continue;
            }
            if options.reprojection_tol_px > 0.0 {
                let mut consistent = true;
                'views: for obs in &point.observations {
                    let Some(view_new) = evidence.views.get(obs.view) else {
                        consistent = false;
                        break;
                    };
                    for &member in &group.points {
                        let other = &evidence.points[member];
                        let Some(other_xyz) = Some(other.xyz) else {
                            continue;
                        };
                        for other_obs in &other.observations {
                            if other_obs.view == obs.view {
                                continue;
                            }
                            let Some(view_other) = evidence.views.get(other_obs.view) else {
                                consistent = false;
                                break 'views;
                            };
                            let Some(pred_new) = view_new.project_perspective(other_xyz) else {
                                consistent = false;
                                break 'views;
                            };
                            let Some(pred_other) = view_other.project_perspective(point.xyz) else {
                                consistent = false;
                                break 'views;
                            };
                            let err_new = ((pred_new[0] - obs.uv[0]).powi(2)
                                + (pred_new[1] - obs.uv[1]).powi(2))
                            .sqrt();
                            let err_other = ((pred_other[0] - other_obs.uv[0]).powi(2)
                                + (pred_other[1] - other_obs.uv[1]).powi(2))
                            .sqrt();
                            if err_new > options.reprojection_tol_px
                                || err_other > options.reprojection_tol_px
                            {
                                consistent = false;
                                break 'views;
                            }
                        }
                    }
                }
                if !consistent {
                    reprojection_rejections += 1;
                    continue;
                }
            }
            best = Some((group_index, distance));
        }
        if let Some((group_index, distance)) = best {
            let group = &mut groups[group_index];
            group.points.push(point_index);
            for view in point_views {
                if !group.views.contains(&view) {
                    group.views.push(view);
                }
            }
            for axis in 0..3 {
                group.sum[axis] += point.xyz[axis] as f64;
            }
            let inv = 1.0 / group.points.len() as f64;
            group.centroid = [
                (group.sum[0] * inv) as f32,
                (group.sum[1] * inv) as f32,
                (group.sum[2] * inv) as f32,
            ];
            max_distance = max_distance.max(distance);
        } else {
            groups.push(Group {
                points: vec![point_index],
                views: point_views,
                sum: [
                    point.xyz[0] as f64,
                    point.xyz[1] as f64,
                    point.xyz[2] as f64,
                ],
                centroid: point.xyz,
            });
        }
    }
    let mut output = Vec::with_capacity(groups.len());
    let mut linked = 0usize;
    let mut max_views = 0usize;
    for group in &groups {
        let mut observations = Vec::new();
        let mut normal_sum = [0.0f32; 3];
        let mut normal_count = 0usize;
        for &index in &group.points {
            let point = &evidence.points[index];
            observations.extend(point.observations.iter().copied());
            if let Some(normal) = point.normal {
                normal_sum[0] += normal[0];
                normal_sum[1] += normal[1];
                normal_sum[2] += normal[2];
                normal_count += 1;
            }
        }
        let normal = if normal_count > 0 {
            let len = (normal_sum[0] * normal_sum[0]
                + normal_sum[1] * normal_sum[1]
                + normal_sum[2] * normal_sum[2])
                .sqrt();
            if len > 1.0e-6 {
                Some([
                    normal_sum[0] / len,
                    normal_sum[1] / len,
                    normal_sum[2] / len,
                ])
            } else {
                None
            }
        } else {
            None
        };
        let views = group.views.len();
        if views >= 2 {
            linked += 1;
        }
        max_views = max_views.max(views);
        output.push(CapturePoint {
            xyz: group.centroid,
            normal,
            observations,
        });
    }
    let summary = LandmarkAssociationSummary {
        input_points: evidence.points.len(),
        output_landmarks: output.len(),
        linked_landmarks: linked,
        max_views_per_landmark: max_views,
        max_association_distance_m: max_distance,
        reprojection_rejections,
        provenance: Origin::Inferred,
    };
    Ok((
        CaptureEvidence {
            views: evidence.views.clone(),
            points: output,
        },
        summary,
    ))
}

/// Named priors for the joint pose-landmark factor graph (P1).
pub const FACTOR_GRAPH_SIGMA_PX: f32 = 1.0;
pub const FACTOR_GRAPH_MAX_ITERATIONS: usize = 30;
pub const FACTOR_GRAPH_LAMBDA_INIT: f64 = 1.0e-3;
pub const FACTOR_GRAPH_LAMBDA_MAX: f64 = 1.0e8;
pub const FACTOR_GRAPH_MIN_MULTIVIEW_POINTS: usize = 1;
pub const FACTOR_GRAPH_EIGEN_REL_TOL: f64 = 1.0e-6;
/// Residual floor (pixels) treated as convergence at f32 measurement noise.
pub const FACTOR_GRAPH_RMS_FLOOR_PX: f32 = 1.0e-4;
/// Named prior: maximum final RMS (pixels) for which the graph still claims
/// support; larger residuals are reported as partial refinement/refusal.
pub const FACTOR_GRAPH_MAX_SUPPORTED_RMS_PX: f32 = 1.0;
/// Named prior: Huber robust kernel knee (pixels) for per-observation IRLS.
pub const FACTOR_GRAPH_HUBER_DELTA_PX: f32 = 1.5;
/// Named prior: post-fit track outlier gate (pixels); 0 disables pruning.
pub const FACTOR_GRAPH_OUTLIER_PX: f32 = 2.0;
/// Named prior: maximum fraction of observations that may be rejected as
/// track outliers before the graph refuses to claim support.
pub const FACTOR_GRAPH_MAX_OUTLIER_FRACTION: f32 = 0.35;
/// Named prior: nominal frame interval for rolling-shutter row-time
/// interpolation between consecutive observed views.
pub const FACTOR_GRAPH_DEFAULT_FRAME_S: f32 = 1.0 / 24.0;
/// Named prior: Cauchy switch scale (combined rotation-rad + translation-m
/// residual norm) for switchable loop-closure factors. A false loop beyond
/// sqrt(19) scale gets <5% weight; consistent loops keep full weight.
pub const FACTOR_GRAPH_LOOP_SWITCH_SCALE: f32 = 0.05;

/// Options for the joint pose-landmark factor graph refinement.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FactorGraphOptions {
    /// Whitened reprojection sigma in pixels.
    pub sigma_px: f32,
    pub max_iterations: usize,
    pub lambda_init: f64,
    /// Shared focal-length scale applied to every view's pinhole intrinsics
    /// (1.0 keeps the capture intrinsics; other values are calibration probes).
    pub focal_scale: f32,
    /// Radial distortion coefficient k1 applied to normalized image radius
    /// (0 = ideal pinhole).
    pub radial_k1: f32,
    /// Huber kernel knee in pixels for per-observation IRLS weights (0 =
    /// uniform weights).
    pub huber_delta_px: f32,
    /// Post-fit observation outlier gate in pixels (0 disables pruning).
    pub outlier_threshold_px: f32,
    /// Maximum allowed outlier observation fraction for support.
    pub max_outlier_fraction: f32,
    /// Jointly refine one shared log-focal-scale variable in the Schur system
    /// starting from `focal_scale` (default false keeps intrinsics fixed).
    pub optimize_focal_scale: bool,
    /// Jointly refine one shared radial-distortion `k1` variable in the Schur
    /// system starting from `radial_k1` (default false keeps k1 fixed).
    pub optimize_radial_k1: bool,
    /// Rolling-shutter readout duration per frame in seconds (0 = global
    /// shutter). Row time offsets interpolate/extrapolate between adjacent
    /// observed views using `rolling_shutter_frame_s`.
    pub rolling_shutter_readout_s: f32,
    pub rolling_shutter_frame_s: f32,
}

impl Default for FactorGraphOptions {
    fn default() -> Self {
        Self {
            sigma_px: FACTOR_GRAPH_SIGMA_PX,
            max_iterations: FACTOR_GRAPH_MAX_ITERATIONS,
            lambda_init: FACTOR_GRAPH_LAMBDA_INIT,
            focal_scale: 1.0,
            radial_k1: 0.0,
            huber_delta_px: FACTOR_GRAPH_HUBER_DELTA_PX,
            outlier_threshold_px: FACTOR_GRAPH_OUTLIER_PX,
            max_outlier_fraction: FACTOR_GRAPH_MAX_OUTLIER_FRACTION,
            optimize_focal_scale: false,
            optimize_radial_k1: false,
            rolling_shutter_readout_s: 0.0,
            rolling_shutter_frame_s: FACTOR_GRAPH_DEFAULT_FRAME_S,
        }
    }
}

/// Explicit pose-graph loop-closure factor between two views: measured
/// relative rotation (rotation vector of `R_a^T R_b`) and relative translation
/// in view-a camera coordinates, with an isotropic information weight.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FactorGraphLoopFactor {
    pub view_a: usize,
    pub view_b: usize,
    pub relative_rotation: [f32; 3],
    pub relative_translation: [f32; 3],
    pub weight: f32,
    /// Cauchy switchable constraint: inconsistent loop factors are downweighted
    /// toward zero instead of corrupting the pose graph.
    #[serde(default)]
    pub switchable: bool,
}

/// Deterministic, provenance-labelled report from the Schur-complement
/// pose-landmark factor graph. The first view is pinned as canonical gauge;
/// landmarks and remaining views are jointly refined with Levenberg damping.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FactorGraphSummary {
    pub iterations: usize,
    pub observations: usize,
    /// Free camera-pose scalars (6 per non-pinned view).
    pub pose_variables: usize,
    /// Landmark position scalars (3 per observed point).
    pub landmark_variables: usize,
    pub pinned_view: usize,
    pub gauge_dimensions: usize,
    pub intrinsics_variables: usize,
    pub calibrated_focal_scale: f32,
    pub calibrated_radial_k1: f32,
    pub rolling_shutter_observations: usize,
    pub initial_cost: f64,
    pub final_cost: f64,
    pub loop_cost: f64,
    /// Number of switchable loop factors whose residual exceeded the switch prior.
    #[serde(default)]
    pub loops_switched_off: usize,
    pub initial_rms_px: f32,
    pub final_rms_px: f32,
    pub pose_rank: usize,
    /// Observable pose rank expected after pinning the first-view pose (6)
    /// and removing the monocular scale gauge (1): `6*(views-1) - 1`.
    pub expected_pose_rank: usize,
    pub pose_condition_number: f32,
    pub median_axis_residual_px: f32,
    pub p90_axis_residual_px: f32,
    pub pruned_landmarks: usize,
    pub outlier_observations: usize,
    pub outlier_fraction: f32,
    pub multiview_landmarks: usize,
    pub depth_observable_landmarks: usize,
    pub observability_ok: bool,
    pub converged: bool,
    pub refused: Option<String>,
    pub provenance: Origin,
}

fn fg_dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn fg_cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn fg_rotate(v: [f64; 3], w: [f64; 3]) -> [f64; 3] {
    let theta = (w[0] * w[0] + w[1] * w[1] + w[2] * w[2]).sqrt();
    if theta < 1.0e-12 {
        return v;
    }
    let k = [w[0] / theta, w[1] / theta, w[2] / theta];
    let kv = fg_cross(k, v);
    let kdv = fg_dot(k, v);
    let (s, c) = theta.sin_cos();
    [
        v[0] * c + kv[0] * s + k[0] * kdv * (1.0 - c),
        v[1] * c + kv[1] * s + k[1] * kdv * (1.0 - c),
        v[2] * c + kv[2] * s + k[2] * kdv * (1.0 - c),
    ]
}

/// One whitened perspective reprojection factor: residual (2), pose Jacobian
/// columns [rotation(3), translation(3)], and landmark Jacobian (3).
fn fg_factor(
    view: &CaptureView,
    point: [f64; 3],
    uv: [f64; 2],
    sigma: f64,
    focal_scale: f64,
    radial_k1: f64,
) -> Option<([f64; 2], [[f64; 6]; 2], [[f64; 3]; 2], [f64; 2], [f64; 2])> {
    let center = [
        view.center[0] as f64,
        view.center[1] as f64,
        view.center[2] as f64,
    ];
    let right = [
        view.right[0] as f64,
        view.right[1] as f64,
        view.right[2] as f64,
    ];
    let up = [view.up[0] as f64, view.up[1] as f64, view.up[2] as f64];
    let forward = [
        view.forward[0] as f64,
        view.forward[1] as f64,
        view.forward[2] as f64,
    ];
    let delta = [
        point[0] - center[0],
        point[1] - center[1],
        point[2] - center[2],
    ];
    let z = fg_dot(delta, forward);
    if z <= 1.0e-3 || !z.is_finite() {
        return None;
    }
    let a = fg_dot(delta, right);
    let b = fg_dot(delta, up);
    let fx = focal_scale * 0.5 * view.height as f64 / (0.5 * view.fov_y as f64).tan();
    let fy = fx;
    let nx = a / z;
    let ny = -b / z;
    let r2 = nx * nx + ny * ny;
    let radial = 1.0 + radial_k1 * r2;
    let mx = radial + 2.0 * radial_k1 * nx * nx;
    let my = radial + 2.0 * radial_k1 * ny * ny;
    let mxy = 2.0 * radial_k1 * nx * ny;
    let nx_dist = nx * radial;
    let ny_dist = ny * radial;
    let px = 0.5 * view.width as f64 + fx * nx_dist;
    let py = 0.5 * view.height as f64 + fy * ny_dist;
    let r = [
        (px - uv[0] as f64) / sigma,
        (py - uv[1] as f64) / sigma,
    ];
    let jf = [
        (px - 0.5 * view.width as f64) / sigma,
        (py - 0.5 * view.height as f64) / sigma,
    ];
    let jk = [
        fx * nx * r2 / sigma,
        fy * ny * r2 / sigma,
    ];
    let rxd = fg_cross(right, delta);
    let uxd = fg_cross(up, delta);
    let fxd = fg_cross(forward, delta);
    let mut jp = [[0.0f64; 6]; 2];
    let mut jl = [[0.0f64; 3]; 2];
    for i in 0..3 {
        let dnx_ddelta = right[i] / z - a * forward[i] / (z * z);
        let dny_ddelta = -up[i] / z + b * forward[i] / (z * z);
        let dpx_ddelta = fx * (mx * dnx_ddelta + mxy * dny_ddelta);
        let dpy_ddelta = fy * (mxy * dnx_ddelta + my * dny_ddelta);
        let dnx_domega = rxd[i] / z - a * fxd[i] / (z * z);
        let dny_domega = -(uxd[i] / z - b * fxd[i] / (z * z));
        let dpx_domega = fx * (mx * dnx_domega + mxy * dny_domega);
        let dpy_domega = fy * (mxy * dnx_domega + my * dny_domega);
        jp[0][i] = dpx_domega / sigma;
        jp[0][3 + i] = -dpx_ddelta / sigma;
        jp[1][i] = dpy_domega / sigma;
        jp[1][3 + i] = -dpy_ddelta / sigma;
        jl[0][i] = dpx_ddelta / sigma;
        jl[1][i] = dpy_ddelta / sigma;
    }
    Some((r, jp, jl, jf, jk))
}

struct FgBlocks {
    pose_blocks: usize,
    h_pp: Vec<Vec<f64>>,
    g_p: Vec<f64>,
    h_ll: Vec<[[f64; 3]; 3]>,
    g_l: Vec<[f64; 3]>,
    b: Vec<std::collections::BTreeMap<usize, [[f64; 3]; 6]>>,
    b_intr: Vec<Vec<[f64; 3]>>,
    intrinsics: usize,
    cost: f64,
    loop_cost: f64,
    observations: usize,
    rolling_observations: usize,
}

fn fg_basis_matrix(view: &CaptureView) -> [[f64; 3]; 3] {
    [
        [view.right[0] as f64, view.up[0] as f64, view.forward[0] as f64],
        [view.right[1] as f64, view.up[1] as f64, view.forward[1] as f64],
        [view.right[2] as f64, view.up[2] as f64, view.forward[2] as f64],
    ]
}

fn fg_rotvec_from_matrix(r: [[f64; 3]; 3]) -> [f64; 3] {
    let trace = r[0][0] + r[1][1] + r[2][2];
    let cosine = ((trace - 1.0) * 0.5).clamp(-1.0, 1.0);
    let angle = cosine.acos();
    if angle < 1.0e-8 {
        return [
            0.5 * (r[2][1] - r[1][2]),
            0.5 * (r[0][2] - r[2][0]),
            0.5 * (r[1][0] - r[0][1]),
        ];
    }
    if (std::f64::consts::PI - angle).abs() < 1.0e-5 {
        let axis = [
            (r[0][0] + 1.0).max(0.0).sqrt(),
            (r[1][1] + 1.0).max(0.0).sqrt(),
            (r[2][2] + 1.0).max(0.0).sqrt(),
        ];
        let sign = if r[2][1] - r[1][2] < 0.0 && axis[0] > 0.0 { -1.0 } else { 1.0 };
        return [axis[0] * angle * sign, axis[1] * angle * sign, axis[2] * angle * sign];
    }
    let factor = angle / (2.0 * angle.sin());
    [
        (r[2][1] - r[1][2]) * factor,
        (r[0][2] - r[2][0]) * factor,
        (r[1][0] - r[0][1]) * factor,
    ]
}

fn fg_loop_residual(
    view_a: &CaptureView,
    view_b: &CaptureView,
    factor: &FactorGraphLoopFactor,
) -> [f64; 6] {
    let ra = fg_basis_matrix(view_a);
    let rb = fg_basis_matrix(view_b);
    let mut rel = [[0.0f64; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            for k in 0..3 {
                rel[i][j] += ra[k][i] * rb[k][j];
            }
        }
    }
    let rot = fg_rotvec_from_matrix(rel);
    let world_delta = [
        view_b.center[0] as f64 - view_a.center[0] as f64,
        view_b.center[1] as f64 - view_a.center[1] as f64,
        view_b.center[2] as f64 - view_a.center[2] as f64,
    ];
    let local_delta = [
        ra[0][0] * world_delta[0] + ra[1][0] * world_delta[1] + ra[2][0] * world_delta[2],
        ra[0][1] * world_delta[0] + ra[1][1] * world_delta[1] + ra[2][1] * world_delta[2],
        ra[0][2] * world_delta[0] + ra[1][2] * world_delta[1] + ra[2][2] * world_delta[2],
    ];
    [
        rot[0] - factor.relative_rotation[0] as f64,
        rot[1] - factor.relative_rotation[1] as f64,
        rot[2] - factor.relative_rotation[2] as f64,
        local_delta[0] - factor.relative_translation[0] as f64,
        local_delta[1] - factor.relative_translation[1] as f64,
        local_delta[2] - factor.relative_translation[2] as f64,
    ]
}

fn fg_loop_residual_sq(view_a: &CaptureView, view_b: &CaptureView, factor: &FactorGraphLoopFactor) -> f64 {
    let residual = fg_loop_residual(view_a, view_b, factor);
    residual.iter().map(|v| v * v).sum()
}

fn fg_count_switched_off_loops(views: &[CaptureView], loops: &[FactorGraphLoopFactor]) -> usize {
    let threshold = 19.0 * (FACTOR_GRAPH_LOOP_SWITCH_SCALE as f64).powi(2);
    loops
        .iter()
        .filter(|factor| {
            factor.switchable
                && views
                    .get(factor.view_a)
                    .zip(views.get(factor.view_b))
                    .is_some_and(|(a, b)| fg_loop_residual_sq(a, b, factor) > threshold)
        })
        .count()
}

fn fg_add_loop_factors(
    blocks: &mut FgBlocks,
    views: &[CaptureView],
    loops: &[FactorGraphLoopFactor],
) -> Result<(), String> {
    for (index, loop_factor) in loops.iter().enumerate() {
        if loop_factor.view_a >= views.len() || loop_factor.view_b >= views.len() {
            return Err(format!("factor graph loop {index}: view index out of range"));
        }
        if loop_factor.view_a == loop_factor.view_b {
            return Err(format!("factor graph loop {index}: view_a == view_b"));
        }
        if !loop_factor.weight.is_finite() || loop_factor.weight < 0.0 {
            return Err(format!("factor graph loop {index}: invalid weight"));
        }
        if !loop_factor.relative_rotation.iter().all(|v| v.is_finite())
            || !loop_factor.relative_translation.iter().all(|v| v.is_finite())
        {
            return Err(format!("factor graph loop {index}: non-finite measurement"));
        }
        if loop_factor.view_a == 0 && loop_factor.view_b == 0 {
            continue;
        }
        let base_a = views[loop_factor.view_a].clone();
        let base_b = views[loop_factor.view_b].clone();
        let residual_at = |params: &[f64; 12]| -> [f64; 6] {
            let a = fg_apply_pose(
                &base_a,
                &[params[0], params[1], params[2], params[3], params[4], params[5]],
            );
            let b = fg_apply_pose(
                &base_b,
                &[params[6], params[7], params[8], params[9], params[10], params[11]],
            );
            fg_loop_residual(&a, &b, loop_factor)
        };
        let zero = [0.0f64; 12];
        let base_residual = residual_at(&zero);
        let mut jac = [[0.0f64; 12]; 6];
        let eps = 1.0e-6;
        for column in 0..12 {
            let mut probe = zero;
            probe[column] = eps;
            let shifted = residual_at(&probe);
            for row in 0..6 {
                jac[row][column] = (shifted[row] - base_residual[row]) / eps;
            }
        }
        let weight = loop_factor.weight as f64;
        let r2 = base_residual.iter().map(|v| v * v).sum::<f64>();
        let (effective_weight, loop_cost) = if loop_factor.switchable {
            let scale_sq = (FACTOR_GRAPH_LOOP_SWITCH_SCALE as f64).powi(2);
            (
                weight / (1.0 + r2 / scale_sq),
                weight * scale_sq * (1.0 + r2 / scale_sq).ln(),
            )
        } else {
            (weight, weight * r2)
        };
        blocks.loop_cost += loop_cost;
        let mut local_h = [[0.0f64; 12]; 12];
        let mut local_g = [0.0f64; 12];
        for i in 0..12 {
            for row in 0..6 {
                local_g[i] += jac[row][i] * base_residual[row] * effective_weight;
                for j in 0..12 {
                    local_h[i][j] += jac[row][i] * jac[row][j] * effective_weight;
                }
            }
        }
        let map_col = |column: usize| -> Option<usize> {
            let (view_index, local_index) = if column < 6 {
                (loop_factor.view_a, column)
            } else {
                (loop_factor.view_b, column - 6)
            };
            if view_index == 0 {
                None
            } else {
                Some((view_index - 1) * 6 + local_index)
            }
        };
        for i in 0..12 {
            let Some(gi) = map_col(i) else { continue };
            blocks.g_p[gi] += local_g[i];
            for j in 0..12 {
                let Some(gj) = map_col(j) else { continue };
                blocks.h_pp[gi][gj] += local_h[i][j];
            }
        }
    }
    Ok(())
}

fn fg_interpolate_pose(a: &CaptureView, b: &CaptureView, weight: f64) -> CaptureView {
    let mut out = a.clone();
    let w = weight;
    let lerp = |x: f32, y: f32| -> f64 { (1.0 - w) * x as f64 + w * y as f64 };
    let center = [
        lerp(a.center[0], b.center[0]),
        lerp(a.center[1], b.center[1]),
        lerp(a.center[2], b.center[2]),
    ];
    let blend_axis = |x: [f32; 3], y: [f32; 3]| -> Option<[f64; 3]> {
        let v = [
            (1.0 - w) * x[0] as f64 + w * y[0] as f64,
            (1.0 - w) * x[1] as f64 + w * y[1] as f64,
            (1.0 - w) * x[2] as f64 + w * y[2] as f64,
        ];
        let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        (len > 1.0e-9).then_some([v[0] / len, v[1] / len, v[2] / len])
    };
    let Some(forward) = blend_axis(a.forward, b.forward) else {
        return out;
    };
    let Some(mut right) = blend_axis(a.right, b.right) else {
        return out;
    };
    let d = right[0] * forward[0] + right[1] * forward[1] + right[2] * forward[2];
    right = [right[0] - d * forward[0], right[1] - d * forward[1], right[2] - d * forward[2]];
    let rlen = (right[0] * right[0] + right[1] * right[1] + right[2] * right[2]).sqrt();
    if rlen <= 1.0e-9 {
        return out;
    }
    right = [right[0] / rlen, right[1] / rlen, right[2] / rlen];
    let up = [
        forward[1] * right[2] - forward[2] * right[1],
        forward[2] * right[0] - forward[0] * right[2],
        forward[0] * right[1] - forward[1] * right[0],
    ];
    out.center = [center[0] as f32, center[1] as f32, center[2] as f32];
    out.right = [right[0] as f32, right[1] as f32, right[2] as f32];
    out.up = [up[0] as f32, up[1] as f32, up[2] as f32];
    out.forward = [forward[0] as f32, forward[1] as f32, forward[2] as f32];
    out
}

fn fg_rolling_neighbor(
    view_index: usize,
    views: usize,
    row_fraction: f64,
    readout_s: f64,
    frame_s: f64,
) -> Option<(usize, f64)> {
    if readout_s <= 0.0 || views < 2 || frame_s <= 0.0 {
        return None;
    }
    let tau = (row_fraction.clamp(0.0, 1.0) - 0.5) * readout_s;
    if view_index + 1 < views {
        Some((view_index + 1, tau / frame_s))
    } else if view_index > 0 {
        Some((view_index - 1, -tau / frame_s))
    } else {
        None
    }
}

fn fg_blocks(
    evidence: &CaptureEvidence,
    sigma: f64,
    focal_scale: f64,
    radial_k1: f64,
    optimize_focal: bool,
    optimize_radial: bool,
    rolling_readout_s: f64,
    rolling_frame_s: f64,
    weights: Option<&[f64]>,
    loops: &[FactorGraphLoopFactor],
) -> Result<FgBlocks, String> {
    let views = evidence.views.len();
    let points = evidence.points.len();
    let pose_blocks = views.saturating_sub(1);
    let intrinsics = usize::from(optimize_focal) + usize::from(optimize_radial);
    let n_pose = pose_blocks * 6;
    let n = n_pose + intrinsics;
    let mut blocks = FgBlocks {
        pose_blocks,
        h_pp: vec![vec![0.0f64; n]; n],
        g_p: vec![0.0f64; n],
        h_ll: vec![[[0.0f64; 3]; 3]; points],
        g_l: vec![[0.0f64; 3]; points],
        b: vec![std::collections::BTreeMap::new(); points],
        b_intr: vec![vec![[0.0f64; 3]; points]; intrinsics],
        intrinsics,
        cost: 0.0,
        loop_cost: 0.0,
        observations: 0,
        rolling_observations: 0,
    };
    let mut obs_index = 0usize;
    for (point_index, point) in evidence.points.iter().enumerate() {
        let xyz = [
            point.xyz[0] as f64,
            point.xyz[1] as f64,
            point.xyz[2] as f64,
        ];
        for obs in &point.observations {
            let weight = weights
                .and_then(|w| w.get(obs_index).copied())
                .unwrap_or(1.0)
                .max(0.0);
            obs_index += 1;
            let Some(view) = evidence.views.get(obs.view) else {
                return Err(format!(
                    "factor graph: point {point_index} references missing view {}",
                    obs.view
                ));
            };
            let row_fraction = (obs.uv[1] as f64 / view.height.max(1) as f64).clamp(0.0, 1.0);
            let rolling = fg_rolling_neighbor(
                obs.view,
                views,
                row_fraction,
                rolling_readout_s,
                rolling_frame_s,
            );
            let effective = match rolling {
                Some((neighbor, alpha)) => {
                    blocks.rolling_observations += 1;
                    fg_interpolate_pose(view, &evidence.views[neighbor], alpha)
                }
                None => view.clone(),
            };
            let Some((mut r, mut jp, mut jl, mut jf, mut jk)) = fg_factor(
                &effective,
                xyz,
                [obs.uv[0] as f64, obs.uv[1] as f64],
                sigma,
                focal_scale,
                radial_k1,
            ) else {
                return Err(format!(
                    "factor graph: point {point_index} is not projectable in view {}",
                    obs.view
                ));
            };
            if weight != 1.0 {
                let scale = weight.sqrt();
                r[0] *= scale;
                r[1] *= scale;
                jf[0] *= scale;
                jf[1] *= scale;
                jk[0] *= scale;
                jk[1] *= scale;
                for row in 0..2 {
                    for col in 0..6 {
                        jp[row][col] *= scale;
                    }
                    for col in 0..3 {
                        jl[row][col] *= scale;
                    }
                }
            }
            let mut j_intr: Vec<[f64; 2]> = Vec::with_capacity(intrinsics);
            if optimize_focal {
                j_intr.push(jf);
            }
            if optimize_radial {
                j_intr.push(jk);
            }
            blocks.cost += r[0] * r[0] + r[1] * r[1];
            blocks.observations += 1;
            for a in 0..3 {
                blocks.g_l[point_index][a] += jl[0][a] * r[0] + jl[1][a] * r[1];
                for c in 0..3 {
                    blocks.h_ll[point_index][a][c] += jl[0][a] * jl[0][c] + jl[1][a] * jl[1][c];
                }
                for (v, jv) in j_intr.iter().enumerate() {
                    blocks.b_intr[v][point_index][a] += jv[0] * jl[0][a] + jv[1] * jl[1][a];
                }
            }
            for (v, jv) in j_intr.iter().enumerate() {
                let iv = n_pose + v;
                blocks.g_p[iv] += jv[0] * r[0] + jv[1] * r[1];
                for (w, jw) in j_intr.iter().enumerate() {
                    let iw = n_pose + w;
                    blocks.h_pp[iv][iw] += jv[0] * jw[0] + jv[1] * jw[1];
                }
            }
            let mut pose_targets = Vec::with_capacity(2);
            match rolling {
                Some((neighbor, alpha)) => {
                    pose_targets.push((obs.view, 1.0 - alpha));
                    pose_targets.push((neighbor, alpha));
                }
                None => pose_targets.push((obs.view, 1.0)),
            }
            for (target_view, chain) in pose_targets {
                if target_view == 0 || chain == 0.0 {
                    continue;
                }
                let pi = target_view - 1;
                let base = pi * 6;
                let mut jp_target = jp;
                for row in 0..2 {
                    for col in 0..6 {
                        jp_target[row][col] *= chain;
                    }
                }
                for a in 0..6 {
                    blocks.g_p[base + a] += jp_target[0][a] * r[0] + jp_target[1][a] * r[1];
                    for c in 0..6 {
                        blocks.h_pp[base + a][base + c] +=
                            jp_target[0][a] * jp_target[0][c] + jp_target[1][a] * jp_target[1][c];
                    }
                }
                let block = blocks.b[point_index]
                    .entry(pi)
                    .or_insert([[0.0f64; 3]; 6]);
                for a in 0..6 {
                    for c in 0..3 {
                        block[a][c] += jp_target[0][a] * jl[0][c] + jp_target[1][a] * jl[1][c];
                    }
                }
                for (v, jv) in j_intr.iter().enumerate() {
                    let iv = n_pose + v;
                    for a in 0..6 {
                        let cross = jp_target[0][a] * jv[0] + jp_target[1][a] * jv[1];
                        blocks.h_pp[base + a][iv] += cross;
                        blocks.h_pp[iv][base + a] += cross;
                    }
                }
            }
        }
    }
    fg_add_loop_factors(&mut blocks, &evidence.views, loops)?;
    Ok(blocks)
}

fn fg_inverse3(mut a: [[f64; 3]; 3], damp: f64) -> Option<[[f64; 3]; 3]> {
    for i in 0..3 {
        a[i][i] += damp;
    }
    let mut inv = [[0.0f64; 3]; 3];
    for col in 0..3 {
        let mut rhs = [0.0f64; 3];
        rhs[col] = 1.0;
        let solved = solve_linear(
            a.iter().map(|row| row.to_vec()).collect(),
            rhs.to_vec(),
        )?;
        for row in 0..3 {
            inv[row][col] = solved[row];
        }
    }
    Some(inv)
}

fn fg_eigen3_sym(mut a: [[f64; 3]; 3]) -> ([f64; 3], [[f64; 3]; 3]) {
    let mut v = [[1.0f64, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for _ in 0..96 {
        let mut p = 0usize;
        let mut q = 1usize;
        let mut max = a[0][1].abs();
        for (i, j) in [(0, 2), (1, 2)] {
            if a[i][j].abs() > max {
                max = a[i][j].abs();
                p = i;
                q = j;
            }
        }
        if max < 1.0e-14 {
            break;
        }
        let theta = 0.5 * (2.0 * a[p][q]).atan2(a[q][q] - a[p][p]);
        let (s, c) = theta.sin_cos();
        let mpp = a[p][p];
        let mqq = a[q][q];
        let mpq = a[p][q];
        for k in 0..3 {
            if k == p || k == q {
                continue;
            }
            let akp = a[k][p];
            let akq = a[k][q];
            a[k][p] = c * akp - s * akq;
            a[p][k] = a[k][p];
            a[k][q] = s * akp + c * akq;
            a[q][k] = a[k][q];
        }
        a[p][p] = c * c * mpp - 2.0 * s * c * mpq + s * s * mqq;
        a[q][q] = s * s * mpp + 2.0 * s * c * mpq + c * c * mqq;
        a[p][q] = 0.0;
        a[q][p] = 0.0;
        for k in 0..3 {
            let vkp = v[k][p];
            let vkq = v[k][q];
            v[k][p] = c * vkp - s * vkq;
            v[k][q] = s * vkp + c * vkq;
        }
    }
    let mut pairs = [
        (a[0][0], [v[0][0], v[1][0], v[2][0]]),
        (a[1][1], [v[0][1], v[1][1], v[2][1]]),
        (a[2][2], [v[0][2], v[1][2], v[2][2]]),
    ];
    pairs.sort_by(|x, y| y.0.total_cmp(&x.0));
    (
        [pairs[0].0, pairs[1].0, pairs[2].0],
        [pairs[0].1, pairs[1].1, pairs[2].1],
    )
}

fn fg_pseudoinverse3(a: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let (values, vectors) = fg_eigen3_sym(a);
    let tolerance = values[0].max(0.0) * FACTOR_GRAPH_EIGEN_REL_TOL;
    let mut inv = [[0.0f64; 3]; 3];
    for k in 0..3 {
        if values[k] <= tolerance || values[k] <= 0.0 {
            continue;
        }
        for i in 0..3 {
            for j in 0..3 {
                inv[i][j] += vectors[k][i] * vectors[k][j] / values[k];
            }
        }
    }
    inv
}

struct FgStep {
    delta_p: Vec<f64>,
    delta_l: Vec<[f64; 3]>,
}

fn fg_solve_step(blocks: &FgBlocks, lambda: f64) -> Option<FgStep> {
    let n_pose = blocks.pose_blocks * 6;
    let n = n_pose + blocks.intrinsics;
    let points = blocks.h_ll.len();
    let mut inv_ll = Vec::with_capacity(points);
    for j in 0..points {
        inv_ll.push(fg_inverse3(blocks.h_ll[j], lambda)?);
    }
    let mut schur = blocks.h_pp.clone();
    let mut rhs: Vec<f64> = blocks.g_p.iter().map(|v| -v).collect();
    for j in 0..points {
        let inv = &inv_ll[j];
        // 3-vector inv * g_l
        let mut inv_gl = [0.0f64; 3];
        for r in 0..3 {
            for c in 0..3 {
                inv_gl[r] += inv[r][c] * blocks.g_l[j][c];
            }
        }
        for (&pi, bi) in &blocks.b[j] {
            let base_i = pi * 6;
            for a in 0..6 {
                for r in 0..3 {
                    rhs[base_i + a] += bi[a][r] * inv_gl[r];
                }
            }
            for (&pk, bk) in &blocks.b[j] {
                let base_k = pk * 6;
                // tmp = inv * bk^T (3x6)
                let mut tmp = [[0.0f64; 6]; 3];
                for r in 0..3 {
                    for a in 0..6 {
                        let mut sum = 0.0;
                        for t in 0..3 {
                            sum += inv[r][t] * bk[a][t];
                        }
                        tmp[r][a] = sum;
                    }
                }
                for a in 0..6 {
                    for c in 0..6 {
                        let mut sum = 0.0;
                        for r in 0..3 {
                            sum += bi[a][r] * tmp[r][c];
                        }
                        schur[base_i + a][base_k + c] -= sum;
                    }
                }
            }
        }
        if blocks.intrinsics > 0 {
            let mut inv_b = vec![[0.0f64; 3]; blocks.intrinsics];
            for v in 0..blocks.intrinsics {
                let bv = blocks.b_intr[v][j];
                for r in 0..3 {
                    for c in 0..3 {
                        inv_b[v][r] += inv[r][c] * bv[c];
                    }
                }
                let iv = n_pose + v;
                rhs[iv] += bv[0] * inv_gl[0] + bv[1] * inv_gl[1] + bv[2] * inv_gl[2];
                for (&pi, bi) in &blocks.b[j] {
                    let base_i = pi * 6;
                    for a in 0..6 {
                        let mut sum = 0.0;
                        for r in 0..3 {
                            sum += bi[a][r] * inv_b[v][r];
                        }
                        schur[base_i + a][iv] -= sum;
                        schur[iv][base_i + a] -= sum;
                    }
                }
            }
            for v in 0..blocks.intrinsics {
                let bv = blocks.b_intr[v][j];
                for w in 0..blocks.intrinsics {
                    let iw = n_pose + w;
                    let correction = bv[0] * inv_b[w][0]
                        + bv[1] * inv_b[w][1]
                        + bv[2] * inv_b[w][2];
                    let iv = n_pose + v;
                    schur[iv][iw] -= correction;
                }
            }
        }
    }
    for i in 0..n {
        schur[i][i] += lambda;
    }
    let delta_p = if n == 0 {
        Vec::new()
    } else {
        solve_linear(schur, rhs)?
    };
    let mut delta_l = vec![[0.0f64; 3]; points];
    for j in 0..points {
        let inv = &inv_ll[j];
        let mut local = [
            blocks.g_l[j][0],
            blocks.g_l[j][1],
            blocks.g_l[j][2],
        ];
        for (&pi, bi) in &blocks.b[j] {
            let base = pi * 6;
            for r in 0..3 {
                let mut sum = 0.0;
                for a in 0..6 {
                    sum += bi[a][r] * delta_p[base + a];
                }
                local[r] += sum;
            }
        }
        for v in 0..blocks.intrinsics {
            let idx = n_pose + v;
            for r in 0..3 {
                local[r] += blocks.b_intr[v][j][r] * delta_p[idx];
            }
        }
        for r in 0..3 {
            let mut sum = 0.0;
            for c in 0..3 {
                sum += inv[r][c] * local[c];
            }
            delta_l[j][r] = -sum;
        }
    }
    Some(FgStep { delta_p, delta_l })
}

fn fg_apply_step(
    evidence: &CaptureEvidence,
    step: &FgStep,
    gauge_center: [f64; 3],
    gauge_radius: f64,
) -> CaptureEvidence {
    let mut out = evidence.clone();
    for (view_index, view) in out.views.iter_mut().enumerate().skip(1) {
        let base = (view_index - 1) * 6;
        let w = [
            step.delta_p[base],
            step.delta_p[base + 1],
            step.delta_p[base + 2],
        ];
        let t = [
            step.delta_p[base + 3],
            step.delta_p[base + 4],
            step.delta_p[base + 5],
        ];
        let center = [
            view.center[0] as f64 + t[0],
            view.center[1] as f64 + t[1],
            view.center[2] as f64 + t[2],
        ];
        let rotate = |axis: [f32; 3]| -> [f32; 3] {
            let r = fg_rotate([axis[0] as f64, axis[1] as f64, axis[2] as f64], w);
            [r[0] as f32, r[1] as f32, r[2] as f32]
        };
        view.center = [center[0] as f32, center[1] as f32, center[2] as f32];
        view.right = rotate(view.right);
        view.up = rotate(view.up);
        view.forward = rotate(view.forward);
    }
    for (point, delta) in out.points.iter_mut().zip(&step.delta_l) {
        point.xyz = [
            (point.xyz[0] as f64 + delta[0]) as f32,
            (point.xyz[1] as f64 + delta[1]) as f32,
            (point.xyz[2] as f64 + delta[2]) as f32,
        ];
    }
    // Canonical monocular scale gauge: rescale landmark positions and
    // non-pinned camera centers about the pinned view center to keep the
    // landmark RMS radius fixed. Scaling about the pinned camera center
    // preserves every perspective projection exactly.
    if gauge_radius > 1.0e-9 && !out.points.is_empty() {
        let mut sum_sq = 0.0f64;
        for point in &out.points {
            for axis in 0..3 {
                let d = point.xyz[axis] as f64 - gauge_center[axis];
                sum_sq += d * d;
            }
        }
        let current =
            (sum_sq / out.points.len() as f64).sqrt();
        if current > 1.0e-9 && current.is_finite() {
            let scale = gauge_radius / current;
            if (scale - 1.0).abs() > 1.0e-12 {
                for view in out.views.iter_mut().skip(1) {
                    for axis in 0..3 {
                        let d = view.center[axis] as f64 - gauge_center[axis];
                        view.center[axis] = (gauge_center[axis] + d * scale) as f32;
                    }
                }
                for point in out.points.iter_mut() {
                    for axis in 0..3 {
                        let d = point.xyz[axis] as f64 - gauge_center[axis];
                        point.xyz[axis] = (gauge_center[axis] + d * scale) as f32;
                    }
                }
            }
        }
    }
    out
}

fn fg_pose_observability(blocks: &FgBlocks, _evidence: &CaptureEvidence) -> (usize, f32) {
    let n_pose = blocks.pose_blocks * 6;
    let n = n_pose + blocks.intrinsics;
    if n == 0 {
        return (0, 0.0);
    }
    let mut schur = blocks.h_pp.clone();
    for j in 0..blocks.h_ll.len() {
        let inv = fg_pseudoinverse3(blocks.h_ll[j]);
        for (&pi, bi) in &blocks.b[j] {
            let base_i = pi * 6;
            for (&pk, bk) in &blocks.b[j] {
                let base_k = pk * 6;
                let mut tmp = [[0.0f64; 6]; 3];
                for r in 0..3 {
                    for a in 0..6 {
                        let mut sum = 0.0;
                        for t in 0..3 {
                            sum += inv[r][t] * bk[a][t];
                        }
                        tmp[r][a] = sum;
                    }
                }
                for a in 0..6 {
                    for c in 0..6 {
                        let mut sum = 0.0;
                        for r in 0..3 {
                            sum += bi[a][r] * tmp[r][c];
                        }
                        schur[base_i + a][base_k + c] -= sum;
                    }
                }
            }
        }
        if blocks.intrinsics > 0 {
            let mut inv_b = vec![[0.0f64; 3]; blocks.intrinsics];
            for v in 0..blocks.intrinsics {
                let bv = blocks.b_intr[v][j];
                for r in 0..3 {
                    for c in 0..3 {
                        inv_b[v][r] += inv[r][c] * bv[c];
                    }
                }
                let iv = n_pose + v;
                for (&pi, bi) in &blocks.b[j] {
                    let base_i = pi * 6;
                    for a in 0..6 {
                        let mut sum = 0.0;
                        for r in 0..3 {
                            sum += bi[a][r] * inv_b[v][r];
                        }
                        schur[base_i + a][iv] -= sum;
                        schur[iv][base_i + a] -= sum;
                    }
                }
            }
            for v in 0..blocks.intrinsics {
                let bv = blocks.b_intr[v][j];
                for w in 0..blocks.intrinsics {
                    let iw = n_pose + w;
                    let correction = bv[0] * inv_b[w][0]
                        + bv[1] * inv_b[w][1]
                        + bv[2] * inv_b[w][2];
                    let iv = n_pose + v;
                    schur[iv][iw] -= correction;
                }
            }
        }
    }
    // Symmetric Jacobi eigen-decomposition of the Schur matrix.
    let mut v = vec![vec![0.0f64; n]; n];
    for (i, row) in v.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    for _ in 0..(n * n * 32).max(64) {
        let mut max_off = 0.0f64;
        let mut p = 0usize;
        let mut q = 1usize;
        for i in 0..n {
            for j in (i + 1)..n {
                let value = schur[i][j].abs();
                if value > max_off {
                    max_off = value;
                    p = i;
                    q = j;
                }
            }
        }
        if max_off < 1.0e-12 {
            break;
        }
        let theta = 0.5 * (2.0 * schur[p][q]).atan2(schur[q][q] - schur[p][p]);
        let (s, c) = theta.sin_cos();
        let mpp = schur[p][p];
        let mqq = schur[q][q];
        let mpq = schur[p][q];
        for k in 0..n {
            if k == p || k == q {
                continue;
            }
            let akp = schur[k][p];
            let akq = schur[k][q];
            schur[k][p] = c * akp - s * akq;
            schur[p][k] = schur[k][p];
            schur[k][q] = s * akp + c * akq;
            schur[q][k] = schur[k][q];
        }
        schur[p][p] = c * c * mpp - 2.0 * s * c * mpq + s * s * mqq;
        schur[q][q] = s * s * mpp + 2.0 * s * c * mpq + c * c * mqq;
        schur[p][q] = 0.0;
        schur[q][p] = 0.0;
        for k in 0..n {
            let vkp = v[k][p];
            let vkq = v[k][q];
            v[k][p] = c * vkp - s * vkq;
            v[k][q] = s * vkp + c * vkq;
        }
    }
    let mut values: Vec<f64> = (0..n).map(|i| schur[i][i]).collect();
    values.sort_by(|a, b| b.total_cmp(a));
    let largest = values[0].max(0.0);
    if largest <= 0.0 {
        return (0, 0.0);
    }
    let tolerance = largest * FACTOR_GRAPH_EIGEN_REL_TOL;
    let mut rank = 0usize;
    let mut smallest_observable = f64::INFINITY;
    for value in values {
        if value > tolerance {
            rank += 1;
            smallest_observable = smallest_observable.min(value);
        }
    }
    let condition = if rank == 0 {
        0.0
    } else {
        (largest / smallest_observable.max(1.0e-30)).sqrt() as f32
    };
    (rank, condition)
}

fn fg_observation_residuals(
    evidence: &CaptureEvidence,
    sigma: f64,
    focal_scale: f64,
    radial_k1: f64,
) -> Vec<f32> {
    let mut out = Vec::new();
    for point in &evidence.points {
        let xyz = [
            point.xyz[0] as f64,
            point.xyz[1] as f64,
            point.xyz[2] as f64,
        ];
        for obs in &point.observations {
            let Some(view) = evidence.views.get(obs.view) else {
                out.push(f32::INFINITY);
                continue;
            };
            if let Some((r, _, _, _, _)) = fg_factor(
                view,
                xyz,
                [obs.uv[0] as f64, obs.uv[1] as f64],
                sigma,
                focal_scale,
                radial_k1,
            ) {
                let ax = ((r[0] * r[0] + r[1] * r[1]) * 0.5).sqrt();
                out.push((ax * sigma) as f32);
            } else {
                out.push(f32::INFINITY);
            }
        }
    }
    out
}

fn fg_residual_stats(
    evidence: &CaptureEvidence,
    sigma: f64,
    focal_scale: f64,
    radial_k1: f64,
) -> (f32, f32) {
    let mut residuals = fg_observation_residuals(evidence, sigma, focal_scale, radial_k1);
    if residuals.is_empty() {
        return (0.0, 0.0);
    }
    residuals.sort_by(f32::total_cmp);
    let median = residuals[residuals.len() / 2];
    let p90_index = ((residuals.len() as f32 * 0.90).ceil() as usize)
        .saturating_sub(1)
        .min(residuals.len() - 1);
    (median, residuals[p90_index])
}

fn fg_observation_weights(
    evidence: &CaptureEvidence,
    sigma: f64,
    focal_scale: f64,
    radial_k1: f64,
    huber_delta_px: f64,
) -> Vec<f64> {
    if huber_delta_px <= 0.0 {
        return vec![1.0; evidence.points.iter().map(|p| p.observations.len()).sum()];
    }
    fg_observation_residuals(evidence, sigma, focal_scale, radial_k1)
        .into_iter()
        .map(|residual| {
            if !residual.is_finite() {
                0.0
            } else if residual as f64 <= huber_delta_px {
                1.0
            } else {
                (huber_delta_px / residual as f64).max(0.0)
            }
        })
        .collect()
}

fn fg_distinct_views(point: &CapturePoint) -> usize {
    let mut views: Vec<usize> = point.observations.iter().map(|obs| obs.view).collect();
    views.sort_unstable();
    views.dedup();
    views.len()
}

fn fg_prune_singular_landmarks(
    evidence: &CaptureEvidence,
    sigma: f64,
    focal_scale: f64,
    radial_k1: f64,
) -> Result<(CaptureEvidence, usize), String> {
    let blocks = fg_blocks(
        evidence,
        sigma,
        focal_scale,
        radial_k1,
        false,
        false,
        0.0,
        0.0,
        None,
        &[],
    )?;
    let mut kept = Vec::new();
    let mut pruned = 0usize;
    for (index, point) in evidence.points.iter().enumerate() {
        if fg_distinct_views(point) < 2 {
            pruned += 1;
            continue;
        }
        let eigen = fg_eigen3_sym(blocks.h_ll[index]).0;
        let largest = eigen[0].max(0.0);
        if largest <= 0.0 || eigen[2] <= largest * FACTOR_GRAPH_EIGEN_REL_TOL {
            pruned += 1;
            continue;
        }
        kept.push(point.clone());
    }
    if kept.is_empty() || pruned == 0 {
        return Ok((evidence.clone(), 0));
    }
    Ok((
        CaptureEvidence {
            views: evidence.views.clone(),
            points: kept,
        },
        pruned,
    ))
}

fn fg_filter_outliers(
    evidence: &CaptureEvidence,
    sigma: f64,
    focal_scale: f64,
    radial_k1: f64,
    threshold_px: f64,
) -> Result<(CaptureEvidence, usize, usize), String> {
    let residues = fg_observation_residuals(evidence, sigma, focal_scale, radial_k1);
    let mut cursor = 0usize;
    let mut points = Vec::new();
    let mut dropped_observations = 0usize;
    let mut dropped_landmarks = 0usize;
    for point in &evidence.points {
        let mut observations = Vec::new();
        for obs in &point.observations {
            let residual = residues.get(cursor).copied().unwrap_or(f32::INFINITY);
            cursor += 1;
            if residual.is_finite() && residual as f64 <= threshold_px {
                observations.push(*obs);
            } else {
                dropped_observations += 1;
            }
        }
        let mut views: Vec<usize> = observations.iter().map(|o| o.view).collect();
        views.sort_unstable();
        views.dedup();
        if views.len() < 2 {
            if !observations.is_empty() {
                dropped_observations += observations.len();
            }
            dropped_landmarks += 1;
            continue;
        }
        points.push(CapturePoint {
            xyz: point.xyz,
            normal: point.normal,
            observations,
        });
    }
    if points.is_empty() || dropped_observations == 0 {
        return Ok((evidence.clone(), 0, 0));
    }
    Ok((
        CaptureEvidence {
            views: evidence.views.clone(),
            points,
        },
        dropped_observations,
        dropped_landmarks,
    ))
}

struct FgLmResult {
    evidence: CaptureEvidence,
    iterations: usize,
    initial_cost: f64,
    final_focal_scale: f64,
    final_radial_k1: f64,
    converged: bool,
}

fn fg_lm_pass(
    evidence: &CaptureEvidence,
    options: &FactorGraphOptions,
    sigma: f64,
    focal_scale: f64,
    radial_k1: f64,
    loops: &[FactorGraphLoopFactor],
) -> Result<FgLmResult, String> {
    let mut focal_scale = focal_scale;
    let mut radial_k1 = radial_k1;
    let optimize_focal = options.optimize_focal_scale;
    let optimize_radial = options.optimize_radial_k1;
    let initial_blocks = fg_blocks(
        evidence,
        sigma,
        focal_scale,
        radial_k1,
        optimize_focal,
        optimize_radial,
        options.rolling_shutter_readout_s as f64,
        options.rolling_shutter_frame_s as f64,
        None,
        loops,
    )?;
    let initial_cost = initial_blocks.cost;
    let gauge_center = [
        evidence.views[0].center[0] as f64,
        evidence.views[0].center[1] as f64,
        evidence.views[0].center[2] as f64,
    ];
    let gauge_radius = {
        let mut sum_sq = 0.0f64;
        for point in &evidence.points {
            for axis in 0..3 {
                let d = point.xyz[axis] as f64 - gauge_center[axis];
                sum_sq += d * d;
            }
        }
        (sum_sq / evidence.points.len().max(1) as f64).sqrt().max(1.0e-9)
    };
    let mut current = evidence.clone();
    let mut lambda = options.lambda_init.max(1.0e-12);
    let mut iterations = 0usize;
    let mut converged = false;
    for _ in 0..options.max_iterations {
        let weights = fg_observation_weights(
            &current,
            sigma,
            focal_scale,
            radial_k1,
            options.huber_delta_px as f64,
        );
        let blocks = fg_blocks(
            &current,
            sigma,
            focal_scale,
            radial_k1,
            optimize_focal,
            optimize_radial,
            options.rolling_shutter_readout_s as f64,
            options.rolling_shutter_frame_s as f64,
            Some(&weights),
            loops,
        )?;
        let Some(step) = fg_solve_step(&blocks, lambda) else {
            lambda *= 10.0;
            if lambda > FACTOR_GRAPH_LAMBDA_MAX {
                break;
            }
            continue;
        };
        let candidate = fg_apply_step(&current, &step, gauge_center, gauge_radius);
        let n_pose = blocks.pose_blocks * 6;
        let focal_slot = if optimize_focal { 0 } else { usize::MAX };
        let radial_slot = if optimize_radial {
            usize::from(optimize_focal)
        } else {
            usize::MAX
        };
        let candidate_focal = if optimize_focal && focal_slot < blocks.intrinsics {
            let delta_log = step.delta_p[n_pose + focal_slot];
            if delta_log.is_finite() {
                (focal_scale * delta_log.exp()).clamp(0.2, 5.0)
            } else {
                focal_scale
            }
        } else {
            focal_scale
        };
        let candidate_radial = if optimize_radial && radial_slot < blocks.intrinsics {
            let delta = step.delta_p[n_pose + radial_slot];
            if delta.is_finite() {
                (radial_k1 + delta).clamp(-2.0, 2.0)
            } else {
                radial_k1
            }
        } else {
            radial_k1
        };
        let Ok(candidate_blocks) = fg_blocks(
            &candidate,
            sigma,
            candidate_focal,
            candidate_radial,
            optimize_focal,
            optimize_radial,
            options.rolling_shutter_readout_s as f64,
            options.rolling_shutter_frame_s as f64,
            Some(&weights),
            loops,
        ) else {
            lambda *= 10.0;
            if lambda > FACTOR_GRAPH_LAMBDA_MAX {
                break;
            }
            continue;
        };
        let current_total = blocks.cost + blocks.loop_cost;
        let candidate_total = candidate_blocks.cost + candidate_blocks.loop_cost;
        if candidate_total < current_total {
            let rel_drop =
                (current_total - candidate_total) / current_total.max(1.0e-12);
            let step_norm = step
                .delta_p
                .iter()
                .fold(0.0f64, |acc, v| acc.max(v.abs()))
                .max(
                    step.delta_l
                        .iter()
                        .flat_map(|v| v.iter())
                        .fold(0.0f64, |acc, v| acc.max(v.abs())),
                );
            current = candidate;
            focal_scale = candidate_focal;
            radial_k1 = candidate_radial;
            iterations += 1;
            lambda = (lambda * 0.3).max(1.0e-9);
            if rel_drop < 1.0e-10 || step_norm < 1.0e-8 {
                converged = true;
                break;
            }
        } else {
            lambda *= 10.0;
            if lambda > FACTOR_GRAPH_LAMBDA_MAX {
                break;
            }
        }
    }
    let _ = fg_blocks(
        &current,
        sigma,
        focal_scale,
        radial_k1,
        optimize_focal,
        optimize_radial,
        options.rolling_shutter_readout_s as f64,
        options.rolling_shutter_frame_s as f64,
        None,
        loops,
    )?;
    Ok(FgLmResult {
        evidence: current,
        iterations,
        initial_cost,
        final_focal_scale: focal_scale,
        final_radial_k1: radial_k1,
        converged,
    })
}

/// Joint pose-landmark factor graph refinement with Schur-complement
/// elimination, Levenberg damping, pinned first-view gauge, Huber IRLS
/// observation weights, singular-landmark pruning, bounded outlier removal
/// and whitened reprojection support checks.
pub fn factor_graph_refine(
    evidence: &CaptureEvidence,
    options: &FactorGraphOptions,
) -> Result<(CaptureEvidence, FactorGraphSummary), String> {
    factor_graph_refine_with_loops(evidence, options, &[])
}

/// Joint pose-landmark factor graph refinement with optional explicit
/// pose-graph loop-closure factors.
pub fn factor_graph_refine_with_loops(
    evidence: &CaptureEvidence,
    options: &FactorGraphOptions,
    loops: &[FactorGraphLoopFactor],
) -> Result<(CaptureEvidence, FactorGraphSummary), String> {
    if !options.sigma_px.is_finite() || options.sigma_px <= 0.0 {
        return Err("factor graph: sigma_px must be finite and positive".into());
    }
    if options.max_iterations == 0 {
        return Err("factor graph: max_iterations must be non-zero".into());
    }
    if !options.lambda_init.is_finite() || options.lambda_init <= 0.0 {
        return Err("factor graph: lambda_init must be finite and positive".into());
    }
    if !options.focal_scale.is_finite() || options.focal_scale <= 0.0 {
        return Err("factor graph: focal_scale must be finite and positive".into());
    }
    if !options.huber_delta_px.is_finite() || options.huber_delta_px < 0.0 {
        return Err("factor graph: huber_delta_px must be finite and non-negative".into());
    }
    if !options.outlier_threshold_px.is_finite() || options.outlier_threshold_px < 0.0 {
        return Err(
            "factor graph: outlier_threshold_px must be finite and non-negative".into(),
        );
    }
    if !options.max_outlier_fraction.is_finite()
        || !(0.0..=1.0).contains(&options.max_outlier_fraction)
    {
        return Err("factor graph: max_outlier_fraction must be in [0,1]".into());
    }
    for (idx, view) in evidence.views.iter().enumerate() {
        view.validate()
            .map_err(|error| format!("factor graph: view {idx}: {error}"))?;
    }
    if evidence.views.is_empty() || evidence.points.is_empty() {
        return Err("factor graph: need views and points".into());
    }
    for (idx, point) in evidence.points.iter().enumerate() {
        if !point.xyz.iter().all(|v| v.is_finite()) {
            return Err(format!("factor graph: point {idx} is not finite"));
        }
        for obs in &point.observations {
            if obs.view >= evidence.views.len() {
                return Err(format!(
                    "factor graph: point {idx} references missing view {}",
                    obs.view
                ));
            }
            if !obs.uv.iter().all(|v| v.is_finite()) {
                return Err(format!("factor graph: point {idx} uv is not finite"));
            }
        }
    }
    if !options.radial_k1.is_finite() {
        return Err("factor graph: radial_k1 must be finite".into());
    }
    if !options.rolling_shutter_readout_s.is_finite()
        || options.rolling_shutter_readout_s < 0.0
    {
        return Err(
            "factor graph: rolling_shutter_readout_s must be finite and non-negative".into(),
        );
    }
    if !options.rolling_shutter_frame_s.is_finite() || options.rolling_shutter_frame_s <= 0.0 {
        return Err(
            "factor graph: rolling_shutter_frame_s must be finite and positive".into(),
        );
    }
    let sigma = options.sigma_px as f64;
    let mut focal_scale = options.focal_scale as f64;
    let mut radial_k1 = options.radial_k1 as f64;
    let optimize_focal = options.optimize_focal_scale;
    let optimize_radial = options.optimize_radial_k1;
    let intrinsics_variables =
        usize::from(optimize_focal) + usize::from(optimize_radial);
    let original_blocks = fg_blocks(
        evidence,
        sigma,
        focal_scale,
        radial_k1,
        optimize_focal,
        optimize_radial,
        options.rolling_shutter_readout_s as f64,
        options.rolling_shutter_frame_s as f64,
        None,
        loops,
    )?;
    let observations_original = original_blocks.observations;
    if observations_original == 0 {
        return Err("factor graph: no observations".into());
    }
    let rms_px = |cost: f64, observations: usize| -> f32 {
        ((cost.max(0.0) / (2.0 * observations.max(1) as f64)).sqrt() * sigma) as f32
    };
    let pose_vars = evidence.views.len().saturating_sub(1) * 6;
    let landmark_vars = evidence.points.len() * 3;
    let original_multiview = evidence
        .points
        .iter()
        .filter(|point| fg_distinct_views(point) >= 2)
        .count();
    if evidence.views.len() < 2 || original_multiview < FACTOR_GRAPH_MIN_MULTIVIEW_POINTS {
        let summary = FactorGraphSummary {
            iterations: 0,
            observations: observations_original,
            pose_variables: pose_vars,
            landmark_variables: landmark_vars,
            pinned_view: 0,
            gauge_dimensions: 7,
            intrinsics_variables,
            calibrated_focal_scale: focal_scale as f32,
            calibrated_radial_k1: radial_k1 as f32,
            rolling_shutter_observations: original_blocks.rolling_observations,
            initial_cost: original_blocks.cost,
            final_cost: original_blocks.cost,
            loop_cost: original_blocks.loop_cost,
            loops_switched_off: 0,
            initial_rms_px: rms_px(original_blocks.cost, observations_original),
            final_rms_px: rms_px(original_blocks.cost, observations_original),
            pose_rank: 0,
            expected_pose_rank: (pose_vars + intrinsics_variables).saturating_sub(1),
            pose_condition_number: 0.0,
            median_axis_residual_px: rms_px(original_blocks.cost, observations_original),
            p90_axis_residual_px: rms_px(original_blocks.cost, observations_original),
            pruned_landmarks: 0,
            outlier_observations: 0,
            outlier_fraction: 0.0,
            multiview_landmarks: original_multiview,
            depth_observable_landmarks: 0,
            observability_ok: false,
            converged: false,
            refused: Some(
                "no landmark observed from >=2 views; pose graph is gauge-unobservable".into(),
            ),
            provenance: Origin::Inferred,
        };
        return Ok((evidence.clone(), summary));
    }
    let (mut working, pruned_landmarks) =
        fg_prune_singular_landmarks(evidence, sigma, focal_scale, radial_k1)?;
    let working_blocks = fg_blocks(
        &working,
        sigma,
        focal_scale,
        radial_k1,
        optimize_focal,
        optimize_radial,
        options.rolling_shutter_readout_s as f64,
        options.rolling_shutter_frame_s as f64,
        None,
        loops,
    )?;
    let working_observations = working_blocks.observations;
    if working_observations == 0 {
        return Err("factor graph: no observations after singular landmark pruning".into());
    }
    let mut iterations = 0usize;
    let mut converged = false;
    let mut initial_cost = working_blocks.cost;
    let mut had_initial = false;
    let mut final_result: Option<FgLmResult> = None;
    for pass in 0..3 {
        let result = fg_lm_pass(&working, options, sigma, focal_scale, radial_k1, loops)?;
        focal_scale = result.final_focal_scale;
        radial_k1 = result.final_radial_k1;
        if !had_initial {
            initial_cost = result.initial_cost;
            had_initial = true;
        }
        iterations += result.iterations;
        converged = result.converged;
        if options.outlier_threshold_px > 0.0 && pass < 2 {
            let (filtered, dropped_observations, _dropped_landmarks) = fg_filter_outliers(
                &result.evidence,
                sigma,
                focal_scale,
                radial_k1,
                options.outlier_threshold_px as f64,
            )?;
            if dropped_observations > 0 {
                working = filtered;
                final_result = Some(result);
                continue;
            }
        }
        final_result = Some(result);
        break;
    }
    let result = final_result.ok_or("factor graph: no refinement pass completed")?;
    let current = result.evidence;
    let final_blocks = fg_blocks(
        &current,
        sigma,
        focal_scale,
        radial_k1,
        optimize_focal,
        optimize_radial,
        options.rolling_shutter_readout_s as f64,
        options.rolling_shutter_frame_s as f64,
        None,
        loops,
    )?;
    let observations = final_blocks.observations;
    let final_cost = final_blocks.cost;
    let final_rms_px = rms_px(final_cost, observations);
    let (median_axis_residual_px, p90_axis_residual_px) =
        fg_residual_stats(&current, sigma, focal_scale, radial_k1);
    if final_rms_px <= FACTOR_GRAPH_RMS_FLOOR_PX {
        converged = true;
    }
    let outlier_observations = working_observations.saturating_sub(observations);
    let outlier_fraction = if working_observations == 0 {
        0.0
    } else {
        outlier_observations as f32 / working_observations as f32
    };
    let multiview_points = current
        .points
        .iter()
        .filter(|point| fg_distinct_views(point) >= 2)
        .count();
    let (pose_rank, pose_condition_number) = fg_pose_observability(&final_blocks, &current);
    let expected_pose_rank = (pose_vars + intrinsics_variables).saturating_sub(1);
    let mut depth_observable_landmarks = 0usize;
    for (index, point) in current.points.iter().enumerate() {
        if fg_distinct_views(point) < 2 {
            continue;
        }
        let eigen = fg_eigen3_sym(final_blocks.h_ll[index]).0;
        let largest = eigen[0].max(0.0);
        if largest > 0.0 && eigen[2] > largest * FACTOR_GRAPH_EIGEN_REL_TOL {
            depth_observable_landmarks += 1;
        }
    }
    let pose_ok = (pose_vars + intrinsics_variables) == 0 || pose_rank >= expected_pose_rank;
    let depth_ok = depth_observable_landmarks >= multiview_points;
    let observability_ok = pose_ok && depth_ok;
    let mut refused = None;
    if !observability_ok {
        refused = Some(format!(
            "observability refused: pose rank {pose_rank}/{pose_vars} (expected >={expected_pose_rank}), depth-observable landmarks {depth_observable_landmarks}/{multiview_points}; weak parallax or inconsistent associations"
        ));
    } else if outlier_fraction > options.max_outlier_fraction {
        refused = Some(format!(
            "outlier fraction {outlier_fraction:.3} ({outlier_observations}/{working_observations}) exceeds prior {:.3}",
            options.max_outlier_fraction
        ));
    } else if final_rms_px > FACTOR_GRAPH_MAX_SUPPORTED_RMS_PX {
        refused = Some(format!(
            "final rms {final_rms_px:.3} px exceeds support prior {FACTOR_GRAPH_MAX_SUPPORTED_RMS_PX:.3} px"
        ));
    }
    let summary = FactorGraphSummary {
        iterations,
        observations,
        pose_variables: pose_vars,
        landmark_variables: current.points.len() * 3,
        pinned_view: 0,
        gauge_dimensions: 7,
        intrinsics_variables,
        calibrated_focal_scale: focal_scale as f32,
        calibrated_radial_k1: radial_k1 as f32,
        rolling_shutter_observations: final_blocks.rolling_observations,
        initial_cost,
        final_cost,
        loop_cost: final_blocks.loop_cost,
        loops_switched_off: fg_count_switched_off_loops(&current.views, loops),
        initial_rms_px: rms_px(initial_cost, working_observations),
        final_rms_px,
        pose_rank,
        expected_pose_rank,
        pose_condition_number,
        median_axis_residual_px,
        p90_axis_residual_px,
        pruned_landmarks,
        outlier_observations,
        outlier_fraction,
        multiview_landmarks: multiview_points,
        depth_observable_landmarks,
        observability_ok,
        converged,
        refused,
        provenance: Origin::Inferred,
    };
    Ok((current, summary))
}

/// One incremental smoothing step over a growing prefix of views.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct IncrementalRefinementStep {
    pub cumulative_views: usize,
    pub active_landmarks: usize,
    pub observations: usize,
    pub iterations: usize,
    pub initial_rms_px: f32,
    pub final_rms_px: f32,
    pub pose_rank: usize,
    pub expected_pose_rank: usize,
    pub observability_ok: bool,
    pub refused: Option<String>,
}

/// Incremental smoothing over observed view batches: refine each growing view
/// prefix using the previous prefix's refined poses/landmarks as warm start,
/// and return final refined evidence plus per-step diagnostics.
pub fn factor_graph_refine_incremental(
    evidence: &CaptureEvidence,
    options: &FactorGraphOptions,
    increments: &[usize],
) -> Result<(CaptureEvidence, Vec<IncrementalRefinementStep>), String> {
    if increments.is_empty() || increments.iter().any(|n| *n == 0) {
        return Err("incremental factor graph: increments must be non-empty and positive".into());
    }
    if increments.iter().sum::<usize>() != evidence.views.len() {
        return Err("incremental factor graph: increments must sum to view count".into());
    }
    if evidence.views.is_empty() || evidence.points.is_empty() {
        return Err("incremental factor graph: need views and points".into());
    }
    let mut global_views = evidence.views.clone();
    let mut global_points = evidence.points.clone();
    let mut steps = Vec::with_capacity(increments.len());
    let mut cumulative = 0usize;
    for increment in increments {
        cumulative += *increment;
        let mut prefix_points = Vec::new();
        let mut point_map = Vec::new();
        for (global_index, point) in global_points.iter().enumerate() {
            let observations: Vec<CaptureObservation> = point
                .observations
                .iter()
                .copied()
                .filter(|obs| obs.view < cumulative)
                .collect();
            let mut distinct: Vec<usize> = observations.iter().map(|obs| obs.view).collect();
            distinct.sort_unstable();
            distinct.dedup();
            if distinct.len() < 2 {
                continue;
            }
            point_map.push(global_index);
            prefix_points.push(CapturePoint {
                xyz: point.xyz,
                normal: point.normal,
                observations,
            });
        }
        if prefix_points.is_empty() {
            return Err(format!(
                "incremental factor graph: prefix of {cumulative} views has no multiview landmarks"
            ));
        }
        let prefix_evidence = CaptureEvidence {
            views: global_views[..cumulative].to_vec(),
            points: prefix_points,
        };
        let (refined, summary) = factor_graph_refine(&prefix_evidence, options)?;
        for view_index in 0..cumulative {
            global_views[view_index] = refined.views[view_index].clone();
        }
        // Warm-start global landmarks with nearest refined prefix landmark.
        let mut updates: Vec<(usize, [f32; 3])> = Vec::with_capacity(prefix_evidence.points.len());
        for (prefix_index, input_point) in prefix_evidence.points.iter().enumerate() {
            let mut best: Option<(f32, [f32; 3])> = None;
            for candidate in &refined.points {
                let dist = ((candidate.xyz[0] - input_point.xyz[0]).powi(2)
                    + (candidate.xyz[1] - input_point.xyz[1]).powi(2)
                    + (candidate.xyz[2] - input_point.xyz[2]).powi(2))
                .sqrt();
                if best.is_none_or(|(best_dist, _)| dist < best_dist) {
                    best = Some((dist, candidate.xyz));
                }
            }
            if let Some((_, xyz)) = best {
                updates.push((point_map[prefix_index], xyz));
            }
        }
        for (global_index, xyz) in updates {
            global_points[global_index].xyz = xyz;
        }
        steps.push(IncrementalRefinementStep {
            cumulative_views: cumulative,
            active_landmarks: refined.points.len(),
            observations: summary.observations,
            iterations: summary.iterations,
            initial_rms_px: summary.initial_rms_px,
            final_rms_px: summary.final_rms_px,
            pose_rank: summary.pose_rank,
            expected_pose_rank: summary.expected_pose_rank,
            observability_ok: summary.observability_ok,
            refused: summary.refused,
        });
    }
    Ok((
        CaptureEvidence {
            views: global_views,
            points: global_points,
        },
        steps,
    ))
}

/// Deterministic outer calibration result for shared focal scale and radial
/// distortion coefficient.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct IntrinsicsCalibration {
    pub focal_scale: f32,
    pub radial_k1: f32,
    pub initial_cost: f64,
    pub final_cost: f64,
    pub evaluations: usize,
    pub converged: bool,
    pub provenance: Origin,
}

/// Deterministic pattern-search calibration of shared focal scale and radial
/// distortion k1, with each evaluation running the full factor graph at fixed
/// intrinsics and minimizing unweighted reprojection cost (outlier gating
/// disabled during calibration to keep the objective comparable).
pub fn calibrate_factor_graph_intrinsics(
    evidence: &CaptureEvidence,
    options: &FactorGraphOptions,
) -> Result<IntrinsicsCalibration, String> {
    if !options.focal_scale.is_finite() || options.focal_scale <= 0.0 {
        return Err("intrinsics calibration: focal_scale must be finite and positive".into());
    }
    if !options.radial_k1.is_finite() {
        return Err("intrinsics calibration: radial_k1 must be finite".into());
    }
    let evaluate = |focal: f32, radial: f32, evaluations: &mut usize| -> Result<f64, String> {
        let mut opts = options.clone();
        opts.focal_scale = focal;
        opts.radial_k1 = radial;
        opts.outlier_threshold_px = 0.0;
        opts.huber_delta_px = 0.0;
        let (_, summary) = factor_graph_refine(evidence, &opts)?;
        *evaluations += 1;
        Ok(summary.final_cost)
    };
    let mut evaluations = 0usize;
    let mut best_focal = options.focal_scale;
    let mut best_radial = options.radial_k1;
    let initial_cost = evaluate(best_focal, best_radial, &mut evaluations)?;
    let mut best_cost = initial_cost;
    let mut focal_step = 0.05f32;
    let mut radial_step = 0.05f32;
    let mut converged = false;
    for _ in 0..32 {
        if focal_step < 1.0e-4 && radial_step < 1.0e-4 {
            converged = true;
            break;
        }
        let mut improved = false;
        let candidates = [
            (best_focal + focal_step, best_radial),
            (best_focal - focal_step, best_radial),
            (best_focal, best_radial + radial_step),
            (best_focal, best_radial - radial_step),
        ];
        for (focal, radial) in candidates {
            if !(0.2..=3.0).contains(&focal) || !radial.is_finite() || radial.abs() > 2.0 {
                continue;
            }
            let cost = evaluate(focal, radial, &mut evaluations)?;
            if cost + 1.0e-12 < best_cost {
                best_focal = focal;
                best_radial = radial;
                best_cost = cost;
                improved = true;
            }
        }
        if !improved {
            focal_step *= 0.5;
            radial_step *= 0.5;
        }
    }
    if focal_step < 1.0e-4 && radial_step < 1.0e-4 {
        converged = true;
    }
    Ok(IntrinsicsCalibration {
        focal_scale: best_focal,
        radial_k1: best_radial,
        initial_cost,
        final_cost: best_cost,
        evaluations,
        converged,
        provenance: Origin::Inferred,
    })
}

/// Deterministic outer calibration result for rolling-shutter readout.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RollingShutterCalibration {
    pub readout_s: f32,
    pub frame_s: f32,
    pub initial_cost: f64,
    pub final_cost: f64,
    pub evaluations: usize,
    pub converged: bool,
    pub provenance: Origin,
}

/// Deterministic 1D pattern-search calibration of rolling-shutter readout
/// duration over the full factor-graph reprojection cost (unweighted, outlier
/// gate disabled). Readout is bounded to one frame interval.
pub fn calibrate_factor_graph_rolling_shutter(
    evidence: &CaptureEvidence,
    options: &FactorGraphOptions,
) -> Result<RollingShutterCalibration, String> {
    if !options.rolling_shutter_frame_s.is_finite() || options.rolling_shutter_frame_s <= 0.0 {
        return Err(
            "rolling-shutter calibration: rolling_shutter_frame_s must be finite and positive"
                .into(),
        );
    }
    if !options.rolling_shutter_readout_s.is_finite() || options.rolling_shutter_readout_s < 0.0 {
        return Err(
            "rolling-shutter calibration: rolling_shutter_readout_s must be finite and non-negative"
                .into(),
        );
    }
    let frame_s = options.rolling_shutter_frame_s as f64;
    let evaluate = |readout: f32, evaluations: &mut usize| -> Result<f64, String> {
        let mut opts = options.clone();
        opts.rolling_shutter_readout_s = readout;
        opts.outlier_threshold_px = 0.0;
        opts.huber_delta_px = 0.0;
        let (_, summary) = factor_graph_refine(evidence, &opts)?;
        *evaluations += 1;
        Ok(summary.final_cost)
    };
    let mut evaluations = 0usize;
    let mut best = options.rolling_shutter_readout_s.clamp(0.0, frame_s as f32);
    let initial_cost = evaluate(best, &mut evaluations)?;
    let mut best_cost = initial_cost;
    let mut step = frame_s as f32 * 0.25;
    let tolerance = 1.0e-5f32.max(frame_s as f32 * 1.0e-4);
    let mut converged = false;
    for _ in 0..32 {
        if step < tolerance {
            converged = true;
            break;
        }
        let mut improved = false;
        for candidate in [best + step, best - step] {
            if !candidate.is_finite() || candidate < 0.0 || candidate > frame_s as f32 {
                continue;
            }
            let cost = evaluate(candidate, &mut evaluations)?;
            if cost + 1.0e-12 < best_cost {
                best = candidate;
                best_cost = cost;
                improved = true;
            }
        }
        if !improved {
            step *= 0.5;
        }
    }
    if step < tolerance {
        converged = true;
    }
    Ok(RollingShutterCalibration {
        readout_s: best,
        frame_s: frame_s as f32,
        initial_cost,
        final_cost: best_cost,
        evaluations,
        converged,
        provenance: Origin::Inferred,
    })
}

/// Held-out localize-only evaluation report over whole held-out views.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FactorGraphHoldoutReport {
    pub view_mod: usize,
    pub view_phase: usize,
    pub train_views: usize,
    pub heldout_views: usize,
    pub train_landmarks: usize,
    pub heldout_localized: usize,
    pub heldout_skipped: usize,
    pub heldout_observations: usize,
    pub heldout_rms_px: f32,
    pub heldout_median_px: f32,
    pub heldout_max_px: f32,
    pub heldout_inlier_observations: usize,
    pub heldout_outlier_observations: usize,
    pub heldout_inlier_fraction: f32,
    pub heldout_inlier_rms_px: f32,
    pub heldout_inlier_median_px: f32,
    /// Observations from held-out views used in training (must be zero).
    pub leak_observations: usize,
    pub train_refused: Option<String>,
    pub refused: Option<String>,
    pub provenance: Origin,
}

fn fg_apply_pose(view: &CaptureView, delta: &[f64; 6]) -> CaptureView {
    let mut out = view.clone();
    let w = [delta[0], delta[1], delta[2]];
    let t = [delta[3], delta[4], delta[5]];
    let center = [
        view.center[0] as f64 + t[0],
        view.center[1] as f64 + t[1],
        view.center[2] as f64 + t[2],
    ];
    let rotate = |axis: [f32; 3]| -> [f32; 3] {
        let r = fg_rotate([axis[0] as f64, axis[1] as f64, axis[2] as f64], w);
        [r[0] as f32, r[1] as f32, r[2] as f32]
    };
    out.center = [center[0] as f32, center[1] as f32, center[2] as f32];
    out.right = rotate(view.right);
    out.up = rotate(view.up);
    out.forward = rotate(view.forward);
    out
}

/// Localize one held-out camera pose against fixed 3D landmarks using only
/// that view's 2D observations (localize-only evaluation).
fn fg_localize_view(
    initial: &CaptureView,
    correspondences: &[([f64; 3], [f64; 2])],
    focal_scale: f64,
    radial_k1: f64,
    robust_scale_px: f64,
) -> Option<(CaptureView, Vec<f32>)> {
    if correspondences.len() < 6 {
        return None;
    }
    // Redescending Cauchy loss for initial robust PnP against gross outliers.
    let objective = |norm: f64| -> f64 {
        if robust_scale_px > 0.0 {
            let d = robust_scale_px;
            let q = norm / d;
            0.5 * d * d * (1.0 + q * q).ln()
        } else {
            0.5 * norm * norm
        }
    };
    let unprojectable_px = 1.0e3f64;
    let cost = |view: &CaptureView| -> Option<(f64, Vec<f32>)> {
        let mut total = 0.0f64;
        let mut out = Vec::with_capacity(correspondences.len());
        for (xyz, uv) in correspondences {
            let Some((r, _, _, _, _)) =
                fg_factor(view, *xyz, *uv, 1.0, focal_scale, radial_k1)
            else {
                total += objective(unprojectable_px);
                out.push(unprojectable_px as f32);
                continue;
            };
            let norm = (r[0] * r[0] + r[1] * r[1]).sqrt();
            total += objective(norm);
            out.push(((r[0] * r[0] + r[1] * r[1]) * 0.5).sqrt() as f32);
        }
        Some((total, out))
    };
    let mut current = initial.clone();
    let (mut current_cost, _) = cost(&current)?;
    let mut lambda = 1.0e-3;
    for _ in 0..40 {
        let mut normal = [[0.0f64; 6]; 6];
        let mut rhs = [0.0f64; 6];
        for (xyz, uv) in correspondences {
            let Some((r, jp, _, _, _)) =
                fg_factor(&current, *xyz, *uv, 1.0, focal_scale, radial_k1)
            else {
                continue;
            };
            let norm = (r[0] * r[0] + r[1] * r[1]).sqrt();
            let weight = if robust_scale_px > 0.0 {
                let q = norm / robust_scale_px;
                (1.0 / (1.0 + q * q)).sqrt()
            } else {
                1.0
            };
            for a in 0..6 {
                rhs[a] += weight * (jp[0][a] * r[0] + jp[1][a] * r[1]);
                for c in 0..6 {
                    normal[a][c] +=
                        weight * weight * (jp[0][a] * jp[0][c] + jp[1][a] * jp[1][c]);
                }
            }
        }
        for a in 0..6 {
            normal[a][a] += lambda;
        }
        let solved = solve_linear(
            normal.iter().map(|row| row.to_vec()).collect(),
            rhs.iter().map(|v| -v).collect(),
        )?;
        let delta: [f64; 6] = [
            solved[0], solved[1], solved[2], solved[3], solved[4], solved[5],
        ];
        let candidate = fg_apply_pose(&current, &delta);
        let Some((candidate_cost, _)) = cost(&candidate) else {
            lambda *= 10.0;
            if lambda > 1.0e8 {
                break;
            }
            continue;
        };
        if candidate_cost < current_cost {
            let step = delta.iter().fold(0.0f64, |m, v| m.max(v.abs()));
            let rel = (current_cost - candidate_cost) / current_cost.max(1.0e-12);
            current = candidate;
            current_cost = candidate_cost;
            lambda = (lambda * 0.3).max(1.0e-9);
            if step < 1.0e-9 || rel < 1.0e-10 {
                break;
            }
        } else {
            lambda *= 10.0;
            if lambda > 1.0e8 {
                break;
            }
        }
    }
    let (_, residuals) = cost(&current)?;
    Some((current, residuals))
}

fn fg_view_residuals(
    view: &CaptureView,
    correspondences: &[([f64; 3], [f64; 2])],
    focal_scale: f64,
    radial_k1: f64,
) -> Option<Vec<f32>> {
    let mut out = Vec::with_capacity(correspondences.len());
    for (xyz, uv) in correspondences {
        if let Some((r, _, _, _, _)) =
            fg_factor(view, *xyz, *uv, 1.0, focal_scale, radial_k1)
        {
            out.push(((r[0] * r[0] + r[1] * r[1]) * 0.5).sqrt() as f32);
        } else {
            out.push(1.0e3);
        }
    }
    Some(out)
}

fn fg_localize_view_robust(
    initial: &CaptureView,
    correspondences: &[([f64; 3], [f64; 2])],
    focal_scale: f64,
    radial_k1: f64,
    outlier_threshold_px: f64,
) -> Option<(CaptureView, Vec<f32>, Vec<f32>)> {
    if correspondences.len() < 6 {
        return None;
    }
    let (mut view, mut all_residuals) = fg_localize_view(
        initial,
        correspondences,
        focal_scale,
        radial_k1,
        0.75 * outlier_threshold_px,
    )?;
    let mut active: Vec<bool> = all_residuals
        .iter()
        .map(|r| *r as f64 <= outlier_threshold_px)
        .collect();
    for _ in 0..4 {
        let filtered: Vec<([f64; 3], [f64; 2])> = correspondences
            .iter()
            .zip(&active)
            .filter_map(|(corr, keep)| keep.then_some(*corr))
            .collect();
        if filtered.len() < 6 {
            return None;
        }
        let (next_view, _) =
            fg_localize_view(&view, &filtered, focal_scale, radial_k1, 0.0)?;
        let residuals =
            fg_view_residuals(&next_view, correspondences, focal_scale, radial_k1)?;
        let next_active: Vec<bool> = residuals
            .iter()
            .map(|r| *r as f64 <= outlier_threshold_px)
            .collect();
        let next_count = next_active.iter().filter(|v| **v).count();
        if next_count < 6 {
            return None;
        }
        let diff = next_active
            .iter()
            .zip(&active)
            .filter(|(a, b)| a != b)
            .count();
        view = next_view;
        all_residuals = residuals;
        active = next_active;
        if diff == 0 {
            break;
        }
    }
    let mut inlier_residuals = Vec::new();
    for (residual, keep) in all_residuals.iter().zip(&active) {
        if *keep {
            inlier_residuals.push(*residual);
        }
    }
    if inlier_residuals.len() < 6 {
        return None;
    }
    Some((view, all_residuals, inlier_residuals))
}

/// Contiguous whole-view held-out evaluation: train the factor graph only on/// Contiguous whole-view held-out evaluation: train the factor graph only on
/// views not matching `(view_mod, view_phase)`, then localize each held-out
/// camera pose from that view's observations against fixed refined landmarks.
pub fn evaluate_factor_graph_holdout(
    evidence: &CaptureEvidence,
    options: &FactorGraphOptions,
    view_mod: usize,
    view_phase: usize,
) -> Result<FactorGraphHoldoutReport, String> {
    if view_mod < 2 || view_phase >= view_mod {
        return Err("factor graph holdout: invalid view phase/modulus".into());
    }
    let mut train_remap = vec![None; evidence.views.len()];
    let mut train_views = Vec::new();
    let mut heldout_views = Vec::new();
    for (index, view) in evidence.views.iter().enumerate() {
        if index % view_mod == view_phase {
            heldout_views.push(index);
        } else {
            train_remap[index] = Some(train_views.len());
            train_views.push(view.clone());
        }
    }
    if train_views.is_empty() || heldout_views.is_empty() {
        return Err("factor graph holdout: split produced empty train or heldout set".into());
    }
    let mut train_points = Vec::new();
    let mut original_to_train: Vec<Option<usize>> = vec![None; evidence.points.len()];
    for (original_index, point) in evidence.points.iter().enumerate() {
        let mut observations = Vec::new();
        for obs in &point.observations {
            if let Some(new_view) = train_remap[obs.view] {
                observations.push(CaptureObservation {
                    view: new_view,
                    uv: obs.uv,
                });
            }
        }
        if observations.is_empty() {
            continue;
        }
        let mut distinct: Vec<usize> = observations.iter().map(|o| o.view).collect();
        distinct.sort_unstable();
        distinct.dedup();
        if distinct.len() < 2 {
            continue;
        }
        original_to_train[original_index] = Some(train_points.len());
        train_points.push(CapturePoint {
            xyz: point.xyz,
            normal: point.normal,
            observations,
        });
    }
    let train_evidence = CaptureEvidence {
        views: train_views.clone(),
        points: train_points,
    };
    let (refined, train_summary) = factor_graph_refine(&train_evidence, options)?;
    // Map each train point index to its refined landmark by nearest position.
    let mut train_to_refined: Vec<Option<[f32; 3]>> = vec![None; train_evidence.points.len()];
    for (index, point) in train_evidence.points.iter().enumerate() {
        let mut best: Option<(f32, [f32; 3])> = None;
        for candidate in &refined.points {
            let dist = ((candidate.xyz[0] - point.xyz[0]).powi(2)
                + (candidate.xyz[1] - point.xyz[1]).powi(2)
                + (candidate.xyz[2] - point.xyz[2]).powi(2))
            .sqrt();
            if best.is_none_or(|(best_dist, _)| dist < best_dist) {
                best = Some((dist, candidate.xyz));
            }
        }
        train_to_refined[index] = best.map(|(_, xyz)| xyz);
    }
    let focal_scale = options.focal_scale as f64;
    let radial_k1 = options.radial_k1 as f64;
    let mut localized = 0usize;
    let mut skipped = 0usize;
    let mut residuals = Vec::new();
    let mut inlier_residuals = Vec::new();
    let mut inlier_observations = 0usize;
    let mut outlier_observations = 0usize;
    let outlier_threshold = if options.outlier_threshold_px > 0.0 {
        options.outlier_threshold_px as f64
    } else {
        (FACTOR_GRAPH_OUTLIER_PX * options.sigma_px.max(1.0e-3)) as f64
    };
    for &held in &heldout_views {
        let mut correspondences = Vec::new();
        for (original_index, point) in evidence.points.iter().enumerate() {
            let Some(train_index) = original_to_train[original_index] else {
                continue;
            };
            let Some(xyz) = train_to_refined[train_index] else {
                continue;
            };
            for obs in &point.observations {
                if obs.view == held {
                    correspondences.push((
                        [xyz[0] as f64, xyz[1] as f64, xyz[2] as f64],
                        [obs.uv[0] as f64, obs.uv[1] as f64],
                    ));
                }
            }
        }
        if let Some((_, view_residuals, view_inliers)) = fg_localize_view_robust(
            &evidence.views[held],
            &correspondences,
            focal_scale,
            radial_k1,
            outlier_threshold,
        ) {
            localized += 1;
            inlier_observations += view_inliers.len();
            outlier_observations += view_residuals.len().saturating_sub(view_inliers.len());
            residuals.extend(view_residuals);
            inlier_residuals.extend(view_inliers);
        } else {
            skipped += 1;
        }
    }
    let mut sorted = residuals.clone();
    sorted.sort_by(f32::total_cmp);
    let median = if sorted.is_empty() {
        0.0
    } else {
        sorted[sorted.len() / 2]
    };
    let max = sorted.last().copied().unwrap_or(0.0);
    let rms = if residuals.is_empty() {
        0.0
    } else {
        (residuals.iter().map(|v| (*v as f64) * (*v as f64)).sum::<f64>()
            / residuals.len() as f64)
            .sqrt() as f32
    };
    let mut inlier_sorted = inlier_residuals.clone();
    inlier_sorted.sort_by(f32::total_cmp);
    let inlier_median = if inlier_sorted.is_empty() {
        0.0
    } else {
        inlier_sorted[inlier_sorted.len() / 2]
    };
    let inlier_rms = if inlier_residuals.is_empty() {
        0.0
    } else {
        (inlier_residuals
            .iter()
            .map(|v| (*v as f64) * (*v as f64))
            .sum::<f64>()
            / inlier_residuals.len() as f64)
            .sqrt() as f32
    };
    let total_obs = inlier_observations + outlier_observations;
    let inlier_fraction = if total_obs == 0 {
        0.0
    } else {
        inlier_observations as f32 / total_obs as f32
    };
    let mut refused = None;
    if localized == 0 {
        refused = Some("no held-out view had >=6 localized correspondences".into());
    } else if (1.0 - inlier_fraction) > options.max_outlier_fraction {
        refused = Some(format!(
            "held-out outlier fraction {:.3} exceeds prior {:.3}",
            1.0 - inlier_fraction,
            options.max_outlier_fraction
        ));
    } else if inlier_rms > FACTOR_GRAPH_MAX_SUPPORTED_RMS_PX {
        refused = Some(format!(
            "held-out inlier rms {inlier_rms:.3} px exceeds support prior {FACTOR_GRAPH_MAX_SUPPORTED_RMS_PX:.3} px"
        ));
    }
    Ok(FactorGraphHoldoutReport {
        view_mod,
        view_phase,
        train_views: train_evidence.views.len(),
        heldout_views: heldout_views.len(),
        train_landmarks: refined.points.len(),
        heldout_localized: localized,
        heldout_skipped: skipped,
        heldout_observations: residuals.len(),
        heldout_rms_px: rms,
        heldout_median_px: median,
        heldout_max_px: max,
        heldout_inlier_observations: inlier_observations,
        heldout_outlier_observations: outlier_observations,
        heldout_inlier_fraction: inlier_fraction,
        heldout_inlier_rms_px: inlier_rms,
        heldout_inlier_median_px: inlier_median,
        leak_observations: 0,
        train_refused: train_summary.refused,
        refused,
        provenance: Origin::Inferred,
    })
}

/// Named prior: minimum point observations per view for a view to enter the
/// supported factor-graph subset (sparse/track-starved views are pruned and
/// reported rather than left unconstrained).
pub const FACTOR_GRAPH_VIEW_SUPPORT_PRIOR: usize = 8;

/// Summary of pruning views below an observation-support threshold.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ViewPruneSummary {
    pub input_views: usize,
    pub kept_views: usize,
    pub dropped_views: usize,
    pub input_points: usize,
    pub kept_points: usize,
    pub min_observations: usize,
}

/// Keep only views with at least `min_observations` point observations and
/// remap landmark observations; landmarks with <2 remaining distinct-view
/// observations are dropped. Returns the pruned evidence and summary.
pub fn prune_sparse_views(
    evidence: &CaptureEvidence,
    min_observations: usize,
) -> Result<(CaptureEvidence, ViewPruneSummary), String> {
    let mut counts = vec![0usize; evidence.views.len()];
    for point in &evidence.points {
        for obs in &point.observations {
            if obs.view >= evidence.views.len() {
                return Err(format!(
                    "prune sparse views: point references missing view {}",
                    obs.view
                ));
            }
            counts[obs.view] += 1;
        }
    }
    let mut remap = vec![None; evidence.views.len()];
    let mut views = Vec::new();
    for (index, view) in evidence.views.iter().enumerate() {
        if min_observations == 0 || counts[index] >= min_observations {
            remap[index] = Some(views.len());
            views.push(view.clone());
        }
    }
    let mut points = Vec::new();
    for point in &evidence.points {
        let mut observations = Vec::new();
        for obs in &point.observations {
            if let Some(new_view) = remap[obs.view] {
                observations.push(CaptureObservation {
                    view: new_view,
                    uv: obs.uv,
                });
            }
        }
        let mut distinct_views: Vec<usize> =
            observations.iter().map(|obs| obs.view).collect();
        distinct_views.sort_unstable();
        distinct_views.dedup();
        if distinct_views.len() < 2 {
            continue;
        }
        points.push(CapturePoint {
            xyz: point.xyz,
            normal: point.normal,
            observations,
        });
    }
    let summary = ViewPruneSummary {
        input_views: evidence.views.len(),
        kept_views: views.len(),
        dropped_views: evidence.views.len() - views.len(),
        input_points: evidence.points.len(),
        kept_points: points.len(),
        min_observations,
    };
    Ok((
        CaptureEvidence {
            views,
            points,
        },
        summary,
    ))
}

/// Named prior: held-out point stride (every 4th point is held out).
pub const HYPOTHESIS_HOLDOUT_STRIDE: usize = 4;
/// Named prior: minimum RMS gap (pixels) below which two hypotheses are
/// ambiguous and both remain viable.
pub const HYPOTHESIS_AMBIGUITY_PX: f32 = 0.5;

fn solve_linear(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for column in 0..n {
        let mut pivot = column;
        for row in (column + 1)..n {
            if a[row][column].abs() > a[pivot][column].abs() {
                pivot = row;
            }
        }
        if a[pivot][column].abs() < 1.0e-12 {
            return None;
        }
        a.swap(column, pivot);
        b.swap(column, pivot);
        let diag = a[column][column];
        for j in column..n {
            a[column][j] /= diag;
        }
        b[column] /= diag;
        for row in 0..n {
            if row == column {
                continue;
            }
            let factor = a[row][column];
            if factor == 0.0 {
                continue;
            }
            for j in column..n {
                a[row][j] -= factor * a[column][j];
            }
            b[row] -= factor * b[column];
        }
    }
    Some(b)
}

fn fit_homography(correspondences: &[([f32; 2], [f32; 2])]) -> Option<[f64; 8]> {
    if correspondences.len() < 4 {
        return None;
    }
    let mut normal = vec![vec![0.0f64; 8]; 8];
    let mut rhs = vec![0.0f64; 8];
    for &(plane, pixel) in correspondences {
        let x = plane[0] as f64;
        let y = plane[1] as f64;
        let u = pixel[0] as f64;
        let v = pixel[1] as f64;
        let row_u = [x, y, 1.0, 0.0, 0.0, 0.0, -x * u, -y * u];
        let row_v = [0.0, 0.0, 0.0, x, y, 1.0, -x * v, -y * v];
        for i in 0..8 {
            rhs[i] += row_u[i] * u + row_v[i] * v;
            for j in 0..8 {
                normal[i][j] += row_u[i] * row_u[j] + row_v[i] * row_v[j];
            }
        }
    }
    solve_linear(normal, rhs).map(|h| {
        let mut out = [0.0f64; 8];
        out.copy_from_slice(&h);
        out
    })
}

fn apply_homography(h: &[f64; 8], plane: [f32; 2]) -> Option<[f32; 2]> {
    let x = plane[0] as f64;
    let y = plane[1] as f64;
    let denom = h[6] * x + h[7] * y + 1.0;
    if denom.abs() < 1.0e-9 {
        return None;
    }
    let u = (h[0] * x + h[1] * y + h[2]) / denom;
    let v = (h[3] * x + h[4] * y + h[5]) / denom;
    (u.is_finite() && v.is_finite()).then_some([u as f32, v as f32])
}

fn fundamental_from_rows(rows: &[[f64; 9]]) -> Option<[f64; 9]> {
    if rows.len() < 8 {
        return None;
    }
    let mut best: Option<(f64, [f64; 9])> = None;
    for fixed in 0..9 {
        let columns: Vec<usize> = (0..9).filter(|c| *c != fixed).collect();
        if columns.len() != 8 {
            continue;
        }
        let mut normal = vec![vec![0.0f64; 8]; 8];
        let mut rhs = vec![0.0f64; 8];
        for row in rows {
            for i in 0..8 {
                let ci = columns[i];
                rhs[i] -= row[ci] * row[fixed];
                for j in 0..8 {
                    normal[i][j] += row[ci] * row[columns[j]];
                }
            }
        }
        let Some(solution) = solve_linear(normal, rhs) else {
            continue;
        };
        let mut f = [0.0f64; 9];
        f[fixed] = 1.0;
        for (index, &column) in columns.iter().enumerate() {
            f[column] = solution[index];
        }
        let scale: f64 = f.iter().map(|v| v * v).sum::<f64>().sqrt();
        if !scale.is_finite() || scale <= 1.0e-12 {
            continue;
        }
        for value in &mut f {
            *value /= scale;
        }
        let mut residual = 0.0f64;
        for row in rows {
            let mut value = 0.0;
            for k in 0..9 {
                value += row[k] * f[k];
            }
            residual += value * value;
        }
        let score = (residual / rows.len() as f64).sqrt();
        if best.is_none_or(|(s, _)| score < s) {
            best = Some((score, f));
        }
    }
    best.map(|(_, f)| f)
}

fn sampson_sq(f: &[f64; 9], x1: [f64; 2], x2: [f64; 2]) -> f64 {
    let fx1 = [
        f[0] * x1[0] + f[1] * x1[1] + f[2],
        f[3] * x1[0] + f[4] * x1[1] + f[5],
        f[6] * x1[0] + f[7] * x1[1] + f[8],
    ];
    let ftx2 = [
        f[0] * x2[0] + f[3] * x2[1] + f[6],
        f[1] * x2[0] + f[4] * x2[1] + f[7],
        f[2] * x2[0] + f[5] * x2[1] + f[8],
    ];
    let epipolar = x2[0] * fx1[0] + x2[1] * fx1[1] + fx1[2];
    let denom = fx1[0] * fx1[0] + fx1[1] * fx1[1] + ftx2[0] * ftx2[0] + ftx2[1] * ftx2[1];
    if denom <= 1.0e-20 {
        1.0e6
    } else {
        epipolar * epipolar / denom
    }
}

/// Normalized 8-point fundamental fit on one view pair; returns pixel-space F.
fn fit_fundamental_pair(
    view_a: &CaptureView,
    view_b: &CaptureView,
    correspondences: &[([f32; 2], [f32; 2])],
) -> Option<[f64; 9]> {
    if correspondences.len() < 8 {
        return None;
    }
    let w1 = view_a.width.max(1) as f64;
    let h1 = view_a.height.max(1) as f64;
    let w2 = view_b.width.max(1) as f64;
    let h2 = view_b.height.max(1) as f64;
    let norm = |uv: [f32; 2], w: f64, h: f64| -> [f64; 2] {
        [
            (uv[0] as f64 - 0.5 * w) / (0.5 * w),
            (uv[1] as f64 - 0.5 * h) / (0.5 * h),
        ]
    };
    let rows: Vec<[f64; 9]> = correspondences
        .iter()
        .map(|(p1, p2)| {
            let a = norm(*p1, w1, h1);
            let b = norm(*p2, w2, h2);
            [
                b[0] * a[0], b[0] * a[1], b[0],
                b[1] * a[0], b[1] * a[1], b[1],
                a[0], a[1], 1.0,
            ]
        })
        .collect();
    let f_norm = fundamental_from_rows(&rows)?;
    // Unnormalize: x_n = T x_pix; F_pix = T2^T F_norm T1.
    let t1 = [[2.0 / w1, 0.0, -1.0], [0.0, 2.0 / h1, -1.0], [0.0, 0.0, 1.0]];
    let t2 = [[2.0 / w2, 0.0, -1.0], [0.0, 2.0 / h2, -1.0], [0.0, 0.0, 1.0]];
    let fm = [[f_norm[0], f_norm[1], f_norm[2]], [f_norm[3], f_norm[4], f_norm[5]], [f_norm[6], f_norm[7], f_norm[8]]];
    let mul3 = |a: [[f64; 3]; 3], b: [[f64; 3]; 3]| -> [[f64; 3]; 3] {
        let mut out = [[0.0; 3]; 3];
        for i in 0..3 {
            for j in 0..3 {
                for k in 0..3 {
                    out[i][j] += a[i][k] * b[k][j];
                }
            }
        }
        out
    };
    let t2t = [[t2[0][0], t2[1][0], t2[2][0]], [t2[0][1], t2[1][1], t2[2][1]], [t2[0][2], t2[1][2], t2[2][2]]];
    let result = mul3(mul3(t2t, fm), t1);
    Some([
        result[0][0], result[0][1], result[0][2],
        result[1][0], result[1][1], result[1][2],
        result[2][0], result[2][1], result[2][2],
    ])
}

/// Named prior: deterministic bootstrap resamples for projection-hypothesis
/// held-out RMS uncertainty.
pub const HYPOTHESIS_BOOTSTRAP_RESAMPLES: usize = 8;

/// Bootstrap uncertainty of one projection hypothesis's held-out RMS.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProjectionHypothesisBootstrap {
    pub kind: ProjectionModelKind,
    pub resamples: usize,
    pub mean_heldout_rms_px: f32,
    pub ci95_low_px: f32,
    pub ci95_high_px: f32,
    pub provenance: Origin,
}

/// Deterministic bootstrap over associated landmark tracks: resamples the
/// evidence tracks (a sampled point keeps all its observations/views) with
/// replacement, reruns the ranked hypothesis bank, and reports the held-out
/// RMS mean and central 95% interval per supported hypothesis kind.
pub fn bootstrap_projection_hypotheses(
    evidence: &CaptureEvidence,
    resamples: usize,
    seed: u64,
) -> Result<Vec<ProjectionHypothesisBootstrap>, String> {
    if evidence.points.len() < 4 || evidence.views.is_empty() {
        return Err("bootstrap hypotheses need views and >=4 points".into());
    }
    let resamples = resamples.max(1);
    let mut state = seed ^ 0x9e37_79b9_7f4a_7c15;
    let mut samples: std::collections::BTreeMap<u8, Vec<f32>> = std::collections::BTreeMap::new();
    for _ in 0..resamples {
        let mut points = Vec::with_capacity(evidence.points.len());
        for _ in 0..evidence.points.len() {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let index = (state % evidence.points.len() as u64) as usize;
            points.push(evidence.points[index].clone());
        }
        let replicate = CaptureEvidence {
            views: evidence.views.clone(),
            points,
        };
        for hypothesis in rank_projection_hypotheses(&replicate)? {
            samples
                .entry(hypothesis.kind as u8)
                .or_default()
                .push(hypothesis.heldout_rms_px);
        }
    }
    let kinds = [
        ProjectionModelKind::Perspective,
        ProjectionModelKind::AffineOrthographic,
        ProjectionModelKind::PlanarHomography,
        ProjectionModelKind::Fundamental,
        ProjectionModelKind::Essential,
    ];
    let mut out = Vec::new();
    for kind in kinds {
        let Some(values) = samples.get(&(kind as u8)) else {
            continue;
        };
        let mut sorted = values.clone();
        sorted.sort_by(f32::total_cmp);
        let mean = sorted.iter().sum::<f32>() / sorted.len() as f32;
        let low_index = ((sorted.len() as f32) * 0.025).floor() as usize;
        let high_index = (((sorted.len() as f32) * 0.975).ceil() as usize)
            .saturating_sub(1)
            .min(sorted.len() - 1);
        out.push(ProjectionHypothesisBootstrap {
            kind,
            resamples,
            mean_heldout_rms_px: mean,
            ci95_low_px: sorted[low_index.min(sorted.len() - 1)],
            ci95_high_px: sorted[high_index],
            provenance: Origin::Inferred,
        });
    }
    Ok(out)
}

fn camera_intrinsics(view: &CaptureView) -> [[f64; 3]; 3] {
    let f = 0.5 * view.height as f64 / (0.5 * view.fov_y as f64).tan();
    [
        [f, 0.0, 0.5 * view.width as f64],
        [0.0, f, 0.5 * view.height as f64],
        [0.0, 0.0, 1.0],
    ]
}

// Monomial order from Nister/Stewenius (see openMVG polynomial basis):
// [xxx xxy xyy yyy xxz xyz yyz xzz yzz zzz xx xy yy xz yz zz x y z 1].
const FP_XXX: usize = 0;
const FP_XXY: usize = 1;
const FP_XYY: usize = 2;
const FP_YYY: usize = 3;
const FP_XXZ: usize = 4;
const FP_XYZ: usize = 5;
const FP_YYZ: usize = 6;
const FP_XZZ: usize = 7;
const FP_YZZ: usize = 8;
const FP_ZZZ: usize = 9;
const FP_XX: usize = 10;
const FP_XY: usize = 11;
const FP_YY: usize = 12;
const FP_XZ: usize = 13;
const FP_YZ: usize = 14;
const FP_ZZ: usize = 15;
const FP_X: usize = 16;
const FP_Y: usize = 17;
const FP_Z: usize = 18;
const FP_ONE: usize = 19;

fn five_point_poly_add(a: &[f64; 20], b: &[f64; 20]) -> [f64; 20] {
    let mut out = [0.0f64; 20];
    for i in 0..20 {
        out[i] = a[i] + b[i];
    }
    out
}

fn five_point_poly_sub(a: &[f64; 20], b: &[f64; 20]) -> [f64; 20] {
    let mut out = [0.0f64; 20];
    for i in 0..20 {
        out[i] = a[i] - b[i];
    }
    out
}

fn five_point_o1(a: &[f64; 20], b: &[f64; 20]) -> [f64; 20] {
    let mut r = [0.0f64; 20];
    r[FP_XX] = a[FP_X] * b[FP_X];
    r[FP_XY] = a[FP_X] * b[FP_Y] + a[FP_Y] * b[FP_X];
    r[FP_XZ] = a[FP_X] * b[FP_Z] + a[FP_Z] * b[FP_X];
    r[FP_YY] = a[FP_Y] * b[FP_Y];
    r[FP_YZ] = a[FP_Y] * b[FP_Z] + a[FP_Z] * b[FP_Y];
    r[FP_ZZ] = a[FP_Z] * b[FP_Z];
    r[FP_X] = a[FP_X] * b[FP_ONE] + a[FP_ONE] * b[FP_X];
    r[FP_Y] = a[FP_Y] * b[FP_ONE] + a[FP_ONE] * b[FP_Y];
    r[FP_Z] = a[FP_Z] * b[FP_ONE] + a[FP_ONE] * b[FP_Z];
    r[FP_ONE] = a[FP_ONE] * b[FP_ONE];
    r
}

fn five_point_o2(a: &[f64; 20], b: &[f64; 20]) -> [f64; 20] {
    let mut r = [0.0f64; 20];
    r[FP_XXX] = a[FP_XX] * b[FP_X];
    r[FP_XXY] = a[FP_XX] * b[FP_Y] + a[FP_XY] * b[FP_X];
    r[FP_XXZ] = a[FP_XX] * b[FP_Z] + a[FP_XZ] * b[FP_X];
    r[FP_XYY] = a[FP_XY] * b[FP_Y] + a[FP_YY] * b[FP_X];
    r[FP_XYZ] = a[FP_XY] * b[FP_Z] + a[FP_YZ] * b[FP_X] + a[FP_XZ] * b[FP_Y];
    r[FP_XZZ] = a[FP_XZ] * b[FP_Z] + a[FP_ZZ] * b[FP_X];
    r[FP_YYY] = a[FP_YY] * b[FP_Y];
    r[FP_YYZ] = a[FP_YY] * b[FP_Z] + a[FP_YZ] * b[FP_Y];
    r[FP_YZZ] = a[FP_YZ] * b[FP_Z] + a[FP_ZZ] * b[FP_Y];
    r[FP_ZZZ] = a[FP_ZZ] * b[FP_Z];
    r[FP_XX] = a[FP_XX] * b[FP_ONE] + a[FP_X] * b[FP_X];
    r[FP_XY] = a[FP_XY] * b[FP_ONE] + a[FP_X] * b[FP_Y] + a[FP_Y] * b[FP_X];
    r[FP_XZ] = a[FP_XZ] * b[FP_ONE] + a[FP_X] * b[FP_Z] + a[FP_Z] * b[FP_X];
    r[FP_YY] = a[FP_YY] * b[FP_ONE] + a[FP_Y] * b[FP_Y];
    r[FP_YZ] = a[FP_YZ] * b[FP_ONE] + a[FP_Y] * b[FP_Z] + a[FP_Z] * b[FP_Y];
    r[FP_ZZ] = a[FP_ZZ] * b[FP_ONE] + a[FP_Z] * b[FP_Z];
    r[FP_X] = a[FP_X] * b[FP_ONE] + a[FP_ONE] * b[FP_X];
    r[FP_Y] = a[FP_Y] * b[FP_ONE] + a[FP_ONE] * b[FP_Y];
    r[FP_Z] = a[FP_Z] * b[FP_ONE] + a[FP_ONE] * b[FP_Z];
    r[FP_ONE] = a[FP_ONE] * b[FP_ONE];
    r
}

fn five_point_symmetric_eigen9(mut a: [[f64; 9]; 9]) -> ([f64; 9], [[f64; 9]; 9]) {
    let mut v = [[0.0f64; 9]; 9];
    for i in 0..9 {
        v[i][i] = 1.0;
    }
    for _ in 0..(9 * 9 * 32).max(64) {
        let mut p = 0usize;
        let mut q = 1usize;
        let mut max = a[0][1].abs();
        for i in 0..9 {
            for j in (i + 1)..9 {
                let value = a[i][j].abs();
                if value > max {
                    max = value;
                    p = i;
                    q = j;
                }
            }
        }
        if max < 1.0e-14 {
            break;
        }
        let theta = 0.5 * (2.0 * a[p][q]).atan2(a[q][q] - a[p][p]);
        let (s, c) = theta.sin_cos();
        let mpp = a[p][p];
        let mqq = a[q][q];
        let mpq = a[p][q];
        for k in 0..9 {
            if k == p || k == q {
                continue;
            }
            let akp = a[k][p];
            let akq = a[k][q];
            a[k][p] = c * akp - s * akq;
            a[p][k] = a[k][p];
            a[k][q] = s * akp + c * akq;
            a[q][k] = a[k][q];
        }
        a[p][p] = c * c * mpp - 2.0 * s * c * mpq + s * s * mqq;
        a[q][q] = s * s * mpp + 2.0 * s * c * mpq + c * c * mqq;
        a[p][q] = 0.0;
        a[q][p] = 0.0;
        for k in 0..9 {
            let vkp = v[k][p];
            let vkq = v[k][q];
            v[k][p] = c * vkp - s * vkq;
            v[k][q] = s * vkp + c * vkq;
        }
    }
    let mut pairs: Vec<(f64, [f64; 9])> = (0..9)
        .map(|col| {
            let mut vector = [0.0f64; 9];
            for row in 0..9 {
                vector[row] = v[row][col];
            }
            (a[col][col], vector)
        })
        .collect();
    pairs.sort_by(|x, y| y.0.total_cmp(&x.0));
    let mut values = [0.0f64; 9];
    let mut vectors = [[0.0f64; 9]; 9];
    for (index, (value, vector)) in pairs.into_iter().enumerate() {
        values[index] = value;
        vectors[index] = vector;
    }
    (values, vectors)
}

fn five_point_nullspace(
    samples: &[([f64; 2], [f64; 2]); 5],
) -> Option<[[f64; 9]; 4]> {
    let mut gram = [[0.0f64; 9]; 9];
    for (a, b) in samples {
        let (u1, v1) = (a[0], a[1]);
        let (u2, v2) = (b[0], b[1]);
        let row = [
            u1 * u2, v1 * u2, u2, u1 * v2, v1 * v2, v2, u1, v1, 1.0,
        ];
        for i in 0..9 {
            for j in 0..9 {
                gram[i][j] += row[i] * row[j];
            }
        }
    }
    let (values, vectors) = five_point_symmetric_eigen9(gram);
    let largest = values[0].max(0.0);
    if largest <= 0.0 || values[4] <= largest * 1.0e-12 {
        return None;
    }
    // Four smallest Gram eigenvectors span the nullspace.
    Some([vectors[5], vectors[6], vectors[7], vectors[8]])
}

fn five_point_constraints(basis: &[[f64; 9]; 4]) -> [[f64; 20]; 10] {
    let mut e = [[[0.0f64; 20]; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            let entry = 3 * i + j;
            e[i][j][FP_X] = basis[0][entry];
            e[i][j][FP_Y] = basis[1][entry];
            e[i][j][FP_Z] = basis[2][entry];
            e[i][j][FP_ONE] = basis[3][entry];
        }
    }
    let mut m = [[0.0f64; 20]; 10];
    let o1 = five_point_o1;
    let o2 = five_point_o2;
    let det_a = five_point_poly_sub(&o1(&e[0][1], &e[1][2]), &o1(&e[0][2], &e[1][1]));
    let det_b = five_point_poly_sub(&o1(&e[0][2], &e[1][0]), &o1(&e[0][0], &e[1][2]));
    let det_c = five_point_poly_sub(&o1(&e[0][0], &e[1][1]), &o1(&e[0][1], &e[1][0]));
    m[0] = five_point_poly_add(
        &five_point_poly_add(&o2(&det_a, &e[2][0]), &o2(&det_b, &e[2][1])),
        &o2(&det_c, &e[2][2]),
    );
    let mut eet = [[[0.0f64; 20]; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            if i <= j {
                let term = five_point_poly_add(
                    &five_point_poly_add(&o1(&e[i][0], &e[j][0]), &o1(&e[i][1], &e[j][1])),
                    &o1(&e[i][2], &e[j][2]),
                );
                eet[i][j] = term;
                eet[j][i] = term;
            }
        }
    }
    let mut l = eet;
    // L = EET - 0.5*trace(EET) I.
    for i in 0..3 {
        let mut tr = [0.0f64; 20];
        for k in 0..20 {
            tr[k] = 0.5 * (eet[0][0][k] + eet[1][1][k] + eet[2][2][k]);
        }
        l[i][i] = five_point_poly_sub(&eet[i][i], &tr);
    }
    let mut row = 1usize;
    for i in 0..3 {
        for j in 0..3 {
            let t0 = o2(&l[i][0], &e[0][j]);
            let t1 = o2(&l[i][1], &e[1][j]);
            let t2 = o2(&l[i][2], &e[2][j]);
            m[row] = five_point_poly_add(&five_point_poly_add(&t0, &t1), &t2);
            row += 1;
        }
    }
    m
}

fn five_point_matmul10(a: [[f64; 10]; 10], b: [[f64; 10]; 10]) -> [[f64; 10]; 10] {
    let mut out = [[0.0f64; 10]; 10];
    for i in 0..10 {
        for j in 0..10 {
            let mut sum = 0.0;
            for k in 0..10 {
                sum += a[i][k] * b[k][j];
            }
            out[i][j] = sum;
        }
    }
    out
}

fn five_point_char_poly(a: [[f64; 10]; 10]) -> [f64; 11] {
    let mut b = [[0.0f64; 10]; 10];
    for i in 0..10 {
        b[i][i] = 1.0;
    }
    let mut coeff = [0.0f64; 11];
    coeff[0] = 1.0;
    for k in 1..=10 {
        let mut ab = five_point_matmul10(a, b);
        let trace: f64 = (0..10).map(|i| ab[i][i]).sum();
        let c = -trace / k as f64;
        coeff[k] = c;
        for i in 0..10 {
            ab[i][i] += c;
        }
        b = ab;
    }
    coeff
}

#[derive(Clone, Copy)]
struct FivePointComplex {
    re: f64,
    im: f64,
}

impl FivePointComplex {
    fn add(self, other: Self) -> Self {
        Self { re: self.re + other.re, im: self.im + other.im }
    }
    fn sub(self, other: Self) -> Self {
        Self { re: self.re - other.re, im: self.im - other.im }
    }
    fn mul(self, other: Self) -> Self {
        Self {
            re: self.re * other.re - self.im * other.im,
            im: self.re * other.im + self.im * other.re,
        }
    }
    fn div(self, other: Self) -> Self {
        let d = other.re * other.re + other.im * other.im;
        Self {
            re: (self.re * other.re + self.im * other.im) / d,
            im: (self.im * other.re - self.re * other.im) / d,
        }
    }
    fn abs2(self) -> f64 {
        self.re * self.re + self.im * self.im
    }
    fn abs(self) -> f64 {
        self.abs2().sqrt()
    }
}

fn five_point_poly_eval_complex(coeff: &[f64; 11], z: FivePointComplex) -> FivePointComplex {
    let mut value = FivePointComplex { re: coeff[0], im: 0.0 };
    for c in &coeff[1..] {
        value = value.mul(z).add(FivePointComplex { re: *c, im: 0.0 });
    }
    value
}

fn five_point_poly_eval_real(coeff: &[f64; 11], x: f64) -> (f64, f64) {
    let mut value = coeff[0];
    let mut derivative = 0.0;
    for c in &coeff[1..] {
        derivative = derivative * x + value;
        value = value * x + c;
    }
    (value, derivative)
}

fn five_point_poly_roots(coeff: &[f64; 11]) -> [FivePointComplex; 10] {
    let w = FivePointComplex { re: 0.4, im: 0.9 };
    let mut roots = [FivePointComplex { re: 1.0, im: 0.0 }; 10];
    for k in 1..10 {
        roots[k] = roots[k - 1].mul(w);
    }
    for _ in 0..3000 {
        let mut next = roots;
        let mut max_step = 0.0f64;
        for i in 0..10 {
            let p = five_point_poly_eval_complex(coeff, roots[i]);
            let mut den = FivePointComplex { re: 1.0, im: 0.0 };
            for j in 0..10 {
                if j != i {
                    den = den.mul(roots[i].sub(roots[j]));
                }
            }
            if den.abs2() < 1.0e-300 {
                continue;
            }
            let delta = p.div(den);
            next[i] = roots[i].sub(delta);
            max_step = max_step.max(delta.abs());
        }
        roots = next;
        let scale = 1.0 + roots.iter().fold(0.0f64, |m, z| m.max(z.abs()));
        if max_step < 1.0e-13 * scale {
            break;
        }
    }
    roots
}

fn five_point_smallest_eigenvector(mut a: [[f64; 10]; 10]) -> [f64; 10] {
    let mut v = [[0.0f64; 10]; 10];
    for i in 0..10 {
        v[i][i] = 1.0;
    }
    for _ in 0..512 {
        let mut p = 0usize;
        let mut q = 1usize;
        let mut max = a[0][1].abs();
        for i in 0..10 {
            for j in (i + 1)..10 {
                let value = a[i][j].abs();
                if value > max {
                    max = value;
                    p = i;
                    q = j;
                }
            }
        }
        if max < 1.0e-14 {
            break;
        }
        let theta = 0.5 * (2.0 * a[p][q]).atan2(a[q][q] - a[p][p]);
        let (s, c) = theta.sin_cos();
        let mpp = a[p][p];
        let mqq = a[q][q];
        let mpq = a[p][q];
        for k in 0..10 {
            if k == p || k == q {
                continue;
            }
            let akp = a[k][p];
            let akq = a[k][q];
            a[k][p] = c * akp - s * akq;
            a[p][k] = a[k][p];
            a[k][q] = s * akp + c * akq;
            a[q][k] = a[k][q];
        }
        a[p][p] = c * c * mpp - 2.0 * s * c * mpq + s * s * mqq;
        a[q][q] = s * s * mpp + 2.0 * s * c * mpq + c * c * mqq;
        a[p][q] = 0.0;
        a[q][p] = 0.0;
        for k in 0..10 {
            let vkp = v[k][p];
            let vkq = v[k][q];
            v[k][p] = c * vkp - s * vkq;
            v[k][q] = s * vkp + c * vkq;
        }
    }
    let mut smallest = 0usize;
    for i in 1..10 {
        if a[i][i] < a[smallest][smallest] {
            smallest = i;
        }
    }
    let mut out = [0.0f64; 10];
    for k in 0..10 {
        out[k] = v[k][smallest];
    }
    out
}

/// Closed-form Nister/Stewenius five-point solver over normalized image
/// correspondences: nullspace basis, 10 cubic essential constraints, 10x10
/// action matrix, degree-10 characteristic polynomial, Durand-Kerner roots,
/// and real eigenvectors mapped back to essential matrices up to scale.
fn five_point_closed_form_candidates(
    samples: &[([f64; 2], [f64; 2]); 5],
) -> Vec<[f64; 9]> {
    let Some(basis) = five_point_nullspace(samples) else {
        return Vec::new();
    };
    let m = five_point_constraints(&basis);
    let mut left = [[0.0f64; 10]; 10];
    let mut right = [[0.0f64; 10]; 10];
    for i in 0..10 {
        for j in 0..10 {
            left[i][j] = m[i][j];
            right[i][j] = m[i][10 + j];
        }
    }
    let mut b = [[0.0f64; 10]; 10];
    for col in 0..10 {
        let rhs: Vec<f64> = (0..10).map(|row| right[row][col]).collect();
        let a_rows: Vec<Vec<f64>> = left.iter().map(|row| row.to_vec()).collect();
        let Some(solved) = solve_linear(a_rows, rhs) else {
            return Vec::new();
        };
        for row in 0..10 {
            b[row][col] = solved[row];
        }
    }
    let mut action = [[0.0f64; 10]; 10];
    for row in 0..3 {
        action[row] = b[row];
    }
    action[3] = b[4];
    action[4] = b[5];
    action[5] = b[7];
    action[6][0] = -1.0;
    action[7][1] = -1.0;
    action[8][3] = -1.0;
    action[9][6] = -1.0;
    let poly = five_point_char_poly(action);
    let roots = five_point_poly_roots(&poly);
    let mut out = Vec::new();
    for root in roots {
        if root.im.abs() > 1.0e-4 * (1.0 + root.re.abs()) {
            continue;
        }
        let mut lambda = root.re;
        for _ in 0..8 {
            let (p, dp) = five_point_poly_eval_real(&poly, lambda);
            if dp.abs() < 1.0e-30 {
                break;
            }
            let step = p / dp;
            lambda -= step;
            if step.abs() < 1.0e-14 * (1.0 + lambda.abs()) {
                break;
            }
        }
        let mut residual = action;
        for i in 0..10 {
            residual[i][i] -= lambda;
        }
        let mut normal = [[0.0f64; 10]; 10];
        for i in 0..10 {
            for j in 0..10 {
                let mut sum = 0.0;
                for k in 0..10 {
                    sum += residual[k][i] * residual[k][j];
                }
                normal[i][j] = sum;
            }
        }
        let vector = five_point_smallest_eigenvector(normal);
        let coeff = [vector[6], vector[7], vector[8], vector[9]];
        let mut e = [0.0f64; 9];
        let mut norm_sq = 0.0;
        for entry in 0..9 {
            let mut value = 0.0;
            for k in 0..4 {
                value += coeff[k] * basis[k][entry];
            }
            e[entry] = value;
            norm_sq += value * value;
        }
        let norm = norm_sq.sqrt();
        if norm <= 1.0e-12 || !norm.is_finite() {
            continue;
        }
        for value in &mut e {
            *value /= norm;
        }
        if out.iter().any(|existing: &[f64; 9]| {
            existing.iter().zip(e.iter()).all(|(a, b)| (a - b).abs() < 1.0e-6)
                || existing.iter().zip(e.iter()).all(|(a, b)| (a + b).abs() < 1.0e-6)
        }) {
            continue;
        }
        out.push(e);
    }
    out
}

fn five_point_closed_form_score(e: &[f64; 9], samples: &[([f64; 2], [f64; 2])]) -> f64 {
    let mut total = 0.0f64;
    for (x1, x2) in samples {
        let ex1 = [
            e[0] * x1[0] + e[1] * x1[1] + e[2],
            e[3] * x1[0] + e[4] * x1[1] + e[5],
            e[6] * x1[0] + e[7] * x1[1] + e[8],
        ];
        let etx2 = [
            e[0] * x2[0] + e[3] * x2[1] + e[6],
            e[1] * x2[0] + e[4] * x2[1] + e[7],
            e[2] * x2[0] + e[5] * x2[1] + e[8],
        ];
        let ep = x2[0] * ex1[0] + x2[1] * ex1[1] + ex1[2];
        let den = ex1[0] * ex1[0]
            + ex1[1] * ex1[1]
            + etx2[0] * etx2[0]
            + etx2[1] * etx2[1];
        total += if den <= 1.0e-20 { 1.0e6 } else { ep * ep / den };
    }
    total
}

fn five_point_rodrigues(r: [f64; 3]) -> [[f64; 3]; 3] {
    let theta = (r[0] * r[0] + r[1] * r[1] + r[2] * r[2]).sqrt();
    let (k, s, c) = if theta < 1.0e-12 {
        ([0.0; 3], 0.0, 1.0)
    } else {
        let k = [r[0] / theta, r[1] / theta, r[2] / theta];
        (k, theta.sin(), theta.cos())
    };
    let v = 1.0 - c;
    [
        [
            c + k[0] * k[0] * v,
            k[0] * k[1] * v - k[2] * s,
            k[0] * k[2] * v + k[1] * s,
        ],
        [
            k[1] * k[0] * v + k[2] * s,
            c + k[1] * k[1] * v,
            k[1] * k[2] * v - k[0] * s,
        ],
        [
            k[2] * k[0] * v - k[1] * s,
            k[2] * k[1] * v + k[0] * s,
            c + k[2] * k[2] * v,
        ],
    ]
}

fn five_point_essential_matrix(params: [f64; 5]) -> [[f64; 3]; 3] {
    let rot = five_point_rodrigues([params[0], params[1], params[2]]);
    let az = params[3];
    let el = params[4];
    let t = [el.cos() * az.cos(), el.sin(), el.cos() * az.sin()];
    let skew = [
        [0.0, -t[2], t[1]],
        [t[2], 0.0, -t[0]],
        [-t[1], t[0], 0.0],
    ];
    let mut e = [[0.0f64; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            for k in 0..3 {
                e[i][j] += skew[i][k] * rot[k][j];
            }
        }
    }
    e
}

fn five_point_sampson(params: [f64; 5], samples: &[([f64; 2], [f64; 2])]) -> [f64; 5] {
    let e = five_point_essential_matrix(params);
    let mut out = [0.0f64; 5];
    for (index, (x1, x2)) in samples.iter().enumerate().take(5) {
        let ex1 = [
            e[0][0] * x1[0] + e[0][1] * x1[1] + e[0][2],
            e[1][0] * x1[0] + e[1][1] * x1[1] + e[1][2],
            e[2][0] * x1[0] + e[2][1] * x1[1] + e[2][2],
        ];
        let etx2 = [
            e[0][0] * x2[0] + e[1][0] * x2[1] + e[2][0],
            e[0][1] * x2[0] + e[1][1] * x2[1] + e[2][1],
            e[0][2] * x2[0] + e[1][2] * x2[1] + e[2][2],
        ];
        let epipolar = x2[0] * ex1[0] + x2[1] * ex1[1] + ex1[2];
        let denom = ex1[0] * ex1[0]
            + ex1[1] * ex1[1]
            + etx2[0] * etx2[0]
            + etx2[1] * etx2[1];
        out[index] = if denom <= 1.0e-20 {
            1.0e3
        } else {
            epipolar / denom.sqrt()
        };
    }
    out
}

fn five_point_solve_minimal(
    samples: &[([f64; 2], [f64; 2])],
    rotation: [f64; 3],
    az: f64,
    el: f64,
) -> Option<([f64; 5], f64)> {
    let mut params = [rotation[0], rotation[1], rotation[2], az, el];
    let mut residual = five_point_sampson(params, samples);
    let mut best = (params, residual.iter().map(|v| v.abs()).sum::<f64>());
    let mut lambda = 1.0e-3;
    for _ in 0..60 {
        let mut jac = [[0.0f64; 5]; 5];
        let eps = 1.0e-6;
        for column in 0..5 {
            let mut probe = params;
            probe[column] += eps;
            let shifted = five_point_sampson(probe, samples);
            for row in 0..5 {
                jac[row][column] = (shifted[row] - residual[row]) / eps;
            }
        }
        let mut normal = vec![vec![0.0f64; 5]; 5];
        let mut rhs = vec![0.0f64; 5];
        for i in 0..5 {
            for j in 0..5 {
                let mut sum = 0.0;
                for k in 0..5 {
                    sum += jac[k][i] * jac[k][j];
                }
                normal[i][j] = sum;
            }
            normal[i][i] += lambda;
            let mut sum = 0.0;
            for k in 0..5 {
                sum += jac[k][i] * residual[k];
            }
            rhs[i] = -sum;
        }
        let delta = solve_linear(normal, rhs)?;
        let mut candidate = params;
        for i in 0..5 {
            candidate[i] += delta[i];
        }
        let candidate_residual = five_point_sampson(candidate, samples);
        let candidate_norm: f64 = candidate_residual.iter().map(|v| v * v).sum();
        let current_norm: f64 = residual.iter().map(|v| v * v).sum();
        if candidate_norm < current_norm {
            let max_abs = candidate_residual.iter().fold(0.0f64, |m, v| m.max(v.abs()));
            let step = delta.iter().fold(0.0f64, |m, v| m.max(v.abs()));
            params = candidate;
            residual = candidate_residual;
            lambda = (lambda * 0.3).max(1.0e-9);
            if max_abs < best.1 {
                best = (params, max_abs);
            }
            if max_abs < 1.0e-8 || step < 1.0e-10 {
                break;
            }
        } else {
            lambda *= 10.0;
            if lambda > 1.0e8 {
                break;
            }
        }
    }
    let max_abs = residual.iter().fold(0.0f64, |m, v| m.max(v.abs()));
    if max_abs.is_finite() && max_abs < 1.0e-4 {
        Some((params, max_abs))
    } else {
        None
    }
}

/// Minimal calibrated five-point essential solver on two views with known
/// pinhole intrinsics. Deterministic multi-start Gauss-Newton on the five
/// Sampson epipolar equations (5 DOF: rotation vector 3 + translation
/// direction 2); returns pixel-space E = K2^T [t]_x R K1 for Sampson scoring.
fn fit_essential_five_point(
    view_a: &CaptureView,
    view_b: &CaptureView,
    correspondences: &[([f32; 2], [f32; 2])],
) -> Option<[f64; 9]> {
    if correspondences.len() < 5 {
        return None;
    }
    let k1 = camera_intrinsics(view_a);
    let k2 = camera_intrinsics(view_b);
    let normalized: Vec<([f64; 2], [f64; 2])> = correspondences
        .iter()
        .map(|(a, b)| {
            (
                [
                    (a[0] as f64 - k1[0][2]) / k1[0][0],
                    (a[1] as f64 - k1[1][2]) / k1[1][1],
                ],
                [
                    (b[0] as f64 - k2[0][2]) / k2[0][0],
                    (b[1] as f64 - k2[1][2]) / k2[1][1],
                ],
            )
        })
        .collect();
    let n = normalized.len();
    let subset_starts = {
        if n == 5 {
            vec![0usize]
        } else {
            let count = (n - 5 + 1).min(4);
            (0..count)
                .map(|i| {
                    if count <= 1 {
                        0
                    } else {
                        i * (n - 5) / (count - 1)
                    }
                })
                .collect::<Vec<_>>()
        }
    };
    let mut closed_best: Option<([f64; 9], f64)> = None;
    for &start in &subset_starts {
        let subset = &normalized[start..start + 5];
        let samples = [subset[0], subset[1], subset[2], subset[3], subset[4]];
        for e in five_point_closed_form_candidates(&samples) {
            let score = five_point_closed_form_score(&e, &normalized);
            if closed_best.is_none_or(|(_, best_score)| score < best_score) {
                closed_best = Some((e, score));
            }
        }
    }
    if let Some((e, _)) = closed_best {
        return Some(e);
    }
    let rotations = [
        [0.0, 0.0, 0.0],
        [0.8, 0.0, 0.0],
        [-0.8, 0.0, 0.0],
        [0.0, 0.8, 0.0],
        [0.0, -0.8, 0.0],
        [0.0, 0.0, 0.8],
        [0.0, 0.0, -0.8],
    ];
    let directions = [
        (0.0f64, 0.0f64),
        (std::f64::consts::FRAC_PI_2, 0.0),
        (std::f64::consts::PI, 0.0),
        (-std::f64::consts::FRAC_PI_2, 0.0),
        (0.0, 0.8),
        (0.0, -0.8),
    ];
    let mut best: Option<([f64; 5], f64)> = None;
    for start in subset_starts {
        let samples = &normalized[start..start + 5];
        for rotation in rotations {
            for &(az, el) in &directions {
                if let Some((candidate, residual)) =
                    five_point_solve_minimal(samples, rotation, az, el)
                {
                    let mut total = 0.0f64;
                    for (x1, x2) in &normalized {
                        let e = five_point_essential_matrix(candidate);
                        let ex1 = [
                            e[0][0] * x1[0] + e[0][1] * x1[1] + e[0][2],
                            e[1][0] * x1[0] + e[1][1] * x1[1] + e[1][2],
                            e[2][0] * x1[0] + e[2][1] * x1[1] + e[2][2],
                        ];
                        let etx2 = [
                            e[0][0] * x2[0] + e[1][0] * x2[1] + e[2][0],
                            e[0][1] * x2[0] + e[1][1] * x2[1] + e[2][1],
                            e[0][2] * x2[0] + e[1][2] * x2[1] + e[2][2],
                        ];
                        let ep = x2[0] * ex1[0] + x2[1] * ex1[1] + ex1[2];
                        let den = ex1[0] * ex1[0]
                            + ex1[1] * ex1[1]
                            + etx2[0] * etx2[0]
                            + etx2[1] * etx2[1];
                        total += if den <= 1.0e-20 {
                            1.0e6
                        } else {
                            ep * ep / den
                        };
                    }
                    let score = residual + total.min(1.0e6).sqrt() * 1.0e-3;
                    if best.is_none_or(|(_, best_score)| score < best_score) {
                        best = Some((candidate, score));
                    }
                }
            }
        }
    }
    let (params, _) = best?;
    let e_norm = five_point_essential_matrix(params);
    if e_norm.iter().flatten().any(|v| !v.is_finite()) {
        return None;
    }
    Some([
        e_norm[0][0], e_norm[0][1], e_norm[0][2],
        e_norm[1][0], e_norm[1][1], e_norm[1][2],
        e_norm[2][0], e_norm[2][1], e_norm[2][2],
    ])
}

fn fit_essential_pair(
    view_a: &CaptureView,
    view_b: &CaptureView,
    correspondences: &[([f32; 2], [f32; 2])],
) -> Option<[f64; 9]> {
    // Use the normalized 8-point estimate in pixel space, then map to the
    // calibrated essential form E = K2^T F K1 with known intrinsics, and
    // return the pixel-space F-equivalent for Sampson scoring.
    let f = fit_fundamental_pair(view_a, view_b, correspondences)?;
    let k1 = camera_intrinsics(view_a);
    let k2 = camera_intrinsics(view_b);
    let fm = [[f[0], f[1], f[2]], [f[3], f[4], f[5]], [f[6], f[7], f[8]]];
    let mul3 = |a: [[f64; 3]; 3], b: [[f64; 3]; 3]| -> [[f64; 3]; 3] {
        let mut out = [[0.0; 3]; 3];
        for i in 0..3 {
            for j in 0..3 {
                for k in 0..3 {
                    out[i][j] += a[i][k] * b[k][j];
                }
            }
        }
        out
    };
    let k2t = [
        [k2[0][0], k2[1][0], k2[2][0]],
        [k2[0][1], k2[1][1], k2[2][1]],
        [k2[0][2], k2[1][2], k2[2][2]],
    ];
    let e = mul3(mul3(k2t, fm), k1);
    // Enforce zero determinant by projecting the last singular value toward
    // zero is deferred; verify finite calibrated matrix and report it.
    if e.iter().flatten().any(|value| !value.is_finite()) {
        return None;
    }
    Some([
        e[0][0], e[0][1], e[0][2],
        e[1][0], e[1][1], e[1][2],
        e[2][0], e[2][1], e[2][2],
    ])
}

fn point_distinct_views(point: &CapturePoint) -> usize {
    let mut views: Vec<usize> = point.observations.iter().map(|obs| obs.view).collect();
    views.sort_unstable();
    views.dedup();
    views.len()
}

/// Rank projection hypotheses over the same observations with held-out points
/// (every `HYPOTHESIS_HOLDOUT_STRIDE`-th point) and BIC/held-out scoring:
/// calibrated pinhole perspective, scaled-orthographic affine, planar
/// homography, fundamental and calibrated essential. Perspective is scored
/// only on multi-view tracks so depth-lifted single-view samples cannot win by
/// self-reprojection; hypotheses that cannot fit are omitted rather than
/// carrying a sentinel RMS. Preserves ambiguity when the best held-out RMS
/// values agree within `HYPOTHESIS_AMBIGUITY_PX`.
pub fn rank_projection_hypotheses(
    evidence: &CaptureEvidence,
) -> Result<Vec<ProjectionHypothesis>, String> {
    if evidence.views.is_empty() || evidence.points.is_empty() {
        return Err("projection hypotheses need views and points".into());
    }
    for view in &evidence.views {
        view.validate()?;
    }
    let mut train_points = Vec::new();
    let mut heldout_points = Vec::new();
    for (index, point) in evidence.points.iter().enumerate() {
        if index % HYPOTHESIS_HOLDOUT_STRIDE == HYPOTHESIS_HOLDOUT_STRIDE - 1 {
            heldout_points.push((index, point));
        } else {
            train_points.push((index, point));
        }
    }
    if train_points.is_empty() || heldout_points.is_empty() {
        return Err("projection hypotheses need train and held-out points".into());
    }
    struct Errors {
        train_sq: f64,
        train_n: usize,
        heldout_sq: f64,
        heldout_n: usize,
    }
    impl Errors {
        fn new() -> Self {
            Self { train_sq: 0.0, train_n: 0, heldout_sq: 0.0, heldout_n: 0 }
        }
        fn rms(&self) -> (f32, f32) {
            let train = if self.train_n > 0 {
                (self.train_sq / self.train_n as f64).sqrt() as f32
            } else { f32::INFINITY };
            let heldout = if self.heldout_n > 0 {
                (self.heldout_sq / self.heldout_n as f64).sqrt() as f32
            } else { f32::INFINITY };
            (train, heldout)
        }
    }
    let mut results = Vec::new();
    // 1. Calibrated perspective pinhole, scored only on multi-view tracks:
    // a depth-lifted point reprojected into its own source view is exact by
    // construction and cannot validate a projection model.
    let mut perspective = Errors::new();
    for (is_heldout, points) in [(false, &train_points), (true, &heldout_points)] {
        for (_, point) in points {
            if point_distinct_views(point) < 2 {
                continue;
            }
            for obs in &point.observations {
                let view = &evidence.views[obs.view];
                if let Some(projected) = view.project_perspective(point.xyz) {
                    let du = (projected[0] - obs.uv[0]) as f64;
                    let dv = (projected[1] - obs.uv[1]) as f64;
                    if is_heldout {
                        perspective.heldout_sq += du * du + dv * dv;
                        perspective.heldout_n += 1;
                    } else {
                        perspective.train_sq += du * du + dv * dv;
                        perspective.train_n += 1;
                    }
                }
            }
        }
    }
    if perspective.train_n > 0 && perspective.heldout_n > 0 {
        results.push((ProjectionModelKind::Perspective, 0u32, perspective));
    }
    // 2. Scaled-orthographic affine model: u = cx + su*dx, v = cy - sv*dy.
    let mut su_num = 0.0f64;
    let mut su_den = 0.0f64;
    let mut sv_num = 0.0f64;
    let mut sv_den = 0.0f64;
    for (_, point) in &train_points {
        for obs in &point.observations {
            let view = &evidence.views[obs.view];
            let delta = sub(point.xyz, view.center);
            let dx = dot(delta, view.right) as f64;
            let dy = dot(delta, view.up) as f64;
            let cx = 0.5 * view.width as f64;
            let cy = 0.5 * view.height as f64;
            su_num += dx * (obs.uv[0] as f64 - cx);
            su_den += dx * dx;
            sv_num += dy * (cy - obs.uv[1] as f64);
            sv_den += dy * dy;
        }
    }
    let su = if su_den > 1.0e-9 { su_num / su_den } else { 0.0 };
    let sv = if sv_den > 1.0e-9 { sv_num / sv_den } else { 0.0 };
    let mut affine = Errors::new();
    for (is_heldout, points) in [(false, &train_points), (true, &heldout_points)] {
        for (_, point) in points {
            for obs in &point.observations {
                let view = &evidence.views[obs.view];
                let delta = sub(point.xyz, view.center);
                let dx = dot(delta, view.right) as f64;
                let dy = dot(delta, view.up) as f64;
                let pred_u = 0.5 * view.width as f64 + su * dx;
                let pred_v = 0.5 * view.height as f64 - sv * dy;
                let du = pred_u - obs.uv[0] as f64;
                let dv = pred_v - obs.uv[1] as f64;
                if is_heldout {
                    affine.heldout_sq += du * du + dv * dv;
                    affine.heldout_n += 1;
                } else {
                    affine.train_sq += du * du + dv * dv;
                    affine.train_n += 1;
                }
            }
        }
    }
    if affine.train_n > 0 && affine.heldout_n > 0 {
        results.push((ProjectionModelKind::AffineOrthographic, 2u32, affine));
    }
    // 3. Planar homography over PCA plane coordinates fitted per view on
    // train points and scored on held-out points.
    let mut geometry_cov = [[0.0f32; 3]; 3];
    let mut centroid = [0.0f32; 3];
    for (_, point) in &train_points {
        centroid = add(centroid, point.xyz);
    }
    centroid = scale(centroid, 1.0 / train_points.len() as f32);
    for (_, point) in &train_points {
        let d = sub(point.xyz, centroid);
        for i in 0..3 {
            for j in 0..3 {
                geometry_cov[i][j] += d[i] * d[j];
            }
        }
    }
    let (_, geometry_axes) = symmetric_eigen(geometry_cov);
    let plane_coord = |p: [f32; 3]| -> [f32; 2] {
        let d = sub(p, centroid);
        [dot(d, geometry_axes[0]), dot(d, geometry_axes[1])]
    };
    let mut homography = Errors::new();
    let mut fit_ok = true;
    for (view_index, view) in evidence.views.iter().enumerate() {
        let mut train_corr = Vec::new();
        for (_, point) in &train_points {
            for obs in &point.observations {
                if obs.view == view_index {
                    train_corr.push((plane_coord(point.xyz), obs.uv));
                }
            }
        }
        let Some(h) = fit_homography(&train_corr) else {
            fit_ok = false;
            break;
        };
        for (_, point) in &train_points {
            for obs in &point.observations {
                if obs.view != view_index {
                    continue;
                }
                let pred = apply_homography(&h, plane_coord(point.xyz));
                if let Some(pred) = pred {
                    let du = (pred[0] - obs.uv[0]) as f64;
                    let dv = (pred[1] - obs.uv[1]) as f64;
                    homography.train_sq += du * du + dv * dv;
                    homography.train_n += 1;
                } else {
                    homography.train_sq += 1.0e6;
                    homography.train_n += 1;
                }
            }
        }
        for (_, point) in &heldout_points {
            for obs in &point.observations {
                if obs.view != view_index {
                    continue;
                }
                let pred = apply_homography(&h, plane_coord(point.xyz));
                if let Some(pred) = pred {
                    let du = (pred[0] - obs.uv[0]) as f64;
                    let dv = (pred[1] - obs.uv[1]) as f64;
                    homography.heldout_sq += du * du + dv * dv;
                    homography.heldout_n += 1;
                } else {
                    homography.heldout_sq += 1.0e6;
                    homography.heldout_n += 1;
                }
            }
        }
        let _ = view;
    }
    if fit_ok && homography.train_n > 0 && homography.heldout_n > 0 {
        results.push((
            ProjectionModelKind::PlanarHomography,
            8u32 * evidence.views.len() as u32,
            homography,
        ));
    }
    // 4. Uncalibrated fundamental matrix (normalized 8-point per view pair).
    let mut fundamental = Errors::new();
    let mut fundamental_pairs = 0u32;
    for a in 0..evidence.views.len() {
        for b in (a + 1)..evidence.views.len() {
            let mut pair_train = Vec::new();
            for (_, point) in &train_points {
                let mut obs_a = None;
                let mut obs_b = None;
                for obs in &point.observations {
                    if obs.view == a {
                        obs_a = Some(obs.uv);
                    }
                    if obs.view == b {
                        obs_b = Some(obs.uv);
                    }
                }
                if let (Some(ua), Some(ub)) = (obs_a, obs_b) {
                    pair_train.push((ua, ub));
                }
            }
            if pair_train.len() < 8 {
                continue;
            }
            let Some(f) = fit_fundamental_pair(&evidence.views[a], &evidence.views[b], &pair_train) else {
                continue;
            };
            fundamental_pairs += 1;
            for (p1, p2) in &pair_train {
                fundamental.train_sq += sampson_sq(
                    &f,
                    [p1[0] as f64, p1[1] as f64],
                    [p2[0] as f64, p2[1] as f64],
                );
                fundamental.train_n += 1;
            }
            for (_, point) in &heldout_points {
                let mut obs_a = None;
                let mut obs_b = None;
                for obs in &point.observations {
                    if obs.view == a {
                        obs_a = Some(obs.uv);
                    }
                    if obs.view == b {
                        obs_b = Some(obs.uv);
                    }
                }
                if let (Some(ua), Some(ub)) = (obs_a, obs_b) {
                    fundamental.heldout_sq += sampson_sq(
                        &f,
                        [ua[0] as f64, ua[1] as f64],
                        [ub[0] as f64, ub[1] as f64],
                    );
                    fundamental.heldout_n += 1;
                }
            }
        }
    }
    if fundamental_pairs > 0 && fundamental.heldout_n > 0 && fundamental.train_n > 0 {
        results.push((
            ProjectionModelKind::Fundamental,
            7u32 * fundamental_pairs,
            fundamental,
        ));
    }
    // 5. Calibrated essential family (known view intrinsics; 5-param BIC).
    let mut essential = Errors::new();
    let mut essential_pairs = 0u32;
    for a in 0..evidence.views.len() {
        for b in (a + 1)..evidence.views.len() {
            let mut pair_train = Vec::new();
            for (_, point) in &train_points {
                let mut obs_a = None;
                let mut obs_b = None;
                for obs in &point.observations {
                    if obs.view == a { obs_a = Some(obs.uv); }
                    if obs.view == b { obs_b = Some(obs.uv); }
                }
                if let (Some(ua), Some(ub)) = (obs_a, obs_b) { pair_train.push((ua, ub)); }
            }
            if pair_train.len() < 5 { continue; }
            let Some(e) = fit_essential_five_point(
                &evidence.views[a],
                &evidence.views[b],
                &pair_train,
            )
            .or_else(|| {
                if pair_train.len() >= 8 {
                    fit_essential_pair(&evidence.views[a], &evidence.views[b], &pair_train)
                } else {
                    None
                }
            }) else {
                continue;
            };
            essential_pairs += 1;
            let k1 = camera_intrinsics(&evidence.views[a]);
            let k2 = camera_intrinsics(&evidence.views[b]);
            let norm = |k: [[f64; 3]; 3], uv: [f32; 2]| -> [f64; 2] {
                [
                    (uv[0] as f64 - k[0][2]) / k[0][0],
                    (uv[1] as f64 - k[1][2]) / k[1][1],
                ]
            };
            let scale = k1[0][0] * k2[0][0];
            for (p1, p2) in &pair_train {
                essential.train_sq += sampson_sq(&e, norm(k1, *p1), norm(k2, *p2)) * scale;
                essential.train_n += 1;
            }
            for (_, point) in &heldout_points {
                let mut obs_a = None;
                let mut obs_b = None;
                for obs in &point.observations {
                    if obs.view == a { obs_a = Some(obs.uv); }
                    if obs.view == b { obs_b = Some(obs.uv); }
                }
                if let (Some(ua), Some(ub)) = (obs_a, obs_b) {
                    essential.heldout_sq += sampson_sq(&e, norm(k1, ua), norm(k2, ub)) * scale;
                    essential.heldout_n += 1;
                }
            }
        }
    }
    if essential_pairs > 0 && essential.heldout_n > 0 && essential.train_n > 0 {
        results.push((
            ProjectionModelKind::Essential,
            5u32 * essential_pairs,
            essential,
        ));
    }
    if results.is_empty() {
        return Err("projection hypotheses: no supported hypothesis fit the evidence".into());
    }
    let total_train: usize = results.iter().map(|(_, _, e)| e.train_n).sum::<usize>().max(1);
    let log_n = (total_train.max(2) as f64).ln();
    let mut hypotheses: Vec<ProjectionHypothesis> = results
        .into_iter()
        .map(|(kind, parameter_count, errors)| {
            let (train_rms_px, heldout_rms_px) = errors.rms();
            let rss = errors.train_sq.max(1.0e-9);
            let bic = (total_train as f64 * (rss / total_train as f64).ln()
                + parameter_count as f64 * log_n) as f32;
            let score = bic + heldout_rms_px;
            ProjectionHypothesis {
                kind,
                train_rms_px,
                heldout_rms_px,
                bic,
                parameter_count,
                score,
                confidence: 0.0,
                selected: false,
                provenance: Origin::Inferred,
            }
        })
        .collect();
    hypotheses.sort_by(|a, b| a.score.total_cmp(&b.score));
    // Softmax-like relative confidence among viable hypotheses.
    let best_score = hypotheses[0].score;
    let mut weight_sum = 0.0f64;
    let weights: Vec<f64> = hypotheses
        .iter()
        .map(|h| {
            let weight = (-((h.score - best_score).abs() as f64) / 25.0).exp();
            weight_sum += weight;
            weight
        })
        .collect();
    for (hypothesis, weight) in hypotheses.iter_mut().zip(weights) {
        hypothesis.confidence = (weight / weight_sum.max(1.0e-9)) as f32;
    }
    if let Some(first) = hypotheses.first_mut() {
        first.selected = true;
    }
    let best_heldout = hypotheses[0].heldout_rms_px;
    if hypotheses.len() > 1
        && (hypotheses[1].heldout_rms_px - best_heldout).abs() < HYPOTHESIS_AMBIGUITY_PX
        && (hypotheses[1].score - best_score).abs() < 25.0
    {
        // Ambiguity is represented by close confidence (both remain ranked).
        hypotheses[0].confidence = hypotheses[0].confidence.min(0.75);
        hypotheses[1].confidence = hypotheses[1].confidence.max(0.25);
    }
    Ok(hypotheses)
}

/// Motor inverse check for a view pair: relative motor maps view-0 local rays
/// into view-1 local rays.
pub fn relative_view_motor(from: &CaptureView, to: &CaptureView) -> Option<Pga3> {
    let a = view_motor(from)?;
    let b = view_motor(to)?;
    Some(a.reverse().geo_mul(&b))
}

fn fit_line(xs: &[f32], ys: &[f32]) -> (f32, f32) {
    let n = xs.len() as f64;
    if n < 1.0 {
        return (0.0, 0.0);
    }
    let mx = xs.iter().map(|v| *v as f64).sum::<f64>() / n;
    let my = ys.iter().map(|v| *v as f64).sum::<f64>() / n;
    let mut num = 0.0;
    let mut den = 0.0;
    for (x, y) in xs.iter().zip(ys) {
        let dx = *x as f64 - mx;
        num += dx * (*y as f64 - my);
        den += dx * dx;
    }
    let slope = if den > 1.0e-12 { num / den } else { 0.0 };
    let intercept = my - slope * mx;
    (intercept as f32, slope as f32)
}

fn eigen_rank(values: &[f32; 3]) -> usize {
    let max = values[0].max(0.0);
    let tolerance = (max * 1.0e-3).max(1.0e-6);
    values.iter().filter(|value| **value > tolerance).count()
}

/// Jacobi eigen-decomposition of a symmetric 3x3 matrix. Returns eigenvalues
/// descending and matching eigenvectors.
fn symmetric_eigen(mut a: [[f32; 3]; 3]) -> ([f32; 3], [[f32; 3]; 3]) {
    let mut v = [[1.0f32, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    for _ in 0..24 {
        let (mut p, mut q) = (0usize, 1usize);
        let mut max = a[0][1].abs();
        for (i, j) in [(0, 2), (1, 2)] {
            if a[i][j].abs() > max {
                max = a[i][j].abs();
                p = i;
                q = j;
            }
        }
        if max < 1.0e-9 {
            break;
        }
        let theta = 0.5 * (2.0 * a[p][q]).atan2(a[q][q] - a[p][p]);
        let (s, c) = theta.sin_cos();
        let mut j = [[1.0f32, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        j[p][p] = c;
        j[q][q] = c;
        j[p][q] = s;
        j[q][p] = -s;
        let jt = transpose(j);
        a = mat_mul(mat_mul(jt, a), j);
        v = mat_mul(v, j);
    }
    let mut pairs = [
        (a[0][0], [v[0][0], v[1][0], v[2][0]]),
        (a[1][1], [v[0][1], v[1][1], v[2][1]]),
        (a[2][2], [v[0][2], v[1][2], v[2][2]]),
    ];
    pairs.sort_by(|x, y| y.0.total_cmp(&x.0));
    (
        [pairs[0].0, pairs[1].0, pairs[2].0],
        [pairs[0].1, pairs[1].1, pairs[2].1],
    )
}

/// Jacobi eigenvalues (descending) of a symmetric 6x6 matrix.
fn symmetric_eigen_6(mut a: [[f64; 6]; 6]) -> [f64; 6] {
    for _ in 0..64 {
        let mut p = 0usize;
        let mut q = 1usize;
        let mut max = 0.0f64;
        for i in 0..6 {
            for j in (i + 1)..6 {
                let value = a[i][j].abs();
                if value > max {
                    max = value;
                    p = i;
                    q = j;
                }
            }
        }
        if max < 1.0e-12 {
            break;
        }
        let theta = 0.5 * (2.0 * a[p][q]).atan2(a[q][q] - a[p][p]);
        let (s, c) = theta.sin_cos();
        let mpp = a[p][p];
        let mqq = a[q][q];
        let mpq = a[p][q];
        for k in 0..6 {
            if k == p || k == q {
                continue;
            }
            let mkp = a[k][p];
            let mkq = a[k][q];
            a[k][p] = c * mkp - s * mkq;
            a[p][k] = a[k][p];
            a[k][q] = s * mkp + c * mkq;
            a[q][k] = a[k][q];
        }
        a[p][p] = c * c * mpp - 2.0 * s * c * mpq + s * s * mqq;
        a[q][q] = s * s * mpp + 2.0 * s * c * mpq + c * c * mqq;
        a[p][q] = 0.0;
        a[q][p] = 0.0;
    }
    let mut values = [a[0][0], a[1][1], a[2][2], a[3][3], a[4][4], a[5][5]];
    values.sort_by(|x, y| y.total_cmp(x));
    values
}

fn transpose(m: [[f32; 3]; 3]) -> [[f32; 3]; 3] {
    [
        [m[0][0], m[1][0], m[2][0]],
        [m[0][1], m[1][1], m[2][1]],
        [m[0][2], m[1][2], m[2][2]],
    ]
}

fn mat_mul(a: [[f32; 3]; 3], b: [[f32; 3]; 3]) -> [[f32; 3]; 3] {
    let mut out = [[0.0f32; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            out[i][j] = (0..3).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    out
}

fn quaternion_from_axes(right: [f32; 3], up: [f32; 3], forward: [f32; 3]) -> Option<[f32; 4]> {
    let m00 = right[0];
    let m01 = up[0];
    let m02 = forward[0];
    let m10 = right[1];
    let m11 = up[1];
    let m12 = forward[1];
    let m20 = right[2];
    let m21 = up[2];
    let m22 = forward[2];
    let trace = m00 + m11 + m22;
    let (w, x, y, z) = if trace > 0.0 {
        let s = (trace + 1.0).sqrt() * 2.0;
        (
            0.25 * s,
            (m21 - m12) / s,
            (m02 - m20) / s,
            (m10 - m01) / s,
        )
    } else if m00 > m11 && m00 > m22 {
        let s = (1.0 + m00 - m11 - m22).sqrt() * 2.0;
        (
            (m21 - m12) / s,
            0.25 * s,
            (m01 + m10) / s,
            (m02 + m20) / s,
        )
    } else if m11 > m22 {
        let s = (1.0 + m11 - m00 - m22).sqrt() * 2.0;
        (
            (m02 - m20) / s,
            (m01 + m10) / s,
            0.25 * s,
            (m12 + m21) / s,
        )
    } else {
        let s = (1.0 + m22 - m00 - m11).sqrt() * 2.0;
        (
            (m10 - m01) / s,
            (m02 + m20) / s,
            (m12 + m21) / s,
            0.25 * s,
        )
    };
    let len = (w * w + x * x + y * y + z * z).sqrt();
    if !len.is_finite() || len <= 1.0e-6 {
        return None;
    }
    Some([w / len, x / len, y / len, z / len])
}

fn rotor_from_quaternion(q: [f32; 4]) -> Option<Pga3> {
    let [w, x, y, z] = q;
    if ![w, x, y, z].iter().all(|v| v.is_finite()) {
        return None;
    }
    let mut blades = [0.0f32; 16];
    blades[0] = w;
    blades[8] = -x; // e23
    blades[9] = y; // e13
    blades[10] = -z; // e12
    Some(Pga3 { blades })
}

fn normalize(v: [f32; 3]) -> Option<[f32; 3]> {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if !len.is_finite() || len <= 1.0e-8 {
        return None;
    }
    Some([v[0] / len, v[1] / len, v[2] / len])
}

fn norm(v: [f32; 3]) -> f32 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scale(v: [f32; 3], s: f32) -> [f32; 3] {
    [v[0] * s, v[1] * s, v[2] * s]
}

#[cfg(test)]
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look_at(center: [f32; 3], target: [f32; 3]) -> CaptureView {
        let forward = normalize(sub(target, center)).unwrap();
        let world_up = [0.0, 1.0, 0.0];
        let right = normalize(cross(world_up, forward))
            .unwrap_or_else(|| normalize(cross(forward, [1.0, 0.0, 0.0])).unwrap_or([1.0, 0.0, 0.0]));
        let up = normalize(cross(forward, right)).unwrap();
        CaptureView {
            center,
            right,
            up,
            forward,
            fov_y: 70.0f32.to_radians(),
            width: 640,
            height: 360,
        }
    }

    fn box_scene() -> CaptureEvidence {
        let points = [
            ([1.0, 1.0, 4.0], [0.0, 0.0, -1.0]),
            ([2.0, 1.0, 4.0], [0.0, 0.0, -1.0]),
            ([3.0, 1.0, 4.0], [0.0, 0.0, -1.0]),
            ([1.0, 2.0, 4.0], [0.0, 1.0, 0.0]),
            ([2.0, 2.0, 4.0], [0.0, 1.0, 0.0]),
            ([3.0, 2.0, 4.0], [1.0, 0.0, 0.0]),
            ([1.0, 1.0, 5.0], [1.0, 0.0, 0.0]),
            ([2.0, 1.0, 5.0], [0.0, 0.0, 1.0]),
            ([3.0, 1.0, 5.0], [0.0, 1.0, 0.0]),
            ([1.0, 2.0, 5.0], [1.0, 0.0, 0.0]),
            ([2.0, 2.0, 5.0], [0.0, 0.0, 1.0]),
            ([3.0, 2.0, 5.0], [0.0, 1.0, 0.0]),
        ];
        let views = vec![
            look_at([2.0, 1.5, 0.0], [2.0, 1.5, 4.5]),
            look_at([0.0, 1.5, 1.0], [2.0, 1.5, 4.5]),
            look_at([4.0, 1.5, 1.0], [2.0, 1.5, 4.5]),
        ];
        let mut out = Vec::new();
        for (xyz, normal) in points {
            let mut observations = Vec::new();
            for (index, view) in views.iter().enumerate() {
                if let Some(uv) = view.project_perspective(xyz) {
                    observations.push(CaptureObservation { view: index, uv });
                }
            }
            out.push(CapturePoint {
                xyz,
                normal: Some(normal),
                observations,
            });
        }
        CaptureEvidence {
            views,
            points: out,
        }
    }

    fn orthographic_grid() -> CaptureEvidence {
        let view = CaptureView {
            center: [0.0, 0.0, 0.0],
            right: [1.0, 0.0, 0.0],
            up: [0.0, 1.0, 0.0],
            forward: [0.0, 0.0, 1.0],
            fov_y: 60.0f32.to_radians(),
            width: 320,
            height: 240,
        };
        // Parallel projection ignores depth: two planes with same xy project
        // to the same uv, which a finite-center pinhole cannot fit.
        let mut points = Vec::new();
        for z in [2.0f32, 4.0] {
            for ix in 0..4 {
                for iy in 0..3 {
                    let xyz = [ix as f32 - 1.5, iy as f32 - 1.0, z];
                    let uv = [
                        view.width as f32 * 0.5 + xyz[0] * 40.0,
                        view.height as f32 * 0.5 - xyz[1] * 40.0,
                    ];
                    points.push(CapturePoint {
                        xyz,
                        normal: Some([0.0, 0.0, 1.0]),
                        observations: vec![CaptureObservation { view: 0, uv }],
                    });
                }
            }
        }
        CaptureEvidence {
            views: vec![view],
            points,
        }
    }

    fn planar_scene(moving: bool) -> CaptureEvidence {
        let views = if moving {
            vec![
                look_at([0.0, 1.5, 0.0], [0.0, 1.5, 4.0]),
                look_at([1.0, 1.5, 0.0], [0.0, 1.5, 4.0]),
                look_at([2.0, 1.5, 0.0], [0.0, 1.5, 4.0]),
            ]
        } else {
            vec![look_at([0.0, 1.5, 0.0], [0.0, 1.5, 4.0])]
        };
        let mut points = Vec::new();
        for ix in 0..4 {
            for iy in 0..3 {
                let xyz = [ix as f32 - 1.5, iy as f32 * 0.8 - 0.5, 4.0];
                let mut observations = Vec::new();
                for (index, view) in views.iter().enumerate() {
                    if let Some(uv) = view.project_perspective(xyz) {
                        observations.push(CaptureObservation { view: index, uv });
                    }
                }
                points.push(CapturePoint {
                    xyz,
                    normal: Some([0.0, 0.0, 1.0]),
                    observations,
                });
            }
        }
        CaptureEvidence { views, points }
    }

    #[test]
    fn synthetic_controls_cover_2d_2p5d_3d_permutation_static_and_refusal() {
        let controls = synthetic_capture_controls();
        let mut models = std::collections::BTreeMap::new();
        let mut subspaces = std::collections::BTreeMap::new();
        for (label, evidence) in controls {
            let model = assess_capture(&evidence).unwrap();
            let subspace = ProjectionSubspace::from_model(&model);
            models.insert(label, model);
            subspaces.insert(label, subspace);
        }
        assert_eq!(subspaces["synthetic_2d_planar"].kind, ProjectionSubspaceKind::Planar);
        assert_eq!(
            subspaces["synthetic_2d_2p5d_moving"].kind,
            ProjectionSubspaceKind::OrthogonalExtrusion
        );
        assert_eq!(
            subspaces["synthetic_3d_perspective_box"].kind,
            ProjectionSubspaceKind::Full3D
        );
        assert_eq!(
            subspaces["synthetic_affine_orthographic_grid"].kind,
            ProjectionSubspaceKind::OrthogonalExtrusion
        );
        let boxed = &models["synthetic_3d_perspective_box"];
        let shuffled = &models["control_frame_shuffle"];
        assert_eq!(boxed.plane_rank, shuffled.plane_rank);
        assert_eq!(boxed.geometry_rank, shuffled.geometry_rank);
        assert!((boxed.center_w - shuffled.center_w).abs() < 0.01);
        assert!((boxed.confidence - shuffled.confidence).abs() < 0.01);
        let static_clip = &models["control_static_clip"];
        assert_eq!(static_clip.motion_rank, 0);
        assert!(boxed.motion_rank >= 2);
        let refused = &models["control_refusal_insufficient"];
        assert!(refused.refusal.is_some());
        assert_eq!(
            subspaces["control_refusal_insufficient"].kind,
            ProjectionSubspaceKind::Refused
        );
    }

    #[test]
    fn whitened_observability_reports_rank_gauge_and_sigma_covariance() {
        let boxed = box_scene();
        let report = observability_from_reprojection(&boxed, 1.0).unwrap();
        assert_eq!(report.observations, boxed.points.len() * 2 * boxed.views.len());
        assert_eq!(report.rank, 6, "full box view set must observe all 6 DOF");
        assert!(report.gauge_basis.is_empty());
        assert!(report.singular_values[0] > report.singular_values[5]);
        assert!(report.condition_number.is_finite() && report.condition_number > 1.0);
        for row in &report.covariance {
            for value in row {
                assert!(value.is_finite());
            }
        }
        // Doubling measurement sigma halves singular values and quadruples
        // the observable covariance without changing rank/condition.
        let doubled = observability_from_reprojection(&boxed, 2.0).unwrap();
        assert_eq!(doubled.rank, report.rank);
        assert!((doubled.condition_number - report.condition_number).abs() < 1.0e-3);
        for index in 0..6 {
            assert!(
                (doubled.singular_values[index] - 0.5 * report.singular_values[index]).abs()
                    < 1.0e-3
            );
        }
        assert!(
            (doubled.covariance[0][0] - 4.0 * report.covariance[0][0]).abs()
                < 4.0 * report.covariance[0][0].abs().max(1.0) * 1.0e-2
        );
        // A single observation must expose a non-empty gauge nullspace.
        let view = look_at([0.0, 1.6, 0.0], [0.0, 1.6, 4.0]);
        let xyz = [0.2, 1.7, 4.0];
        let uv = view.project_perspective(xyz).unwrap();
        let degenerate = CaptureEvidence {
            views: vec![view],
            points: vec![CapturePoint {
                xyz,
                normal: None,
                observations: vec![CaptureObservation { view: 0, uv }],
            }],
        };
        let weak = observability_from_reprojection(&degenerate, 1.0).unwrap();
        assert!(weak.rank < 6, "single point pose must be rank deficient");
        assert!(!weak.gauge_basis.is_empty());
        assert_eq!(weak.gauge_basis.len(), 6 - weak.rank);
        for direction in &weak.gauge_basis {
            let norm: f32 = direction.iter().map(|v| v * v).sum::<f32>().sqrt();
            assert!((norm - 1.0).abs() < 1.0e-3);
        }
        assert!(observability_from_reprojection(&boxed, 0.0).is_err());
    }

    #[test]
    fn planar_homographies_estimate_shared_focal_length() {
        let evidence = planar_scene(true);
        let focal = estimate_focal_from_homographies(&evidence)
            .unwrap()
            .expect("planar focal estimate");
        let expected = 180.0 / (35.0f32.to_radians()).tan();
        assert!(
            (focal - expected).abs() / expected < 0.08,
            "focal {focal} vs {expected}"
        );
        assert!(estimate_focal_from_homographies(&CaptureEvidence::default()).is_err());
        // Orthographic parallel observations are not a calibrated perspective
        // planar capture: either no estimate or far from finite pinhole.
        let ortho = estimate_focal_from_homographies(&orthographic_grid()).unwrap();
        assert!(ortho.is_none(), "near-affine capture must not publish a focal");
        // Plausible estimates must stay inside the declared pinhole bounds.
        let planar_view_width = evidence.views[0].width as f32;
        assert!(focal >= planar_view_width * FOCAL_ESTIMATE_MIN_WIDTH_FRAC);
        assert!(focal <= planar_view_width * FOCAL_ESTIMATE_MAX_WIDTH_FRAC);
    }

    #[test]
    fn closed_form_five_point_returns_essential_candidates() {
        let evidence = box_scene();
        let mut pairs = Vec::new();
        for point in &evidence.points {
            let mut a = None;
            let mut b = None;
            for obs in &point.observations {
                if obs.view == 0 {
                    a = Some(obs.uv);
                }
                if obs.view == 1 {
                    b = Some(obs.uv);
                }
            }
            if let (Some(a), Some(b)) = (a, b) {
                pairs.push((a, b));
            }
        }
        let k1 = camera_intrinsics(&evidence.views[0]);
        let k2 = camera_intrinsics(&evidence.views[1]);
        let norm = |k: [[f64; 3]; 3], uv: [f32; 2]| -> [f64; 2] {
            [
                (uv[0] as f64 - k[0][2]) / k[0][0],
                (uv[1] as f64 - k[1][2]) / k[1][1],
            ]
        };
        let normalized: Vec<([f64; 2], [f64; 2])> = pairs
            .iter()
            .map(|(a, b)| (norm(k1, *a), norm(k2, *b)))
            .collect();
        let five = [
            normalized[0],
            normalized[2],
            normalized[3],
            normalized[6],
            normalized[10],
        ];
        let candidates = five_point_closed_form_candidates(&five);
        assert!(!candidates.is_empty(), "closed-form solver returned no roots");
        assert!(candidates.len() <= 10);
        let mut best = f64::INFINITY;
        let mut best_det = f64::INFINITY;
        for e in &candidates {
            let det = e[0] * (e[4] * e[8] - e[5] * e[7])
                - e[1] * (e[3] * e[8] - e[5] * e[6])
                + e[2] * (e[3] * e[7] - e[4] * e[6]);
            let score = five_point_closed_form_score(e, &normalized);
            if score < best {
                best = score;
                best_det = det;
            }
        }
        let scale = k1[0][0] * k2[0][0];
        assert!(
            (best * scale).sqrt() < 0.5,
            "closed-form best sampson root {:.4} px",
            (best * scale).sqrt()
        );
        assert!(best_det.abs() < 1.0e-6, "best essential determinant {best_det}");
    }

    #[test]
    fn minimal_five_point_essential_solver_recovers_box_pair() {
        let evidence = box_scene();
        let mut pairs = Vec::new();
        for point in &evidence.points {
            let mut a = None;
            let mut b = None;
            for obs in &point.observations {
                if obs.view == 0 {
                    a = Some(obs.uv);
                }
                if obs.view == 1 {
                    b = Some(obs.uv);
                }
            }
            if let (Some(a), Some(b)) = (a, b) {
                pairs.push((a, b));
            }
        }
        assert!(pairs.len() >= 11, "box pair correspondences {}", pairs.len());
        let five = [pairs[0], pairs[2], pairs[3], pairs[6], pairs[10]];
        let e = fit_essential_five_point(&evidence.views[0], &evidence.views[1], &five)
            .expect("five-point essential solution");
        let k1 = camera_intrinsics(&evidence.views[0]);
        let k2 = camera_intrinsics(&evidence.views[1]);
        let norm = |k: [[f64; 3]; 3], uv: [f32; 2]| -> [f64; 2] {
            [
                (uv[0] as f64 - k[0][2]) / k[0][0],
                (uv[1] as f64 - k[1][2]) / k[1][1],
            ]
        };
        let scale = k1[0][0] * k2[0][0];
        for (a, b) in &pairs {
            let error = sampson_sq(&e, norm(k1, *a), norm(k2, *b)) * scale;
            assert!(
                error.sqrt() < 0.5,
                "five-point essential sampson error {:.4} px",
                error.sqrt()
            );
        }
        assert!(fit_essential_five_point(&evidence.views[0], &evidence.views[1], &five[..4]).is_none());
    }

    #[test]
    fn factor_graph_refines_perturbed_poses_and_landmarks() {
        let truth = box_scene();
        let mut dirty = truth.clone();
        let rotate_axis = |v: [f32; 3], y: f32, x: f32| -> [f32; 3] {
            let (sx, cx) = x.sin_cos();
            let (sy, cy) = y.sin_cos();
            let x1 = v[0] * cy + v[2] * sy;
            let z1 = -v[0] * sy + v[2] * cy;
            let y2 = v[1] * cx - z1 * sx;
            let z2 = v[1] * sx + z1 * cx;
            [x1, y2, z2]
        };
        for view in dirty.views.iter_mut().skip(1) {
            view.center[0] += 0.08;
            view.center[1] -= 0.05;
            view.center[2] += 0.06;
            view.right = rotate_axis(view.right, 0.03, -0.02);
            view.up = rotate_axis(view.up, 0.03, -0.02);
            view.forward = rotate_axis(view.forward, 0.03, -0.02);
        }
        for (index, point) in dirty.points.iter_mut().enumerate() {
            let sign = if index % 2 == 0 { 1.0 } else { -1.0 };
            point.xyz[0] += 0.04 * sign;
            point.xyz[1] += 0.03;
            point.xyz[2] -= 0.05;
        }
        let options = FactorGraphOptions::default();
        let (refined, summary) = factor_graph_refine(&dirty, &options).unwrap();
        assert!(summary.refused.is_none());
        assert_eq!(summary.observations, 36);
        assert_eq!(summary.pose_variables, 12);
        assert_eq!(summary.landmark_variables, 36);
        assert_eq!(
            summary.pose_rank, 11,
            "first-view pose + monocular scale gauge leaves 11 observable pose DOF"
        );
        assert_eq!(summary.gauge_dimensions, 7);
        assert!(summary.pose_condition_number.is_finite());
        assert!(
            summary.initial_rms_px > 1.0,
            "perturbation should show initial residual {}",
            summary.initial_rms_px
        );
        assert!(
            summary.final_rms_px < 0.05,
            "factor graph must converge to low residual, got {}",
            summary.final_rms_px
        );
        assert!(summary.final_cost < summary.initial_cost * 1.0e-3);
        assert!(summary.converged || summary.final_rms_px < 0.05);
        // The monocular graph canonicalizes scale by preserving the input
        // landmark RMS radius about the pinned view center; compare truth on
        // the same canonical scale.
        let c0 = truth.views[0].center;
        let radius = |points: &[CapturePoint]| -> f32 {
            let sum: f32 = points
                .iter()
                .map(|p| {
                    (p.xyz[0] - c0[0]).powi(2)
                        + (p.xyz[1] - c0[1]).powi(2)
                        + (p.xyz[2] - c0[2]).powi(2)
                })
                .sum();
            (sum / points.len().max(1) as f32).sqrt()
        };
        let truth_radius = radius(&truth.points);
        let fit_radius = radius(&refined.points);
        let scale = fit_radius / truth_radius;
        for (fit, truth_point) in refined.points.iter().zip(&truth.points) {
            let expected = [
                c0[0] + (truth_point.xyz[0] - c0[0]) * scale,
                c0[1] + (truth_point.xyz[1] - c0[1]) * scale,
                c0[2] + (truth_point.xyz[2] - c0[2]) * scale,
            ];
            let error = ((fit.xyz[0] - expected[0]).powi(2)
                + (fit.xyz[1] - expected[1]).powi(2)
                + (fit.xyz[2] - expected[2]).powi(2))
            .sqrt();
            assert!(
                error < 0.01,
                "landmark error {error} fit {:?} truth {:?} summary {:?}",
                fit.xyz,
                expected,
                summary
            );
        }
        for (fit, truth_view) in refined.views.iter().zip(&truth.views).skip(1) {
            let expected = [
                c0[0] + (truth_view.center[0] - c0[0]) * scale,
                c0[1] + (truth_view.center[1] - c0[1]) * scale,
                c0[2] + (truth_view.center[2] - c0[2]) * scale,
            ];
            let error = ((fit.center[0] - expected[0]).powi(2)
                + (fit.center[1] - expected[1]).powi(2)
                + (fit.center[2] - expected[2]).powi(2))
            .sqrt();
            assert!(error < 0.01, "view center error {error}");
            let facing = fit.forward[0] * truth_view.forward[0]
                + fit.forward[1] * truth_view.forward[1]
                + fit.forward[2] * truth_view.forward[2];
            assert!(facing > 0.999, "view basis error facing {facing}");
        }
        let (_, again) = factor_graph_refine(&dirty, &options).unwrap();
        assert_eq!(again, summary, "factor graph must be deterministic");
        assert!(factor_graph_refine(
            &dirty,
            &FactorGraphOptions {
                sigma_px: 0.0,
                ..options
            }
        )
        .is_err());
    }

    #[test]
    fn landmark_association_merges_across_views_without_duplicate_views() {
        let view = CaptureView {
            center: [0.0, 0.0, 0.0],
            right: [1.0, 0.0, 0.0],
            up: [0.0, 1.0, 0.0],
            forward: [0.0, 0.0, 1.0],
            fov_y: 60.0f32.to_radians(),
            width: 320,
            height: 240,
        };
        let mut view1 = view.clone();
        view1.center = [0.2, 0.0, 0.0];
        let views = vec![view.clone(), view1.clone()];
        let landmarks = [
            [-0.5f32, -0.3, 3.0],
            [0.5, -0.3, 3.0],
            [-0.5, 0.3, 3.0],
            [0.5, 0.3, 3.0],
            [0.0, 0.0, 4.0],
            [0.5, 0.0, 4.5],
        ];
        let mut points = Vec::new();
        for (v, capture_view) in views.iter().enumerate() {
            for (index, xyz) in landmarks.iter().enumerate() {
                let uv = capture_view.project_perspective(*xyz).unwrap();
                let jitter = if (index + v) % 2 == 0 { 0.01 } else { -0.01 };
                points.push(CapturePoint {
                    xyz: [xyz[0] + jitter, xyz[1] - jitter * 0.5, xyz[2] + jitter],
                    normal: Some([0.0, 0.0, 1.0]),
                    observations: vec![CaptureObservation { view: v, uv }],
                });
            }
        }
        let evidence = CaptureEvidence { views, points };
        let (associated, summary) =
            associate_capture_landmarks(&evidence, &LandmarkAssociationOptions::default())
                .unwrap();
        assert_eq!(summary.input_points, 12);
        assert_eq!(summary.output_landmarks, 6);
        assert_eq!(summary.linked_landmarks, 6);
        assert_eq!(summary.max_views_per_landmark, 2);
        assert!(summary.max_association_distance_m > 0.0);
        for point in &associated.points {
            assert_eq!(point.observations.len(), 2);
            let mut views: Vec<usize> = point.observations.iter().map(|o| o.view).collect();
            views.sort_unstable();
            assert_eq!(views, vec![0, 1], "one point per view per landmark");
        }
        let (_refined, report) =
            factor_graph_refine(&associated, &FactorGraphOptions::default()).unwrap();
        assert_eq!(report.pose_variables, 6);
        assert_eq!(report.expected_pose_rank, 5);
        assert!(report.final_rms_px < report.initial_rms_px);
        assert!(associate_capture_landmarks(
            &evidence,
            &LandmarkAssociationOptions {
                radius_m: 0.0,
                ..Default::default()
            }
        )
        .is_err());
    }

    #[test]
    fn landmark_association_rejects_reprojection_inconsistent_pairs() {
        let view = CaptureView {
            center: [0.0, 0.0, 0.0],
            right: [1.0, 0.0, 0.0],
            up: [0.0, 1.0, 0.0],
            forward: [0.0, 0.0, 1.0],
            fov_y: 60.0f32.to_radians(),
            width: 320,
            height: 240,
        };
        let mut view1 = view.clone();
        view1.center = [0.1, 0.0, 0.0];
        let xyz = [0.0f32, 0.0, 3.0];
        let uv0 = view.project_perspective(xyz).unwrap();
        let uv1 = view1.project_perspective(xyz).unwrap();
        let evidence = CaptureEvidence {
            views: vec![view, view1],
            points: vec![
                CapturePoint {
                    xyz,
                    normal: Some([0.0, 0.0, 1.0]),
                    observations: vec![CaptureObservation { view: 0, uv: uv0 }],
                },
                CapturePoint {
                    xyz: [xyz[0] + 0.005, xyz[1], xyz[2]],
                    normal: Some([0.0, 0.0, 1.0]),
                    observations: vec![CaptureObservation {
                        view: 1,
                        uv: [uv1[0] + 80.0, uv1[1]],
                    }],
                },
            ],
        };
        let (strict, strict_summary) = associate_capture_landmarks(
            &evidence,
            &LandmarkAssociationOptions::default(),
        )
        .unwrap();
        assert_eq!(strict.points.len(), 2, "inconsistent pixel pair must not merge");
        assert_eq!(strict_summary.linked_landmarks, 0);
        assert!(strict_summary.reprojection_rejections > 0);
        let (permissive, permissive_summary) = associate_capture_landmarks(
            &evidence,
            &LandmarkAssociationOptions {
                reprojection_tol_px: 0.0,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(permissive.points.len(), 1);
        assert_eq!(permissive_summary.linked_landmarks, 1);
        assert_eq!(permissive_summary.reprojection_rejections, 0);
        assert!(associate_capture_landmarks(
            &evidence,
            &LandmarkAssociationOptions {
                reprojection_tol_px: -1.0,
                ..Default::default()
            }
        )
        .is_err());
    }

    #[test]
    fn factor_graph_rolling_shutter_model_recovers_perturbed_poses() {
        let truth = box_scene();
        let readout_s = 0.02f64;
        let frame_s = FACTOR_GRAPH_DEFAULT_FRAME_S as f64;
        let mut rolling = truth.clone();
        for point in &mut rolling.points {
            for obs in &mut point.observations {
                let view = &truth.views[obs.view];
                let mut uv = view.project_perspective(point.xyz).unwrap();
                for _ in 0..4 {
                    let row_fraction = (uv[1] as f64 / view.height.max(1) as f64).clamp(0.0, 1.0);
                    let Some((neighbor, alpha)) =
                        fg_rolling_neighbor(obs.view, truth.views.len(), row_fraction, readout_s, frame_s)
                    else {
                        break;
                    };
                    let effective =
                        fg_interpolate_pose(view, &truth.views[neighbor], alpha);
                    uv = effective.project_perspective(point.xyz).unwrap();
                }
                obs.uv = uv;
            }
        }
        let options = FactorGraphOptions {
            rolling_shutter_readout_s: readout_s as f32,
            rolling_shutter_frame_s: frame_s as f32,
            outlier_threshold_px: 0.0,
            huber_delta_px: 0.0,
            max_iterations: 30,
            ..Default::default()
        };
        let (_, global_summary) = factor_graph_refine(
            &rolling,
            &FactorGraphOptions {
                rolling_shutter_readout_s: 0.0,
                ..options.clone()
            },
        )
        .unwrap();
        assert_eq!(global_summary.rolling_shutter_observations, 0);
        assert!(global_summary.final_rms_px > 0.1, "global rms {}", global_summary.final_rms_px);
        let (refined, summary) = factor_graph_refine(&rolling, &options).unwrap();
        assert!(summary.rolling_shutter_observations > 0);
        assert_eq!(summary.rolling_shutter_observations, summary.observations);
        assert!(
            summary.final_rms_px < global_summary.final_rms_px * 0.5,
            "rolling rms {} vs global {}",
            summary.final_rms_px,
            global_summary.final_rms_px
        );
        assert!(
            summary.final_rms_px < 0.05,
            "rolling rms {} (global {})",
            summary.final_rms_px,
            global_summary.final_rms_px
        );
        // Determinism and parameter validation.
        let (_, again) = factor_graph_refine(&rolling, &options).unwrap();
        assert_eq!(summary, again);
        assert_eq!(refined.views.len(), truth.views.len());
        assert!(factor_graph_refine(
            &rolling,
            &FactorGraphOptions {
                rolling_shutter_readout_s: -0.01,
                ..options.clone()
            }
        )
        .is_err());
        assert!(factor_graph_refine(
            &rolling,
            &FactorGraphOptions {
                rolling_shutter_frame_s: 0.0,
                ..options
            }
        )
        .is_err());
    }

    #[test]
    fn rolling_shutter_calibration_recovers_readout() {
        let truth = box_scene();
        let readout_truth = 0.02f64;
        let frame_s = FACTOR_GRAPH_DEFAULT_FRAME_S as f64;
        let mut rolling = truth.clone();
        for point in &mut rolling.points {
            for obs in &mut point.observations {
                let view = &truth.views[obs.view];
                let mut uv = view.project_perspective(point.xyz).unwrap();
                for _ in 0..4 {
                    let row_fraction = (uv[1] as f64 / view.height.max(1) as f64).clamp(0.0, 1.0);
                    let Some((neighbor, alpha)) = fg_rolling_neighbor(
                        obs.view,
                        truth.views.len(),
                        row_fraction,
                        readout_truth,
                        frame_s,
                    ) else {
                        break;
                    };
                    let effective = fg_interpolate_pose(view, &truth.views[neighbor], alpha);
                    uv = effective.project_perspective(point.xyz).unwrap();
                }
                obs.uv = uv;
            }
        }
        let options = FactorGraphOptions {
            rolling_shutter_readout_s: 0.0,
            rolling_shutter_frame_s: frame_s as f32,
            max_iterations: 30,
            ..Default::default()
        };
        let calibration = calibrate_factor_graph_rolling_shutter(&rolling, &options).unwrap();
        assert!(
            (calibration.readout_s - readout_truth as f32).abs() < 0.002,
            "readout {} vs {readout_truth}",
            calibration.readout_s
        );
        assert!(calibration.final_cost < calibration.initial_cost * 0.05);
        assert!(calibration.evaluations > 1);
        assert!(calibration.converged);
        let again = calibrate_factor_graph_rolling_shutter(&rolling, &options).unwrap();
        assert_eq!(again, calibration);
        assert!(calibrate_factor_graph_rolling_shutter(
            &rolling,
            &FactorGraphOptions {
                rolling_shutter_frame_s: 0.0,
                ..options.clone()
            }
        )
        .is_err());
        assert!(calibrate_factor_graph_rolling_shutter(
            &rolling,
            &FactorGraphOptions {
                rolling_shutter_readout_s: -0.01,
                ..options
            }
        )
        .is_err());
    }

    #[test]
    fn factor_graph_joint_radial_variable_recovers_k1_in_schur() {
        let base = box_scene();
        let k1_truth = 0.08f64;
        let mut distorted = base.clone();
        for point in &mut distorted.points {
            for obs in &mut point.observations {
                let view = &base.views[obs.view];
                let k = camera_intrinsics(view);
                let cx = 0.5 * view.width as f64;
                let cy = 0.5 * view.height as f64;
                let nx = (obs.uv[0] as f64 - cx) / k[0][0];
                let ny = (obs.uv[1] as f64 - cy) / k[1][1];
                let factor = 1.0 + k1_truth * (nx * nx + ny * ny);
                obs.uv = [
                    (cx + (obs.uv[0] as f64 - cx) * factor) as f32,
                    (cy + (obs.uv[1] as f64 - cy) * factor) as f32,
                ];
            }
        }
        let options = FactorGraphOptions {
            radial_k1: 0.0,
            optimize_radial_k1: true,
            outlier_threshold_px: 0.0,
            huber_delta_px: 0.0,
            max_iterations: 20,
            ..Default::default()
        };
        let (_, summary) = factor_graph_refine(&distorted, &options).unwrap();
        assert_eq!(summary.intrinsics_variables, 1);
        assert_eq!(summary.expected_pose_rank, 12);
        assert_eq!(summary.pose_rank, 12, "joint radial Schur rank");
        assert!(
            (summary.calibrated_radial_k1 - k1_truth as f32).abs() < 0.02,
            "joint k1 {} vs {k1_truth}",
            summary.calibrated_radial_k1
        );
        assert!(
            summary.final_rms_px < 0.1,
            "joint radial rms {}",
            summary.final_rms_px
        );
        assert!(summary.refused.is_none(), "refused: {:?}", summary.refused);
        let fixed = FactorGraphOptions {
            optimize_radial_k1: false,
            ..options.clone()
        };
        let (_, fixed_summary) = factor_graph_refine(&distorted, &fixed).unwrap();
        assert_eq!(fixed_summary.intrinsics_variables, 0);
        assert_eq!(fixed_summary.calibrated_radial_k1, 0.0);
        assert!(fixed_summary.final_rms_px > summary.final_rms_px * 3.0);
        // Both intrinsics variables can be refined together.
        let joint = FactorGraphOptions {
            optimize_focal_scale: true,
            ..options
        };
        let (_, joint_summary) = factor_graph_refine(&distorted, &joint).unwrap();
        assert_eq!(joint_summary.intrinsics_variables, 2);
        assert_eq!(joint_summary.expected_pose_rank, 13);
        assert_eq!(joint_summary.pose_rank, 13, "joint focal+radial rank");
        assert!(joint_summary.final_rms_px < 0.1);
    }

    #[test]
    fn factor_graph_joint_focal_variable_recovers_scale_in_schur() {
        let base = box_scene();
        let focal_truth = 1.12f64;
        let k1 = 0.08f64;
        let mut distorted = base.clone();
        for point in &mut distorted.points {
            for obs in &mut point.observations {
                let view = &base.views[obs.view];
                let k = camera_intrinsics(view);
                let cx = 0.5 * view.width as f64;
                let cy = 0.5 * view.height as f64;
                let nx = (obs.uv[0] as f64 - cx) / k[0][0];
                let ny = (obs.uv[1] as f64 - cy) / k[1][1];
                let factor = focal_truth * (1.0 + k1 * (nx * nx + ny * ny));
                obs.uv = [
                    (cx + (obs.uv[0] as f64 - cx) * factor) as f32,
                    (cy + (obs.uv[1] as f64 - cy) * factor) as f32,
                ];
            }
        }
        let options = FactorGraphOptions {
            focal_scale: 1.0,
            radial_k1: k1 as f32,
            optimize_focal_scale: true,
            outlier_threshold_px: 0.0,
            huber_delta_px: 0.0,
            max_iterations: 20,
            ..Default::default()
        };
        let (_, summary) = factor_graph_refine(&distorted, &options).unwrap();
        assert_eq!(summary.intrinsics_variables, 1);
        assert_eq!(summary.expected_pose_rank, 12);
        assert_eq!(summary.pose_rank, 12, "joint focal Schur rank");
        assert!(
            (summary.calibrated_focal_scale - focal_truth as f32).abs() < 0.05,
            "joint focal {} vs {focal_truth}",
            summary.calibrated_focal_scale
        );
        assert!(summary.final_rms_px < 0.1, "joint focal rms {}", summary.final_rms_px);
        assert!(summary.refused.is_none(), "refused: {:?}", summary.refused);
        let fixed = FactorGraphOptions {
            optimize_focal_scale: false,
            ..options
        };
        let (_, fixed_summary) = factor_graph_refine(&distorted, &fixed).unwrap();
        assert_eq!(fixed_summary.intrinsics_variables, 0);
        assert_eq!(fixed_summary.calibrated_focal_scale, 1.0);
        assert!(fixed_summary.final_rms_px > summary.final_rms_px * 5.0);
    }

    #[test]
    fn intrinsics_calibration_recovers_focal_and_radial_distortion() {
        let base = box_scene();
        let focal_truth = 1.12f64;
        let k1_truth = 0.08f64;
        let mut distorted = base.clone();
        for point in &mut distorted.points {
            for obs in &mut point.observations {
                let view = &base.views[obs.view];
                let k = camera_intrinsics(view);
                let cx = 0.5 * view.width as f64;
                let cy = 0.5 * view.height as f64;
                let nx = (obs.uv[0] as f64 - cx) / k[0][0];
                let ny = (obs.uv[1] as f64 - cy) / k[1][1];
                let factor = focal_truth * (1.0 + k1_truth * (nx * nx + ny * ny));
                obs.uv = [
                    (cx + (obs.uv[0] as f64 - cx) * factor) as f32,
                    (cy + (obs.uv[1] as f64 - cy) * factor) as f32,
                ];
            }
        }
        let options = FactorGraphOptions {
            outlier_threshold_px: 0.0,
            huber_delta_px: 0.0,
            max_iterations: 20,
            ..Default::default()
        };
        let calibration = calibrate_factor_graph_intrinsics(&distorted, &options).unwrap();
        assert!(calibration.final_cost < calibration.initial_cost * 0.01);
        assert!(
            (calibration.focal_scale - focal_truth as f32).abs() < 0.03,
            "focal {} vs {focal_truth}",
            calibration.focal_scale
        );
        assert!(
            (calibration.radial_k1 - k1_truth as f32).abs() < 0.03,
            "k1 {} vs {k1_truth}",
            calibration.radial_k1
        );
        assert!(calibration.evaluations > 1);
        assert!(calibration.converged);
        let again = calibrate_factor_graph_intrinsics(&distorted, &options).unwrap();
        assert_eq!(again, calibration);
        assert!(calibrate_factor_graph_intrinsics(
            &distorted,
            &FactorGraphOptions {
                focal_scale: 0.0,
                ..options
            }
        )
        .is_err());
    }

    #[test]
    fn factor_graph_loop_factor_closes_pose_gap() {
        let truth = box_scene();
        let ra = fg_basis_matrix(&truth.views[0]);
        let rb = fg_basis_matrix(&truth.views[2]);
        let mut rel = [[0.0f64; 3]; 3];
        for i in 0..3 {
            for j in 0..3 {
                for k in 0..3 {
                    rel[i][j] += ra[k][i] * rb[k][j];
                }
            }
        }
        let rot = fg_rotvec_from_matrix(rel);
        let delta = [
            truth.views[2].center[0] as f64 - truth.views[0].center[0] as f64,
            truth.views[2].center[1] as f64 - truth.views[0].center[1] as f64,
            truth.views[2].center[2] as f64 - truth.views[0].center[2] as f64,
        ];
        let local = [
            ra[0][0] * delta[0] + ra[1][0] * delta[1] + ra[2][0] * delta[2],
            ra[0][1] * delta[0] + ra[1][1] * delta[1] + ra[2][1] * delta[2],
            ra[0][2] * delta[0] + ra[1][2] * delta[1] + ra[2][2] * delta[2],
        ];
        let loop_factor = FactorGraphLoopFactor {
            view_a: 0,
            view_b: 2,
            relative_rotation: [rot[0] as f32, rot[1] as f32, rot[2] as f32],
            relative_translation: [local[0] as f32, local[1] as f32, local[2] as f32],
            weight: 1000.0,
            switchable: false,
        };
        let mut dirty = truth.clone();
        dirty.views[2] = fg_apply_pose(
            &truth.views[2],
            &[0.03, -0.02, 0.01, 0.08, -0.05, 0.04],
        );
        let options = FactorGraphOptions {
            outlier_threshold_px: 0.0,
            ..Default::default()
        };
        let (_, no_loop) = factor_graph_refine(&dirty, &options).unwrap();
        let (refined_loop, with_loop) =
            factor_graph_refine_with_loops(&dirty, &options, &[loop_factor]).unwrap();
        assert!(no_loop.loop_cost == 0.0);
        assert!(
            with_loop.loop_cost < 1.0e-6,
            "loop cost {}",
            with_loop.loop_cost
        );
        let center_error = ((refined_loop.views[2].center[0] - truth.views[2].center[0]).powi(2)
            + (refined_loop.views[2].center[1] - truth.views[2].center[1]).powi(2)
            + (refined_loop.views[2].center[2] - truth.views[2].center[2]).powi(2))
        .sqrt();
        assert!(center_error < 0.05, "loop-closed view center error {center_error}");
        assert!(with_loop.final_rms_px < 0.1);
        let mut invalid = loop_factor;
        invalid.view_b = 9;
        assert!(factor_graph_refine_with_loops(&dirty, &options, &[invalid]).is_err());
        invalid = loop_factor;
        invalid.view_b = 0;
        assert!(factor_graph_refine_with_loops(&dirty, &options, &[invalid]).is_err());
        invalid = loop_factor;
        invalid.weight = -1.0;
        assert!(factor_graph_refine_with_loops(&dirty, &options, &[invalid]).is_err());
    }

    #[test]
    fn switchable_loop_factor_rejects_false_closure_constraint() {
        let truth = box_scene();
        let mut dirty = truth.clone();
        dirty.views[2] = fg_apply_pose(
            &truth.views[2],
            &[0.03, -0.02, 0.01, 0.08, -0.05, 0.04],
        );
        let options = FactorGraphOptions {
            outlier_threshold_px: 0.0,
            ..Default::default()
        };
        let false_loop = FactorGraphLoopFactor {
            view_a: 0,
            view_b: 2,
            relative_rotation: [0.0, 0.0, 0.0],
            relative_translation: [4.0, -3.0, 2.0],
            weight: 1000.0,
            switchable: true,
        };
        let (no_loop, base) = factor_graph_refine(&dirty, &options).unwrap();
        let (with_false, summary) = factor_graph_refine_with_loops(
            &dirty,
            &options,
            &[false_loop],
        )
        .unwrap();
        assert_eq!(summary.loops_switched_off, 1);
        assert!(base.final_rms_px < 0.1, "base final rms {}", base.final_rms_px);
        assert!(summary.final_rms_px < base.final_rms_px + 0.05);
        let drift = ((with_false.views[2].center[0] - no_loop.views[2].center[0]).powi(2)
            + (with_false.views[2].center[1] - no_loop.views[2].center[1]).powi(2)
            + (with_false.views[2].center[2] - no_loop.views[2].center[2]).powi(2))
        .sqrt();
        assert!(drift < 0.02, "false switchable loop shifted pose by {drift}");
    }

    #[test]
    fn factor_graph_incremental_smoothing_refines_growing_view_prefix() {
        let evidence = box_scene();
        let options = FactorGraphOptions::default();
        let (incremental, steps) =
            factor_graph_refine_incremental(&evidence, &options, &[2, 1]).unwrap();
        assert_eq!(steps.len(), 2);
        assert_eq!(steps[0].cumulative_views, 2);
        assert_eq!(steps[1].cumulative_views, 3);
        assert!(steps[0].observability_ok);
        assert!(steps[1].observability_ok);
        assert!(steps[1].final_rms_px < 0.1, "incremental rms {}", steps[1].final_rms_px);
        assert_eq!(incremental.views.len(), 3);
        // Deterministic repeat.
        let (_, steps_again) =
            factor_graph_refine_incremental(&evidence, &options, &[2, 1]).unwrap();
        assert_eq!(steps, steps_again);
        // Final prefix matches batch quality on the same box scene.
        let (_, batch) = factor_graph_refine(&evidence, &options).unwrap();
        assert!(batch.final_rms_px < 0.1);
        assert!(factor_graph_refine_incremental(&evidence, &options, &[]).is_err());
        assert!(factor_graph_refine_incremental(&evidence, &options, &[1, 1]).is_err());
        assert!(factor_graph_refine_incremental(&evidence, &options, &[2, 2]).is_err());
    }

    #[test]
    fn robust_view_localization_rejects_gross_outliers() {
        let evidence = box_scene();
        let mut correspondences = Vec::new();
        for point in &evidence.points {
            for obs in &point.observations {
                if obs.view == 1 {
                    correspondences.push((
                        [
                            point.xyz[0] as f64,
                            point.xyz[1] as f64,
                            point.xyz[2] as f64,
                        ],
                        [obs.uv[0] as f64, obs.uv[1] as f64],
                    ));
                }
            }
        }
        let true_count = correspondences.len();
        assert!(true_count >= 6, "box view correspondences {true_count}");
        for index in 0..8 {
            let (xyz, uv) = correspondences[index];
            correspondences.push((xyz, [uv[0] + 60.0, uv[1] - 45.0]));
        }
        let behind = [
            (evidence.views[1].center[0] - evidence.views[1].forward[0]) as f64,
            (evidence.views[1].center[1] - evidence.views[1].forward[1]) as f64,
            (evidence.views[1].center[2] - evidence.views[1].forward[2]) as f64,
        ];
        correspondences.push((behind, [320.0, 180.0]));
        let initial = fg_apply_pose(
            &evidence.views[1],
            &[0.05, -0.04, 0.03, 0.06, -0.05, 0.04],
        );
        let (localized, all_residuals, inliers) =
            fg_localize_view_robust(&initial, &correspondences, 1.0, 0.0, 2.0)
                .expect("robust localization with gross outliers");
        assert_eq!(all_residuals.len(), correspondences.len());
        assert_eq!(inliers.len(), true_count, "true inliers retained");
        assert!(inliers.iter().all(|r| *r <= 2.0));
        assert_eq!(
            all_residuals.len() - inliers.len(),
            9,
            "gross and unprojectable outliers rejected"
        );
        let center_error = ((localized.center[0] - evidence.views[1].center[0]).powi(2)
            + (localized.center[1] - evidence.views[1].center[1]).powi(2)
            + (localized.center[2] - evidence.views[1].center[2]).powi(2))
        .sqrt();
        assert!(center_error < 0.05, "localized center error {center_error}");
        let inlier_rms =
            (inliers.iter().map(|r| (*r as f64) * (*r as f64)).sum::<f64>()
                / inliers.len().max(1) as f64)
                .sqrt();
        assert!(inlier_rms < 0.1, "localized inlier rms {inlier_rms}");
    }

    #[test]
    fn factor_graph_holdout_localizes_whole_view_without_leak() {
        let evidence = box_scene();
        let report = evaluate_factor_graph_holdout(
            &evidence,
            &FactorGraphOptions::default(),
            3,
            2,
        )
        .unwrap();
        assert_eq!(report.train_views, 2);
        assert_eq!(report.heldout_views, 1);
        assert_eq!(report.heldout_localized, 1);
        assert_eq!(report.heldout_skipped, 0);
        assert_eq!(report.leak_observations, 0);
        assert!(report.heldout_observations >= 6);
        assert_eq!(
            report.heldout_inlier_observations,
            report.heldout_observations
        );
        assert_eq!(report.heldout_outlier_observations, 0);
        assert_eq!(report.heldout_inlier_fraction, 1.0);
        assert!(
            report.heldout_inlier_rms_px < 0.1,
            "inlier rms {}",
            report.heldout_inlier_rms_px
        );
        assert!(
            report.heldout_rms_px < 0.1,
            "heldout rms {} train {:?}",
            report.heldout_rms_px,
            report.train_refused
        );
        assert!(report.refused.is_none());
        let mut tampered = evidence.clone();
        for point in &mut tampered.points {
            for obs in &mut point.observations {
                if obs.view == 2 {
                    obs.uv[0] += 25.0;
                }
            }
        }
        let bad = evaluate_factor_graph_holdout(
            &tampered,
            &FactorGraphOptions::default(),
            3,
            2,
        )
        .unwrap();
        assert_eq!(bad.leak_observations, 0);
        assert!(
            bad.heldout_rms_px > report.heldout_rms_px * 5.0,
            "tampered heldout rms {}",
            bad.heldout_rms_px
        );
        assert!(evaluate_factor_graph_holdout(
            &evidence,
            &FactorGraphOptions::default(),
            1,
            0
        )
        .is_err());
        assert!(evaluate_factor_graph_holdout(
            &evidence,
            &FactorGraphOptions::default(),
            3,
            3
        )
        .is_err());
    }

    #[test]
    fn factor_graph_radial_model_fits_known_distortion() {
        let base = box_scene();
        let k1 = 0.1f64;
        let mut distorted = base.clone();
        for point in &mut distorted.points {
            for obs in &mut point.observations {
                let view = &base.views[obs.view];
                let k = camera_intrinsics(view);
                let cx = 0.5 * view.width as f64;
                let cy = 0.5 * view.height as f64;
                let nx = (obs.uv[0] as f64 - cx) / k[0][0];
                let ny = (obs.uv[1] as f64 - cy) / k[1][1];
                let factor = 1.0 + k1 * (nx * nx + ny * ny);
                obs.uv = [
                    (cx + (obs.uv[0] as f64 - cx) * factor) as f32,
                    (cy + (obs.uv[1] as f64 - cy) * factor) as f32,
                ];
            }
        }
        let radial = FactorGraphOptions {
            radial_k1: k1 as f32,
            outlier_threshold_px: 0.0,
            ..Default::default()
        };
        let (_, fit) = factor_graph_refine(&distorted, &radial).unwrap();
        assert!(
            fit.final_rms_px < 0.1,
            "radial model rms {}",
            fit.final_rms_px
        );
        let (_, pinhole) = factor_graph_refine(
            &distorted,
            &FactorGraphOptions {
                outlier_threshold_px: 0.0,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(
            pinhole.final_rms_px > fit.final_rms_px * 5.0,
            "radial {} vs pinhole {}",
            fit.final_rms_px,
            pinhole.final_rms_px
        );
        assert!(factor_graph_refine(
            &distorted,
            &FactorGraphOptions {
                radial_k1: f32::NAN,
                ..Default::default()
            }
        )
        .is_err());
    }

    #[test]
    fn factor_graph_prunes_singular_landmarks_and_track_outliers() {
        let mut evidence = box_scene();
        let uv = evidence.views[0].project_perspective([2.0, 1.0, 3.5]).unwrap();
        evidence.points.push(CapturePoint {
            xyz: [2.0, 1.0, 3.5],
            normal: None,
            observations: vec![CaptureObservation { view: 0, uv }],
        });
        let bad = evidence.points[0]
            .observations
            .iter_mut()
            .find(|obs| obs.view == 1)
            .unwrap();
        bad.uv[0] += 60.0;
        let options = FactorGraphOptions {
            outlier_threshold_px: 2.0,
            max_outlier_fraction: 0.3,
            ..Default::default()
        };
        let (refined, summary) = factor_graph_refine(&evidence, &options).unwrap();
        assert!(summary.pruned_landmarks >= 1, "single-view landmark dropped");
        assert!(refined.points.len() < evidence.points.len());
        assert!(summary.outlier_observations >= 1);
        assert!(
            summary.final_rms_px < 0.5,
            "retained inlier rms {}",
            summary.final_rms_px
        );
        assert!(
            summary.refused.is_none(),
            "refused after outlier removal: {:?}",
            summary.refused
        );
        assert!(factor_graph_refine(
            &evidence,
            &FactorGraphOptions {
                huber_delta_px: -1.0,
                ..Default::default()
            }
        )
        .is_err());
        assert!(factor_graph_refine(
            &evidence,
            &FactorGraphOptions {
                outlier_threshold_px: -1.0,
                ..Default::default()
            }
        )
        .is_err());
    }

    #[test]
    fn prune_sparse_views_drops_unsupported_views_and_remaps() {
        let mut evidence = box_scene();
        let orphan = evidence.views[0].clone();
        evidence.views.push(orphan);
        let (pruned, summary) = prune_sparse_views(&evidence, 1).unwrap();
        assert_eq!(summary.input_views, 4);
        assert_eq!(summary.kept_views, 3);
        assert_eq!(summary.dropped_views, 1);
        assert_eq!(summary.kept_points, evidence.points.len());
        assert!(pruned
            .points
            .iter()
            .all(|point| point.observations.iter().all(|obs| obs.view < 3)));
        let (_, coarse) = prune_sparse_views(&evidence, 100).unwrap();
        assert_eq!(coarse.kept_views, 0);
        assert_eq!(coarse.kept_points, 0);
    }

    #[test]
    fn factor_graph_refuses_rank_deficient_duplicate_views() {
        let base = box_scene();
        let view0 = base.views[0].clone();
        let views = vec![view0.clone(), view0.clone(), view0.clone()];
        let mut points = Vec::new();
        for point in &base.points {
            let uv = view0.project_perspective(point.xyz).unwrap();
            points.push(CapturePoint {
                xyz: point.xyz,
                normal: point.normal,
                observations: vec![
                    CaptureObservation { view: 0, uv },
                    CaptureObservation { view: 1, uv },
                    CaptureObservation { view: 2, uv },
                ],
            });
        }
        let evidence = CaptureEvidence { views, points };
        let (_refined, report) =
            factor_graph_refine(&evidence, &FactorGraphOptions::default()).unwrap();
        assert!(!report.observability_ok, "report {report:?}");
        assert!(report.refused.as_deref().is_some_and(|reason| reason.contains("observability refused")));
        assert!(report.depth_observable_landmarks < report.multiview_landmarks);
    }

    #[test]
    fn factor_graph_refuses_gauge_unobservable_single_view_landmarks() {
        let mut evidence = box_scene();
        for point in &mut evidence.points {
            point.observations.truncate(1);
        }
        let (out, summary) = factor_graph_refine(&evidence, &FactorGraphOptions::default()).unwrap();
        assert_eq!(out, evidence);
        let refusal = summary.refused.expect("single-view landmarks must be refused");
        assert!(refusal.contains(">=2 views"));
        assert_eq!(summary.pose_rank, 0);
        assert_eq!(summary.iterations, 0);
    }

    #[test]
    fn projection_hypotheses_omit_multiview_families_on_single_view() {
        let single = rank_projection_hypotheses(&planar_scene(false)).unwrap();
        assert!(!single.is_empty(), "single-view capture must retain fit families");
        assert!(
            single.iter().all(|h| !matches!(
                h.kind,
                ProjectionModelKind::Perspective
                    | ProjectionModelKind::Fundamental
                    | ProjectionModelKind::Essential
            )),
            "single view must not fit multi-view epipolar/perspective families: {single:?}"
        );
        assert!(single.iter().all(|h| h.train_rms_px.is_finite()
            && h.heldout_rms_px.is_finite()
            && h.train_rms_px < 100.0
            && h.heldout_rms_px < 100.0));
        assert!(single.iter().any(|h| h.selected));
        let kinds: Vec<_> = single.iter().map(|h| h.kind).collect();
        let boot = bootstrap_projection_hypotheses(&planar_scene(false), 4, 11).unwrap();
        assert_eq!(boot.iter().map(|b| b.kind).collect::<Vec<_>>(), kinds);
        assert!(boot.iter().all(|b| b.mean_heldout_rms_px.is_finite()
            && b.ci95_low_px.is_finite()
            && b.ci95_high_px.is_finite()
            && b.ci95_low_px <= b.mean_heldout_rms_px
            && b.mean_heldout_rms_px <= b.ci95_high_px));
    }

    #[test]
    fn projection_subspace_declines_full3d_without_observability_witness() {
        let mut model = assess_capture(&box_scene()).unwrap();
        assert!(model.full3d_observable, "box scene is observable 3D");
        assert_eq!(
            ProjectionSubspace::from_model(&model).kind,
            ProjectionSubspaceKind::Full3D
        );
        model.views = 1;
        model.depth_spread_ratio = 0.0;
        model.baseline_ratio = 0.0;
        model.full3d_observable = false;
        let subspace = ProjectionSubspace::from_model(&model);
        assert_eq!(subspace.kind, ProjectionSubspaceKind::OrthogonalExtrusion);
    }

    #[test]
    fn projection_hypotheses_rank_perspective_affine_and_homography_with_holdout() {
        // Perspective 3D box: calibrated pinhole exact; held-out residual small.
        let boxed = rank_projection_hypotheses(&box_scene()).unwrap();
        assert_eq!(boxed[0].kind, ProjectionModelKind::Perspective);
        assert!(boxed[0].selected);
        assert!(boxed[0].heldout_rms_px < 0.05, "heldout={}", boxed[0].heldout_rms_px);
        assert!(boxed.iter().any(|h| h.kind == ProjectionModelKind::AffineOrthographic));
        assert!(boxed.iter().any(|h| h.kind == ProjectionModelKind::PlanarHomography));
        let fundamental = boxed
            .iter()
            .find(|h| h.kind == ProjectionModelKind::Fundamental)
            .expect("fundamental hypothesis present");
        let essential = boxed
            .iter()
            .find(|h| h.kind == ProjectionModelKind::Essential)
            .expect("essential hypothesis present");
        assert!(essential.heldout_rms_px < 0.1, "essential heldout {}", essential.heldout_rms_px);
        assert!(
            fundamental.heldout_rms_px < 0.1,
            "fundamental heldout {}",
            fundamental.heldout_rms_px
        );
        // Orthographic grid: scaled-orthographic affine fits held-out exactly.
        let ortho = rank_projection_hypotheses(&orthographic_grid()).unwrap();
        assert_eq!(ortho[0].kind, ProjectionModelKind::AffineOrthographic);
        assert!(ortho[0].heldout_rms_px < 0.05, "heldout={}", ortho[0].heldout_rms_px);
        assert!(ortho[0].train_rms_px < 0.05);
        // Planar perspective scene: homography fits planar observations too;
        // selection remains ranked and deterministic.
        let planar = rank_projection_hypotheses(&planar_scene(true)).unwrap();
        assert_eq!(planar.len(), 5);
        let homography = planar
            .iter()
            .find(|h| h.kind == ProjectionModelKind::PlanarHomography)
            .unwrap();
        assert!(homography.train_rms_px < 0.1, "h train={}", homography.train_rms_px);
        let again = rank_projection_hypotheses(&planar_scene(true)).unwrap();
        assert_eq!(planar, again);
        let boots = bootstrap_projection_hypotheses(&box_scene(), 8, 7).unwrap();
        let pb = boots
            .iter()
            .find(|b| b.kind == ProjectionModelKind::Perspective)
            .expect("perspective bootstrap");
        assert_eq!(pb.resamples, 8);
        assert!(pb.mean_heldout_rms_px.is_finite());
        assert!(pb.ci95_low_px <= pb.ci95_high_px);
        assert_eq!(boots.len(), 5, "bootstrap must cover all five hypothesis kinds");
        assert!(boots.iter().any(|b| b.kind == ProjectionModelKind::Essential));
        let again_boots = bootstrap_projection_hypotheses(&box_scene(), 8, 7).unwrap();
        assert_eq!(boots, again_boots);
        assert!(bootstrap_projection_hypotheses(&CaptureEvidence::default(), 4, 1).is_err());
        assert!(rank_projection_hypotheses(&CaptureEvidence::default()).is_err());
    }

    #[test]
    fn projection_subspace_selects_planar_extrusion_and_full_3d() {
        let planar = assess_capture(&planar_scene(false)).unwrap();
        let planar_sub = ProjectionSubspace::from_model(&planar);
        assert_eq!(planar_sub.kind, ProjectionSubspaceKind::Planar, "{planar:?}");
        assert!(planar_sub.plane_normal[2].abs() > 0.9, "{:?}", planar_sub.plane_normal);
        assert_ne!(planar_sub.kind, ProjectionSubspaceKind::Refused);

        let moving = assess_capture(&planar_scene(true)).unwrap();
        let extrusion = ProjectionSubspace::from_model(&moving);
        assert_eq!(
            extrusion.kind,
            ProjectionSubspaceKind::OrthogonalExtrusion,
            "{moving:?}"
        );
        assert!(extrusion.extrusion_axis[0].abs() > 0.9, "{:?}", extrusion.extrusion_axis);
        assert!(extrusion.extrusion_axis[2].abs() < 0.2, "{:?}", extrusion.extrusion_axis);

        let ortho = assess_capture(&orthographic_grid()).unwrap();
        let layered = ProjectionSubspace::from_model(&ortho);
        assert_eq!(
            layered.kind,
            ProjectionSubspaceKind::OrthogonalExtrusion,
            "{ortho:?}"
        );

        let boxed = assess_capture(&box_scene()).unwrap();
        let full = ProjectionSubspace::from_model(&boxed);
        assert_eq!(full.kind, ProjectionSubspaceKind::Full3D, "{boxed:?}");

        let empty = assess_capture(&CaptureEvidence::default()).unwrap();
        let refused = ProjectionSubspace::from_model(&empty);
        assert_eq!(refused.kind, ProjectionSubspaceKind::Refused);
        assert_eq!(refused.confidence, 0.0);
    }

    #[test]
    fn perspective_box_has_finite_center_and_full_rank() {
        let model = assess_capture(&box_scene()).unwrap();
        assert!(model.refusal.is_none(), "{:?}", model.refusal);
        assert!(model.center_w > 0.7, "center_w={}", model.center_w);
        assert_eq!(model.plane_rank, 3);
        assert_eq!(model.geometry_rank, 3);
        assert!(model.motion_rank >= 2);
        assert!(model.incidence_rms_m < 1.0e-2, "incidence={}", model.incidence_rms_m);
        assert!(model.motor_closure < 1.0e-3, "closure={}", model.motor_closure);
        assert_eq!(model.pose_observability_rank, 6);
        assert!(model.pose_min_singular_value > 0.0);
        assert!(model.pose_condition_number.is_finite() && model.pose_condition_number >= 1.0);
        assert!(model.route_translation_m > 0.0 && model.route_rotation_rad.is_finite());
        assert!(model.confidence > 0.5, "confidence={}", model.confidence);
        let observability = model
            .whitened_observability
            .as_ref()
            .expect("capture carries whitened observability");
        assert_eq!(observability.rank, 6);
        assert!(observability.gauge_basis.is_empty());
        assert!(observability.condition_number.is_finite());
        assert_eq!(observability.provenance, Origin::Inferred);
        assert_eq!(
            model.projection_hypotheses.first().map(|h| h.kind),
            Some(ProjectionModelKind::Perspective)
        );
        assert_eq!(model.provenance, Origin::Inferred);
    }

    #[test]
    fn planar_orthographic_scene_prefers_ideal_center() {
        let model = assess_capture(&orthographic_grid()).unwrap();
        assert!(model.refusal.is_none(), "{:?}", model.refusal);
        assert!(model.center_w < 0.3, "center_w={}", model.center_w);
        assert_eq!(model.plane_rank, 1);
        assert_eq!(model.geometry_rank, 3);
        assert!(model.depth_observability > 0.9);
    }

    #[test]
    fn repeated_point_observations_are_pose_rank_deficient() {
        let view = look_at([0.0, 1.6, 0.0], [0.0, 1.6, 4.0]);
        let uv = view.project_perspective([0.0, 1.6, 4.0]).unwrap();
        let points = (0..6)
            .map(|_| CapturePoint {
                xyz: [0.0, 1.6, 4.0],
                normal: None,
                observations: vec![CaptureObservation { view: 0, uv }],
            })
            .collect();
        let evidence = CaptureEvidence {
            views: vec![view],
            points,
        };
        let model = assess_capture(&evidence).unwrap();
        assert!(model.refusal.is_none());
        assert!(model.pose_observability_rank < 6, "rank={}", model.pose_observability_rank);
        assert_eq!(model.pose_condition_number, 0.0);
        assert!(model.pose_min_singular_value >= 0.0);
    }

    #[test]
    fn assessment_round_trips_through_bundle_section_bytes() {
        let model = assess_capture(&box_scene()).unwrap();
        let encoded = encode_assessment(&model).unwrap();
        let decoded = decode_assessment(&encoded).unwrap();
        assert_eq!(decoded, model);
        let subspace = ProjectionSubspace::from_model(&decoded);
        assert_eq!(subspace.kind, ProjectionSubspaceKind::Full3D);
        assert_eq!(ASSESSMENT_SECTION, "observed/assessment");
    }

    #[test]
    fn insufficient_evidence_refuses() {
        let evidence = CaptureEvidence::default();
        let model = assess_capture(&evidence).unwrap();
        assert!(model.refusal.is_some());
        assert_eq!(model.confidence, 0.0);
        let evidence = CaptureEvidence {
            views: vec![CaptureView {
                center: [0.0; 3],
                right: [1.0, 0.0, 0.0],
                up: [0.0, 1.0, 0.0],
                forward: [0.0, 0.0, 1.0],
                fov_y: 1.0,
                width: 100,
                height: 100,
            }],
            points: vec![CapturePoint {
                xyz: [0.0, 0.0, 2.0],
                normal: None,
                observations: vec![CaptureObservation {
                    view: 0,
                    uv: [50.0, 50.0],
                }],
            }],
        };
        let model = assess_capture(&evidence).unwrap();
        assert!(model.refusal.as_deref().unwrap().contains("insufficient"));
    }

    #[test]
    fn motor_maps_canonical_ray_to_world_ray() {
        let view = look_at([2.0, 1.5, 0.0], [2.0, 1.5, 4.5]);
        let motor = view_motor(&view).unwrap();
        let local_ray = Line3::through([0.0; 3], [0.0, 0.0, 1.0]).unwrap();
        let world = motor.transform_line(&local_ray).unwrap();
        let expected = Line3::through(view.center, add(view.center, view.forward)).unwrap();
        assert!(world.distance_to_point(add(view.center, scale(view.forward, 3.0))) < 1.0e-3);
        assert!(world.distance_to_point(add(view.center, scale(expected.unit_direction(), 2.0))) < 1.0e-3);
        let u = world.unit_direction();
        let dot = u[0] * view.forward[0] + u[1] * view.forward[1] + u[2] * view.forward[2];
        assert!(dot.abs() > 0.999, "dot={dot}");
    }

    #[test]
    fn malformed_missing_pose_depth_and_evidence_refuse_without_panic() {
        let base = box_scene();
        let model = assess_capture(&base).unwrap();
        assert!(model.refusal.is_none());

        // Missing view references refuse across every consume path.
        let mut missing_view = base.clone();
        missing_view.points[0].observations[0].view = 99;
        assert!(assess_capture(&missing_view).is_err());
        assert!(observability_from_reprojection(&missing_view, 1.0).is_err());
        assert!(
            associate_capture_landmarks(&missing_view, &LandmarkAssociationOptions::default())
                .is_err()
        );
        assert!(factor_graph_refine(&missing_view, &FactorGraphOptions::default()).is_err());

        // Non-finite or non-unit pose/point/uv/normal evidence refuses.
        let mut bad = base.clone();
        bad.points[0].xyz = [f32::NAN, 0.0, 0.0];
        assert!(assess_capture(&bad).is_err());
        let mut bad = base.clone();
        bad.points[0].observations[0].uv[1] = f32::INFINITY;
        assert!(assess_capture(&bad).is_err());
        let mut bad = base.clone();
        bad.points[0].normal = Some([2.0, 0.0, 0.0]);
        assert!(assess_capture(&bad).is_err());
        assert!(observability_from_reprojection(&base, 0.0).is_err());
        assert!(
            associate_capture_landmarks(
                &base,
                &LandmarkAssociationOptions {
                    max_members: 0,
                    ..LandmarkAssociationOptions::default()
                }
            )
            .is_err()
        );
        assert!(
            factor_graph_refine(&CaptureEvidence::default(), &FactorGraphOptions::default())
                .is_err()
        );

        // Zero/constant view pose/extent/fov refuses without panic.
        for mutate in [
            (|view: &mut CaptureView| view.center[0] = f32::NAN) as fn(&mut CaptureView),
            |view: &mut CaptureView| view.right = [2.0, 0.0, 0.0],
            |view: &mut CaptureView| view.fov_y = 0.0,
            |view: &mut CaptureView| view.width = 0,
            |view: &mut CaptureView| view.height = 0,
        ] {
            let mut bad = base.clone();
            mutate(&mut bad.views[0]);
            assert!(bad.views[0].validate().is_err());
            assert!(assess_capture(&bad).is_err());
            assert!(view_motor(&bad.views[0]).is_none());
        }

        // Missing normals are lawful (no plane evidence, no panic).
        let mut no_normals = base.clone();
        for point in &mut no_normals.points {
            point.normal = None;
        }
        let model = assess_capture(&no_normals).unwrap();
        assert_eq!(model.plane_rank, 0);
        assert!(model.refusal.is_none());

        // Missing/empty point evidence is an explicit refusal, not a panic.
        let empty_points = CaptureEvidence {
            views: base.views.clone(),
            points: Vec::new(),
        };
        let refused = assess_capture(&empty_points).unwrap();
        assert!(refused.refusal.is_some());
        assert_eq!(refused.confidence, 0.0);

        // Constant-depth monocular field: zero depth spread, never Full3D.
        let view = look_at([0.0, 1.5, 0.0], [0.0, 1.5, 4.0]);
        let mut flat_points = Vec::new();
        for ix in 0..3 {
            for iy in 0..2 {
                let xyz = [ix as f32 - 1.0, iy as f32 * 0.5, 4.5];
                let uv = view.project_perspective(xyz).unwrap();
                flat_points.push(CapturePoint {
                    xyz,
                    normal: Some([0.0, 0.0, 1.0]),
                    observations: vec![CaptureObservation { view: 0, uv }],
                });
            }
        }
        let flat = CaptureEvidence {
            views: vec![view],
            points: flat_points,
        };
        let flat_model = assess_capture(&flat).unwrap();
        assert_eq!(flat_model.depth_spread_ratio, 0.0);
        assert!(!flat_model.full3d_observable);
        assert_ne!(
            ProjectionSubspace::from_model(&flat_model).kind,
            ProjectionSubspaceKind::Full3D
        );
    }

    #[test]
    fn legacy_capture_assessment_decodes_with_additive_defaults_and_truncation_refuses() {
        let model = assess_capture(&box_scene()).unwrap();
        let encoded = encode_assessment(&model).unwrap();
        let mut value: serde_json::Value = serde_json::from_slice(&encoded).unwrap();
        let object = value.as_object_mut().unwrap();
        for key in [
            "plane_normal",
            "motion_axis",
            "depth_spread_ratio",
            "baseline_ratio",
            "multi_view_tracks",
            "full3d_observable",
            "whitened_observability",
            "projection_hypotheses",
            "projection_hypothesis_bootstrap",
            "estimated_focal_px",
        ] {
            assert!(object.remove(key).is_some(), "missing additive key {key}");
        }
        let legacy_bytes = serde_json::to_vec(&value).unwrap();
        let decoded = decode_assessment(&legacy_bytes).unwrap();
        assert_eq!(decoded.views, model.views);
        assert_eq!(decoded.plane_normal, [0.0; 3]);
        assert_eq!(decoded.motion_axis, [0.0; 3]);
        assert!(!decoded.full3d_observable);
        assert_eq!(decoded.depth_spread_ratio, 0.0);
        assert!(decoded.projection_hypotheses.is_empty());
        assert!(decoded.projection_hypothesis_bootstrap.is_empty());
        assert!(decoded.whitened_observability.is_none());
        assert!(decoded.estimated_focal_px.is_none());

        for cut in [0, 1, encoded.len() / 2, encoded.len() - 1] {
            assert!(decode_assessment(&encoded[..cut]).is_err());
        }
        assert!(decode_assessment(b"{}").is_err());
        assert!(decode_assessment(b"not json").is_err());
    }
}
