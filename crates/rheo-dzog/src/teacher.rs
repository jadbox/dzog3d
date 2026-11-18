//! Isolated field-as-teacher counterfactual dataset (T5.2).
//!
//! Given one field state, the teacher clones it per action, runs the same
//! deterministic GPE rollout, and records `(state, action, response)` tuples
//! relative to a no-action null branch. The output is plain serializable data:
//! no engine hook, no runtime dependency, and no field payload.
//!
//! Every tuple is `Inferred`. The generator never copies or writes `Observed`,
//! and the dataset cannot be used as a runtime input by construction.

use serde::{Deserialize, Serialize};

use crate::gpe::{GpeField, GpeIntegrator};
use crate::provenance::Origin;

pub const TEACHER_SCHEMA: &str = "rheo.teacher/1";

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TeacherState {
    pub energy: f32,
    pub norm: f32,
    pub centroid: [f32; 3],
    pub width: [f32; 3],
    pub digest: u64,
}

impl TeacherState {
    pub fn from_field(field: &GpeField) -> Self {
        Self {
            energy: field.energy(),
            norm: field.norm(),
            centroid: [field.centroid(0), field.centroid(1), field.centroid(2)],
            width: [field.width(0), field.width(1), field.width(2)],
            digest: field.digest(),
        }
    }

    fn is_finite(&self) -> bool {
        self.energy.is_finite()
            && self.norm.is_finite()
            && self.centroid.iter().all(|value| value.is_finite())
            && self.width.iter().all(|value| value.is_finite())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum TeacherAction {
    None,
    Impulse {
        center: [f32; 3],
        sigma: f32,
        amplitude: f32,
    },
    Boost {
        k: [f32; 3],
    },
    Potential {
        center: [f32; 3],
        sigma: f32,
        strength: f32,
    },
}

impl TeacherAction {
    fn validate(&self) -> Result<(), String> {
        match *self {
            Self::None => Ok(()),
            Self::Impulse {
                center,
                sigma,
                amplitude,
            } => {
                if !center.iter().all(|value| value.is_finite())
                    || !sigma.is_finite()
                    || sigma <= 0.0
                    || !amplitude.is_finite()
                {
                    return Err("impulse action is invalid".into());
                }
                Ok(())
            }
            Self::Boost { k } => {
                if !k.iter().all(|value| value.is_finite()) {
                    return Err("boost action is invalid".into());
                }
                Ok(())
            }
            Self::Potential {
                center,
                sigma,
                strength,
            } => {
                if !center.iter().all(|value| value.is_finite())
                    || !sigma.is_finite()
                    || sigma <= 0.0
                    || !strength.is_finite()
                {
                    return Err("potential action is invalid".into());
                }
                Ok(())
            }
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Impulse { .. } => "impulse",
            Self::Boost { .. } => "boost",
            Self::Potential { .. } => "potential",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TeacherResponse {
    pub energy_delta: f32,
    pub norm_delta: f32,
    pub centroid_delta: [f32; 3],
    pub width_delta: [f32; 3],
    pub digest: u64,
}

impl TeacherResponse {
    fn between(branch: &TeacherState, null: &TeacherState) -> Self {
        Self {
            energy_delta: branch.energy - null.energy,
            norm_delta: branch.norm - null.norm,
            centroid_delta: [
                branch.centroid[0] - null.centroid[0],
                branch.centroid[1] - null.centroid[1],
                branch.centroid[2] - null.centroid[2],
            ],
            width_delta: [
                branch.width[0] - null.width[0],
                branch.width[1] - null.width[1],
                branch.width[2] - null.width[2],
            ],
            digest: branch.digest,
        }
    }

    fn is_finite(&self) -> bool {
        self.energy_delta.is_finite()
            && self.norm_delta.is_finite()
            && self
                .centroid_delta
                .iter()
                .chain(&self.width_delta)
                .all(|value| value.is_finite())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TeacherTuple {
    pub state: TeacherState,
    pub action: TeacherAction,
    pub response: TeacherResponse,
    pub branch: u32,
    pub state_origin: Origin,
    pub action_origin: Origin,
    pub response_origin: Origin,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TeacherDataset {
    pub schema: String,
    /// The dataset is an offline artifact only.
    pub offline_only: bool,
    pub steps: u32,
    pub tuples: Vec<TeacherTuple>,
}

impl TeacherDataset {
    pub fn validate(&self) -> Result<(), String> {
        if self.schema != TEACHER_SCHEMA {
            return Err(format!("schema {:?} is not {TEACHER_SCHEMA}", self.schema));
        }
        if !self.offline_only {
            return Err("teacher dataset must be offline_only".into());
        }
        if self.steps == 0 || self.steps > 4_096 {
            return Err("teacher steps must be in 1..=4,096".into());
        }
        if self.tuples.is_empty() {
            return Err("teacher dataset has no tuples".into());
        }
        for tuple in &self.tuples {
            if !tuple.state.is_finite() || !tuple.response.is_finite() {
                return Err("teacher tuple contains a non-finite value".into());
            }
            tuple.action.validate()?;
            for origin in [
                tuple.state_origin,
                tuple.action_origin,
                tuple.response_origin,
            ] {
                if origin == Origin::Observed {
                    return Err("teacher tuples must never write Observed".into());
                }
            }
        }
        if !self
            .tuples
            .iter()
            .any(|tuple| tuple.action == TeacherAction::None)
        {
            return Err("teacher dataset needs a null branch".into());
        }
        Ok(())
    }

    pub fn hash(&self) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        for tuple in &self.tuples {
            fnv_f32(&mut hash, tuple.state.energy);
            fnv_f32(&mut hash, tuple.state.norm);
            for value in tuple.state.centroid.iter().chain(&tuple.state.width) {
                fnv_f32(&mut hash, *value);
            }
            fnv_u64(&mut hash, tuple.state.digest);
            fnv_f32(&mut hash, tuple.response.energy_delta);
            fnv_f32(&mut hash, tuple.response.norm_delta);
            for value in tuple
                .response
                .centroid_delta
                .iter()
                .chain(&tuple.response.width_delta)
            {
                fnv_f32(&mut hash, *value);
            }
            fnv_u64(&mut hash, tuple.response.digest);
        }
        hash
    }
}

fn fnv_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(0x100_0000_01b3);
    }
}

fn fnv_f32(hash: &mut u64, value: f32) {
    fnv_u64(hash, u64::from(value.to_bits()));
}

fn apply_action(field: &mut GpeField, action: &TeacherAction) -> Result<(), String> {
    action.validate()?;
    match *action {
        TeacherAction::None => {}
        TeacherAction::Impulse {
            center,
            sigma,
            amplitude,
        } => {
            let dims = field.config.dims;
            let dx = field.config.dx;
            for index in 0..field.len() {
                let (x, y, z) = field.coords(index);
                let point = [x as f32, y as f32, z as f32];
                let mut r2 = 0.0;
                for axis in 0..3 {
                    if dims[axis] > 1 {
                        let delta = point[axis] * dx[axis] - center[axis];
                        r2 += delta * delta;
                    }
                }
                field.re[index] += amplitude * (-r2 / (2.0 * sigma * sigma)).exp();
            }
        }
        TeacherAction::Boost { k } => field.boost(k),
        TeacherAction::Potential {
            center,
            sigma,
            strength,
        } => {
            let dims = field.config.dims;
            let dx = field.config.dx;
            for index in 0..field.len() {
                let (x, y, z) = field.coords(index);
                let point = [x as f32, y as f32, z as f32];
                let mut r2 = 0.0;
                for axis in 0..3 {
                    if dims[axis] > 1 {
                        let delta = point[axis] * dx[axis] - center[axis];
                        r2 += delta * delta;
                    }
                }
                field.potential[index] += strength * (-r2 / (2.0 * sigma * sigma)).exp();
            }
        }
    }
    Ok(())
}

fn rollout(field: &mut GpeField, steps: usize) -> Result<TeacherState, String> {
    let mut integrator = GpeIntegrator::new(field.len());
    for _ in 0..steps {
        integrator.step(field)?;
    }
    Ok(TeacherState::from_field(field))
}

/// Offline counterfactual dataset from one field state.
pub fn generate_teacher_dataset(
    base: &GpeField,
    actions: &[TeacherAction],
    steps: usize,
) -> Result<TeacherDataset, String> {
    base.validate()?;
    if steps == 0 || steps > 4_096 {
        return Err("teacher steps must be in 1..=4,096".into());
    }
    if actions.is_empty() || actions.len() > 64 {
        return Err("teacher actions must be in 1..=64".into());
    }
    for action in actions {
        action.validate()?;
    }
    let state = TeacherState::from_field(base);
    if !state.is_finite() {
        return Err("base teacher state is not finite".into());
    }
    let mut null_field = base.clone();
    let null = rollout(&mut null_field, steps)?;
    let mut tuples = Vec::with_capacity(actions.len() + 1);
    tuples.push(TeacherTuple {
        state,
        action: TeacherAction::None,
        response: TeacherResponse::between(&null, &null),
        branch: 0,
        state_origin: Origin::Inferred,
        action_origin: Origin::Inferred,
        response_origin: Origin::Inferred,
    });
    for (index, action) in actions.iter().enumerate() {
        let mut branch = base.clone();
        apply_action(&mut branch, action)?;
        let response = rollout(&mut branch, steps)?;
        tuples.push(TeacherTuple {
            state,
            action: *action,
            response: TeacherResponse::between(&response, &null),
            branch: index as u32 + 1,
            state_origin: Origin::Inferred,
            action_origin: Origin::Inferred,
            response_origin: Origin::Inferred,
        });
    }
    let dataset = TeacherDataset {
        schema: TEACHER_SCHEMA.into(),
        offline_only: true,
        steps: steps as u32,
        tuples,
    };
    dataset.validate()?;
    Ok(dataset)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gpe::GpeConfig;

    fn base_field() -> GpeField {
        let config = GpeConfig::new([32, 32, 1], [0.25, 0.25, 0.25], 0.001, 1.0).unwrap();
        let mut field = GpeField::new(config).unwrap();
        field.gaussian([4.0, 4.0, 0.0], 1.0, 1.0);
        field
    }

    fn actions() -> Vec<TeacherAction> {
        vec![
            TeacherAction::Impulse {
                center: [4.0, 4.0, 0.0],
                sigma: 0.5,
                amplitude: 0.2,
            },
            TeacherAction::Boost { k: [0.2, 0.0, 0.0] },
            TeacherAction::Potential {
                center: [6.0, 4.0, 0.0],
                sigma: 0.5,
                strength: 0.1,
            },
        ]
    }

    #[test]
    fn counterfactual_tuples_share_one_state_and_use_the_null_branch() {
        let base = base_field();
        let digest = base.digest();
        let dataset = generate_teacher_dataset(&base, &actions(), 8).unwrap();
        assert_eq!(dataset.tuples.len(), 4);
        assert_eq!(base.digest(), digest, "generation must not mutate the base");
        assert!(
            dataset
                .tuples
                .iter()
                .all(|tuple| tuple.state.digest == dataset.tuples[0].state.digest)
        );
        let null = &dataset.tuples[0];
        assert_eq!(null.action, TeacherAction::None);
        assert_eq!(null.response.energy_delta, 0.0);
        assert!(
            dataset.tuples[1..]
                .iter()
                .any(|tuple| tuple.response.energy_delta.abs() > 1.0e-6)
        );
        let responses: Vec<f32> = dataset.tuples[1..]
            .iter()
            .map(|tuple| tuple.response.energy_delta)
            .collect();
        assert!(responses.windows(2).any(|pair| pair[0] != pair[1]));
    }

    #[test]
    fn every_tuple_is_inferred_and_never_observed() {
        let dataset = generate_teacher_dataset(&base_field(), &actions(), 8).unwrap();
        for tuple in &dataset.tuples {
            for origin in [
                tuple.state_origin,
                tuple.action_origin,
                tuple.response_origin,
            ] {
                assert_eq!(origin, Origin::Inferred);
                assert_ne!(origin, Origin::Observed);
            }
        }
        let mut tampered = dataset;
        tampered.tuples[1].response_origin = Origin::Observed;
        assert!(tampered.validate().is_err());
    }

    #[test]
    fn dataset_is_offline_and_has_no_field_payload() {
        let dataset = generate_teacher_dataset(&base_field(), &actions(), 8).unwrap();
        assert!(dataset.offline_only);
        assert!(dataset.validate().is_ok());
        let json = serde_json::to_string(&dataset).unwrap();
        assert!(json.contains("rheo.teacher/1"));
        assert!(!json.contains("\"re\""));
        assert!(!json.contains("\"config\""));
        assert!(
            json.len() < 10_000,
            "dataset unexpectedly large: {}",
            json.len()
        );
        let back: TeacherDataset = serde_json::from_str(&json).unwrap();
        assert_eq!(back, dataset);
        assert_eq!(back.hash(), dataset.hash());
    }

    #[test]
    fn generation_is_deterministic() {
        let base = base_field();
        let first = generate_teacher_dataset(&base, &actions(), 8).unwrap();
        let second = generate_teacher_dataset(&base, &actions(), 8).unwrap();
        assert_eq!(first, second);
        assert_eq!(first.hash(), second.hash());
    }

    #[test]
    fn invalid_actions_and_rollouts_are_refused() {
        let base = base_field();
        assert!(generate_teacher_dataset(&base, &[], 8).is_err());
        assert!(generate_teacher_dataset(&base, &actions(), 0).is_err());
        assert!(
            generate_teacher_dataset(
                &base,
                &[TeacherAction::Impulse {
                    center: [0.0; 3],
                    sigma: 0.0,
                    amplitude: 1.0,
                }],
                8
            )
            .is_err()
        );
        assert!(
            generate_teacher_dataset(
                &base,
                &[TeacherAction::Boost {
                    k: [f32::NAN, 0.0, 0.0],
                }],
                8
            )
            .is_err()
        );
        assert!(
            generate_teacher_dataset(
                &base,
                &[TeacherAction::Potential {
                    center: [0.0; 3],
                    sigma: 0.5,
                    strength: f32::INFINITY,
                }],
                8
            )
            .is_err()
        );
    }

    #[test]
    fn dataset_cost_stays_under_budget() {
        let base = base_field();
        let actions = actions();
        let mut samples = Vec::with_capacity(20);
        for _ in 0..20 {
            let start = std::time::Instant::now();
            let dataset = generate_teacher_dataset(&base, &actions, 8).unwrap();
            std::hint::black_box(&dataset);
            samples.push(start.elapsed().as_secs_f64() * 1000.0);
        }
        samples.sort_by(f64::total_cmp);
        let p95 = samples[((samples.len() - 1) as f64 * 0.95).round() as usize];
        assert!(p95 < 30.0, "teacher dataset p95 {p95:.3} ms");
    }
}
