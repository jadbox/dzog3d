//! Synthetic raster-world sandbox: the shared contact/order/beable law is
//! projected to paired 2D orthographic and 3D perspective raster frames with a
//! localized periodic level asset and a roaming excitation. Held-out frames are
//! predicted from an observed prefix and compared against persistence and a
//! shuffled-contact control; a contact-edit intervention branch is checked.

use std::collections::BTreeMap;

use rheo_holomovement::{
    BeableExcitation, Complex, ContactMatrix, HolomovementClock, OrderHierarchy, PreSpaceComplex,
    Provenance, RegionChart, RegionId, SharedBeableState,
};

const REGIONS: usize = 7;
const PREFIX: usize = 8;
const TOTAL: usize = 24;
const PERIOD: u64 = 6;
const W2: usize = 48;
const H2: usize = 36;
const W3: usize = 64;
const H3: usize = 48;

#[derive(Clone, Copy)]
enum Projection {
    Ortho2d,
    Perspective3d,
}

fn region_id(index: usize) -> RegionId {
    RegionId(index as u64)
}

fn build_complex(planar: bool) -> Result<PreSpaceComplex, String> {
    let mut regions = Vec::new();
    for index in 0..REGIONS {
        regions.push(RegionChart {
            id: region_id(index),
            scale: 0,
            rank: if planar { 2 } else { 3 },
            measure: 1.0,
            boundary: Vec::new(),
            provenance: Provenance::Observed,
            uncertainty: 0.0,
        });
    }
    let mut contacts = ContactMatrix::new();
    for index in 0..REGIONS {
        let a = region_id(index);
        let b = region_id((index + 1) % REGIONS);
        contacts.set(a, b, Complex::new(1.0, 0.25))?;
        contacts.set(b, a, Complex::new(1.0, -0.25))?;
    }
    let orders = vec![OrderHierarchy::from_samples(&[0.0, 1.0, 2.0, 3.0], 2)?];
    let mut p_sets = rheo_holomovement::PSet::new(1)?;
    for index in 0..REGIONS {
        p_sets.set(region_id(index), vec![Complex::ONE])?;
    }
    PreSpaceComplex::new(regions, p_sets, contacts, orders)
}

fn make_state() -> Result<SharedBeableState, String> {
    let complex = build_complex(true)?;
    let mut amplitudes = BTreeMap::new();
    amplitudes.insert(region_id(0), Complex::new(1.0, 0.0));
    amplitudes.insert(region_id(1), Complex::new(0.0, 0.25));
    let excitation = BeableExcitation::new(&complex, amplitudes)?;
    let clock = HolomovementClock::new(0.1)?;
    SharedBeableState::new(complex, excitation, clock)
}

fn asset_phase(frame: usize) -> f64 {
    let phase = std::f64::consts::TAU * (frame as u64 % PERIOD) as f64 / PERIOD as f64;
    0.5 + 0.5 * phase.sin()
}

fn project(index: usize, projection: Projection) -> (f64, f64, f64) {
    let angle = std::f64::consts::TAU * index as f64 / REGIONS as f64;
    match projection {
        Projection::Ortho2d => (0.5 + 0.34 * angle.cos(), 0.5 + 0.34 * angle.sin(), 0.075),
        Projection::Perspective3d => {
            let x = angle.cos();
            let y = angle.sin() * 0.65;
            let z = 0.35 * angle.sin();
            let depth = z + 3.2;
            (0.5 + 0.62 * x / depth, 0.5 + 0.75 * y / depth, 0.08 / depth)
        }
    }
}

fn base_color(index: usize) -> [f64; 3] {
    let angle = std::f64::consts::TAU * index as f64 / REGIONS as f64;
    [
        0.25 + 0.2 * angle.cos(),
        0.3 + 0.2 * angle.sin(),
        0.45 + 0.15 * (angle * 2.0).cos(),
    ]
}

fn render(state: &SharedBeableState, phase: f64, projection: Projection) -> Vec<f64> {
    let (width, height) = match projection {
        Projection::Ortho2d => (W2, H2),
        Projection::Perspective3d => (W3, H3),
    };
    let mut pixels = vec![0.0f64; width * height * 3];
    let positions: Vec<(f64, f64, f64, f64)> = (0..REGIONS)
        .map(|index| {
            let (x, y, radius) = project(index, projection);
            (x, y, radius, state.excitation.probability(region_id(index)))
        })
        .collect();
    for py in 0..height {
        for px in 0..width {
            let u = (px as f64 + 0.5) / width as f64;
            let v = (py as f64 + 0.5) / height as f64;
            let mut weights = [0.0f64; REGIONS];
            let mut total = 0.0f64;
            for (index, (rx, ry, radius, _)) in positions.iter().enumerate() {
                let dx = (u - rx) / radius.max(1.0e-3);
                let dy = (v - ry) / radius.max(1.0e-3);
                let weight = (-0.5 * (dx * dx + dy * dy)).exp();
                weights[index] = weight;
                total += weight;
            }
            if total < 1.0e-6 {
                let slot = (py * width + px) * 3;
                pixels[slot] = 0.04;
                pixels[slot + 1] = 0.05;
                pixels[slot + 2] = 0.07;
                continue;
            }
            let mut color = [0.055, 0.06, 0.075];
            for index in 0..REGIONS {
                let weight = weights[index] / total;
                let base = base_color(index);
                let probability = positions[index].3;
                for channel in 0..3 {
                    color[channel] += weight
                        * (0.55 * base[channel] + 0.9 * probability * [1.0, 0.8, 0.25][channel]);
                }
            }
            let asset_weight = weights[0] / total;
            color[0] += asset_weight * phase * 0.15;
            color[1] += asset_weight * phase * 0.55;
            color[2] += asset_weight * phase * 0.85;
            let slot = (py * width + px) * 3;
            for channel in 0..3 {
                pixels[slot + channel] = color[channel].clamp(0.0, 1.0);
            }
        }
    }
    pixels
}

fn luma(pixels: &[f64]) -> Vec<f64> {
    pixels
        .chunks_exact(3)
        .map(|pixel| 0.2126 * pixel[0] + 0.7152 * pixel[1] + 0.0722 * pixel[2])
        .collect()
}

fn mae(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| (x - y).abs()).sum::<f64>() / a.len().max(1) as f64
}

fn edge_iou(a: &[f64], b: &[f64], width: usize, height: usize) -> f64 {
    let la = luma(a);
    let lb = luma(b);
    let mut intersection = 0usize;
    let mut union = 0usize;
    for y in 0..height {
        for x in 0..width {
            let index = y * width + x;
            let mut neighbors = Vec::new();
            if x + 1 < width {
                neighbors.push(index + 1);
            }
            if y + 1 < height {
                neighbors.push(index + width);
            }
            for neighbor in neighbors {
                let ea = (la[index] - la[neighbor]).abs() > 0.08;
                let eb = (lb[index] - lb[neighbor]).abs() > 0.08;
                if ea || eb {
                    union += 1;
                    if ea && eb {
                        intersection += 1;
                    }
                }
            }
        }
    }
    if union == 0 {
        1.0
    } else {
        intersection as f64 / union as f64
    }
}

fn shuffled_contact_state(state: &SharedBeableState) -> Result<SharedBeableState, String> {
    let mut shuffled = state.clone();
    // Replace the directed ring with a reversed/shifted ring of equivalent magnitude.
    let mut contacts = ContactMatrix::new();
    for index in 0..REGIONS {
        let a = region_id(index);
        let b = region_id((index + 2) % REGIONS);
        contacts.set(a, b, Complex::new(1.0, 0.25))?;
        contacts.set(b, a, Complex::new(1.0, -0.25))?;
    }
    shuffled.complex.contact = contacts;
    Ok(shuffled)
}

fn write_ppm(path: &str, pixels: &[f64], width: usize, height: usize) -> Result<(), String> {
    let mut bytes = format!("P6\n{width} {height}\n255\n").into_bytes();
    for pixel in pixels.chunks_exact(3) {
        for channel in pixel {
            bytes.push((channel.clamp(0.0, 1.0) * 255.0).round() as u8);
        }
    }
    std::fs::write(path, bytes).map_err(|error| format!("{path}: {error}"))
}


fn scale_nearest(src: &[f64], sw: usize, sh: usize, dw: usize, dh: usize) -> Vec<f64> {
    let mut out = vec![0.0f64; dw * dh * 3];
    for y in 0..dh {
        let sy = (y * sh / dh).min(sh - 1);
        for x in 0..dw {
            let sx = (x * sw / dw).min(sw - 1);
            let s = (sy * sw + sx) * 3;
            let d = (y * dw + x) * 3;
            out[d..d + 3].copy_from_slice(&src[s..s + 3]);
        }
    }
    out
}

fn write_composite_video(dir: &str, frames: usize) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|error| format!("{dir}: {error}"))?;
    let mut state = make_state()?;
    for frame in 0..frames {
        if frame == frames / 2 {
            state.intervene_contact(region_id(0), region_id(2), Complex::new(0.15, 0.0))?;
        }
        let phase = asset_phase(frame);
        let left = render(&state, phase, Projection::Ortho2d);
        let right = render(&state, phase, Projection::Perspective3d);
        let left = scale_nearest(&left, W2, H2, 320, 360);
        let right = scale_nearest(&right, W3, H3, 320, 360);
        let mut composite = vec![0.0f64; 640 * 360 * 3];
        for y in 0..360 {
            for x in 0..320 {
                let d = (y * 640 + x) * 3;
                let s = (y * 320 + x) * 3;
                composite[d..d + 3].copy_from_slice(&left[s..s + 3]);
            }
            for x in 0..320 {
                let d = (y * 640 + 320 + x) * 3;
                let s = (y * 320 + x) * 3;
                composite[d..d + 3].copy_from_slice(&right[s..s + 3]);
            }
        }
        write_ppm(&format!("{dir}/frame_{frame:04}.ppm"), &composite, 640, 360)?;
        state.step()?;
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let _ = build_complex(false);
    let initial = make_state()?;
    let mut truth_states = Vec::with_capacity(TOTAL + 1);
    let mut state = initial.clone();
    truth_states.push(state.clone());
    for _ in 0..TOTAL {
        state.step()?;
        truth_states.push(state.clone());
    }
    let mut summary = serde_json::Map::new();
    let dir = "/mnt/storage/opencode/chart_closure_probe/synthetic_raster_frames";
    std::fs::create_dir_all(dir).map_err(|error| format!("{dir}: {error}"))?;
    for (label, projection, width, height) in [
        ("ortho2d", Projection::Ortho2d, W2, H2),
        ("perspective3d", Projection::Perspective3d, W3, H3),
    ] {
        let mut model_state = truth_states[PREFIX].clone();
        let persistence_start = truth_states[PREFIX].clone();
        let mut shuffled_start = shuffled_contact_state(&persistence_start)?;
        let mut model_error = 0.0;
        let mut persistence_error = 0.0;
        let mut shuffled_error = 0.0;
        let mut model_edges = 0.0;
        let mut persistence_edges = 0.0;
        let mut shuffled_edges = 0.0;
        let mut frames = 0usize;
        for frame in (PREFIX + 1)..=TOTAL {
            model_state.step()?;
            let mut persistence_state = persistence_start.clone();
            persistence_state.clock = model_state.clock;
            shuffled_start.step()?;
            let truth = render(&truth_states[frame], asset_phase(frame), projection);
            let predicted = render(&model_state, asset_phase(frame), projection);
            let persisted = render(&persistence_state, asset_phase(PREFIX), projection);
            let shuffled = render(&shuffled_start, asset_phase(frame), projection);
            model_error += mae(&predicted, &truth);
            persistence_error += mae(&persisted, &truth);
            shuffled_error += mae(&shuffled, &truth);
            model_edges += edge_iou(&predicted, &truth, width, height);
            persistence_edges += edge_iou(&persisted, &truth, width, height);
            shuffled_edges += edge_iou(&shuffled, &truth, width, height);
            frames += 1;
            if frame == TOTAL {
                write_ppm(&format!("{dir}/{label}_truth.ppm"), &truth, width, height)?;
                write_ppm(&format!("{dir}/{label}_predicted.ppm"), &predicted, width, height)?;
                write_ppm(&format!("{dir}/{label}_persistence.ppm"), &persisted, width, height)?;
                write_ppm(&format!("{dir}/{label}_shuffled.ppm"), &shuffled, width, height)?;
            }
        }
        let count = frames.max(1) as f64;
        summary.insert(
            label.into(),
            serde_json::json!({
                "frames": frames,
                "model_mae": model_error / count,
                "persistence_mae": persistence_error / count,
                "shuffled_contact_mae": shuffled_error / count,
                "model_edge_iou": model_edges / count,
                "persistence_edge_iou": persistence_edges / count,
                "shuffled_contact_edge_iou": shuffled_edges / count,
                "improved_persistence": model_error < persistence_error,
                "improved_shuffled": model_error < shuffled_error,
                "improved_edges": model_edges > persistence_edges,
            }),
        );
    }
    // Intervention branch from the shared present at frame PREFIX.
    let present = truth_states[PREFIX].clone();
    let (mut baseline, mut edited) = present.branch_with_contact_edit(
        region_id(0),
        region_id(2),
        Complex::new(0.15, 0.0),
    )?;
    let present_unchanged = present.clock == baseline.clock
        && present.clock == edited.clock
        && baseline.excitation == present.excitation
        && edited.excitation == present.excitation
        && baseline.excitation.norm_sq() == present.excitation.norm_sq();
    let mut truth_edited = present.clone();
    truth_edited.intervene_contact(region_id(0), region_id(2), Complex::new(0.15, 0.0))?;
    let mut truth_baseline = present.clone();
    for _ in PREFIX..TOTAL {
        baseline.step()?;
        edited.step()?;
        truth_baseline.step()?;
        truth_edited.step()?;
    }
    let base_raster = render(&baseline, asset_phase(TOTAL), Projection::Ortho2d);
    let edit_raster = render(&edited, asset_phase(TOTAL), Projection::Ortho2d);
    let truth_base_raster = render(&truth_baseline, asset_phase(TOTAL), Projection::Ortho2d);
    let truth_edit_raster = render(&truth_edited, asset_phase(TOTAL), Projection::Ortho2d);
    let branch_delta = mae(&base_raster, &edit_raster);
    let branch_prediction_error = mae(&edit_raster, &truth_edit_raster)
        + mae(&base_raster, &truth_base_raster);
    let all_projections_pass = summary.values().all(|value| {
        value["improved_persistence"].as_bool().unwrap_or(false)
            && value["improved_shuffled"].as_bool().unwrap_or(false)
            && value["improved_edges"].as_bool().unwrap_or(false)
    });
    let pass = all_projections_pass
        && present_unchanged
        && branch_delta > 1.0e-4
        && branch_prediction_error < 1.0e-12;
    let output = serde_json::json!({
        "schema": "rheo-synthetic-raster-sandbox/1",
        "prefix_frames": PREFIX,
        "heldout_frames": TOTAL - PREFIX,
        "period_ticks": PERIOD,
        "projections": summary,
        "intervention": {
            "present_unchanged": present_unchanged,
            "branch_raster_mae": branch_delta,
            "branch_prediction_error": branch_prediction_error,
            "asset_phase": asset_phase(TOTAL),
        },
        "frames_dir": dir,
        "pass": pass,
    });
    println!("{}", serde_json::to_string_pretty(&output).map_err(|e| e.to_string())?);
    if !pass {
        return Err("synthetic raster sandbox failed controls".into());
    }
    let args: Vec<String> = std::env::args().collect();
    if let Some(index) = args.iter().position(|arg| arg == "--video-dir") {
        let dir = args.get(index + 1).ok_or("--video-dir needs a path")?;
        write_composite_video(dir, 96)?;
    }
    Ok(())
}
