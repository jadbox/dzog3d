//! Holographic coarse-to-fine unfolding of an observed 2-D entity into a
//! procedural `BodyPlan` (`CreatureSpec`).
//!
//! One algorithm handles humanoids, non-humanoid creatures, and static items
//! without species or game branches:
//!
//! 1. **Enfold** the foreground mask and RGB field into global form invariants:
//!    bilateral symmetry, low-harmonic Fourier spine width, exact 2-D Euclidean
//!    distance field (medial ridges), and 5-role palette clustering.
//! 2. **Unfold `Mass`** along the Fourier-smoothed central spine, splitting at
//!    structural constrictions (neck/waist) while keeping unimodal shapes compact.
//! 3. **Unfold `Articulation`** from connected residual components (`M \ Mass`),
//!    attaching each branch to its nearest spine parent and assigning gait or
//!    attack motion purely from topology (ground-reaching vs upper lateral).
//! 4. **Unfold `Surface` / `Detail`** by greedy residual pursuit aligned with
//!    local 2-D orientation tensors until silhouette IoU meets the gate.
//! 5. **Unfold `Marker`** from compact high-contrast interior extrema (eyes,
//!    visors, glowing cores) proud on the front surface.
//!
//! Provenance is honest: the 2-D silhouette and colour roles are observed;
//! 3-D cylindrical depth and articulation phase are inferred.

use serde::{Deserialize, Serialize};

use crate::body::{
    BodyLayer, BodyPlan, BodyRole, CreatureSpec, HumanoidBuild, PlanSegment, humanoid_plan,
    orb_plan, project_plan,
};

/// Input foreground hologram (compatible with `rheo_track::holo::EntityHologram`).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HologramInput {
    pub grid_w: u32,
    pub grid_h: u32,
    pub aspect: f32,
    pub mask: Vec<f32>,
    pub rgb: Vec<[f32; 3]>,
    #[serde(default)]
    pub is_item: bool,
    /// Optional `Provenance::Inferred` normalized depth map (`[0, 1]`, higher = nearer),
    /// e.g. from `apple/DepthPro2`, Video Depth Anything, or COLMAP MVS.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth: Option<Vec<f32>>,
    /// Provenance label for `depth` (`"inferred"` — never upgraded to `"observed"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth_provenance: Option<String>,

}

/// Unfolding parameters.
#[derive(Clone, Copy, Debug)]
pub struct UnfoldOptions {
    pub target_iou: f32,
    pub max_segments: usize,
    pub creature_height_m: f32,
    pub item_height_m: f32,
}

impl Default for UnfoldOptions {
    fn default() -> Self {
        Self {
            target_iou: 0.86,
            max_segments: 34,
            creature_height_m: 1.85,
            item_height_m: 0.72,
        }
    }
}

/// Self-verified output of holographic unfolding.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UnfoldResult {
    pub spec: CreatureSpec,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sculpted_genome: Option<crate::sculpt::FormGenome>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holon_tree: Option<crate::holon_tree::HolonTree>,
    pub silhouette_iou: f32,
    #[serde(default)]
    pub edge_iou: f32,
    pub color_mae: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth_mae: Option<f32>,
    pub symmetry: f32,
    pub segments: usize,
    pub far_lod_segments: usize,
    pub provenance: String,
}

/// Which generative technique won the closed-loop solver comparison.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GeneratorStrategy {
    MedialUnfold,
    HumanoidParametric,
    OrbParametric,
    SculptedHolon,
    FractalHolon,
}

/// Measured score of one generative hypothesis against the observed hologram.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CandidateScore {
    pub strategy: GeneratorStrategy,
    pub silhouette_iou: f32,
    #[serde(default)]
    pub edge_iou: f32,
    pub color_mae: f32,
    pub score: f32,
    pub segments: usize,
}

/// Output of the closed-loop multi-strategy solver: winning `UnfoldResult`
/// plus every competing technique's measured score (honest loser record).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SolveResult {
    pub winner: GeneratorStrategy,
    pub score: f32,
    pub result: UnfoldResult,
    pub candidates: Vec<CandidateScore>,
}

fn match_score(iou: f32, edge_iou: f32, color_mae: f32) -> f32 {
    0.55 * iou + 0.15 * edge_iou + 0.30 * (1.0 - color_mae).clamp(0.0, 1.0)
}

/// The form's boundary: a cell whose mask differs from a neighbour's.
///
/// This was also marking strong interior colour changes, which made edge
/// agreement measure appearance as well as form: a correct outline scored low
/// because the palette inside it differed. Appearance is the colour term's job;
/// edge agreement must answer one question — does the boundary land where the
/// observation's boundary lands.
fn edge_mask(mask: &[bool], _rgb: &[[f32; 3]], w: usize, h: usize) -> Vec<bool> {
    let mut edges = vec![false; w * h];
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let m0 = mask[i];
            edges[i] = (x + 1 < w && mask[i + 1] != m0)
                || (x > 0 && mask[i - 1] != m0)
                || (y + 1 < h && mask[i + w] != m0)
                || (y > 0 && mask[i - w] != m0);
        }
    }
    edges
}

/// Outline agreement within one cell, in both directions.
///
/// Exact boundary-pixel IoU is intolerant by construction: a one-cell offset
/// moves a boundary off every predicted cell and scores near zero even when the
/// outlines coincide. This asks whether each predicted boundary cell lies within
/// one cell of an observed one and vice versa — alignment, not pixel identity.
fn edge_agreement(predicted: &[bool], target: &[bool], w: usize, h: usize) -> f32 {
    // Spatial agreement: correlate the distance-to-foreground fields. A dense
    // shuffled mask has almost no interior distance and cannot correlate with a
    // coherent silhouette, while an edge hit-rate rewarded exactly that noise
    // (measured: shuffled 0.655 vs correct 0.247).
    let da = distance_to_foreground(predicted, w, h);
    let db = distance_to_foreground(target, w, h);
    let (Some(da), Some(db)) = (da, db) else {
        return 0.0;
    };
    let n = (w * h) as f32;
    let ma = da.iter().sum::<f32>() / n;
    let mb = db.iter().sum::<f32>() / n;
    let (mut cov, mut va, mut vb) = (0.0f32, 0.0f32, 0.0f32);
    for i in 0..w * h {
        let x = da[i] - ma;
        let y = db[i] - mb;
        cov += x * y;
        va += x * x;
        vb += y * y;
    }
    if va < 1.0e-9 || vb < 1.0e-9 {
        return 0.0;
    }
    (cov / (va.sqrt() * vb.sqrt())).clamp(0.0, 1.0)
}

/// Distance from each cell to the nearest foreground cell, by a two-pass
/// 8-neighbour chamfer. `None` when the mask has no foreground.
fn distance_to_foreground(mask: &[bool], w: usize, h: usize) -> Option<Vec<f32>> {
    if !mask.iter().any(|&m| m) {
        return None;
    }
    let mut d = vec![f32::INFINITY; w * h];
    for i in 0..w * h {
        if mask[i] {
            d[i] = 0.0;
        }
    }
    let diag = std::f32::consts::SQRT_2;
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let mut v = d[i];
            if x > 0 { v = v.min(d[i - 1] + 1.0); }
            if y > 0 {
                v = v.min(d[i - w] + 1.0);
                if x > 0 { v = v.min(d[i - w - 1] + diag); }
                if x + 1 < w { v = v.min(d[i - w + 1] + diag); }
            }
            d[i] = v;
        }
    }
    for y in (0..h).rev() {
        for x in (0..w).rev() {
            let i = y * w + x;
            let mut v = d[i];
            if x + 1 < w { v = v.min(d[i + 1] + 1.0); }
            if y + 1 < h {
                v = v.min(d[i + w] + 1.0);
                if x + 1 < w { v = v.min(d[i + w + 1] + diag); }
                if x > 0 { v = v.min(d[i + w - 1] + diag); }
            }
            d[i] = v;
        }
    }
    Some(d)
}

/// Closed-loop procedural solver: proposes hypotheses across multiple
/// generative techniques (free-form medial unfolding, parametric humanoid
/// refinement via coordinate search, and parametric orb field), evaluates each
/// against the observed target silhouette and colour field, iteratively tunes
/// parameters when score strictly improves, and selects the verified winner.
pub fn solve_hologram(input: &HologramInput, options: UnfoldOptions) -> SolveResult {
    let w = input.grid_w as usize;
    let h = input.grid_h as usize;
    let raw_fg: Vec<bool> = input.mask.iter().map(|&v| v >= 0.40).collect();
    let symmetry = mask_symmetry(&raw_fg, w, h);
    let target: Vec<bool> = if symmetry >= 0.62 {
        (0..w * h)
            .map(|i| raw_fg[i] || raw_fg[(i / w) * w + (w - 1 - (i % w))])
            .collect()
    } else {
        raw_fg
    };
    let aspect = input.aspect.clamp(0.45, 3.2);
    let base_h = if input.is_item {
        options.item_height_m
    } else {
        options.creature_height_m
    };
    let max_w = if input.is_item { 0.80 } else { 1.05 };
    let world_w = (base_h / aspect).min(max_w);
    let world_h = (world_w * aspect).min(base_h);
    let sx = world_w / w as f32;
    let sy = world_h / h as f32;
    let edt = metric_edt(&target, w, h, sx, sy);
    let _ = edge_mask(&target, &input.rgb, w, h);
    let palette = extract_palette(&target, &edt, &input.rgb, w, h, sx.min(sy));

    let eval_spec = |spec: &CreatureSpec| -> (f32, f32, f32, f32, usize) {
        let proj = project_plan(&spec.plan, [0.0; 3], 0.0, 0.0, 0.0, 0.0, 0.0, spec, 0.0);
        let far = project_plan(&spec.plan, [0.0; 3], 0.0, 0.0, 0.0, 0.0, 0.0, spec, 10.0);
        let (pm, pr) = rasterize_projected_capsules(&proj, w, h, world_w, world_h);
        let iou = bool_iou(&pm, &target);
        let eiou = edge_agreement(&pm, &target, w, h);
        let mae = masked_color_mae(&pm, &pr, &target, &input.rgb);
        (iou, eiou, mae, match_score(iou, eiou, mae), far.len())
    };

    // Strategy 1: Free-form holographic medial unfolding.
    let medial = unfold_hologram(input, options);
    let medial_score = match_score(medial.silhouette_iou, medial.edge_iou, medial.color_mae);
    let mut best_strategy = GeneratorStrategy::MedialUnfold;
    let mut best_score = medial_score;
    let mut best_result = medial.clone();
    let mut candidates = vec![CandidateScore {
        strategy: GeneratorStrategy::MedialUnfold,
        silhouette_iou: medial.silhouette_iou,
        edge_iou: medial.edge_iou,
        color_mae: medial.color_mae,
        score: medial_score,
        segments: medial.segments,
    }];

    if !input.is_item {
        // Strategy 2: Parametric humanoid solver with coordinate-descent tuning.
        let mut best_build = HumanoidBuild::default();
        best_build.height = world_h;
        let mut best_h_eval = (0.0f32, 0.0f32, 1.0f32, -1.0f32, 0usize);
        for mut seed in [
            HumanoidBuild::default(),
            HumanoidBuild::guard(),
            HumanoidBuild::imp(),
            HumanoidBuild::brute(),
        ] {
            seed.height = world_h;
            let spec = CreatureSpec {
                skin: palette.skin,
                dark: palette.dark,
                bone: palette.bone,
                armor: palette.armor,
                eye: palette.eye,
                eye_emission: palette.eye_emission,
                scale: 1.0,
                plan: humanoid_plan(seed),
                holon_tree: None,
            };
            let ev = eval_spec(&spec);
            if ev.3 > best_h_eval.3 {
                best_h_eval = ev;
                best_build = seed;
            }
        }
        // Coordinate refinement: propose perturbations to bulk, shoulder, hip,
        // head, and armor; keep every suggestion that strictly improves score.
        let deltas: [(usize, f32); 10] = [
            (0, 0.14),
            (0, -0.14),
            (1, 0.05),
            (1, -0.05),
            (2, 0.03),
            (2, -0.03),
            (3, 0.025),
            (3, -0.025),
            (4, 0.40),
            (4, -0.40),
        ];
        for _round in 0..2 {
            let mut improved = false;
            for (param, step) in deltas {
                let mut trial = best_build;
                match param {
                    0 => trial.bulk = (trial.bulk + step).clamp(0.55, 1.65),
                    1 => trial.shoulder = (trial.shoulder + step).clamp(0.14, 0.42),
                    2 => trial.hip = (trial.hip + step).clamp(0.06, 0.22),
                    3 => trial.head = (trial.head + step).clamp(0.08, 0.22),
                    _ => trial.armor = (trial.armor + step).clamp(0.0, 1.0),
                }
                let spec = CreatureSpec {
                    skin: palette.skin,
                    dark: palette.dark,
                    bone: palette.bone,
                    armor: palette.armor,
                    eye: palette.eye,
                    eye_emission: palette.eye_emission,
                    scale: 1.0,
                    plan: humanoid_plan(trial),
                    holon_tree: None,
                };
                let ev = eval_spec(&spec);
                if ev.3 > best_h_eval.3 + 1.0e-4 {
                    best_h_eval = ev;
                    best_build = trial;
                    improved = true;
                }
            }
            if !improved {
                break;
            }
        }
        let hum_spec = CreatureSpec {
            skin: palette.skin,
            dark: palette.dark,
            bone: palette.bone,
            armor: palette.armor,
            eye: palette.eye,
            eye_emission: palette.eye_emission,
            scale: 1.0,
            plan: humanoid_plan(best_build),
            holon_tree: None,
        };
        let hum_res = UnfoldResult {
            segments: hum_spec.plan.segments.len(),
            far_lod_segments: best_h_eval.4,
            spec: hum_spec,
            sculpted_genome: None,
            holon_tree: None,
            silhouette_iou: best_h_eval.0,
            edge_iou: best_h_eval.1,
            color_mae: best_h_eval.2,
            depth_mae: None,
            symmetry,
            provenance: "inferred".into(),
        };
        candidates.push(CandidateScore {
            strategy: GeneratorStrategy::HumanoidParametric,
            silhouette_iou: hum_res.silhouette_iou,
            edge_iou: hum_res.edge_iou,
            color_mae: hum_res.color_mae,
            score: best_h_eval.3,
            segments: hum_res.segments,
        });
        if best_h_eval.3 > best_score {
            best_score = best_h_eval.3;
            best_strategy = GeneratorStrategy::HumanoidParametric;
            best_result = hum_res;
        }

        // Strategy 3: Parametric orb field solver (for round / floating forms).
        let orb_scale = (world_w / 1.05).clamp(0.5, 1.4);
        let orb_spec = CreatureSpec {
            skin: palette.skin,
            dark: palette.dark,
            bone: palette.bone,
            armor: palette.armor,
            eye: palette.eye,
            eye_emission: palette.eye_emission,
            scale: orb_scale,
            plan: orb_plan(),
            holon_tree: None,
        };
        let orb_ev = eval_spec(&orb_spec);
        let orb_res = UnfoldResult {
            segments: orb_spec.plan.segments.len(),
            far_lod_segments: orb_ev.4,
            spec: orb_spec,
            sculpted_genome: None,
            holon_tree: None,
            silhouette_iou: orb_ev.0,
            edge_iou: orb_ev.1,
            color_mae: orb_ev.2,
            depth_mae: None,
            symmetry,
            provenance: "inferred".into(),
        };
        candidates.push(CandidateScore {
            strategy: GeneratorStrategy::OrbParametric,
            silhouette_iou: orb_res.silhouette_iou,
            edge_iou: orb_res.edge_iou,
            color_mae: orb_res.color_mae,
            score: orb_ev.3,
            segments: orb_res.segments,
        });
        if orb_ev.3 > best_score {
            best_score = orb_ev.3;
            best_strategy = GeneratorStrategy::OrbParametric;
            best_result = orb_res;
        }

        // Strategy 4: Coarse-to-fine Sculpted Holon Field (`sculpt::FormGenome`)
        // evaluated via direct orthographic sphere tracing and refined across
        // all morphological & style parameters before Surface Nets meshing.
        let mut best_genome = crate::sculpt::FormGenome::from_build_and_spec(
            HumanoidBuild::guard(),
            &CreatureSpec {
                skin: palette.skin,
                dark: palette.dark,
                bone: palette.bone,
                armor: palette.armor,
                eye: palette.eye,
                eye_emission: palette.eye_emission,
                scale: 1.0,
                plan: BodyPlan::default(),
                holon_tree: None,
            },
        );
        let eval_genome_stride = |g: &crate::sculpt::FormGenome, stride: usize| -> (f32, f32, f32, f32) {
            let (pm, pr) = crate::sculpt::project_holon_field_orthographic_strided(
                g, w, h, world_w, world_h, stride,
            );
            let iou = bool_iou(&pm, &target);
            let eiou = edge_agreement(&pm, &target, w, h);
            let mae = masked_color_mae(&pm, &pr, &target, &input.rgb);
            (iou, eiou, mae, match_score(iou, eiou, mae))
        };
        let mut best_s_eval = (0.0f32, 0.0f32, 1.0f32, -1.0f32);
        let mut best_s_build = HumanoidBuild::guard();
        for build_seed in [
            HumanoidBuild::guard(),
            HumanoidBuild::brute(),
            HumanoidBuild::imp(),
        ] {
            for weapon in [
                crate::sculpt::WeaponForm::None,
                crate::sculpt::WeaponForm::Rifle,
                crate::sculpt::WeaponForm::HeavySaw,
            ] {
                let mut g = crate::sculpt::FormGenome::from_build_and_spec(
                    build_seed,
                    &CreatureSpec {
                        skin: palette.skin,
                        dark: palette.dark,
                        bone: palette.bone,
                        armor: palette.armor,
                        eye: palette.eye,
                        eye_emission: palette.eye_emission,
                        scale: 1.0,
                        plan: BodyPlan::default(),
                        holon_tree: None,
                    },
                );
                g.height = world_h;
                g.weapon = weapon;
                let ev = eval_genome_stride(&g, 2);
                if ev.3 > best_s_eval.3 {
                    best_s_eval = ev;
                    best_genome = g;
                    best_s_build = build_seed;
                }
            }
        }
        // Multi-scale shrinking-step coordinate search over all morphological & style axes.
        let base_steps: &[(usize, f32)] = &[
            // Scale 0: core mass & posture
            (0, 0.16), // bulk
            (1, 0.05), // shoulder
            (2, 0.14), // hunch
            // Scale 1-2: style shells, headgear, facial carving, horns/spines
            (3, 0.40), // clothing
            (4, 0.40), // armor
            (5, 0.40), // headgear
            (6, 0.40), // jaw_snarl
            (7, 0.40), // horns
            (8, 0.40), // spines
        ];
        for &scale in &[1.0f32, 0.45f32] {
            for &(axis, step) in base_steps {
                for sign in [1.0f32, -1.0f32] {
                    let mut trial = best_genome;
                    let d = step * scale * sign;
                    match axis {
                        0 => trial.bulk = (trial.bulk + d).clamp(0.70, 1.45),
                        1 => trial.shoulder = (trial.shoulder + d).clamp(0.16, 0.38),
                        2 => trial.hunch = (trial.hunch + d).clamp(0.0, 0.45),
                        3 => trial.clothing = (trial.clothing + d).clamp(0.0, 1.0),
                        4 => trial.armor = (trial.armor + d).clamp(0.0, 1.0),
                        5 => trial.headgear = (trial.headgear + d).clamp(0.0, 1.0),
                        6 => trial.jaw_snarl = (trial.jaw_snarl + d).clamp(0.0, 1.0),
                        7 => trial.horns = (trial.horns + d).clamp(0.0, 1.0),
                        _ => trial.spines = (trial.spines + d).clamp(0.0, 1.0),
                    }
                    let ev = eval_genome_stride(&trial, 2);
                    if ev.3 > best_s_eval.3 + 1.0e-4 {
                        best_s_eval = ev;
                        best_genome = trial;
                    }
                }
            }
        }
        best_s_eval = eval_genome_stride(&best_genome, 1);
        best_s_build.height = best_genome.height;
        best_s_build.bulk = best_genome.bulk;
        best_s_build.shoulder = best_genome.shoulder;
        best_s_build.hunch = best_genome.hunch;
        best_s_build.clothing = best_genome.clothing;
        best_s_build.armor = best_genome.armor;
        best_s_build.headgear = best_genome.headgear;
        best_s_build.jaw = best_genome.jaw_snarl;
        best_s_build.horn = best_genome.horns;
        best_s_build.spikes = best_genome.spines;
        let sc_spec = CreatureSpec {
            skin: best_genome.skin,
            dark: best_genome.dark,
            bone: best_genome.bone,
            armor: best_genome.cloth,
            eye: best_genome.eye,
            eye_emission: best_genome.eye_emission,
            scale: 1.0,
            plan: humanoid_plan(best_s_build),
            holon_tree: Some(crate::holon_tree::HolonTree::from_form_genome(&best_genome)),
        };
        let tri_count = crate::sculpt::SculptedBody::from_genome_res(best_genome, 18, 28, 16)
            .triangle_count();
        let sc_res = UnfoldResult {
            segments: tri_count,
            far_lod_segments: sc_spec.plan.segments.len(),
            spec: sc_spec,
            sculpted_genome: Some(best_genome),
            holon_tree: Some(crate::holon_tree::HolonTree::from_form_genome(&best_genome)),
            silhouette_iou: best_s_eval.0,
            edge_iou: best_s_eval.1,
            color_mae: best_s_eval.2,
            depth_mae: None,
            symmetry,
            provenance: "inferred".into(),
        };
        candidates.push(CandidateScore {
            strategy: GeneratorStrategy::SculptedHolon,
            silhouette_iou: sc_res.silhouette_iou,
            edge_iou: sc_res.edge_iou,
            color_mae: sc_res.color_mae,
            score: best_s_eval.3,
            segments: sc_res.segments,
        });
        if best_s_eval.3 > best_score {
            best_score = best_s_eval.3;
            best_strategy = GeneratorStrategy::SculptedHolon;
            best_result = sc_res;
        }
    }

    // Strategy 5: Unified recursive FractalHolon (`HolonTree` Split/Bind in PGA).
    let valid_depth = input
        .depth
        .as_deref()
        .filter(|d| d.len() == w * h);
    let fractal_tree = crate::holon_tree::HolonTree::unfold_from_hologram_with_depth(
        &target,
        &input.rgb,
        valid_depth,
        &edt,
        w,
        h,
        world_w,
        world_h,
        symmetry >= 0.62,
    );
    let (fm, fr, fd) = fractal_tree.project_orthographic_depth_strided(w, h, world_w, world_h, 1);
    let f_iou = bool_iou(&fm, &target);
    let f_eiou = edge_agreement(&fm, &target, w, h);
    let f_mae = masked_color_mae(&fm, &fr, &target, &input.rgb);
    let f_dmae = valid_depth.map(|td| masked_depth_mae(&fm, &fd, &target, td));
    let f_score = match f_dmae {
        Some(dm) => 0.85 * match_score(f_iou, f_eiou, f_mae) + 0.15 * (1.0 - dm).clamp(0.0, 1.0),
        None => match_score(f_iou, f_eiou, f_mae),
    };
    let f_nodes = fractal_tree.node_count();
    let mut f_spec = medial.spec.clone();
    f_spec.holon_tree = Some(fractal_tree.clone());
    let f_res = UnfoldResult {
        spec: f_spec,
        sculpted_genome: None,
        holon_tree: Some(fractal_tree),
        silhouette_iou: f_iou,
        edge_iou: f_eiou,
        color_mae: f_mae,
        depth_mae: f_dmae,
        symmetry,
        segments: f_nodes,
        far_lod_segments: f_nodes,
        provenance: "inferred".into(),
    };
    candidates.push(CandidateScore {
        strategy: GeneratorStrategy::FractalHolon,
        silhouette_iou: f_iou,
        edge_iou: f_eiou,
        color_mae: f_mae,
        score: f_score,
        segments: f_nodes,
    });
    if f_score > best_score {
        best_score = f_score;
        best_strategy = GeneratorStrategy::FractalHolon;
        best_result = f_res;
    }

    SolveResult {
        winner: best_strategy,
        score: best_score,
        result: best_result,
        candidates,
    }
}

/// Extract a `HologramInput` directly from an RGB crop by segmenting against
/// its outer border ring. Useful for reference stills and unit tests.
pub fn hologram_from_rgb_crop(image: &image::RgbImage, grid: u32, is_item: bool) -> HologramInput {
    let w = image.width() as usize;
    let h = image.height() as usize;
    let raw = image.as_raw();
    let mut ring = Vec::new();
    for y in 0..h {
        for x in 0..w {
            if x >= 2 && x + 2 < w && y >= 2 && y + 2 < h {
                continue;
            }
            let p = (y * w + x) * 3;
            ring.push([raw[p] as f32, raw[p + 1] as f32, raw[p + 2] as f32]);
        }
    }
    let rn = ring.len().max(1);
    // Robust background: per-channel median of the border ring, so an object
    // that touches one edge cannot drag the estimate.
    let mut bg = [0.0f32; 3];
    let mut var = 0.0f32;
    for c in 0..3 {
        let mut chan: Vec<f32> = ring.iter().map(|p| p[c]).collect();
        chan.sort_by(f32::total_cmp);
        bg[c] = chan[chan.len() / 2];
    }
    for p in &ring {
        var += (p[0] - bg[0]).powi(2) + (p[1] - bg[1]).powi(2) + (p[2] - bg[2]).powi(2);
    }
    var /= rn as f32;
    let thresh = (var.sqrt() * 2.0).clamp(20.0, 90.0);

    let dist = |x: usize, y: usize| -> f32 {
        let p = (y * w + x) * 3;
        ((raw[p] as f32 - bg[0]).powi(2)
            + (raw[p + 1] as f32 - bg[1]).powi(2)
            + (raw[p + 2] as f32 - bg[2]).powi(2))
        .sqrt()
    };
    // Background is the smooth region the border can grow into: passable when a
    // step stays locally similar (handles gradient floors/skies) and the pixel
    // is not a strong outlier from the border median (handles textured walls).
    let local = (thresh * 0.30).clamp(8.0, 26.0);
    let mut outside = vec![false; w * h];
    let mut stack: Vec<usize> = Vec::new();
    macro_rules! push {
        ($x:expr, $y:expr) => {{
            let (x, y): (usize, usize) = ($x, $y);
            let i = y * w + x;
            if !outside[i] && dist(x, y) <= thresh {
                outside[i] = true;
                stack.push(i);
            }
        }};
    }
    for x in 0..w {
        push!(x, 0);
        push!(x, h - 1);
    }
    for y in 0..h {
        push!(0, y);
        push!(w - 1, y);
    }
    let mut grew = true;
    while grew {
        grew = false;
        while let Some(i) = stack.pop() {
            grew = true;
            let x = i % w;
            let y = i / w;
            let p = i * 3;
            let here = [raw[p] as f32, raw[p + 1] as f32, raw[p + 2] as f32];
            let neighbours = [
                (x > 0).then(|| (x - 1, y)),
                (x + 1 < w).then(|| (x + 1, y)),
                (y > 0).then(|| (x, y - 1)),
                (y + 1 < h).then(|| (x, y + 1)),
            ];
            for n in neighbours.into_iter().flatten() {
                let j = n.1 * w + n.0;
                if outside[j] || dist(n.0, n.1) > thresh {
                    continue;
                }
                let q = j * 3;
                let step = ((raw[q] as f32 - here[0]).powi(2)
                    + (raw[q + 1] as f32 - here[1]).powi(2)
                    + (raw[q + 2] as f32 - here[2]).powi(2))
                .sqrt();
                if step <= local {
                    outside[j] = true;
                    stack.push(j);
                }
            }
        }
    }
    let fg: Vec<bool> = outside.iter().map(|&o| !o).collect();
    // If the border grew over the whole crop (dark object on a dark wall), fall
    // back to a luminance-contrast test about the border median. This keeps a
    // silhouette claim honest instead of marking the entire crop as the body.
    let fg = if fg.iter().all(|&v| !v) || fg.iter().all(|&v| v) {
        let luma = |p: usize| -> f32 {
            0.2126 * raw[p] as f32 + 0.7152 * raw[p + 1] as f32 + 0.0722 * raw[p + 2] as f32
        };
        let mut ring_luma: Vec<f32> = Vec::with_capacity(ring.len());
        for y in 0..h {
            for x in 0..w {
                if x >= 2 && x + 2 < w && y >= 2 && y + 2 < h {
                    continue;
                }
                ring_luma.push(luma((y * w + x) * 3));
            }
        }
        ring_luma.sort_by(f32::total_cmp);
        let mid = ring_luma.get(ring_luma.len() / 2).copied().unwrap_or(0.0);
        (0..w * h)
            .map(|i| (luma(i * 3) - mid).abs() > 18.0)
            .collect()
    } else {
        fg
    };
    // Keep the foreground component closest to the center of the crop (avoids
    // selecting a lit doorway or sky background that touches multiple edges).
    let comps = components_2d(&fg, w, h);
    let touches_edge = |pixels: &[usize]| -> f32 {
        let hits = pixels
            .iter()
            .filter(|&&idx| {
                let x = idx % w;
                let y = idx / w;
                x == 0 || x + 1 == w || y == 0 || y + 1 == h
            })
            .count() as f32;
        hits / pixels.len().max(1) as f32
    };
    let best = comps.into_iter().filter(|c| c.len() >= 16).max_by(|a, b| {
        let score = |pixels: &[usize]| -> f32 {
            let mut sx = 0.0f32;
            let mut sy = 0.0f32;
            for &idx in pixels {
                sx += (idx % w) as f32;
                sy += (idx / w) as f32;
            }
            let n = pixels.len() as f32;
            let dx = (sx / n - w as f32 * 0.5) / w.max(1) as f32;
            let dy = (sy / n - h as f32 * 0.5) / h.max(1) as f32;
            let center_weight = (1.0 - dx.hypot(dy)).max(0.1);
            let edge_penalty = 1.0 - touches_edge(pixels).min(0.8);
            n.sqrt() * center_weight * edge_penalty
        };
        score(a).total_cmp(&score(b))
    });
    let mut clean = vec![false; w * h];
    let mut x0 = w;
    let mut y0 = h;
    let mut x1 = 0usize;
    let mut y1 = 0usize;
    if let Some(pixels) = best {
        for idx in pixels {
            clean[idx] = true;
            let x = idx % w;
            let y = idx / w;
            x0 = x0.min(x);
            x1 = x1.max(x + 1);
            y0 = y0.min(y);
            y1 = y1.max(y + 1);
        }
    } else {
        x0 = 0;
        y0 = 0;
        x1 = w;
        y1 = h;
        clean.fill(true);
    }
    let bw = (x1 - x0).max(1);
    let bh = (y1 - y0).max(1);
    let g = grid as usize;
    let mut mask = vec![0.0f32; g * g];
    let mut rgb = vec![[0.0f32; 3]; g * g];
    for gy in 0..g {
        let sy = (y0 as f32 + (gy as f32 + 0.5) / g as f32 * bh as f32) as usize;
        let sy = sy.min(y1 - 1);
        for gx in 0..g {
            let sx = (x0 as f32 + (gx as f32 + 0.5) / g as f32 * bw as f32) as usize;
            let sx = sx.min(x1 - 1);
            let dst = gy * g + gx;
            mask[dst] = if clean[sy * w + sx] { 1.0 } else { 0.0 };
            let p = (sy * w + sx) * 3;
            rgb[dst] = [
                raw[p] as f32 / 255.0,
                raw[p + 1] as f32 / 255.0,
                raw[p + 2] as f32 / 255.0,
            ];
        }
    }
    HologramInput {
        grid_w: grid,
        grid_h: grid,
        aspect: bh as f32 / bw as f32,
        mask,
        rgb,
        is_item,
        depth: None,
        depth_provenance: None,
    }
}

/// Load a generic 16-bit or 8-bit grayscale depth sidecar PNG (e.g. from
/// `apple/DepthPro2`, Video Depth Anything, or COLMAP MVS) resampled onto
/// `(grid_w, grid_h)` and normalized to `[0, 1]` (`Provenance::Inferred`).
pub fn load_depth_sidecar_png(
    path: &std::path::Path,
    grid_w: u32,
    grid_h: u32,
) -> Result<Vec<f32>, String> {
    let img = image::open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?
        .to_luma16();
    let (sw, sh) = (img.width().max(1), img.height().max(1));
    let (gw, gh) = (grid_w as usize, grid_h as usize);
    let mut raw = vec![0.0f32; gw * gh];
    let mut lo = f32::INFINITY;
    let mut hi = f32::NEG_INFINITY;
    for y in 0..gh {
        let sy = ((y as f32 + 0.5) / gh as f32 * sh as f32).min(sh as f32 - 1.0) as u32;
        for x in 0..gw {
            let sx = ((x as f32 + 0.5) / gw as f32 * sw as f32).min(sw as f32 - 1.0) as u32;
            let v = img.get_pixel(sx, sy)[0] as f32 / 65535.0;
            raw[y * gw + x] = v;
            lo = lo.min(v);
            hi = hi.max(v);
        }
    }
    let span = (hi - lo).max(1.0e-5);
    for v in &mut raw {
        *v = ((*v - lo) / span).clamp(0.0, 1.0);
    }
    Ok(raw)
}

/// Unfold an observed hologram into a procedural `CreatureSpec` + verified IoU.
pub fn unfold_hologram(input: &HologramInput, options: UnfoldOptions) -> UnfoldResult {
    let w = input.grid_w as usize;
    let h = input.grid_h as usize;
    assert_eq!(input.mask.len(), w * h);
    assert_eq!(input.rgb.len(), w * h);

    // 1. Binarize observed consensus mask and compute bilateral symmetry.
    let raw_fg: Vec<bool> = input.mask.iter().map(|&v| v >= 0.40).collect();
    let symmetry = mask_symmetry(&raw_fg, w, h);
    let symmetric = symmetry >= 0.62;
    let target: Vec<bool> = if symmetric {
        (0..w * h)
            .map(|i| {
                let x = i % w;
                let y = i / w;
                raw_fg[i] || raw_fg[y * w + (w - 1 - x)]
            })
            .collect()
    } else {
        raw_fg.clone()
    };

    let world_h = if input.is_item {
        options.item_height_m
    } else {
        options.creature_height_m
    };
    let aspect = input.aspect.clamp(0.45, 3.2);
    // Keep wide/round entities physically proportioned in 3-D rooms instead
    // of letting an aspect ~ 1.0 silhouette inflate into a 1.85 m-wide wall.
    let max_w = if input.is_item { 0.80 } else { 1.05 };
    let world_w = (world_h / aspect).min(max_w);
    let world_h = (world_w * aspect).min(world_h);
    let sx = world_w / w as f32;
    let sy = world_h / h as f32;
    let px_to_world = |gx: f32, gy: f32| -> [f32; 2] {
        let u = (gx + 0.5) / w as f32 - 0.5;
        let v = 1.0 - (gy + 0.5) / h as f32;
        [u * world_w, v * world_h]
    };

    // 2. Exact 2-D metric Euclidean distance transform: inscribed radius in
    //    world metres at every pixel, free of aspect-ratio distortion.
    let edt = metric_edt(&target, w, h, sx, sy);

    // 3. Automatic 5-role palette extraction from interior foreground pixels.
    let palette = extract_palette(&target, &edt, &input.rgb, w, h, sx.min(sy));

    let mut segments: Vec<PlanSegment> = Vec::new();
    let mut covered = vec![false; w * h];
    let budget = if input.is_item {
        options.max_segments.min(16)
    } else {
        options.max_segments
    };

    // 4. Layer 1 — Mass: Fourier-smoothed central spine, split at constrictions.
    unfold_mass_spine(
        &target,
        &edt,
        &input.rgb,
        &palette,
        w,
        h,
        world_w,
        world_h,
        sx,
        sy,
        &px_to_world,
        &mut segments,
        &mut covered,
    );
    let mass_count = segments.len();

    // 5. Layer 2 — Articulation: branching limbs from residual components.
    if !input.is_item && mass_count > 0 {
        unfold_articulation_branches(
            &target,
            &edt,
            &input.rgb,
            &palette,
            w,
            h,
            world_w,
            world_h,
            sx,
            sy,
            symmetric,
            mass_count,
            budget,
            &px_to_world,
            &mut segments,
            &mut covered,
        );
    }

    // 6. Layer 3 — Surface / Detail: greedy residual capsule pursuit aligned
    //    with local 2-D orientation tensors until silhouette IoU meets gate.
    //    Each candidate is evaluated against the full silhouette `edt` so it
    //    never overflows the outer boundary, and accepted only if IoU improves.
    let min_cell = sx.min(sy);
    let mut guard_iters = 0usize;
    let surface_budget = budget;
    while segments.len() + 2 <= surface_budget && guard_iters < 40 {
        guard_iters += 1;
        let current_iou = bool_iou(&covered, &target);
        if current_iou >= options.target_iou {
            break;
        }
        let residual: Vec<bool> = target
            .iter()
            .zip(&covered)
            .map(|(&t, &c)| t && !c)
            .collect();
        let res_edt = metric_edt(&residual, w, h, sx, sy);
        let Some((best_idx, res_r)) = res_edt
            .iter()
            .enumerate()
            .filter(|(i, _)| !symmetric || (*i % w) * 2 >= w.saturating_sub(2))
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map(|(i, &r)| (i, r))
        else {
            break;
        };
        if res_r < min_cell * 0.55 {
            break;
        }
        let px = (best_idx % w) as f32;
        let py = (best_idx / w) as f32;
        // Full-silhouette inscribed radius at this point bounds the capsule so
        // it fills the uncovered pocket without spilling outside `target`.
        let radius = edt[best_idx].min(res_r * 1.35).max(min_cell * 0.75);
        let win_px = (radius / min_cell * 2.5).clamp(3.0, 14.0);
        let (dir_x, dir_y, half_len_px) = local_orientation(&residual, w, h, px, py, win_px);
        let ax = (px - dir_x * half_len_px).clamp(0.0, (w - 1) as f32);
        let ay = (py - dir_y * half_len_px).clamp(0.0, (h - 1) as f32);
        let bx = (px + dir_x * half_len_px).clamp(0.0, (w - 1) as f32);
        let by = (py + dir_y * half_len_px).clamp(0.0, (h - 1) as f32);
        let wa = px_to_world(ax, ay);
        let wb = px_to_world(bx, by);
        let layer = if radius >= min_cell * 2.2 {
            BodyLayer::Surface
        } else {
            BodyLayer::Detail
        };
        let role = nearest_role(
            sample_capsule_rgb(
                &target,
                &input.rgb,
                w,
                h,
                ax,
                ay,
                bx,
                by,
                (radius / min_cell).max(1.5),
            ),
            &palette,
        );
        let mid = [0.5 * (wa[0] + wb[0]), 0.5 * (wa[1] + wb[1]), 0.0];
        let parent = nearest_segment(&segments, mid);
        let seg = PlanSegment {
            layer,
            role,
            a: [wa[0], wa[1], 0.0],
            b: [wb[0], wb[1], 0.0],
            radius,
            radius_b: radius,
            blend: (radius * 0.22).clamp(0.008, 0.032),
            relief: 0.0025,
            phase: [0.0; 3],
            attack: [0.0; 3],
            parent,
        ..PlanSegment::default()
            };

        let mut trial = covered.clone();
        rasterize_world_capsule(&mut trial, w, h, world_w, world_h, seg.a, seg.b, seg.radius, seg.radius_b);
        let mut mirror_seg = None;
        if symmetric && mid[0].abs() > world_w * 0.06 && segments.len() + 1 < budget {
            let mut m = seg.clone();
            m.a[0] = -m.a[0];
            m.b[0] = -m.b[0];
            let m_mid = [0.5 * (m.a[0] + m.b[0]), 0.5 * (m.a[1] + m.b[1]), 0.0];
            m.parent = nearest_segment(&segments, m_mid);
            rasterize_world_capsule(&mut trial, w, h, world_w, world_h, m.a, m.b, m.radius, m.radius_b);
            mirror_seg = Some(m);
        }
        if bool_iou(&trial, &target) <= current_iou + 1.0e-4 {
            // Try a smaller tight disk at the exact residual peak if the elongated
            // capsule overshot a corner.
            let tight_r = res_r.max(min_cell * 0.9);
            let tight = PlanSegment {
                a: [px_to_world(px, py)[0], px_to_world(px, py)[1], 0.0],
                b: [px_to_world(px, py)[0], px_to_world(px, py)[1], 0.0],
                radius: tight_r,
                radius_b: tight_r,
                ..seg
            };
            let mut trial2 = covered.clone();
            rasterize_world_capsule(
                &mut trial2,
                w,
                h,
                world_w,
                world_h,
                tight.a,
                tight.b,
                tight.radius,
                tight.radius_b,
            );
            let mut m2_opt = None;
            if symmetric && tight.a[0].abs() > world_w * 0.06 && segments.len() + 1 < budget {
                let mut m2 = tight.clone();
                m2.a[0] = -m2.a[0];
                m2.b[0] = -m2.b[0];
                m2.parent = nearest_segment(&segments, m2.a);
                rasterize_world_capsule(&mut trial2, w, h, world_w, world_h, m2.a, m2.b, m2.radius, m2.radius_b);
                m2_opt = Some(m2);
            }
            if bool_iou(&trial2, &target) > current_iou + 1.0e-4 {
                covered = trial2;
                segments.push(tight);
                if let Some(m2) = m2_opt {
                    segments.push(m2);
                }
            } else {
                break;
            }
        } else {
            covered = trial;
            segments.push(seg);
            if let Some(m) = mirror_seg {
                segments.push(m);
            }
        }
    }

    // 7. Layer 4 — Marker: compact salient high-contrast interior features
    //    (eyes, glowing cores, visors) placed proud on the front surface (+z).
    unfold_markers(
        &target,
        &edt,
        &input.rgb,
        &palette,
        w,
        h,
        world_w,
        min_cell,
        symmetric,
        budget + 2,
        &px_to_world,
        &mut segments,
    );

    let spec = CreatureSpec {
        skin: palette.skin,
        dark: palette.dark,
        bone: palette.bone,
        armor: palette.armor,
        eye: palette.eye,
        eye_emission: palette.eye_emission,
        scale: 1.0,
        plan: BodyPlan { segments },
        holon_tree: None,
    };

    // 8. Closed-loop verification against the observed mask & RGB field.
    let projected = project_plan(&spec.plan, [0.0; 3], 0.0, 0.0, 0.0, 0.0, 0.0, &spec, 0.0);
    let far_lod = project_plan(&spec.plan, [0.0; 3], 0.0, 0.0, 0.0, 0.0, 0.0, &spec, 10.0);
    let (proj_mask, proj_rgb) = rasterize_projected_capsules(&projected, w, h, world_w, world_h);
    let silhouette_iou = bool_iou(&proj_mask, &target);
    let target_edges = edge_mask(&target, &input.rgb, w, h);
    let proj_edges = edge_mask(&proj_mask, &proj_rgb, w, h);
    let edge_iou = bool_iou(&proj_edges, &target_edges);
    let color_mae = masked_color_mae(&proj_mask, &proj_rgb, &target, &input.rgb);

    UnfoldResult {
        segments: spec.plan.segments.len(),
        far_lod_segments: far_lod.len(),
        spec,
        sculpted_genome: None,
        holon_tree: None,
        silhouette_iou,
        edge_iou,
        color_mae,
        depth_mae: None,
        symmetry,
        provenance: "inferred".into(),
    }
}

struct RolePalette {
    skin: [f32; 3],
    dark: [f32; 3],
    bone: [f32; 3],
    armor: [f32; 3],
    eye: [f32; 3],
    eye_emission: f32,
}

fn extract_palette(
    mask: &[bool],
    edt: &[f32],
    rgb: &[[f32; 3]],
    w: usize,
    h: usize,
    min_cell: f32,
) -> RolePalette {
    let mut interior: Vec<([f32; 3], f32, f32)> = Vec::new();
    for i in 0..w * h {
        if !mask[i] {
            continue;
        }
        let c = rgb[i];
        let luma = 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
        let max_c = c[0].max(c[1]).max(c[2]);
        let min_c = c[0].min(c[1]).min(c[2]);
        let chroma = max_c - min_c;
        // Prefer interior pixels (edt > 1.2 cells) so edge background bleed does not skew skin.
        if edt[i] >= min_cell * 1.2 {
            interior.push((c, luma, chroma));
        }
    }
    if interior.is_empty() {
        for i in 0..w * h {
            if mask[i] {
                let c = rgb[i];
                let luma = 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
                let chroma = c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2]);
                interior.push((c, luma, chroma));
            }
        }
    }
    if interior.is_empty() {
        return RolePalette {
            skin: [0.45, 0.28, 0.18],
            dark: [0.15, 0.10, 0.08],
            bone: [0.75, 0.70, 0.58],
            armor: [0.22, 0.24, 0.28],
            eye: [1.0, 0.45, 0.10],
            eye_emission: 2.0,
        };
    }
    // Sort by luma to separate dark, mid (skin), and bright (bone).
    interior.sort_by(|a, b| a.1.total_cmp(&b.1));
    let n = interior.len();
    let mean_slice = |slice: &[([f32; 3], f32, f32)]| -> [f32; 3] {
        if slice.is_empty() {
            return [0.3, 0.3, 0.3];
        }
        let k = slice.len() as f32;
        slice.iter().fold([0.0; 3], |acc, (c, _, _)| {
            [acc[0] + c[0] / k, acc[1] + c[1] / k, acc[2] + c[2] / k]
        })
    };
    let dark = mean_slice(&interior[..(n / 5).max(1)]);
    let skin = mean_slice(&interior[(n / 4)..((n * 3) / 4).max((n / 4) + 1).min(n)]);
    let bone = mean_slice(&interior[((n * 4) / 5).min(n - 1)..]);

    // Secondary cluster farthest from both skin and dark becomes `armor`.
    let mut scored_armor: Vec<([f32; 3], f32)> = interior
        .iter()
        .map(|&(c, _, _)| {
            let ds = color_dist(c, skin);
            let dd = color_dist(c, dark);
            (c, ds.min(dd))
        })
        .collect();
    scored_armor.sort_by(|a, b| b.1.total_cmp(&a.1));
    let armor_k = (n / 8).max(1);
    let armor = scored_armor[..armor_k]
        .iter()
        .fold([0.0; 3], |acc, (c, _)| {
            [
                acc[0] + c[0] / armor_k as f32,
                acc[1] + c[1] / armor_k as f32,
                acc[2] + c[2] / armor_k as f32,
            ]
        });

    // Eye/marker colour: highest luma + chroma contrast in the upper 70%.
    let mut best_eye = bone;
    let mut best_eye_score = 0.0f32;
    let mean_luma = interior.iter().map(|x| x.1).sum::<f32>() / n as f32;
    for y in 0..((h * 7) / 10).max(1) {
        for x in 0..w {
            let i = y * w + x;
            if !mask[i] {
                continue;
            }
            let c = rgb[i];
            let luma = 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
            let chroma = c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2]);
            let score = (luma - mean_luma).max(0.0) + chroma * 0.8 + color_dist(c, skin) * 0.5;
            if score > best_eye_score {
                best_eye_score = score;
                best_eye = c;
            }
        }
    }
    // A glow is a measured excess, not a role. An eye no brighter than the face
    // around it is a surface like any other and emits nothing; one that is
    // brighter emits in proportion to how much brighter it is. A threshold on a
    // composite score made a guard's eyes blaze like a furnace.
    let luma = |c: [f32; 3]| 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
    let excess = luma(best_eye) / luma(skin).max(1.0e-3) - 1.0;
    let eye_emission = 2.6 * excess.clamp(0.0, 1.0);

    RolePalette {
        skin,
        dark,
        bone,
        armor,
        eye: best_eye,
        eye_emission,
    }
}

#[allow(clippy::too_many_arguments)]
fn unfold_mass_spine(
    mask: &[bool],
    edt: &[f32],
    rgb: &[[f32; 3]],
    palette: &RolePalette,
    w: usize,
    h: usize,
    world_w: f32,
    world_h: f32,
    sx: f32,
    sy: f32,
    px_to_world: &impl Fn(f32, f32) -> [f32; 2],
    segments: &mut Vec<PlanSegment>,
    covered: &mut [bool],
) {
    let min_cell = sx.min(sy);
    // Sample central spine rows where the central band is occupied (stops above
    // a split leg gap so legs unfold cleanly in the Articulation layer).
    let mut spine_rows: Vec<(usize, f32, f32)> = Vec::new();
    let mid_x = w / 2;
    let mut max_r = 0.0f32;
    for y in 0..h {
        let mut best_r = 0.0f32;
        let lo = mid_x.saturating_sub(w / 6);
        let hi = (mid_x + w / 6 + 1).min(w);
        for x in lo..hi {
            best_r = best_r.max(edt[y * w + x]);
        }
        max_r = max_r.max(best_r);
        if best_r >= min_cell * 1.1 {
            // Average all pixels tied at the ridge maximum so flat caps stay
            // centred on the medial axis instead of drifting to `lo`.
            let mut sum_x = 0.0f32;
            let mut cnt = 0.0f32;
            for x in lo..hi {
                if edt[y * w + x] >= best_r - 1.0e-4 {
                    sum_x += x as f32;
                    cnt += 1.0;
                }
            }
            spine_rows.push((y, sum_x / cnt.max(1.0), best_r));
        }
    }
    if spine_rows.is_empty() {
        return;
    }

    // Keep the largest contiguous vertical run of spine rows.
    let mut best_run: Vec<(usize, f32, f32)> = Vec::new();
    let mut current: Vec<(usize, f32, f32)> = Vec::new();
    for item in spine_rows {
        if let Some(last) = current.last()
            && item.0 > last.0 + 2
        {
            if current.len() > best_run.len() {
                best_run = std::mem::take(&mut current);
            } else {
                current.clear();
            }
        }
        current.push(item);
    }
    if current.len() > best_run.len() {
        best_run = current;
    }
    if best_run.len() < 2 {
        return;
    }

    // Low-harmonic Fourier (DCT) smoothing of the spine radius profile to find
    // true anatomical constrictions (neck, waist) while ignoring pixel jaggedness.
    let radii: Vec<f32> = best_run.iter().map(|s| s.2).collect();
    let smooth = dct_lowpass(&radii, 4);

    // Split indices at local minima that dip noticeably below their neighbors.
    let mut cuts = vec![0usize];
    for i in 2..smooth.len().saturating_sub(2) {
        if smooth[i] <= smooth[i - 1]
            && smooth[i] < smooth[i + 1]
            && smooth[i] < max_r * 0.72
            && i - *cuts.last().unwrap() >= 4
        {
            cuts.push(i);
        }
    }
    cuts.push(best_run.len() - 1);

    // Emit spine segments from bottom (larger y) upward so pelvis is index 0
    // and head is at the top of the parent chain.
    let mut intervals: Vec<(usize, usize)> = cuts.windows(2).map(|p| (p[0], p[1])).collect();
    intervals.reverse();

    let mut parent: Option<usize> = None;
    for &(top_i, bot_i) in &intervals {
        let slice = &best_run[top_i..=bot_i];
        let peak_r = slice.iter().map(|s| s.2).fold(0.0f32, f32::max);
        if peak_r < min_cell {
            continue;
        }
        // A round core (height <= 2.35 * peak_r) unfolds as a single spherical
        // capsule centered on the mass rather than a tall narrow pill.
        let y_bot = slice.last().unwrap().0 as f32;
        let y_top = slice.first().unwrap().0 as f32;
        let x_bot = slice.last().unwrap().1;
        let x_top = slice.first().unwrap().1;
        let wa_raw = px_to_world(x_bot, y_bot);
        let wb_raw = px_to_world(x_top, y_top);
        let span_m = (wb_raw[1] - wa_raw[1]).max(0.0);
        let (wa, wb, radius) = if intervals.len() == 1 && span_m <= peak_r * 2.35 {
            let mid_x_w = 0.5 * (wa_raw[0] + wb_raw[0]);
            let mid_y_w = 0.5 * (wa_raw[1] + wb_raw[1]);
            let r = (peak_r * 1.04).max(0.015);
            let half_axis = ((span_m * 0.5) - r).max(0.0);
            (
                [mid_x_w, mid_y_w - half_axis],
                [mid_x_w, mid_y_w + half_axis],
                r,
            )
        } else {
            let inset_m = (peak_r * 0.90).min(span_m * 0.48);
            (
                [wa_raw[0], wa_raw[1] + inset_m],
                [wb_raw[0], wb_raw[1] - inset_m],
                peak_r.max(0.015),
            )
        };
        let role = nearest_role(
            sample_capsule_rgb(
                mask,
                rgb,
                w,
                h,
                x_bot,
                y_bot,
                x_top,
                y_top,
                (radius / min_cell).max(1.5),
            ),
            palette,
        );
        let seg = PlanSegment {
            layer: BodyLayer::Mass,
            role,
            a: [wa[0], wa[1], 0.0],
            b: [wb[0], wb[1], 0.0],
            radius,
            radius_b: radius,
            blend: (radius * 0.25).clamp(0.015, 0.055),
            relief: 0.003,
            phase: [0.0; 3],
            attack: [0.0; 3],
            parent,
        ..PlanSegment::default()
            };
        rasterize_world_capsule(covered, w, h, world_w, world_h, seg.a, seg.b, seg.radius, seg.radius_b);
        segments.push(seg);
        parent = Some(segments.len() - 1);
    }
}

#[allow(clippy::too_many_arguments)]
fn unfold_articulation_branches(
    target: &[bool],
    edt: &[f32],
    rgb: &[[f32; 3]],
    palette: &RolePalette,
    w: usize,
    h: usize,
    world_w: f32,
    world_h: f32,
    sx: f32,
    sy: f32,
    symmetric: bool,
    mass_count: usize,
    budget: usize,
    px_to_world: &impl Fn(f32, f32) -> [f32; 2],
    segments: &mut Vec<PlanSegment>,
    covered: &mut [bool],
) {
    let min_cell = sx.min(sy);
    let fg_area = target.iter().filter(|&&v| v).count().max(1);
    let min_branch = (fg_area / 55).max(8);
    let residual: Vec<bool> = target
        .iter()
        .zip(covered.iter())
        .map(|(&t, &c)| t && !c)
        .collect();
    let mut comps = components_2d(&residual, w, h);
    comps.sort_by_key(|c| std::cmp::Reverse(c.len()));

    for comp in comps {
        if comp.len() < min_branch || segments.len() + 4 > budget {
            continue;
        }
        let cx = comp.iter().map(|&i| (i % w) as f32).sum::<f32>() / comp.len() as f32;
        if symmetric && cx < (w as f32 * 0.5) - 1.0 {
            continue;
        }
        // Find pixel in component closest to any Mass segment (attachment joint).
        let mut attach_px = comp[0];
        let mut attach_dist = f32::INFINITY;
        let mut attach_parent = 0usize;
        for &idx in &comp {
            let wp = px_to_world((idx % w) as f32, (idx / w) as f32);
            for (mi, seg) in segments[..mass_count].iter().enumerate() {
                let d = point_seg_dist2d(wp, [seg.a[0], seg.a[1]], [seg.b[0], seg.b[1]]);
                if d < attach_dist {
                    attach_dist = d;
                    attach_px = idx;
                    attach_parent = mi;
                }
            }
        }
        let ax_raw = (attach_px % w) as f32;
        let ay_raw = (attach_px / w) as f32;
        let tip_px = *comp
            .iter()
            .max_by(|&&a, &&b| {
                let da = ((a % w) as f32 - ax_raw).hypot((a / w) as f32 - ay_raw);
                let db = ((b % w) as f32 - ax_raw).hypot((b / w) as f32 - ay_raw);
                da.total_cmp(&db)
            })
            .unwrap();
        let tx_raw = (tip_px % w) as f32;
        let ty_raw = (tip_px / w) as f32;
        // Metric radius: 85th percentile of inscribed radius inside branch.
        let mut rs: Vec<f32> = comp.iter().map(|&i| edt[i]).collect();
        rs.sort_by(f32::total_cmp);
        let branch_r =
            rs[((rs.len() as f32 * 0.85) as usize).min(rs.len() - 1)].max(min_cell * 1.1);
        // Medial centering: average pixels within one radius of the proximal
        // and distal extremes so limb capsules follow the bone centerline
        // instead of running diagonally from inner corner to outer corner.
        let medial_near = |qx: f32, qy: f32| -> [f32; 2] {
            let qw = px_to_world(qx, qy);
            let mut sx_m = 0.0f32;
            let mut sy_m = 0.0f32;
            let mut sn = 0.0f32;
            let band = (branch_r * 2.2).max(min_cell * 2.5);
            for &idx in &comp {
                let wp = px_to_world((idx % w) as f32, (idx / w) as f32);
                if (wp[0] - qw[0]).hypot(wp[1] - qw[1]) <= band {
                    sx_m += wp[0];
                    sy_m += wp[1];
                    sn += 1.0;
                }
            }
            if sn > 0.0 { [sx_m / sn, sy_m / sn] } else { qw }
        };
        let att_w = medial_near(ax_raw, ay_raw);
        let tip_in = medial_near(tx_raw, ty_raw);
        let tip_w = px_to_world(tx_raw, ty_raw);
        let len_m = (tip_in[0] - att_w[0]).hypot(tip_in[1] - att_w[1]);
        if len_m < min_cell * 1.5 {
            continue;
        }
        let ax = ax_raw;
        let ay = ay_raw;
        let tx = tx_raw;
        let ty = ty_raw;

        let side = if tip_w[0] >= 0.0 { 1.0f32 } else { -1.0 };
        let is_leg = tip_w[1] < world_h * 0.30;
        let is_arm = !is_leg && att_w[1] > world_h * 0.38 && tip_w[0].abs() > world_w * 0.16;
        let (phase_p, phase_d, attack_p, attack_d) = if is_leg {
            (
                [0.0, 0.0, side],
                [0.0, 0.0, side * 0.35],
                [0.0; 3],
                [0.0; 3],
            )
        } else if is_arm {
            (
                [0.0, 0.0, -side],
                [0.0, 0.0, side * 0.35],
                [0.0, 0.35, 0.0],
                [0.0, 0.90, 0.0],
            )
        } else {
            ([0.0; 3], [0.0; 3], [0.0; 3], [0.0; 3])
        };

        let emit_branch = |mirror: bool, segments: &mut Vec<PlanSegment>, covered: &mut [bool]| {
            let sign = if mirror { -1.0f32 } else { 1.0 };
            let p_phase = [phase_p[0], phase_p[1], phase_p[2] * sign];
            let d_phase = [phase_d[0], phase_d[1], phase_d[2] * sign];
            let a_w = [att_w[0] * sign, att_w[1], 0.0];
            let t_w = [tip_in[0] * sign, tip_in[1], 0.0];
            let role = nearest_role(
                sample_capsule_rgb(
                    target,
                    rgb,
                    w,
                    h,
                    ax,
                    ay,
                    tx,
                    ty,
                    (branch_r / min_cell).max(1.5),
                ),
                palette,
            );
            if len_m > branch_r * 2.4 && segments.len() + 2 <= budget {
                let mut mx = 0.0f32;
                let mut my = 0.0f32;
                let mut mn = 0.0f32;
                for &idx in &comp {
                    let wp = px_to_world((idx % w) as f32, (idx / w) as f32);
                    let d = (wp[0] - att_w[0]).hypot(wp[1] - att_w[1]);
                    if (d - 0.5 * len_m).abs() <= (0.2 * len_m).max(min_cell * 2.0) {
                        mx += wp[0];
                        my += wp[1];
                        mn += 1.0;
                    }
                }
                let mid_w = if mn > 0.0 {
                    [mx / mn, my / mn]
                } else {
                    [0.5 * (att_w[0] + tip_in[0]), 0.5 * (att_w[1] + tip_in[1])]
                };
                let m_w = [mid_w[0] * sign, mid_w[1], 0.0];
                let prox = PlanSegment {
                    layer: BodyLayer::Articulation,
                    role,
                    a: a_w,
                    b: m_w,
                    radius: branch_r,
                    radius_b: (branch_r * 0.88).max(min_cell),
                    blend: (branch_r * 0.35).clamp(0.015, 0.045),
                    relief: 0.003,
                    phase: p_phase,
                    attack: attack_p,
                    parent: Some(attach_parent),
                
                    ..PlanSegment::default()
                };
                rasterize_world_capsule(
                    covered,
                    w,
                    h,
                    world_w,
                    world_h,
                    prox.a,
                    prox.b,
                    prox.radius,
                    prox.radius_b,
                );
                segments.push(prox);
                let prox_idx = segments.len() - 1;
                let dist = PlanSegment {
                    layer: BodyLayer::Articulation,
                    role,
                    a: m_w,
                    b: t_w,
                    radius: (branch_r * 0.88).max(min_cell),
                    radius_b: (branch_r * 0.72).max(min_cell),
                    blend: (branch_r * 0.30).clamp(0.012, 0.038),
                    relief: 0.003,
                    phase: d_phase,
                    attack: attack_d,
                    parent: Some(prox_idx),
                
                    ..PlanSegment::default()
                };
                rasterize_world_capsule(
                    covered,
                    w,
                    h,
                    world_w,
                    world_h,
                    dist.a,
                    dist.b,
                    dist.radius,
                    dist.radius_b,
                );
                segments.push(dist);
            } else if segments.len() < budget {
                let seg = PlanSegment {
                    layer: BodyLayer::Articulation,
                    role,
                    a: a_w,
                    b: t_w,
                    radius: branch_r,
                    radius_b: (branch_r * 0.80).max(min_cell),
                    blend: (branch_r * 0.30).clamp(0.012, 0.040),
                    relief: 0.003,
                    phase: p_phase,
                    attack: attack_p,
                    parent: Some(attach_parent),
                
                    ..PlanSegment::default()
                };
                rasterize_world_capsule(covered, w, h, world_w, world_h, seg.a, seg.b, seg.radius, seg.radius_b);
                segments.push(seg);
            }
        };

        emit_branch(false, segments, covered);
        if symmetric && tip_w[0].abs() > world_w * 0.08 {
            emit_branch(true, segments, covered);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn unfold_markers(
    target: &[bool],
    edt: &[f32],
    rgb: &[[f32; 3]],
    palette: &RolePalette,
    w: usize,
    h: usize,
    world_w: f32,
    min_cell: f32,
    symmetric: bool,
    budget: usize,
    px_to_world: &impl Fn(f32, f32) -> [f32; 2],
    segments: &mut Vec<PlanSegment>,
) {
    if segments.is_empty() || segments.len() >= budget {
        return;
    }
    if color_dist(palette.eye, palette.skin) < 0.18 {
        return;
    }
    let y_limit = ((h * 65) / 100).max(1);
    let mut marker_mask = vec![false; w * h];
    for y in 0..y_limit {
        for x in 0..w {
            let i = y * w + x;
            if !target[i] || edt[i] < min_cell * 0.6 {
                continue;
            }
            let c = rgb[i];
            if color_dist(c, palette.eye) < 0.28 && color_dist(c, palette.skin) > 0.20 {
                marker_mask[i] = true;
            }
        }
    }
    let mut comps = components_2d(&marker_mask, w, h);
    comps.sort_by_key(|c| std::cmp::Reverse(c.len()));
    let mut placed = 0usize;
    for comp in comps {
        if placed >= 2 || segments.len() >= budget {
            break;
        }
        if comp.len() < 2 || comp.len() > (w * h) / 25 {
            continue;
        }
        let cx = comp.iter().map(|&i| (i % w) as f32).sum::<f32>() / comp.len() as f32;
        let cy = comp.iter().map(|&i| (i / w) as f32).sum::<f32>() / comp.len() as f32;
        if symmetric && cx < (w as f32 * 0.5) - 1.5 {
            continue;
        }
        let wp = px_to_world(cx, cy);
        let r_px = ((comp.len() as f32) / std::f32::consts::PI)
            .sqrt()
            .clamp(1.0, 4.5);
        let radius = (r_px * min_cell).clamp(0.016, 0.085);
        let parent = nearest_segment(segments, [wp[0], wp[1], 0.0]);
        let z_front = parent.map(|p| segments[p].radius * 0.92).unwrap_or(0.10);
        let marker = PlanSegment {
            layer: BodyLayer::Marker,
            role: BodyRole::Eye,
            a: [wp[0], wp[1], z_front],
            b: [wp[0], wp[1] + radius * 0.25, z_front + radius * 0.25],
            radius,
            radius_b: radius,
            blend: 0.005,
            relief: 0.0,
            phase: [0.0; 3],
            attack: [0.0; 3],
            parent,
        ..PlanSegment::default()
            };
        segments.push(marker.clone());
        placed += 1;
        if symmetric && wp[0].abs() > world_w * 0.05 && segments.len() < budget {
            let mut mirror = marker;
            mirror.a[0] = -mirror.a[0];
            mirror.b[0] = -mirror.b[0];
            mirror.parent = nearest_segment(
                &segments[..segments.len() - 1],
                [mirror.a[0], mirror.a[1], 0.0],
            );
            segments.push(mirror);
            placed += 1;
        }
    }
}

/// Low-harmonic Discrete Cosine Transform smoothing (coarse holographic envelope).
fn dct_lowpass(values: &[f32], harmonics: usize) -> Vec<f32> {
    let n = values.len();
    if n <= 2 {
        return values.to_vec();
    }
    let k_max = harmonics.min(n);
    let mut coeffs = vec![0.0f32; k_max];
    for (k, slot) in coeffs.iter_mut().enumerate() {
        let mut sum = 0.0f32;
        for (i, &v) in values.iter().enumerate() {
            let angle = std::f32::consts::PI * (i as f32 + 0.5) * k as f32 / n as f32;
            sum += v * angle.cos();
        }
        let scale = if k == 0 {
            1.0 / n as f32
        } else {
            2.0 / n as f32
        };
        *slot = sum * scale;
    }
    let mut out = vec![0.0f32; n];
    for (i, slot) in out.iter_mut().enumerate() {
        let mut sum = 0.0f32;
        for (k, &c) in coeffs.iter().enumerate() {
            let angle = std::f32::consts::PI * (i as f32 + 0.5) * k as f32 / n as f32;
            sum += c * angle.cos();
        }
        *slot = sum.max(0.0);
    }
    out
}

/// Exact O(W*H) 2-D metric Euclidean Distance Transform via separable
/// parabolic lower envelope. Returns inscribed radius in world metres.
fn metric_edt(fg: &[bool], w: usize, h: usize, sx: f32, sy: f32) -> Vec<f32> {
    const INF: f32 = 1.0e12;
    let mut f = vec![0.0f32; w * h];
    for i in 0..w * h {
        f[i] = if fg[i] { INF } else { 0.0 };
    }
    let mut col_in = vec![0.0f32; h];
    let mut col_out = vec![0.0f32; h];
    for x in 0..w {
        for y in 0..h {
            col_in[y] = f[y * w + x];
        }
        edt_1d_scaled(&col_in, sy, &mut col_out);
        for y in 0..h {
            f[y * w + x] = col_out[y];
        }
    }
    let mut row_out = vec![0.0f32; w];
    let half_cell = 0.45 * sx.min(sy);
    for y in 0..h {
        let row = &f[y * w..(y + 1) * w];
        edt_1d_scaled(row, sx, &mut row_out);
        for x in 0..w {
            let idx = y * w + x;
            // Pixel-center EDT measures to the first background pixel center;
            // subtracting half a cell yields the true boundary-inscribed radius.
            f[idx] = if fg[idx] {
                (row_out[x].sqrt() - half_cell).max(0.25 * sx.min(sy))
            } else {
                0.0
            };
        }
    }
    f
}

fn edt_1d_scaled(f: &[f32], step: f32, out: &mut [f32]) {
    let n = f.len();
    if n == 0 {
        return;
    }
    let step2 = (step * step).max(1.0e-12);
    let mut v = vec![0usize; n];
    let mut z = vec![0.0f32; n + 1];
    let mut k = 0usize;
    v[0] = 0;
    z[0] = f32::NEG_INFINITY;
    z[1] = f32::INFINITY;
    for q in 1..n {
        loop {
            let vk = v[k];
            let s = ((f[q] / step2 + (q * q) as f32) - (f[vk] / step2 + (vk * vk) as f32))
                / (2.0 * (q as f32 - vk as f32));
            if s <= z[k] {
                if k == 0 {
                    v[0] = q;
                    z[0] = f32::NEG_INFINITY;
                    z[1] = f32::INFINITY;
                    break;
                }
                k -= 1;
            } else {
                k += 1;
                v[k] = q;
                z[k] = s;
                z[k + 1] = f32::INFINITY;
                break;
            }
        }
    }
    let mut k = 0usize;
    for q in 0..n {
        while z[k + 1] < q as f32 {
            k += 1;
        }
        let dx = (q as f32 - v[k] as f32) * step;
        out[q] = dx * dx + f[v[k]];
    }
}

/// Local 2-D orientation tensor (Clifford Cℓ(2,0) symmetric second-moment
/// eigen-axis) for aligning a residual capsule along an uncovered ridge.
fn local_orientation(
    mask: &[bool],
    w: usize,
    h: usize,
    cx: f32,
    cy: f32,
    window: f32,
) -> (f32, f32, f32) {
    let rad = window.ceil() as i32;
    let x0 = (cx as i32 - rad).max(0) as usize;
    let x1 = (cx as i32 + rad + 1).min(w as i32) as usize;
    let y0 = (cy as i32 - rad).max(0) as usize;
    let y1 = (cy as i32 + rad + 1).min(h as i32) as usize;
    let mut mxx = 0.0f32;
    let mut myy = 0.0f32;
    let mut mxy = 0.0f32;
    let mut n = 0.0f32;
    for y in y0..y1 {
        for x in x0..x1 {
            if !mask[y * w + x] {
                continue;
            }
            let dx = x as f32 - cx;
            let dy = y as f32 - cy;
            if dx * dx + dy * dy <= window * window {
                mxx += dx * dx;
                myy += dy * dy;
                mxy += dx * dy;
                n += 1.0;
            }
        }
    }
    if n < 3.0 {
        return (0.0, 1.0, 0.0);
    }
    mxx /= n;
    myy /= n;
    mxy /= n;
    let theta = 0.5 * (2.0 * mxy).atan2(mxx - myy);
    let trace = mxx + myy;
    let det_term = ((mxx - myy).powi(2) + 4.0 * mxy * mxy).sqrt();
    let lambda1 = (0.5 * (trace + det_term)).max(0.0);
    let lambda2 = (0.5 * (trace - det_term)).max(0.0);
    let half_len = ((lambda1.sqrt() - lambda2.sqrt()).max(0.0) * 1.35).min(window * 0.75);
    (theta.cos(), theta.sin(), half_len)
}

fn components_2d(mask: &[bool], w: usize, h: usize) -> Vec<Vec<usize>> {
    let mut seen = vec![false; w * h];
    let mut out = Vec::new();
    for seed in 0..w * h {
        if !mask[seed] || seen[seed] {
            continue;
        }
        seen[seed] = true;
        let mut stack = vec![seed];
        let mut pixels = Vec::new();
        while let Some(idx) = stack.pop() {
            pixels.push(idx);
            let x = idx % w;
            let y = idx / w;
            if x > 0 && mask[idx - 1] && !seen[idx - 1] {
                seen[idx - 1] = true;
                stack.push(idx - 1);
            }
            if x + 1 < w && mask[idx + 1] && !seen[idx + 1] {
                seen[idx + 1] = true;
                stack.push(idx + 1);
            }
            if y > 0 && mask[idx - w] && !seen[idx - w] {
                seen[idx - w] = true;
                stack.push(idx - w);
            }
            if y + 1 < h && mask[idx + w] && !seen[idx + w] {
                seen[idx + w] = true;
                stack.push(idx + w);
            }
        }
        out.push(pixels);
    }
    out
}

fn nearest_segment(segments: &[PlanSegment], p: [f32; 3]) -> Option<usize> {
    segments
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| {
            let da = point_seg_dist2d([p[0], p[1]], [a.a[0], a.a[1]], [a.b[0], a.b[1]]);
            let db = point_seg_dist2d([p[0], p[1]], [b.a[0], b.a[1]], [b.b[0], b.b[1]]);
            da.total_cmp(&db)
        })
        .map(|(i, _)| i)
}

fn point_seg_dist_t2d(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> (f32, f32) {
    let ab = [b[0] - a[0], b[1] - a[1]];
    let ap = [p[0] - a[0], p[1] - a[1]];
    let len2 = ab[0] * ab[0] + ab[1] * ab[1];
    let t = if len2 > 1.0e-8 {
        ((ap[0] * ab[0] + ap[1] * ab[1]) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let cx = a[0] + ab[0] * t;
    let cy = a[1] + ab[1] * t;
    ((p[0] - cx).hypot(p[1] - cy), t)
}

fn point_seg_dist2d(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    point_seg_dist_t2d(p, a, b).0
}

#[allow(clippy::too_many_arguments)]
fn sample_capsule_rgb(
    mask: &[bool],
    rgb: &[[f32; 3]],
    w: usize,
    h: usize,
    ax: f32,
    ay: f32,
    bx: f32,
    by: f32,
    radius: f32,
) -> [f32; 3] {
    let mut sum = [0.0f32; 3];
    let mut count = 0.0f32;
    let x0 = (ax.min(bx) - radius).floor().max(0.0) as usize;
    let x1 = (ax.max(bx) + radius).ceil().min((w - 1) as f32) as usize;
    let y0 = (ay.min(by) - radius).floor().max(0.0) as usize;
    let y1 = (ay.max(by) + radius).ceil().min((h - 1) as f32) as usize;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let idx = y * w + x;
            if !mask[idx] {
                continue;
            }
            if point_seg_dist2d([x as f32, y as f32], [ax, ay], [bx, by]) <= radius {
                sum[0] += rgb[idx][0];
                sum[1] += rgb[idx][1];
                sum[2] += rgb[idx][2];
                count += 1.0;
            }
        }
    }
    if count > 0.0 {
        [sum[0] / count, sum[1] / count, sum[2] / count]
    } else {
        [0.4, 0.3, 0.2]
    }
}

fn nearest_role(c: [f32; 3], palette: &RolePalette) -> BodyRole {
    let candidates = [
        (BodyRole::Skin, color_dist(c, palette.skin)),
        (BodyRole::Dark, color_dist(c, palette.dark)),
        (BodyRole::Bone, color_dist(c, palette.bone)),
        (BodyRole::Armor, color_dist(c, palette.armor)),
    ];
    candidates
        .into_iter()
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(role, _)| role)
        .unwrap_or(BodyRole::Skin)
}

fn color_dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

#[allow(clippy::too_many_arguments)]
fn rasterize_world_capsule(
    covered: &mut [bool],
    w: usize,
    h: usize,
    world_w: f32,
    world_h: f32,
    a: [f32; 3],
    b: [f32; 3],
    radius: f32,
    radius_b: f32,
) {
    let rb = if radius_b > 0.0 { radius_b } else { radius };
    for y in 0..h {
        let wy = (1.0 - (y as f32 + 0.5) / h as f32) * world_h;
        for x in 0..w {
            let wx = ((x as f32 + 0.5) / w as f32 - 0.5) * world_w;
            let (dist, t) = point_seg_dist_t2d([wx, wy], [a[0], a[1]], [b[0], b[1]]);
            if dist <= radius + (rb - radius) * t {
                covered[y * w + x] = true;
            }
        }
    }
}

fn rasterize_projected_capsules(
    capsules: &[rheo_dzog_render::room::Capsule],
    w: usize,
    h: usize,
    world_w: f32,
    world_h: f32,
) -> (Vec<bool>, Vec<[f32; 3]>) {
    let mut mask = vec![false; w * h];
    let mut rgb = vec![[0.0f32; 3]; w * h];
    let mut depth = vec![f32::NEG_INFINITY; w * h];
    for cap in capsules {
        let color = cap.material.albedo;
        let cz = 0.5 * (cap.a[2] + cap.b[2]);
        for y in 0..h {
            let wy = (1.0 - (y as f32 + 0.5) / h as f32) * world_h;
            for x in 0..w {
                let wx = ((x as f32 + 0.5) / w as f32 - 0.5) * world_w;
                let (dist, t) =
                    point_seg_dist_t2d([wx, wy], [cap.a[0], cap.a[1]], [cap.b[0], cap.b[1]]);
                let rb = if cap.radius_b > 0.0 {
                    cap.radius_b
                } else {
                    cap.radius
                };
                let r = cap.radius + (rb - cap.radius) * t;
                if dist <= r {
                    let idx = y * w + x;
                    mask[idx] = true;
                    if cz >= depth[idx] {
                        depth[idx] = cz;
                        rgb[idx] = color;
                    }
                }
            }
        }
    }
    (mask, rgb)
}

fn mask_symmetry(mask: &[bool], w: usize, h: usize) -> f32 {
    let mut inter = 0u32;
    let mut union = 0u32;
    for y in 0..h {
        for x in 0..w {
            let a = mask[y * w + x];
            let b = mask[y * w + (w - 1 - x)];
            if a && b {
                inter += 1;
            }
            if a || b {
                union += 1;
            }
        }
    }
    if union == 0 {
        1.0
    } else {
        inter as f32 / union as f32
    }
}

fn bool_iou(a: &[bool], b: &[bool]) -> f32 {
    let mut inter = 0u32;
    let mut union = 0u32;
    for (&x, &y) in a.iter().zip(b) {
        if x && y {
            inter += 1;
        }
        if x || y {
            union += 1;
        }
    }
    if union == 0 {
        1.0
    } else {
        inter as f32 / union as f32
    }
}

fn masked_color_mae(
    proj_mask: &[bool],
    proj_rgb: &[[f32; 3]],
    target: &[bool],
    target_rgb: &[[f32; 3]],
) -> f32 {
    let mut err = 0.0f32;
    let mut count = 0.0f32;
    for i in 0..target.len() {
        if proj_mask[i] && target[i] {
            err += ((proj_rgb[i][0] - target_rgb[i][0]).abs()
                + (proj_rgb[i][1] - target_rgb[i][1]).abs()
                + (proj_rgb[i][2] - target_rgb[i][2]).abs())
                / 3.0;
            count += 1.0;
        }
    }
    if count > 0.0 { err / count } else { 1.0 }
}

/// Score a fitted spec against an observation. One scorer for the fit and for
/// any held-out check: a second copy of these rules is how a gate drifts.
///
/// Mirrors the solver exactly — same symmetrized target, same world extent
/// derivation, same projection (the `HolonTree` when the spec carries one,
/// capsules otherwise), same three metrics.
pub fn score_spec(
    input: &HologramInput,
    spec: &CreatureSpec,
    options: UnfoldOptions,
) -> (f32, f32, f32) {
    let (w, h) = (input.grid_w as usize, input.grid_h as usize);
    let raw: Vec<bool> = input.mask.iter().map(|&v| v >= 0.40).collect();
    let target: Vec<bool> = if mask_symmetry(&raw, w, h) >= 0.62 {
        (0..w * h)
            .map(|i| raw[i] || raw[(i / w) * w + (w - 1 - (i % w))])
            .collect()
    } else {
        raw
    };
    let aspect = input.aspect.clamp(0.45, 3.2);
    let base_h = if input.is_item { options.item_height_m } else { options.creature_height_m };
    let max_w = if input.is_item { 0.80 } else { 1.05 };
    let world_w = (base_h / aspect).min(max_w);
    let world_h = (world_w * aspect).min(base_h);
    let (mask, rgb) = match spec.holon_tree.as_ref() {
        Some(tree) => {
            let (mask, rgb, _) = tree.project_orthographic_depth_strided(w, h, world_w, world_h, 1);
            (mask, rgb)
        }
        None => {
            let proj = project_plan(&spec.plan, [0.0; 3], 0.0, 0.0, 0.0, 0.0, 0.0, spec, 0.0);
            rasterize_projected_capsules(&proj, w, h, world_w, world_h)
        }
    };
    let _edges = edge_mask(&mask, &rgb, w, h);
    (
        bool_iou(&mask, &target),
        edge_agreement(&mask, &target, w, h),
        masked_color_mae(&mask, &rgb, &target, &input.rgb),
    )
}

fn masked_depth_mae(
    proj_mask: &[bool],
    proj_depth: &[f32],
    target: &[bool],
    target_depth: &[f32],
) -> f32 {
    let mut err = 0.0f32;
    let mut count = 0.0f32;
    for i in 0..proj_mask.len() {
        if proj_mask[i] && target[i] {
            err += (proj_depth[i] - target_depth[i]).abs();
            count += 1.0;
        }
    }
    if count > 0.0 { err / count } else { 1.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The held-out check must be the fit's own measurement. If these two ever
    /// disagree, a spec is being scored by a second set of rules.
    #[test]
    fn score_spec_reproduces_the_solver_measurement() {
        let input = synthetic_humanoid_hologram();
        let options = UnfoldOptions::default();
        let solved = solve_hologram(&input, options);
        let (iou, _, mae) = score_spec(&input, &solved.result.spec, options);
        assert!((iou - solved.result.silhouette_iou).abs() < 1.0e-3,
                "IoU {iou:.3} vs solver {:.3}", solved.result.silhouette_iou);
        assert!((mae - solved.result.color_mae).abs() < 1.0e-3,
                "MAE {mae:.3} vs solver {:.3}", solved.result.color_mae);
    }

    fn synthetic_humanoid_hologram() -> HologramInput {
        let g = 48usize;
        let mut mask = vec![0.0f32; g * g];
        let mut rgb = vec![[0.0f32; 3]; g * g];
        for y in 0..g {
            for x in 0..g {
                let dx = (x as f32 - 23.5).abs();
                let in_head = (2..12).contains(&y) && dx <= 5.0;
                let in_neck = (12..15).contains(&y) && dx <= 2.5;
                let in_torso = (15..30).contains(&y) && dx <= 9.0;
                let in_arms = (16..31).contains(&y) && (10.0..=15.0).contains(&dx);
                let in_legs = (30..46).contains(&y) && (2.5..=7.5).contains(&dx);
                let in_eyes = (6..8).contains(&y) && (1.5..=3.2).contains(&dx);
                if in_head || in_neck || in_torso || in_arms || in_legs {
                    let i = y * g + x;
                    mask[i] = 1.0;
                    rgb[i] = if in_eyes {
                        [1.0, 0.15, 0.05]
                    } else if in_torso && (20..26).contains(&y) {
                        [0.20, 0.22, 0.26]
                    } else {
                        [0.52, 0.28, 0.14]
                    };
                }
            }
        }
        HologramInput {
            grid_w: g as u32,
            grid_h: g as u32,
            aspect: 1.5,
            mask,
            rgb,
            is_item: false,
            depth: None,
            depth_provenance: None,
        }
    }

    fn synthetic_orb_hologram() -> HologramInput {
        let g = 48usize;
        let mut mask = vec![0.0f32; g * g];
        let mut rgb = vec![[0.0f32; 3]; g * g];
        for y in 0..g {
            for x in 0..g {
                let dx = x as f32 - 23.5;
                let dy = y as f32 - 23.5;
                let r = dx.hypot(dy);
                if r <= 19.0 {
                    let i = y * g + x;
                    mask[i] = 1.0;
                    let eye = dx.hypot(dy + 4.0) <= 3.5;
                    rgb[i] = if eye {
                        [1.0, 0.85, 0.15]
                    } else {
                        [0.72, 0.10, 0.08]
                    };
                }
            }
        }
        HologramInput {
            grid_w: g as u32,
            grid_h: g as u32,
            aspect: 1.0,
            mask,
            rgb,
            is_item: false,
            depth: None,
            depth_provenance: None,
        }
    }

    fn synthetic_barrel_item_hologram() -> HologramInput {
        let g = 48usize;
        let mut mask = vec![0.0f32; g * g];
        let mut rgb = vec![[0.0f32; 3]; g * g];
        for y in 6..44 {
            for x in 12..36 {
                let i = y * g + x;
                mask[i] = 1.0;
                rgb[i] = if y < 11 {
                    [0.15, 0.92, 0.18]
                } else {
                    [0.28, 0.30, 0.26]
                };
            }
        }
        HologramInput {
            grid_w: g as u32,
            grid_h: g as u32,
            aspect: 1.35,
            mask,
            rgb,
            is_item: true,
            depth: None,
            depth_provenance: None,
        }
    }

    #[test]
    fn humanoid_unfolds_with_high_iou_parent_links_and_gait() {
        let result = unfold_hologram(&synthetic_humanoid_hologram(), UnfoldOptions::default());
        assert!(
            result.silhouette_iou >= 0.80,
            "humanoid IoU too low: {:.3} ({} segs)",
            result.silhouette_iou,
            result.segments
        );
        assert!(result.color_mae < 0.25, "colour MAE {}", result.color_mae);
        assert!(
            result
                .spec
                .plan
                .segments
                .iter()
                .any(|s| s.layer == BodyLayer::Articulation && s.phase[2].abs() > 0.1),
            "humanoid legs/arms should receive automatic gait phase"
        );
        assert!(
            result
                .spec
                .plan
                .segments
                .iter()
                .any(|s| s.layer == BodyLayer::Marker),
            "salient red eyes should unfold as markers"
        );
        for (i, seg) in result.spec.plan.segments.iter().enumerate() {
            if let Some(p) = seg.parent {
                assert!(p < i, "parent {p} must precede child {i}");
            }
        }
    }

    #[test]
    fn orb_creature_unfolds_without_species_branch_and_high_iou() {
        let result = unfold_hologram(&synthetic_orb_hologram(), UnfoldOptions::default());
        assert!(
            result.silhouette_iou >= 0.85,
            "orb IoU too low: {:.3}",
            result.silhouette_iou
        );
        assert!(
            result.spec.skin[0] > result.spec.skin[1] * 2.0,
            "red skin {:?}",
            result.spec.skin
        );
        assert!(
            result
                .spec
                .plan
                .segments
                .iter()
                .any(|s| s.layer == BodyLayer::Marker),
            "yellow eye should unfold as marker"
        );
    }

    #[test]
    fn item_unfolds_compactly_with_zero_gait_and_glowing_top() {
        let result = unfold_hologram(&synthetic_barrel_item_hologram(), UnfoldOptions::default());
        assert!(
            result.silhouette_iou >= 0.80,
            "item IoU too low: {:.3}",
            result.silhouette_iou
        );
        assert!(
            result.segments <= 16,
            "items stay compact: {}",
            result.segments
        );
        assert!(
            result
                .spec
                .plan
                .segments
                .iter()
                .all(|s| s.phase == [0.0; 3]),
            "items must have zero gait phase"
        );
    }

    #[test]
    fn closed_loop_solver_competes_strategies_and_selects_best_match() {
        let solved_humanoid =
            solve_hologram(&synthetic_humanoid_hologram(), UnfoldOptions::default());
        assert_eq!(solved_humanoid.candidates.len(), 5);
        assert!(
            solved_humanoid.result.silhouette_iou >= 0.80,
            "humanoid solver IoU {:.3}",
            solved_humanoid.result.silhouette_iou
        );
        let best_candidate = solved_humanoid
            .candidates
            .iter()
            .map(|c| c.score)
            .fold(f32::NEG_INFINITY, f32::max);
        assert!((solved_humanoid.score - best_candidate).abs() < 1.0e-5);

        let solved_orb = solve_hologram(&synthetic_orb_hologram(), UnfoldOptions::default());
        assert!(
            solved_orb.result.silhouette_iou >= 0.85,
            "orb solver IoU {:.3}",
            solved_orb.result.silhouette_iou
        );
        assert_ne!(
            solved_orb.winner,
            GeneratorStrategy::HumanoidParametric,
            "orb target must not pick humanoid strategy"
        );
    }

    #[test]
    fn inferred_depth_guides_fractal_z_thickness_and_beats_shuffled_control() {
        let mut orb = synthetic_orb_hologram();
        let w = orb.grid_w as usize;
        let h = orb.grid_h as usize;
        // True hemispherical front depth (peak 0.90 at center, tapering to 0.50 at rim).
        let mut true_depth = vec![0.0f32; w * h];
        for y in 0..h {
            for x in 0..w {
                let r = (x as f32 - 23.5).hypot(y as f32 - 23.5);
                if r <= 19.0 {
                    let z = (1.0 - (r / 19.0).powi(2)).max(0.0).sqrt();
                    true_depth[y * w + x] = 0.50 + 0.38 * z;
                }
            }
        }
        orb.depth = Some(true_depth.clone());
        orb.depth_provenance = Some("inferred".into());

        let solved = solve_hologram(&orb, UnfoldOptions::default());
        assert_eq!(solved.result.provenance, "inferred");
        let fractal_cand = solved
            .candidates
            .iter()
            .find(|c| c.strategy == GeneratorStrategy::FractalHolon)
            .expect("FractalHolon candidate");
        assert!(fractal_cand.silhouette_iou >= 0.80, "IoU {:.3}", fractal_cand.silhouette_iou);

        // Compare true depth vs inverted/corrupted negative control.
        let mut bad_orb = orb.clone();
        bad_orb.depth = Some(true_depth.iter().map(|&v| 1.0 - v).collect());
        let bad_solved = solve_hologram(&bad_orb, UnfoldOptions::default());
        let bad_fractal = bad_solved
            .candidates
            .iter()
            .find(|c| c.strategy == GeneratorStrategy::FractalHolon)
            .expect("bad FractalHolon");
        assert!(
            fractal_cand.score > bad_fractal.score,
            "true depth {:.3} must beat inverted control {:.3}",
            fractal_cand.score,
            bad_fractal.score
        );
    }
}
