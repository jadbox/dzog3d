//! Evidence-Constrained Relational Synthesis (ECRS).
//!
//! The generator is an inverse projection: multi-view evidence fixes a small
//! family, the renderer is the forward model, and a held-out view decides.
//! The evidence record is committed at `evidence/film-run-ecrs.json`; nothing
//! here reads the source footage or re-runs SfM.
//!
//! Provenance is explicit. `Observed` is measured from the SfM record;
//! `Inferred` is a relation between observations; `Hypothesized` is a lawful
//! prior where the evidence is silent; `Unknown` is not guessed.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;

pub const EVIDENCE_JSON: &str = include_str!("../evidence/film-run-ecrs.json");

#[derive(Clone, Debug, Deserialize)]
pub struct Evidence {
    pub source: String,
    pub window: String,
    pub gauge: Gauge,
    pub camera: CameraEvidence,
    pub family: BTreeMap<String, Measured>,
    pub relations: Vec<Relation>,
    pub holdout: Holdout,
    pub points: Vec<EvidencePoint>,
    pub poses: Vec<Pose>,
    #[serde(default)]
    pub holdout_posts: Vec<Post>,
    #[serde(default)]
    pub facade: Option<FacadeEvidence>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct FacadeEvidence {
    pub right: FacadeLine,
    pub left: FacadeLine,
    pub roof: Verdict,
}

#[derive(Clone, Debug, Deserialize)]
pub struct FacadeLine {
    pub a: f32,
    pub b: f32,
    pub fit_bins: usize,
    pub holdout_n: usize,
    pub median_m: f32,
    pub p90_m: f32,
    pub verdict: String,
    #[serde(default)]
    pub note: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Gauge {
    pub scale_m_per_unit: f32,
    pub camera_height_m: f32,
}

#[derive(Clone, Debug, Deserialize)]
pub struct CameraEvidence {
    pub focal_px: f32,
    pub width: u32,
    pub height: u32,
    pub fov_h_deg: f32,
    pub fov_v_deg: f32,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Measured {
    pub value: serde_json::Value,
    pub provenance: String,
    #[serde(default)]
    pub uncertainty: f32,
    #[serde(default)]
    pub note: String,
}

impl Measured {
    pub fn number(&self) -> f32 {
        self.value.as_f64().unwrap_or(0.0) as f32
    }

    pub fn numbers(&self) -> Vec<f32> {
        self.value
            .as_array()
            .map(|values| {
                values
                    .iter()
                    .filter_map(serde_json::Value::as_f64)
                    .map(|value| value as f32)
                    .collect()
            })
            .unwrap_or_default()
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Relation {
    pub kind: String,
    pub value: String,
    pub provenance: String,
    #[serde(default)]
    pub support: usize,
    #[serde(default)]
    pub note: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Holdout {
    pub ground: Verdict,
    pub posts: Verdict,
    pub roof: Verdict,
    pub wall_single_plane: Verdict,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Verdict {
    #[serde(default)]
    pub median_m: f32,
    #[serde(default)]
    pub p90_m: f32,
    #[serde(default)]
    pub x_error_m: f32,
    #[serde(default)]
    pub x_fit: f32,
    #[serde(default)]
    pub radius_error_m: f32,
    #[serde(default)]
    pub points: usize,
    pub verdict: String,
    #[serde(default)]
    pub note: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct EvidencePoint {
    pub xyz: [f32; 3],
    pub rgb: [u8; 3],
    pub split: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Pose {
    pub name: String,
    pub split: String,
    pub c: [f32; 3],
    pub yaw_deg: f32,
    pub pitch_deg: f32,
    #[serde(rename = "R")]
    pub r: Vec<Vec<f32>>,
    pub t: [f32; 3],
}

#[derive(Clone, Debug, Deserialize)]
pub struct Post {
    pub x: f32,
    pub z: f32,
    pub r: f32,
}

pub fn evidence() -> &'static Evidence {
    static EVIDENCE: OnceLock<Evidence> = OnceLock::new();
    EVIDENCE.get_or_init(|| {
        serde_json::from_str(EVIDENCE_JSON).expect("the committed ECRS evidence record is valid")
    })
}

/// The measured family. Every field names its provenance above.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Family {
    pub post_half_span: f32,
    pub post_radius: f32,
    pub wall_offset: f32,
    pub wall_height: f32,
    pub roof_height: f32,
    pub path_width: f32,
    pub bench_top: f32,
    pub camera_height: f32,
    pub yaw_deg: f32,
    pub pitch_deg: f32,
    pub fov_deg: f32,
}

impl Family {
    /// Read the family from the evidence record. Missing entries are a
    /// programming error, not a licence to invent a constant.
    pub fn measured() -> Self {
        let evidence = evidence();
        let number = |name: &str| {
            evidence
                .family
                .get(name)
                .unwrap_or_else(|| panic!("evidence family is missing {name}"))
                .number()
        };
        Self {
            post_half_span: number("post_half_span_m"),
            post_radius: number("post_radius_m"),
            wall_offset: number("wall_offset_m"),
            wall_height: number("wall_height_m"),
            roof_height: number("roof_underside_m"),
            path_width: number("path_width_m"),
            bench_top: number("bench_top_m"),
            camera_height: number("camera_height_m"),
            yaw_deg: number("yaw_deg"),
            pitch_deg: number("pitch_deg"),
            fov_deg: evidence.camera.fov_v_deg,
        }
    }

    pub fn observed_posts(&self) -> Vec<f32> {
        evidence()
            .family
            .get("post_z_observed_m")
            .map(Measured::numbers)
            .unwrap_or_default()
    }

    pub fn hypothesized_posts(&self) -> Vec<f32> {
        evidence()
            .family
            .get("post_z_hypothesized_m")
            .map(Measured::numbers)
            .unwrap_or_default()
    }

    pub fn provenance(&self, name: &str) -> &str {
        evidence()
            .family
            .get(name)
            .map(|measured| measured.provenance.as_str())
            .unwrap_or("Unknown")
    }

    /// Hard evidence bounds for the self-tuning proposer. A candidate outside
    /// these is not a lawful projection of the evidence.
    pub fn bounds(&self) -> Vec<(&'static str, f32, f32)> {
        let evidence = evidence();
        let uncertainty = |name: &str| {
            evidence
                .family
                .get(name)
                .map(|measured| measured.uncertainty)
                .unwrap_or(0.0)
        };
        vec![
            ("fov_deg", self.fov_deg - 2.0, self.fov_deg + 2.0),
            (
                "yaw_deg",
                self.yaw_deg - uncertainty("yaw_deg"),
                self.yaw_deg + uncertainty("yaw_deg"),
            ),
            (
                "pitch_deg",
                self.pitch_deg - uncertainty("pitch_deg"),
                self.pitch_deg + uncertainty("pitch_deg"),
            ),
            ("camera_height", 1.43, 1.75),
            ("post_half_span", 1.30, 1.60),
            (
                "wall_offset",
                self.wall_offset - uncertainty("wall_offset_m"),
                self.wall_offset + uncertainty("wall_offset_m"),
            ),
            (
                "roof_height",
                self.roof_height - uncertainty("roof_underside_m"),
                self.roof_height + uncertainty("roof_underside_m"),
            ),
            (
                "path_width",
                self.path_width - uncertainty("path_width_m"),
                self.path_width + uncertainty("path_width_m"),
            ),
        ]
    }
}

/// One measured relation, with its tolerance and verdict. The self-tuner's
/// scalar IoU is not the gate: these are the per-relation residuals.
#[derive(Clone, Debug)]
pub struct RelationResidual {
    pub relation: &'static str,
    pub value: Option<f32>,
    pub unit: &'static str,
    pub tolerance: f32,
    pub verdict: &'static str,
    pub provenance: &'static str,
}

pub fn relation_residuals() -> Vec<RelationResidual> {
    let gate = holdout_gate();
    let evidence = evidence();
    let facade_right = evidence.facade.as_ref().map(|facade| facade.right.median_m);
    vec![
        RelationResidual {
            relation: "ground",
            value: Some(gate.ground_median),
            unit: "m median",
            tolerance: 0.30,
            verdict: if gate.ground_median <= 0.30 {
                "PASS"
            } else {
                "FAIL"
            },
            provenance: "Observed",
        },
        RelationResidual {
            relation: "posts x",
            value: Some(gate.post_x_error),
            unit: "m max",
            tolerance: 0.20,
            verdict: if gate.post_x_error <= 0.20 {
                "PASS"
            } else {
                "FAIL"
            },
            provenance: "Observed",
        },
        RelationResidual {
            relation: "posts radius",
            value: Some(gate.post_radius_error),
            unit: "m max",
            tolerance: 0.08,
            verdict: if gate.post_radius_error <= 0.08 {
                "PASS"
            } else {
                "FAIL"
            },
            provenance: "Observed",
        },
        RelationResidual {
            relation: "facade right",
            value: facade_right,
            unit: "m median",
            tolerance: 0.20,
            verdict: facade_right
                .map(|value| if value <= 0.20 { "PASS" } else { "FAIL" })
                .unwrap_or("Unknown"),
            provenance: "Inferred",
        },
        RelationResidual {
            relation: "facade left",
            value: evidence.facade.as_ref().map(|facade| facade.left.median_m),
            unit: "m median",
            tolerance: 0.20,
            verdict: "Unknown",
            provenance: "Unknown",
        },
        RelationResidual {
            relation: "roof underside",
            value: None,
            unit: "m",
            tolerance: 0.20,
            verdict: "Unknown",
            provenance: "Unknown",
        },
    ]
}

/// The held-out verdict. Ground and post errors are recomputed from the
/// committed points, so the gate is visible and not a stored claim.
#[derive(Clone, Debug)]
pub struct Gate {
    pub ground_median: f32,
    pub ground_p90: f32,
    pub ground_points: usize,
    pub post_x_error: f32,
    pub post_radius_error: f32,
    pub roof: String,
    pub wall: String,
    pub right_facade: Option<String>,
    pub left_facade: Option<String>,
    pub passed: bool,
}

pub fn holdout_gate() -> Gate {
    let evidence = evidence();
    let family = Family::measured();
    let mut ground = Vec::new();
    for point in &evidence.points {
        let [x, y, z] = point.xyz;
        if point.split == "holdout" && x.abs() < 2.2 && y.abs() < 0.30 && (1.0..13.0).contains(&z) {
            ground.push(y.abs());
        }
    }
    ground.sort_by(f32::total_cmp);
    let percentile = |fraction: f32| {
        if ground.is_empty() {
            return f32::INFINITY;
        }
        let index = ((ground.len() - 1) as f32 * fraction).round() as usize;
        ground[index]
    };
    let median = percentile(0.5);
    let p90 = percentile(0.9);

    // Hold-out columns are measured directly; their spread against the
    // observed span is the family's test, not a re-fit.
    let posts = &evidence.holdout_posts;
    let post_x_error = posts
        .iter()
        .map(|post| (post.x.abs() - family.post_half_span).abs())
        .fold(0.0f32, f32::max);
    let post_radius_error = posts
        .iter()
        .map(|post| (post.r - family.post_radius).abs())
        .fold(0.0f32, f32::max);
    let roof = if evidence.holdout.roof.verdict == "unknown" {
        "Unknown (no hold-out underside points)".to_string()
    } else {
        format!(
            "{} {:.3} m",
            evidence.holdout.roof.verdict, evidence.holdout.roof.median_m
        )
    };
    let wall = format!(
        "rejected as one plane: fit x={:.2}, hold-out {:.3} m",
        evidence.holdout.wall_single_plane.x_fit, evidence.holdout.wall_single_plane.median_m
    );
    let right_facade = evidence.facade.as_ref().map(|facade| {
        format!(
            "right facade linear {} ({:.3} m median, {} hold-out)",
            facade.right.verdict, facade.right.median_m, facade.right.holdout_n
        )
    });
    let left_facade = evidence.facade.as_ref().map(|facade| {
        format!(
            "left facade {} ({} fit bins)",
            facade.left.verdict, facade.left.fit_bins
        )
    });
    Gate {
        ground_median: median,
        ground_p90: p90,
        ground_points: ground.len(),
        post_x_error,
        post_radius_error,
        roof,
        wall,
        right_facade,
        left_facade,
        passed: p90 <= 0.30 && post_x_error <= 0.20 && post_radius_error <= 0.08,
    }
}

/// Appearance classes for relation-aware scoring. These are the frame's
/// material relations, not a pixel copy: bright opening, tan siding, pale
/// weathered timber, dark roof, foliage, other.
pub const CLASSES: usize = 6;
pub const CLASS_NAMES: [&str; CLASSES] =
    ["opening", "siding", "timber", "roof", "foliage", "other"];

pub fn classify(r: f32, g: f32, b: f32) -> usize {
    let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let chroma = r.max(g).max(b) - r.min(g).min(b);
    if luma > 0.56 {
        0
    } else if g > r + 0.010 && g > b + 0.020 {
        4
    } else if luma < 0.16 {
        3
    } else if chroma < 0.075 && luma > 0.32 {
        2
    } else if r > g + 0.008 && (r - b) > 0.040 {
        1
    } else {
        5
    }
}

/// Mean intersection-over-union of the appearance classes, ignoring a class
/// absent from both frames. This asks whether the render has the same
/// relations, not whether it copied the pixels.
pub fn relation_iou(
    reference: &[u8],
    candidate: &[u8],
    width: u32,
    height: u32,
) -> (f32, [f32; CLASSES]) {
    let mut intersection = [0u32; CLASSES];
    let mut union = [0u32; CLASSES];
    let mut reference_count = [0u32; CLASSES];
    let mut candidate_count = [0u32; CLASSES];
    for (a, b) in reference.chunks_exact(4).zip(candidate.chunks_exact(4)) {
        let ca = classify(
            a[0] as f32 / 255.0,
            a[1] as f32 / 255.0,
            a[2] as f32 / 255.0,
        );
        let cb = classify(
            b[0] as f32 / 255.0,
            b[1] as f32 / 255.0,
            b[2] as f32 / 255.0,
        );
        reference_count[ca] += 1;
        candidate_count[cb] += 1;
        if ca == cb {
            intersection[ca] += 1;
        }
        union[ca] += 1;
        if cb != ca {
            union[cb] += 1;
        }
    }
    let total = (width * height).max(1) as f32;
    let mut iou = [0.0f32; CLASSES];
    let mut sum = 0.0;
    let mut used = 0;
    for class in 0..CLASSES {
        let present = reference_count[class] as f32 / total > 0.01
            || candidate_count[class] as f32 / total > 0.01;
        if !present || union[class] == 0 {
            continue;
        }
        iou[class] = intersection[class] as f32 / union[class] as f32;
        sum += iou[class];
        used += 1;
    }
    (if used == 0 { 0.0 } else { sum / used as f32 }, iou)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evidence_loads_and_names_provenance() {
        let evidence = evidence();
        assert_eq!(evidence.camera.width, 960);
        assert!(evidence.poses.len() == 64);
        let family = Family::measured();
        assert!((family.post_half_span - 1.45).abs() < 0.01);
        assert_eq!(family.provenance("post_half_span_m"), "Observed");
        assert_eq!(family.provenance("post_z_hypothesized_m"), "Hypothesized");
    }

    #[test]
    fn holdout_ground_passes_and_wall_is_rejected() {
        let gate = holdout_gate();
        assert!(gate.ground_points > 100);
        assert!(gate.ground_p90 < 0.35);
        assert!(gate.passed, "{gate:?}");
        assert!(gate.wall.starts_with("rejected"));
        assert!(gate.roof.starts_with("Unknown"));
    }

    #[test]
    fn relation_iou_of_identical_frames_is_one() {
        let mut frame = Vec::new();
        for index in 0..64 {
            let value = (index % 5) as u8 * 40;
            frame.extend_from_slice(&[value, value / 2, 20, 255]);
        }
        let (mean, _) = relation_iou(&frame, &frame, 8, 8);
        assert!((mean - 1.0).abs() < 1.0e-6);
    }
}
