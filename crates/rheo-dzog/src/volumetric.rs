//! Single-scattering participating media.
//!
//! A `ScatterVolume` is a coarse 3D source field: the radiance scattered
//! toward the camera per unit length, already attenuated from each light to
//! the cell. The renderer integrates it along the view ray and applies the
//! view transmittance. The same structural/optical transport closure that
//! shades surfaces builds the volume, so lamp shafts are shadowed by the same
//! field without a screen-space god-ray pass.

use crate::gi::ColoredLight;

const PHASE_ISOTROPIC: f32 = 1.0 / (4.0 * std::f32::consts::PI);

/// Participating medium used to bake a single-scattering field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParticipatingMedium {
    /// Extinction/scattering density (1/m).
    pub density: f32,
    /// RGB scattering albedo.
    pub albedo: [f32; 3],
}

impl ParticipatingMedium {
    pub fn validate(&self) -> Result<(), String> {
        if !self.density.is_finite()
            || self.density < 0.0
            || !self
                .albedo
                .iter()
                .all(|value| value.is_finite() && *value >= 0.0)
        {
            return Err("participating medium is invalid".into());
        }
        Ok(())
    }
}

/// Coarse RGB in-scattering source field.
#[derive(Clone, Debug, PartialEq)]
pub struct ScatterVolume {
    pub dims: [usize; 3],
    pub min: [f32; 3],
    pub max: [f32; 3],
    /// Medium density used for the view transmittance.
    pub density: f32,
    pub rgb: Vec<[f32; 3]>,
}

impl ScatterVolume {
    pub fn bake_with_transport<F>(
        min: [f32; 3],
        max: [f32; 3],
        dims: [usize; 3],
        lights: &[ColoredLight],
        medium: ParticipatingMedium,
        transport: F,
    ) -> Result<Self, String>
    where
        F: Fn([f32; 3], [f32; 3]) -> [f32; 3],
    {
        if !min.iter().chain(max.iter()).all(|value| value.is_finite())
            || (0..3).any(|axis| min[axis] >= max[axis])
        {
            return Err("scatter bounds must be finite and min < max".into());
        }
        if dims.contains(&0) || dims.iter().any(|size| *size > 64) {
            return Err("scatter dims must be in 1..=64".into());
        }
        medium.validate()?;
        for light in lights {
            if !light
                .position
                .iter()
                .chain(light.color.iter())
                .all(|value| value.is_finite())
                || !light.intensity.is_finite()
                || light.intensity < 0.0
                || light.color.iter().any(|value| *value < 0.0)
            {
                return Err("scatter light is invalid".into());
            }
        }
        let count = dims[0] * dims[1] * dims[2];
        let mut rgb = vec![[0.0f32; 3]; count];
        for z in 0..dims[2] {
            for y in 0..dims[1] {
                for x in 0..dims[0] {
                    let p = [
                        min[0] + (x as f32 + 0.5) / dims[0] as f32 * (max[0] - min[0]),
                        min[1] + (y as f32 + 0.5) / dims[1] as f32 * (max[1] - min[1]),
                        min[2] + (z as f32 + 0.5) / dims[2] as f32 * (max[2] - min[2]),
                    ];
                    let mut value = [0.0f32; 3];
                    for light in lights {
                        let offset = [
                            light.position[0] - p[0],
                            light.position[1] - p[1],
                            light.position[2] - p[2],
                        ];
                        let distance2 =
                            offset[0] * offset[0] + offset[1] * offset[1] + offset[2] * offset[2];
                        let distance = distance2.sqrt();
                        let attenuation = 1.0 / (0.6 + distance2);
                        let light_transmittance = transport(p, light.position);
                        let fog_transmittance = (-medium.density * distance).exp();
                        let weight = light.intensity
                            * attenuation
                            * PHASE_ISOTROPIC
                            * medium.density
                            * fog_transmittance
                            * light.spot_factor(p);
                        for channel in 0..3 {
                            value[channel] += light.color[channel]
                                * medium.albedo[channel]
                                * light_transmittance[channel]
                                * weight;
                        }
                    }
                    rgb[(z * dims[1] + y) * dims[0] + x] = value;
                }
            }
        }
        Ok(Self {
            dims,
            min,
            max,
            density: medium.density,
            rgb,
        })
    }

    pub fn energy(&self) -> f64 {
        self.rgb
            .iter()
            .map(|value| f64::from(value[0] + value[1] + value[2]))
            .sum()
    }

    /// RGBA8 encoding; `scale` maps full intensity to 255.
    pub fn bytes(&self, scale: f32) -> Result<Vec<u8>, String> {
        if !scale.is_finite() || scale <= 0.0 {
            return Err("scatter scale must be positive and finite".into());
        }
        let mut bytes = Vec::with_capacity(self.rgb.len() * 4);
        for value in &self.rgb {
            for channel in &value[..3] {
                bytes.push(((channel / scale).clamp(0.0, 1.0) * 255.0).round() as u8);
            }
            bytes.push(255);
        }
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lights() -> [ColoredLight; 1] {
        [ColoredLight {
            position: [0.0, 1.0, 4.0],
            color: [1.0, 0.8, 0.6],
            intensity: 16.0,
            direction: [0.0; 3],
            outer_cos: -1.0,
            inner_cos: -1.0,
        }]
    }

    #[test]
    fn scatter_bakes_and_is_deterministic() {
        let volume = ScatterVolume::bake_with_transport(
            [-2.0, 0.0, -2.0],
            [2.0, 2.0, 2.0],
            [8, 8, 8],
            &lights(),
            ParticipatingMedium {
                density: 0.1,
                albedo: [1.0; 3],
            },
            |_, _| [1.0; 3],
        )
        .unwrap();
        assert!(volume.energy() > 0.0);
        let again = ScatterVolume::bake_with_transport(
            [-2.0, 0.0, -2.0],
            [2.0, 2.0, 2.0],
            [8, 8, 8],
            &lights(),
            ParticipatingMedium {
                density: 0.1,
                albedo: [1.0; 3],
            },
            |_, _| [1.0; 3],
        )
        .unwrap();
        assert_eq!(volume, again);
        let bytes = volume.bytes(1.0).unwrap();
        assert_eq!(bytes.len(), volume.rgb.len() * 4);
    }

    #[test]
    fn occluded_transport_removes_scatter() {
        let volume = ScatterVolume::bake_with_transport(
            [-2.0, 0.0, -2.0],
            [2.0, 2.0, 2.0],
            [8, 8, 8],
            &lights(),
            ParticipatingMedium {
                density: 0.1,
                albedo: [1.0; 3],
            },
            |_, _| [0.0; 3],
        )
        .unwrap();
        assert_eq!(volume.energy(), 0.0);
    }

    #[test]
    fn invalid_scatter_inputs_are_refused() {
        let light = lights();
        let medium = ParticipatingMedium {
            density: 0.1,
            albedo: [1.0; 3],
        };
        assert!(
            ScatterVolume::bake_with_transport(
                [0.0; 3],
                [0.0; 3],
                [8, 8, 8],
                &light,
                medium,
                |_, _| [1.0; 3],
            )
            .is_err()
        );
        assert!(
            ScatterVolume::bake_with_transport(
                [0.0; 3],
                [1.0; 3],
                [0, 8, 8],
                &light,
                medium,
                |_, _| [1.0; 3],
            )
            .is_err()
        );
        assert!(
            ScatterVolume::bake_with_transport(
                [0.0; 3],
                [1.0; 3],
                [8, 8, 8],
                &light,
                ParticipatingMedium {
                    density: -1.0,
                    albedo: [1.0; 3],
                },
                |_, _| [1.0; 3],
            )
            .is_err()
        );
        let volume = ScatterVolume::bake_with_transport(
            [0.0; 3],
            [1.0; 3],
            [8, 8, 8],
            &light,
            medium,
            |_, _| [1.0; 3],
        )
        .unwrap();
        assert!(volume.bytes(0.0).is_err());
    }
}
