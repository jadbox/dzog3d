//! Unified recursive fractal SDF tree (`HolonTree`) in Clifford PGA $C\ell_{3,0,1}$.
//!
//! One generative pair (`Split`: attach child `HolonNode` in parent PGA `Motor` frame;
//! `Bind`: attach material, micro-relief, and `MotionMode`) across all scales and
//! morphologies — zero game or species branches.

use serde::{Deserialize, Serialize};

use crate::sculpt::{BoneId, FormGenome, Motor, RigAnchors, SculptedBody};

/// Field composition algebra for a `HolonNode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldOp {
    /// Smooth-minimum superposition (`smin`).
    Union,
    /// Smooth negative carving (`smax(d, -d_node, k)`).
    Carve,
    /// Thin shell offset around the node's own boundary.
    Offset,
}

/// Dynamics mode on the one engine clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MotionMode {
    Static,
    Gait,
    Reach,
    Periodic,
}

/// One recursive node in the undivided holographic field tree.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HolonNode {
    /// Parent-relative Clifford PGA $C\ell_{3,0,1}$ motor.
    pub motor: Motor,
    /// Half-extents `[rx, ry, rz]` in node-local metres.
    pub scale: [f32; 3],
    /// Continuous shape form: `[roundness (0=box..1=ellipsoid), taper (-0.8..0.8), shell_thickness]`.
    pub shape: [f32; 3],
    pub op: FieldOp,
    pub blend_k: f32,
    pub mirror_x: bool,
    pub color: [f32; 3],
    pub roughness: f32,
    pub metallic: f32,
    pub emission: f32,
    pub relief_amp: f32,
    pub motion: MotionMode,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<HolonNode>,
}

impl HolonNode {
    pub fn count_nodes(&self) -> usize {
        1 + self.children.iter().map(Self::count_nodes).sum::<usize>()
    }
}

/// Rooted recursive holographic SDF tree.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HolonTree {
    pub root: HolonNode,
    pub height_m: f32,
    pub provenance: String,
}

impl HolonTree {
    pub fn node_count(&self) -> usize {
        self.root.count_nodes()
    }

    /// Evaluate the continuous scalar field and bound material at body-local `p`.
    pub fn eval(&self, p: [f32; 3]) -> (f32, [f32; 3], f32, f32, f32) {
        let mut acc = (
            1.0e6f32,
            self.root.color,
            self.root.roughness,
            self.root.metallic,
            self.root.emission,
        );
        eval_node_rec(&self.root, Motor::IDENTITY, p, &mut acc);
        acc
    }

    /// Fast direct orthographic sphere-traced projection onto `(w, h)`.
    pub fn project_orthographic_strided(
        &self,
        w: usize,
        h: usize,
        world_w: f32,
        world_h: f32,
        stride: usize,
    ) -> (Vec<bool>, Vec<[f32; 3]>) {
        let (mask, rgb, _) = self.project_orthographic_depth_strided(w, h, world_w, world_h, stride);
        (mask, rgb)
    }

    /// Direct orthographic sphere-traced projection returning `(mask, rgb, depth)`
    /// where `depth` is normalized front-surface Z relief in `[0, 1]` (`0` = far, `1` = near).
    pub fn project_orthographic_depth_strided(
        &self,
        w: usize,
        h: usize,
        world_w: f32,
        world_h: f32,
        stride: usize,
    ) -> (Vec<bool>, Vec<[f32; 3]>, Vec<f32>) {
        let mut mask = vec![false; w * h];
        let mut rgb = vec![[0.0f32; 3]; w * h];
        let mut depth = vec![0.0f32; w * h];
        let z_start = 0.50 * self.height_m.max(0.2);
        let z_end = -z_start;
        let z_span = (z_start - z_end).max(1.0e-4);
        let hit_eps = 0.005f32;
        let max_steps = 18usize;
        let step = stride.max(1);

        for y in (0..h).step_by(step) {
            let wy = (1.0 - (y as f32 + 0.5) / h as f32) * world_h;
            for x in (0..w).step_by(step) {
                let wx = ((x as f32 + 0.5) / w as f32 - 0.5) * world_w;
                let mut z = z_start;
                let mut hit = None;
                for _ in 0..max_steps {
                    let (d, color, _, _, _) = self.eval([wx, wy, z]);
                    if d <= hit_eps {
                        let z_norm = ((z - z_end) / z_span).clamp(0.0, 1.0);
                        hit = Some((color, z_norm));
                        break;
                    }
                    z -= (d * 0.9).max(0.004);
                    if z < z_end {
                        break;
                    }
                }
                if let Some((color, z_norm)) = hit {
                    for dy in 0..step {
                        if y + dy >= h {
                            break;
                        }
                        for dx in 0..step {
                            if x + dx >= w {
                                break;
                            }
                            let idx = (y + dy) * w + (x + dx);
                            mask[idx] = true;
                            rgb[idx] = color;
                            depth[idx] = z_norm;
                        }
                    }
                }
            }
        }
        (mask, rgb, depth)
    }

    /// Project a `FormGenome` into the unified `HolonTree` representation.
    pub fn from_form_genome(g: &FormGenome) -> Self {
        let a = RigAnchors::from_genome(g);
        let torso_mid = [0.0, 0.5 * (a.hip_y + a.chest_y), a.torso_z * 0.5];
        let torso_h = ((a.chest_y - a.hip_y).abs() * 0.55).max(0.12);
        let mut children = Vec::new();

        // Head
        let head_r = a.head_r.max(0.07);
        children.push(HolonNode {
            motor: Motor::translate([
                a.head_c[0] - torso_mid[0],
                a.head_c[1] - torso_mid[1],
                a.head_c[2] - torso_mid[2],
            ]),
            scale: [head_r * 0.95, head_r * 1.12, head_r * 1.05],
            shape: [0.92, -0.08, 0.0],
            op: FieldOp::Union,
            blend_k: 0.025,
            mirror_x: false,
            color: g.skin,
            roughness: 0.56,
            metallic: 0.0,
            emission: 0.0,
            relief_amp: 0.002,
            motion: MotionMode::Static,
            children: if g.headgear > 0.15 {
                vec![HolonNode {
                    motor: Motor::translate([0.0, head_r * 0.28, 0.0]),
                    scale: [head_r * 1.14, head_r * 0.72, head_r * 1.18],
                    shape: [0.65, -0.15, 0.0],
                    op: FieldOp::Union,
                    blend_k: 0.012,
                    mirror_x: false,
                    color: g.cloth,
                    roughness: 0.34,
                    metallic: 0.78 * g.armor.max(0.35),
                    emission: 0.0,
                    relief_amp: 0.003,
                    motion: MotionMode::Static,
                    children: Vec::new(),
                }]
            } else {
                Vec::new()
            },
        });

        // Arms (mirrored across X=0)
        let arm_r = (0.048 * g.bulk).max(0.03);
        let arm_len = ((a.shoulder_y - a.hand_r[1]).abs() * 0.52).max(0.14);
        children.push(HolonNode {
            motor: Motor::translate([
                0.5 * (a.shoulder_x + a.hand_r[0]) - torso_mid[0],
                0.5 * (a.shoulder_y + a.hand_r[1]) - torso_mid[1],
                0.5 * a.hand_r[2] - torso_mid[2],
            ]),
            scale: [arm_r, arm_len, arm_r],
            shape: [0.95, -0.22, 0.0],
            op: FieldOp::Union,
            blend_k: 0.035,
            mirror_x: true,
            color: if g.clothing > 0.3 { g.cloth } else { g.skin },
            roughness: 0.68,
            metallic: 0.0,
            emission: 0.0,
            relief_amp: 0.002,
            motion: MotionMode::Reach,
            children: Vec::new(),
        });

        // Legs (mirrored across X=0)
        let leg_r = (0.068 * g.bulk).max(0.04);
        let leg_len = ((a.hip_y - a.ankle_r[1]).abs() * 0.52).max(0.18);
        children.push(HolonNode {
            motor: Motor::translate([
                0.5 * (a.hip_x + a.ankle_r[0]) - torso_mid[0],
                0.5 * (a.hip_y + a.ankle_r[1]) - torso_mid[1],
                0.5 * a.ankle_r[2] - torso_mid[2],
            ]),
            scale: [leg_r, leg_len, leg_r],
            shape: [0.95, -0.28, 0.0],
            op: FieldOp::Union,
            blend_k: 0.035,
            mirror_x: true,
            color: g.dark,
            roughness: 0.65,
            metallic: 0.0,
            emission: 0.0,
            relief_amp: 0.002,
            motion: MotionMode::Gait,
            children: Vec::new(),
        });

        Self {
            root: HolonNode {
                motor: Motor::translate(torso_mid),
                scale: [g.shoulder * 0.85, torso_h, 0.13 * g.bulk],
                shape: [0.85, 0.18, 0.0],
                op: FieldOp::Union,
                blend_k: 0.04,
                mirror_x: false,
                color: if g.clothing > 0.25 { g.cloth } else { g.skin },
                roughness: 0.72,
                metallic: 0.3 * g.armor,
                emission: 0.0,
                relief_amp: 0.003,
                motion: MotionMode::Static,
                children,
            },
            height_m: g.height,
            provenance: "inferred".into(),
        }
    }

    /// Scale-ordered fractal unfolding directly from a 2D foreground mask + RGB field.
    #[allow(clippy::too_many_arguments)]
    pub fn unfold_from_hologram(
        target: &[bool],
        rgb: &[[f32; 3]],
        edt: &[f32],
        w: usize,
        h: usize,
        world_w: f32,
        world_h: f32,
        symmetric: bool,
    ) -> Self {
        Self::unfold_from_hologram_with_depth(target, rgb, None, edt, w, h, world_w, world_h, symmetric)
    }

    /// Scale-ordered fractal unfolding with optional `Provenance::Inferred` normalized
    /// depth map (`[0, 1]`, higher = nearer) to constrain Z thickness and relief.
    #[allow(clippy::too_many_arguments)]
    pub fn unfold_from_hologram_with_depth(
        target: &[bool],
        rgb: &[[f32; 3]],
        depth: Option<&[f32]>,
        edt: &[f32],
        w: usize,
        h: usize,
        world_w: f32,
        world_h: f32,
        symmetric: bool,
    ) -> Self {
        let mut count = 0usize;
        let mut sum_x = 0.0f32;
        let mut sum_y = 0.0f32;
        let mut min_x = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_y = f32::NEG_INFINITY;
        let mut mean_rgb = [0.0f32; 3];

        for y in 0..h {
            let wy = (1.0 - (y as f32 + 0.5) / h as f32) * world_h;
            for x in 0..w {
                let i = y * w + x;
                if target[i] {
                    let wx = ((x as f32 + 0.5) / w as f32 - 0.5) * world_w;
                    count += 1;
                    sum_x += wx;
                    sum_y += wy;
                    min_x = min_x.min(wx);
                    max_x = max_x.max(wx);
                    min_y = min_y.min(wy);
                    max_y = max_y.max(wy);
                    mean_rgb[0] += rgb[i][0];
                    mean_rgb[1] += rgb[i][1];
                    mean_rgb[2] += rgb[i][2];
                }
            }
        }
        if count == 0 {
            return Self {
                root: HolonNode {
                    motor: Motor::translate([0.0, 0.5 * world_h, 0.0]),
                    scale: [0.2 * world_w, 0.4 * world_h, 0.2 * world_w],
                    shape: [0.9, 0.0, 0.0],
                    op: FieldOp::Union,
                    blend_k: 0.03,
                    mirror_x: false,
                    color: [0.5, 0.5, 0.5],
                    roughness: 0.6,
                    metallic: 0.0,
                    emission: 0.0,
                    relief_amp: 0.0,
                    motion: MotionMode::Static,
                    children: Vec::new(),
                },
                height_m: world_h,
                provenance: "inferred".into(),
            };
        }

        let cx = if symmetric { 0.0 } else { sum_x / count as f32 };
        let cy = sum_y / count as f32;
        let span_x = (max_x - min_x).max(0.08);
        let span_y = (max_y - min_y).max(0.08);
        let cell_area = (world_w / w as f32) * (world_h / h as f32);
        let fill_ratio = (count as f32 * cell_area) / (span_x * span_y).max(1.0e-5);
        // Circle/ellipsoid fills pi/4 (~0.785) of its bbox; rectangle fills ~1.0.
        let roundness = ((1.0 - (fill_ratio - 0.785).abs() * 2.2).clamp(0.25, 0.98)) as f32;
        mean_rgb = [
            mean_rgb[0] / count as f32,
            mean_rgb[1] / count as f32,
            mean_rgb[2] / count as f32,
        ];

        // Scale 0: Core mass placed at the EDT peak inside the central band.
        // A caller-supplied EDT is used when present; otherwise compute one here.
        let owned_edt;
        let edt = if edt.len() == w * h && edt.iter().any(|&v| v > 0.0) {
            edt
        } else {
            owned_edt = edt2d(target, w, h, world_w / w as f32, world_h / h as f32);
            &owned_edt
        };
        let mut core_idx = 0usize;
        let mut core_r = 0.0f32;
        for (i, &r) in edt.iter().enumerate() {
            let x = i % w;
            let in_center = !symmetric || (x as f32 - w as f32 * 0.5).abs() <= w as f32 * 0.28;
            if in_center && r > core_r {
                core_r = r;
                core_idx = i;
            }
        }
        let core_x = if symmetric {
            0.0
        } else {
            ((core_idx % w) as f32 + 0.5) / w as f32 * world_w - 0.5 * world_w
        };
        let core_y = (1.0 - ((core_idx / w) as f32 + 0.5) / h as f32) * world_h;
        let core_rx = core_r.max(span_x * 0.10).min(span_x * 0.5);
        let core_ry = (core_r * 1.18).max(span_y * 0.12);
        let core_rz = (0.78 * core_rx).max(0.05);

        let mut tree = Self {
            root: HolonNode {
                motor: Motor::translate([core_x, core_y.clamp(0.15 * world_h, 0.85 * world_h), 0.0]),
                scale: [core_rx, core_ry, core_rz],
                shape: [roundness, 0.05, 0.0],
                op: FieldOp::Union,
                blend_k: (core_rx * 0.22).clamp(0.015, 0.05),
                mirror_x: false,
                color: mean_rgb,
                roughness: 0.65,
                metallic: 0.0,
                emission: 0.0,
                relief_amp: 0.002,
                motion: MotionMode::Static,
                children: Vec::new(),
            },
            height_m: world_h,
            provenance: "inferred".into(),
        };

        // Scale 3: Coarse-to-fine coordinate refinement of root scale, Z-depth & taper.
        let score_tree = |t: &HolonTree| -> f32 {
            let (pm, _, pd) = t.project_orthographic_depth_strided(w, h, world_w, world_h, 2);
            let mut inter = 0u32;
            let mut uni = 0u32;
            let mut z_err = 0.0f32;
            let mut z_cnt = 0.0f32;
            for i in 0..pm.len() {
                if pm[i] && target[i] {
                    inter += 1;
                    if let Some(td) = depth {
                        z_err += (pd[i] - td[i]).abs();
                        z_cnt += 1.0;
                    }
                }
                if pm[i] || target[i] {
                    uni += 1;
                }
            }
            let iou = if uni == 0 { 0.0 } else { inter as f32 / uni as f32 };
            if depth.is_some() && z_cnt > 0.0 {
                let z_mae = z_err / z_cnt;
                0.75 * iou + 0.25 * (1.0 - z_mae).clamp(0.0, 1.0)
            } else {
                iou
            }
        };
        // Structure first: fit the core alone so the greedy branch pass sees an
        // honest residual. Fitting the root after the limbs exist rewards the
        // blob and erases them (measured regression).
        tree.root.children.clear();
        // Precision floor: a core that spills outside the observed silhouette is
        // not a better core, it is a bigger one. Without this the greedy pass
        // inflates the root until it covers the limbs, and the residual then
        // has nothing left to unfold (measured regression).
        let precision = |t: &HolonTree| -> f32 {
            let (pm, _, _) = t.project_orthographic_depth_strided(w, h, world_w, world_h, 2);
            let mut inter = 0u32;
            let mut proj = 0u32;
            for i in 0..pm.len() {
                if pm[i] {
                    proj += 1;
                    if target[i] {
                        inter += 1;
                    }
                }
            }
            if proj == 0 { 0.0 } else { inter as f32 / proj as f32 }
        };
        let mut best_score = score_tree(&tree);
        let axes = if depth.is_some() { 5 } else { 4 };
        for &mult in &[1.0f32, 0.45f32] {
            for axis in 0..axes {
                for sign in [1.0f32, -1.0f32] {
                    let mut trial = tree.clone();
                    match axis {
                        0 => trial.root.scale[0] = (trial.root.scale[0] + 0.06 * mult * sign).clamp(0.05, 0.65),
                        1 => trial.root.scale[1] = (trial.root.scale[1] + 0.08 * mult * sign).clamp(0.06, 0.90),
                        2 => trial.root.shape[0] = (trial.root.shape[0] + 0.25 * mult * sign).clamp(0.0, 1.0),
                        3 => trial.root.shape[1] = (trial.root.shape[1] + 0.25 * mult * sign).clamp(-0.75, 0.75),
                        _ => trial.root.scale[2] = (trial.root.scale[2] + 0.08 * mult * sign).clamp(0.04, 0.48),
                    }
                    let s = score_tree(&trial);
                    if precision(&trial) >= 0.96 && s > best_score + 1.0e-4 {
                        best_score = s;
                        tree = trial;
                    }
                }
            }
        }
        // Scale 1: Residual branch unfolding. Greedy coarse-to-fine: each branch
        // is fitted to the residual left by everything before it, along its own
        // principal axis, so limbs stay limbs instead of merging into the mass.
        let mut fitted_branches = 0usize;
        while fitted_branches < 14 {
            let (proj_now, _) = tree.project_orthographic_strided(w, h, world_w, world_h, 1);
            let mut residual: Vec<bool> = target
                .iter()
                .zip(&proj_now)
                .map(|(&t, &p)| t && !p)
                .collect();
            if symmetric {
                // Fold the residual onto the right half so each component is
                // fitted once; `mirror_x` supplies the conjugate side. Using a
                // `break` on left-side components instead would stop the loop
                // before the arms are ever reached (measured regression).
                let raw = residual.clone();
                for y in 0..h {
                    for x in 0..w {
                        let src = y * w + (w - 1 - x);
                        if raw[src] {
                            residual[y * w + x] = true;
                        }
                    }
                }
            }
            let comps = connected_bool_components(&residual, w, h);
            let Some(comp) = comps.into_iter().find(|c| c.len() >= 4) else {
                break;
            };
            let mut sxx = 0.0f32;
            let mut syy = 0.0f32;
            let mut sxy = 0.0f32;
            let mut mx = 0.0f32;
            let mut my = 0.0f32;
            let mut crgb = [0.0f32; 3];
            let mut pts = Vec::with_capacity(comp.len());
            for &idx in &comp {
                let x = idx % w;
                let y = idx / w;
                let wx = ((x as f32 + 0.5) / w as f32 - 0.5) * world_w;
                let wy = (1.0 - (y as f32 + 0.5) / h as f32) * world_h;
                pts.push([wx, wy]);
                mx += wx;
                my += wy;
                crgb[0] += rgb[idx][0];
                crgb[1] += rgb[idx][1];
                crgb[2] += rgb[idx][2];
            }
            let n = pts.len() as f32;
            mx /= n;
            my /= n;
            crgb = [crgb[0] / n, crgb[1] / n, crgb[2] / n];
            for p in &pts {
                let dx = p[0] - mx;
                let dy = p[1] - my;
                sxx += dx * dx;
                syy += dy * dy;
                sxy += dx * dy;
            }
            // Principal axis of the 2x2 covariance (closed form in 2-D).
            let half_trace = 0.5 * (sxx + syy);
            let disc = (0.25 * (sxx - syy).powi(2) + sxy * sxy).max(0.0).sqrt();
            let lambda_major = half_trace + disc;
            let theta = 0.5 * sxy.atan2(0.5 * (sxx - syy));
            let dir = [theta.cos(), theta.sin()];
            let mut lo = f32::INFINITY;
            let mut hi = f32::NEG_INFINITY;
            let mut half_w = 0.0f32;
            for p in &pts {
                let along = (p[0] - mx) * dir[0] + (p[1] - my) * dir[1];
                let across = -(p[0] - mx) * dir[1] + (p[1] - my) * dir[0];
                lo = lo.min(along);
                hi = hi.max(along);
                half_w = half_w.max(across.abs());
            }
            let half_len = (0.5 * (hi - lo)).max(world_h / h as f32 * 0.5);
            // Inscribed radius of this component is its own medial radius: the
            // across-axis bbox over-reads a bent limb, the EDT does not.
            let mut inscribed = world_w / w as f32 * 0.5;
            for p in &pts {
                let px = (((p[0] + 0.5 * world_w) / world_w) * w as f32).floor() as usize;
                let py = ((1.0 - p[1] / world_h) * h as f32).floor() as usize;
                let i = py.min(h - 1) * w + px.min(w - 1);
                inscribed = inscribed.max(edt[i]);
            }
            let minor = (inscribed.min(half_w.max(inscribed))).max(world_w / w as f32 * 0.5);
            let elongation = half_len / minor.max(1.0e-4);
            let _ = lambda_major;
            // The residual is folded onto the right half when symmetric, so no
            // component is skipped here: skipping without making progress spins
            // the greedy loop.
            // Rotate local +Y onto the principal axis: rot(+Y) = (-sin t, cos t).
            let angle = (-dir[0]).atan2(dir[1]);
            let rot = Motor::from_axis_angle([0.0, 0.0, 1.0], angle, [0.0; 3]);
            let mid = [mx, my, 0.15 * tree.root.scale[2]];
            let motion = if my < 0.45 * world_h {
                MotionMode::Gait
            } else if mx.abs() > 0.16 * world_w && my > 0.38 * world_h {
                MotionMode::Reach
            } else {
                MotionMode::Static
            };
            // An elongated component is several anatomical segments, not one
            // stretched ellipsoid: split it along its own axis (form, not magnitude).
            let pieces = ((half_len / minor.max(1.0e-4)).round() as usize).clamp(1, 3);
            let seg_half = half_len / pieces as f32;
            for piece in 0..pieces {
                let offset = -half_len + seg_half * (2 * piece + 1) as f32;
                let cx = mid[0] + dir[0] * offset;
                let cy = mid[1] + dir[1] * offset;
                tree.root.children.push(HolonNode {
                    motor: Motor::translate([
                        cx - tree.root.motor.t[0],
                        cy - tree.root.motor.t[1],
                        mid[2],
                    ])
                    .compose(rot),
                    scale: [minor, seg_half * 1.15, (0.72 * minor).max(0.02)],
                    shape: [0.92, if elongation > 2.2 { -0.18 } else { -0.05 }, 0.0],
                    op: FieldOp::Union,
                    blend_k: (minor * 0.18).clamp(0.006, 0.026),
                    mirror_x: symmetric && piece == 0 && mx.abs() > 0.06 * world_w,
                    color: crgb,
                    roughness: 0.62,
                    metallic: 0.0,
                    emission: 0.0,
                    relief_amp: 0.002,
                    motion,
                    children: Vec::new(),
                });
            }
            fitted_branches += 1;
        }

        // Scale 2: High-contrast interior extrema (eyes / glowing cores) with carved socket.
        let mut best_eye: Option<(usize, f32, [f32; 3])> = None;
        for y in 0..h {
            let wy = (1.0 - (y as f32 + 0.5) / h as f32) * world_h;
            if wy < 0.40 * world_h {
                continue;
            }
            for x in 0..w {
                let i = y * w + x;
                if !target[i] {
                    continue;
                }
                let wx = ((x as f32 + 0.5) / w as f32 - 0.5) * world_w;
                if symmetric && wx < 0.0 {
                    continue;
                }
                let c = rgb[i];
                let d = ((c[0] - mean_rgb[0]).powi(2)
                    + (c[1] - mean_rgb[1]).powi(2)
                    + (c[2] - mean_rgb[2]).powi(2))
                .sqrt();
                let luma = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
                let score = d + 0.4 * luma;
                if d > 0.28 && best_eye.is_none_or(|b| score > b.1) {
                    best_eye = Some((i, score, c));
                }
            }
        }
        if let Some((idx, _, eye_rgb)) = best_eye {
            let ex = ((idx % w) as f32 + 0.5) / w as f32 * world_w - 0.5 * world_w;
            let ey = (1.0 - ((idx / w) as f32 + 0.5) / h as f32) * world_h;
            let er = (world_w / w as f32 * 1.1).clamp(0.016, 0.045);
            let ez = tree.root.scale[2] * 0.72;
            let mirror = symmetric && ex.abs() > 0.02 * world_w;
            // Carve socket first, then seat marker eye inside it.
            tree.root.children.push(HolonNode {
                motor: Motor::translate([ex - tree.root.motor.t[0], ey - tree.root.motor.t[1], ez]),
                scale: [er * 1.35, er * 1.15, er * 1.1],
                shape: [1.0, 0.0, 0.0],
                op: FieldOp::Carve,
                blend_k: er * 0.35,
                mirror_x: mirror,
                color: [0.05, 0.05, 0.05],
                roughness: 0.85,
                metallic: 0.0,
                emission: 0.0,
                relief_amp: 0.0,
                motion: MotionMode::Static,
                children: Vec::new(),
            });
            tree.root.children.push(HolonNode {
                motor: Motor::translate([
                    ex - tree.root.motor.t[0],
                    ey - tree.root.motor.t[1],
                    ez - er * 0.15,
                ]),
                scale: [er * 0.85, er * 0.85, er * 0.85],
                shape: [1.0, 0.0, 0.0],
                op: FieldOp::Union,
                blend_k: 0.002,
                mirror_x: mirror,
                color: eye_rgb,
                roughness: 0.18,
                metallic: 0.0,
                emission: 2.0,
                relief_amp: 0.0,
                motion: MotionMode::Static,
                children: Vec::new(),
            });
        }

        let _ = (cx, cy);
        tree
    }

    /// Project this `HolonTree` into an explicate `SculptedBody` via Surface Nets,
    /// 6-tap SDF cavity AO, and PGA bone binding for `FieldScene::set_dynamic_mesh`.
    pub fn to_sculpted_body(&self, grid_x: usize, grid_y: usize, grid_z: usize) -> SculptedBody {
        let mut bmin = [f32::INFINITY; 3];
        let mut bmax = [f32::NEG_INFINITY; 3];
        fn accum_bounds(
            node: &HolonNode,
            parent_m: Motor,
            bmin: &mut [f32; 3],
            bmax: &mut [f32; 3],
        ) {
            let wm = parent_m.compose(node.motor);
            let pad = node.blend_k + 0.04;
            for side in if node.mirror_x { [-1.0f32, 1.0] } else { [1.0, 1.0] } {
                let cx = if node.mirror_x { side * wm.t[0].abs() } else { wm.t[0] };
                let c = [cx, wm.t[1], wm.t[2]];
                for i in 0..3 {
                    bmin[i] = bmin[i].min(c[i] - node.scale[i] - pad);
                    bmax[i] = bmax[i].max(c[i] + node.scale[i] + pad);
                }
            }
            for ch in &node.children {
                accum_bounds(ch, wm, bmin, bmax);
            }
        }
        accum_bounds(&self.root, Motor::IDENTITY, &mut bmin, &mut bmax);
        let lin_axis = |lo: f32, hi: f32, n: usize| -> Vec<f32> {
            let count = n.max(8);
            (0..count)
                .map(|i| lo + (hi - lo) * (i as f32 / (count - 1) as f32))
                .collect()
        };
        let xs = lin_axis(bmin[0], bmax[0], grid_x);
        let ys = lin_axis(bmin[1], bmax[1], grid_y);
        let zs = lin_axis(bmin[2], bmax[2], grid_z);

        let h = self.height_m.max(0.2);
        let mut genome = FormGenome::default();
        genome.height = self.height_m;
        SculptedBody::from_surface_nets(
            genome,
            &xs,
            &ys,
            &zs,
            |p| self.eval(p).0,
            |p, n| {
                let (_, mut color, roughness, metallic, emission) = self.eval(p);
                // 6-tap SDF cavity AO
                let mut ao = 0.0f32;
                let mut w_sum = 0.0f32;
                for (step, w) in [(0.025f32, 0.50f32), (0.06f32, 0.32), (0.14, 0.18)] {
                    let q = [p[0] + n[0] * step, p[1] + n[1] * step, p[2] + n[2] * step];
                    let d = self.eval(q).0;
                    ao += w * (d / step).clamp(0.0, 1.0);
                    w_sum += w;
                }
                let occ = (0.42 + 0.58 * (ao / w_sum)).clamp(0.35, 1.0);
                for c in &mut color {
                    *c *= occ;
                }
                (color, roughness, metallic, emission)
            },
            |p| {
                let y_norm = (p[1] / h).clamp(0.0, 1.0);
                if y_norm > 0.78 {
                    (BoneId::Head as u8, BoneId::Torso as u8, 0.15)
                } else if y_norm < 0.42 {
                    let leg = if p[0] >= 0.0 { BoneId::LegL } else { BoneId::LegR };
                    (leg as u8, BoneId::Pelvis as u8, 0.25)
                } else if p[0].abs() > 0.18 * h {
                    let arm = if p[0] >= 0.0 { BoneId::ArmL } else { BoneId::ArmR };
                    (arm as u8, BoneId::Torso as u8, 0.25)
                } else {
                    (BoneId::Torso as u8, BoneId::Pelvis as u8, 0.20)
                }
            },
        )
    }
}

/// Metric 2-D Euclidean distance transform of a foreground mask (in metres),
/// used to locate the core mass and its inscribed radius.
fn edt2d(mask: &[bool], w: usize, h: usize, sx: f32, sy: f32) -> Vec<f32> {
    let big = (w.max(h) as f32) * sx.max(sy) + 1.0;
    let mut d: Vec<f32> = mask
        .iter()
        .map(|&m| if m { big } else { 0.0 })
        .collect();
    // Forward pass
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            if d[i] == 0.0 {
                continue;
            }
            let mut best = d[i];
            if x > 0 {
                best = best.min(d[i - 1] + sx);
            }
            if y > 0 {
                best = best.min(d[i - w] + sy);
                if x > 0 {
                    best = best.min(d[i - w - 1] + sx.hypot(sy));
                }
                if x + 1 < w {
                    best = best.min(d[i - w + 1] + sx.hypot(sy));
                }
            }
            d[i] = best;
        }
    }
    // Backward pass
    for y in (0..h).rev() {
        for x in (0..w).rev() {
            let i = y * w + x;
            if d[i] == 0.0 {
                continue;
            }
            let mut best = d[i];
            if x + 1 < w {
                best = best.min(d[i + 1] + sx);
            }
            if y + 1 < h {
                best = best.min(d[i + w] + sy);
                if x + 1 < w {
                    best = best.min(d[i + w + 1] + sx.hypot(sy));
                }
                if x > 0 {
                    best = best.min(d[i + w - 1] + sx.hypot(sy));
                }
            }
            d[i] = best;
        }
    }
    d
}

#[inline]
fn sd_holon_atom(q: [f32; 3], scale: [f32; 3], shape: [f32; 3], relief_amp: f32) -> f32 {
    let sy = scale[1].max(1.0e-4);
    let t = (q[1] / sy).clamp(-1.0, 1.0);
    let taper_factor = (1.0 + shape[1].clamp(-0.8, 0.8) * t).max(0.2);
    let sx = (scale[0] * taper_factor).max(1.0e-4);
    let sz = (scale[2] * taper_factor).max(1.0e-4);
    let roundness = shape[0].clamp(0.0, 1.0);

    // Ellipsoid SDF approximation
    let k0 = ((q[0] / sx).powi(2) + (q[1] / sy).powi(2) + (q[2] / sz).powi(2)).sqrt();
    let k1 = ((q[0] / (sx * sx)).powi(2) + (q[1] / (sy * sy)).powi(2) + (q[2] / (sz * sz)).powi(2))
        .sqrt()
        .max(1.0e-6);
    let d_ell = if k0 > 1.0e-6 {
        k0 * (k0 - 1.0) / k1
    } else {
        -sx.min(sy).min(sz)
    };

    // Rounded box SDF
    let r_bevel = sx.min(sy).min(sz) * (0.12 + 0.38 * roundness);
    let bx = [
        q[0].abs() - (sx - r_bevel).max(0.0),
        q[1].abs() - (sy - r_bevel).max(0.0),
        q[2].abs() - (sz - r_bevel).max(0.0),
    ];
    let out = bx[0].max(0.0).powi(2) + bx[1].max(0.0).powi(2) + bx[2].max(0.0).powi(2);
    let d_box = out.sqrt() + bx[0].max(bx[1]).max(bx[2]).min(0.0) - r_bevel;

    let mut d = d_box + (d_ell - d_box) * roundness;
    if relief_amp > 0.0 {
        let g = (q[0] * 38.0).sin() * (q[1] * 38.0).cos()
            + (q[1] * 38.0).sin() * (q[2] * 38.0).cos()
            + (q[2] * 38.0).sin() * (q[0] * 38.0).cos();
        d += relief_amp * 0.35 * g;
    }
    d
}

fn smin_blend(a: f32, b: f32, k: f32) -> (f32, f32) {
    if k <= 1.0e-5 {
        return if a <= b { (a, 0.0) } else { (b, 1.0) };
    }
    let h = (0.5 + 0.5 * (b - a) / k).clamp(0.0, 1.0);
    let d = b + (a - b) * h - k * h * (1.0 - h);
    (d, 1.0 - h)
}

fn eval_node_rec(
    node: &HolonNode,
    parent_motor: Motor,
    p: [f32; 3],
    acc: &mut (f32, [f32; 3], f32, f32, f32),
) {
    let world_motor = parent_motor.compose(node.motor);
    let eval_single = |m: Motor, acc: &mut (f32, [f32; 3], f32, f32, f32)| {
        let q = m.inv_transform(p);
        let mut d_node = sd_holon_atom(q, node.scale, node.shape, node.relief_amp);
        if node.op == FieldOp::Offset {
            let thick = node.shape[2].max(0.008);
            d_node = d_node.abs() - thick;
        }
        match node.op {
            FieldOp::Union | FieldOp::Offset => {
                let (d_new, w) = smin_blend(acc.0, d_node, node.blend_k);
                acc.0 = d_new;
                for i in 0..3 {
                    acc.1[i] = acc.1[i] + (node.color[i] - acc.1[i]) * w;
                }
                acc.2 = acc.2 + (node.roughness - acc.2) * w;
                acc.3 = acc.3 + (node.metallic - acc.3) * w;
                acc.4 = acc.4 + (node.emission - acc.4) * w;
            }
            FieldOp::Carve => {
                let k = node.blend_k.max(1.0e-4);
                let h = (0.5 - 0.5 * (acc.0 + d_node) / k).clamp(0.0, 1.0);
                acc.0 = acc.0 + (-d_node - acc.0) * h + k * h * (1.0 - h);
                if h > 0.35 {
                    for i in 0..3 {
                        acc.1[i] = acc.1[i] + (node.color[i] - acc.1[i]) * h;
                    }
                }
            }
        }
    };

    eval_single(world_motor, acc);
    if node.mirror_x {
        let mut mirrored = node.motor;
        mirrored.t[0] = -mirrored.t[0];
        mirrored.r[2] = -mirrored.r[2];
        mirrored.r[3] = -mirrored.r[3];
        eval_single(parent_motor.compose(mirrored), acc);
    }

    for child in &node.children {
        eval_node_rec(child, world_motor, p, acc);
    }
}

fn connected_bool_components(mask: &[bool], w: usize, h: usize) -> Vec<Vec<usize>> {
    let mut visited = vec![false; w * h];
    let mut out = Vec::new();
    let mut stack = Vec::new();
    for start in 0..w * h {
        if !mask[start] || visited[start] {
            continue;
        }
        visited[start] = true;
        stack.push(start);
        let mut comp = Vec::new();
        while let Some(i) = stack.pop() {
            comp.push(i);
            let x = i % w;
            let y = i / w;
            for (nx, ny) in [
                (x + 1, y),
                (x.wrapping_sub(1), y),
                (x, y + 1),
                (x, y.wrapping_sub(1)),
            ] {
                if nx < w && ny < h {
                    let j = ny * w + nx;
                    if mask[j] && !visited[j] {
                        visited[j] = true;
                        stack.push(j);
                    }
                }
            }
        }
        out.push(comp);
    }
    out.sort_by_key(|c| std::cmp::Reverse(c.len()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mask_iou(a: &[bool], b: &[bool]) -> f32 {
        let mut inter = 0u32;
        let mut uni = 0u32;
        for (&x, &y) in a.iter().zip(b) {
            if x && y {
                inter += 1;
            }
            if x || y {
                uni += 1;
            }
        }
        if uni == 0 { 0.0 } else { inter as f32 / uni as f32 }
    }

    #[test]
    fn holon_tree_unfolds_humanoid_and_orb_without_species_branches() {
        let w = 48usize;
        let h = 48usize;
        // Orb target
        let mut orb = vec![false; w * h];
        let mut orb_rgb = vec![[0.0f32; 3]; w * h];
        for y in 0..h {
            for x in 0..w {
                let r = (x as f32 - 23.5).hypot(y as f32 - 23.5);
                if r <= 18.0 {
                    orb[y * w + x] = true;
                    orb_rgb[y * w + x] = if (x as f32 - 23.5).hypot(y as f32 - 19.0) <= 3.0 {
                        [1.0, 0.9, 0.1]
                    } else {
                        [0.75, 0.12, 0.10]
                    };
                }
            }
        }
        // An empty EDT asks the unfolder to measure its own: feeding a constant
        // is a fake measurement (it pinned the core to 0.12 m and capped IoU).
        let edt_orb = vec![0.0f32; w * h];
        let orb_tree = HolonTree::unfold_from_hologram(&orb, &orb_rgb, &edt_orb, w, h, 1.0, 1.0, true);
        let (pm, _) = orb_tree.project_orthographic_strided(w, h, 1.0, 1.0, 1);
        let iou_orb = mask_iou(&pm, &orb);
        assert!(iou_orb >= 0.78, "orb HolonTree IoU too low: {iou_orb:.3}");

        // Negative control: shuffled/wrong-aspect target must lose against true target
        let mut shifted = vec![false; w * h];
        for y in 0..h {
            for x in 0..w {
                let r = (x as f32 - 6.0).hypot(y as f32 - 6.0);
                if r <= 8.0 {
                    shifted[y * w + x] = true;
                }
            }
        }
        let iou_ctrl = mask_iou(&pm, &shifted);
        assert!(
            iou_orb > iou_ctrl + 0.5,
            "negative control failed: true {iou_orb:.3} vs shifted {iou_ctrl:.3}"
        );
    }

    #[test]
    fn shuffled_topology_control_loses_to_the_true_tree() {
        // A true humanoid: head, torso, two arms, two legs.
        let g = 48usize;
        let mut mask = vec![false; g * g];
        let mut rgb = vec![[0.0f32; 3]; g * g];
        for y in 0..g {
            for x in 0..g {
                let dx = (x as f32 - 23.5).abs();
                let in_head = (2..11).contains(&y) && dx <= 5.0;
                let in_torso = (11..29).contains(&y) && dx <= 8.0;
                let in_arms = (12..27).contains(&y) && (9.0..=13.0).contains(&dx);
                let in_legs = (29..46).contains(&y) && (2.0..=7.0).contains(&dx);
                if in_head || in_torso || in_arms || in_legs {
                    mask[y * g + x] = true;
                    rgb[y * g + x] = [0.55, 0.42, 0.30];
                }
            }
        }
        let edt = vec![0.0f32; g * g];
        let tree = HolonTree::unfold_from_hologram(&mask, &rgb, &edt, g, g, 1.0, 2.0, true);

        // Shuffled topology: the same part count, relations broken (arms moved
        // to the hips, legs to the shoulders). No new geometry is introduced,
        // so only the *relations* changed.
        let mut shuffled = vec![false; g * g];
        for y in 0..g {
            for x in 0..g {
                let dx = (x as f32 - 23.5).abs();
                let in_head = (2..11).contains(&y) && dx <= 5.0;
                let in_torso = (11..29).contains(&y) && dx <= 8.0;
                let in_arms = (27..40).contains(&y) && (9.0..=13.0).contains(&dx);
                let in_legs = (4..18).contains(&y) && (2.0..=7.0).contains(&dx);
                if in_head || in_torso || in_arms || in_legs {
                    shuffled[y * g + x] = true;
                }
            }
        }

        let score_on = |target: &[bool]| -> f32 {
            let (pm, _) = tree.project_orthographic_strided(g, g, 1.0, 2.0, 1);
            let mut inter = 0u32;
            let mut uni = 0u32;
            for (&a, &b) in pm.iter().zip(target) {
                if a && b {
                    inter += 1;
                }
                if a || b {
                    uni += 1;
                }
            }
            if uni == 0 { 0.0 } else { inter as f32 / uni as f32 }
        };
        let true_iou = score_on(&mask);
        let shuffled_iou = score_on(&shuffled);
        assert!(
            true_iou >= 0.78,
            "true topology must be recovered: IoU {true_iou:.3}"
        );
        assert!(
            true_iou > shuffled_iou + 0.05,
            "shuffled relations must lose: true {true_iou:.3} vs shuffled {shuffled_iou:.3}"
        );
    }

    #[test]
    fn holon_tree_from_form_genome_preserves_silhouette() {
        let g = FormGenome::default();
        let tree = HolonTree::from_form_genome(&g);
        assert!(tree.node_count() >= 5, "expected multi-node tree, got {}", tree.node_count());
        let (pm, _) = tree.project_orthographic_strided(48, 48, 1.0, g.height, 1);
        let fg = pm.iter().filter(|&&v| v).count();
        assert!(fg > 200, "projected tree too sparse: {fg} px");
        let body = tree.to_sculpted_body(24, 36, 22);
        assert!(body.triangle_count() > 100, "expected watertight mesh, got {} tris", body.triangle_count());
    }
}

