//! Partial-observation multi-entity/occlusion sandbox: a localized 3-region
//! cyclic level asset and a 7-region roaming contact ring share one linear
//! contact-transport law and paired 2D/3D depth-ordered rasters. Rates are fit
//! from noisy/occluded 2D prefix observations; held-out rasters and a
//! contact-edit branch are scored against persistence, replay and shuffled ring.

use serde_json::json;

const ASSET: usize = 3;
const ROAM: usize = 7;
const REGIONS: usize = ASSET + ROAM;
const PREFIX: usize = 24;
const TOTAL: usize = 36;
const TRUE_ROAM_RATE: f64 = 0.22;
const W2: usize = 40;
const H2: usize = 30;
const W3: usize = 48;
const H3: usize = 36;

#[derive(Clone, Copy)]
enum Projection { Ortho2d, Perspective3d }

fn pos(index: usize, projection: Projection) -> (f64, f64, f64, f64) {
    if index < ASSET {
        let a = std::f64::consts::TAU * index as f64 / ASSET as f64;
        return match projection {
            Projection::Ortho2d => (0.22 + 0.09 * a.cos(), 0.5 + 0.16 * a.sin(), 0.085, 1.9),
            Projection::Perspective3d => (0.30 + 0.07 * a.cos(), 0.5 + 0.15 * a.sin(), 0.075, 2.4),
        };
    }
    let a = std::f64::consts::TAU * (index - ASSET) as f64 / ROAM as f64;
    match projection {
        Projection::Ortho2d => (0.68 + 0.20 * a.cos(), 0.5 + 0.26 * a.sin(), 0.060, 0.0),
        Projection::Perspective3d => {
            let x = a.cos();
            let y = a.sin();
            let z = 0.45 * a.sin();
            let depth = z + 3.2;
            (0.68 + 0.55 * x / depth, 0.5 + 0.72 * y / depth, 0.085 / depth, depth)
        }
    }
}

fn color(index: usize) -> [f64; 3] {
    if index < ASSET {
        [[0.20, 0.85, 1.0], [0.10, 0.55, 0.95], [0.35, 0.95, 0.85]][index]
    } else {
        let a = std::f64::consts::TAU * (index - ASSET) as f64 / ROAM as f64;
        [0.85 + 0.15 * a.cos(), 0.38 + 0.25 * a.sin().abs(), 0.10 + 0.15 * (a * 2.0).cos().abs()]
    }
}

struct Raster { width: usize, height: usize, alphas: Vec<[f64; REGIONS]>, order: Vec<[usize; REGIONS]> }

impl Raster {
    fn new(projection: Projection, width: usize, height: usize) -> Self {
        let positions: Vec<_> = (0..REGIONS).map(|i| pos(i, projection)).collect();
        let mut alphas = vec![[0.0; REGIONS]; width * height];
        let mut order = vec![[0; REGIONS]; width * height];
        for py in 0..height {
            let v = (py as f64 + 0.5) / height as f64;
            for px in 0..width {
                let u = (px as f64 + 0.5) / width as f64;
                let p = py * width + px;
                for (i, (x, y, r, _)) in positions.iter().enumerate() {
                    let dx = (u - x) / r.max(1e-4);
                    let dy = (v - y) / r.max(1e-4);
                    alphas[p][i] = 0.90 * (-0.5 * (dx * dx + dy * dy)).exp();
                }
                let mut ids: Vec<usize> = (0..REGIONS).collect();
                ids.sort_by(|a, b| positions[*b].3.total_cmp(&positions[*a].3).then(a.cmp(b)));
                for (slot, id) in ids.into_iter().enumerate() { order[p][slot] = id; }
            }
        }
        Self { width, height, alphas, order }
    }
    fn render(&self, probs: &[f64; REGIONS]) -> Vec<f64> {
        let mut px = vec![0.0; self.width * self.height * 3];
        for p in 0..self.width * self.height {
            let mut c = [0.05, 0.065, 0.095];
            for slot in 0..REGIONS {
                let r = self.order[p][slot];
                let a = self.alphas[p][r];
                if a <= 1e-4 { continue; }
                let base = color(r);
                let energy = 0.55 + 2.2 * probs[r];
                for ch in 0..3 {
                    let rc = (base[ch] * energy).min(1.0);
                    c[ch] = c[ch] * (1.0 - a) + rc * a;
                }
            }
            let o = p * 3;
            for ch in 0..3 { px[o + ch] = c[ch].clamp(0.0, 1.0); }
        }
        px
    }
    fn design(&self) -> (Vec<f64>, Vec<Vec<f64>>) {
        let pixels = self.width * self.height * 3;
        let zero = [0.0f64; REGIONS];
        let base = self.render(&zero);
        let mut columns = Vec::with_capacity(REGIONS);
        for r in 0..REGIONS {
            let mut e = [0.0f64; REGIONS]; e[r] = 1.0;
            let rp = self.render(&e);
            columns.push((0..pixels).map(|i| rp[i] - base[i]).collect::<Vec<f64>>());
        }
        (base, columns)
    }
    fn build(&self, base: &[f64], cols: &[Vec<f64>], probs: &[f64; REGIONS]) -> Vec<f64> {
        let mut out = base.to_vec();
        for r in 0..REGIONS {
            let p = probs[r];
            if p == 0.0 { continue; }
            for i in 0..out.len() { out[i] += cols[r][i] * p; }
        }
        out
    }
}

fn transition_asset(rate: f64) -> [[f64; ASSET]; ASSET] {
    let mut t = [[0.0; ASSET]; ASSET];
    for i in 0..ASSET {
        t[i][i] = 1.0 - rate;
        t[i][(i + 1) % ASSET] = rate;
    }
    t
}
fn transition_roam(rate: f64, contacts: &[[f64; ROAM]; ROAM]) -> [[f64; ROAM]; ROAM] {
    let mut t = [[0.0; ROAM]; ROAM];
    for i in 0..ROAM {
        let deg: f64 = contacts[i].iter().sum();
        for j in 0..ROAM {
            let flow = if deg > 0.0 { contacts[i][j] / deg } else { (i == j) as u8 as f64 };
            t[i][j] = (1.0 - rate) * ((i == j) as u8 as f64) + rate * flow;
        }
    }
    t
}
fn ring_contacts(step: usize) -> [[f64; ROAM]; ROAM] {
    let mut c = [[0.0; ROAM]; ROAM];
    for i in 0..ROAM {
        c[i][(i + 1) % ROAM] = 1.0;
        c[i][(i + ROAM - 1) % ROAM] = 1.0;
        if step != 1 { c[i][(i + step) % ROAM] = 1.0; }
    }
    c
}
fn step(p: &[f64; REGIONS], ta: &[[f64; ASSET]; ASSET], tr: &[[f64; ROAM]; ROAM]) -> [f64; REGIONS] {
    let mut n = [0.0; REGIONS];
    for i in 0..ASSET { for j in 0..ASSET { n[j] += p[i] * ta[i][j]; } }
    for i in 0..ROAM { for j in 0..ROAM { n[ASSET + j] += p[ASSET + i] * tr[i][j]; } }
    n
}
fn mae(a: &[f64], b: &[f64]) -> f64 { a.iter().zip(b).map(|(x, y)| (x - y).abs()).sum::<f64>() / a.len().max(1) as f64 }
fn edge_iou(a: &[f64], b: &[f64], w: usize, h: usize) -> f64 {
    let lum = |p: &[f64]| p.chunks_exact(3).map(|q| 0.2126*q[0]+0.7152*q[1]+0.0722*q[2]).collect::<Vec<_>>();
    let (la, lb) = (lum(a), lum(b));
    let (mut inter, mut union) = (0usize, 0usize);
    for y in 0..h { for x in 0..w {
        let i = y*w+x; let mut ns = Vec::new();
        if x+1<w { ns.push(i+1); } if y+1<h { ns.push(i+w); }
        for n in ns {
            let ea = (la[i]-la[n]).abs() > 0.06; let eb = (lb[i]-lb[n]).abs() > 0.06;
            if ea || eb { union += 1; if ea && eb { inter += 1; } }
        }
    }}
    if union == 0 { 1.0 } else { inter as f64 / union as f64 }
}
fn solve_linear(a: &mut [Vec<f64>], b: &mut [f64]) -> Vec<f64> {
    let n = b.len();
    for c in 0..n {
        let mut piv = c;
        for r in c+1..n { if a[r][c].abs() > a[piv][c].abs() { piv = r; } }
        if piv != c { a.swap(c, piv); b.swap(c, piv); }
        let d = a[c][c].max(1e-12);
        for r in c+1..n { let f = a[r][c]/d; for j in c..n { a[r][j] -= f*a[c][j]; } b[r] -= f*b[c]; }
    }
    let mut x = vec![0.0; n];
    for r in (0..n).rev() {
        let mut s = b[r]; for j in r+1..n { s -= a[r][j]*x[j]; }
        x[r] = s / a[r][r].max(1e-12);
    }
    x
}


fn scramble(frame: usize, px: usize, py: usize, width: usize) -> bool {
    (px * 7 + py * 13 + px * py + frame * 3 + width) % 5 != 0
}

fn main() -> Result<(), String> {
    let r2 = Raster::new(Projection::Ortho2d, W2, H2);
    let r3 = Raster::new(Projection::Perspective3d, W3, H3);
    let contacts = ring_contacts(1);
    let ta_true = transition_asset(1.0);
    let tr_true = transition_roam(TRUE_ROAM_RATE, &contacts);
    let mut states = vec![];
    let mut p = [0.0f64; REGIONS];
    p[0] = 0.6; // localized asset mass on 3-cycle
    p[ASSET] = 0.32; p[ASSET + 1] = 0.08; // roaming mass on 7-ring
    for _ in 0..=TOTAL {
        states.push(p);
        p = step(&p, &ta_true, &tr_true);
    }
    let (base2, cols2) = r2.design();
    let (base3, cols3) = r3.design();
    // Infer latent probabilities from occluded/noisy 2D prefix frames.
    let mut inferred = Vec::new();
    for frame in 0..=PREFIX {
        let truth = r2.build(&base2, &cols2, &states[frame]);
        let vars = REGIONS - 1;
        let pixels = W2 * H2 * 3;
        let mut gram = vec![vec![0.0; vars]; vars];
        let mut rhs = vec![0.0; vars];
        for py in 0..H2 { for px in 0..W2 {
            if !scramble(frame, px, py, W2) { continue; }
            let o = (py * W2 + px) * 3;
            let noise = 0.003 * ((((px as f64*12.9898 + py as f64*78.233 + frame as f64*37.719).sin())*43758.5453).fract()-0.5);
            for ch in 0..3 {
                let idx = o + ch;
                let y = truth[idx] + noise - base2[idx] - cols2[REGIONS-1][idx];
                let mut row = [0.0; REGIONS+2];
                for j in 0..vars { row[j] = cols2[j][idx] - cols2[REGIONS-1][idx]; }
                for i in 0..vars { rhs[i] += row[i]*y; for j in 0..vars { gram[i][j] += row[i]*row[j]; } }
            }
        }}
        for i in 0..vars { gram[i][i] += 1e-5; }
        let sol = solve_linear(&mut gram, &mut rhs);
        let mut lp = [0.0f64; REGIONS];
        let mut sum = 0.0;
        for i in 0..vars { lp[i] = sol[i].clamp(0.0, 1.0); sum += lp[i]; }
        lp[REGIONS-1] = (1.0 - sum).clamp(0.0, 1.0);
        let total: f64 = lp.iter().sum();
        if total > 1e-9 { for v in &mut lp { *v /= total; } }
        inferred.push(lp);
        let _ = pixels;
    }
    // Fit asset cycle rate and roam ring rate from inferred transitions.
    let mut a_num = 0.0; let mut a_den = 0.0;
    let perm = transition_asset(1.0);
    for t in 0..PREFIX {
        for i in 0..ASSET {
            let mut flowed = 0.0;
            for j in 0..ASSET { flowed += inferred[t][j] * perm[j][i]; }
            let flow = flowed - inferred[t][i];
            let delta = inferred[t+1][i] - inferred[t][i];
            a_num += delta * flow; a_den += flow * flow;
        }
    }
    let fit_asset_rate = (a_num / a_den.max(1e-12)).clamp(0.0, 1.0);
    let mut r_num = 0.0; let mut r_den = 0.0;
    let ring1 = transition_roam(1.0, &ring_contacts(1));
    for t in 0..PREFIX {
        for i in 0..ROAM {
            let mut flowed = 0.0;
            for j in 0..ROAM { flowed += inferred[t][ASSET+j] * ring1[j][i]; }
            let flow = flowed - inferred[t][ASSET+i];
            let delta = inferred[t+1][ASSET+i] - inferred[t][ASSET+i];
            r_num += delta * flow; r_den += flow * flow;
        }
    }
    let fit_roam_rate = (r_num / r_den.max(1e-12)).clamp(0.0, 1.0);
    let ta_fit = transition_asset(fit_asset_rate);
    let tr_fit = transition_roam(fit_roam_rate, &contacts);
    let tr_shuf = transition_roam(fit_roam_rate, &ring_contacts(2));
    let mut summary = serde_json::Map::new();
    let mut all_pass = true;
    for (label, raster, base, cols, width, height) in [
        ("ortho2d", &r2, &base2, &cols2, W2, H2),
        ("perspective3d", &r3, &base3, &cols3, W3, H3),
    ] {
        let mut model = inferred[PREFIX];
        let mut shuf = inferred[PREFIX];
        let mut merr = 0.0; let mut perr = 0.0; let mut rerr = 0.0; let mut serr = 0.0;
        let mut medge = 0.0; let mut pedge = 0.0;
        let mut frames = 0usize;
        for frame in (PREFIX+1)..=TOTAL {
            model = step(&model, &ta_fit, &tr_fit);
            shuf = step(&shuf, &transition_asset(1.0), &tr_shuf);
            let truth = raster.build(base, cols, &states[frame]);
            let pred = raster.build(base, cols, &model);
            let pers = raster.build(base, cols, &states[PREFIX]);
            let sh = raster.build(base, cols, &shuf);
            let replay = raster.build(base, cols, &states[(frame-PREFIX-1)%(PREFIX+1)]);
            merr += mae(&pred, &truth); perr += mae(&pers, &truth);
            rerr += mae(&replay, &truth); serr += mae(&sh, &truth);
            medge += edge_iou(&pred, &truth, width, height);
            pedge += edge_iou(&pers, &truth, width, height);
            frames += 1;
        }
        let n = frames as f64;
        let pass = merr < perr && merr < rerr && merr < serr && medge + 1e-9 >= pedge;
        all_pass &= pass;
        summary.insert(label.into(), json!({
            "fitted_asset_rate": fit_asset_rate,
            "fitted_roam_rate": fit_roam_rate,
            "true_roam_rate": TRUE_ROAM_RATE,
            "model_mae": merr / n, "persistence_mae": perr / n,
            "replay_mae": rerr / n, "shuffled_contact_mae": serr / n,
            "model_edge_iou": medge / n,
            "persistence_edge_iou": pedge / n,
            "improved_persistence": merr < perr,
            "improved_replay": merr < rerr,
            "improved_shuffled": merr < serr,
            "edge_nondegraded": medge + 1e-9 >= pedge,
            "pass": pass,
        }));
    }
    // Contact-edit branch on the roaming ring (asset block untouched).
    let mut edit_contacts = contacts;
    edit_contacts[0][1] = 0.15; edit_contacts[1][0] = 0.15;
    let tr_edit_true = transition_roam(TRUE_ROAM_RATE, &edit_contacts);
    let tr_edit_fit = transition_roam(fit_roam_rate, &edit_contacts);
    let mut base_true = states[PREFIX]; let mut edit_true = states[PREFIX];
    let mut base_model = inferred[PREFIX]; let mut edit_model = inferred[PREFIX];
    for _ in PREFIX..TOTAL {
        base_true = step(&base_true, &ta_true, &tr_true);
        edit_true = step(&edit_true, &ta_true, &tr_edit_true);
        base_model = step(&base_model, &ta_fit, &tr_fit);
        edit_model = step(&edit_model, &ta_fit, &tr_edit_fit);
    }
    let bt = r2.build(&base2, &cols2, &base_true);
    let et = r2.build(&base2, &cols2, &edit_true);
    let bm = r2.build(&base2, &cols2, &base_model);
    let em = r2.build(&base2, &cols2, &edit_model);
    let asset_diff = (0..ASSET).map(|i| (base_true[i]-edit_true[i]).abs()).fold(0.0f64, f64::max);
    let roam_diff = (ASSET..REGIONS).map(|i| (base_true[i]-edit_true[i]).abs()).fold(0.0f64, f64::max);
    let branch_truth = mae(&bt, &et);
    let branch_model = mae(&bm, &em);
    let edit_err = mae(&em, &et);
    let baseline_err = mae(&bm, &et);
    let branch_pass = asset_diff < 1e-12 && roam_diff > 1e-4 && branch_truth > 1e-4
        && branch_model > 1e-4 && edit_err < baseline_err;
    all_pass &= branch_pass;
    let output = json!({
        "schema": "rheo-synthetic-multi-entity-partial-sandbox/1",
        "prefix_frames": PREFIX, "heldout_frames": TOTAL-PREFIX,
        "observation": "deterministic 1/5 scattered pixel occlusion + +-0.0015 noise in 2D/3D plus 3D depth occlusion",
        "projections": summary,
        "intervention": {
            "asset_probability_difference": asset_diff,
            "roam_probability_difference": roam_diff,
            "branch_truth_mae": branch_truth,
            "branch_model_mae": branch_model,
            "edited_model_error": edit_err,
            "edited_baseline_error": baseline_err,
            "pass": branch_pass,
        },
        "pass": all_pass,
    });
    println!("{}", serde_json::to_string_pretty(&output).map_err(|e| e.to_string())?);
    if !all_pass { return Err("multi-entity partial sandbox failed controls".into()); }
    Ok(())
}
