//! Isolated one-field/plural-view reference (T5.3).
//!
//! One `GpeField` is advanced once per tick. Every body/enemy view samples that
//! same field; there is no per-view field clone and no second simulation. Each
//! spawned body carries `NewInstance` provenance and the whole scene shares one
//! `SharedRules` value.
//!
//! The snapshot exposes one field digest plus per-body samples, so determinism
//! can be checked across replays and view order without any engine type.

use serde::{Deserialize, Serialize};

use crate::gpe::GpeField;
use crate::provenance::Origin;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SharedRules {
    pub drag: f32,
    pub field_force: f32,
    pub gravity: [f32; 3],
}

impl SharedRules {
    pub fn validate(&self) -> Result<(), String> {
        if !self.drag.is_finite() || self.drag < 0.0 {
            return Err("drag must be finite and non-negative".into());
        }
        if !self.field_force.is_finite() {
            return Err("field force must be finite".into());
        }
        if !self.gravity.iter().all(|value| value.is_finite()) {
            return Err("gravity must be finite".into());
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BodyView {
    pub id: u32,
    pub position: [f32; 3],
    pub velocity: [f32; 3],
    /// Spawned bodies are new instances, never observed evidence.
    pub origin: Origin,
}

impl BodyView {
    fn validate(&self) -> Result<(), String> {
        if !self
            .position
            .iter()
            .chain(self.velocity.iter())
            .all(|value| value.is_finite())
        {
            return Err(format!("body {} position/velocity is not finite", self.id));
        }
        if self.origin != Origin::NewInstance {
            return Err(format!("body {} must be NewInstance", self.id));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BodySample {
    pub id: u32,
    pub position: [f32; 3],
    pub velocity: [f32; 3],
    pub density: f32,
    pub origin: Origin,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MultiViewSnapshot {
    /// One digest for the one field shared by every view.
    pub field_digest: u64,
    pub field_steps: u32,
    pub bodies: Vec<BodySample>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MultiView {
    pub field: GpeField,
    pub bodies: Vec<BodyView>,
    pub rules: SharedRules,
    pub field_steps: u32,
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

fn sample(field: &GpeField, position: [f32; 3]) -> Result<(f32, [f32; 3]), String> {
    let dims = field.config.dims;
    let dx = field.config.dx;
    let mut cell = [0usize; 3];
    for axis in 0..3 {
        if dims[axis] == 0 {
            return Err("field dimension is zero".into());
        }
        let coordinate = (position[axis] / dx[axis]).floor();
        if !coordinate.is_finite() {
            return Err("body position produced a non-finite cell".into());
        }
        cell[axis] = (coordinate as i64).clamp(0, dims[axis] as i64 - 1) as usize;
    }
    let density_at = |x: usize, y: usize, z: usize| {
        let index = (z * dims[1] + y) * dims[0] + x;
        field.re[index] * field.re[index] + field.im[index] * field.im[index]
    };
    let clamp = |value: isize, limit: usize| value.clamp(0, limit as isize - 1) as usize;
    let density = density_at(cell[0], cell[1], cell[2]);
    let mut gradient = [0.0f32; 3];
    for axis in 0..3 {
        if dims[axis] <= 1 {
            continue;
        }
        let mut low = cell;
        let mut high = cell;
        low[axis] = clamp(cell[axis] as isize - 1, dims[axis]);
        high[axis] = clamp(cell[axis] as isize + 1, dims[axis]);
        gradient[axis] = (density_at(high[0], high[1], high[2])
            - density_at(low[0], low[1], low[2]))
            / (2.0 * dx[axis]);
    }
    Ok((density, gradient))
}

impl MultiView {
    pub fn new(field: GpeField, bodies: Vec<BodyView>, rules: SharedRules) -> Result<Self, String> {
        field.validate()?;
        rules.validate()?;
        if bodies.is_empty() {
            return Err("multi-view needs at least one body".into());
        }
        for (index, body) in bodies.iter().enumerate() {
            body.validate()?;
            if bodies[..index].iter().any(|other| other.id == body.id) {
                return Err(format!("duplicate body id {}", body.id));
            }
        }
        let view = Self {
            field,
            bodies,
            rules,
            field_steps: 0,
        };
        view.snapshot()?;
        Ok(view)
    }

    /// Advance the one field once, then update every body from it.
    pub fn step(&mut self) -> Result<MultiViewSnapshot, String> {
        self.field.step()?;
        self.field_steps += 1;
        let dt = self.field.config.dt;
        for body in &mut self.bodies {
            let (density, gradient) = sample(&self.field, body.position)?;
            for axis in 0..3 {
                let force = -self.rules.field_force * gradient[axis];
                let acceleration =
                    force + self.rules.gravity[axis] - self.rules.drag * body.velocity[axis];
                body.velocity[axis] += acceleration * dt;
                body.position[axis] += body.velocity[axis] * dt;
            }
            let _ = density;
        }
        self.snapshot()
    }

    pub fn snapshot(&self) -> Result<MultiViewSnapshot, String> {
        for body in &self.bodies {
            body.validate()?;
        }
        let mut samples = Vec::with_capacity(self.bodies.len());
        for body in &self.bodies {
            let (density, _) = sample(&self.field, body.position)?;
            samples.push(BodySample {
                id: body.id,
                position: body.position,
                velocity: body.velocity,
                density,
                origin: body.origin,
            });
        }
        Ok(MultiViewSnapshot {
            field_digest: self.field.digest(),
            field_steps: self.field_steps,
            bodies: samples,
        })
    }

    /// Deterministic scene digest: one field, then bodies in id order.
    pub fn digest(&self) -> Result<u64, String> {
        let snapshot = self.snapshot()?;
        let mut hash = snapshot.field_digest;
        let mut bodies = self.bodies.clone();
        bodies.sort_by_key(|body| body.id);
        for body in &bodies {
            fnv_u64(&mut hash, u64::from(body.id));
            for value in body.position.iter().chain(&body.velocity) {
                fnv_f32(&mut hash, *value);
            }
        }
        let mut samples = snapshot.bodies;
        samples.sort_by_key(|body| body.id);
        for sample in &samples {
            fnv_u64(&mut hash, u64::from(sample.id));
            for value in sample.position.iter().chain(&sample.velocity) {
                fnv_f32(&mut hash, *value);
            }
            fnv_f32(&mut hash, sample.density);
        }
        Ok(hash)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gpe::GpeConfig;

    fn field() -> GpeField {
        let config = GpeConfig::new([32, 32, 1], [0.25, 0.25, 0.25], 0.001, 1.0).unwrap();
        let mut field = GpeField::new(config).unwrap();
        field.gaussian([4.0, 4.0, 0.0], 1.0, 1.0);
        field
    }

    fn bodies() -> Vec<BodyView> {
        vec![
            BodyView {
                id: 1,
                position: [3.5, 4.0, 0.0],
                velocity: [0.0; 3],
                origin: Origin::NewInstance,
            },
            BodyView {
                id: 2,
                position: [5.0, 4.0, 0.0],
                velocity: [0.0; 3],
                origin: Origin::NewInstance,
            },
            BodyView {
                id: 3,
                position: [4.0, 5.5, 0.0],
                velocity: [0.0; 3],
                origin: Origin::NewInstance,
            },
        ]
    }

    fn rules() -> SharedRules {
        SharedRules {
            drag: 0.1,
            field_force: 0.05,
            gravity: [0.0, -0.01, 0.0],
        }
    }

    #[test]
    fn one_field_is_stepped_once_per_tick() {
        let mut view = MultiView::new(field(), bodies(), rules()).unwrap();
        let mut control = view.field.clone();
        for _ in 0..8 {
            view.step().unwrap();
            control.step().unwrap();
        }
        assert_eq!(view.field_steps, 8);
        assert_eq!(view.field.digest(), control.digest());
        let snapshot = view.snapshot().unwrap();
        assert_eq!(snapshot.field_steps, 8);
        assert_eq!(snapshot.field_digest, control.digest());
        assert!(
            snapshot
                .bodies
                .iter()
                .all(|body| body.density.is_finite() && body.density >= 0.0)
        );
    }

    #[test]
    fn every_body_is_new_instance() {
        let view = MultiView::new(field(), bodies(), rules()).unwrap();
        assert!(
            view.bodies
                .iter()
                .all(|body| body.origin == Origin::NewInstance)
        );
        let mut tampered = view;
        tampered.bodies[1].origin = Origin::Observed;
        assert!(tampered.snapshot().is_err());
    }

    #[test]
    fn replay_and_view_order_are_deterministic() {
        let mut first = MultiView::new(field(), bodies(), rules()).unwrap();
        let mut second = MultiView::new(field(), bodies(), rules()).unwrap();
        let mut reordered = bodies();
        reordered.reverse();
        let mut third = MultiView::new(field(), reordered, rules()).unwrap();
        for _ in 0..4 {
            first.step().unwrap();
            second.step().unwrap();
            third.step().unwrap();
        }
        assert_eq!(first.digest().unwrap(), second.digest().unwrap());
        let by_id = |view: &MultiView| {
            let mut samples = view.snapshot().unwrap().bodies;
            samples.sort_by_key(|body| body.id);
            samples
        };
        assert_eq!(by_id(&first), by_id(&third));
        assert_eq!(
            first.snapshot().unwrap().field_digest,
            third.snapshot().unwrap().field_digest
        );
    }

    #[test]
    fn bodies_move_from_the_shared_field_and_rules() {
        let mut view = MultiView::new(field(), bodies(), rules()).unwrap();
        let before = view.snapshot().unwrap().bodies;
        for _ in 0..8 {
            view.step().unwrap();
        }
        let after = view.snapshot().unwrap().bodies;
        assert!(
            after
                .iter()
                .zip(&before)
                .any(|(after, before)| after.position != before.position)
        );
        assert!(view.digest().unwrap() != 0);
    }

    #[test]
    fn invalid_multi_views_are_refused() {
        assert!(MultiView::new(field(), vec![], rules()).is_err());
        let mut duplicate = bodies();
        duplicate.push(duplicate[0]);
        assert!(MultiView::new(field(), duplicate, rules()).is_err());
        let mut bad_origin = bodies();
        bad_origin[0].origin = Origin::Observed;
        assert!(MultiView::new(field(), bad_origin, rules()).is_err());
        let mut bad_rules = rules();
        bad_rules.drag = -1.0;
        assert!(MultiView::new(field(), bodies(), bad_rules).is_err());
        let mut bad_position = bodies();
        bad_position[0].position[0] = f32::NAN;
        assert!(MultiView::new(field(), bad_position, rules()).is_err());
    }
}
