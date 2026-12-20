//! Core p-set atom/plane/heat records (HM6 seed migration).
//!
//! The sparse seed atom is a plane distinction plus heat and provenance; it is
//! represented in the pure core crate so the seed codec and renderer read the
//! same pre-space atom law. Observed never upgrades; free-space planes have a
//! zero normal and zero offset.

use serde::{Deserialize, Serialize};

use crate::provenance::Origin;

/// One PGA boundary plane in the seed: normalized normal, offset, aperture and
/// two-sided transmission.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeedPlane {
    pub normal: [f32; 3],
    pub offset: f32,
    pub aperture: f32,
    pub transmission: f32,
}

impl Default for SeedPlane {
    fn default() -> Self {
        Self {
            normal: [0.0, 0.0, 0.0],
            offset: 0.0,
            aperture: 0.0,
            transmission: 1.0,
        }
    }
}

impl SeedPlane {
    pub fn new(
        normal: [f32; 3],
        offset: f32,
        aperture: f32,
        transmission: f32,
    ) -> Result<Self, String> {
        let length = (normal[0] * normal[0] + normal[1] * normal[1] + normal[2] * normal[2]).sqrt();
        if !length.is_finite() {
            return Err("seed plane normal is not finite".into());
        }
        if length > 1.0e-6 && (length - 1.0).abs() > 1.0e-3 {
            return Err(format!("seed plane normal length {length} is not unit"));
        }
        if !offset.is_finite()
            || !aperture.is_finite()
            || !transmission.is_finite()
            || !(0.0..=1.0).contains(&aperture)
            || !(0.0..=1.0).contains(&transmission)
        {
            return Err("seed plane aperture/transmission is invalid".into());
        }
        let normal = if length > 1.0e-6 {
            [normal[0] / length, normal[1] / length, normal[2] / length]
        } else {
            [0.0; 3]
        };
        Ok(Self {
            normal,
            offset,
            aperture,
            transmission,
        })
    }

    /// The plane is a free-space marker when the normal is zero.
    pub fn is_free_space(&self) -> bool {
        self.normal == [0.0; 3]
    }
}

/// The four distinction channels. Each is normalized to `[0, 1]`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SeedHeat {
    /// Geometry: normal/depth discontinuity.
    pub geometry: f32,
    /// Material: chromatic albedo and roughness gradient.
    pub material: f32,
    /// Aperture: sky, glazing, water horizon, transmission confidence.
    pub aperture: f32,
    /// Scale: local structure-tensor frequency.
    pub scale: f32,
}

impl SeedHeat {
    pub fn new(geometry: f32, material: f32, aperture: f32, scale: f32) -> Result<Self, String> {
        let values = [geometry, material, aperture, scale];
        if values
            .iter()
            .any(|v| !v.is_finite() || !(0.0..=1.0).contains(v))
        {
            return Err("seed heat channel is outside [0, 1]".into());
        }
        Ok(Self {
            geometry,
            material,
            aperture,
            scale,
        })
    }

    pub fn as_array(self) -> [f32; 4] {
        [self.geometry, self.material, self.aperture, self.scale]
    }
}

/// One sparse p-set atom at one scale.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeedAtom {
    pub position: [f32; 3],
    pub plane: SeedPlane,
    /// Two-sided distinction `[A, B, curvature, aperture]`.
    pub distinction: [f32; 4],
    pub heat: SeedHeat,
    /// Scale index, 0 is the support cell.
    pub scale: u8,
    /// Material index into `ImplicateSeed::materials`.
    pub material: u16,
    pub provenance: Origin,
    /// Number of observed samples that support the atom; 0 is inferred.
    pub observations: u16,
    /// RMS distance of the observed samples to the fitted plane, in metres.
    pub residual: f32,
}

impl SeedAtom {
    /// Validate one atom; the codec and the enfolder share this law.
    pub fn validate(&self, levels: u8, materials: usize) -> Result<(), String> {
        if self.position.iter().any(|v| !v.is_finite()) {
            return Err("seed atom position is not finite".into());
        }
        if self.scale >= levels {
            return Err(format!(
                "seed atom scale {} is outside 0..{levels}",
                self.scale
            ));
        }
        if self.material as usize >= materials {
            return Err(format!(
                "seed atom material {} is outside 0..{materials}",
                self.material
            ));
        }
        if self.distinction.iter().any(|v| !v.is_finite()) {
            return Err("seed atom distinction is not finite".into());
        }
        if !(0.0..=1.0).contains(&self.distinction[3]) {
            return Err("seed atom aperture is outside [0, 1]".into());
        }
        if self.plane.is_free_space() {
            if self.plane.offset != 0.0 {
                return Err("free-space seed plane has a non-zero offset".into());
            }
        } else {
            let length = (self.plane.normal[0] * self.plane.normal[0]
                + self.plane.normal[1] * self.plane.normal[1]
                + self.plane.normal[2] * self.plane.normal[2])
                .sqrt();
            if (length - 1.0).abs() > 1.0e-3 {
                return Err("seed atom plane normal is not unit".into());
            }
            if !self.plane.offset.is_finite() {
                return Err("seed atom plane offset is not finite".into());
            }
        }
        if !(0.0..=1.0).contains(&self.plane.aperture)
            || !(0.0..=1.0).contains(&self.plane.transmission)
        {
            return Err("seed atom plane is outside [0, 1]".into());
        }
        if !self.residual.is_finite() || self.residual < 0.0 {
            return Err("seed atom residual is invalid".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seed_atom_validates_plane_heat_and_free_space_rules() {
        let plane = SeedPlane::new([0.0, 1.0, 0.0], 0.5, 0.2, 0.8).unwrap();
        let heat = SeedHeat::new(0.2, 0.3, 0.4, 0.5).unwrap();
        let atom = SeedAtom {
            position: [1.0, 2.0, 3.0],
            plane,
            distinction: [0.5, 0.4, 0.1, 0.2],
            heat,
            scale: 0,
            material: 0,
            provenance: Origin::Observed,
            observations: 2,
            residual: 0.01,
        };
        atom.validate(2, 1).unwrap();
        assert_eq!(heat.as_array(), [0.2, 0.3, 0.4, 0.5]);
        assert!(!plane.is_free_space());
        assert!(SeedHeat::new(1.2, 0.0, 0.0, 0.0).is_err());
        assert!(SeedPlane::new([0.0, 1.0, 0.0], 0.0, 2.0, 1.0).is_err());
        let free = SeedPlane::new([0.0, 0.0, 0.0], 0.0, 0.0, 1.0).unwrap();
        assert!(free.is_free_space());
        let mut bad = atom;
        bad.plane = SeedPlane::new([0.0, 0.0, 0.0], 1.0, 0.0, 1.0).unwrap();
        assert!(bad.validate(2, 1).is_err());
        bad.plane = plane;
        bad.distinction[3] = 1.5;
        assert!(bad.validate(2, 1).is_err());
    }
}
