//! V2.7 Q2 BSP world proof: observed triangle parity, water chart parity, and
//! exact active-page leave/return under the one page stream.
//!
//! `cargo run -p rheo-dzog-render --profile fast --example q2_world -- [pak] [map]`

use rheo_dzog_render::level::LevelAdapter;
use rheo_dzog_render::q2::Q2Level;

fn page_digest(pages: &[[i32; 3]], triangles: usize, lightmaps: usize) -> u64 {
    let mut hash = 1469598103934665603u64;
    let mut mix = |value: u64| {
        hash ^= value;
        hash = hash.wrapping_mul(1099511628211);
    };
    mix(pages.len() as u64);
    for page in pages {
        for axis in page {
            mix(*axis as u32 as u64);
        }
    }
    mix(triangles as u64);
    mix(lightmaps as u64);
    hash
}

fn sorted_pages(pages: &[[i32; 3]]) -> Vec<[i32; 3]> {
    let mut value = pages.to_vec();
    value.sort_unstable();
    value
}

fn main() -> Result<(), String> {
    let pak = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "/mnt/storage/opencode/q2demo/Install/Data/baseq2/pak0.pak".into());
    let map = std::env::args().nth(2).unwrap_or_else(|| "demo1".into());
    let level = Q2Level::load_pak(&pak, &map)?;
    eprintln!("q2_world: level loaded");
    let level_triangles = level.triangles.len();
    let level_water = level
        .triangles
        .iter()
        .filter(|triangle| level.materials[triangle.material as usize].watery)
        .count();
    let mut adapter = LevelAdapter::new(level)?;
    eprintln!("q2_world: adapter packed");

    let camera = [128.0, 32.0, 320.0];
    let forward = [-0.707, 0.0, -0.707];
    adapter.update(camera, forward, 768.0);
    adapter.flush();
    let first = adapter.prepare(camera);
    let first_pages = sorted_pages(&first.field.active.pages);
    let first_geometry = adapter.observed_geometry(&first);
    let first_triangles = first_geometry.triangles.len();
    let first_lightmaps = first_geometry.lightmaps.len();
    let first_digest = page_digest(&first_pages, first_triangles, first_lightmaps);

    // Leave: far outside the level; return: the exact same page set and digest.
    adapter.update([10000.0, 10000.0, 10000.0], [1.0, 0.0, 0.0], 8.0);
    adapter.flush();
    let left = adapter.prepare([10000.0, 10000.0, 10000.0]);
    let left_pages = left.field.active.pages.len();
    adapter.update(camera, forward, 768.0);
    adapter.flush();
    let returned = adapter.prepare(camera);
    let returned_pages = sorted_pages(&returned.field.active.pages);
    let returned_geometry = adapter.observed_geometry(&returned);
    let returned_digest = page_digest(
        &returned_pages,
        returned_geometry.triangles.len(),
        returned_geometry.lightmaps.len(),
    );
    let exact_return = returned_pages == first_pages && returned_digest == first_digest;

    // Every page: the observed BSP adapter must project every level triangle.
    adapter.update(camera, forward, 6000.0);
    adapter.flush();
    let all = adapter.prepare(camera);
    let all_geometry = adapter.observed_geometry(&all);
    let all_triangles = all_geometry.triangles.len();
    let observed_parity = all_triangles == level_triangles;
    let water_charts = adapter.caustics.len();

    println!(
        "q2_world: {} triangles {} observed {} parity {} water tris {} charts {} | first pages {} tris {} lightmaps {} digest {:016x} | left pages {} | returned pages {} digest {:016x} exact {}",
        map,
        level_triangles,
        all_triangles,
        observed_parity,
        level_water,
        water_charts,
        first_pages.len(),
        first_triangles,
        first_lightmaps,
        first_digest,
        left_pages,
        returned_pages.len(),
        returned_digest,
        exact_return,
    );
    if !observed_parity {
        return Err(format!(
            "observed parity failed: {all_triangles} observed != {level_triangles} level"
        ));
    }
    if water_charts == 0 {
        return Err("the Q2 level's water produced no caustic chart".into());
    }
    if !exact_return {
        return Err("Q2 leave/return did not restore the exact page set".into());
    }
    Ok(())
}
