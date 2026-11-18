//! CPU reference field state.
//!
//! This is the small, deterministic state used by the fixtures. The GPU sparse
//! brick layout and production Yee stencil are separate P1 work.

use serde::{Deserialize, Serialize};

use crate::equations::Material;
use crate::provenance::Origin;

/// Reference field configuration.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct FieldConfig {
    /// `1`, `2`, or `3`; production is 2/3.
    pub rank: u8,
    pub dims: [usize; 3],
    pub dx: [f32; 3],
    pub dt: f32,
    pub periodic: bool,
    pub beta: f32,
    pub alpha: f32,
    pub kappa: f32,
    pub chi: f32,
    pub eps: f32,
    pub safety: f32,
}

impl Default for FieldConfig {
    fn default() -> Self {
        Self {
            rank: 2,
            dims: [32, 32, 1],
            dx: [1.0, 1.0, 1.0],
            dt: 0.01,
            periodic: true,
            beta: 0.0,
            alpha: 1.0,
            kappa: 0.0,
            chi: 0.0,
            eps: 1.0e-3,
            safety: 0.5,
        }
    }
}

impl FieldConfig {
    pub fn new(rank: u8, dims: [usize; 3], dx: [f32; 3], dt: f32) -> Result<Self, String> {
        let config = Self {
            rank,
            dims,
            dx,
            dt,
            ..Self::default()
        };
        config.validate()?;
        Ok(config)
    }

    pub fn validate(&self) -> Result<(), String> {
        if !matches!(self.rank, 1..=3) {
            return Err(format!("rank {} is not 1, 2, or 3", self.rank));
        }
        for axis in 0..3 {
            if self.dims[axis] == 0 {
                return Err(format!("dims[{axis}] is zero"));
            }
            if axis >= self.rank as usize && self.dims[axis] != 1 {
                return Err(format!("inactive axis {axis} must have dim 1"));
            }
            if !self.dx[axis].is_finite() || self.dx[axis] <= 0.0 {
                return Err(format!("dx[{axis}] must be positive and finite"));
            }
        }
        if !self.dt.is_finite() || self.dt <= 0.0 {
            return Err("dt must be positive and finite".into());
        }
        for (name, value) in [
            ("beta", self.beta),
            ("alpha", self.alpha),
            ("kappa", self.kappa),
            ("chi", self.chi),
            ("eps", self.eps),
            ("safety", self.safety),
        ] {
            if !value.is_finite() || value < 0.0 {
                return Err(format!("{name} must be finite and non-negative"));
            }
        }
        Ok(())
    }

    pub fn cell_volume(&self) -> f32 {
        let mut volume = 1.0;
        for &d in self.dx.iter().take(self.rank as usize) {
            volume *= d;
        }
        volume
    }
}

/// Reference field state.
#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub config: FieldConfig,
    pub p: Vec<f32>,
    pub v: Vec<[f32; 3]>,
    pub material: Vec<Material>,
    pub provenance: Vec<Origin>,
}

impl Field {
    pub fn new(config: FieldConfig, material: Material) -> Result<Self, String> {
        config.validate()?;
        material.validate()?;
        let len = config.dims[0] * config.dims[1] * config.dims[2];
        Ok(Self {
            p: vec![0.0; len],
            v: vec![[0.0; 3]; len],
            material: vec![material; len],
            provenance: vec![Origin::Inferred; len],
            config,
        })
    }

    pub fn len(&self) -> usize {
        self.p.len()
    }

    pub fn is_empty(&self) -> bool {
        self.p.is_empty()
    }

    pub fn index(&self, x: usize, y: usize, z: usize) -> usize {
        x + self.config.dims[0] * (y + self.config.dims[1] * z)
    }

    pub fn coords(&self, index: usize) -> (usize, usize, usize) {
        let nx = self.config.dims[0];
        let ny = self.config.dims[1];
        (index % nx, (index / nx) % ny, index / (nx * ny))
    }

    pub fn p(&self, index: usize) -> f32 {
        self.p[index]
    }

    pub fn set_p(&mut self, index: usize, value: f32) {
        self.p[index] = value;
    }

    pub fn set_v(&mut self, index: usize, value: [f32; 3]) {
        self.v[index] = value;
    }

    pub fn set_material(&mut self, index: usize, material: Material) -> Result<(), String> {
        material.validate()?;
        self.material[index] = material;
        Ok(())
    }

    pub fn set_provenance(&mut self, index: usize, origin: Origin) {
        self.provenance[index] = origin;
    }

    /// Neighbor index with periodic wrap or clamped boundary.
    pub fn neighbor(&self, index: usize, axis: usize, step: isize) -> usize {
        let (x, y, z) = self.coords(index);
        let mut c = [x, y, z];
        let dim = self.config.dims[axis];
        let raw = c[axis] as isize + step;
        c[axis] = if self.config.periodic {
            raw.rem_euclid(dim as isize) as usize
        } else {
            raw.clamp(0, dim as isize - 1) as usize
        };
        self.index(c[0], c[1], c[2])
    }

    pub fn validate(&self) -> Result<(), String> {
        let expected = self.config.dims[0] * self.config.dims[1] * self.config.dims[2];
        if self.p.len() != expected
            || self.v.len() != expected
            || self.material.len() != expected
            || self.provenance.len() != expected
        {
            return Err("field channel lengths disagree with dims".into());
        }
        if self
            .p
            .iter()
            .chain(self.v.iter().flat_map(|v| v.iter()))
            .any(|v| !v.is_finite())
        {
            return Err("field has a non-finite value".into());
        }
        for material in &self.material {
            material.validate()?;
        }
        Ok(())
    }
}
