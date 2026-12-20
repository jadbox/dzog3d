//! Synthetic partial-observation raster sandbox: a linear contact-diffusion
//! world is observed as paired 2D/3D rasters with clipping and deterministic
//! noise. The contact rate and periodic asset recurrence are fit from observed
//! latent projections, then held-out frames and a contact-edit branch are
//! predicted against persistence, replay and shuffled-contact controls.

use serde_json::json;

const REGIONS: usize = 7;
const PREFIX: usize = 12;
const TOTAL: usize = 24;
const W2: usize = 40;
const H2: usize = 30;
const W3: usize = 48;
const H3: usize = 36;
const TRUE_RATE: f64 = 0.22;
const ASSET_PERIOD: f64 = 6.0;

#[derive(Clone, Copy)]
enum Projection {
    Ortho2d,
    Perspective3d,
}

fn region_xy(index: usize, projection: Projection) -> (f64, f64, f64) {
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

fn asset_phase(frame: usize) -> f64 {
    let phase = std::f64::consts::TAU * (frame as f64 % ASSET_PERIOD) / ASSET_PERIOD;
    0.5 + 0.5 * phase.sin()
}

/// Build the linear map from latent `[p0..p6, phase, 1]` to visible pixels
/// (RGBA-free RGB, 3 channels per pixel).
fn build_design(projection: Projection) -> (Vec<f64>, usize, usize, Vec<bool>) {
    let (width, height) = match projection {
        Projection::Ortho2d => (W2, H2),
        Projection::Perspective3d => (W3, H3),
    };
    let positions: Vec<(f64, f64, f64)> = (0..REGIONS)
        .map(|index| region_xy(index, projection))
        .collect();
    let mut design = Vec::with_capacity(width * height * 3 * (REGIONS + 2));
    let mut visible = Vec::with_capacity(width * height);
    for py in 0..height {
        let v = (py as f64 + 0.5) / height as f64;
        for px in 0..width {
            let u = (px as f64 + 0.5) / width as f64;
            let mut weights = [0.0f64; REGIONS];
            let mut total = 0.0f64;
            for (index, (rx, ry, radius)) in positions.iter().enumerate() {
                let dx = (u - rx) / radius.max(1.0e-3);
                let dy = (v - ry) / radius.max(1.0e-3);
                let weight = (-0.5 * (dx * dx + dy * dy)).exp();
                weights[index] = weight;
                total += weight;
            }
            let total = total.max(1.0e-9);
            let normalized: Vec<f64> = weights.iter().map(|w| w / total).collect();
            let mut constant = [0.04, 0.045, 0.055];
            for index in 0..REGIONS {
                let base = base_color(index);
                for c in 0..3 {
                    constant[c] += normalized[index] * 0.35 * base[c];
                }
            }
            for c in 0..3 {
                for index in 0..REGIONS {
                    design.push(normalized[index] * 0.45 * [1.0, 0.8, 0.25][c]);
                }
                design.push(normalized[0] * [0.08, 0.22, 0.30][c]);
                design.push(constant[c]);
            }
            visible.push((px * 7 + py * 13 + px * py) % 3 != 0);
        }
    }
    (design, width, height, visible)
}

fn render_from_latent(
    design: &[f64],
    latent: &[f64; REGIONS + 2],
    width: usize,
    height: usize,
) -> Vec<f64> {
    let mut pixels = Vec::with_capacity(width * height * 3);
    for pixel in 0..width * height {
        let row = pixel * 3 * (REGIONS + 2);
        for c in 0..3 {
            let offset = row + c * (REGIONS + 2);
            let mut value = 0.0;
            for j in 0..REGIONS + 2 {
                value += design[offset + j] * latent[j];
            }
            pixels.push(value.clamp(0.0, 1.0));
        }
    }
    pixels
}

fn observed_pixels(
    design: &[f64],
    latent: &[f64; REGIONS + 2],
    width: usize,
    height: usize,
    visible: &[bool],
    frame: usize,
) -> (Vec<f64>, Vec<bool>) {
    let mut pixels = render_from_latent(design, latent, width, height);
    let mut used = Vec::with_capacity(width * height);
    for py in 0..height {
        for px in 0..width {
            let pixel = py * width + px;
            let noise = 0.003
                * ((((px as f64 * 12.9898 + py as f64 * 78.233 + frame as f64 * 37.719).sin())
                    * 43758.5453)
                    .fract()
                    - 0.5);
            for c in 0..3 {
                pixels[pixel * 3 + c] = (pixels[pixel * 3 + c] + noise).clamp(0.0, 1.0);
            }
            used.push(visible[pixel]);
        }
    }
    (pixels, used)
}

fn infer_latent(
    design: &[f64],
    pixels: &[f64],
    visible: &[bool],
    width: usize,
    height: usize,
) -> [f64; REGIONS + 2] {
    let vars = REGIONS; // p0..p5 + phase; p6 = 1 - sum(p0..p5)
    let cols = REGIONS + 2;
    let reference = REGIONS - 1;
    let phase_col = REGIONS;
    let constant_col = REGIONS + 1;
    let mut gram = vec![vec![0.0f64; vars]; vars];
    let mut rhs = vec![0.0f64; vars];
    for pixel in 0..width * height {
        if !visible[pixel] {
            continue;
        }
        for c in 0..3 {
            let offset = (pixel * 3 + c) * cols;
            let reference_coeff = design[offset + reference];
            let y = pixels[pixel * 3 + c]
                - design[offset + constant_col]
                - reference_coeff;
            let mut row = [0.0f64; REGIONS];
            for j in 0..reference {
                row[j] = design[offset + j] - reference_coeff;
            }
            row[vars - 1] = design[offset + phase_col];
            for i in 0..vars {
                rhs[i] += row[i] * y;
                for j in 0..vars {
                    gram[i][j] += row[i] * row[j];
                }
            }
        }
    }
    for i in 0..vars {
        gram[i][i] += 1.0e-5;
    }
    let solution = solve_linear(&mut gram, &mut rhs);
    let mut latent = [0.0f64; REGIONS + 2];
    let mut sum = 0.0;
    for i in 0..reference {
        latent[i] = solution[i].clamp(0.0, 1.0);
        sum += latent[i];
    }
    latent[reference] = (1.0 - sum).clamp(0.0, 1.0);
    let total: f64 = latent[..REGIONS].iter().sum();
    if total > 1.0e-9 {
        for i in 0..REGIONS {
            latent[i] /= total;
        }
    }
    latent[REGIONS] = solution[vars - 1].clamp(0.0, 1.0);
    latent[REGIONS + 1] = 1.0;
    latent
}

fn solve_linear(a: &mut [Vec<f64>], b: &mut [f64]) -> Vec<f64> {
    let n = b.len();
    for col in 0..n {
        let mut pivot = col;
        for row in col + 1..n {
            if a[row][col].abs() > a[pivot][col].abs() {
                pivot = row;
            }
        }
        if pivot != col {
            a.swap(col, pivot);
            b.swap(col, pivot);
        }
        let diagonal = a[col][col].max(1.0e-12);
        for row in col + 1..n {
            let factor = a[row][col] / diagonal;
            for j in col..n {
                a[row][j] -= factor * a[col][j];
            }
            b[row] -= factor * b[col];
        }
    }
    let mut x = vec![0.0f64; n];
    for row in (0..n).rev() {
        let mut total = b[row];
        for j in row + 1..n {
            total -= a[row][j] * x[j];
        }
        x[row] = total / a[row][row].max(1.0e-12);
    }
    x
}

fn ring_transition(rate: f64, contacts: &[[f64; REGIONS]; REGIONS]) -> Vec<[f64; REGIONS]> {
    let mut out = vec![[0.0f64; REGIONS]; REGIONS];
    for i in 0..REGIONS {
        let degree: f64 = contacts[i].iter().sum();
        for j in 0..REGIONS {
            let flow = if degree > 1.0e-12 {
                contacts[i][j] / degree
            } else {
                (i == j) as u8 as f64
            };
            out[i][j] = (1.0 - rate) * ((i == j) as u8 as f64) + rate * flow;
        }
    }
    out
}

fn ring_contacts() -> [[f64; REGIONS]; REGIONS] {
    let mut contacts = [[0.0f64; REGIONS]; REGIONS];
    for i in 0..REGIONS {
        contacts[i][(i + 1) % REGIONS] = 1.0;
        contacts[i][(i + REGIONS - 1) % REGIONS] = 1.0;
    }
    contacts
}

fn step_probabilities(p: &[f64; REGIONS], transition: &[[f64; REGIONS]]) -> [f64; REGIONS] {
    let mut next = [0.0f64; REGIONS];
    for i in 0..REGIONS {
        for j in 0..REGIONS {
            next[j] += p[i] * transition[i][j];
        }
    }
    let sum: f64 = next.iter().sum();
    if sum > 1.0e-12 {
        for value in &mut next {
            *value /= sum;
        }
    }
    next
}

fn luma(pixels: &[f64]) -> Vec<f64> {
    pixels
        .chunks_exact(3)
        .map(|pixel| 0.2126 * pixel[0] + 0.7152 * pixel[1] + 0.0722 * pixel[2])
        .collect()
}

fn edge_iou(a: &[f64], b: &[f64], width: usize, height: usize) -> f64 {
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
                let ea = (la[index] - la[neighbor]).abs() > 0.08;
                let eb = (lb[index] - lb[neighbor]).abs() > 0.08;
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

fn mae(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| (x - y).abs()).sum::<f64>() / a.len().max(1) as f64
}

fn main() -> Result<(), String> {
    let contacts = ring_contacts();
    let transition_true = ring_transition(TRUE_RATE, &contacts);
    let mut latent_states = Vec::with_capacity(TOTAL + 1);
    let mut p = [0.0f64; REGIONS];
    p[0] = 0.8;
    p[1] = 0.2;
    for frame in 0..=TOTAL {
        let mut latent = [0.0f64; REGIONS + 2];
        latent[..REGIONS].copy_from_slice(&p);
        latent[REGIONS] = asset_phase(frame);
        latent[REGIONS + 1] = 1.0;
        latent_states.push(latent);
        p = step_probabilities(&p, &transition_true);
    }

    let mut results = serde_json::Map::new();
    let mut all_pass = true;
    let mut fitted_rate_2d = TRUE_RATE;
    let mut phase_coeff_2d = [0.0f64; 4];
    let mut inferred_2d: Vec<[f64; REGIONS + 2]> = Vec::new();
    for (label, projection) in [("ortho2d", Projection::Ortho2d), ("perspective3d", Projection::Perspective3d)] {
        let (design, width, height, visible) = build_design(projection);
        let mut inferred = Vec::with_capacity(PREFIX + 1);
        let mut observed_frames = Vec::with_capacity(PREFIX + 1);
        for frame in 0..=PREFIX {
            let (pixels, used) = observed_pixels(&design, &latent_states[frame], width, height, &visible, frame);
            let latent = infer_latent(&design, &pixels, &used, width, height);
            inferred.push(latent);
            observed_frames.push(pixels);
        }
        // Fit linear contact rate from inferred prefix transitions.
        let ring_flow = ring_transition(1.0, &contacts);
        let mut numerator = 0.0;
        let mut denominator = 0.0;
        for t in 0..PREFIX {
            let p = &inferred[t][..REGIONS];
            let next = &inferred[t + 1][..REGIONS];
            for i in 0..REGIONS {
                let mut flowed = 0.0;
                for j in 0..REGIONS {
                    flowed += p[j] * ring_flow[j][i];
                }
                let flow = flowed - p[i];
                let delta = next[i] - p[i];
                numerator += delta * flow;
                denominator += flow * flow;
            }
        }
        let fitted_rate = (numerator / denominator.max(1.0e-12)).clamp(0.0, 1.0);
        // Fit a sinusoidal phase model: phase(t)=c0+a*sin(wt)+b*cos(wt).
        let mut phase_coeff = [0.0f64; 3];
        let mut phase_freq = 0.0f64;
        let mut best_sse = f64::INFINITY;
        for step in 0..400 {
            let w = 0.05 + step as f64 * (3.0 - 0.05) / 399.0;
            let mut a = vec![vec![0.0f64; 3]; 3];
            let mut b = vec![0.0f64; 3];
            for t in 0..=PREFIX {
                let row = [1.0, (w * t as f64).sin(), (w * t as f64).cos()];
                let target = inferred[t][REGIONS];
                for i in 0..3 {
                    b[i] += row[i] * target;
                    for j in 0..3 {
                        a[i][j] += row[i] * row[j];
                    }
                }
            }
            for i in 0..3 {
                a[i][i] += 1.0e-9;
            }
            let coeff = solve_linear(&mut a, &mut b);
            let mut sse = 0.0;
            for t in 0..=PREFIX {
                let pred = coeff[0]
                    + coeff[1] * (w * t as f64).sin()
                    + coeff[2] * (w * t as f64).cos();
                let e = pred - inferred[t][REGIONS];
                sse += e * e;
            }
            if sse < best_sse {
                best_sse = sse;
                phase_coeff = [coeff[0], coeff[1], coeff[2]];
                phase_freq = w;
            }
        }
        if label == "ortho2d" {
            fitted_rate_2d = fitted_rate;
            phase_coeff_2d = [phase_coeff[0], phase_coeff[1], phase_coeff[2], phase_freq];
            inferred_2d = inferred.clone();
        }
        let fitted_transition = ring_transition(fitted_rate, &contacts);
        // Shuffled-contact control: break ring into star/next-next edges.
        let mut shuffled_contacts = [[0.0f64; REGIONS]; REGIONS];
        for i in 0..REGIONS {
            shuffled_contacts[i][(i + 2) % REGIONS] = 1.0;
            shuffled_contacts[i][(i + 3) % REGIONS] = 1.0;
        }
        let shuffled_transition = ring_transition(fitted_rate, &shuffled_contacts);
        let mut pred_p = [0.0f64; REGIONS];
        pred_p.copy_from_slice(&inferred[PREFIX][..REGIONS]);
        let mut shuf_p = pred_p;

        let mut model_err = 0.0;
        let mut persistence_err = 0.0;
        let mut replay_err = 0.0;
        let mut shuffled_err = 0.0;
        let mut model_edges = 0.0;
        let mut persistence_edges = 0.0;
        let mut frames = 0usize;
        for frame in (PREFIX + 1)..=TOTAL {
            pred_p = step_probabilities(&pred_p, &fitted_transition);
            shuf_p = step_probabilities(&shuf_p, &shuffled_transition);
            let phase = (phase_coeff[0]
                + phase_coeff[1] * (phase_freq * frame as f64).sin()
                + phase_coeff[2] * (phase_freq * frame as f64).cos())
                .clamp(0.0, 1.0);
            let mut predicted_latent = [0.0f64; REGIONS + 2];
            predicted_latent[..REGIONS].copy_from_slice(&pred_p);
            predicted_latent[REGIONS] = phase;
            predicted_latent[REGIONS + 1] = 1.0;
            let mut shuffled_latent = predicted_latent;
            shuffled_latent[..REGIONS].copy_from_slice(&shuf_p);
            let truth = render_from_latent(&design, &latent_states[frame], width, height);
            let predicted = render_from_latent(&design, &predicted_latent, width, height);
            let persisted = render_from_latent(&design, &latent_states[PREFIX], width, height);
            let shuffled = render_from_latent(&design, &shuffled_latent, width, height);
            let replay_index = (frame - PREFIX - 1) % (PREFIX + 1);
            let replayed = render_from_latent(&design, &latent_states[replay_index], width, height);
            model_err += mae(&predicted, &truth);
            persistence_err += mae(&persisted, &truth);
            replay_err += mae(&replayed, &truth);
            shuffled_err += mae(&shuffled, &truth);
            model_edges += edge_iou(&predicted, &truth, width, height);
            persistence_edges += edge_iou(&persisted, &truth, width, height);
            frames += 1;
        }
        let count = frames as f64;
        let improvement = model_err < persistence_err
            && model_err < replay_err
            && model_err < shuffled_err
            && model_edges > persistence_edges;
        all_pass &= improvement;
        results.insert(
            label.into(),
            json!({
                "fitted_rate": fitted_rate,
                "true_rate": TRUE_RATE,
                "phase_coefficients": [phase_coeff[0], phase_coeff[1], phase_coeff[2]],
                "phase_frequency": phase_freq,
                "heldout_frames": frames,
                "model_mae": model_err / count,
                "persistence_mae": persistence_err / count,
                "observed_replay_mae": replay_err / count,
                "shuffled_contact_mae": shuffled_err / count,
                "model_edge_iou": model_edges / count,
                "persistence_edge_iou": persistence_edges / count,
                "improved_persistence": model_err < persistence_err,
                "improved_replay": model_err < replay_err,
                "improved_shuffled": model_err < shuffled_err,
                "improved_edges": model_edges > persistence_edges,
            }),
        );
    }
    // Contact-edit branch from the shared present at PREFIX in 2D.
    let (design, width, height, _visible) = build_design(Projection::Ortho2d);
    let mut edited_contacts = contacts;
    edited_contacts[0][1] = 0.15;
    edited_contacts[1][0] = 0.15;
    let transition_edited = ring_transition(TRUE_RATE, &edited_contacts);
    let fitted_edited = ring_transition(fitted_rate_2d, &edited_contacts);
    let fitted_base = ring_transition(fitted_rate_2d, &contacts);
    let mut pb = [0.0f64; REGIONS];
    let mut pe = [0.0f64; REGIONS];
    let mut mb = [0.0f64; REGIONS];
    let mut me = [0.0f64; REGIONS];
    pb.copy_from_slice(&latent_states[PREFIX][..REGIONS]);
    pe.copy_from_slice(&pb);
    mb.copy_from_slice(&inferred_2d[PREFIX][..REGIONS]);
    me.copy_from_slice(&mb);
    let mut truth_base = latent_states[PREFIX];
    let mut truth_edit = latent_states[PREFIX];
    let mut model_base = latent_states[PREFIX];
    let mut model_edit = latent_states[PREFIX];
    for frame in PREFIX + 1..=TOTAL {
        pb = step_probabilities(&pb, &transition_true);
        pe = step_probabilities(&pe, &transition_edited);
        mb = step_probabilities(&mb, &fitted_base);
        me = step_probabilities(&me, &fitted_edited);
        let w = phase_coeff_2d[3];
        let phase = (phase_coeff_2d[0]
            + phase_coeff_2d[1] * (w * frame as f64).sin()
            + phase_coeff_2d[2] * (w * frame as f64).cos())
            .clamp(0.0, 1.0);
        for i in 0..REGIONS {
            truth_base[i] = pb[i];
            truth_edit[i] = pe[i];
            model_base[i] = mb[i];
            model_edit[i] = me[i];
        }
        truth_base[REGIONS] = asset_phase(frame);
        truth_edit[REGIONS] = asset_phase(frame);
        model_base[REGIONS] = phase;
        model_edit[REGIONS] = phase;
    }
    let truth_base_raster = render_from_latent(&design, &truth_base, width, height);
    let truth_edit_raster = render_from_latent(&design, &truth_edit, width, height);
    let model_base_raster = render_from_latent(&design, &model_base, width, height);
    let model_edit_raster = render_from_latent(&design, &model_edit, width, height);
    let branch_truth_delta = mae(&truth_base_raster, &truth_edit_raster);
    let branch_model_delta = mae(&model_base_raster, &model_edit_raster);
    let edited_model_error = mae(&model_edit_raster, &truth_edit_raster);
    let edited_baseline_error = mae(&model_base_raster, &truth_edit_raster);
    let intervention_ok = branch_truth_delta > 1.0e-4
        && branch_model_delta > 1.0e-4
        && edited_model_error < edited_baseline_error;
    all_pass &= intervention_ok;
    let output = json!({
        "schema": "rheo-synthetic-partial-raster-sandbox/1",
        "prefix_frames": PREFIX,
        "heldout_frames": TOTAL - PREFIX,
        "observation": "deterministic 1/3 scattered pixel occlusion in both projections; deterministic +-0.0015 pixel noise",
        "projections": results,
        "intervention": {
            "branch_truth_mae": branch_truth_delta,
            "branch_model_mae": branch_model_delta,
            "edited_model_error": edited_model_error,
            "edited_baseline_error": edited_baseline_error,
            "pass": intervention_ok,
        },
        "pass": all_pass,
    });
    println!("{}", serde_json::to_string_pretty(&output).map_err(|e| e.to_string())?);
    if !all_pass {
        return Err("synthetic partial raster sandbox failed controls".into());
    }
    Ok(())
}
