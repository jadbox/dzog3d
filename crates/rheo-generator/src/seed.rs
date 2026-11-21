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
    /// Spacing of the left window bays.
    pub bay_pitch: f32,
    /// Clear opening width of one window bay.
    pub bay_width: f32,
    /// Enamel red of the right-hand sign wall.
    pub sign_red: [f32; 3],
    /// Unit vector azimuth/elevation toward the sun.
    pub sun_azimuth: f32,
    pub sun_elevation: f32,
    pub sun_intensity: f32,
    pub camera_height: f32,
    pub camera_yaw: f32,
    pub lamps: u32,
}

impl CorridorSeed {
    /// The neutral starting family: a plain corridor with a gray wall and a
    /// high sun. It knows nothing about the reference beyond the room size.
    pub fn neutral() -> Self {
        Self {
            length: 20.0,
            width: 4.4,
            height: 3.2,
            rib_pitch: 1.8,
            rib_depth: 0.04,
            bay_pitch: 4.0,
            bay_width: 2.8,
            sign_red: [0.32, 0.30, 0.30],
            sun_azimuth: 0.35,
            sun_elevation: 0.80,
            sun_intensity: 1.6,
            camera_height: 1.35,
            camera_yaw: 0.02,
            lamps: 1,
        }
    }

    /// The hidden reference family used by the self-consistency demo: the
    /// long ribbed walkway, a low left sun, red enamel on the right, lamps.
    pub fn reference() -> Self {
        Self {
            length: 20.0,
            width: 4.4,
            height: 3.2,
            rib_pitch: 0.9,
            rib_depth: 0.16,
            bay_pitch: 2.6,
            bay_width: 1.9,
            sign_red: [0.55, 0.035, 0.04],
            sun_azimuth: -1.15,
            sun_elevation: 0.32,
            sun_intensity: 6.0,
            camera_height: 1.55,
            camera_yaw: -0.02,
            lamps: 3,
        }
    }

    pub fn get(&self, param: Param) -> f32 {
        match param {
            Param::RibPitch => self.rib_pitch,
            Param::RibDepth => self.rib_depth,
            Param::BayPitch => self.bay_pitch,
            Param::BayWidth => self.bay_width,
            Param::SignR => self.sign_red[0],
            Param::SignG => self.sign_red[1],
            Param::SignB => self.sign_red[2],
            Param::SunAzimuth => self.sun_azimuth,
            Param::SunElevation => self.sun_elevation,
            Param::SunIntensity => self.sun_intensity,
            Param::CameraHeight => self.camera_height,
            Param::CameraYaw => self.camera_yaw,
            Param::Lamps => self.lamps as f32,
        }
    }

    pub fn set(&mut self, param: Param, value: f32) {
        let value = value.clamp(param.min(), param.max());
        match param {
            Param::RibPitch => self.rib_pitch = value,
            Param::RibDepth => self.rib_depth = value,
            Param::BayPitch => self.bay_pitch = value,
            Param::BayWidth => self.bay_width = value,
            Param::SignR => self.sign_red[0] = value,
            Param::SignG => self.sign_red[1] = value,
            Param::SignB => self.sign_red[2] = value,
            Param::SunAzimuth => self.sun_azimuth = value,
            Param::SunElevation => self.sun_elevation = value,
            Param::SunIntensity => self.sun_intensity = value,
            Param::CameraHeight => self.camera_height = value,
            Param::CameraYaw => self.camera_yaw = value,
            Param::Lamps => self.lamps = value.round() as u32,
        }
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
    BayPitch,
    BayWidth,
    SignR,
    SignG,
    SignB,
    SunAzimuth,
    SunElevation,
    SunIntensity,
    CameraHeight,
    CameraYaw,
    Lamps,
}

/// Parameters the demo fits. Room dimensions are structure, measured first;
/// the fit changes the style and light inside them.
pub const FIT_PARAMS: [Param; 13] = [
    Param::RibPitch,
    Param::RibDepth,
    Param::BayPitch,
    Param::BayWidth,
    Param::SignR,
    Param::SignG,
    Param::SignB,
    Param::SunAzimuth,
    Param::SunElevation,
    Param::SunIntensity,
    Param::CameraHeight,
    Param::CameraYaw,
    Param::Lamps,
];

impl Param {
    pub fn name(self) -> &'static str {
        match self {
            Param::RibPitch => "rib_pitch",
            Param::RibDepth => "rib_depth",
            Param::BayPitch => "bay_pitch",
            Param::BayWidth => "bay_width",
            Param::SignR => "sign_r",
            Param::SignG => "sign_g",
            Param::SignB => "sign_b",
            Param::SunAzimuth => "sun_azimuth",
            Param::SunElevation => "sun_elevation",
            Param::SunIntensity => "sun_intensity",
            Param::CameraHeight => "camera_height",
            Param::CameraYaw => "camera_yaw",
            Param::Lamps => "lamps",
        }
    }

    pub fn min(self) -> f32 {
        match self {
            Param::RibPitch => 0.55,
            Param::RibDepth => 0.01,
            Param::BayPitch => 1.8,
            Param::BayWidth => 0.8,
            Param::SignR => 0.0,
            Param::SignG => 0.0,
            Param::SignB => 0.0,
            Param::SunAzimuth => -2.6,
            Param::SunElevation => 0.05,
            Param::SunIntensity => 0.2,
            Param::CameraHeight => 0.9,
            Param::CameraYaw => -0.3,
            Param::Lamps => 0.0,
        }
    }

    pub fn max(self) -> f32 {
        match self {
            Param::RibPitch => 2.2,
            Param::RibDepth => 0.24,
            Param::BayPitch => 4.8,
            Param::BayWidth => 3.0,
            Param::SignR => 0.8,
            Param::SignG => 0.5,
            Param::SignB => 0.5,
            Param::SunAzimuth => 2.6,
            Param::SunElevation => 1.2,
            Param::SunIntensity => 10.0,
            Param::CameraHeight => 2.1,
            Param::CameraYaw => 0.3,
            Param::Lamps => 5.0,
        }
    }

    /// One coarse step at the first pass; the fit halves it per pass.
    pub fn step(self) -> f32 {
        match self {
            Param::RibPitch => 0.25,
            Param::RibDepth => 0.04,
            Param::BayPitch => 0.4,
            Param::BayWidth => 0.3,
            Param::SignR => 0.12,
            Param::SignG => 0.08,
            Param::SignB => 0.08,
            Param::SunAzimuth => 0.30,
            Param::SunElevation => 0.18,
            Param::SunIntensity => 1.2,
            Param::CameraHeight => 0.12,
            Param::CameraYaw => 0.04,
            Param::Lamps => 1.0,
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
