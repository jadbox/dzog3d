//! One material record, queried by every projection.
//!
//! Radiance, matter, contact, optics, and caustics read the same
//! `MaterialSection`. Fresnel reflectance, acoustic reflection, extinction, and
//! refraction are projections of that record, not separate material laws. The
//! engine does not branch on an object type: it evaluates the boundary
//! relation the record describes.

/// Constitutive and damage state shared by bulk, thin shell, contact, and
/// caustics. It extends the boundary record; it is not a second material law.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MaterialDamage {
    /// Shear modulus (Pa). `MaterialSection::stiffness` is the bulk modulus;
    /// together they are the isotropic elastic tensor.
    pub shear: f32,
    /// Accumulated plastic strain, 0 = elastic.
    pub plastic_strain: f32,
    /// Strain at first yield.
    pub yield_strain: f32,
    /// Linear hardening slope (Pa).
    pub hardening: f32,
    /// Energy per unit volume to fracture (J/m³).
    pub fracture_energy: f32,
    /// Dissipated plastic work per unit volume (J/m³).
    pub dissipation: f32,
    /// Damage, 0 = intact, 1 = failed; failed support becomes debris.
    pub damage: f32,
}

impl Default for MaterialDamage {
    fn default() -> Self {
        Self {
            shear: 40.0,
            plastic_strain: 0.0,
            yield_strain: 0.01,
            hardening: 0.0,
            fracture_energy: 1.0e3,
            dissipation: 0.0,
            damage: 0.0,
        }
    }
}

impl MaterialDamage {
    pub fn validate(&self) -> Result<(), String> {
        if !self.shear.is_finite()
            || self.shear < 0.0
            || !self.plastic_strain.is_finite()
            || self.plastic_strain < 0.0
            || !self.yield_strain.is_finite()
            || self.yield_strain <= 0.0
            || !self.hardening.is_finite()
            || self.hardening < 0.0
            || !self.fracture_energy.is_finite()
            || self.fracture_energy < 0.0
            || !self.dissipation.is_finite()
            || self.dissipation < 0.0
            || !self.damage.is_finite()
            || !(0.0..=1.0).contains(&self.damage)
        {
            return Err("material damage state is invalid".into());
        }
        Ok(())
    }
}

/// Analytic micro-form data on one material. The shader evaluates a height
/// profile from this record; the kind selects the profile, never a material
/// identity or a game branch.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MaterialForm {
    /// 0 none, 1 wood grain, 2 cloth weave, 3 brick chamfer, 4 tile grout,
    /// 5 sheet-metal corrugation, 6 troweled concrete.
    pub kind: u32,
    /// Relief weight, 0..1.
    pub depth: f32,
    /// Feature scale (cycles per metre or per UV).
    pub scale: f32,
    /// Grain/weave directionality, 0..1.
    pub anisotropy: f32,
}

impl MaterialForm {
    pub const NONE: u32 = 0;
    pub const WOOD: u32 = 1;
    pub const WEAVE: u32 = 2;
    pub const BRICK: u32 = 3;
    pub const TILE: u32 = 4;
    /// Trapezoidal sheet-metal ribs, paint wear, seams, and base grime.
    pub const CORRUGATED: u32 = 5;
    /// Troweled concrete: aggregate, mottle, stains, pits, hairline cracks.
    pub const CONCRETE: u32 = 6;

    pub fn packed(self) -> [f32; 4] {
        [self.kind as f32, self.depth, self.scale, self.anisotropy]
    }
}

/// Material fields shared by light and matter.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MaterialSection {
    pub albedo: [f32; 3],
    /// Appearance pattern relation: 0 wood, 1 cloth/weave, 2 plain, 3 brick,
    /// 4 checker/tile, 5 water. It is a pattern, never a transport law.
    pub pattern: u32,
    /// Secondary pattern colour (rings, mortar, weave).
    pub accent: [f32; 3],
    /// Pattern scale (bullseye/ring size); 0 disables the pattern.
    pub pattern_scale: f32,
    /// Analytic micro-form: grain, weave, chamfer, or grout. Data, not a
    /// material-identity branch in the shader.
    pub form: MaterialForm,
    /// Reverse-side appearance of the same boundary.
    pub back_albedo: [f32; 3],
    pub two_sided: bool,
    pub emission: f32,
    /// 0 = opaque, 1 = dielectric.
    pub transmission: f32,
    /// Dielectric index of refraction. Metal F0 uses `albedo`.
    pub ior: f32,
    /// Spectral spread of the dielectric IOR (red to blue). Zero is a neutral
    /// glass; the same boundary law is sampled at three wavelengths.
    pub dispersion: f32,
    /// 0 = dielectric, 1 = metal.
    pub metallic: f32,
    /// 0 = mirror, 1 = dull.
    pub roughness: f32,
    /// RGB extinction per metre at unit density.
    pub absorption: [f32; 3],
    /// Mass density (kg/m³).
    pub density: f32,
    /// Optical concentration: the multiplier on `absorption` for a dielectric
    /// path. Zero means the boundary is opaque; mass density is not reused.
    pub optical_density: f32,
    /// Acoustic impedance (Pa·s/m).
    pub impedance: f32,
    /// Cohesive strength (Pa); 0 means no tensile support.
    pub cohesion: f32,
    /// Constitutive stiffness (Pa); continuum materials read this.
    pub stiffness: f32,
    /// Constitutive damping, 0..1.
    pub damping: f32,
    /// Overpressure at which cohesion begins to erode.
    pub yield_pressure: f32,
    /// Cohesion lost per second per unit overpressure.
    pub erosion_rate: f32,
    /// Elastic velocity fraction returned by a contact on this boundary,
    /// 0..1. A pair takes the more dissipative value; the projector must not
    /// carry a second restitution.
    pub restitution: f32,
    /// Tangential coupling per unit normal impulse at a contact. The shaft,
    /// cloth, and ground read this field, not a solver argument.
    pub friction: f32,
    /// Constitutive/damage state. Bulk, shell, contact, and caustics read the
    /// same record; a dent, tear, or fracture is this state's consequence.
    pub damage: MaterialDamage,
    /// `1` when the surface's shading was observed, `0` when it was never seen.
    ///
    /// A material with no observed shading has no evidence for a strong light
    /// pool on it: the field may illuminate it, but not at a contrast the
    /// observation never licensed. The renderer reads this once per material to
    /// bound that contrast against the scene's observed class.
    pub evidence: f32,
}

impl Default for MaterialSection {
    fn default() -> Self {
        Self {
            albedo: [0.5; 3],
            pattern: 0,
            accent: [0.5; 3],
            pattern_scale: 0.0,
            form: MaterialForm::default(),
            back_albedo: [0.0; 3],
            two_sided: false,
            emission: 0.0,
            transmission: 0.0,
            ior: 1.5,
            dispersion: 0.0,
            metallic: 0.0,
            roughness: 0.5,
            absorption: [0.0; 3],
            density: 1.0,
            optical_density: 0.0,
            impedance: 0.0,
            cohesion: 1.0,
            stiffness: 100.0,
            damping: 0.1,
            yield_pressure: 10.0,
            erosion_rate: 0.01,
            restitution: 1.0,
            friction: 2.0,
            damage: MaterialDamage::default(),
            // Unlabelled is unobserved: a fit has to say so.
            evidence: 0.0,
        }
    }
}

impl MaterialSection {
    pub fn validate(&self) -> Result<(), String> {
        let finite = |values: &[f32]| values.iter().all(|value| value.is_finite());
        if !finite(&self.albedo)
            || self.albedo.iter().any(|value| *value < 0.0)
            || !finite(&self.accent)
            || !finite(&self.back_albedo)
            || !self.pattern_scale.is_finite()
            || self.pattern_scale < 0.0
            || !self.form.depth.is_finite()
            || !(0.0..=1.0).contains(&self.form.depth)
            || !self.form.scale.is_finite()
            || self.form.scale < 0.0
            || !self.form.anisotropy.is_finite()
            || !(0.0..=1.0).contains(&self.form.anisotropy)
            || !self.emission.is_finite()
            || self.emission < 0.0
            || !self.transmission.is_finite()
            || !(0.0..=1.0).contains(&self.transmission)
            || (self.transmission > 0.0 && self.metallic > 0.0)
            || !self.ior.is_finite()
            || self.ior < 1.0
            || !self.metallic.is_finite()
            || !(0.0..=1.0).contains(&self.metallic)
            || !self.roughness.is_finite()
            || !(0.0..=1.0).contains(&self.roughness)
            || !finite(&self.absorption)
            || self.absorption.iter().any(|value| *value < 0.0)
            || !self.density.is_finite()
            || self.density < 0.0
            || !self.optical_density.is_finite()
            || self.optical_density < 0.0
            || !self.impedance.is_finite()
            || self.impedance < 0.0
            || !self.cohesion.is_finite()
            || self.cohesion < 0.0
            || !self.restitution.is_finite()
            || !(0.0..=1.0).contains(&self.restitution)
            || !self.friction.is_finite()
            || self.friction < 0.0
        {
            return Err("material section is invalid".into());
        }
        Ok(())
    }

    /// Continuum validation: a constitutive section needs a positive density,
    /// stiffness, and yield pressure. Optical-only sections may leave density
    /// at zero and use the renderer validation above.
    pub fn validate_continuum(&self) -> Result<(), String> {
        for (name, value) in [
            ("density", self.density),
            ("stiffness", self.stiffness),
            ("yield_pressure", self.yield_pressure),
        ] {
            if !value.is_finite() || value <= 0.0 {
                return Err(format!(
                    "material {name} {value} is not positive and finite"
                ));
            }
        }
        if !self.damping.is_finite() || !(0.0..=1.0).contains(&self.damping) {
            return Err("material damping is outside [0, 1]".into());
        }
        if !self.cohesion.is_finite() || !(0.0..=1.0).contains(&self.cohesion) {
            return Err("material cohesion is outside [0, 1]".into());
        }
        if !self.erosion_rate.is_finite() || self.erosion_rate < 0.0 {
            return Err("material erosion rate is invalid".into());
        }
        self.damage.validate()?;
        Ok(())
    }

    /// Isotropic elastic moduli `(bulk, shear)` in Pa. The record's
    /// `stiffness` is the bulk modulus; the damage state carries the shear.
    pub fn elastic_moduli(&self) -> (f32, f32) {
        (self.stiffness.max(0.0), self.damage.shear.max(0.0))
    }

    /// Young's modulus from the isotropic moduli.
    pub fn youngs_modulus(&self) -> f32 {
        let (bulk, shear) = self.elastic_moduli();
        let denominator = 3.0 * bulk + shear;
        if denominator <= 1.0e-6 {
            return 0.0;
        }
        9.0 * bulk * shear / denominator
    }

    /// Poisson ratio from the isotropic moduli.
    pub fn poisson_ratio(&self) -> f32 {
        let (bulk, shear) = self.elastic_moduli();
        let denominator = 2.0 * (3.0 * bulk + shear);
        if denominator <= 1.0e-6 {
            return 0.0;
        }
        (3.0 * bulk - 2.0 * shear) / denominator
    }

    /// First-yield stress in the uniaxial projection.
    pub fn yield_stress(&self) -> f32 {
        self.damage.yield_strain * self.youngs_modulus().max(0.0)
    }

    pub fn wave_speed(&self) -> f32 {
        (self.stiffness / self.density.max(1.0e-6)).sqrt()
    }

    /// Effective acoustic impedance. An explicit impedance wins; otherwise it
    /// derives from density and stiffness.
    pub fn impedance(&self) -> f32 {
        if self.impedance > 0.0 {
            self.impedance
        } else {
            (self.density * self.stiffness).sqrt()
        }
    }

    pub fn reflection(a: Self, b: Self) -> f32 {
        let za = a.impedance();
        let zb = b.impedance();
        ((zb - za) / (zb + za).max(1.0e-6)).abs().clamp(0.0, 1.0)
    }

    /// Contact restitution of a pair: the softer (more dissipative) boundary
    /// governs. This is the one contact coefficient.
    pub fn contact_restitution(a: Self, b: Self) -> f32 {
        a.restitution.min(b.restitution)
    }

    /// Tangential coupling of a pair: the slipperier surface limits it.
    pub fn contact_friction(a: Self, b: Self) -> f32 {
        a.friction.min(b.friction)
    }

    pub fn transmission(a: Self, b: Self) -> f32 {
        let za = a.impedance();
        let zb = b.impedance();
        (2.0 * zb / (za + zb).max(1.0e-6)).clamp(0.0, 2.0)
    }

    /// Unpolarized Fresnel reflectance from an incident medium into this
    /// material. `cos_incident` is the cosine of the incidence angle.
    pub fn fresnel_reflectance(&self, cos_incident: f32, incident_ior: f32) -> f32 {
        fresnel_dielectric(
            cos_incident.clamp(0.0, 1.0),
            incident_ior.max(1.0e-4),
            self.ior.max(1.0e-4),
        )
    }

    /// Acoustic intensity reflectance at normal incidence against an incident
    /// impedance. This is the contact projection of the same record.
    pub fn acoustic_reflectance(&self, incident_impedance: f32) -> f32 {
        let z1 = incident_impedance.max(1.0e-6);
        let z2 = self.impedance().max(1.0e-6);
        let ratio = (z2 - z1) / (z2 + z1);
        ratio * ratio
    }

    /// Extinction per metre at the material's density.
    pub fn extinction(&self) -> [f32; 3] {
        [
            self.absorption[0] * self.density,
            self.absorption[1] * self.density,
            self.absorption[2] * self.density,
        ]
    }

    /// Derived acoustic speed. `impedance = density * speed`, so the record
    /// carries both the optical and the mechanical boundary.
    pub fn sound_speed(&self) -> f32 {
        if self.density > 1.0e-6 {
            self.impedance / self.density
        } else {
            0.0
        }
    }

    /// Snell refraction of `incident` about `normal`. Returns `None` on total
    /// internal reflection. `normal` must face the incident side.
    pub fn refract(
        &self,
        incident: [f32; 3],
        normal: [f32; 3],
        incident_ior: f32,
    ) -> Option<[f32; 3]> {
        let n1 = incident_ior.max(1.0e-4);
        let n2 = self.ior.max(1.0e-4);
        let incident = normalize(incident);
        let cos_i = -dot(incident, normal);
        let eta = n1 / n2;
        let sin2_t = eta * eta * (1.0 - cos_i * cos_i).max(0.0);
        if sin2_t > 1.0 {
            return None;
        }
        let cos_t = (1.0 - sin2_t).sqrt();
        let scale = eta * cos_i - cos_t;
        Some(normalize([
            eta * incident[0] + scale * normal[0],
            eta * incident[1] + scale * normal[1],
            eta * incident[2] + scale * normal[2],
        ]))
    }
}

/// Unpolarized Fresnel reflectance between two dielectrics.
pub fn fresnel_dielectric(cos_i: f32, n1: f32, n2: f32) -> f32 {
    let sin2_t = (n1 / n2) * (n1 / n2) * (1.0 - cos_i * cos_i).max(0.0);
    if sin2_t >= 1.0 {
        return 1.0;
    }
    let cos_t = (1.0 - sin2_t).sqrt();
    let rs = (n1 * cos_i - n2 * cos_t) / (n1 * cos_i + n2 * cos_t);
    let rp = (n1 * cos_t - n2 * cos_i) / (n1 * cos_t + n2 * cos_i);
    0.5 * (rs * rs + rp * rp)
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn normalize(v: [f32; 3]) -> [f32; 3] {
    let length = dot(v, v).sqrt().max(1.0e-9);
    [v[0] / length, v[1] / length, v[2] / length]
}

/// The water section used by both the optical chart and the caustic chart.
pub fn water_section() -> MaterialSection {
    MaterialSection {
        albedo: [0.03, 0.10, 0.14],
        transmission: 1.0,
        ior: 1.333,
        roughness: 0.05,
        absorption: [0.0007, 0.0018, 0.0024],
        density: 1000.0,
        optical_density: 1.0,
        impedance: 1.48e6,
        cohesion: 0.0728,
        ..MaterialSection::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fresnel_is_reciprocal_between_two_dielectrics() {
        let glass = MaterialSection {
            ior: 1.5,
            ..MaterialSection::default()
        };
        let theta = 30.0f32.to_radians();
        let forward = glass.fresnel_reflectance(theta.cos(), 1.0);
        let transmitted = (theta.sin() / 1.5).asin();
        let air = MaterialSection {
            ior: 1.0,
            ..MaterialSection::default()
        };
        let back = air.fresnel_reflectance(transmitted.cos(), 1.5);
        assert!((forward - back).abs() < 1.0e-4, "{forward} vs {back}");
    }

    #[test]
    fn acoustic_reflection_uses_the_same_record() {
        let matched = MaterialSection {
            impedance: 1.48e6,
            ..MaterialSection::default()
        };
        assert!(matched.acoustic_reflectance(1.48e6) < 1.0e-6);
        let rock = MaterialSection {
            impedance: 1.2e7,
            density: 2600.0,
            cohesion: 2.0e7,
            ..MaterialSection::default()
        };
        assert!(rock.acoustic_reflectance(1.48e6) > 0.4);
        // A solid boundary is a strong contact reflector and a weak tensile
        // carrier only through cohesion; the record carries both.
        assert!(rock.sound_speed() > 3000.0);
    }

    #[test]
    fn extinction_scales_with_density() {
        let water = water_section();
        let dense = MaterialSection {
            density: 2000.0,
            ..water
        };
        let a = water.extinction();
        let b = dense.extinction();
        for axis in 0..3 {
            assert!((b[axis] - 2.0 * a[axis]).abs() < 1.0e-9);
        }
    }

    #[test]
    fn refraction_bends_toward_the_normal_in_denser_media() {
        let water = water_section();
        let incident = normalize([0.5, -1.0, 0.0]);
        let normal = [0.0, 1.0, 0.0];
        let out = water.refract(incident, normal, 1.0).expect("refracted");
        assert!(out[1] < 0.0);
        assert!(out[0].abs() < incident[0].abs());
        // Total internal reflection from water back to air at a steep angle.
        let air = MaterialSection {
            ior: 1.0,
            ..MaterialSection::default()
        };
        assert!(air.refract([1.0, -0.2, 0.0], normal, 1.333).is_none());
    }

    #[test]
    fn contact_coefficients_are_the_record_and_are_form_invariant() {
        let arrow = MaterialSection {
            restitution: 0.2,
            ..MaterialSection::default()
        };
        let target = MaterialSection::default();
        assert!((MaterialSection::contact_restitution(arrow, target) - 0.2).abs() < 1.0e-6);
        // Symmetric, and independent of the optical form: only the field
        // decides. A different albedo/density/ior is the same boundary.
        let restyled = MaterialSection {
            restitution: 0.2,
            albedo: [0.95, 0.1, 0.4],
            density: 5000.0,
            ior: 2.1,
            ..MaterialSection::default()
        };
        assert!(
            (MaterialSection::contact_restitution(restyled, target) - 0.2).abs() < 1.0e-6,
            "restitution changed with the optical form"
        );
        assert!(
            (MaterialSection::contact_restitution(target, restyled) - 0.2).abs() < 1.0e-6,
            "restitution is not symmetric"
        );
        let slippery = MaterialSection {
            friction: 0.1,
            ..MaterialSection::default()
        };
        assert!((MaterialSection::contact_friction(target, slippery) - 0.1).abs() < 1.0e-6);
    }

    #[test]
    fn invalid_contact_coefficients_are_rejected() {
        let bad = MaterialSection {
            restitution: 1.5,
            ..MaterialSection::default()
        };
        assert!(bad.validate().is_err());
        let negative = MaterialSection {
            friction: -1.0,
            ..MaterialSection::default()
        };
        assert!(negative.validate().is_err());
    }
}
