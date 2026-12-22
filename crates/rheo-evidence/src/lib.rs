//! Typed evidence for the generator.
//!
//! Evidence is what the footage supports: cameras, points, primitives,
//! appearance statistics and motion hypotheses. A primitive is `Observed`
//! only when it is measured; a fitted or completed surface is `Inferred`
//! or `Hypothesized`. Nothing here is a game record, a frame, or a texture.

use serde::{Deserialize, Serialize};

/// Evidence schema version.
pub const SCHEMA: &str = "ecrs/evidence/1";

/// How a claim is supported.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provenance {
    /// Measured in the source (SfM point, pose, observed pixel statistic).
    Observed,
    /// A relation or surface fitted between observations.
    Inferred,
    /// A lawful prior where the evidence is silent.
    Hypothesized,
    /// Not determined; never invented.
    Unknown,
}

/// Fit or hold-out split.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Split {
    Fit,
    Holdout,
}

/// Pin-hole intrinsics used for projection and held-out reprojection.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CameraIntrinsics {
    pub width: u32,
    pub height: u32,
    pub fx: f32,
    pub fy: f32,
    pub cx: f32,
    pub cy: f32,
}

impl CameraIntrinsics {
    pub fn validate(&self) -> Result<(), String> {
        if self.width == 0 || self.height == 0 {
            return Err("intrinsics: zero size".into());
        }
        if ![self.fx, self.fy, self.cx, self.cy]
            .iter()
            .all(|value| value.is_finite() && *value > 0.0)
        {
            return Err("intrinsics: non-finite or non-positive parameter".into());
        }
        Ok(())
    }
}

/// Metric gauge. The camera height assumption scales every metre.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Gauge {
    pub scale_m_per_unit: f32,
    pub camera_height_m: f32,
}

impl Gauge {
    pub fn validate(&self) -> Result<(), String> {
        if !self.scale_m_per_unit.is_finite() || self.scale_m_per_unit <= 0.0 {
            return Err("gauge: scale must be finite and positive".into());
        }
        if !self.camera_height_m.is_finite() || self.camera_height_m <= 0.0 {
            return Err("gauge: camera height must be finite and positive".into());
        }
        Ok(())
    }
}

/// 6x6 pose covariance as three row-major 3x3 blocks.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PoseCovariance {
    pub rotation: [f32; 9],
    pub translation: [f32; 9],
    pub rotation_translation: [f32; 9],
}

impl PoseCovariance {
    pub fn validate(&self) -> Result<(), String> {
        for value in self
            .rotation
            .iter()
            .chain(self.translation.iter())
            .chain(self.rotation_translation.iter())
        {
            if !value.is_finite() {
                return Err("pose covariance: non-finite value".into());
            }
        }
        Ok(())
    }
}

/// One camera pose. `center` and `quaternion` are world-to-camera.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CameraPose {
    pub name: String,
    pub split: Split,
    pub center: [f32; 3],
    pub quaternion: [f32; 4],
    #[serde(default)]
    pub covariance: Option<PoseCovariance>,
    pub provenance: Provenance,
}

impl CameraPose {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.is_empty() {
            return Err("camera: empty name".into());
        }
        if !self.center.iter().all(|value| value.is_finite())
            || !self.quaternion.iter().all(|value| value.is_finite())
        {
            return Err(format!("camera {}: non-finite pose", self.name));
        }
        let norm = self
            .quaternion
            .iter()
            .map(|value| value * value)
            .sum::<f32>()
            .sqrt();
        if (norm - 1.0).abs() > 1.0e-3 {
            return Err(format!("camera {}: quaternion is not unit", self.name));
        }
        if let Some(covariance) = &self.covariance {
            covariance.validate()?;
        }
        Ok(())
    }

    /// World-to-camera rotation from the stored quaternion.
    pub fn rotation(&self) -> [[f32; 3]; 3] {
        let [w, x, y, z] = self.quaternion;
        [
            [
                1.0 - 2.0 * (y * y + z * z),
                2.0 * (x * y - w * z),
                2.0 * (x * z + w * y),
            ],
            [
                2.0 * (x * y + w * z),
                1.0 - 2.0 * (x * x + z * z),
                2.0 * (y * z - w * x),
            ],
            [
                2.0 * (x * z - w * y),
                2.0 * (y * z + w * x),
                1.0 - 2.0 * (x * x + y * y),
            ],
        ]
    }

    /// Project a world point into this camera. Returns `(u, v, depth)` or
    /// `None` behind the camera. Image bounds are the caller's distinction.
    pub fn project(&self, intrinsics: CameraIntrinsics, xyz: [f32; 3]) -> Option<[f32; 3]> {
        let rotation = self.rotation();
        let delta = [
            xyz[0] - self.center[0],
            xyz[1] - self.center[1],
            xyz[2] - self.center[2],
        ];
        let p = [
            rotation[0][0] * delta[0] + rotation[0][1] * delta[1] + rotation[0][2] * delta[2],
            rotation[1][0] * delta[0] + rotation[1][1] * delta[1] + rotation[1][2] * delta[2],
            rotation[2][0] * delta[0] + rotation[2][1] * delta[1] + rotation[2][2] * delta[2],
        ];
        if p[2] <= 1.0e-6 {
            return None;
        }
        Some([
            intrinsics.fx * p[0] / p[2] + intrinsics.cx,
            intrinsics.fy * p[1] / p[2] + intrinsics.cy,
            p[2],
        ])
    }
}

/// One 2D observation of an evidence point.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EvidenceObservation {
    pub camera: String,
    pub uv: [f32; 2],
}

/// One sparse observed point.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EvidencePoint {
    pub xyz: [f32; 3],
    #[serde(default)]
    pub rgb: [u8; 3],
    /// Row-major 3x3 point covariance, when estimated.
    #[serde(default)]
    pub covariance: Option<[f32; 9]>,
    /// 2D observations, used for BA and held-out reprojection.
    #[serde(default)]
    pub observations: Vec<EvidenceObservation>,
    /// COLMAP mean reprojection error, when available.
    #[serde(default)]
    pub reprojection_error: Option<f32>,
    /// Unit surface normal, when inferred from a signed-distance gradient.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub normal: Option<[f32; 3]>,
    pub provenance: Provenance,
}

/// One fitted structural primitive.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Primitive {
    Plane {
        normal: [f32; 3],
        offset: f32,
        support: usize,
        residual: f32,
        #[serde(default)]
        covariance: Option<Vec<f32>>,
        provenance: Provenance,
    },
    Line {
        origin: [f32; 3],
        direction: [f32; 3],
        support: usize,
        residual: f32,
        #[serde(default)]
        covariance: Option<Vec<f32>>,
        provenance: Provenance,
    },
    Cylinder {
        axis_point: [f32; 3],
        axis_direction: [f32; 3],
        radius: f32,
        support: usize,
        residual: f32,
        /// Measured height interval along the axis.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        height_range: Option<[f32; 2]>,
        /// Fraction of 12 angular bins occupied by inliers.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        angular_coverage: Option<f32>,
        #[serde(default)]
        covariance: Option<Vec<f32>>,
        provenance: Provenance,
    },
}

impl Primitive {
    pub fn provenance(&self) -> Provenance {
        match self {
            Primitive::Plane { provenance, .. }
            | Primitive::Line { provenance, .. }
            | Primitive::Cylinder { provenance, .. } => *provenance,
        }
    }

    pub fn covariance(&self) -> Option<&[f32]> {
        match self {
            Primitive::Plane { covariance, .. }
            | Primitive::Line { covariance, .. }
            | Primitive::Cylinder { covariance, .. } => covariance.as_deref(),
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if let Some(covariance) = self.covariance() {
            if covariance.is_empty() || !covariance.iter().all(|value| value.is_finite()) {
                return Err("primitive: covariance must be finite and non-empty".into());
            }
        }
        match self {
            Primitive::Plane {
                normal,
                offset,
                residual,
                ..
            } => {
                if !normal.iter().all(|value| value.is_finite())
                    || !offset.is_finite()
                    || !residual.is_finite()
                {
                    return Err("plane: non-finite parameter".into());
                }
                let norm = normal.iter().map(|value| value * value).sum::<f32>().sqrt();
                if (norm - 1.0).abs() > 1.0e-3 {
                    return Err("plane: normal is not unit".into());
                }
            }
            Primitive::Line {
                origin,
                direction,
                residual,
                ..
            } => {
                if !origin.iter().all(|value| value.is_finite())
                    || !direction.iter().all(|value| value.is_finite())
                    || !residual.is_finite()
                {
                    return Err("line: non-finite parameter".into());
                }
                let norm = direction
                    .iter()
                    .map(|value| value * value)
                    .sum::<f32>()
                    .sqrt();
                if (norm - 1.0).abs() > 1.0e-3 {
                    return Err("line: direction is not unit".into());
                }
            }
            Primitive::Cylinder {
                axis_point,
                axis_direction,
                radius,
                residual,
                ..
            } => {
                if !axis_point.iter().all(|value| value.is_finite())
                    || !axis_direction.iter().all(|value| value.is_finite())
                    || !radius.is_finite()
                    || *radius <= 0.0
                    || !residual.is_finite()
                {
                    return Err("cylinder: non-finite or non-positive parameter".into());
                }
            }
        }
        Ok(())
    }
}

/// Observed appearance statistics; never a texture.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Appearance {
    pub albedo_srgb: [f32; 3],
    pub material_kind: u32,
    pub roughness: f32,
    /// Normalized direction toward the dominant light, if measured.
    #[serde(default)]
    pub illumination: Option<[f32; 3]>,
    pub provenance: Provenance,
}

/// One motion hypothesis: track, period, agency class.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Motion {
    pub track: u32,
    #[serde(default)]
    pub period_s: Option<f32>,
    /// `static`, `animating_asset`, `agent`, or `unknown`.
    pub class: String,
    pub confidence: f32,
    pub provenance: Provenance,
}

/// The complete evidence record emitted by ingest/fit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Evidence {
    pub schema: String,
    pub source: String,
    pub window: String,
    pub gauge: Gauge,
    #[serde(default)]
    pub intrinsics: Option<CameraIntrinsics>,
    pub cameras: Vec<CameraPose>,
    #[serde(default)]
    pub points: Vec<EvidencePoint>,
    #[serde(default)]
    pub primitives: Vec<Primitive>,
    #[serde(default)]
    pub appearance: Vec<Appearance>,
    #[serde(default)]
    pub motion: Vec<Motion>,
}

impl Evidence {
    pub fn new(source: impl Into<String>, window: impl Into<String>, gauge: Gauge) -> Self {
        Self {
            schema: SCHEMA.into(),
            source: source.into(),
            window: window.into(),
            gauge,
            intrinsics: None,
            cameras: Vec::new(),
            points: Vec::new(),
            primitives: Vec::new(),
            appearance: Vec::new(),
            motion: Vec::new(),
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.schema != SCHEMA {
            return Err(format!(
                "evidence: schema is {:?}, expected {SCHEMA}",
                self.schema
            ));
        }
        if self.source.is_empty() || self.window.is_empty() {
            return Err("evidence: source/window is empty".into());
        }
        self.gauge.validate()?;
        if let Some(intrinsics) = &self.intrinsics {
            intrinsics.validate()?;
        }
        if self.cameras.is_empty() {
            return Err("evidence: no cameras".into());
        }
        let fit = self
            .cameras
            .iter()
            .filter(|camera| camera.split == Split::Fit)
            .count();
        let holdout = self
            .cameras
            .iter()
            .filter(|camera| camera.split == Split::Holdout)
            .count();
        if fit == 0 || holdout == 0 {
            return Err("evidence: both fit and holdout cameras are required".into());
        }
        for camera in &self.cameras {
            camera.validate()?;
        }
        for point in &self.points {
            if !point.xyz.iter().all(|value| value.is_finite()) {
                return Err("evidence: non-finite point".into());
            }
            if let Some(normal) = point.normal {
                let length =
                    (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
                if !normal.iter().all(|value| value.is_finite()) || (length - 1.0).abs() > 1.0e-3 {
                    return Err("evidence: point normal must be finite and unit length".into());
                }
            }
            for observation in &point.observations {
                if observation.camera.is_empty()
                    || !observation.uv.iter().all(|value| value.is_finite())
                {
                    return Err("evidence: malformed point observation".into());
                }
            }
        }
        for primitive in &self.primitives {
            primitive.validate()?;
        }
        for appearance in &self.appearance {
            if !appearance.albedo_srgb.iter().all(|value| value.is_finite())
                || !appearance.roughness.is_finite()
            {
                return Err("evidence: non-finite appearance".into());
            }
        }
        for motion in &self.motion {
            if !motion.confidence.is_finite() || !(0.0..=1.0).contains(&motion.confidence) {
                return Err("evidence: motion confidence outside 0..=1".into());
            }
        }
        Ok(())
    }

    pub fn to_json(&self) -> Result<String, String> {
        self.validate()?;
        serde_json::to_string(self).map_err(|error| error.to_string())
    }

    pub fn from_json(text: &str) -> Result<Self, String> {
        let evidence: Self = serde_json::from_str(text).map_err(|error| error.to_string())?;
        evidence.validate()?;
        Ok(evidence)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pose(name: &str, split: Split) -> CameraPose {
        CameraPose {
            name: name.into(),
            split,
            center: [0.0, 1.6, 0.0],
            quaternion: [1.0, 0.0, 0.0, 0.0],
            covariance: None,
            provenance: Provenance::Observed,
        }
    }

    #[test]
    fn evidence_round_trips_and_requires_both_splits() {
        let mut evidence = Evidence::new(
            "sources/film-run.mp4",
            "2.0-18.0 s at 4 fps",
            Gauge {
                scale_m_per_unit: 0.8369,
                camera_height_m: 1.6,
            },
        );
        evidence.cameras.push(pose("fit", Split::Fit));
        evidence.cameras.push(pose("holdout", Split::Holdout));
        evidence.points.push(EvidencePoint {
            xyz: [0.0, 0.0, 1.0],
            rgb: [120, 110, 100],
            covariance: None,
            observations: vec![EvidenceObservation {
                camera: "frame_0000.png".into(),
                uv: [480.0, 270.0],
            }],
            reprojection_error: Some(0.4),
            normal: None,
            provenance: Provenance::Observed,
        });
        evidence.primitives.push(Primitive::Cylinder {
            axis_point: [1.45, 0.0, 6.0],
            axis_direction: [0.0, 1.0, 0.0],
            radius: 0.30,
            support: 900,
            residual: 0.02,
            height_range: Some([-1.0, 2.0]),
            angular_coverage: Some(1.0),
            covariance: Some(vec![0.01; 6]),
            provenance: Provenance::Inferred,
        });
        let json = evidence.to_json().unwrap();
        assert_eq!(Evidence::from_json(&json).unwrap(), evidence);
    }

    #[test]
    fn a_single_split_is_rejected() {
        let mut evidence = Evidence::new(
            "source",
            "window",
            Gauge {
                scale_m_per_unit: 1.0,
                camera_height_m: 1.6,
            },
        );
        evidence.cameras.push(pose("fit", Split::Fit));
        assert!(evidence.validate().is_err());
    }

    #[test]
    fn non_unit_plane_is_rejected() {
        let plane = Primitive::Plane {
            normal: [0.0, 2.0, 0.0],
            offset: 0.0,
            support: 10,
            residual: 0.1,
            covariance: None,
            provenance: Provenance::Inferred,
        };
        assert!(plane.validate().is_err());
    }

    #[test]
    fn pinhole_projection_matches_the_identity_pose() {
        let camera = CameraPose {
            name: "identity".into(),
            split: Split::Fit,
            center: [0.0; 3],
            quaternion: [1.0, 0.0, 0.0, 0.0],
            covariance: None,
            provenance: Provenance::Observed,
        };
        let intrinsics = CameraIntrinsics {
            width: 640,
            height: 360,
            fx: 500.0,
            fy: 500.0,
            cx: 320.0,
            cy: 180.0,
        };
        let projected = camera.project(intrinsics, [0.0, 0.0, 5.0]).unwrap();
        assert!((projected[0] - 320.0).abs() < 1.0e-4);
        assert!((projected[1] - 180.0).abs() < 1.0e-4);
        assert!((projected[2] - 5.0).abs() < 1.0e-4);
        assert!(camera.project(intrinsics, [0.0, 0.0, -1.0]).is_none());
    }

    #[test]
    fn unknown_provenance_is_explicit() {
        let motion = Motion {
            track: 1,
            period_s: None,
            class: "unknown".into(),
            confidence: 0.0,
            provenance: Provenance::Unknown,
        };
        assert_eq!(motion.provenance, Provenance::Unknown);
    }
}
