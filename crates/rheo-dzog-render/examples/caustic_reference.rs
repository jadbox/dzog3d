//! T3.33 refractive boundary chart reference.
//!
//! Builds a wavy water chart and compares its analytic local caustic to a
//! forward-splat reference. The splat is a test oracle, not a frame-loop path
//! tracer. Saves the analytic and reference charts side by side.

use rheo_dzog_render::caustic::{CAUSTIC_DIMS, RefractiveChart};

fn main() -> Result<(), String> {
    let mut chart = RefractiveChart {
        min: [-8.0, -2.0, -8.0],
        max: [8.0, 2.0, 8.0],
        plane_y: 0.0,
        receiver_y: -64.0,
        form_focus: true,
        normal_form: true,
        normal: [0.0, 1.0, 0.0],
        material: rheo_dzog_render::material::MaterialSection {
            ior: 1.333,
            absorption: [0.0; 3],
            ..rheo_dzog_render::material::water_section()
        },
        emitter_radius: 0.4,
        sun_direction: normalize([0.3, 0.8, 0.2]),
        sun_color: [1.0; 3],
        source_mask: rheo_dzog_render::caustic::CAUSTIC_SOURCE_SUN,
        wave_amplitude: 0.18,
        wave_frequency: 0.7,
        phase: 0.0,
        ior_rgb: [1.333; 3],
        prism: None,
        boundary: rheo_dzog_render::caustic::ChartBoundary::Surface,
        jacobian_span: 0.01,
        lens_center: [0.0; 3],
        lens_radius: 0.0,
        lens_ior: 1.333,
        lens_absorption: [0.0; 3],
        lens_density: 0.0,
        lens_light: [0.0; 3],
        lens_light_radius: 0.0,
        lens_light_color: [0.0; 3],
        lens_light_intensity: 0.0,
        focus_sun: Vec::new(),
        focus_lights: Vec::new(),
        lights: Vec::new(),
        caustic: vec![[1.0; 3]; CAUSTIC_DIMS[0] * CAUSTIC_DIMS[1]],
    };
    chart.build();
    let started = std::time::Instant::now();
    let reference = chart.reference(-4.0, 512 * 512);
    let reference_ms = started.elapsed().as_secs_f64() * 1000.0;

    let mut analytic = vec![0.0f32; CAUSTIC_DIMS[0] * CAUSTIC_DIMS[1]];
    let sx = chart.max[0] - chart.min[0];
    let sz = chart.max[2] - chart.min[2];
    for z in 0..CAUSTIC_DIMS[1] {
        for x in 0..CAUSTIC_DIMS[0] {
            let px = chart.min[0] + (x as f32 + 0.5) / CAUSTIC_DIMS[0] as f32 * sx;
            let pz = chart.min[2] + (z as f32 + 0.5) / CAUSTIC_DIMS[1] as f32 * sz;
            analytic[z * CAUSTIC_DIMS[0] + x] = chart.analytic([px, -4.0, pz], 1.0);
        }
    }

    let mut sum = 0.0;
    let mut max = 0.0f32;
    let mut count = 0usize;
    let mut mean_reference = 0.0;
    let mut mean_analytic = 0.0;
    for (actual, expected) in analytic.iter().zip(reference.iter()) {
        sum += (actual - expected).abs();
        max = max.max((actual - expected).abs());
        mean_reference += expected;
        mean_analytic += actual;
        count += 1;
    }
    let error = sum / count as f32;
    mean_reference /= count as f32;
    mean_analytic /= count as f32;
    std::fs::create_dir_all("out").map_err(|error| format!("out: {error}"))?;
    let mut sorted = reference.clone();
    sorted.sort_by(f32::total_cmp);
    let scale = sorted[(sorted.len() * 99 / 100).min(sorted.len() - 1)].max(0.01);
    let width = CAUSTIC_DIMS[0] * 2;
    let mut rgba = vec![0u8; width * CAUSTIC_DIMS[1] * 4];
    for z in 0..CAUSTIC_DIMS[1] {
        for x in 0..CAUSTIC_DIMS[0] {
            let index = z * CAUSTIC_DIMS[0] + x;
            let analytic_value = (analytic[index] / scale * 255.0).clamp(0.0, 255.0) as u8;
            let reference_value = (reference[index] / scale * 255.0).clamp(0.0, 255.0) as u8;
            for (offset, value) in [(0, analytic_value), (CAUSTIC_DIMS[0], reference_value)] {
                let dest = (z * width + x + offset) * 4;
                rgba[dest] = value;
                rgba[dest + 1] = value;
                rgba[dest + 2] = value;
                rgba[dest + 3] = 255;
            }
        }
    }
    // A dynamic light above the boundary bakes its spectrum into the same
    // chart; the focus must stay warm, not grey.
    let sun_luma = chart.transport([1.0, -3.0, 2.0]);
    chart.set_lights(vec![rheo_dzog_render::room::RoomLight {
        position: [0.0, 8.0, 0.0],
        color: [1.0, 0.35, 0.1],
        intensity: 2000.0,
        radius: 0.4,
        ..Default::default()
    }]);
    let lit = chart.transport([1.0, -3.0, 2.0]);
    let warm_ratio = lit[0] / lit[2].max(1.0e-6);
    image::save_buffer(
        "out/t3_33_caustic_reference.png",
        &rgba,
        width as u32,
        CAUSTIC_DIMS[1] as u32,
        image::ColorType::Rgba8,
    )
    .map_err(|error| format!("png: {error}"))?;
    println!(
        "caustic_reference: {}x{} mean {:.4} max {:.4} mean ref {:.4} analytic {:.4} chart {} B reference {:.1} ms png out/t3_33_caustic_reference.png",
        CAUSTIC_DIMS[0],
        CAUSTIC_DIMS[1],
        error,
        max,
        mean_reference,
        mean_analytic,
        chart.caustic.len() * 12,
        reference_ms
    );
    println!(
        "caustic_reference lights: sun {:?} warm {:?} ratio {warm_ratio:.2} mask {}",
        sun_luma, lit, chart.source_mask
    );
    if error > 1.0 {
        return Err(format!("caustic chart error {error} exceeds 1.0"));
    }
    Ok(())
}

fn normalize(v: [f32; 3]) -> [f32; 3] {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1.0e-9);
    [v[0] / len, v[1] / len, v[2] / len]
}
