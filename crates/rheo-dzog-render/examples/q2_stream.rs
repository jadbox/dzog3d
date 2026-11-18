//! T3.34 one residency manager: page selection, pending labels, and lightmap
//! streaming from the observed Q2 level.

use rheo_dzog_render::level::LevelAdapter;
use rheo_dzog_render::q2::Q2Level;

fn main() -> Result<(), String> {
    let pak = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "/mnt/storage/opencode/q2demo/Install/Data/baseq2/pak0.pak".into());
    let map = std::env::args().nth(2).unwrap_or_else(|| "demo1".into());
    let level = Q2Level::load_pak(&pak, &map)?;
    let mut adapter = LevelAdapter::new(level)?;
    let camera = [128.0, 32.0, 320.0];
    let forward = [-0.707, 0.0, -0.707];
    adapter.update(camera, forward, 768.0);
    let pending = adapter.prepare(camera);
    let pending_geometry = adapter.observed_geometry(&pending);
    adapter.flush();
    let resident = adapter.prepare(camera);
    let resident_geometry = adapter.observed_geometry(&resident);
    println!(
        "q2_stream: pending pages {} unknown {} active tri {} lightmaps {} | resident pages {} stale {} active tri {} lightmaps {} bytes {}",
        pending.field.pending_pages,
        pending.field.stale_pages,
        pending.active_triangles.len(),
        pending_geometry.lightmaps.len(),
        resident.field.resident_pages,
        resident.field.stale_pages,
        resident.active_triangles.len(),
        resident_geometry.lightmaps.len(),
        resident.resident_bytes
    );
    if pending_geometry.lightmaps.len() >= resident_geometry.lightmaps.len()
        || resident_geometry.lightmaps.is_empty()
    {
        return Err("lightmap residency did not stream".into());
    }
    Ok(())
}
