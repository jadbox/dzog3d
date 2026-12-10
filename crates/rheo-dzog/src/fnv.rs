//! FNV-1a over a byte stream, shared by every content-addressed structure.
//!
//! One law, one place: the corpus, the multi-view record, the ROM cache and the
//! teacher all hash with the same function, so a digest means the same thing
//! everywhere.

pub(crate) fn fnv_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(0x100_0000_01b3);
    }
}

pub(crate) fn fnv_f32(hash: &mut u64, value: f32) {
    fnv_u64(hash, u64::from(value.to_bits()));
}
