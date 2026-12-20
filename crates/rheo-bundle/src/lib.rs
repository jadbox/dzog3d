//! `.rheob` manifest-first container.
//!
//! The manifest is the first section: a fixed 52-byte header gives its offset,
//! length, and SHA-256. `rheob manifest` reads the header and the JSON without
//! scanning frames.

#[cfg(feature = "producer")]
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;

/// Bundle magic.
pub const MAGIC: [u8; 4] = *b"RHEB";
/// Current format version.
pub const VERSION: u16 = 2;
/// Legacy replay-container version, readable for audit only.
pub const LEGACY_VERSION: u16 = 1;
/// Fixed header length.
pub const HEADER_LEN: usize = 52;

/// `ecrs/procedural/1`: the bundle is a procedural seed, not a replay.
pub mod seed {
    use serde_json::Value;

    /// Schema version for a procedural seed.
    pub const SCHEMA: &str = "ecrs/procedural/1";
    /// Accepted fidelity profiles. There is no exact-replay profile.
    pub const FIDELITIES: [&str; 2] = ["inspired", "constrained"];
    /// Sections the seed writer may emit.
    pub const ALLOWED: [&str; 25] = [
        "relations",
        "family",
        "constraints",
        "config",
        "scene",
        "overlay",
        "style",
        "report",
        "provenance",
        "evidence/poses",
        "evidence/primitives",
        "evidence/appearance",
        "evidence/motion",
        "evidence/dense",
        "evidence/mesh",
        "evidence/density",
        "evidence/excitation",
        "field_texture",
        "field_materials",
        "holon",
        "implicate",
        "observed/world",
        "observed/rooms",
        "observed/assessment",
        "holomovement",
    ];
    /// Sections a loadable seed must contain.
    pub const REQUIRED: [&str; 4] = ["relations", "family", "constraints", "provenance"];

    /// A replay section is forbidden in a procedural seed.
    pub fn is_replay(name: &str) -> bool {
        matches!(
            name,
            "frames"
                | "level"
                | "scenario"
                | "actors"
                | "combat"
                | "state"
                | "occupancy"
                | "appearance_atlas"
                | "display"
                | "display_texture"
                | "display_frames"
                | "display_score"
                | "pan_layers"
                | "layer_map"
                | "rrt"
                | "shape"
                | "matte"
                | "hud"
                | "cells"
                | "cuts"
                | "surface_state"
                | "level_state"
                | "relation"
        ) || name.starts_with("texture:")
            || name.starts_with("display_")
    }

    /// Validate a decoded seed manifest. This is the boundary that prevents a
    /// replay container from being relabelled a procedural seed.
    pub fn validate(manifest: &Value) -> Result<(), String> {
        if manifest["format"] != "rheob" {
            return Err("seed: format is not rheob".into());
        }
        if manifest["schema"] != SCHEMA {
            return Err(format!(
                "seed: schema is {:?}, expected {SCHEMA}",
                manifest["schema"]
            ));
        }
        let fidelity = manifest["fidelity"].as_str().unwrap_or("");
        if !FIDELITIES.contains(&fidelity) {
            return Err(format!(
                "seed: fidelity {fidelity:?} is not inspired/constrained"
            ));
        }
        let sections = manifest["sections"]
            .as_array()
            .ok_or("seed: manifest has no sections")?;
        let mut names = Vec::new();
        for section in sections {
            let name = section["name"]
                .as_str()
                .ok_or("seed: section has no name")?;
            if is_replay(name) {
                return Err(format!("seed: replay section {name} is forbidden"));
            }
            if !ALLOWED.contains(&name) {
                return Err(format!("seed: section {name} is not in the seed schema"));
            }
            if names.contains(&name) {
                return Err(format!("seed: duplicate section {name}"));
            }
            names.push(name);
        }
        for required in REQUIRED {
            if !names.contains(&required) {
                return Err(format!("seed: required section {required} is missing"));
            }
        }
        Ok(())
    }
}

/// Header at byte zero of a `.rheob` file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BundleHeader {
    /// Format version.
    pub version: u16,
    /// Feature flags.
    pub flags: u16,
    /// Manifest byte offset.
    pub manifest_offset: u64,
    /// Manifest byte length.
    pub manifest_len: u32,
    /// SHA-256 of the manifest bytes.
    pub manifest_sha256: [u8; 32],
}

impl BundleHeader {
    /// Parse a header from the first 52 bytes.
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < HEADER_LEN {
            return Err("short .rheob header".into());
        }
        if bytes[0..4] != MAGIC {
            return Err("bad .rheob magic".into());
        }
        let version = u16::from_le_bytes(bytes[4..6].try_into().unwrap());
        if version != VERSION && version != LEGACY_VERSION {
            return Err(format!("unsupported .rheob version {version}"));
        }
        let flags = u16::from_le_bytes(bytes[6..8].try_into().unwrap());
        let manifest_len = u32::from_le_bytes(bytes[8..12].try_into().unwrap());
        let manifest_offset = u64::from_le_bytes(bytes[12..20].try_into().unwrap());
        let mut manifest_sha256 = [0u8; 32];
        manifest_sha256.copy_from_slice(&bytes[20..52]);
        Ok(Self {
            version,
            flags,
            manifest_offset,
            manifest_len,
            manifest_sha256,
        })
    }

    /// Encode a header.
    pub fn encode(&self) -> [u8; HEADER_LEN] {
        let mut bytes = [0u8; HEADER_LEN];
        bytes[0..4].copy_from_slice(&MAGIC);
        bytes[4..6].copy_from_slice(&self.version.to_le_bytes());
        bytes[6..8].copy_from_slice(&self.flags.to_le_bytes());
        bytes[8..12].copy_from_slice(&self.manifest_len.to_le_bytes());
        bytes[12..20].copy_from_slice(&self.manifest_offset.to_le_bytes());
        bytes[20..52].copy_from_slice(&self.manifest_sha256);
        bytes
    }
}

/// Read and verify the manifest JSON from a complete bundle byte slice.
pub fn read_manifest(bytes: &[u8]) -> Result<serde_json::Value, String> {
    let header = BundleHeader::parse(bytes)?;
    let start = header.manifest_offset as usize;
    let end = start
        .checked_add(header.manifest_len as usize)
        .ok_or("manifest range overflow")?;
    let manifest = bytes
        .get(start..end)
        .ok_or("manifest range outside bundle")?;
    let digest = Sha256::digest(manifest);
    if digest.as_slice() != header.manifest_sha256 {
        return Err("manifest SHA-256 mismatch".into());
    }
    serde_json::from_slice(manifest).map_err(|error| format!("manifest JSON: {error}"))
}

/// One bundle section.
pub struct BundleSection<'a> {
    /// Section name.
    pub name: &'a str,
    /// Section role, e.g. `record`, `level`, `runtime-residual`.
    pub role: &'a str,
    /// Section bytes.
    pub bytes: &'a [u8],
}

/// Build a bundle with a manifest and opaque sections.
///
/// The manifest is serialized twice at most so its section offsets fit before
/// the header is written. Section hashes are SHA-256.
#[cfg(feature = "producer")]
pub fn write_bundle(
    mut manifest: serde_json::Value,
    sections: &[BundleSection<'_>],
) -> Result<Vec<u8>, String> {
    let object = manifest
        .as_object_mut()
        .ok_or("manifest must be a JSON object")?;
    object.insert("format".into(), serde_json::Value::String("rheob".into()));
    object.insert("version".into(), serde_json::Value::from(VERSION));
    let mut stored: Vec<Vec<u8>> = Vec::with_capacity(sections.len());
    let mut entries = Vec::with_capacity(sections.len());
    for section in sections {
        let compressed = zstd::stream::encode_all(section.bytes, 3)
            .map_err(|error| format!("compress {}: {error}", section.name))?;
        let (codec, payload) = if compressed.len() < section.bytes.len() {
            ("zstd", compressed)
        } else {
            ("none", section.bytes.to_vec())
        };
        entries.push(serde_json::json!({
            "name": section.name,
            "role": section.role,
            "offset": 0u64,
            "length": section.bytes.len() as u64,
            "stored_length": payload.len() as u64,
            "codec": codec,
            "sha256": hex(&Sha256::digest(&payload)),
        }));
        stored.push(payload);
    }
    object.insert("sections".into(), serde_json::Value::Array(entries));
    let mut manifest_bytes = serde_json::to_vec(&manifest).map_err(|error| error.to_string())?;
    for _ in 0..4 {
        let mut offset = (HEADER_LEN + manifest_bytes.len()) as u64;
        if let Some(entries) = manifest
            .get_mut("sections")
            .and_then(|value| value.as_array_mut())
        {
            for (entry, payload) in entries.iter_mut().zip(&stored) {
                entry["offset"] = serde_json::Value::from(offset);
                offset += payload.len() as u64;
            }
        }
        let next = serde_json::to_vec(&manifest).map_err(|error| error.to_string())?;
        if next.len() == manifest_bytes.len() {
            manifest_bytes = next;
            break;
        }
        manifest_bytes = next;
    }
    let digest = Sha256::digest(&manifest_bytes);
    let mut hash = [0u8; 32];
    hash.copy_from_slice(digest.as_slice());
    let header = BundleHeader {
        version: VERSION,
        flags: 0,
        manifest_offset: HEADER_LEN as u64,
        manifest_len: manifest_bytes.len() as u32,
        manifest_sha256: hash,
    };
    let mut bytes = Vec::with_capacity(HEADER_LEN + manifest_bytes.len());
    bytes.extend_from_slice(&header.encode());
    bytes.extend_from_slice(&manifest_bytes);
    for payload in &stored {
        bytes.extend_from_slice(payload);
    }
    Ok(bytes)
}

/// Build a bundle with no sections.
#[cfg(feature = "producer")]
pub fn write_manifest_bundle(manifest: &impl Serialize) -> Result<Vec<u8>, String> {
    let value = serde_json::to_value(manifest).map_err(|error| error.to_string())?;
    write_bundle(value, &[])
}

/// Write a procedural seed, then validate the emitted manifest. The generic
/// `write_bundle` remains available for legacy audit containers; the seed
/// writer refuses replay sections.
#[cfg(feature = "producer")]
pub fn write_seed_bundle(
    mut manifest: serde_json::Value,
    sections: &[BundleSection<'_>],
) -> Result<Vec<u8>, String> {
    manifest["schema"] = serde_json::Value::from(seed::SCHEMA);
    let bytes = write_bundle(manifest, sections)?;
    let parsed = read_manifest(&bytes)?;
    seed::validate(&parsed)?;
    Ok(bytes)
}

/// Read one section by name, verifying its SHA-256.
/// Pure-Rust zstd decode (`ruzstd`, MIT). The player carries no C toolchain;
/// the producer compresses with `zstd` behind the `producer` feature.
fn decode_zstd(payload: &[u8]) -> Result<Vec<u8>, String> {
    let mut decoder = ruzstd::decoding::StreamingDecoder::new(payload)
        .map_err(|error| format!("zstd stream: {error}"))?;
    let mut out = Vec::new();
    std::io::copy(&mut decoder, &mut out).map_err(|error| format!("zstd read: {error}"))?;
    Ok(out)
}

/// Open one section as a reader. A `none`-codec section is borrowed; a `zstd`
/// section is decoded **incrementally**, so the decompressed record is never
/// materialised as one buffer (P0 3). The SHA-256 is checked over the stored
/// bytes before any of them are read.
pub fn section_reader<'a>(bytes: &'a [u8], name: &str) -> Result<Box<dyn Read + 'a>, String> {
    let manifest = read_manifest(bytes)?;
    let sections = manifest["sections"]
        .as_array()
        .ok_or("manifest has no sections")?;
    let section = sections
        .iter()
        .find(|section| section["name"] == name)
        .ok_or_else(|| format!("section {name} not found"))?;
    let offset = section["offset"].as_u64().ok_or("section offset")? as usize;
    let length = section["length"].as_u64().ok_or("section length")? as usize;
    let stored_length = section["stored_length"]
        .as_u64()
        .map(|value| value as usize)
        .unwrap_or(length);
    let payload = bytes
        .get(offset..offset + stored_length)
        .ok_or("section range outside bundle")?;
    if hex(&Sha256::digest(payload)) != section["sha256"].as_str().unwrap_or("") {
        return Err(format!("section {name} SHA-256 mismatch"));
    }
    match section["codec"].as_str().unwrap_or("none") {
        "zstd" => {
            let decoder = ruzstd::decoding::StreamingDecoder::new(payload)
                .map_err(|error| format!("decompress {name}: {error}"))?;
            Ok(Box::new(decoder))
        }
        _ => Ok(Box::new(payload)),
    }
}

pub fn read_section(bytes: &[u8], name: &str) -> Result<Vec<u8>, String> {
    let manifest = read_manifest(bytes)?;
    let sections = manifest["sections"]
        .as_array()
        .ok_or("manifest has no sections")?;
    let section = sections
        .iter()
        .find(|section| section["name"] == name)
        .ok_or_else(|| format!("section {name} not found"))?;
    let offset = section["offset"].as_u64().ok_or("section offset")? as usize;
    let length = section["length"].as_u64().ok_or("section length")? as usize;
    let stored_length = section["stored_length"]
        .as_u64()
        .map(|value| value as usize)
        .unwrap_or(length);
    let payload = bytes
        .get(offset..offset + stored_length)
        .ok_or("section range outside bundle")?;
    if hex(&Sha256::digest(payload)) != section["sha256"].as_str().unwrap_or("") {
        return Err(format!("section {name} SHA-256 mismatch"));
    }
    match section["codec"].as_str().unwrap_or("none") {
        "zstd" => decode_zstd(payload).map_err(|error| format!("decompress {name}: {error}")),
        _ => Ok(payload.to_vec()),
    }
}

/// Read the header and manifest by seeking, without touching the sections.
fn header_and_manifest(file: &mut std::fs::File) -> Result<serde_json::Value, String> {
    let mut raw = [0u8; HEADER_LEN];
    file.read_exact(&mut raw)
        .map_err(|error| format!("short .rheob header: {error}"))?;
    let header = BundleHeader::parse(&raw)?;
    file.seek(SeekFrom::Start(header.manifest_offset))
        .map_err(|error| format!("manifest seek: {error}"))?;
    let mut manifest = vec![0u8; header.manifest_len as usize];
    file.read_exact(&mut manifest)
        .map_err(|error| format!("manifest read: {error}"))?;
    if Sha256::digest(&manifest).as_slice() != header.manifest_sha256 {
        return Err("manifest SHA-256 mismatch".into());
    }
    serde_json::from_slice(&manifest).map_err(|error| format!("manifest JSON: {error}"))
}

/// Stream one section to `out` without reading the rest of the bundle.
///
/// The header and manifest are read in place, only the requested payload is
/// buffered, and its SHA-256 is verified before it is decoded. The declared
/// length must match the decoded bytes, so the output is byte-identical to
/// `read_section` (T6.38/R2).
pub fn extract_section(path: &Path, name: &str, out: &mut impl Write) -> Result<(), String> {
    let mut file =
        std::fs::File::open(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let manifest = header_and_manifest(&mut file)?;
    let sections = manifest["sections"]
        .as_array()
        .ok_or("manifest has no sections")?;
    let section = sections
        .iter()
        .find(|section| section["name"] == name)
        .ok_or_else(|| format!("section {name} not found"))?;
    let offset = section["offset"].as_u64().ok_or("section offset")?;
    let length = section["length"].as_u64().ok_or("section length")?;
    let stored_length = section["stored_length"].as_u64().unwrap_or(length);
    file.seek(SeekFrom::Start(offset))
        .map_err(|error| format!("section seek: {error}"))?;
    let mut payload = vec![0u8; stored_length as usize];
    file.read_exact(&mut payload)
        .map_err(|error| format!("section {name}: {error}"))?;
    if hex(&Sha256::digest(&payload)) != section["sha256"].as_str().unwrap_or("") {
        return Err(format!("section {name} SHA-256 mismatch"));
    }
    let written = match section["codec"].as_str().unwrap_or("none") {
        "zstd" => {
            let decoded =
                decode_zstd(&payload).map_err(|error| format!("decompress {name}: {error}"))?;
            out.write_all(&decoded)
                .map_err(|error| format!("write {name}: {error}"))?;
            decoded.len() as u64
        }
        _ => {
            out.write_all(&payload)
                .map_err(|error| format!("write {name}: {error}"))?;
            payload.len() as u64
        }
    };
    if written != length {
        return Err(format!(
            "section {name}: decoded {written} bytes, manifest declares {length}"
        ));
    }
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_is_read_without_scanning_content() {
        let manifest = serde_json::json!({
            "projection": "plane",
            "dynamics": { "modes": ["observed", "motors"], "weights_required": false }
        });
        let bytes = write_manifest_bundle(&manifest).unwrap();
        assert_eq!(BundleHeader::parse(&bytes).unwrap().manifest_offset, 52);
        let parsed = read_manifest(&bytes).unwrap();
        assert_eq!(parsed["projection"], "plane");
        assert_eq!(parsed["dynamics"]["weights_required"], false);
    }

    #[test]
    fn sections_are_hashed_and_extracted() {
        let manifest = serde_json::json!({"projection": "plane"});
        let frames = b"frame-bytes";
        let level = b"level-json";
        let bytes = write_bundle(
            manifest,
            &[
                BundleSection {
                    name: "frames",
                    role: "record",
                    bytes: frames,
                },
                BundleSection {
                    name: "level",
                    role: "level",
                    bytes: level,
                },
            ],
        )
        .unwrap();
        assert_eq!(read_section(&bytes, "frames").unwrap(), frames);
        assert_eq!(read_section(&bytes, "level").unwrap(), level);
        let manifest = read_manifest(&bytes).unwrap();
        assert_eq!(manifest["sections"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn compressible_section_uses_zstd_and_round_trips() {
        let data = vec![7u8; 16_384];
        let bytes = write_bundle(
            serde_json::json!({"projection": "plane"}),
            &[BundleSection {
                name: "frames",
                role: "record",
                bytes: &data,
            }],
        )
        .unwrap();
        let manifest = read_manifest(&bytes).unwrap();
        assert_eq!(manifest["sections"][0]["codec"], "zstd");
        assert!(bytes.len() < data.len());
        assert_eq!(read_section(&bytes, "frames").unwrap(), data);
    }

    #[test]
    fn extract_section_streams_byte_identical_payloads() {
        let frames = vec![3u8; 32_768];
        let level = b"level-bytes".to_vec();
        let bytes = write_bundle(
            serde_json::json!({"projection": "plane"}),
            &[
                BundleSection {
                    name: "frames",
                    role: "record",
                    bytes: &frames,
                },
                BundleSection {
                    name: "level",
                    role: "level",
                    bytes: &level,
                },
            ],
        )
        .unwrap();
        let path = std::env::temp_dir().join(format!("rheob-extract-{}.rheob", std::process::id()));
        std::fs::write(&path, &bytes).unwrap();
        for name in ["frames", "level"] {
            let mut streamed = Vec::new();
            extract_section(&path, name, &mut streamed).unwrap();
            assert_eq!(streamed, read_section(&bytes, name).unwrap(), "{name}");
        }
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn corrupt_section_is_rejected() {
        let frames = b"frame-bytes";
        let bytes = write_bundle(
            serde_json::json!({"projection": "plane"}),
            &[BundleSection {
                name: "frames",
                role: "record",
                bytes: frames,
            }],
        )
        .unwrap();
        let mut corrupt = bytes.clone();
        let last = corrupt.len() - 1;
        corrupt[last] ^= 0xff;
        assert!(read_section(&corrupt, "frames").is_err());
    }

    #[test]
    fn corrupt_manifest_is_rejected() {
        let bytes = write_manifest_bundle(&serde_json::json!({"projection": "plane"})).unwrap();
        let mut corrupt = bytes.clone();
        let last = corrupt.len() - 1;
        corrupt[last] ^= 0xff;
        assert!(read_manifest(&corrupt).is_err());
    }

    #[test]
    fn procedural_seed_round_trips_without_replay_sections() {
        let manifest = serde_json::json!({"fidelity": "inspired"});
        let sections = [
            BundleSection {
                name: "relations",
                role: "inferred",
                bytes: b"relations",
            },
            BundleSection {
                name: "family",
                role: "inferred",
                bytes: b"family",
            },
            BundleSection {
                name: "constraints",
                role: "design",
                bytes: b"constraints",
            },
            BundleSection {
                name: "provenance",
                role: "primary",
                bytes: b"provenance",
            },
        ];
        let bytes = write_seed_bundle(manifest, &sections).unwrap();
        let parsed = read_manifest(&bytes).unwrap();
        assert_eq!(parsed["schema"], seed::SCHEMA);
        seed::validate(&parsed).unwrap();
        assert_eq!(read_section(&bytes, "relations").unwrap(), b"relations");
    }

    #[test]
    fn seed_accepts_typed_config_section() {
        let manifest = serde_json::json!({"fidelity": "inspired"});
        let sections = [
            BundleSection {
                name: "relations",
                role: "inferred",
                bytes: b"relations",
            },
            BundleSection {
                name: "family",
                role: "inferred",
                bytes: b"family",
            },
            BundleSection {
                name: "constraints",
                role: "design",
                bytes: b"constraints",
            },
            BundleSection {
                name: "provenance",
                role: "primary",
                bytes: b"provenance",
            },
            BundleSection {
                name: "config",
                role: "inferred",
                bytes: br#"{"schema":"rheo-run-config/1","render":{"exposure":0.4}}"#,
            },
        ];
        let bytes = write_seed_bundle(manifest, &sections).unwrap();
        let parsed = read_manifest(&bytes).unwrap();
        seed::validate(&parsed).unwrap();
        assert!(parsed["sections"]
            .as_array()
            .unwrap()
            .iter()
            .any(|section| section["name"] == "config"));
        let raw = read_section(&bytes, "config").unwrap();
        let config: serde_json::Value = serde_json::from_slice(&raw).unwrap();
        assert_eq!(config["schema"], "rheo-run-config/1");
        assert_eq!(config["render"]["exposure"], 0.4);
    }

    #[test]
    fn seed_rejects_replay_sections() {
        let manifest = serde_json::json!({"fidelity": "inspired"});
        let bytes = write_bundle(
            manifest,
            &[BundleSection {
                name: "frames",
                role: "record",
                bytes: b"frames",
            }],
        )
        .unwrap();
        let parsed = read_manifest(&bytes).unwrap();
        assert!(seed::validate(&parsed).is_err());
        assert!(seed::is_replay("texture:hero"));
        assert!(seed::is_replay("display_frames"));
    }

    #[test]
    fn seed_accepts_implicate_section() {
        let manifest = serde_json::json!({"fidelity": "inspired"});
        let sections = [
            BundleSection {
                name: "relations",
                role: "inferred",
                bytes: b"relations",
            },
            BundleSection {
                name: "family",
                role: "inferred",
                bytes: b"family",
            },
            BundleSection {
                name: "constraints",
                role: "design",
                bytes: b"constraints",
            },
            BundleSection {
                name: "provenance",
                role: "primary",
                bytes: b"provenance",
            },
            BundleSection {
                name: "implicate",
                role: "inferred",
                bytes: b"SEED2",
            },
        ];
        let bytes = write_seed_bundle(manifest, &sections).unwrap();
        let parsed = read_manifest(&bytes).unwrap();
        seed::validate(&parsed).unwrap();
        assert_eq!(read_section(&bytes, "implicate").unwrap(), b"SEED2");
    }

    #[test]
    fn legacy_v1_bundle_decodes_and_rejects_bad_version_or_short_header() {
        let frames = b"legacy-frame-bytes";
        let mut bytes = write_bundle(
            serde_json::json!({"projection": "plane"}),
            &[BundleSection {
                name: "frames",
                role: "record",
                bytes: frames,
            }],
        )
        .unwrap();
        // Patch the format version to the supported legacy v1 value; the
        // manifest sections and hashes remain valid.
        bytes[4..6].copy_from_slice(&LEGACY_VERSION.to_le_bytes());
        assert_eq!(BundleHeader::parse(&bytes).unwrap().version, LEGACY_VERSION);
        assert_eq!(read_section(&bytes, "frames").unwrap(), frames);
        assert!(read_manifest(&bytes).is_ok());
        let mut unsupported = bytes.clone();
        unsupported[4..6].copy_from_slice(&99u16.to_le_bytes());
        assert!(BundleHeader::parse(&unsupported).is_err());
        assert!(BundleHeader::parse(&bytes[..10]).is_err());
        let mut bad = bytes.clone();
        bad[0] ^= 0xff;
        assert!(BundleHeader::parse(&bad).is_err());
    }

    #[test]
    fn legacy_fixture_reads_when_present() {
        let path = Path::new("/mnt/storage/opencode/migration_fixtures/legacy_mario_truth.rheob");
        if !path.exists() {
            return;
        }
        let bytes = std::fs::read(path).unwrap();
        assert_eq!(BundleHeader::parse(&bytes).unwrap().version, LEGACY_VERSION);
        let manifest = read_manifest(&bytes).unwrap();
        assert_eq!(manifest["projection"], "plane");
        let level = read_section(&bytes, "level").unwrap();
        assert!(!level.is_empty());
    }
}
