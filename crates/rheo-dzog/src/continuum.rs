//! `rheo.continuum/1` bundle section, with the T1.7 complex-field extension.
//!
//! The continuum section is derived evidence: field frame, local/global
//! configuration, dynamics roles, material/source records, fit result, and
//! budget. It carries no game name and no per-game constant.
//!
//! The `field` record declares the adopted complex GPE/Madelung continuum
//! (density/phase, potential, `g`, `sigma`). It is additive and defaults to the
//! linear hydrodynamic limit, so pre-T1.7 `/1` records still parse.

use std::collections::{BTreeMap, BTreeSet};

use rheo_algebra::FieldFrame;
#[cfg(test)]
use rheo_algebra::Pga3;
use serde::{Deserialize, Serialize};

use crate::coupling::ContinuumCoupling;
use crate::provenance::{Origin, Role};

pub const SCHEMA: &str = "rheo.continuum/1";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ContinuumSection {
    pub schema: String,
    pub rank: u8,
    pub frame: FieldFrame,
    /// Complex-field declaration; absent in a legacy record means the linear
    /// hydrodynamic limit.
    #[serde(default)]
    pub field: ComplexField,
    pub local: LocalConfig,
    pub global: GlobalConfig,
    pub roles: Vec<RoleRecord>,
    #[serde(default)]
    pub couplings: Vec<ContinuumCoupling>,
    pub materials: Vec<MaterialRecord>,
    pub sources: Vec<SourceRecord>,
    pub fit: FitRecord,
    pub budget: Budget,
}

/// The adopted complex field (`docs/dzogplan.md` §3.8).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ComplexField {
    pub representation: Representation,
    /// Uniform background density; `amplitude = sqrt(density)`.
    pub density: f32,
    /// Uniform background phase in radians.
    pub phase: f32,
    /// Nonlinear strength; positive is focusing.
    pub g: f32,
    /// Saturation of `g |psi|^2 / (1 + sigma |psi|^2)`.
    pub sigma: f32,
    pub potential: Potential,
    /// Cell dimensions of the seeded field.
    #[serde(default = "default_grid")]
    pub grid: [usize; 3],
    /// Time step for the seeded field.
    #[serde(default = "default_dt")]
    pub dt: f32,
    #[serde(default = "default_periodic")]
    pub periodic: bool,
}

fn default_grid() -> [usize; 3] {
    [32, 32, 1]
}

fn default_dt() -> f32 {
    0.01
}

fn default_periodic() -> bool {
    true
}

impl Default for ComplexField {
    fn default() -> Self {
        Self {
            representation: Representation::DensityPhase,
            density: 1.0,
            phase: 0.0,
            g: 0.0,
            sigma: 0.0,
            potential: Potential::default(),
            grid: default_grid(),
            dt: default_dt(),
            periodic: default_periodic(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Representation {
    DensityPhase,
    PsiReIm,
}

/// Spatial potential declaration for the complex field.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Potential {
    pub kind: PotentialKind,
    pub class: Option<String>,
    /// Potential strength; must be finite and non-negative.
    pub strength: f32,
    /// Content hash for an observed rim potential.
    pub hash: Option<String>,
}

impl Default for Potential {
    fn default() -> Self {
        Self {
            kind: PotentialKind::Zero,
            class: None,
            strength: 0.0,
            hash: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PotentialKind {
    /// Free space.
    Zero,
    /// A uniform potential declared by the bundle mapping.
    Uniform,
    /// Derived from a material class's observed impedance/geometry.
    MaterialClass,
    /// Derived from an observed rim; identified by content hash.
    ObservedRim,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LocalConfig {
    pub brick: [usize; 3],
    pub band: u32,
    pub resolution: f32,
    pub activity: f32,
    pub max_bricks: usize,
    pub substeps: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GlobalConfig {
    pub kind: GlobalKind,
    pub rooms: u32,
    pub portals: u32,
    pub sector_reverb: String,
    pub low_modes_per_room: u32,
    pub transport_hash: String,
    pub topology_hash: String,
    pub betti: Vec<usize>,
    pub rom: RomRecord,
    pub reconstruction_seed: u64,
    pub modal_hash: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GlobalKind {
    Portal,
    Modal,
    Hybrid,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RomRecord {
    pub kind: String,
    pub rank: usize,
    pub error_bound: f32,
    pub fallback: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RoleRecord {
    pub dynamics: String,
    pub role: Role,
}

/// Hydrodynamic-limit material record.
///
/// The primary field is the complex GPE record above. These values are the
/// explicate density/modulus/damping reading used by the linear-limit fixtures
/// and the bundle's hydrodynamic fallback; they are not an acoustic-only mode.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct MaterialRecord {
    pub class: String,
    pub density: f32,
    pub bulk_modulus: f32,
    pub damping: f32,
    pub cohesion: f32,
    pub provenance: Origin,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SourceRecord {
    pub kind: String,
    pub class: String,
    pub strength: f32,
    pub provenance: Origin,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FitRecord {
    pub tier: u8,
    pub identified: Vec<String>,
    #[serde(default)]
    pub conditional: Vec<String>,
    #[serde(default)]
    pub priors: Vec<String>,
    pub residual: f32,
    pub held_out: f32,
    #[serde(default)]
    pub uncertainty: BTreeMap<String, f32>,
    pub provenance: Origin,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Budget {
    pub sim_ms: f32,
    pub shade_ms: f32,
    pub active_cells: usize,
}

impl ComplexField {
    pub fn validate(&self) -> Result<(), String> {
        if !self.density.is_finite() || self.density <= 0.0 {
            return Err("field density must be positive and finite".into());
        }
        if !self.phase.is_finite() {
            return Err("field phase must be finite".into());
        }
        if !self.g.is_finite() || self.g < 0.0 {
            return Err("field g must be finite and non-negative".into());
        }
        if !self.sigma.is_finite() || self.sigma < 0.0 {
            return Err("field sigma must be finite and non-negative".into());
        }
        if self.grid.contains(&0) {
            return Err("field grid dimensions must be non-zero".into());
        }
        if !self.dt.is_finite() || self.dt <= 0.0 {
            return Err("field dt must be positive and finite".into());
        }
        if !self.potential.strength.is_finite() || self.potential.strength < 0.0 {
            return Err("field potential strength must be finite and non-negative".into());
        }
        match self.potential.kind {
            PotentialKind::Zero => {
                if self.potential.strength != 0.0 {
                    return Err("zero potential must have zero strength".into());
                }
            }
            PotentialKind::Uniform => {}
            PotentialKind::MaterialClass => {
                if self
                    .potential
                    .class
                    .as_deref()
                    .unwrap_or_default()
                    .is_empty()
                {
                    return Err("material-class potential needs a class".into());
                }
            }
            PotentialKind::ObservedRim => {
                if self
                    .potential
                    .hash
                    .as_deref()
                    .unwrap_or_default()
                    .is_empty()
                {
                    return Err("observed-rim potential needs a hash".into());
                }
            }
        }
        Ok(())
    }
}

impl ComplexField {
    /// Build a seeded GPE field from the declaration.
    ///
    /// `resolution` is world units per cell. A material/rim potential uses its
    /// declared scalar strength uniformly here; spatial variation is the
    /// producer/bundle's job.
    pub fn to_gpe_field(&self, resolution: f32) -> Result<crate::gpe::GpeField, String> {
        self.validate()?;
        if !resolution.is_finite() || resolution <= 0.0 {
            return Err("field resolution must be positive and finite".into());
        }
        let mut config = crate::gpe::GpeConfig::new(self.grid, [resolution; 3], self.dt, self.g)?;
        config.sigma = self.sigma;
        config.periodic = self.periodic;
        let mut field = crate::gpe::GpeField::new(config)?;
        let amplitude = self.density.sqrt();
        let (sin, cos) = self.phase.sin_cos();
        for index in 0..field.len() {
            field.re[index] = amplitude * cos;
            field.im[index] = amplitude * sin;
        }
        field.potential.fill(self.potential.strength);
        field.validate()?;
        Ok(field)
    }

    /// Recover a uniform declaration from a seeded field.
    ///
    /// Non-uniform potentials are refused; the crate mapping only represents a
    /// uniform scalar potential.
    pub fn from_gpe_field(field: &crate::gpe::GpeField) -> Result<Self, String> {
        field.config.validate()?;
        let len = field.len();
        if len == 0 {
            return Err("cannot map an empty GPE field".into());
        }
        let mut mass = 0.0f64;
        let mut mean_re = 0.0f64;
        let mut mean_im = 0.0f64;
        for index in 0..len {
            let re = field.re[index];
            let im = field.im[index];
            mass += (re * re + im * im) as f64;
            mean_re += re as f64;
            mean_im += im as f64;
        }
        let potential = field.potential[0];
        if field
            .potential
            .iter()
            .any(|value| (value - potential).abs() > 1.0e-6)
        {
            return Err("crate mapping only supports a uniform potential".into());
        }
        let field_record = Self {
            representation: Representation::DensityPhase,
            density: (mass / len as f64) as f32,
            phase: (mean_im as f32).atan2(mean_re as f32),
            g: field.config.g,
            sigma: field.config.sigma,
            potential: Potential {
                kind: if potential == 0.0 {
                    PotentialKind::Zero
                } else {
                    PotentialKind::Uniform
                },
                class: None,
                strength: potential,
                hash: None,
            },
            grid: field.config.dims,
            dt: field.config.dt,
            periodic: field.config.periodic,
        };
        field_record.validate()?;
        Ok(field_record)
    }
}

impl ContinuumSection {
    pub fn validate(&self) -> Result<(), String> {
        if self.schema != SCHEMA {
            return Err(format!("schema {:?} is not {SCHEMA}", self.schema));
        }
        if !matches!(self.rank, 2 | 3) || self.frame.rank != self.rank {
            return Err("continuum rank and frame rank disagree or are not 2/3".into());
        }
        self.frame.motor.blades.iter().try_for_each(|v| {
            if v.is_finite() {
                Ok(())
            } else {
                Err("frame motor is not finite".to_string())
            }
        })?;
        if !self.frame.origin.iter().all(|v| v.is_finite()) || self.frame.scale <= 0.0 {
            return Err("frame origin/scale is invalid".into());
        }
        self.field.validate()?;
        if self.local.brick.contains(&0)
            || self.local.band == 0
            || self.local.max_bricks == 0
            || self.local.substeps == 0
            || !self.local.resolution.is_finite()
            || self.local.resolution <= 0.0
            || !self.local.activity.is_finite()
            || self.local.activity < 0.0
        {
            return Err("local configuration is invalid".into());
        }
        if self.global.transport_hash.is_empty()
            || self.global.topology_hash.is_empty()
            || self.global.rom.kind.is_empty()
            || self.global.rom.fallback.is_empty()
            || self.global.rom.rank == 0
            || !self.global.rom.error_bound.is_finite()
            || self.global.rom.error_bound < 0.0
        {
            return Err("global/ROM configuration is invalid".into());
        }
        if self.roles.is_empty() || self.roles.iter().any(|r| r.dynamics.is_empty()) {
            return Err("roles are empty or have an empty dynamics class".into());
        }
        let mut mode_ids = BTreeSet::new();
        for coupling in &self.couplings {
            coupling.validate()?;
            if !mode_ids.insert(coupling.mode_id) {
                return Err(format!("duplicate coupling mode {}", coupling.mode_id));
            }
        }
        if self.materials.is_empty() {
            return Err("no material records".into());
        }
        for material in &self.materials {
            if material.class.is_empty()
                || !material.density.is_finite()
                || material.density <= 0.0
                || !material.bulk_modulus.is_finite()
                || material.bulk_modulus <= 0.0
                || !material.damping.is_finite()
                || material.damping < 0.0
                || !material.cohesion.is_finite()
                || !(0.0..=1.0).contains(&material.cohesion)
            {
                return Err(format!("material {:?} is invalid", material.class));
            }
        }
        for source in &self.sources {
            if source.kind.is_empty()
                || source.class.is_empty()
                || !source.strength.is_finite()
                || source.strength < 0.0
            {
                return Err("source record is invalid".into());
            }
        }
        if self.fit.tier > 2
            || !self.fit.residual.is_finite()
            || self.fit.residual < 0.0
            || !self.fit.held_out.is_finite()
            || self.fit.held_out < 0.0
        {
            return Err("fit record is invalid".into());
        }
        if self.budget.sim_ms < 0.0 || self.budget.shade_ms < 0.0 || self.budget.active_cells == 0 {
            return Err("budget is invalid".into());
        }
        Ok(())
    }

    /// Seed a GPE field from this section's declaration and resolution.
    pub fn to_gpe_field(&self) -> Result<crate::gpe::GpeField, String> {
        self.validate()?;
        self.field.to_gpe_field(self.local.resolution)
    }

    /// Rebuild a section from a seeded field, preserving all non-field metadata.
    pub fn with_gpe_field(&self, field: &crate::gpe::GpeField) -> Result<Self, String> {
        let mut section = self.clone();
        section.field = ComplexField::from_gpe_field(field)?;
        section.validate()?;
        Ok(section)
    }
}

#[cfg(test)]
pub(crate) fn sample_section() -> ContinuumSection {
    ContinuumSection {
        schema: SCHEMA.into(),
        rank: 2,
        frame: FieldFrame::new(2, [0.0; 3], 1.0, Pga3::identity()).unwrap(),
        field: ComplexField {
            representation: Representation::DensityPhase,
            density: 1.2,
            phase: 0.3,
            g: 0.8,
            sigma: 0.5,
            potential: Potential {
                kind: PotentialKind::Uniform,
                class: None,
                strength: 0.4,
                hash: None,
            },
            grid: [16, 16, 1],
            dt: 0.01,
            periodic: true,
        },
        local: LocalConfig {
            brick: [16, 16, 1],
            band: 4,
            resolution: 1.0,
            activity: 0.02,
            max_bricks: 1024,
            substeps: 4,
        },
        global: GlobalConfig {
            kind: GlobalKind::Portal,
            rooms: 2,
            portals: 1,
            sector_reverb: "precomputed".into(),
            low_modes_per_room: 0,
            transport_hash: "sha256:transport".into(),
            topology_hash: "sha256:topology".into(),
            betti: vec![1, 1, 0],
            rom: RomRecord {
                kind: "pod".into(),
                rank: 8,
                error_bound: 0.01,
                fallback: "packed_ir".into(),
            },
            reconstruction_seed: 7,
            modal_hash: None,
        },
        roles: vec![RoleRecord {
            dynamics: "projectile_ballistic".into(),
            role: Role::Projectile,
        }],
        couplings: vec![ContinuumCoupling {
            mode_id: 7,
            role: crate::coupling::CouplingRole::Dynamic,
            position_authority: crate::provenance::Authority::FieldReduction,
            radius: 0.5,
            strength: 1.0,
            provenance: Origin::Inferred,
        }],
        materials: vec![MaterialRecord {
            class: "stone".into(),
            density: 2.0,
            bulk_modulus: 120.0,
            damping: 0.8,
            cohesion: 1.0,
            provenance: Origin::Inferred,
        }],
        sources: vec![SourceRecord {
            kind: "impact".into(),
            class: "stone".into(),
            strength: 0.7,
            provenance: Origin::Observed,
        }],
        fit: FitRecord {
            tier: 1,
            identified: vec!["g".into(), "sigma".into()],
            conditional: vec!["density_ratio".into()],
            priors: vec!["bulk_modulus_ratio".into()],
            residual: 0.04,
            held_out: 0.05,
            uncertainty: BTreeMap::new(),
            provenance: Origin::Inferred,
        },
        budget: Budget {
            sim_ms: 4.0,
            shade_ms: 4.0,
            active_cells: 1_000_000,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_section_roundtrips() {
        let section = sample_section();
        section.validate().unwrap();
        let json = serde_json::to_string(&section).unwrap();
        let back: ContinuumSection = serde_json::from_str(&json).unwrap();
        assert_eq!(back, section);
    }

    #[test]
    fn invalid_material_is_refused() {
        let mut section = sample_section();
        section.materials[0].cohesion = 2.0;
        assert!(section.validate().is_err());
    }

    #[test]
    fn rank_disagreement_is_refused() {
        let mut section = sample_section();
        section.rank = 3;
        assert!(section.validate().is_err());
    }

    #[test]
    fn invalid_complex_field_is_refused() {
        let mut bad = sample_section();
        bad.field.density = 0.0;
        assert!(bad.validate().is_err());

        let mut bad = sample_section();
        bad.field.g = -1.0;
        assert!(bad.validate().is_err());

        let mut bad = sample_section();
        bad.field.sigma = -1.0;
        assert!(bad.validate().is_err());

        let mut bad = sample_section();
        bad.field.potential.kind = PotentialKind::MaterialClass;
        bad.field.potential.class = None;
        assert!(bad.validate().is_err());

        let mut bad = sample_section();
        bad.field.potential.kind = PotentialKind::ObservedRim;
        bad.field.potential.hash = None;
        assert!(bad.validate().is_err());

        let mut bad = sample_section();
        bad.field.potential = Potential::default();
        bad.field.potential.strength = 1.0;
        assert!(bad.validate().is_err());
    }

    #[test]
    fn gpe_mapping_roundtrips_the_declaration() {
        let section = sample_section();
        let field = section.to_gpe_field().unwrap();
        assert_eq!(field.config.dims, [16, 16, 1]);
        assert!((field.re[0] * field.re[0] + field.im[0] * field.im[0] - 1.2).abs() < 1.0e-5);
        let back = ComplexField::from_gpe_field(&field).unwrap();
        assert!((back.density - section.field.density).abs() < 1.0e-5);
        assert!((back.phase - section.field.phase).abs() < 1.0e-5);
        assert_eq!(back.g, section.field.g);
        assert_eq!(back.sigma, section.field.sigma);
        assert_eq!(back.grid, section.field.grid);
        assert_eq!(back.dt, section.field.dt);
        assert_eq!(back.periodic, section.field.periodic);
        assert_eq!(back.potential.kind, PotentialKind::Uniform);
        assert!((back.potential.strength - 0.4).abs() < 1.0e-6);
    }

    #[test]
    fn full_section_roundtrip_preserves_metadata() {
        let section = sample_section();
        let field = section.to_gpe_field().unwrap();
        let back = section.with_gpe_field(&field).unwrap();
        assert_eq!(back.schema, section.schema);
        assert_eq!(back.rank, section.rank);
        assert_eq!(back.frame, section.frame);
        assert_eq!(back.local, section.local);
        assert_eq!(back.global, section.global);
        assert_eq!(back.roles, section.roles);
        assert_eq!(back.couplings, section.couplings);
        assert_eq!(back.materials, section.materials);
        assert_eq!(back.sources, section.sources);
        assert_eq!(back.fit, section.fit);
        assert_eq!(back.budget, section.budget);
        assert!((back.field.density - section.field.density).abs() < 1.0e-5);
        assert!((back.field.phase - section.field.phase).abs() < 1.0e-5);
        assert_eq!(back.field.g, section.field.g);
        assert_eq!(back.field.sigma, section.field.sigma);
        assert_eq!(back.field.grid, section.field.grid);
        assert_eq!(back.field.dt, section.field.dt);
        assert_eq!(back.field.periodic, section.field.periodic);
    }

    #[test]
    fn material_keys_carry_no_acoustic_only_names() {
        let section = sample_section();
        let value = serde_json::to_value(&section).unwrap();
        let material = &value["materials"][0];
        for key in ["rho", "stiffness", "gamma"] {
            assert!(material.get(key).is_none(), "material still has {key}");
        }
        for key in ["density", "bulk_modulus", "damping", "cohesion"] {
            assert!(material.get(key).is_some(), "material lacks {key}");
        }
    }

    #[test]
    fn gpe_mapping_refuses_bad_grid_dt_and_potential() {
        let mut section = sample_section();
        section.field.grid[0] = 0;
        assert!(section.to_gpe_field().is_err());

        let mut section = sample_section();
        section.field.dt = f32::NAN;
        assert!(section.to_gpe_field().is_err());

        let mut field = sample_section().to_gpe_field().unwrap();
        field.potential[1] += 1.0;
        assert!(ComplexField::from_gpe_field(&field).is_err());
    }

    #[test]
    fn duplicate_coupling_mode_is_refused() {
        let mut section = sample_section();
        let mut duplicate = section.couplings[0].clone();
        duplicate.mode_id = 7;
        section.couplings.push(duplicate);
        assert!(section.validate().is_err());
    }

    #[test]
    fn legacy_record_without_field_defaults_to_the_linear_limit() {
        let section = sample_section();
        let mut json = serde_json::to_value(&section).unwrap();
        json.as_object_mut().unwrap().remove("field");
        let back: ContinuumSection = serde_json::from_value(json).unwrap();
        assert_eq!(back.field, ComplexField::default());
        back.validate().unwrap();
    }
}
