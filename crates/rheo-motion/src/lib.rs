//! Track classification and agency labelling.
//!
//! A mover is a mode on the one support, not a per-object world. The
//! classifier names motion form (static, translation, periodic) from measured
//! samples. Agency is never inferred from motion alone: `agent` requires an
//! intervention record. Observed never upgrades; inference is labelled.

use rheo_evidence::{Motion, Provenance};
use serde::{Deserialize, Serialize};

/// One measured track sample in world metres.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TrackSample {
    pub t: f32,
    pub xyz: [f32; 3],
}

/// Measured motion form.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MotionClass {
    Static,
    Translation,
    Periodic { period_s: f32 },
    Unknown,
}

impl Default for MotionClass {
    fn default() -> Self {
        MotionClass::Unknown
    }
}

/// Classification result.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Classification {
    pub class: MotionClass,
    pub speed_m_s: f32,
    pub confidence: f32,
}

/// Evidence that a mover responds to intervention.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AgencyEvidence {
    None,
    Intervention { count: usize },
}

/// Classify a track from measured samples.
pub fn classify(samples: &[TrackSample]) -> Classification {
    if samples.len() < 4 {
        return Classification {
            class: MotionClass::Unknown,
            speed_m_s: 0.0,
            confidence: 0.0,
        };
    }
    let mut ordered = samples.to_vec();
    ordered.sort_by(|left, right| left.t.total_cmp(&right.t));
    let duration = (ordered.last().unwrap().t - ordered[0].t).max(1.0e-6);
    let path: f32 = ordered
        .windows(2)
        .map(|pair| {
            let delta = [
                pair[1].xyz[0] - pair[0].xyz[0],
                pair[1].xyz[1] - pair[0].xyz[1],
                pair[1].xyz[2] - pair[0].xyz[2],
            ];
            (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt()
        })
        .sum();
    let speed = path / duration;
    if speed < 0.01 {
        return Classification {
            class: MotionClass::Static,
            speed_m_s: speed,
            confidence: (1.0 - speed / 0.01).clamp(0.0, 1.0),
        };
    }
    // Periodic: uniform zero crossings of the dominant coordinate about its
    // mean. Period = twice the mean half-period.
    let mut best_period = None;
    let mut best_confidence = 0.0f32;
    for axis in 0..3 {
        let mean =
            ordered.iter().map(|sample| sample.xyz[axis]).sum::<f32>() / ordered.len() as f32;
        let values: Vec<f32> = ordered
            .iter()
            .map(|sample| sample.xyz[axis] - mean)
            .collect();
        let mut crossings = Vec::new();
        for index in 1..values.len() {
            if (values[index - 1] <= 0.0 && values[index] > 0.0)
                || (values[index - 1] >= 0.0 && values[index] < 0.0)
            {
                let span = values[index] - values[index - 1];
                let fraction = if span.abs() > 1.0e-9 {
                    (-values[index - 1] / span).clamp(0.0, 1.0)
                } else {
                    0.5
                };
                crossings.push(
                    ordered[index - 1].t + fraction * (ordered[index].t - ordered[index - 1].t),
                );
            }
        }
        if crossings.len() < 4 {
            continue;
        }
        let intervals: Vec<f32> = crossings.windows(2).map(|pair| pair[1] - pair[0]).collect();
        let mean_interval = intervals.iter().sum::<f32>() / intervals.len() as f32;
        if mean_interval <= 1.0e-6 {
            continue;
        }
        let variance = intervals
            .iter()
            .map(|interval| (interval - mean_interval).powi(2))
            .sum::<f32>()
            / intervals.len() as f32;
        let variation = variance.sqrt() / mean_interval;
        if variation < 0.25 {
            let confidence = (1.0 - variation / 0.25).clamp(0.0, 1.0);
            if confidence > best_confidence {
                best_confidence = confidence;
                best_period = Some(2.0 * mean_interval);
            }
        }
    }
    // A body that makes net linear progress is translating, even if it crosses
    // its own mean on the way (a guard weaving down a corridor). Periodicity is
    // reserved for motion that does not go anywhere — a bob, a flicker, a
    // patrol that returns. Form first; the zero-crossing test is only the
    // fallback when the path has no net direction.
    let displacement = {
        let first = ordered.first().unwrap().xyz;
        let last = ordered.last().unwrap().xyz;
        let delta = [last[0] - first[0], last[1] - first[1], last[2] - first[2]];
        (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt()
    };
    let linearity = if path > 1.0e-6 {
        displacement / path
    } else {
        0.0
    };
    if displacement > 0.1 && linearity > 0.8 {
        return Classification {
            class: MotionClass::Translation,
            speed_m_s: speed,
            confidence: linearity.clamp(0.0, 1.0),
        };
    }
    if let Some(period) = best_period {
        return Classification {
            class: MotionClass::Periodic { period_s: period },
            speed_m_s: speed,
            confidence: best_confidence,
        };
    }
    Classification {
        class: MotionClass::Unknown,
        speed_m_s: speed,
        confidence: 0.0,
    }
}

/// Agency class from motion form plus intervention evidence.
pub fn agency(class: MotionClass, evidence: AgencyEvidence) -> &'static str {
    match (class, evidence) {
        (MotionClass::Static, _) => "static",
        (MotionClass::Unknown, _) => "unknown",
        (_, AgencyEvidence::Intervention { count }) if count > 0 => "agent",
        _ => "animating_asset",
    }
}

/// Build a schema `Motion` record. The class string is the agency label.
pub fn to_motion(track: u32, classification: &Classification, evidence: AgencyEvidence) -> Motion {
    Motion {
        track,
        period_s: match classification.class {
            MotionClass::Periodic { period_s } => Some(period_s),
            _ => None,
        },
        class: agency(classification.class, evidence).into(),
        confidence: classification.confidence,
        provenance: Provenance::Inferred,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(x: impl Fn(f32) -> f32, seconds: f32) -> Vec<TrackSample> {
        (0..=((seconds / 0.1) as usize))
            .map(|index| {
                let t = index as f32 * 0.1;
                TrackSample {
                    t,
                    xyz: [x(t), 0.0, 0.0],
                }
            })
            .collect()
    }

    #[test]
    fn static_translation_and_periodic_are_distinguished() {
        assert_eq!(classify(&track(|_| 0.0, 6.0)).class, MotionClass::Static);
        assert_eq!(
            classify(&track(|t| 2.0 * t, 3.0)).class,
            MotionClass::Translation
        );
        let periodic = classify(&track(
            |t| (2.0 * std::f32::consts::PI * t / 2.0).sin(),
            6.0,
        ));
        match periodic.class {
            MotionClass::Periodic { period_s } => {
                assert!((period_s - 2.0).abs() < 0.1, "{period_s}");
            }
            other => panic!("expected periodic, got {other:?}"),
        }
    }

    #[test]
    fn agency_requires_intervention() {
        let periodic = classify(&track(
            |t| (2.0 * std::f32::consts::PI * t / 2.0).sin(),
            6.0,
        ));
        assert_eq!(
            agency(periodic.class, AgencyEvidence::None),
            "animating_asset"
        );
        assert_eq!(
            agency(periodic.class, AgencyEvidence::Intervention { count: 1 }),
            "agent"
        );
        assert_eq!(
            agency(
                MotionClass::Static,
                AgencyEvidence::Intervention { count: 1 }
            ),
            "static"
        );
    }
}
