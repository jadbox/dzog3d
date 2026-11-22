//! The corridor seed: a short vector of field quantities, not vertices.
//!
//! A generator is a section function of this seed. The same seed always emits
//! the same sections and the same Dzog scene.

/// One seed for the corrugated-walkway grammar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CorridorSeed {
    pub length: f32,
    pub width: f32,
    pub height: f32,
    /// Spacing of the ceiling ribs along the corridor.
    pub rib_pitch: f32,
    /// How far the ribs hang below the ceiling.
    pub rib_depth: f32,
    /// World-space pitch of the sheet-metal corrugation. Proposed by the
    /// oriented image probe; the fit may refine it.
    pub surface_pitch: f32,
    /// Observed fine sheet pitch for a Sheen ceiling. Zero falls back to the
    /// wall sheet pitch. This is a measured form scale, not a fit knob.
    pub ceiling_pitch: f32,
    /// Spacing of the left window bays.
    pub bay_pitch: f32,
    /// Clear opening width of one window bay.
    pub bay_width: f32,
    /// Enamel red of the right-hand sign wall.
    pub sign_red: [f32; 3],
    /// Where the sign segment starts along the corridor and how long it is.
    pub sign_start: f32,
    pub sign_length: f32,
    /// Reflectance gain on the proposed enamel colour. The proposal supplies
    /// hue and segment; the fit supplies how strongly that hue reflects under
    /// the reconstructed light. A scalar cannot collapse it to gray.
    pub sign_gain: f32,
    /// Unit vector azimuth/elevation toward the sun.
    pub sun_azimuth: f32,
    pub sun_elevation: f32,
    pub sun_intensity: f32,
    pub camera_height: f32,
    /// Lateral camera offset: the observer stands nearer one wall. This is a
    /// view relation, not a second room.
    pub camera_x: f32,
    pub camera_yaw: f32,
    pub camera_pitch: f32,
    pub camera_fov: f32,
    pub exposure: f32,
    pub lamps: u32,
    /// Observed chirality as a sign: +1 keeps the canonical red wall on the
    /// right, -1 reflects the complex. A field, not a scene flag.
    pub side: f32,
    /// Support openness in [0, 1]: 1 is a roofed section, 0 is open air.
    /// The roof/window family is the projection of the stronger field.
    pub roof: f32,
    /// Open-edge aperture in [0, 1]: 0 is a closed window wall, 1 is the
    /// hedge/trunk/canopy/lamp family.
    pub open_side: f32,
    /// Observed canopy colour from the bright top band.
    pub foliage: [f32; 3],
    /// Observed hedge colour from the green lower band.
    pub hedge: [f32; 3],
}

impl CorridorSeed {
    /// The neutral starting family: a plain corridor with a gray wall and a
    /// high sun. It knows nothing about the reference beyond the room size.
    pub fn neutral() -> Self {
        Self {
            length: 20.0,
            // Measured from the photograph's vanishing geometry: a narrow
            // service walkway, not a hall. The fit changes style and light;
            // the room extent is the frame's structural evidence.
            width: 2.8,
            height: 2.6,
            rib_pitch: 0.55,
            rib_depth: 0.20,
            surface_pitch: 0.18,
            ceiling_pitch: 0.0,
            bay_pitch: 3.0,
            bay_width: 1.9,
            sign_red: [0.32, 0.30, 0.30],
            sign_start: 0.0,
            sign_length: 20.0,
            sign_gain: 0.95,
            // A daylight corridor prior: low side sun, not a noon box.
            sun_azimuth: -0.80,
            sun_elevation: 0.35,
            sun_intensity: 3.0,
            camera_height: 1.35,
            camera_x: 0.30,
            camera_yaw: 0.0,
            camera_pitch: 0.015,
            camera_fov: 70.0,
            exposure: 0.90,
            lamps: 2,
            side: 1.0,
            roof: 1.0,
            open_side: 0.0,
            foliage: [0.62, 0.34, 0.12],
            hedge: [0.16, 0.28, 0.11],
        }
    }

    /// The hidden reference family used by the self-consistency demo: the
    /// long ribbed walkway, a low left sun, red enamel on the right, lamps.
    pub fn reference() -> Self {
        Self {
            length: 20.0,
            width: 2.8,
            height: 2.6,
            rib_pitch: 0.55,
            rib_depth: 0.20,
            surface_pitch: 0.18,
            ceiling_pitch: 0.0,
            bay_pitch: 2.6,
            bay_width: 1.9,
            sign_red: [0.55, 0.035, 0.04],
            sign_start: 3.5,
            sign_length: 8.5,
            sign_gain: 0.95,
            sun_azimuth: -1.15,
            sun_elevation: 0.32,
            sun_intensity: 6.0,
            camera_height: 1.45,
            camera_x: 0.26,
            camera_yaw: -0.02,
            camera_pitch: 0.015,
            camera_fov: 70.0,
            exposure: 0.95,
            lamps: 3,
            side: 1.0,
            roof: 1.0,
            open_side: 0.0,
            foliage: [0.62, 0.34, 0.12],
            hedge: [0.16, 0.28, 0.11],
        }
    }

    pub fn get(&self, param: Param) -> f32 {
        match param {
            Param::RibPitch => self.rib_pitch,
            Param::RibDepth => self.rib_depth,
            Param::SurfacePitch => self.surface_pitch,
            Param::CeilingPitch => self.ceiling_pitch,
            Param::BayPitch => self.bay_pitch,
            Param::BayWidth => self.bay_width,
            Param::SignR => self.sign_red[0],
            Param::SignG => self.sign_red[1],
            Param::SignB => self.sign_red[2],
            Param::SignStart => self.sign_start,
            Param::SignLength => self.sign_length,
            Param::SignGain => self.sign_gain,
            Param::SunAzimuth => self.sun_azimuth,
            Param::SunElevation => self.sun_elevation,
            Param::SunIntensity => self.sun_intensity,
            Param::CameraHeight => self.camera_height,
            Param::CameraX => self.camera_x,
            Param::CameraYaw => self.camera_yaw,
            Param::CameraPitch => self.camera_pitch,
            Param::CameraFov => self.camera_fov,
            Param::Exposure => self.exposure,
            Param::Lamps => self.lamps as f32,
            Param::Width => self.width,
        }
    }

    pub fn set(&mut self, param: Param, value: f32) {
        let value = value.clamp(param.min(), param.max());
        match param {
            Param::RibPitch => self.rib_pitch = value,
            Param::RibDepth => self.rib_depth = value,
            Param::SurfacePitch => self.surface_pitch = value,
            Param::CeilingPitch => self.ceiling_pitch = value,
            Param::BayPitch => self.bay_pitch = value,
            Param::BayWidth => self.bay_width = value,
            Param::SignR => self.sign_red[0] = value,
            Param::SignG => self.sign_red[1] = value,
            Param::SignB => self.sign_red[2] = value,
            Param::SignStart => {
                self.sign_start = value.clamp(0.0, (self.length - 2.0).max(0.0));
                self.sign_length = self.sign_length.min(self.length - self.sign_start);
            }
            Param::SignLength => {
                // Independent bound: `build` clips the segment to the room.
                // Clamping by the current start would make the parameter's
                // round-trip depend on visit order.
                self.sign_length = value.clamp(0.0, self.length);
            }
            Param::SignGain => self.sign_gain = value,
            Param::SunAzimuth => self.sun_azimuth = value,
            Param::SunElevation => self.sun_elevation = value,
            Param::SunIntensity => self.sun_intensity = value,
            Param::CameraHeight => self.camera_height = value,
            Param::CameraX => self.camera_x = value,
            Param::CameraYaw => self.camera_yaw = value,
            Param::CameraPitch => self.camera_pitch = value,
            Param::CameraFov => self.camera_fov = value,
            Param::Exposure => self.exposure = value,
            Param::Lamps => self.lamps = value.round() as u32,
            Param::Width => self.width = value.clamp(2.2, 6.5),
        }
    }

    /// One-line seed record for the walk viewer. Unlike the fit report this
    /// includes the measured room extent and the observed sign segment.
    pub fn encode(&self) -> String {
        let params = ALL_PARAMS
            .iter()
            .map(|param| format!("{}={:.4}", param.name(), self.get(*param)))
            .collect::<Vec<_>>()
            .join(" ");
        format!(
            "length={:.4} width={:.4} height={:.4} side={:.1} roof={:.3} open={:.3} foliage={:.4},{:.4},{:.4} hedge={:.4},{:.4},{:.4} {params}",
            self.length,
            self.width,
            self.height,
            self.side.signum(),
            self.roof.clamp(0.0, 1.0),
            self.open_side.clamp(0.0, 1.0),
            self.foliage[0],
            self.foliage[1],
            self.foliage[2],
            self.hedge[0],
            self.hedge[1],
            self.hedge[2]
        )
    }

    /// Parse `encode`. Structure and appearance round-trip without a renderer,
    /// so a saved level can be walked without repeating the fit.
    pub fn from_encoded(text: &str) -> Result<Self, String> {
        let mut seed = Self::neutral();
        for token in text.split_whitespace() {
            let (name, raw) = token
                .split_once('=')
                .ok_or_else(|| format!("seed token is not key=value: {token}"))?;
            if name == "foliage" || name == "hedge" {
                let mut channels = [0.0f32; 3];
                for (slot, part) in channels.iter_mut().zip(raw.split(',')) {
                    *slot = part
                        .parse::<f32>()
                        .map_err(|error| format!("seed {name}: {error}"))?;
                }
                if name == "foliage" {
                    seed.foliage = channels;
                } else {
                    seed.hedge = channels;
                }
                continue;
            }
            let value = raw
                .parse::<f32>()
                .map_err(|error| format!("seed {name}: {error}"))?;
            match name {
                "length" => seed.length = value.max(1.0),
                "width" => seed.width = value.max(0.5),
                "height" => seed.height = value.max(0.5),
                // Legacy keys from the two-family experiments.
                "mirror" => seed.side = if value > 0.5 { -1.0 } else { 1.0 },
                "outdoor" => {
                    seed.roof = 1.0 - value.clamp(0.0, 1.0);
                    seed.open_side = value.clamp(0.0, 1.0);
                }
                "side" => seed.side = if value < 0.0 { -1.0 } else { 1.0 },
                "roof" => seed.roof = value.clamp(0.0, 1.0),
                "open" => seed.open_side = value.clamp(0.0, 1.0),
                _ => {
                    let param = Param::from_name(name)
                        .ok_or_else(|| format!("unknown seed key: {name}"))?;
                    seed.set(param, value);
                }
            }
        }
        Ok(seed)
    }
}

impl Default for CorridorSeed {
    fn default() -> Self {
        Self::neutral()
    }
}

/// One fitted parameter. The enum is the grammar's exposed knobs; adding a
/// generator node adds parameters here, not a new scene type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Param {
    RibPitch,
    RibDepth,
    SurfacePitch,
    CeilingPitch,
    BayPitch,
    BayWidth,
    SignR,
    SignG,
    SignB,
    SignStart,
    SignLength,
    SignGain,
    SunAzimuth,
    SunElevation,
    SunIntensity,
    CameraHeight,
    CameraX,
    CameraYaw,
    CameraPitch,
    CameraFov,
    Exposure,
    Lamps,
    /// Path width. Length and height are measured structure; width is refined
    /// by the fit within the frame's plausible span.
    Width,
}

/// Parameters the demo fits. Length and height are measured structure; the
/// path width starts there and refines within [2.2, 6.5] m because one frame
/// underdetermines the lateral span.
/// Appearance is proposed from the image (the enamel colour); the fit tunes
/// structure, view, and light. Keeping colour out of the descent stops a
/// misaligned region from collapsing a saturated proposal to gray.
pub const FIT_PARAMS: [Param; 15] = [
    Param::RibPitch,
    Param::RibDepth,
    Param::BayPitch,
    Param::BayWidth,
    Param::SignGain,
    Param::SunAzimuth,
    Param::SunElevation,
    Param::SunIntensity,
    Param::CameraHeight,
    Param::CameraX,
    Param::CameraYaw,
    Param::CameraPitch,
    Param::Exposure,
    Param::Lamps,
    Param::Width,
];

/// Every seed quantity, including the observed segment that the fit does not
/// touch. `encode`/`from_encoded` use this order.
pub const ALL_PARAMS: [Param; 22] = [
    Param::RibPitch,
    Param::RibDepth,
    Param::SurfacePitch,
    Param::CeilingPitch,
    Param::BayPitch,
    Param::BayWidth,
    Param::SignR,
    Param::SignG,
    Param::SignB,
    Param::SignStart,
    Param::SignLength,
    Param::SignGain,
    Param::SunAzimuth,
    Param::SunElevation,
    Param::SunIntensity,
    Param::CameraHeight,
    Param::CameraX,
    Param::CameraYaw,
    Param::CameraPitch,
    Param::CameraFov,
    Param::Exposure,
    Param::Lamps,
];

impl Param {
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "rib_pitch" => Param::RibPitch,
            "rib_depth" => Param::RibDepth,
            "surface_pitch" => Param::SurfacePitch,
            "ceiling_pitch" => Param::CeilingPitch,
            "bay_pitch" => Param::BayPitch,
            "bay_width" => Param::BayWidth,
            "sign_r" => Param::SignR,
            "sign_g" => Param::SignG,
            "sign_b" => Param::SignB,
            "sign_start" => Param::SignStart,
            "sign_length" => Param::SignLength,
            "sign_gain" => Param::SignGain,
            "sun_azimuth" => Param::SunAzimuth,
            "sun_elevation" => Param::SunElevation,
            "sun_intensity" => Param::SunIntensity,
            "camera_height" => Param::CameraHeight,
            "camera_x" => Param::CameraX,
            "camera_yaw" => Param::CameraYaw,
            "camera_pitch" => Param::CameraPitch,
            "camera_fov" => Param::CameraFov,
            "exposure" => Param::Exposure,
            "lamps" => Param::Lamps,
            "path_width" => Param::Width,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Param::RibPitch => "rib_pitch",
            Param::RibDepth => "rib_depth",
            Param::SurfacePitch => "surface_pitch",
            Param::CeilingPitch => "ceiling_pitch",
            Param::BayPitch => "bay_pitch",
            Param::BayWidth => "bay_width",
            Param::SignR => "sign_r",
            Param::SignG => "sign_g",
            Param::SignB => "sign_b",
            Param::SignStart => "sign_start",
            Param::SignLength => "sign_length",
            Param::SignGain => "sign_gain",
            Param::SunAzimuth => "sun_azimuth",
            Param::SunElevation => "sun_elevation",
            Param::SunIntensity => "sun_intensity",
            Param::CameraHeight => "camera_height",
            Param::CameraX => "camera_x",
            Param::CameraYaw => "camera_yaw",
            Param::CameraPitch => "camera_pitch",
            Param::CameraFov => "camera_fov",
            Param::Exposure => "exposure",
            Param::Lamps => "lamps",
            Param::Width => "path_width",
        }
    }

    pub fn min(self) -> f32 {
        match self {
            Param::RibPitch => 0.55,
            Param::RibDepth => 0.01,
            Param::SurfacePitch => 0.06,
            Param::CeilingPitch => 0.0,
            Param::BayPitch => 1.8,
            Param::BayWidth => 0.8,
            Param::SignR => 0.0,
            Param::SignG => 0.0,
            Param::SignB => 0.0,
            Param::SignStart => 0.0,
            Param::SignLength => 0.0,
            Param::SignGain => 0.35,
            Param::SunAzimuth => -2.6,
            Param::SunElevation => 0.05,
            Param::SunIntensity => 0.2,
            Param::CameraHeight => 0.9,
            Param::CameraX => -0.8,
            Param::CameraYaw => -0.3,
            Param::CameraPitch => -0.6,
            Param::CameraFov => 40.0,
            Param::Exposure => 0.55,
            Param::Lamps => 0.0,
            Param::Width => 2.2,
        }
    }

    pub fn max(self) -> f32 {
        match self {
            Param::RibPitch => 2.2,
            Param::RibDepth => 0.40,
            Param::SurfacePitch => 0.70,
            Param::CeilingPitch => 0.80,
            Param::BayPitch => 4.8,
            Param::BayWidth => 3.0,
            Param::SignR => 0.8,
            Param::SignG => 0.5,
            Param::SignB => 0.5,
            Param::SignStart => 16.0,
            Param::SignLength => 20.0,
            Param::SignGain => 0.95,
            Param::SunAzimuth => 2.6,
            Param::SunElevation => 1.2,
            Param::SunIntensity => 10.0,
            Param::CameraHeight => 2.1,
            Param::CameraX => 1.05,
            Param::CameraYaw => 0.3,
            Param::CameraPitch => 0.6,
            Param::CameraFov => 110.0,
            Param::Exposure => 1.25,
            Param::Lamps => 5.0,
            Param::Width => 6.5,
        }
    }

    /// One coarse step at the first pass; the fit halves it per pass.
    pub fn step(self) -> f32 {
        match self {
            Param::RibPitch => 0.25,
            Param::RibDepth => 0.04,
            Param::SurfacePitch => 0.04,
            Param::CeilingPitch => 0.03,
            Param::BayPitch => 0.4,
            Param::BayWidth => 0.3,
            Param::SignR => 0.12,
            Param::SignG => 0.08,
            Param::SignB => 0.08,
            Param::SignStart => 0.8,
            Param::SignLength => 1.2,
            Param::SignGain => 0.08,
            Param::SunAzimuth => 0.30,
            Param::SunElevation => 0.18,
            Param::SunIntensity => 1.2,
            Param::CameraHeight => 0.12,
            Param::CameraX => 0.08,
            Param::CameraYaw => 0.04,
            Param::CameraPitch => 0.04,
            Param::CameraFov => 2.0,
            Param::Exposure => 0.08,
            Param::Lamps => 1.0,
            Param::Width => 0.30,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parameter_roundtrip_clamps() {
        let mut seed = CorridorSeed::neutral();
        for param in FIT_PARAMS {
            seed.set(param, param.min());
            assert!((seed.get(param) - param.min()).abs() < 1.0e-5);
            seed.set(param, param.max());
            assert!((seed.get(param) - param.max()).abs() < 1.0e-5);
            seed.set(param, 1.0e9);
            assert!(seed.get(param) <= param.max());
        }
    }

    #[test]
    fn encoded_seed_roundtrips() {
        let seed = CorridorSeed::reference();
        let decoded = CorridorSeed::from_encoded(&seed.encode()).expect("decoded seed");
        assert_eq!(seed, decoded);
    }

    #[test]
    fn reference_differs_from_neutral() {
        let a = CorridorSeed::neutral();
        let b = CorridorSeed::reference();
        let different = FIT_PARAMS
            .iter()
            .filter(|param| (a.get(**param) - b.get(**param)).abs() > 1.0e-4)
            .count();
        assert!(different >= 8, "the reference must exercise the grammar");
    }
}
