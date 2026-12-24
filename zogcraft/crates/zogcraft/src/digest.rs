//! Content digests for seeds, worlds, commands and simulation state.

use serde::Serialize;
use sha2::{Digest, Sha256};
use std::fmt::Write as _;

/// Lower-case SHA-256 hex digest of raw bytes.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for byte in digest {
        let _ = write!(&mut out, "{byte:02x}");
    }
    out
}

/// SHA-256 of the deterministic JSON encoding of a serializable value.
pub fn json_digest<T: Serialize>(value: &T) -> String {
    let bytes = serde_json::to_vec(value).expect("serializable digest value");
    sha256_hex(&bytes)
}
