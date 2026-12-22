//! Core whole-video biome record container (HM6 seed migration).
//!
//! The biome is the ordered p-set/contact record tying observed regions,
//! contact edges, recurrent motors, world objects and merge policy to the
//! source/observer digests. The record container is generic over the engine's
//! region/contact/object detail types so the pure core owns the seed schema and
//! summary without depending on video/scene codecs.

use serde::{Deserialize, Serialize};

fn empty_vec<T>() -> Vec<T> {
    Vec::new()
}

fn none<T>() -> Option<T> {
    None
}

/// Measured similarity from the observer/evidence gauge to the scene gauge:
/// `scene = scale * (rotation @ evidence - origin)`. Carrying it with the
/// biome keeps measured support frames, contact motors and observed shell
/// atoms in one frame instead of silently mixing gauges.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BiomeFrame {
    pub origin: [f64; 3],
    pub rotation: [[f64; 3]; 3],
    pub scale: f64,
}

impl BiomeFrame {
    pub const IDENTITY: Self = Self {
        origin: [0.0; 3],
        rotation: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        scale: 1.0,
    };

    pub fn validate(&self) -> Result<(), String> {
        if self.origin.iter().any(|v| !v.is_finite())
            || self.rotation.iter().flatten().any(|v| !v.is_finite())
            || !self.scale.is_finite()
            || self.scale <= 0.0
        {
            return Err("biome frame is not finite or has a non-positive scale".into());
        }
        for row in 0..3 {
            for col in 0..3 {
                let dot: f64 = (0..3).map(|k| self.rotation[row][k] * self.rotation[col][k]).sum();
                let expected = if row == col { 1.0 } else { 0.0 };
                if (dot - expected).abs() > 1.0e-2 {
                    return Err("biome frame rotation is not orthonormal".into());
                }
            }
        }
        Ok(())
    }

    pub fn to_scene_point(&self, point: [f32; 3]) -> [f32; 3] {
        let p = [f64::from(point[0]), f64::from(point[1]), f64::from(point[2])];
        let mut out = [0.0f32; 3];
        for axis in 0..3 {
            let rotated = self.rotation[axis][0] * p[0]
                + self.rotation[axis][1] * p[1]
                + self.rotation[axis][2] * p[2]
                - self.origin[axis];
            out[axis] = (self.scale * rotated) as f32;
        }
        out
    }

    pub fn to_scene_direction(&self, direction: [f32; 3]) -> [f32; 3] {
        let d = [
            f64::from(direction[0]),
            f64::from(direction[1]),
            f64::from(direction[2]),
        ];
        let mut out = [0.0f32; 3];
        for axis in 0..3 {
            out[axis] = (self.rotation[axis][0] * d[0]
                + self.rotation[axis][1] * d[1]
                + self.rotation[axis][2] * d[2]) as f32;
        }
        let len = (out[0] * out[0] + out[1] * out[1] + out[2] * out[2]).sqrt();
        if len > 1.0e-6 {
            [out[0] / len, out[1] / len, out[2] / len]
        } else {
            out
        }
    }

    pub fn to_scene_translation(&self, translation: [f32; 3]) -> [f32; 3] {
        let t = [
            f64::from(translation[0]),
            f64::from(translation[1]),
            f64::from(translation[2]),
        ];
        let mut out = [0.0f32; 3];
        for axis in 0..3 {
            out[axis] = (self.scale
                * (self.rotation[axis][0] * t[0]
                    + self.rotation[axis][1] * t[1]
                    + self.rotation[axis][2] * t[2])) as f32;
        }
        out
    }

    pub fn to_scene_extent(&self, extent: [f32; 2]) -> [f32; 2] {
        [
            (self.scale * f64::from(extent[0])) as f32,
            (self.scale * f64::from(extent[1])) as f32,
        ]
    }
}

/// Ordered whole-video biome invariants with source and observer digests.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeedBiome<Region, Contact, Motor, Object, Merge> {
    pub source_digest: [u8; 32],
    pub observer_digest: [u8; 32],
    pub regions: Vec<Region>,
    pub contacts: Vec<Contact>,
    pub motors: Vec<Motor>,
    /// World object p-sets preserved from the v2 observed record.
    #[serde(default = "empty_vec", skip_serializing_if = "Vec::is_empty")]
    pub objects: Vec<Object>,
    /// World-record material merge policy (v2).
    #[serde(default = "none", skip_serializing_if = "Option::is_none")]
    pub world_merge: Option<Merge>,
    /// Measured evidence-to-scene gauge similarity, when available.
    #[serde(default = "none", skip_serializing_if = "Option::is_none")]
    pub frame: Option<BiomeFrame>,
}

impl<Region, Contact, Motor, Object, Merge> SeedBiome<Region, Contact, Motor, Object, Merge> {
    pub fn summary(&self) -> String {
        let hex = |digest: &[u8; 32]| -> String {
            digest[..4]
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>()
        };
        format!(
            "biome regions={} contacts={} motors={} source={} observer={}",
            self.regions.len(),
            self.contacts.len(),
            self.motors.len(),
            hex(&self.source_digest),
            hex(&self.observer_digest)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
    struct R(u16);

    #[test]
    fn generic_biome_summary_and_json_shape_are_stable() {
        let biome = SeedBiome::<R, R, R, R, R> {
            source_digest: [1; 32],
            observer_digest: [2; 32],
            regions: vec![R(0), R(1)],
            contacts: vec![R(3)],
            motors: vec![],
            objects: vec![],
            world_merge: None,
            frame: None,
        };
        assert_eq!(
            biome.summary(),
            "biome regions=2 contacts=1 motors=0 source=01010101 observer=02020202"
        );
        let text = serde_json::to_string(&biome).unwrap();
        assert!(!text.contains("objects"));
        assert!(!text.contains("world_merge"));
        assert!(!text.contains("frame"));
        let decoded: SeedBiome<R, R, R, R, R> = serde_json::from_str(&text).unwrap();
        assert_eq!(decoded, biome);
    }

    #[test]
    fn biome_frame_maps_points_directions_translations_and_extents() {
        // +90 degree yaw about y: (x, y, z) -> (z, y, -x).
        let frame = BiomeFrame {
            origin: [1.0, 0.5, -2.0],
            rotation: [[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]],
            scale: 0.5,
        };
        frame.validate().unwrap();
        assert_eq!(frame.to_scene_point([2.0, 1.0, 3.0]), [1.0, 0.25, 0.0]);
        assert_eq!(frame.to_scene_direction([0.0, 0.0, 1.0]), [1.0, 0.0, 0.0]);
        assert_eq!(frame.to_scene_translation([2.0, 1.0, 3.0]), [1.5, 0.5, -1.0]);
        assert_eq!(frame.to_scene_extent([2.0, 4.0]), [1.0, 2.0]);
        // Direction mapping is invariant under origin and scale.
        let translated = BiomeFrame {
            origin: [7.0, -3.0, 2.0],
            scale: 3.0,
            ..frame
        };
        assert_eq!(
            frame.to_scene_direction([1.0, 0.0, 0.0]),
            translated.to_scene_direction([1.0, 0.0, 0.0])
        );
        let mut bad = frame;
        bad.scale = 0.0;
        assert!(bad.validate().is_err());
        bad = frame;
        bad.rotation[0][0] = 2.0;
        assert!(bad.validate().is_err());
        bad = frame;
        bad.origin[1] = f64::NAN;
        assert!(bad.validate().is_err());
    }
}
