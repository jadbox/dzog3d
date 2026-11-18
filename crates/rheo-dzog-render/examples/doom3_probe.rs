use rheo_dzog_render::doom3::{load_proc, parse_map_entities};

fn main() -> Result<(), String> {
    let path = std::env::args().nth(1).unwrap_or_else(|| {
        "/mnt/storage/opencode/doom3demo/unpack/data/maps/game/demo_mars_city1.proc".into()
    });
    let started = std::time::Instant::now();
    let level = load_proc(&path, "doom3")?;
    let mut watery = 0usize;
    for triangle in &level.triangles {
        watery += usize::from(level.materials[triangle.material as usize].watery);
    }
    let map_path = path.replace(".proc", ".map");
    let info = std::fs::read_to_string(&map_path)
        .map(|text| parse_map_entities(&text))
        .unwrap_or_default();
    println!(
        "doom3 {}: {} triangles {} materials {} watery bounds {:?}..{:?} start {:?} yaw {:?} lights {} parse {:.1} ms",
        level.name,
        level.triangles.len(),
        level.materials.len(),
        watery,
        level.bounds_min,
        level.bounds_max,
        info.player_start,
        info.player_angle,
        info.lights.len(),
        started.elapsed().as_secs_f64() * 1000.0
    );
    Ok(())
}
