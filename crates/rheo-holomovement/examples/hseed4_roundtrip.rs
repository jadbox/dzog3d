//! Verify production HSEED4 decode -> re-encode byte determinism and report
//! seed summary fields.

use rheo_holomovement::HolomovementSeed;

fn main() -> Result<(), String> {
    let path = std::env::args()
        .nth(1)
        .ok_or("usage: hseed4_roundtrip <seed.hseed4>")?;
    let bytes = std::fs::read(&path).map_err(|error| format!("{path}: {error}"))?;
    let seed = HolomovementSeed::decode_hseed4(&bytes)?;
    let reencoded = seed.encode_hseed4()?;
    let digest = seed.digest_hseed4()?;
    let json = seed.encode_json()?;
    let decoded_json = HolomovementSeed::decode_json(&json)?;
    let json_match = decoded_json.encode_hseed4()? == bytes;
    println!(
        "{}",
        serde_json::json!({
            "path": path,
            "bytes": bytes.len(),
            "reencoded_bytes": reencoded.len(),
            "byte_identical_reencode": reencoded == bytes,
            "json_roundtrip_identical": json_match,
            "digest": digest,
            "regions": seed.pre_space.regions.len(),
            "motif_charts": seed.motif_charts.len(),
        })
    );
    if reencoded != bytes || !json_match {
        return Err("HSEED4 roundtrip was not byte-identical".into());
    }
    Ok(())
}
