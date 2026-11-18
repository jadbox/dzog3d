use rheo_dzog_render::terrain::TerrainLevel;

fn main() -> Result<(), String> {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "/mnt/storage/opencode/terrain/N46E007.hgt".into());
    let bytes = std::fs::read(&path).map_err(|error| format!("read {path}: {error}"))?;
    let started = std::time::Instant::now();
    let terrain = TerrainLevel::from_hgt(&bytes, "alps", 160, 16_000.0)?;
    println!(
        "terrain: {} triangles {} materials bounds {:?}..{:?} sample {:.1} ms",
        terrain.level.triangles.len(),
        terrain.level.materials.len(),
        terrain.level.bounds_min,
        terrain.level.bounds_max,
        started.elapsed().as_secs_f64() * 1000.0
    );
    Ok(())
}
