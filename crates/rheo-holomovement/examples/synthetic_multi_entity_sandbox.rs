//! Synthetic multi-entity / occlusion sandbox: one contact field carries a
//! localized two-region periodic level asset and a roaming excitation on a
//! seven-region ring. Paired 2D/3D rasters use depth-ordered compositing in 3D;
//! held-out prediction and a shared-present contact-edit branch are controlled
//! against persistence and shuffled-contact evolution.

use std::collections::BTreeMap;

use rheo_holomovement::{
    BeableExcitation, Complex, ContactMatrix, HolomovementClock, OrderHierarchy, PSet,
    PreSpaceComplex, Provenance, RegionChart, RegionId, SharedBeableState,
};

const REGIONS: usize = 9;
const PREFIX: usize = 12;
const TOTAL: usize = 24;
const VIDEO_FRAMES: usize = 96;
const PANEL_W: usize = 320;
const PANEL_H: usize = 180;

#[derive(Clone, Copy)]
enum Projection {
    Ortho2d,
    Perspective3d,
}

fn region_id(index: usize) -> RegionId {
    RegionId(index as u64)
}

fn build_complex() -> Result<PreSpaceComplex, String> {
    let mut regions = Vec::new();
    for index in 0..REGIONS {
        regions.push(RegionChart {
            id: region_id(index),
            scale: 0,
            rank: 2,
            measure: 1.0,
            boundary: Vec::new(),
            provenance: Provenance::Observed,
            uncertainty: 0.0,
        });
    }
    let mut p_sets = PSet::new(1)?;
    for index in 0..REGIONS {
        p_sets.set(region_id(index), vec![Complex::ONE])?;
    }
    let mut contacts = ContactMatrix::new();
    // Localized two-region asset block (0,1): closed periodic exchange.
    contacts.set(region_id(0), region_id(1), Complex::new(1.2, 0.2))?;
    contacts.set(region_id(1), region_id(0), Complex::new(1.2, -0.2))?;
    // Roaming ring (2..8): contact cycle.
    for index in 2..REGIONS {
        let a = region_id(index);
        let b = region_id(2 + (index - 2 + 1) % (REGIONS - 2));
        contacts.set(a, b, Complex::new(1.0, 0.15))?;
        contacts.set(b, a, Complex::new(1.0, -0.15))?;
    }
    let orders = vec![OrderHierarchy::from_samples(&[0.0, 1.0, 2.0, 3.0], 2)?];
    PreSpaceComplex::new(regions, p_sets, contacts, orders)
}

fn initial_state() -> Result<SharedBeableState, String> {
    let complex = build_complex()?;
    let mut amplitudes = BTreeMap::new();
    amplitudes.insert(region_id(0), Complex::new(1.0, 0.0));
    amplitudes.insert(region_id(2), Complex::new(0.8, 0.0));
    amplitudes.insert(region_id(5), Complex::new(0.25, 0.1));
    let excitation = BeableExcitation::new(&complex, amplitudes)?;
    let clock = HolomovementClock::new(0.1)?;
    SharedBeableState::new(complex, excitation, clock)
}

fn shuffled_state(state: &SharedBeableState) -> Result<SharedBeableState, String> {
    let mut shuffled = state.clone();
    let mut contacts = ContactMatrix::new();
    for index in 2..REGIONS {
        let a = region_id(index);
        let b = region_id(2 + (index - 2 + 2) % (REGIONS - 2));
        contacts.set(a, b, Complex::new(1.0, 0.15))?;
        contacts.set(b, a, Complex::new(1.0, -0.15))?;
    }
    // Preserve the asset block exactly; scramble only roaming contacts.
    contacts.set(region_id(0), region_id(1), Complex::new(1.2, 0.2))?;
    contacts.set(region_id(1), region_id(0), Complex::new(1.2, -0.2))?;
    shuffled.complex.contact = contacts;
    Ok(shuffled)
}

fn region_screen_pos(index: usize, projection: Projection) -> (f64, f64, f64, f64) {
    // Returns (u, v, radius, depth). z larger means farther from camera.
    if index < 2 {
        let offset = if index == 0 { -0.12 } else { 0.12 };
        return match projection {
            Projection::Ortho2d => (0.22 + offset, 0.5, 0.085, 0.0),
            Projection::Perspective3d => (0.30 + offset * 0.7, 0.5, 0.075, 2.5),
        };
    }
    let angle = std::f64::consts::TAU * (index - 2) as f64 / (REGIONS - 2) as f64;
    match projection {
        Projection::Ortho2d => (
            0.68 + 0.20 * angle.cos(),
            0.5 + 0.26 * angle.sin(),
            0.060,
            0.0,
        ),
        Projection::Perspective3d => {
            let x = angle.cos();
            let y = angle.sin();
            let z = 0.45 * angle.sin();
            let depth = z + 3.2;
            (
                0.68 + 0.55 * x / depth,
                0.5 + 0.72 * y / depth,
                0.085 / depth,
                depth,
            )
        }
    }
}

fn region_color(index: usize) -> [f64; 3] {
    if index == 0 {
        [0.20, 0.85, 1.0]
    } else if index == 1 {
        [0.10, 0.50, 0.95]
    } else {
        let angle = std::f64::consts::TAU * (index - 2) as f64 / (REGIONS - 2) as f64;
        [
            0.85 + 0.15 * angle.cos(),
            0.35 + 0.25 * angle.sin().abs(),
            0.10 + 0.15 * (angle * 2.0).cos().abs(),
        ]
    }
}

struct Rasterizer {
    width: usize,
    height: usize,
    alphas: Vec<[f64; REGIONS]>,
    order: Vec<[usize; REGIONS]>,
}

impl Rasterizer {
    fn new(projection: Projection, width: usize, height: usize) -> Self {
        let positions: Vec<(f64, f64, f64, f64)> = (0..REGIONS)
            .map(|index| region_screen_pos(index, projection))
            .collect();
        let mut order = vec![[0usize; REGIONS]; width * height];
        let mut alphas = vec![[0.0f64; REGIONS]; width * height];
        for py in 0..height {
            let v = (py as f64 + 0.5) / height as f64;
            for px in 0..width {
                let u = (px as f64 + 0.5) / width as f64;
                let pixel = py * width + px;
                for (index, (x, y, radius, _)) in positions.iter().enumerate() {
                    let dx = (u - x) / radius.max(1.0e-4);
                    let dy = (v - y) / radius.max(1.0e-4);
                    alphas[pixel][index] = 0.90 * (-0.5 * (dx * dx + dy * dy)).exp();
                }
                let mut ids: Vec<usize> = (0..REGIONS).collect();
                ids.sort_by(|a, b| {
                    positions[*b]
                        .3
                        .total_cmp(&positions[*a].3)
                        .then(a.cmp(b))
                });
                for (slot, id) in ids.into_iter().enumerate() {
                    order[pixel][slot] = id;
                }
            }
        }
        Self { width, height, alphas, order }
    }

    fn render(&self, state: &SharedBeableState) -> Vec<f64> {
        let probabilities: Vec<f64> = (0..REGIONS)
            .map(|index| state.excitation.probability(region_id(index)))
            .collect();
        let mut pixels = vec![0.0f64; self.width * self.height * 3];
        for pixel in 0..self.width * self.height {
            let mut color = [0.05, 0.065, 0.095];
            for slot in 0..REGIONS {
                let region = self.order[pixel][slot];
                let alpha = self.alphas[pixel][region];
                if alpha <= 1.0e-4 {
                    continue;
                }
                let base = region_color(region);
                let energy = 0.55 + 2.2 * probabilities[region];
                for channel in 0..3 {
                    let region_color = (base[channel] * energy).min(1.0);
                    color[channel] = color[channel] * (1.0 - alpha) + region_color * alpha;
                }
            }
            let offset = pixel * 3;
            for channel in 0..3 {
                pixels[offset + channel] = color[channel].clamp(0.0, 1.0);
            }
        }
        pixels
    }
}

fn mae(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| (x - y).abs()).sum::<f64>() / a.len().max(1) as f64
}

fn edge_iou(a: &[f64], b: &[f64], width: usize, height: usize) -> f64 {
    let luma = |pixels: &[f64]| -> Vec<f64> {
        pixels
            .chunks_exact(3)
            .map(|p| 0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2])
            .collect()
    };
    let la = luma(a);
    let lb = luma(b);
    let mut inter = 0usize;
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
                let ea = (la[index] - la[neighbor]).abs() > 0.06;
                let eb = (lb[index] - lb[neighbor]).abs() > 0.06;
                if ea || eb {
                    union += 1;
                    if ea && eb {
                        inter += 1;
                    }
                }
            }
        }
    }
    if union == 0 { 1.0 } else { inter as f64 / union as f64 }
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

fn composite(baseline_2d: &[f64], baseline_3d: &[f64], edited_2d: &[f64], edited_3d: &[f64]) -> Vec<f64> {
    let mut out = vec![0.0f64; 640 * 360 * 3];
    for (row, panels) in [(baseline_2d, baseline_3d), (edited_2d, edited_3d)].into_iter().enumerate() {
        for y in 0..PANEL_H {
            for x in 0..PANEL_W {
                let left = (y * PANEL_W + x) * 3;
                let right = left;
                let top = ((row * PANEL_H + y) * 640 + x) * 3;
                let right_dest = ((row * PANEL_H + y) * 640 + PANEL_W + x) * 3;
                out[top..top + 3].copy_from_slice(&panels.0[left..left + 3]);
                out[right_dest..right_dest + 3].copy_from_slice(&panels.1[right..right + 3]);
            }
        }
    }
    out
}

fn render_video(dir: &str) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|error| format!("{dir}: {error}"))?;
    let r2 = Rasterizer::new(Projection::Ortho2d, PANEL_W, PANEL_H);
    let r3 = Rasterizer::new(Projection::Perspective3d, PANEL_W, PANEL_H);
    let mut baseline = initial_state()?;
    let mut edited = baseline.clone();
    let mid = VIDEO_FRAMES / 2;
    for frame in 0..VIDEO_FRAMES {
        if frame == mid {
            let (_, branch) = baseline.branch_with_contact_edit(
                region_id(2),
                region_id(4),
                Complex::new(1.3, 0.0),
            )?;
            edited = branch;
        }
        if frame >= mid {
            edited.step()?;
        }
        let b2 = r2.render(&baseline);
        let b3 = r3.render(&baseline);
        let e2 = r2.render(&edited);
        let e3 = r3.render(&edited);
        let frame_pixels = composite(&b2, &b3, &e2, &e3);
        write_ppm(&format!("{dir}/frame_{frame:04}.ppm"), &frame_pixels, 640, 360)?;
        baseline.step()?;
    }
    Ok(())
}

fn main() -> Result<(), String> {
    let r2 = Rasterizer::new(Projection::Ortho2d, PANEL_W, PANEL_H);
    let r3 = Rasterizer::new(Projection::Perspective3d, PANEL_W, PANEL_H);
    let initial = initial_state()?;
    let mut truth_states = vec![initial.clone()];
    let mut state = initial.clone();
    for _ in 0..TOTAL {
        state.step()?;
        truth_states.push(state.clone());
    }
    let mut summary = serde_json::Map::new();
    let mut all_pass = true;
    for (label, raster, width, height) in [
        ("ortho2d", &r2, PANEL_W, PANEL_H),
        ("perspective3d", &r3, PANEL_W, PANEL_H),
    ] {
        let mut model_state = truth_states[PREFIX].clone();
        let persistence_state = truth_states[PREFIX].clone();
        let mut shuffled = shuffled_state(&persistence_state)?;
        let mut model_error = 0.0;
        let mut persistence_error = 0.0;
        let mut shuffled_error = 0.0;
        let mut model_edges = 0.0;
        let mut persistence_edges = 0.0;
        let mut shuffled_edges = 0.0;
        let mut frames = 0usize;
        for frame in (PREFIX + 1)..=TOTAL {
            model_state.step()?;
            shuffled.step()?;
            let truth = raster.render(&truth_states[frame]);
            let predicted = raster.render(&model_state);
            let persisted = raster.render(&persistence_state);
            let shuf = raster.render(&shuffled);
            model_error += mae(&predicted, &truth);
            persistence_error += mae(&persisted, &truth);
            shuffled_error += mae(&shuf, &truth);
            model_edges += edge_iou(&predicted, &truth, width, height);
            persistence_edges += edge_iou(&persisted, &truth, width, height);
            shuffled_edges += edge_iou(&shuf, &truth, width, height);
            frames += 1;
        }
        let count = frames.max(1) as f64;
        let edges_ok = model_edges + 1.0e-9 >= persistence_edges
            && model_edges + 1.0e-9 >= shuffled_edges;
        let pass = model_error < persistence_error
            && model_error < shuffled_error
            && edges_ok;
        all_pass &= pass;
        summary.insert(
            label.into(),
            serde_json::json!({
                "frames": frames,
                "model_mae": model_error / count,
                "persistence_mae": persistence_error / count,
                "shuffled_contact_mae": shuffled_error / count,
                "model_edge_iou": model_edges / count,
                "persistence_edge_iou": persistence_edges / count,
                "shuffled_edge_iou": shuffled_edges / count,
                "improved_persistence": model_error < persistence_error,
                "improved_shuffled": model_error < shuffled_error,
                "edge_nondegraded": edges_ok,
                "pass": pass,
            }),
        );
    }
    // Contact-edit branch: edit only the roaming ring; asset block must match.
    let present = truth_states[PREFIX].clone();
    let (mut baseline_branch, mut edited_branch) = present.branch_with_contact_edit(
        region_id(2),
        region_id(4),
        Complex::new(1.3, 0.0),
    )?;
    for _ in PREFIX..TOTAL {
        baseline_branch.step()?;
        edited_branch.step()?;
    }
    let asset_difference = (0..2)
        .map(|index| {
            (baseline_branch.excitation.probability(region_id(index))
                - edited_branch.excitation.probability(region_id(index)))
            .abs()
        })
        .fold(0.0f64, f64::max);
    let roam_difference = (2..REGIONS)
        .map(|index| {
            (baseline_branch.excitation.probability(region_id(index))
                - edited_branch.excitation.probability(region_id(index)))
            .abs()
        })
        .fold(0.0f64, f64::max);
    let branch_2d_delta = mae(
        &r2.render(&baseline_branch),
        &r2.render(&edited_branch),
    );
    let branch_3d_delta = mae(
        &r3.render(&baseline_branch),
        &r3.render(&edited_branch),
    );
    let branch_pass = asset_difference < 1.0e-12
        && roam_difference > 1.0e-4
        && branch_2d_delta > 1.0e-4
        && branch_3d_delta > 1.0e-4;
    all_pass &= branch_pass;
    let output = serde_json::json!({
        "schema": "rheo-synthetic-multi-entity-sandbox/1",
        "prefix_frames": PREFIX,
        "heldout_frames": TOTAL - PREFIX,
        "projections": summary,
        "occlusion": "3D panel uses depth-ordered alpha compositing for perspective ring regions",
        "intervention": {
            "asset_probability_difference": asset_difference,
            "roam_probability_difference": roam_difference,
            "branch_2d_raster_mae": branch_2d_delta,
            "branch_3d_raster_mae": branch_3d_delta,
            "pass": branch_pass,
        },
        "pass": all_pass,
    });
    println!("{}", serde_json::to_string_pretty(&output).map_err(|e| e.to_string())?);
    if !all_pass {
        return Err("synthetic multi-entity sandbox failed controls".into());
    }
    let args: Vec<String> = std::env::args().collect();
    if let Some(index) = args.iter().position(|arg| arg == "--video-dir") {
        let dir = args.get(index + 1).ok_or("--video-dir needs a path")?;
        render_video(dir)?;
    }
    Ok(())
}
