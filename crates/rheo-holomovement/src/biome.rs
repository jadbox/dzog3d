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
        };
        assert_eq!(
            biome.summary(),
            "biome regions=2 contacts=1 motors=0 source=01010101 observer=02020202"
        );
        let text = serde_json::to_string(&biome).unwrap();
        assert!(!text.contains("objects"));
        assert!(!text.contains("world_merge"));
        let decoded: SeedBiome<R, R, R, R, R> = serde_json::from_str(&text).unwrap();
        assert_eq!(decoded, biome);
    }
}
