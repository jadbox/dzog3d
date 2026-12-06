//! Shared FNV-1a hashing for the reason ledger.
//!
//! One operation, four callers: the ledger, the multi-view sampler, the ROM
//! certificate, and the teacher all fold into the same 64-bit hash.

/// FNV-1a 64 over the little-endian bytes of `value`.
pub(crate) fn fnv_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(0x100_0000_01b3);
    }
}

/// FNV-1a 64 over an `f32`'s bit pattern.
pub(crate) fn fnv_f32(hash: &mut u64, value: f32) {
    fnv_u64(hash, u64::from(value.to_bits()));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The constants are computed independently from the FNV-1a definition
    /// (offset basis `0xcbf29ce484222325`, prime `0x100000001b3`), not from
    /// this implementation, so a wrong prime, order, or byte order dies.
    #[test]
    fn fnv_is_the_one_hash() {
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        fnv_u64(&mut hash, 0x0123_4567_89ab_cdef);
        assert_eq!(hash, 0x37eb_3f33_4776_1c55);

        let mut zero = 0xcbf2_9ce4_8422_2325u64;
        fnv_u64(&mut zero, 0);
        assert_eq!(zero, 0xa8c7_f832_281a_39c5);

        let mut float = 0xcbf2_9ce4_8422_2325u64;
        fnv_f32(&mut float, 1.0);
        assert_eq!(float, 0x097a_29ee_2da2_9518);
    }
}
