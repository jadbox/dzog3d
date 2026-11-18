//! Single-step CPU reference kernel.
//!
//! Collocated central differences, not the production Yee stencil. It integrates
//! the first-order law of record (dzogplan §3.8): velocity from `-grad p`, then
//! pressure from `-K_eff div v` plus the nonlinear source. Semi-implicit ordering
//! keeps the hyperbolic pair stable at the CFL bound.
//!
//! This is a reference, not a solver: no bricks, no boundaries, no GPU path.

use crate::equations::{cfl_dt, k_eff, nonlinear};
use crate::field::Field;

/// Largest wave speed in the field.
pub fn max_wave_speed(field: &Field) -> f32 {
    field
        .material
        .iter()
        .map(|m| m.wave_speed())
        .fold(0.0f32, f32::max)
}

/// Smallest safe `dt` over the field materials.
pub fn stable_dt(field: &Field) -> f32 {
    field
        .material
        .iter()
        .map(|m| cfl_dt(m, field.config.dx, field.config.rank, field.config.safety))
        .fold(f32::INFINITY, f32::min)
}

/// One reference step. Refuses a `dt` above the CFL bound.
///
/// ```text
/// rho dv/dt = -grad p - rho gamma v
/// dp/dt     = -K_eff(p) div v - gamma p + f_nl(p)
/// ```
pub fn step(field: &mut Field) -> Result<(), String> {
    field.validate()?;
    let limit = stable_dt(field);
    if field.config.dt > limit {
        return Err(format!("dt {} exceeds CFL bound {limit}", field.config.dt));
    }
    let dims = field.config.dims;
    let dx = field.config.dx;
    let rank = field.config.rank;
    let dt = field.config.dt;
    let cfg = field.config;

    // Pass 1: v^{n+1} from p^n.
    let mut v_next = field.v.clone();
    for index in 0..field.len() {
        let material = field.material[index];
        let decay = (-material.damping * dt).exp();
        let mut grad = [0.0f32; 3];
        for axis in 0..rank as usize {
            if dims[axis] > 1 {
                let left = field.p[field.neighbor(index, axis, -1)];
                let right = field.p[field.neighbor(index, axis, 1)];
                grad[axis] = (right - left) / (2.0 * dx[axis]);
            }
        }
        let mut vv = [0.0f32; 3];
        for axis in 0..3 {
            vv[axis] =
                (field.v[index][axis] - dt * grad[axis] / material.density.max(1.0e-6)) * decay;
        }
        v_next[index] = vv;
    }

    // Pass 2: p^{n+1} from v^{n+1}.
    let mut p_next = field.p.clone();
    for index in 0..field.len() {
        let material = field.material[index];
        let decay = (-material.damping * dt).exp();
        let p = field.p[index];
        let mut div = 0.0f32;
        for axis in 0..rank as usize {
            if dims[axis] > 1 {
                let left = v_next[field.neighbor(index, axis, -1)][axis];
                let right = v_next[field.neighbor(index, axis, 1)][axis];
                div += (right - left) / (2.0 * dx[axis]);
            }
        }
        let k = k_eff(material.stiffness, p, cfg.chi, cfg.alpha);
        let pn = decay * p - dt * k * div + dt * nonlinear(p, cfg.beta, cfg.alpha, cfg.kappa);
        p_next[index] = pn;
    }

    field.p = p_next;
    field.v = v_next;
    field.validate()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::equations::{Material, total_energy};
    use crate::field::{Field, FieldConfig};

    fn small_field(rank: u8) -> Field {
        let dims = match rank {
            1 => [16, 1, 1],
            2 => [16, 16, 1],
            _ => [16, 16, 1],
        };
        let mut field = Field::new(
            FieldConfig::new(rank, dims, [0.25, 0.25, 0.25], 0.01).unwrap(),
            Material {
                stiffness: 4.0,
                damping: 0.05,
                ..Material::default()
            },
        )
        .unwrap();
        // A smooth pulse avoids a discontinuity at the periodic seam.
        for index in 0..field.len() {
            let (x, y, _) = field.coords(index);
            let dx = x as f32 - dims[0] as f32 * 0.5;
            let dy = y as f32 - dims[1] as f32 * 0.5;
            field.set_p(index, (-(dx * dx + dy * dy) * 0.05).exp());
        }
        field
    }

    #[test]
    fn a_step_preserves_finiteness_and_energy_budget() {
        let mut field = small_field(2);
        let before = total_energy(&field);
        for _ in 0..32 {
            step(&mut field).unwrap();
        }
        let after = total_energy(&field);
        assert!(after.is_finite());
        assert!(after <= before * 1.05 + 1.0e-3);
    }

    #[test]
    fn cfl_is_refused() {
        let mut field = small_field(1);
        field.config.dt = stable_dt(&field) * 2.0;
        assert!(step(&mut field).is_err());
    }

    #[test]
    fn two_and_three_dimensions_agree_on_a_plane() {
        let mut two = small_field(2);
        let mut three = small_field(3);
        // The 3-D field has one z cell; both use the same x/y state.
        // Use the tighter 3-D stable dt for both; the z axis has one cell.
        let dt = stable_dt(&two).min(stable_dt(&three));
        two.config.dt = dt;
        three.config.dt = dt;
        step(&mut two).unwrap();
        step(&mut three).unwrap();
        assert_eq!(two.p.len(), three.p.len());
        for index in 0..two.len() {
            assert!((two.p[index] - three.p[index]).abs() < 1.0e-6);
            assert!((two.v[index][0] - three.v[index][0]).abs() < 1.0e-6);
            assert!((two.v[index][1] - three.v[index][1]).abs() < 1.0e-6);
        }
    }
}
