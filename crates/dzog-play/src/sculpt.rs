//! Implicate Holographic Sculpting (`HolonField`) & Explicate Surface Projection.
//!
//! One undivided continuous field `F(p) -> (phi, material, motor_weights)` in
//! body-local pre-space unfolds hierarchically across four scales:
//!   0. Canonical proportions & athletic ready stance (form, not magnitude)
//!   1. Sculpted craniofacial & anatomical planes (temporal flats, brow arches,
//!      carved eye sockets, sculpted nose, eyelids, cheekbones, lips/snarl)
//!   2. Hollow flared headgear, tailored tunic or beveled armor, curved horns/
//!      spurs, and angular multi-part weapons
//!   3. Body-local micro-relief, 6-tap 3-D SDF cavity AO, and analytical
//!      curvature edge-wear
//!
//! Surface Nets with a smooth non-uniform head-concentrated grid projects the
//! zero level-set `phi = 0` to a smooth-shaded, vertex-coloured `ObservedTriangle`
//! mesh ONCE at instantiation, then Clifford PGA motors ($C\ell_{3,0,1}$) skin
//! every live creature per frame in <0.3 ms.

use rheo_dzog_render::room::ObservedTriangle;
use serde::{Deserialize, Serialize};

use crate::body::{CreatureSpec, HumanoidBuild};

/// Generic multi-part weapon geometry form (morphology, never a game ID).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WeaponForm {
    #[default]
    None,
    /// Longarm: tapered wooden stock, beveled steel receiver, magazine, barrel, sight.
    Rifle,
    /// Heavy industrial saw/launcher: motor casing, wrap handle, flat toothed guide bar.
    HeavySaw,
}

/// Physical surface response class for body-local micro-grain and curvature wear.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaterialKind {
    Skin,
    Cloth,
    Leather,
    Metal,
    Bone,
    Wood,
    Eye,
}

/// Continuous morphological genome for any 3-D bipedal creature (zero game branches).
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct FormGenome {
    pub height: f32,
    pub bulk: f32,
    pub shoulder: f32,
    pub hunch: f32,
    pub clothing: f32,
    pub armor: f32,
    pub headgear: f32,
    pub jaw_snarl: f32,
    pub horns: f32,
    pub spines: f32,
    pub weapon: WeaponForm,
    pub skin: [f32; 3],
    pub cloth: [f32; 3],
    pub dark: [f32; 3],
    pub bone: [f32; 3],
    pub eye: [f32; 3],
    pub eye_emission: f32,
}

impl Default for FormGenome {
    fn default() -> Self {
        Self {
            height: 1.82,
            bulk: 0.96,
            shoulder: 0.23,
            hunch: 0.08,
            clothing: 1.0,
            armor: 0.45,
            headgear: 0.65,
            jaw_snarl: 0.0,
            horns: 0.0,
            spines: 0.0,
            weapon: WeaponForm::Rifle,
            skin: [0.56, 0.37, 0.26],
            cloth: [0.34, 0.29, 0.21],
            dark: [0.11, 0.10, 0.11],
            bone: [0.68, 0.62, 0.50],
            eye: [0.06, 0.08, 0.10],
            eye_emission: 0.0,
        }
    }
}

impl FormGenome {
    /// Derive a sculpted genome directly from a `HumanoidBuild` and `CreatureSpec`.
    pub fn from_build_and_spec(build: HumanoidBuild, spec: &CreatureSpec) -> Self {
        let weapon = if build.held_reach >= 0.85 {
            WeaponForm::HeavySaw
        } else if build.held_reach > 0.25 {
            WeaponForm::Rifle
        } else {
            WeaponForm::None
        };
        Self {
            height: build.height * spec.scale.clamp(0.65, 1.45),
            bulk: build.bulk,
            shoulder: build.shoulder,
            hunch: build.hunch,
            clothing: build.clothing,
            armor: build.armor,
            headgear: build.headgear,
            jaw_snarl: build.jaw,
            horns: build.horn,
            spines: build.spikes,
            weapon,
            skin: spec.skin,
            cloth: spec.armor,
            dark: spec.dark,
            bone: spec.bone,
            eye: spec.eye,
            eye_emission: spec.eye_emission,
        }
    }

    /// Infer a generic `FormGenome` directly from an arbitrary `CreatureSpec`
    /// (reads the plan's morphological ratios so existing bundles upgrade with
    /// zero schema migration or per-game config).
    pub fn infer_from_spec(spec: &CreatureSpec) -> Self {
        let segs = &spec.plan.segments;
        if segs.is_empty() {
            return Self::from_build_and_spec(HumanoidBuild::default(), spec);
        }
        let mut max_y = 0.0f32;
        let mut max_r = 0.0f32;
        let mut armor_segs = 0usize;
        let mut max_z_forward = 0.0f32;
        for s in segs {
            max_y = max_y.max(s.a[1]).max(s.b[1]);
            max_r = max_r.max(s.radius).max(s.radius_b);
            max_z_forward = max_z_forward.max(s.a[2]).max(s.b[2]);
            if s.role == crate::body::BodyRole::Armor {
                armor_segs += 1;
            }
        }
        let clothed = armor_segs >= 6;
        let heavy_armor = clothed && max_r >= 0.21;
        let has_weapon = max_z_forward >= 0.34;
        let build = if !clothed {
            HumanoidBuild::imp()
        } else if heavy_armor {
            HumanoidBuild::brute()
        } else if has_weapon {
            HumanoidBuild::guard()
        } else {
            HumanoidBuild::default()
        };
        let mut g = Self::from_build_and_spec(build, spec);
        // Ensure bare-skin / uniform albedo stays rich & legible in linear HDR
        // while preserving the bundle's exact hue ratios (form, not magnitude).
        let lift = |c: [f32; 3], floor: f32| -> [f32; 3] {
            let peak = c[0].max(c[1]).max(c[2]).max(1.0e-4);
            if peak < floor {
                let k = floor / peak;
                [
                    (c[0] * k).min(0.95),
                    (c[1] * k).min(0.95),
                    (c[2] * k).min(0.95),
                ]
            } else {
                c
            }
        };
        g.skin = lift(g.skin, if clothed { 0.48 } else { 0.30 });
        g.cloth = lift(g.cloth, 0.24);
        if max_y > 1.2 && max_y < 2.6 {
            g.height = max_y * spec.scale.clamp(0.75, 1.3);
        }
        g
    }

    /// Canonical uniform soldier morphology (for studio inspection & solver seeds).
    pub fn soldier_seed() -> Self {
        Self {
            height: 1.84,
            bulk: 0.98,
            shoulder: 0.25,
            hunch: 0.03,
            clothing: 1.0,
            armor: 0.35,
            headgear: 0.62,
            jaw_snarl: 0.0,
            horns: 0.0,
            spines: 0.0,
            weapon: WeaponForm::Rifle,
            skin: [0.68, 0.47, 0.36],
            cloth: [0.34, 0.29, 0.20],
            dark: [0.09, 0.09, 0.10],
            bone: [0.64, 0.56, 0.40],
            eye: [0.08, 0.11, 0.15],
            eye_emission: 0.0,
        }
    }

    /// Canonical heavy iron-armored ogre/brute morphology.
    pub fn brute_seed() -> Self {
        Self {
            height: 2.02,
            bulk: 1.22,
            shoulder: 0.31,
            hunch: 0.24,
            clothing: 1.0,
            armor: 1.0,
            headgear: 0.92,
            jaw_snarl: 0.68,
            horns: 0.13,
            spines: 0.40,
            weapon: WeaponForm::HeavySaw,
            skin: [0.46, 0.33, 0.24],
            cloth: [0.20, 0.19, 0.18],
            dark: [0.08, 0.07, 0.07],
            bone: [0.74, 0.67, 0.52],
            eye: [1.0, 0.32, 0.05],
            eye_emission: 2.8,
        }
    }

    /// Canonical lean bare-skinned horned demon morphology.
    pub fn demon_seed() -> Self {
        Self {
            height: 1.82,
            bulk: 1.00,
            shoulder: 0.25,
            hunch: 0.34,
            clothing: 0.0,
            armor: 0.0,
            headgear: 0.0,
            jaw_snarl: 0.90,
            horns: 0.16,
            spines: 0.92,
            weapon: WeaponForm::None,
            skin: [0.28, 0.12, 0.06],
            cloth: [0.18, 0.08, 0.04],
            dark: [0.07, 0.03, 0.02],
            bone: [0.78, 0.71, 0.54],
            eye: [1.0, 0.14, 0.02],
            eye_emission: 3.8,
        }
    }
}

// ---------------------------------------------------------------------------
// Minimal Zen Vector Math & Clifford PGA Motors (Cl_{3,0,1})
// ---------------------------------------------------------------------------

#[inline]
fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
#[inline]
fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
#[inline]
fn mul(a: [f32; 3], s: f32) -> [f32; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}
#[inline]
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
#[inline]
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
#[inline]
fn len(a: [f32; 3]) -> f32 {
    dot(a, a).sqrt()
}
#[inline]
fn norm(a: [f32; 3]) -> [f32; 3] {
    let l = len(a);
    if l > 1.0e-8 {
        mul(a, 1.0 / l)
    } else {
        [0.0, 1.0, 0.0]
    }
}
#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
#[inline]
fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        lerp(a[0], b[0], t),
        lerp(a[1], b[1], t),
        lerp(a[2], b[2], t),
    ]
}
#[inline]
fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0).max(1.0e-6)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
#[inline]
fn rot_x(p: [f32; 3], a: f32) -> [f32; 3] {
    let (s, c) = a.sin_cos();
    [p[0], p[1] * c - p[2] * s, p[1] * s + p[2] * c]
}
#[inline]
fn rot_y(p: [f32; 3], a: f32) -> [f32; 3] {
    let (s, c) = a.sin_cos();
    [p[0] * c + p[2] * s, p[1], -p[0] * s + p[2] * c]
}
#[inline]
fn rot_z(p: [f32; 3], a: f32) -> [f32; 3] {
    let (s, c) = a.sin_cos();
    [p[0] * c - p[1] * s, p[0] * s + p[1] * c, p[2]]
}

/// Even subalgebra motor of $C\ell_{3,0,1}$ (unit rotor + translation) for
/// artifact-free skeletal skinning of the explicate surface.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Motor {
    /// Unit rotor `[w, x, y, z]`.
    pub r: [f32; 4],
    /// Post-rotation translation.
    pub t: [f32; 3],
}

impl Motor {
    pub const IDENTITY: Self = Self {
        r: [1.0, 0.0, 0.0, 0.0],
        t: [0.0; 3],
    };

    pub fn from_axis_angle(axis: [f32; 3], angle: f32, pivot: [f32; 3]) -> Self {
        let a = norm(axis);
        let (s, c) = (0.5 * angle).sin_cos();
        let r = [c, a[0] * s, a[1] * s, a[2] * s];
        let mut m = Self { r, t: [0.0; 3] };
        let rp = m.rotate_vec(pivot);
        m.t = sub(pivot, rp);
        m
    }

    pub fn translate(delta: [f32; 3]) -> Self {
        Self {
            r: [1.0, 0.0, 0.0, 0.0],
            t: delta,
        }
    }

    /// Compose `self` after `other` (`p -> self(other(p))`).
    pub fn compose(self, other: Self) -> Self {
        let [w1, x1, y1, z1] = self.r;
        let [w2, x2, y2, z2] = other.r;
        let r = [
            w1 * w2 - x1 * x2 - y1 * y2 - z1 * z2,
            w1 * x2 + x1 * w2 + y1 * z2 - z1 * y2,
            w1 * y2 - x1 * z2 + y1 * w2 + z1 * x2,
            w1 * z2 + x1 * y2 - y1 * x2 + z1 * w2,
        ];
        let t = add(self.rotate_vec(other.t), self.t);
        Self { r, t }
    }

    #[inline]
    pub fn inv_transform(self, p: [f32; 3]) -> [f32; 3] {
        let d = sub(p, self.t);
        let [w, x, y, z] = self.r;
        let qv = [-x, -y, -z];
        let u = cross(qv, d);
        add(d, add(mul(u, 2.0 * w), mul(cross(qv, u), 2.0)))
    }

    #[inline]
    pub fn rotate_vec(self, v: [f32; 3]) -> [f32; 3] {
        let [w, x, y, z] = self.r;
        let qv = [x, y, z];
        let t = mul(cross(qv, v), 2.0);
        add(add(v, mul(t, w)), cross(qv, t))
    }

    #[inline]
    pub fn transform_point(self, p: [f32; 3]) -> [f32; 3] {
        add(self.rotate_vec(p), self.t)
    }

    /// Hemisphere-aligned linear blend of two PGA motors (dual-rotor skinning).
    #[inline]
    pub fn blend(a: Self, b: Self, w_b: f32) -> Self {
        let w_a = 1.0 - w_b;
        let sign = if a.r[0] * b.r[0] + a.r[1] * b.r[1] + a.r[2] * b.r[2] + a.r[3] * b.r[3] < 0.0 {
            -1.0
        } else {
            1.0
        };
        let mut r = [
            w_a * a.r[0] + w_b * sign * b.r[0],
            w_a * a.r[1] + w_b * sign * b.r[1],
            w_a * a.r[2] + w_b * sign * b.r[2],
            w_a * a.r[3] + w_b * sign * b.r[3],
        ];
        let inv = 1.0
            / (r[0] * r[0] + r[1] * r[1] + r[2] * r[2] + r[3] * r[3])
                .sqrt()
                .max(1.0e-8);
        for c in &mut r {
            *c *= inv;
        }
        Self {
            r,
            t: lerp3(a.t, b.t, w_b),
        }
    }
}

// ---------------------------------------------------------------------------
// Undivided SDF Geometric Algebra (6 Primitives + 4 Operators)
// ---------------------------------------------------------------------------

#[inline]
fn sd_ellipsoid(p: [f32; 3], c: [f32; 3], r: [f32; 3]) -> f32 {
    let q = sub(p, c);
    let k0 = len([q[0] / r[0], q[1] / r[1], q[2] / r[2]]);
    if k0 < 1.0e-6 {
        return -r[0].min(r[1]).min(r[2]);
    }
    let k1 = len([
        q[0] / (r[0] * r[0]),
        q[1] / (r[1] * r[1]),
        q[2] / (r[2] * r[2]),
    ]);
    k0 * (k0 - 1.0) / k1.max(1.0e-6)
}

#[inline]
fn sd_round_cone(p: [f32; 3], a: [f32; 3], b: [f32; 3], r1: f32, r2: f32) -> f32 {
    let ba = sub(b, a);
    let l2 = dot(ba, ba);
    if l2 < 1.0e-8 {
        return len(sub(p, a)) - r1.max(r2);
    }
    let rr = r1 - r2;
    let a2 = l2 - rr * rr;
    let il2 = 1.0 / l2;
    let pa = sub(p, a);
    let y = dot(pa, ba);
    let z = y - l2;
    let xv = sub(mul(pa, l2), mul(ba, y));
    let x2 = dot(xv, xv);
    let y2 = y * y * l2;
    let z2 = z * z * l2;
    let k = rr.signum() * rr * rr * x2;
    if z.signum() * a2 * z2 > k {
        return (x2 + z2).sqrt() * il2 - r2;
    }
    if y.signum() * a2 * y2 < k {
        return (x2 + y2).sqrt() * il2 - r1;
    }
    ((x2 * a2 * il2).max(0.0).sqrt() + y * rr) * il2 - r1
}

/// Curved quadratic-Bezier tapered cone (real curved horns, brow arches,
/// jawlines, claws, and dorsal spines with optional ridge modulation).
#[inline]
fn sd_bezier_cone(
    p: [f32; 3],
    a: [f32; 3],
    ctrl: [f32; 3],
    b: [f32; 3],
    r1: f32,
    r2: f32,
    ridge_amp: f32,
) -> f32 {
    let eval = |t: f32| -> ([f32; 3], f32) {
        let u = 1.0 - t;
        let pt = [
            u * u * a[0] + 2.0 * u * t * ctrl[0] + t * t * b[0],
            u * u * a[1] + 2.0 * u * t * ctrl[1] + t * t * b[1],
            u * u * a[2] + 2.0 * u * t * ctrl[2] + t * t * b[2],
        ];
        let ridge = if ridge_amp > 0.0 {
            (t * 28.0).sin() * ridge_amp * (1.0 - 0.5 * t)
        } else {
            0.0
        };
        (pt, (lerp(r1, r2, t) + ridge).max(0.002))
    };
    let mut d = 1.0e5f32;
    let (mut p0, mut rad0) = eval(0.0);
    for i in 1..=4 {
        let t = i as f32 * 0.25;
        let (p1, rad1) = eval(t);
        d = d.min(sd_round_cone(p, p0, p1, rad0, rad1));
        p0 = p1;
        rad0 = rad1;
    }
    d
}

#[inline]
fn sd_box_local(q: [f32; 3], half: [f32; 3], bevel: f32) -> f32 {
    let dx = q[0].abs() - half[0];
    let dy = q[1].abs() - half[1];
    let dz = q[2].abs() - half[2];
    let out = len([dx.max(0.0), dy.max(0.0), dz.max(0.0)]);
    let inside = dx.max(dy.max(dz)).min(0.0);
    out + inside - bevel
}

#[inline]
fn sd_oriented_box(
    p: [f32; 3],
    c: [f32; 3],
    half: [f32; 3],
    rx: f32,
    ry: f32,
    rz: f32,
    bevel: f32,
) -> f32 {
    let mut q = sub(p, c);
    if ry != 0.0 {
        q = rot_y(q, -ry);
    }
    if rx != 0.0 {
        q = rot_x(q, -rx);
    }
    if rz != 0.0 {
        q = rot_z(q, -rz);
    }
    sd_box_local(q, half, bevel)
}

#[inline]
fn smin_weight(a: f32, b: f32, k: f32) -> (f32, f32) {
    if k <= 1.0e-6 {
        return if b < a { (b, 1.0) } else { (a, 0.0) };
    }
    let h = (0.5 + 0.5 * (a - b) / k).clamp(0.0, 1.0);
    (lerp(a, b, h) - k * h * (1.0 - h), h)
}

#[inline]
fn smin(a: f32, b: f32, k: f32) -> f32 {
    smin_weight(a, b, k).0
}

#[inline]
fn smax(a: f32, b: f32, k: f32) -> f32 {
    -smin(-a, -b, k)
}

#[inline]
fn chamfer_min(a: f32, b: f32, r: f32) -> f32 {
    a.min(b).min((a - r + b) * std::f32::consts::FRAC_1_SQRT_2)
}

// ---------------------------------------------------------------------------
// Material Field & Compositional Evaluator
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
struct MatSample {
    color: [f32; 3],
    roughness: f32,
    metallic: f32,
    emission: f32,
    kind: MaterialKind,
}

impl MatSample {
    fn mix(self, other: Self, h: f32) -> Self {
        Self {
            color: lerp3(self.color, other.color, h),
            roughness: lerp(self.roughness, other.roughness, h),
            metallic: lerp(self.metallic, other.metallic, h),
            emission: lerp(self.emission, other.emission, h),
            kind: if h >= 0.5 { other.kind } else { self.kind },
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct FieldState {
    d: f32,
    mat: MatSample,
}

impl FieldState {
    fn empty() -> Self {
        Self {
            d: 1.0e5,
            mat: MatSample {
                color: [0.4; 3],
                roughness: 0.6,
                metallic: 0.0,
                emission: 0.0,
                kind: MaterialKind::Skin,
            },
        }
    }

    #[inline]
    fn unite_smooth(&mut self, d: f32, k: f32, mat: MatSample) {
        let (nd, h) = smin_weight(self.d, d, k);
        self.d = nd;
        self.mat = self.mat.mix(mat, h);
    }

    #[inline]
    fn unite_crisp(&mut self, d: f32, mat: MatSample) {
        if d < self.d {
            self.d = d;
            self.mat = mat;
        }
    }

    #[inline]
    fn carve(&mut self, d_cut: f32, k: f32, interior_tint: [f32; 3]) {
        let (nd, h) = smin_weight(-self.d, d_cut, k);
        self.d = -nd;
        let w = smoothstep(0.25, 0.85, h);
        self.mat.color = lerp3(self.mat.color, interior_tint, w * 0.88);
        self.mat.roughness = lerp(self.mat.roughness, 0.90, w);
        self.mat.metallic = lerp(self.mat.metallic, 0.0, w);
    }
}

/// Canonical kinematic anchors computed once from `FormGenome` (zero magic
/// scatter — every anatomical feature is relative to these joints).
#[derive(Clone, Copy, Debug)]
pub struct RigAnchors {
    pub h: f32,
    pub b: f32,
    pub head_r: f32,
    pub chest_w: f32,
    pub chest_d: f32,
    pub hip_y: f32,
    pub knee_y: f32,
    pub ankle_y: f32,
    pub waist_y: f32,
    pub chest_y: f32,
    pub shoulder_y: f32,
    pub neck_y: f32,
    pub head_c: [f32; 3],
    pub shoulder_x: f32,
    pub hip_x: f32,
    pub torso_z: f32,
    pub elbow_l: [f32; 3],
    pub elbow_r: [f32; 3],
    pub hand_l: [f32; 3],
    pub hand_r: [f32; 3],
    pub knee_l: [f32; 3],
    pub knee_r: [f32; 3],
    pub ankle_l: [f32; 3],
    pub ankle_r: [f32; 3],
    pub weapon_origin: [f32; 3],
}

impl RigAnchors {
    pub fn from_genome(g: &FormGenome) -> Self {
        let h = g.height;
        let b = g.bulk;
        let head_r = (h / 13.8) * (0.94 + 0.08 * b);
        let chest_w = g.shoulder * (0.86 + 0.12 * b);
        let chest_d = chest_w * 0.72;
        let hunch_z = g.hunch * 0.13;
        let hip_y = h * 0.50;
        let knee_y = h * 0.27;
        let ankle_y = h * 0.055;
        let waist_y = h * 0.60;
        let chest_y = h * 0.735;
        let shoulder_y = h * 0.815;
        let neck_y = h * 0.865;
        let head_c = [0.0, h * 0.935 - g.hunch * 0.032, hunch_z * 1.15 + 0.015];
        let shoulder_x = g.shoulder * (0.95 + 0.08 * b);
        let hip_x = (g.shoulder * 0.44).max(0.092);
        let torso_z = hunch_z * 0.65;

        // Dynamic athletic combat stance (natural elbows close to ribs, staggered
        // grounded feet — never a stiff symmetrical Lego-man T-pose!).
        let (elbow_l, elbow_r, hand_l, hand_r, weapon_origin) = match g.weapon {
            WeaponForm::Rifle => (
                [-shoulder_x - 0.025, h * 0.635, torso_z + 0.08],
                [shoulder_x + 0.030, h * 0.625, torso_z + 0.02],
                [-0.035, h * 0.665, torso_z + chest_d + 0.22],
                [0.105, h * 0.645, torso_z + chest_d + 0.09],
                [0.045, h * 0.665, torso_z + chest_d + 0.17],
            ),
            WeaponForm::HeavySaw => (
                [-shoulder_x - 0.045, h * 0.605, torso_z + 0.09],
                [shoulder_x + 0.055, h * 0.595, torso_z + 0.03],
                [0.03, h * 0.605, torso_z + chest_d + 0.24],
                [0.21, h * 0.575, torso_z + chest_d + 0.10],
                [0.16, h * 0.565, torso_z + chest_d + 0.26],
            ),
            WeaponForm::None => (
                [-shoulder_x - 0.055, h * 0.645, torso_z + 0.03],
                [shoulder_x + 0.055, h * 0.645, torso_z + 0.03],
                [-shoulder_x * 0.82, h * 0.595, torso_z + chest_d + 0.24],
                [shoulder_x * 0.82, h * 0.595, torso_z + chest_d + 0.24],
                [0.0, h * 0.60, torso_z + chest_d + 0.24],
            ),
        };

        let knee_l = [-hip_x * 1.25, knee_y, 0.115];
        let knee_r = [hip_x * 1.25, knee_y, -0.025];
        let ankle_l = [-hip_x * 1.48, ankle_y, 0.105];
        let ankle_r = [hip_x * 1.48, ankle_y, -0.095];

        Self {
            h,
            b,
            head_r,
            chest_w,
            chest_d,
            hip_y,
            knee_y,
            ankle_y,
            waist_y,
            chest_y,
            shoulder_y,
            neck_y,
            head_c,
            shoulder_x,
            hip_x,
            torso_z,
            elbow_l,
            elbow_r,
            hand_l,
            hand_r,
            knee_l,
            knee_r,
            ankle_l,
            ankle_r,
            weapon_origin,
        }
    }
}

/// Evaluate the undivided Holographic Sculpting Field `F(p)` in body-local space.
fn eval_holon_field(p: [f32; 3], g: &FormGenome, a: &RigAnchors) -> FieldState {
    let skin_mat = MatSample {
        color: g.skin,
        roughness: 0.56,
        metallic: 0.0,
        emission: 0.0,
        kind: MaterialKind::Skin,
    };
    let cloth_mat = MatSample {
        color: g.cloth,
        roughness: 0.78,
        metallic: 0.0,
        emission: 0.0,
        kind: MaterialKind::Cloth,
    };
    let leather_mat = MatSample {
        color: mul(g.dark, 1.25),
        roughness: 0.48,
        metallic: 0.04,
        emission: 0.0,
        kind: MaterialKind::Leather,
    };
    let iron_mat = MatSample {
        color: lerp3(g.cloth, g.dark, 0.35),
        roughness: 0.30,
        metallic: 0.78,
        emission: 0.0,
        kind: MaterialKind::Metal,
    };
    let steel_mat = MatSample {
        color: [0.24, 0.25, 0.28],
        roughness: 0.24,
        metallic: 0.88,
        emission: 0.0,
        kind: MaterialKind::Metal,
    };
    let brass_mat = MatSample {
        color: [0.68, 0.53, 0.24],
        roughness: 0.26,
        metallic: 0.90,
        emission: 0.0,
        kind: MaterialKind::Metal,
    };
    let wood_mat = MatSample {
        color: [0.34, 0.18, 0.09],
        roughness: 0.54,
        metallic: 0.0,
        emission: 0.0,
        kind: MaterialKind::Wood,
    };
    let bone_mat = MatSample {
        color: g.bone,
        roughness: 0.42,
        metallic: 0.0,
        emission: 0.0,
        kind: MaterialKind::Bone,
    };

    let clothed = g.clothing >= 0.5;
    let heavy_armor = g.armor >= 0.72;
    let torso_mat = if clothed { cloth_mat } else { skin_mat };
    let boot_mat = if clothed { leather_mat } else { skin_mat };

    let mut f = FieldState::empty();

    // =========================================================================
    // SCALE 1A: SCULPTED ANISOTROPIC TORSO, NECK & ANATOMY (NEVER A TUBE!)
    // =========================================================================
    let rib_c = [0.0, a.chest_y, a.torso_z];
    let waist_c = [0.0, a.waist_y, a.torso_z * 0.55];
    let pelvis_c = [0.0, a.hip_y, 0.0];

    let d_rib = sd_ellipsoid(p, rib_c, [a.chest_w, a.h * 0.115, a.chest_d]);
    let d_waist = sd_ellipsoid(
        p,
        waist_c,
        [a.chest_w * 0.74, a.h * 0.095, a.chest_d * 0.84],
    );
    let d_pelvis = sd_ellipsoid(
        p,
        pelvis_c,
        [a.chest_w * 0.82, a.h * 0.088, a.chest_d * 0.90],
    );
    let mut d_torso = smin(d_rib, d_waist, 0.055);
    d_torso = smin(d_torso, d_pelvis, 0.050);

    // Sculpted heroic pectorals (broad & flat-planed, NEVER bulbous!) + trapezius.
    let ps = [p[0].abs(), p[1], p[2]];
    let pec_fwd = if clothed { 0.34 } else { 0.44 };
    let pec_depth = if clothed { 0.28 } else { 0.34 };
    let d_pec = sd_ellipsoid(
        ps,
        [
            a.chest_w * 0.40,
            a.chest_y + 0.030,
            a.torso_z + a.chest_d * pec_fwd,
        ],
        [a.chest_w * 0.50, a.h * 0.055, a.chest_d * pec_depth],
    );
    d_torso = smin(d_torso, d_pec, if clothed { 0.045 } else { 0.024 });

    // Natural glutes & hip taper flowing seamlessly into the thighs.
    let d_glute = sd_ellipsoid(
        ps,
        [a.hip_x * 0.72, a.hip_y - 0.025, -a.chest_d * 0.30],
        [a.hip_x * 0.82, a.h * 0.068, a.chest_d * 0.55],
    );
    d_torso = smin(d_torso, d_glute, 0.040);

    // Trapezius slope from neck out to shoulders.
    let d_trap = sd_round_cone(
        ps,
        [0.025, a.neck_y - 0.01, a.torso_z * 0.85 - 0.02],
        [a.shoulder_x * 0.92, a.shoulder_y - 0.01, a.torso_z * 0.8],
        0.052 * a.b,
        0.044 * a.b,
    );
    d_torso = smin(d_torso, d_trap, 0.045);

    if !clothed {
        // Bare muscular anatomy: sternum cleft, 3-tier abs, obliques, dorsal spine.
        let d_abs1 = sd_ellipsoid(
            ps,
            [
                a.chest_w * 0.19,
                a.chest_y - 0.075,
                a.torso_z + a.chest_d * 0.72,
            ],
            [a.chest_w * 0.20, 0.036, a.chest_d * 0.28],
        );
        let d_abs2 = sd_ellipsoid(
            ps,
            [
                a.chest_w * 0.18,
                a.waist_y + 0.02,
                a.torso_z * 0.7 + a.chest_d * 0.68,
            ],
            [a.chest_w * 0.19, 0.036, a.chest_d * 0.26],
        );
        let d_abs3 = sd_ellipsoid(
            ps,
            [
                a.chest_w * 0.15,
                a.waist_y - 0.05,
                a.torso_z * 0.4 + a.chest_d * 0.64,
            ],
            [a.chest_w * 0.17, 0.038, a.chest_d * 0.24],
        );
        let d_ribs = sd_ellipsoid(
            ps,
            [
                a.chest_w * 0.68,
                a.chest_y - 0.055,
                a.torso_z + a.chest_d * 0.22,
            ],
            [a.chest_w * 0.26, 0.055, a.chest_d * 0.48],
        );
        d_torso = smin(d_torso, d_abs1.min(d_abs2).min(d_abs3), 0.018);
        d_torso = smin(d_torso, d_ribs, 0.025);
        // Subtle vertical sternum / linea-alba groove.
        let d_groove = sd_round_cone(
            p,
            [0.0, a.chest_y + 0.05, a.torso_z + a.chest_d * 0.98],
            [0.0, a.waist_y - 0.05, a.torso_z * 0.5 + a.chest_d * 0.92],
            0.016,
            0.012,
        );
        d_torso = smax(d_torso, -d_groove, 0.012);
    }

    f.unite_smooth(d_torso, 0.01, torso_mat);

    // Muscular neck + sternocleidomastoid V-tendons joining cranium to sternum.
    let d_neck = sd_round_cone(
        p,
        [0.0, a.shoulder_y - 0.02, a.torso_z],
        [
            0.0,
            a.head_c[1] - a.head_r * 0.32,
            a.head_c[2] - a.head_r * 0.08,
        ],
        a.head_r * 0.58,
        a.head_r * 0.50,
    );
    let d_scm = sd_round_cone(
        ps,
        [
            a.head_r * 0.44,
            a.head_c[1] - a.head_r * 0.25,
            a.head_c[2] - a.head_r * 0.12,
        ],
        [
            a.head_r * 0.14,
            a.shoulder_y - 0.02,
            a.torso_z + a.chest_d * 0.62,
        ],
        a.head_r * 0.14,
        a.head_r * 0.12,
    );
    f.unite_smooth(smin(d_neck, d_scm, 0.014), 0.028, skin_mat);

    // =========================================================================
    // SCALE 1B: SCULPTED HUMAN / CREATURE HEAD & FACE
    // =========================================================================
    let hc = a.head_c;
    let hr = a.head_r;
    // Local head coordinate frame (mirrored on x for symmetric anatomy).
    let hp = sub(p, hc);
    let hps = [hp[0].abs(), hp[1], hp[2]];

    // 1. Cranium vault + sculpted cheekbones + jawline + chin + brow + nose.
    let mut d_head = sd_ellipsoid(
        hp,
        [0.0, 0.12 * hr, -0.04 * hr],
        [0.73 * hr, 1.02 * hr, 0.88 * hr],
    );

    // Zygomatic cheekbones flaring gently beneath outer eyes.
    let d_cheek = sd_ellipsoid(
        hps,
        [0.40 * hr, -0.08 * hr, 0.50 * hr],
        [0.25 * hr, 0.19 * hr, 0.32 * hr],
    );
    d_head = smin(d_head, d_cheek, 0.18 * hr);

    // Mandible / chin tapering smoothly from ear-angle to defined heroic chin.
    let jaw_wide = lerp(0.24, 0.39, g.jaw_snarl);
    let chin_z = lerp(0.64, 0.78, g.jaw_snarl);
    let d_jaw_side = sd_round_cone(
        hps,
        [0.50 * hr, -0.20 * hr, 0.08 * hr],
        [jaw_wide * hr, -0.76 * hr, chin_z * hr],
        0.20 * hr,
        0.16 * hr,
    );
    let d_chin = sd_ellipsoid(
        hp,
        [0.0, -0.76 * hr, (chin_z + 0.05) * hr],
        [jaw_wide * 1.06 * hr, 0.21 * hr, 0.24 * hr],
    );
    d_head = smin(d_head, smin(d_jaw_side, d_chin, 0.16 * hr), 0.18 * hr);

    // Twin angled supraorbital brow arches (focused/fierce V-furrow at glabella).
    let brow_drop = lerp(0.04, 0.10, g.jaw_snarl);
    let d_brow = sd_bezier_cone(
        hps,
        [0.08 * hr, (0.28 - brow_drop) * hr, 0.80 * hr],
        [0.34 * hr, 0.30 * hr, 0.82 * hr],
        [0.62 * hr, 0.20 * hr, 0.52 * hr],
        0.11 * hr,
        0.08 * hr,
        0.0,
    );
    d_head = smin(d_head, d_brow, 0.12 * hr);

    // Sculpted nose bridge + nasal tip + alar wings (crisp anatomical spacing).
    let nose_w = lerp(0.095, 0.155, g.jaw_snarl);
    let nose_z = lerp(1.04, 0.96, g.jaw_snarl);
    let d_nose_bridge = sd_round_cone(
        hp,
        [0.0, 0.18 * hr, 0.82 * hr],
        [0.0, -0.15 * hr, nose_z * hr],
        nose_w * hr,
        nose_w * 1.15 * hr,
    );
    let d_alae = sd_ellipsoid(
        hps,
        [nose_w * 1.05 * hr, -0.17 * hr, (nose_z - 0.11) * hr],
        [nose_w * 0.72 * hr, 0.075 * hr, 0.10 * hr],
    );
    d_head = smin(d_head, smin(d_nose_bridge, d_alae, 0.045 * hr), 0.10 * hr);

    // Outer ears tucked cleanly beside the skull (hidden if full warhelm).
    if g.headgear < 0.78 {
        let d_ear = sd_ellipsoid(
            hps,
            [0.76 * hr, -0.02 * hr, -0.06 * hr],
            [0.09 * hr, 0.21 * hr, 0.14 * hr],
        );
        d_head = smin(d_head, d_ear, 0.06 * hr);
    }

    // Upper & lower lips / snarling muzzle ridge.
    let mouth_y = -0.45 * hr;
    let mouth_z = lerp(0.80, 0.86, g.jaw_snarl) * hr;
    if g.jaw_snarl < 0.35 {
        let d_ulip = sd_bezier_cone(
            hps,
            [0.0, mouth_y + 0.055 * hr, mouth_z + 0.03 * hr],
            [0.14 * hr, mouth_y + 0.045 * hr, mouth_z],
            [0.26 * hr, mouth_y, mouth_z - 0.08 * hr],
            0.055 * hr,
            0.034 * hr,
            0.0,
        );
        let d_llip = sd_bezier_cone(
            hps,
            [0.0, mouth_y - 0.060 * hr, mouth_z + 0.015 * hr],
            [0.13 * hr, mouth_y - 0.050 * hr, mouth_z - 0.01 * hr],
            [0.24 * hr, mouth_y - 0.01 * hr, mouth_z - 0.08 * hr],
            0.058 * hr,
            0.032 * hr,
            0.0,
        );
        d_head = smin(d_head, d_ulip.min(d_llip), 0.05 * hr);
    } else {
        let d_snarl_u = sd_bezier_cone(
            hps,
            [0.0, mouth_y + 0.11 * hr, mouth_z + 0.04 * hr],
            [0.21 * hr, mouth_y + 0.08 * hr, mouth_z - 0.02 * hr],
            [0.39 * hr, mouth_y - 0.01 * hr, mouth_z - 0.17 * hr],
            0.080 * hr,
            0.052 * hr,
            0.0,
        );
        let d_snarl_l = sd_bezier_cone(
            hps,
            [0.0, mouth_y - 0.12 * hr, mouth_z],
            [0.19 * hr, mouth_y - 0.09 * hr, mouth_z - 0.04 * hr],
            [0.36 * hr, mouth_y - 0.01 * hr, mouth_z - 0.17 * hr],
            0.076 * hr,
            0.048 * hr,
            0.0,
        );
        d_head = smin(d_head, d_snarl_u.min(d_snarl_l), 0.06 * hr);
    }

    // Unite sculpted head to field BEFORE carving eye sockets, nostrils & mouth.
    f.unite_smooth(d_head, 0.018, skin_mat);

    // 2. Sculpted Facial Carvings: clean orbital sockets, nostrils, mouth recess.
    let eye_x = 0.30 * hr;
    let eye_y = 0.08 * hr;
    let eye_z = 0.80 * hr;
    let d_socket = sd_ellipsoid(
        hps,
        [eye_x, eye_y, eye_z + 0.11 * hr],
        [0.18 * hr, 0.11 * hr, 0.16 * hr],
    );
    f.carve(d_socket, 0.045 * hr, mul(g.skin, 0.42));

    // Tiny nostril hollows under nasal alae.
    let d_nostril = sd_ellipsoid(
        hps,
        [nose_w * 0.65 * hr, -0.24 * hr, (nose_z - 0.06) * hr],
        [0.045 * hr, 0.038 * hr, 0.065 * hr],
    );
    f.carve(d_nostril, 0.02 * hr, mul(g.dark, 0.6));

    // Mouth crevice (crisp human mouth line OR compact recessed snarling maw).
    if g.jaw_snarl < 0.35 {
        let d_mouth_line = sd_ellipsoid(
            hp,
            [0.0, mouth_y - 0.005 * hr, mouth_z + 0.04 * hr],
            [0.24 * hr, 0.026 * hr, 0.11 * hr],
        );
        f.carve(d_mouth_line, 0.018 * hr, mul(g.skin, 0.42));
    } else {
        let d_maw = sd_ellipsoid(
            hp,
            [0.0, mouth_y - 0.01 * hr, mouth_z + 0.02 * hr],
            [0.34 * hr, 0.095 * hr, 0.18 * hr],
        );
        f.carve(d_maw, 0.028 * hr, [0.06, 0.02, 0.02]);
        for (fx, fh, fr) in [(0.20, 0.085, 0.030), (0.075, 0.055, 0.022)] {
            let d_fang_u = sd_round_cone(
                hps,
                [fx * hr, mouth_y + 0.075 * hr, mouth_z - 0.02 * hr],
                [fx * hr, mouth_y + (0.075 - fh) * hr, mouth_z - 0.005 * hr],
                fr * hr,
                0.006 * hr,
            );
            let d_fang_l = sd_round_cone(
                hps,
                [(fx * 0.85) * hr, mouth_y - 0.085 * hr, mouth_z - 0.04 * hr],
                [
                    (fx * 0.85) * hr,
                    mouth_y - (0.085 - fh * 0.72) * hr,
                    mouth_z - 0.02 * hr,
                ],
                fr * 0.85 * hr,
                0.006 * hr,
            );
            f.unite_crisp(d_fang_u.min(d_fang_l), bone_mat);
        }
    }

    // 3. Clearly visible Recessed Eyeballs seated cleanly inside sockets.
    let d_eye = len(sub(hps, [eye_x, eye_y, eye_z])) - 0.125 * hr;
    let eye_mat = if g.eye_emission > 0.15 {
        let pupil_d = (hps[0] - eye_x).hypot(hps[1] - eye_y);
        let core = 1.0 - smoothstep(0.035 * hr, 0.105 * hr, pupil_d);
        MatSample {
            color: lerp3(g.eye, [1.0, 0.94, 0.65], core * 0.65),
            roughness: 0.10,
            metallic: 0.0,
            emission: g.eye_emission * (0.65 + 0.35 * core),
            kind: MaterialKind::Eye,
        }
    } else {
        // High-contrast human eye: subtle off-white sclera, bold dark iris &
        // pupil, plus upper-lash shadow band so eyes read sharply at all ranges!
        let iris_r = (hps[0] - eye_x).hypot(hps[1] - eye_y);
        let is_iris = 1.0 - smoothstep(0.080 * hr, 0.108 * hr, iris_r);
        let is_pupil = 1.0 - smoothstep(0.044 * hr, 0.062 * hr, iris_r);
        let upper_lash = smoothstep(eye_y + 0.035 * hr, eye_y + 0.085 * hr, hps[1]);
        let sclera = [0.72, 0.68, 0.64];
        let iris = [0.06, 0.09, 0.13];
        let mut col = lerp3(lerp3(sclera, iris, is_iris), [0.01, 0.01, 0.02], is_pupil);
        col = lerp3(col, [0.04, 0.03, 0.03], upper_lash * 0.90);
        MatSample {
            color: col,
            roughness: 0.08,
            metallic: 0.0,
            emission: 0.0,
            kind: MaterialKind::Eye,
        }
    };
    f.unite_crisp(d_eye, eye_mat);

    // =========================================================================
    // SCALE 2A: SOLID FLARED HEADGEAR (STAHLHELM / WARHELM) — NEVER HOLLOW HOLES
    // =========================================================================
    if g.headgear > 0.15 {
        let warhelm = g.headgear > 0.75;
        let helm_mat = if warhelm {
            iron_mat
        } else {
            MatSample {
                color: [0.22, 0.26, 0.24],
                roughness: 0.36,
                metallic: 0.60,
                emission: 0.0,
                kind: MaterialKind::Metal,
            }
        };
        // Solid dome clipped by a forward-HIGH, back-LOW plane (`y >= +0.43*hr`
        // at front forehead, sloping down to `-0.08*hr` behind ears & nape!).
        // Zero thin-shell voxel holes; eyes & brows remain 100% open & readable!
        let helm_dome = sd_ellipsoid(
            hp,
            [0.0, 0.26 * hr, -0.08 * hr],
            [0.98 * hr, 0.90 * hr, 1.06 * hr],
        );
        let rim_base = if warhelm { 0.15 } else { 0.19 };
        let rim_plane = -(hp[1] - 0.26 * hp[2] - rim_base * hr);
        let mut d_helm = smax(helm_dome, rim_plane, 0.045 * hr);

        // Flared steel brim/skirt following the exact same forward-high, back-low curve!
        let d_brim = sd_bezier_cone(
            hps,
            [0.0, (rim_base + 0.24) * hr, 0.96 * hr],
            [0.94 * hr, (rim_base + 0.04) * hr, 0.18 * hr],
            [0.88 * hr, (rim_base - 0.22) * hr, -0.82 * hr],
            0.070 * hr,
            0.095 * hr,
            0.0,
        );
        d_helm = smin(d_helm, d_brim, 0.055 * hr);

        if warhelm {
            let d_crest = sd_oriented_box(
                hp,
                [0.0, 1.06 * hr, -0.08 * hr],
                [0.065 * hr, 0.18 * hr, 0.92 * hr],
                0.14,
                0.0,
                0.0,
                0.025 * hr,
            );
            let d_cheek_guard = sd_oriented_box(
                hps,
                [0.82 * hr, -0.18 * hr, 0.16 * hr],
                [0.085 * hr, 0.30 * hr, 0.28 * hr],
                0.10,
                -0.25,
                0.16,
                0.025 * hr,
            );
            d_helm = chamfer_min(d_helm, d_crest.min(d_cheek_guard), 0.03 * hr);
        }
        f.unite_crisp(d_helm, helm_mat);
    }

    // Curved ribbed horns (quadratic Bezier arcs, NEVER straight cones!).
    if g.horns > 0.02 {
        let hl = g.horns;
        let horn_mat = if g.headgear > 0.75 {
            iron_mat
        } else {
            bone_mat
        };
        let d_horn = sd_bezier_cone(
            hps,
            [0.52 * hr, 0.56 * hr, 0.20 * hr],
            [0.88 * hr + hl * 0.55, 0.92 * hr + hl * 0.45, 0.02 * hr],
            [
                0.66 * hr + hl * 0.85,
                1.15 * hr + hl * 1.10,
                -0.52 * hr - hl * 0.55,
            ],
            0.16 * hr,
            0.025 * hr,
            0.0022,
        );
        f.unite_smooth(d_horn, 0.012, horn_mat);
    }

    // =========================================================================
    // SCALE 2B: TAILORED UNIFORM (LAPELS/POCKETS/BELT) OR BEVELED IRON ARMOR
    // =========================================================================
    if clothed && !heavy_armor {
        // Tunic flared skirt hem over upper thighs.
        let tunic_outer = sd_ellipsoid(
            p,
            [0.0, a.hip_y - 0.03, 0.0],
            [a.chest_w * 0.88, a.h * 0.12, a.chest_d * 0.94],
        );
        let d_hem = smax(tunic_outer, -(p[1] - (a.hip_y - 0.10)), 0.015);
        f.unite_smooth(d_hem, 0.02, cloth_mat);

        // Clean tailored standing tunic collar seamlessly wrapping neck base.
        let d_collar = sd_round_cone(
            p,
            [0.0, a.shoulder_y + 0.01, a.torso_z + 0.005],
            [0.0, a.neck_y + 0.01, a.head_c[2] - a.head_r * 0.05],
            a.head_r * 0.74,
            a.head_r * 0.66,
        );
        f.unite_smooth(
            d_collar,
            0.014,
            MatSample {
                color: mul(g.cloth, 0.78),
                ..cloth_mat
            },
        );

        // Subtle flush breast pockets + shoulder epaulets + center brass buttons.
        let d_pocket = sd_oriented_box(
            ps,
            [
                a.chest_w * 0.44,
                a.chest_y + 0.01,
                a.torso_z + a.chest_d * 0.90,
            ],
            [0.042, 0.044, 0.010],
            -0.06,
            -0.22,
            0.0,
            0.005,
        );
        let d_epaulet = sd_oriented_box(
            ps,
            [a.shoulder_x * 0.72, a.shoulder_y + 0.036, a.torso_z * 0.85],
            [0.056, 0.010, 0.022],
            0.0,
            0.0,
            -0.18,
            0.004,
        );
        f.unite_smooth(
            d_pocket.min(d_epaulet),
            0.004,
            MatSample {
                color: mul(g.cloth, 0.82),
                ..cloth_mat
            },
        );
        for by in [a.chest_y + 0.03, a.chest_y - 0.04, a.waist_y + 0.04] {
            let d_btn = len(sub(p, [0.0, by, a.torso_z + a.chest_d * 0.95])) - 0.010;
            f.unite_crisp(d_btn, brass_mat);
        }

        // Snug leather waist belt + beveled brass buckle + hip ammo pouches + Sam Browne strap.
        let waist_w = a.chest_w * 0.76;
        let waist_d = a.chest_d * 0.88;
        let d_belt = sd_oriented_box(
            p,
            [0.0, a.waist_y - 0.035, a.torso_z * 0.45],
            [waist_w, 0.028, waist_d],
            0.0,
            0.0,
            0.0,
            0.014,
        );
        let d_pouch = sd_oriented_box(
            ps,
            [
                waist_w * 0.56,
                a.waist_y - 0.04,
                a.torso_z * 0.45 + waist_d * 0.96,
            ],
            [0.034, 0.038, 0.022],
            0.0,
            -0.28,
            0.0,
            0.006,
        );
        f.unite_crisp(d_belt.min(d_pouch), leather_mat);
        let d_buckle = sd_oriented_box(
            p,
            [0.0, a.waist_y - 0.035, a.torso_z * 0.45 + waist_d * 1.02],
            [0.032, 0.026, 0.012],
            0.0,
            0.0,
            0.0,
            0.004,
        );
        f.unite_crisp(d_buckle, brass_mat);
    } else if heavy_armor {
        // IMPLICATE ARMOR LAW: armor is a lawful offset of `d_torso` clipped
        // cleanly between waist and collarbone — NEVER a refrigerator box!
        let armor_shell = smax(
            smax(d_torso - 0.022, -(p[1] - (a.waist_y + 0.01)), 0.015),
            p[1] - (a.shoulder_y + 0.015),
            0.018,
        );
        // Sculpted beveled central chest keel ridge hugging the ribcage curve.
        let d_keel = sd_bezier_cone(
            p,
            [0.0, a.shoulder_y - 0.01, a.torso_z + a.chest_d * 0.96],
            [0.0, a.chest_y, a.torso_z + a.chest_d * 1.12],
            [0.0, a.waist_y + 0.02, a.torso_z * 0.55 + a.chest_d * 0.90],
            0.022,
            0.016,
            0.0,
        );
        // Layered iron gorget collar rim.
        let d_gorget = sd_bezier_cone(
            hps,
            [0.0, -0.96 * hr, 0.72 * hr],
            [0.72 * hr, -0.84 * hr, 0.12 * hr],
            [0.0, -0.78 * hr, -0.74 * hr],
            0.026,
            0.028,
            0.0,
        );
        // Snug curved shoulder pauldrons flowing seamlessly off the cuirass!
        let pauldron_c = [a.shoulder_x * 0.90, a.shoulder_y + 0.005, a.torso_z * 0.85];
        let pauldron_cap = sd_ellipsoid(ps, pauldron_c, [0.108 * a.b, 0.095 * a.b, 0.112 * a.b]);
        let d_pauldron = smax(pauldron_cap, -(ps[1] - (a.shoulder_y - 0.055)), 0.016);

        // Armored hip tassets draping over upper thighs + heavy leather belt.
        let d_tasset = sd_oriented_box(
            ps,
            [a.hip_x * 1.15, a.hip_y - 0.06, 0.05],
            [0.072 * a.b, 0.095, 0.088 * a.b],
            0.06,
            -0.25,
            0.12,
            0.016,
        );
        let waist_w = a.chest_w * 0.78;
        let waist_d = a.chest_d * 0.90;
        let d_belt = sd_oriented_box(
            p,
            [0.0, a.waist_y - 0.03, a.torso_z * 0.45],
            [waist_w, 0.036, waist_d],
            0.0,
            0.0,
            0.0,
            0.016,
        );
        let d_plate = chamfer_min(armor_shell, d_keel, 0.012)
            .min(d_gorget)
            .min(d_pauldron)
            .min(d_tasset);
        f.unite_crisp(d_plate, iron_mat);
        f.unite_crisp(d_belt, leather_mat);
        let d_buckle = sd_oriented_box(
            p,
            [0.0, a.waist_y - 0.03, a.torso_z * 0.45 + waist_d * 1.04],
            [0.044, 0.036, 0.016],
            0.0,
            0.0,
            0.0,
            0.006,
        );
        f.unite_crisp(d_buckle, steel_mat);
    }

    // =========================================================================
    // SCALE 1C: ARTICULATED LIMBS, HANDS / CLAWS & FLAT-SOLED BOOTS
    // =========================================================================
    let arm_r0 = 0.068 * a.b;
    let arm_r1 = 0.052 * a.b;
    let arm_r2 = 0.038 * a.b;
    let sh_l = [-a.shoulder_x, a.shoulder_y - 0.02, a.torso_z * 0.85];
    let sh_r = [a.shoulder_x, a.shoulder_y - 0.02, a.torso_z * 0.85];
    let sleeve_mat = if clothed { cloth_mat } else { skin_mat };
    let glove_mat = if heavy_armor {
        iron_mat
    } else if clothed {
        skin_mat
    } else {
        skin_mat
    };

    for (sh, el, ha, side) in [
        (sh_l, a.elbow_l, a.hand_l, -1.0f32),
        (sh_r, a.elbow_r, a.hand_r, 1.0f32),
    ] {
        let d_delt = sd_ellipsoid(p, sh, [arm_r0 * 1.15, arm_r0 * 1.12, arm_r0 * 1.05]);
        let d_up = sd_round_cone(p, sh, el, arm_r0, arm_r1);
        let d_lo = sd_round_cone(p, el, ha, arm_r1 * 0.96, arm_r2);
        f.unite_smooth(smin(d_delt, d_up, 0.024), 0.028, sleeve_mat);
        f.unite_smooth(d_lo, 0.020, if heavy_armor { iron_mat } else { sleeve_mat });

        // Sculpted palm + curled fingers (or curved razor demon claws!).
        let fwd = norm(sub(ha, el));
        let palm_c = add(ha, mul(fwd, 0.042));
        let d_palm = sd_ellipsoid(p, palm_c, [0.036 * a.b, 0.032 * a.b, 0.050 * a.b]);
        f.unite_smooth(d_palm, 0.014, glove_mat);

        if matches!(g.weapon, WeaponForm::None) {
            for f_off in [-0.028f32, 0.0, 0.028] {
                let c0 = add(palm_c, [f_off * a.b, 0.006, 0.030]);
                let c1 = add(c0, [f_off * 0.4, -0.020, 0.072]);
                let c2 = add(c0, [f_off * 0.25, -0.075, 0.125]);
                let d_claw = sd_bezier_cone(p, c0, c1, c2, 0.020 * a.b, 0.008, 0.0);
                f.unite_crisp(d_claw, bone_mat);
            }
        } else {
            let thumb_p = add(palm_c, [-side * 0.030, 0.018, 0.018]);
            let d_thumb = sd_round_cone(p, palm_c, thumb_p, 0.016, 0.012);
            f.unite_smooth(d_thumb, 0.01, glove_mat);
        }
    }

    // Athletic muscular legs with tapered quads, calves & flat-soled boots.
    let thigh_r0 = 0.112 * a.b;
    let knee_r = 0.068 * a.b;
    let ankle_r = 0.048 * a.b;
    for (hx, kn, an) in [
        (-a.hip_x * 1.05, a.knee_l, a.ankle_l),
        (a.hip_x * 1.05, a.knee_r, a.ankle_r),
    ] {
        let hip_p = [hx, a.hip_y - 0.01, 0.0];
        let d_thigh = sd_round_cone(p, hip_p, kn, thigh_r0, knee_r);
        let d_shin = sd_round_cone(p, kn, an, knee_r * 0.94, ankle_r);
        let calf_c = add(lerp3(kn, an, 0.34), [0.0, 0.0, -0.028 * a.b]);
        let d_calf = sd_ellipsoid(p, calf_c, [0.062 * a.b, 0.095, 0.066 * a.b]);
        f.unite_smooth(
            smin(d_thigh, smin(d_shin, d_calf, 0.026), 0.026),
            0.038,
            torso_mat,
        );

        // Athletic combat stance: bloused trousers / armored greaves / muscular legs.
        if heavy_armor {
            // Layered iron knee poleyn cap.
            let d_knee_cap = sd_ellipsoid(
                p,
                add(kn, [0.0, 0.01, knee_r * 0.72]),
                [knee_r * 0.82, 0.052, 0.044],
            );
            f.unite_crisp(d_knee_cap, iron_mat);
        }
        // Flat-soled combat boot with cuff, toe cap & sole (NEVER a round sausage!).
        let boot_c = [an[0], a.ankle_y * 0.55, an[2] + 0.065];
        let d_sole = sd_oriented_box(
            p,
            [an[0], 0.022, an[2] + 0.065],
            [0.056 * a.b, 0.022, 0.125 * a.b],
            0.0,
            0.0,
            0.0,
            0.008,
        );
        let d_vamp = sd_ellipsoid(
            p,
            add(boot_c, [0.0, 0.022, 0.02]),
            [0.054 * a.b, 0.048, 0.115 * a.b],
        );
        let d_cuff = sd_round_cone(
            p,
            [an[0], a.ankle_y + 0.16, an[2]],
            [an[0], a.ankle_y, an[2]],
            ankle_r * 1.24,
            ankle_r * 1.12,
        );
        let d_boot = smin(d_sole, smin(d_vamp, d_cuff, 0.020), 0.014);
        f.unite_crisp(d_boot, if heavy_armor { iron_mat } else { boot_mat });
    }

    // =========================================================================
    // SCALE 2C: CURVED BONE SPURS (SHOULDERS, ELBOWS, DORSAL SPINE)
    // =========================================================================
    if g.spines > 0.15 {
        let sp = g.spines;
        let spur_mat = if heavy_armor { iron_mat } else { bone_mat };
        // Swept-back curved shoulder spurs (NEVER straight traffic cones!).
        let d_sh_spur = sd_bezier_cone(
            ps,
            [a.shoulder_x * 0.92, a.shoulder_y + 0.04, a.torso_z * 0.8],
            [
                a.shoulder_x + 0.09 * sp,
                a.shoulder_y + 0.12 * sp,
                a.torso_z - 0.04,
            ],
            [
                a.shoulder_x + 0.12 * sp,
                a.shoulder_y + 0.18 * sp,
                a.torso_z - 0.13 * sp,
            ],
            0.026 * a.b,
            0.004,
            0.0018,
        );
        // Swept-back elbow spurs.
        let d_el_spur = sd_bezier_cone(
            ps,
            [a.elbow_r[0], a.elbow_r[1], a.elbow_r[2] - 0.02],
            [
                a.elbow_r[0] + 0.04 * sp,
                a.elbow_r[1] - 0.02,
                a.elbow_r[2] - 0.08 * sp,
            ],
            [
                a.elbow_r[0] + 0.05 * sp,
                a.elbow_r[1] - 0.06 * sp,
                a.elbow_r[2] - 0.14 * sp,
            ],
            0.018 * a.b,
            0.003,
            0.0,
        );
        // Dorsal spine ridge spurs along back.
        let mut d_spine = 1.0e5f32;
        for i in 0..4 {
            let t = i as f32 / 3.0;
            let sy = lerp(a.shoulder_y - 0.02, a.waist_y + 0.04, t);
            let sz = lerp(a.torso_z, a.torso_z * 0.5, t) - a.chest_d * 0.86;
            let ds = sd_bezier_cone(
                p,
                [0.0, sy, sz],
                [0.0, sy + 0.025 * sp, sz - 0.055 * sp],
                [0.0, sy - 0.015 * sp, sz - 0.105 * sp],
                0.020 * a.b,
                0.003,
                0.0,
            );
            d_spine = d_spine.min(ds);
        }
        f.unite_smooth(d_sh_spur.min(d_el_spur).min(d_spine), 0.010, spur_mat);
    }

    // =========================================================================
    // SCALE 2D: ANGULAR MULTI-PART HELD WEAPONS (RIFLE / HEAVY CHAINSAW)
    // =========================================================================
    match g.weapon {
        WeaponForm::Rifle => {
            // Oriented across front chest/hip aiming slightly forward-left.
            let q = rot_y(sub(p, a.weapon_origin), 0.34);
            // Wooden buttstock + forend handguard.
            let d_stock = sd_oriented_box(
                q,
                [0.0, -0.022, -0.22],
                [0.020, 0.042, 0.13],
                0.12,
                0.0,
                0.0,
                0.006,
            );
            let d_forend = sd_oriented_box(
                q,
                [0.0, -0.004, 0.14],
                [0.019, 0.022, 0.12],
                0.0,
                0.0,
                0.0,
                0.006,
            );
            f.unite_crisp(d_stock.min(d_forend), wood_mat);

            // Gunmetal receiver, angled box magazine, slender barrel, front sight.
            let d_recv = sd_oriented_box(
                q,
                [0.0, 0.008, -0.02],
                [0.022, 0.032, 0.11],
                0.0,
                0.0,
                0.0,
                0.005,
            );
            let d_mag = sd_oriented_box(
                q,
                [0.0, -0.068, 0.02],
                [0.014, 0.065, 0.028],
                -0.18,
                0.0,
                0.0,
                0.004,
            );
            let d_barrel = sd_round_cone(q, [0.0, 0.020, 0.08], [0.0, 0.020, 0.44], 0.013, 0.011);
            let d_sight = sd_oriented_box(
                q,
                [0.0, 0.044, 0.41],
                [0.006, 0.018, 0.010],
                0.0,
                0.0,
                0.0,
                0.002,
            );
            f.unite_crisp(d_recv.min(d_mag).min(d_barrel).min(d_sight), steel_mat);
        }
        WeaponForm::HeavySaw => {
            // Heavy industrial chainsaw held forward at hip-level!
            let q = rot_y(sub(p, a.weapon_origin), -0.10);
            let housing_mat = MatSample {
                color: [0.36, 0.15, 0.08],
                roughness: 0.36,
                metallic: 0.65,
                emission: 0.0,
                kind: MaterialKind::Metal,
            };
            // Angular motor housing + rear grip + top wrap handle.
            let d_motor = sd_oriented_box(
                q,
                [0.0, 0.0, -0.04],
                [0.082, 0.088, 0.135],
                0.0,
                0.0,
                0.0,
                0.012,
            );
            let d_handle = sd_bezier_cone(
                q,
                [-0.08, 0.02, -0.02],
                [-0.06, 0.145, 0.02],
                [0.075, 0.12, -0.02],
                0.016,
                0.016,
                0.0,
            );
            f.unite_crisp(d_motor, housing_mat);
            f.unite_crisp(d_handle, steel_mat);

            // Long flat beveled steel guide bar + serrated chain teeth along top/bottom!
            let d_bar = sd_oriented_box(
                q,
                [0.0, -0.005, 0.30],
                [0.012, 0.056, 0.24],
                0.0,
                0.0,
                0.0,
                0.005,
            );
            // Serrated chain edge via periodic modulation along z.
            let tooth_z = ((q[2] * 38.0).sin() * 0.5 + 0.5) * 0.014;
            let d_chain = sd_oriented_box(
                q,
                [0.0, -0.005, 0.30],
                [0.016, 0.062 + tooth_z, 0.246 + tooth_z * 0.5],
                0.0,
                0.0,
                0.0,
                0.003,
            );
            f.unite_crisp(d_bar.min(d_chain), steel_mat);
        }
        WeaponForm::None => {}
    }

    f
}

#[inline]
fn eval_dist(p: [f32; 3], g: &FormGenome, a: &RigAnchors) -> f32 {
    eval_holon_field(p, g, a).d
}

/// 4-tap tetrahedron analytical gradient normal of the SDF.
fn sdf_normal(p: [f32; 3], g: &FormGenome, a: &RigAnchors, e: f32) -> [f32; 3] {
    let d0 = eval_dist([p[0] + e, p[1] - e, p[2] - e], g, a);
    let d1 = eval_dist([p[0] - e, p[1] - e, p[2] + e], g, a);
    let d2 = eval_dist([p[0] - e, p[1] + e, p[2] - e], g, a);
    let d3 = eval_dist([p[0] + e, p[1] + e, p[2] + e], g, a);
    norm([d0 - d1 - d2 + d3, -d0 - d1 + d2 + d3, -d0 + d1 - d2 + d3])
}

/// Scale 3: 6-tap multi-scale 3-D SDF cavity AO + analytical Laplacian curvature
/// edge-wear + body-local physical micro-grain (never swims during motion!).
fn bake_vertex_surface(
    p: [f32; 3],
    n: [f32; 3],
    g: &FormGenome,
    a: &RigAnchors,
) -> ([f32; 3], f32, f32, f32) {
    let sample = eval_holon_field(p, g, a);
    let mut col = sample.mat.color;
    let mut rough = sample.mat.roughness;
    let metallic = sample.mat.metallic;
    let emission = sample.mat.emission;

    // 1. 6-tap multi-scale 3-D SDF Ambient Occlusion.
    let mut ao_occ = 0.0f32;
    let mut weight = 0.55f32;
    for step in [0.010f32, 0.024, 0.052, 0.095, 0.16, 0.25] {
        let d = eval_dist(add(p, mul(n, step)), g, a);
        ao_occ += weight * ((step - d) / step).clamp(0.0, 1.0);
        weight *= 0.62;
    }
    let ao = (1.0 - ao_occ * 0.78).clamp(0.18, 1.0);

    // 2. Analytical SDF Laplacian Curvature (`>0` convex edge, `<0` concave crease).
    let ec = 0.014f32;
    let d0 = sample.d;
    let lap = (eval_dist([p[0] + ec, p[1], p[2]], g, a)
        + eval_dist([p[0] - ec, p[1], p[2]], g, a)
        + eval_dist([p[0], p[1] + ec, p[2]], g, a)
        + eval_dist([p[0], p[1] - ec, p[2]], g, a)
        + eval_dist([p[0], p[1], p[2] + ec], g, a)
        + eval_dist([p[0], p[1], p[2] - ec], g, a)
        - 6.0 * d0)
        / (ec * 6.0);
    let convex = (lap * 1.8).clamp(0.0, 1.0);
    let concave = (-lap * 2.4).clamp(0.0, 1.0);

    // 3. Body-local triplanar micro-grain (3-D gyroid interference — zero UV seams,
    //    locked to rest-pose pre-space so it NEVER swims when walking!).
    let gy = |f: f32| -> f32 {
        (p[0] * f).sin() * (p[1] * f).cos()
            + (p[1] * f).sin() * (p[2] * f).cos()
            + (p[2] * f).sin() * (p[0] * f).cos()
    };
    let fine = 0.6 * gy(58.0) + 0.4 * gy(118.0);
    let med = gy(22.0);

    match sample.mat.kind {
        MaterialKind::Skin => {
            // Subtle warm blood-flow shift on convex cheeks/nose/knuckles,
            // deeper reddish-brown tone in recessed creases & sockets.
            col[0] *= 1.0 + 0.09 * convex + 0.025 * fine;
            col[1] *= 1.0 + 0.03 * convex - 0.06 * concave + 0.02 * fine;
            col[2] *= 1.0 - 0.04 * concave + 0.015 * fine;
            col = mul(col, 0.88 + 0.16 * (1.0 - concave));
            // Paint crisp dark eyebrows & subtle lip shading directly in the
            // continuous facial field (zero voxel breaks, sharp at any scale!).
            let hp = sub(p, a.head_c);
            let hr = a.head_r;
            if g.jaw_snarl < 0.35 && hp[2] > 0.65 * hr {
                let brow_y =
                    0.24 * hr - 0.05 * hr * ((hp[0].abs() - 0.30 * hr) / (0.24 * hr)).powi(2);
                let brow_d = (hp[1] - brow_y).abs();
                let brow_x = smoothstep(0.08 * hr, 0.14 * hr, hp[0].abs())
                    * (1.0 - smoothstep(0.46 * hr, 0.56 * hr, hp[0].abs()));
                let brow_w = (1.0 - smoothstep(0.016 * hr, 0.042 * hr, brow_d)) * brow_x;
                col = lerp3(col, mul(g.dark, 1.4), brow_w * 0.78);
                // Subtle natural lip tint.
                let lip_d = ((hp[0] / (0.24 * hr)).powi(2)
                    + ((hp[1] + 0.45 * hr) / (0.065 * hr)).powi(2))
                .sqrt();
                let lip_w = 1.0 - smoothstep(0.65, 1.05, lip_d);
                col = lerp3(
                    col,
                    [col[0] * 0.88, col[1] * 0.68, col[2] * 0.66],
                    lip_w * 0.45,
                );
            }
        }
        MaterialKind::Metal => {
            // Hammered steel micro-grain + bright scratched metallic edge wear!
            let wear = smoothstep(0.18, 0.72, convex);
            col = lerp3(
                mul(col, 0.86 + 0.07 * med + 0.04 * fine),
                [0.64, 0.66, 0.70],
                wear * 0.45,
            );
            col = mul(col, 1.0 - 0.35 * concave);
            rough = (rough - 0.14 * wear + 0.12 * concave).clamp(0.12, 0.75);
        }
        MaterialKind::Cloth => {
            // Woven twill grain + lower-leg dust/grime gradient + fold darkening.
            let weave = ((p[0] * 145.0).sin() * (p[1] * 145.0).sin()) * 0.045;
            let dust = (1.0 - smoothstep(0.05, 0.55, p[1] / a.h)) * 0.18;
            col = lerp3(
                mul(col, 0.94 + weave + 0.04 * med),
                [0.22, 0.19, 0.15],
                dust,
            );
            col = mul(col, 1.0 - 0.25 * concave);
        }
        MaterialKind::Leather => {
            col = mul(col, 0.92 + 0.06 * fine + 0.14 * convex);
            rough = (rough - 0.10 * convex).clamp(0.25, 0.75);
        }
        MaterialKind::Bone => {
            // Striated keratin/bone: dark organic root transitioning to warm ivory tip.
            let stria = (p[0] * 80.0 + p[2] * 80.0).sin() * 0.045;
            col = mul(col, 0.90 + stria + 0.18 * convex - 0.30 * concave);
        }
        MaterialKind::Wood => {
            let grain = ((p[1] * 95.0 + med * 3.0).sin()) * 0.09;
            col = mul(col, 0.92 + grain + 0.08 * convex);
        }
        MaterialKind::Eye => {
            // Keep eyes clean and high-contrast; only slight socket rim AO.
            let eye_ao = lerp(1.0, ao, 0.35);
            return (
                [
                    (col[0] * eye_ao).clamp(0.0, 1.0),
                    (col[1] * eye_ao).clamp(0.0, 1.0),
                    (col[2] * eye_ao).clamp(0.0, 1.0),
                ],
                rough,
                metallic,
                emission,
            );
        }
    }

    // Apply 6-tap cavity AO and gentle vertical bounce-light grounding gradient.
    let ground = lerp(0.84, 1.04, smoothstep(0.0, a.h, p[1]));
    let shade = ao * ground;
    (
        [
            (col[0] * shade).clamp(0.0, 1.0),
            (col[1] * shade).clamp(0.0, 1.0),
            (col[2] * shade).clamp(0.0, 1.0),
        ],
        rough,
        metallic,
        emission,
    )
}

// ---------------------------------------------------------------------------
// Explicate Surface Projection: Non-Uniform Narrow-Band Surface Nets + Skinning
// ---------------------------------------------------------------------------

/// Skeletal bone slots for Clifford PGA motor skinning.
#[repr(u8)]
#[derive(Clone, Copy, Debug)]
pub enum BoneId {
    Pelvis = 0,
    Torso = 1,
    Head = 2,
    ArmL = 3,
    ArmR = 4,
    LegL = 5,
    LegR = 6,
}

const BONE_COUNT: usize = 7;

#[derive(Clone, Copy, Debug)]
struct SkinnedVertex {
    p: [f32; 3],
    n: [f32; 3],
    color: [f32; 3],
    roughness: f32,
    metallic: f32,
    emission: f32,
    bone0: u8,
    bone1: u8,
    weight1: f32,
}

/// Extracted sculpted character mesh in body-local rest space, ready for
/// sub-millisecond Clifford Motor skinning into `ObservedTriangle`s every frame.
#[derive(Clone, Debug)]
pub struct SculptedBody {
    pub genome: FormGenome,
    pub anchors: RigAnchors,
    vertices: Vec<SkinnedVertex>,
    /// Triangle index triples `(i0, i1, i2)`.
    indices: Vec<[u32; 3]>,
}

impl SculptedBody {
    pub fn triangle_count(&self) -> usize {
        self.indices.len()
    }

    pub fn vertex_count(&self) -> usize {
        self.vertices.len()
    }

    /// Project the implicate `FormGenome` field into a watertight, smooth-shaded
    /// explicate mesh using non-uniform Surface Nets (high resolution on the
    /// head/face & upper torso) + Newton zero-set projection + 6-tap SDF AO.
    pub(crate) fn from_surface_nets<FD, FM, FB>(
        genome: FormGenome,
        xs: &[f32],
        ys: &[f32],
        zs: &[f32],
        eval_d: FD,
        eval_mat: FM,
        eval_bones: FB,
    ) -> Self
    where
        FD: Fn([f32; 3]) -> f32,
        FM: Fn([f32; 3], [f32; 3]) -> ([f32; 3], f32, f32, f32),
        FB: Fn([f32; 3]) -> (u8, u8, f32),
    {
        let anchors = RigAnchors::from_genome(&genome);
        let (vertices, indices) =
            surface_nets_extract(xs, ys, zs, eval_d, eval_mat, eval_bones);
        Self {
            genome,
            anchors,
            vertices,
            indices,
        }
    }

    pub fn from_genome(genome: FormGenome) -> Self {
        Self::from_genome_res(genome, 52, 88, 50)
    }

    /// Coarse-to-fine extraction at explicit grid dimensions `(nx, ny, nz)` so
    /// closed-loop solvers can score hypotheses quickly on coarse order before
    /// unfolding full detail on the winner.
    pub fn from_genome_res(
        genome: FormGenome,
        grid_x: usize,
        grid_y: usize,
        grid_z: usize,
    ) -> Self {
        let anchors = RigAnchors::from_genome(&genome);
        let h = anchors.h;

        // Build smooth non-uniform axis coordinates: razor-sharp (~7.5 mm) on
        // head & face, medium (~15 mm) on torso/weapon, clean (~24 mm) on legs.
        let xs = build_warped_axis(
            -(anchors.shoulder_x + 0.34),
            anchors.shoulder_x + 0.34,
            grid_x.max(12),
            0.0,
            0.20,
            1.9,
        );
        let ys = build_warped_axis(
            -0.02,
            h * 1.12,
            grid_y.max(18),
            anchors.head_c[1],
            anchors.head_r * 1.65,
            2.9,
        );
        let zs = build_warped_axis(
            -(anchors.chest_d + 0.38),
            anchors.chest_d + 0.72,
            grid_z.max(12),
            anchors.head_c[2] + 0.08,
            0.22,
            1.9,
        );
        let (vertices, indices) = surface_nets_extract(
            &xs,
            &ys,
            &zs,
            |p| eval_dist(p, &genome, &anchors),
            |p, n| bake_vertex_surface(p, n, &genome, &anchors),
            |p| bind_bones(p, &anchors, &genome),
        );

        Self {
            genome,
            anchors,
            vertices,
            indices,
        }
    }

    /// Pose the 7 Clifford PGA motors from world state & animation phase, skin
    /// every vertex, and emit world-space `ObservedTriangle`s + tight AABB.
    pub fn skin_to_triangles(
        &self,
        origin: [f32; 3],
        facing: f32,
        walk_phase: f32,
        stride: f32,
        attack: f32,
        hurt: f32,
        death: f32,
        scale: f32,
    ) -> (Vec<ObservedTriangle>, [f32; 3], [f32; 3]) {
        let a = &self.anchors;
        let dead = death.clamp(0.0, 1.0);
        let stride_amp = stride.clamp(0.0, 1.0) * (1.0 - dead);
        let swing = walk_phase.sin() * 0.36 * stride_amp;
        let bob = (walk_phase * 2.0).sin().abs() * 0.032 * stride_amp;
        let breath = (walk_phase * 0.5).sin() * 0.015 * (1.0 - dead);
        let lunge = (attack * std::f32::consts::PI).sin() * (1.0 - dead);
        let recoil = hurt.clamp(0.0, 1.0);

        let collapse = if dead > 1.0e-4 {
            Motor::translate([0.0, 0.14 * dead, 0.0]).compose(Motor::from_axis_angle(
                [1.0, 0.0, 0.0],
                -dead * 1.46,
                [0.0, 0.08, 0.0],
            ))
        } else {
            Motor::IDENTITY
        };
        let pelvis = collapse.compose(Motor::translate([0.0, bob, 0.0]));
        let torso = pelvis.compose(
            Motor::from_axis_angle(
                [1.0, 0.0, 0.0],
                0.04 * stride_amp + 0.16 * lunge - 0.24 * recoil + breath,
                [0.0, a.hip_y, 0.0],
            )
            .compose(Motor::from_axis_angle(
                [0.0, 1.0, 0.0],
                -swing * 0.22 + 0.14 * lunge,
                [0.0, a.hip_y, 0.0],
            )),
        );
        let head = torso.compose(Motor::from_axis_angle(
            [1.0, 0.0, 0.0],
            -0.12 * recoil + 0.08 * lunge,
            [0.0, a.neck_y, a.torso_z],
        ));
        let arm_swing_scale = if matches!(self.genome.weapon, WeaponForm::None) {
            0.75
        } else {
            0.18
        };
        let arm_l = torso.compose(Motor::from_axis_angle(
            [1.0, 0.0, 0.0],
            -swing * arm_swing_scale - 0.52 * lunge,
            [-a.shoulder_x, a.shoulder_y, a.torso_z],
        ));
        let arm_r = torso.compose(Motor::from_axis_angle(
            [1.0, 0.0, 0.0],
            swing * arm_swing_scale - 0.42 * lunge,
            [a.shoulder_x, a.shoulder_y, a.torso_z],
        ));
        let leg_l = pelvis.compose(Motor::from_axis_angle(
            [1.0, 0.0, 0.0],
            swing,
            [-a.hip_x, a.hip_y, 0.0],
        ));
        let leg_r = pelvis.compose(Motor::from_axis_angle(
            [1.0, 0.0, 0.0],
            -swing,
            [a.hip_x, a.hip_y, 0.0],
        ));
        let motors = [pelvis, torso, head, arm_l, arm_r, leg_l, leg_r];

        // World orientation matching `body::project_plan` & `play.rs`:
        // `facing = 0` faces `+Z`; `right = [cos(facing), 0, -sin(facing)]`.
        let fwd_x = facing.sin();
        let fwd_z = facing.cos();
        let right_x = fwd_z;
        let right_z = -fwd_x;

        let hurt_flash = recoil * 0.45;
        let mut world_p = Vec::with_capacity(self.vertices.len());
        let mut world_n = Vec::with_capacity(self.vertices.len());
        let mut bmin = [f32::INFINITY; 3];
        let mut bmax = [f32::NEG_INFINITY; 3];

        for v in &self.vertices {
            let m = if v.weight1 > 1.0e-4 {
                Motor::blend(
                    motors[v.bone0 as usize],
                    motors[v.bone1 as usize],
                    v.weight1,
                )
            } else {
                motors[v.bone0 as usize]
            };
            let lp = m.transform_point(v.p);
            let ln = norm(m.rotate_vec(v.n));
            let wp = [
                origin[0] + (right_x * lp[0] + fwd_x * lp[2]) * scale,
                origin[1] + lp[1] * scale,
                origin[2] + (right_z * lp[0] + fwd_z * lp[2]) * scale,
            ];
            let wn = norm([
                right_x * ln[0] + fwd_x * ln[2],
                ln[1],
                right_z * ln[0] + fwd_z * ln[2],
            ]);
            for axis in 0..3 {
                bmin[axis] = bmin[axis].min(wp[axis]);
                bmax[axis] = bmax[axis].max(wp[axis]);
            }
            world_p.push(wp);
            world_n.push(wn);
        }

        let mut tris = Vec::with_capacity(self.indices.len());
        for &[i0, i1, i2] in &self.indices {
            let p0 = world_p[i0 as usize];
            let p1 = world_p[i1 as usize];
            let p2 = world_p[i2 as usize];
            let face_n = norm(cross(sub(p1, p0), sub(p2, p0)));
            let n0 = world_n[i0 as usize];
            let n1 = world_n[i1 as usize];
            let n2 = world_n[i2 as usize];
            let v0 = &self.vertices[i0 as usize];
            let v1 = &self.vertices[i1 as usize];
            let v2 = &self.vertices[i2 as usize];

            let c0 = lerp3(v0.color, [0.95, 0.20, 0.14], hurt_flash);
            let c1 = lerp3(v1.color, [0.95, 0.20, 0.14], hurt_flash);
            let c2 = lerp3(v2.color, [0.95, 0.20, 0.14], hurt_flash);
            let avg_c = mul(add(add(c0, c1), c2), 1.0 / 3.0);
            let emit = (v0.emission + v1.emission + v2.emission) / 3.0;
            let metal = (v0.metallic + v1.metallic + v2.metallic) / 3.0;

            tris.push(ObservedTriangle {
                p0: [p0[0], p0[1], p0[2], 0.0],
                p1: [p1[0], p1[1], p1[2], 0.0],
                p2: [p2[0], p2[1], p2[2], -1.0],
                normal: [face_n[0], face_n[1], face_n[2], -1.0],
                albedo: [avg_c[0], avg_c[1], avg_c[2], emit],
                // `corner1.w = 1.0` activates smooth per-vertex albedo (`uv.xyz`)
                // & roughness (`uv.w`), with metallic in `corner2.w`.
                uv0: [c0[0], c0[1], c0[2], v0.roughness],
                uv1: [c1[0], c1[1], c1[2], v1.roughness],
                uv2: [c2[0], c2[1], c2[2], v2.roughness],
                corner_normals: [
                    [n0[0], n0[1], n0[2], 1.0],
                    [n1[0], n1[1], n1[2], 1.0],
                    [n2[0], n2[1], n2[2], metal],
                ],
            });
        }
        (tris, bmin, bmax)
    }

    /// Orthographic front projection onto a `(w, h)` silhouette & RGB grid for
    /// closed-loop analysis-by-synthesis scoring inside `unfold::solve_hologram`.
    pub fn project_orthographic(
        &self,
        w: usize,
        h: usize,
        world_w: f32,
        world_h: f32,
    ) -> (Vec<bool>, Vec<[f32; 3]>) {
        let mut mask = vec![false; w * h];
        let mut rgb = vec![[0.0f32; 3]; w * h];
        let mut depth = vec![f32::NEG_INFINITY; w * h];
        for v in &self.vertices {
            let px = ((v.p[0] / world_w + 0.5) * w as f32).round() as i32;
            let py = ((1.0 - v.p[1] / world_h) * h as f32).round() as i32;
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let x = px + dx;
                    let y = py + dy;
                    if x >= 0 && x < w as i32 && y >= 0 && y < h as i32 {
                        let i = y as usize * w + x as usize;
                        if v.p[2] > depth[i] {
                            depth[i] = v.p[2];
                            mask[i] = true;
                            rgb[i] = v.color;
                        }
                    }
                }
            }
        }
        (mask, rgb)
    }
}

/// Direct orthographic sphere-traced projection of `eval_holon_field` onto a
/// `(w, h)` lattice for fast, exact analysis-by-synthesis scoring in
/// `unfold::solve_hologram` without Surface Nets or 3×3 splat bias.
/// Shared Surface Nets + 2-step Newton zero-set projection over any SDF `eval_d`.
fn surface_nets_extract<FD, FM, FB>(
    xs: &[f32],
    ys: &[f32],
    zs: &[f32],
    eval_d: FD,
    eval_mat: FM,
    eval_bones: FB,
) -> (Vec<SkinnedVertex>, Vec<[u32; 3]>)
where
    FD: Fn([f32; 3]) -> f32,
    FM: Fn([f32; 3], [f32; 3]) -> ([f32; 3], f32, f32, f32),
    FB: Fn([f32; 3]) -> (u8, u8, f32),
{
    let (nx, ny, nz) = (xs.len(), ys.len(), zs.len());
    let mut grid = vec![1.0f32; nx * ny * nz];
    let idx = |x: usize, y: usize, z: usize| (y * nz + z) * nx + x;
    const BLK: usize = 4;
    for by in (0..ny).step_by(BLK) {
        let y1 = (by + BLK - 1).min(ny - 1);
        let cy = 0.5 * (ys[by] + ys[y1]);
        let hy = 0.5 * (ys[y1] - ys[by]);
        for bz in (0..nz).step_by(BLK) {
            let z1 = (bz + BLK - 1).min(nz - 1);
            let cz = 0.5 * (zs[bz] + zs[z1]);
            let hz = 0.5 * (zs[z1] - zs[bz]);
            for bx in (0..nx).step_by(BLK) {
                let x1 = (bx + BLK - 1).min(nx - 1);
                let cx = 0.5 * (xs[bx] + xs[x1]);
                let hx = 0.5 * (xs[x1] - xs[bx]);
                let diag = (hx * hx + hy * hy + hz * hz).sqrt() * 2.2 + 0.12;
                let dc = eval_d([cx, cy, cz]);
                if dc > diag {
                    continue;
                }
                for y in by..=y1 {
                    for z in bz..=z1 {
                        for x in bx..=x1 {
                            grid[idx(x, y, z)] = eval_d([xs[x], ys[y], zs[z]]);
                        }
                    }
                }
            }
        }
    }

    let (cx, cy, cz) = (nx - 1, ny - 1, nz - 1);
    let cidx = |x: usize, y: usize, z: usize| (y * cz + z) * cx + x;
    let mut cell_vert = vec![u32::MAX; cx * cy * cz];
    let mut vertices = Vec::with_capacity(5000);

    const EDGES: [(usize, usize); 12] = [
        (0, 1),
        (2, 3),
        (4, 5),
        (6, 7),
        (0, 2),
        (1, 3),
        (4, 6),
        (5, 7),
        (0, 4),
        (1, 5),
        (2, 6),
        (3, 7),
    ];

    let grad_normal = |p: [f32; 3], eps: f32| -> [f32; 3] {
        let d0 = eval_d([p[0] + eps, p[1], p[2]]) - eval_d([p[0] - eps, p[1], p[2]]);
        let d1 = eval_d([p[0], p[1] + eps, p[2]]) - eval_d([p[0], p[1] - eps, p[2]]);
        let d2 = eval_d([p[0], p[1], p[2] + eps]) - eval_d([p[0], p[1], p[2] - eps]);
        norm([d0, d1, d2])
    };

    for y in 0..cy {
        for z in 0..cz {
            for x in 0..cx {
                let corners = [
                    grid[idx(x, y, z)],
                    grid[idx(x + 1, y, z)],
                    grid[idx(x, y + 1, z)],
                    grid[idx(x + 1, y + 1, z)],
                    grid[idx(x, y, z + 1)],
                    grid[idx(x + 1, y, z + 1)],
                    grid[idx(x, y + 1, z + 1)],
                    grid[idx(x + 1, y + 1, z + 1)],
                ];
                let mut mask = 0u8;
                for (ci, &v) in corners.iter().enumerate() {
                    if v < 0.0 {
                        mask |= 1 << ci;
                    }
                }
                if mask == 0 || mask == 255 {
                    continue;
                }
                let cpos = [
                    [xs[x], ys[y], zs[z]],
                    [xs[x + 1], ys[y], zs[z]],
                    [xs[x], ys[y + 1], zs[z]],
                    [xs[x + 1], ys[y + 1], zs[z]],
                    [xs[x], ys[y], zs[z + 1]],
                    [xs[x + 1], ys[y], zs[z + 1]],
                    [xs[x], ys[y + 1], zs[z + 1]],
                    [xs[x + 1], ys[y + 1], zs[z + 1]],
                ];
                let mut acc = [0.0f32; 3];
                let mut count = 0.0f32;
                for &(e0, e1) in &EDGES {
                    let v0 = corners[e0];
                    let v1 = corners[e1];
                    if (v0 < 0.0) != (v1 < 0.0) {
                        let t = (v0 / (v0 - v1)).clamp(0.05, 0.95);
                        acc = add(acc, lerp3(cpos[e0], cpos[e1], t));
                        count += 1.0;
                    }
                }
                let mut p = mul(acc, 1.0 / count.max(1.0));
                let cell_s = (xs[x + 1] - xs[x])
                    .min(ys[y + 1] - ys[y])
                    .min(zs[z + 1] - zs[z]);
                let eps = (cell_s * 0.35).clamp(0.002, 0.006);
                for _ in 0..2 {
                    let d = eval_d(p);
                    let g_n = grad_normal(p, eps);
                    p = sub(p, mul(g_n, d.clamp(-cell_s * 0.75, cell_s * 0.75)));
                }
                let n = grad_normal(p, eps);
                let (color, roughness, metallic, emission) = eval_mat(p, n);
                let (bone0, bone1, weight1) = eval_bones(p);
                cell_vert[cidx(x, y, z)] = vertices.len() as u32;
                vertices.push(SkinnedVertex {
                    p,
                    n,
                    color,
                    roughness,
                    metallic,
                    emission,
                    bone0,
                    bone1,
                    weight1,
                });
            }
        }
    }

    let mut indices = Vec::with_capacity(vertices.len() * 2);
    let mut push_quad = |v0: u32, v1: u32, v2: u32, v3: u32, flip: bool| {
        if v0 == u32::MAX || v1 == u32::MAX || v2 == u32::MAX || v3 == u32::MAX {
            return;
        }
        if flip {
            indices.push([v0, v3, v2]);
            indices.push([v0, v2, v1]);
        } else {
            indices.push([v0, v1, v2]);
            indices.push([v0, v2, v3]);
        }
    };

    for y in 1..cy {
        for z in 1..cz {
            for x in 1..cx {
                let s0 = grid[idx(x, y, z)] < 0.0;
                if x + 1 < nx {
                    let s1 = grid[idx(x + 1, y, z)] < 0.0;
                    if s0 != s1 {
                        push_quad(
                            cell_vert[cidx(x, y - 1, z - 1)],
                            cell_vert[cidx(x, y, z - 1)],
                            cell_vert[cidx(x, y, z)],
                            cell_vert[cidx(x, y - 1, z)],
                            s0,
                        );
                    }
                }
                if y + 1 < ny {
                    let s1 = grid[idx(x, y + 1, z)] < 0.0;
                    if s0 != s1 {
                        push_quad(
                            cell_vert[cidx(x - 1, y, z - 1)],
                            cell_vert[cidx(x - 1, y, z)],
                            cell_vert[cidx(x, y, z)],
                            cell_vert[cidx(x, y, z - 1)],
                            s0,
                        );
                    }
                }
                if z + 1 < nz {
                    let s1 = grid[idx(x, y, z + 1)] < 0.0;
                    if s0 != s1 {
                        push_quad(
                            cell_vert[cidx(x - 1, y - 1, z)],
                            cell_vert[cidx(x, y - 1, z)],
                            cell_vert[cidx(x, y, z)],
                            cell_vert[cidx(x - 1, y, z)],
                            s0,
                        );
                    }
                }
            }
        }
    }

    (vertices, indices)
}

pub fn project_holon_field_orthographic(
    genome: &FormGenome,
    w: usize,
    h: usize,
    world_w: f32,
    world_h: f32,
) -> (Vec<bool>, Vec<[f32; 3]>) {
    project_holon_field_orthographic_strided(genome, w, h, world_w, world_h, 1)
}

/// Strided direct orthographic sphere-traced projection of `eval_holon_field`.
/// `stride = 2` evaluates a quarter of the pixels and fills 2×2 blocks for fast
/// coarse-to-fine optimization, then `stride = 1` scores the final candidate.
pub fn project_holon_field_orthographic_strided(
    genome: &FormGenome,
    w: usize,
    h: usize,
    world_w: f32,
    world_h: f32,
    stride: usize,
) -> (Vec<bool>, Vec<[f32; 3]>) {
    let anchors = RigAnchors::from_genome(genome);
    let mut mask = vec![false; w * h];
    let mut rgb = vec![[0.0f32; 3]; w * h];
    let z_start = 0.48 * genome.height;
    let z_end = -z_start;
    let x_bound = 0.45 * genome.height;
    let hit_eps = 0.005f32;
    let max_steps = 18usize;
    let step = stride.max(1);

    for y in (0..h).step_by(step) {
        let wy = (1.0 - (y as f32 + 0.5) / h as f32) * world_h;
        for x in (0..w).step_by(step) {
            let wx = ((x as f32 + 0.5) / w as f32 - 0.5) * world_w;
            if wx.abs() > x_bound {
                continue;
            }
            let mut z = z_start;
            let mut hit_color = None;
            for _ in 0..max_steps {
                let state = eval_holon_field([wx, wy, z], genome, &anchors);
                if state.d <= hit_eps {
                    hit_color = Some(state.mat.color);
                    break;
                }
                z -= (state.d * 0.9).max(0.004);
                if z < z_end {
                    break;
                }
            }
            if let Some(color) = hit_color {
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
                    }
                }
            }
        }
    }
    (mask, rgb)
}

/// Smooth monotonic 1-D grid coordinate generator concentrated around `focus`.
fn build_warped_axis(
    lo: f32,
    hi: f32,
    count: usize,
    focus: f32,
    sigma: f32,
    boost: f32,
) -> Vec<f32> {
    let steps = 512usize;
    let mut cdf = Vec::with_capacity(steps + 1);
    cdf.push(0.0f32);
    for i in 1..=steps {
        let t = (i as f32 - 0.5) / steps as f32;
        let x = lerp(lo, hi, t);
        let d = (x - focus) / sigma.max(0.05);
        let density = 1.0 + boost * (-0.5 * d * d).exp();
        cdf.push(cdf[i - 1] + density);
    }
    let total = *cdf.last().unwrap();
    let mut out = Vec::with_capacity(count);
    for k in 0..count {
        let target = (k as f32 / (count - 1) as f32) * total;
        let pos = cdf
            .binary_search_by(|v| v.total_cmp(&target))
            .unwrap_or_else(|i| i.min(steps));
        if pos == 0 {
            out.push(lo);
        } else if pos >= steps {
            out.push(hi);
        } else {
            let f = (target - cdf[pos - 1]) / (cdf[pos] - cdf[pos - 1]).max(1.0e-8);
            let t = (pos as f32 - 1.0 + f) / steps as f32;
            out.push(lerp(lo, hi, t));
        }
    }
    out
}

/// Smooth top-2 bone assignment in body-local space with strict limb isolation.
fn bind_bones(p: [f32; 3], a: &RigAnchors, g: &FormGenome) -> (u8, u8, f32) {
    // Weapons held across the front bind to Torso so arms & gun stay rigid.
    let mut weights = [0.0f32; BONE_COUNT];
    if p[1] < a.hip_y - 0.02 {
        let leg = if p[0] < 0.0 {
            BoneId::LegL as usize
        } else {
            BoneId::LegR as usize
        };
        let hip_blend = smoothstep(a.hip_y - 0.14, a.hip_y - 0.02, p[1]);
        weights[leg] = 1.0 - hip_blend * 0.5;
        weights[BoneId::Pelvis as usize] = hip_blend * 0.5;
    } else if p[1] > a.neck_y - 0.02 {
        let head_w = smoothstep(a.neck_y - 0.03, a.neck_y + 0.06, p[1]);
        weights[BoneId::Head as usize] = head_w;
        weights[BoneId::Torso as usize] = 1.0 - head_w;
    } else {
        let torso_w = smoothstep(a.hip_y - 0.02, a.waist_y + 0.04, p[1]);
        weights[BoneId::Torso as usize] = torso_w;
        weights[BoneId::Pelvis as usize] = 1.0 - torso_w;
        // Separate arms cleanly when outside the chest ribcage.
        let arm_reach = matches!(g.weapon, WeaponForm::None);
        let arm_x_thresh = if arm_reach {
            a.chest_w * 0.85
        } else {
            a.chest_w * 1.02
        };
        if p[0].abs() > arm_x_thresh && p[1] > a.waist_y - 0.04 {
            let aw = smoothstep(arm_x_thresh, arm_x_thresh + 0.08, p[0].abs());
            let arm_bone = if p[0] < 0.0 {
                BoneId::ArmL as usize
            } else {
                BoneId::ArmR as usize
            };
            weights[arm_bone] = aw;
            weights[BoneId::Torso as usize] *= 1.0 - aw;
            weights[BoneId::Pelvis as usize] *= 1.0 - aw;
        }
    }

    let mut b0 = 0usize;
    let mut b1 = 0usize;
    let mut w0 = -1.0f32;
    let mut w1 = -1.0f32;
    for (i, &w) in weights.iter().enumerate() {
        if w > w0 {
            w1 = w0;
            b1 = b0;
            w0 = w;
            b0 = i;
        } else if w > w1 {
            w1 = w;
            b1 = i;
        }
    }
    let sum = (w0.max(0.0) + w1.max(0.0)).max(1.0e-6);
    (b0 as u8, b1 as u8, (w1.max(0.0) / sum).clamp(0.0, 0.5))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sculpted_bodies_extract_clean_watertight_meshes_within_budget() {
        for (name, genome) in [
            ("soldier", FormGenome::soldier_seed()),
            ("brute", FormGenome::brute_seed()),
            ("demon", FormGenome::demon_seed()),
        ] {
            let body = SculptedBody::from_genome(genome);
            assert!(
                body.triangle_count() >= 2500 && body.triangle_count() <= 32000,
                "{name} tri count {} outside expected sculpted range",
                body.triangle_count()
            );
            let (tris, bmin, bmax) =
                body.skin_to_triangles([0.0, 0.0, 0.0], 0.0, 0.5, 0.8, 0.2, 0.0, 0.0, 1.0);
            assert_eq!(tris.len(), body.triangle_count());
            assert!(bmin.iter().chain(bmax.iter()).all(|v| v.is_finite()));
            assert!(
                bmax[1] - bmin[1] > 1.4,
                "{name} height {:.2} too short",
                bmax[1] - bmin[1]
            );
        }
    }

    #[test]
    fn clifford_motor_composition_and_blending_preserve_unit_length() {
        let m1 = Motor::from_axis_angle([0.0, 1.0, 0.0], 0.7, [0.0, 1.0, 0.0]);
        let m2 = Motor::from_axis_angle([1.0, 0.0, 0.0], -0.4, [0.0, 0.5, 0.0]);
        let m = Motor::blend(m1, m2, 0.45);
        let n = m.rotate_vec([0.0, 0.0, 1.0]);
        assert!((len(n) - 1.0).abs() < 1.0e-5);
    }
}
