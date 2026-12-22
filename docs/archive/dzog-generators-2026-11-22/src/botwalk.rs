//! The first 3D observed slice: a bot walks the reconstructed level on one
//! clock, without a rail. The level is the fitted section set; the camera is
//! an observer; the policy only chooses a direction and a lateral weave.

use std::path::Path;
use std::time::Instant;

use crate::corridor;
use crate::render::Oracle;
use crate::seed::CorridorSeed;

const INTERNAL_WIDTH: u32 = 1440;
const INTERNAL_HEIGHT: u32 = 810;
const SECONDS: f32 = 60.0;
const SPEED: f32 = 3.0;
const RENDER_EVERY: usize = 30;

pub fn run(seed: &CorridorSeed, out: &Path) -> Result<(), String> {
    std::fs::create_dir_all(out).map_err(|error| format!("botwalk out: {error}"))?;
    let mut oracle = Oracle::new()?;
    let mut authored = corridor::build(seed);
    // The slice runs the product performance preset: two key lights, refined
    // key shadows, no mirror trace. The level is static; observe it once.
    authored.options.pixel_lights = 2;
    authored.options.key_ray_refine = true;
    authored.options.metal_reflections = false;
    authored.options.shadow_light_budget = 2;
    let prepared = oracle.prepare(&authored)?;
    let far = (seed.length - 0.8).max(0.4);
    let near = 0.3;
    let mut z = near;
    let mut direction = 1.0f32;
    let mut travelled = 0.0f32;
    let mut times = Vec::new();
    let mut last = Vec::new();
    let mut frames = 0usize;
    let mut turns = 0usize;
    let total_ticks = (SECONDS * 60.0) as usize;
    for tick in 0..total_ticks {
        z += direction * SPEED / 60.0;
        travelled += SPEED / 60.0;
        if z >= far {
            z = far;
            direction = -1.0;
            turns += 1;
        } else if z <= near {
            z = near;
            direction = 1.0;
            turns += 1;
        }
        if tick % RENDER_EVERY == 0 {
            let mut scene = authored.clone();
            scene.camera.position = [
                seed.camera_x + 0.22 * (z * 0.7).sin(),
                seed.camera_height,
                z,
            ];
            scene.camera.yaw = if direction > 0.0 {
                0.0
            } else {
                std::f32::consts::PI
            };
            scene.camera.pitch = 0.0;
            let camera = scene.camera;
            let start = Instant::now();
            let pixels =
                oracle.render_prepared(&prepared, camera, INTERNAL_WIDTH, INTERNAL_HEIGHT)?;
            times.push(start.elapsed().as_secs_f64() * 1000.0);
            last = pixels;
            frames += 1;
        }
    }
    times.sort_by(f64::total_cmp);
    let p95 = times[((times.len().saturating_sub(1)) as f64 * 0.95).round() as usize];
    let mean = times.iter().sum::<f64>() / times.len().max(1) as f64;
    image::save_buffer(
        out.join("last.png"),
        &last,
        INTERNAL_WIDTH,
        INTERNAL_HEIGHT,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("botwalk image: {error}"))?;
    let report = format!(
        "botwalk: {SECONDS:.0} s at {SPEED:.1} m/s, travelled {travelled:.1} m, \
         turns {turns}, frames {frames}, render mean {mean:.2} ms p95 {p95:.2} ms \
         at {INTERNAL_WIDTH}x{INTERNAL_HEIGHT} (1920x1080 output via 0.75 quality scale)\n\
         level: fitted section set, seed width {:.2} m length {:.2} m\n\
         provenance: geometry/regions Observed(frame), style/light Inferred(fit), \
         camera/observer Simulated(policy)\n",
        seed.width, seed.length
    );
    std::fs::write(out.join("run.txt"), &report)
        .map_err(|error| format!("botwalk report: {error}"))?;
    print!("{report}");
    Ok(())
}
