//! Rich enfolded architectural trim, gallery lanterns, target frames, floor
//! runner, and a cascading `FieldSupport` prop stack for `demo3d` showcase mode.
//!
//! All static architecture packs into **one cached `DynamicPiece`** (`Enfolded`,
//! zero CPU rebuilds per frame while idle). The oak crate & brass urn stack
//! shares the exact `UnfoldHandle` lifecycle: calm and zero-cost until bumped
//! or shot, waking every prop in the `FieldSupport` column above it together,
//! tumbling with floor bounce & broad-face settle, then re-enfolding cleanly.

use rheo_dzog_render::field_scene::DynamicPiece;
use rheo_dzog_render::room::ObservedTriangle;

use super::scene::{
    CEIL_MAX, CEIL_MIN, CLOTH_MAX, CLOTH_MIN, OUTDOOR_PORTAL_MAX, OUTDOOR_PORTAL_MIN, PORTAL_MAX,
    PORTAL_MIN, ROOM_MAX, ROOM_MIN, SIDE_DOOR_MAX, SIDE_DOOR_MIN, SPHERE_CENTER, WOOD_MAX,
    WOOD_MIN,
};
use super::unfold::UnfoldHandle;

#[derive(Clone, Copy, Debug)]
struct ArchBox {
    c: [f32; 3],
    h: [f32; 3],
    color: [f32; 3],
    mat: Option<usize>,
    emission: f32,
}

fn push_arch_box(
    tris: &mut Vec<ObservedTriangle>,
    bmin: &mut [f32; 3],
    bmax: &mut [f32; 3],
    c: [f32; 3],
    h: [f32; 3],
    quat: [f32; 4],
    rest_c: [f32; 3],
    color: [f32; 3],
    mat: Option<usize>,
    emission: f32,
) {
    let basis = quat_basis(quat);
    let world_pt = |sx: f32, sy: f32, sz: f32| -> [f32; 3] {
        [
            c[0] + basis[0][0] * sx * h[0] + basis[1][0] * sy * h[1] + basis[2][0] * sz * h[2],
            c[1] + basis[0][1] * sx * h[0] + basis[1][1] * sy * h[1] + basis[2][1] * sz * h[2],
            c[2] + basis[0][2] * sx * h[0] + basis[1][2] * sy * h[1] + basis[2][2] * sz * h[2],
        ]
    };
    let rest_pt = |sx: f32, sy: f32, sz: f32| -> [f32; 3] {
        [rest_c[0] + sx * h[0], rest_c[1] + sy * h[1], rest_c[2] + sz * h[2]]
    };
    let v = [
        world_pt(-1.0, -1.0, -1.0),
        world_pt(1.0, -1.0, -1.0),
        world_pt(1.0, 1.0, -1.0),
        world_pt(-1.0, 1.0, -1.0),
        world_pt(-1.0, -1.0, 1.0),
        world_pt(1.0, -1.0, 1.0),
        world_pt(1.0, 1.0, 1.0),
        world_pt(-1.0, 1.0, 1.0),
    ];
    let rv = [
        rest_pt(-1.0, -1.0, -1.0),
        rest_pt(1.0, -1.0, -1.0),
        rest_pt(1.0, 1.0, -1.0),
        rest_pt(-1.0, 1.0, -1.0),
        rest_pt(-1.0, -1.0, 1.0),
        rest_pt(1.0, -1.0, 1.0),
        rest_pt(1.0, 1.0, 1.0),
        rest_pt(-1.0, 1.0, 1.0),
    ];
    for p in &v {
        for a in 0..3 {
            bmin[a] = bmin[a].min(p[a]);
            bmax[a] = bmax[a].max(p[a]);
        }
    }
    let normal_w = mat.map_or(-1.0, |idx| -2.0 - idx as f32);
    let use_rest = mat.is_some();
    let faces: [([usize; 4], usize, f32, f32, [usize; 2]); 6] = [
        ([0, 3, 2, 1], 2, -1.0, 1.00, [0, 1]),
        ([4, 5, 6, 7], 2, 1.0, 0.96, [0, 1]),
        ([0, 4, 7, 3], 0, -1.0, 0.86, [2, 1]),
        ([1, 2, 6, 5], 0, 1.0, 0.86, [2, 1]),
        ([3, 7, 6, 2], 1, 1.0, 0.93, [0, 2]),
        ([0, 1, 5, 4], 1, -1.0, 0.72, [0, 2]),
    ];
    for (idx, axis, sign, shade, uv_axes) in faces {
        let n = [
            basis[axis][0] * sign,
            basis[axis][1] * sign,
            basis[axis][2] * sign,
        ];
        let col = [color[0] * shade, color[1] * shade, color[2] * shade];
        let uv_of = |rp: [f32; 3]| -> [f32; 2] {
            [
                ((rp[uv_axes[0]] - rest_c[uv_axes[0]]) / (2.0 * h[uv_axes[0]].max(0.05)) + 0.5)
                    .clamp(0.0, 1.0),
                ((rp[uv_axes[1]] - rest_c[uv_axes[1]]) / (2.0 * h[uv_axes[1]].max(0.05)) + 0.5)
                    .clamp(0.0, 1.0),
            ]
        };
        for tri in [[idx[0], idx[1], idx[2]], [idx[0], idx[2], idx[3]]] {
            let p0 = v[tri[0]];
            let p1 = v[tri[1]];
            let p2 = v[tri[2]];
            let r0 = rv[tri[0]];
            let r1 = rv[tri[1]];
            let r2 = rv[tri[2]];
            let u0 = uv_of(r0);
            let u1 = uv_of(r1);
            let u2 = uv_of(r2);
            let corner_normals = if use_rest {
                [
                    [r0[0], r0[1], r0[2], 2.0],
                    [r1[0], r1[1], r1[2], 0.0],
                    [r2[0], r2[1], r2[2], 0.0],
                ]
            } else {
                [[0.0; 4]; 3]
            };
            tris.push(ObservedTriangle {
                p0: [p0[0], p0[1], p0[2], 0.0],
                p1: [p1[0], p1[1], p1[2], 0.0],
                p2: [p2[0], p2[1], p2[2], -1.0],
                normal: [n[0], n[1], n[2], normal_w],
                albedo: [col[0], col[1], col[2], emission],
                uv0: [0.0, 0.0, u0[0], u0[1]],
                uv1: [0.0, 0.0, u1[0], u1[1]],
                uv2: [0.0, 0.0, u2[0], u2[1]],
                corner_normals,
            });
        }
    }
}

fn quat_norm(q: [f32; 4]) -> [f32; 4] {
    let len = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3])
        .sqrt()
        .max(1.0e-8);
    [q[0] / len, q[1] / len, q[2] / len, q[3] / len]
}

fn quat_mul(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}

fn quat_integrate(q: [f32; 4], omega: [f32; 3], dt: f32) -> [f32; 4] {
    let dq = quat_mul([omega[0], omega[1], omega[2], 0.0], q);
    quat_norm([
        q[0] + 0.5 * dq[0] * dt,
        q[1] + 0.5 * dq[1] * dt,
        q[2] + 0.5 * dq[2] * dt,
        q[3] + 0.5 * dq[3] * dt,
    ])
}

fn quat_basis(q: [f32; 4]) -> [[f32; 3]; 3] {
    let [x, y, z, w] = q;
    let xx = x * x;
    let yy = y * y;
    let zz = z * z;
    let xy = x * y;
    let xz = x * z;
    let yz = y * z;
    let wx = w * x;
    let wy = w * y;
    let wz = w * z;
    [
        [1.0 - 2.0 * (yy + zz), 2.0 * (xy + wz), 2.0 * (xz - wy)],
        [2.0 * (xy - wz), 1.0 - 2.0 * (xx + zz), 2.0 * (yz + wx)],
        [2.0 * (xz + wy), 2.0 * (yz - wx), 1.0 - 2.0 * (xx + yy)],
    ]
}

fn yaw_quat(yaw: f32) -> [f32; 4] {
    let h = yaw * 0.5;
    [0.0, h.sin(), 0.0, h.cos()]
}

#[derive(Clone, Copy, Debug)]
struct StackProp {
    center: [f32; 3],
    rest_center: [f32; 3],
    half: [f32; 3],
    quat: [f32; 4],
    vel: [f32; 3],
    omega: [f32; 3],
    color: [f32; 3],
    use_wood: bool,
    emission: f32,
    awake: bool,
}

/// Unified static architectural craft + interactive cascading `FieldSupport` prop stack.
pub struct GrandHall {
    pub lifecycle: UnfoldHandle,
    static_piece: Option<(Option<usize>, DynamicPiece)>,
    props: Vec<StackProp>,
    props_gen: u64,
    cached_props: Option<(u64, Option<usize>, DynamicPiece)>,
}

impl GrandHall {
    pub fn new() -> Self {
        let oak = [0.30, 0.17, 0.09];
        let brass = [0.80, 0.60, 0.24];
        let cx = 4.08f32;
        let cz = 15.85f32;
        // Stacked crates + small supply box + burnished brass urn (zero overlap,
        // resting cleanly inside each other's `FieldSupport` column).
        let props = vec![
            StackProp {
                center: [cx, 0.28, cz],
                rest_center: [cx, 0.28, cz],
                half: [0.34, 0.28, 0.34],
                quat: yaw_quat(0.10),
                vel: [0.0; 3],
                omega: [0.0; 3],
                color: oak,
                use_wood: true,
                emission: 0.0,
                awake: false,
            },
            StackProp {
                center: [cx - 0.04, 0.56 + 0.22, cz + 0.02],
                rest_center: [cx - 0.04, 0.56 + 0.22, cz + 0.02],
                half: [0.26, 0.22, 0.26],
                quat: yaw_quat(-0.22),
                vel: [0.0; 3],
                omega: [0.0; 3],
                color: [0.34, 0.20, 0.10],
                use_wood: true,
                emission: 0.0,
                awake: false,
            },
            StackProp {
                center: [cx - 0.02, 1.00 + 0.15, cz + 0.01],
                rest_center: [cx - 0.02, 1.00 + 0.15, cz + 0.01],
                half: [0.16, 0.15, 0.16],
                quat: yaw_quat(0.35),
                vel: [0.0; 3],
                omega: [0.0; 3],
                color: brass,
                use_wood: false,
                emission: 0.0,
                awake: false,
            },
        ];
        Self {
            lifecycle: UnfoldHandle::new(0.30),
            static_piece: None,
            props,
            props_gen: 1,
            cached_props: None,
        }
    }

    /// Wake the hit prop AND every prop resting inside the `FieldSupport` column
    /// above it (pure cascading wake-up).
    pub fn strike_props(&mut self, pos: [f32; 3], dir: [f32; 3], speed: f32) -> usize {
        let mut hit_idx: Option<usize> = None;
        let mut best_d2 = 0.72f32 * 0.72;
        for (i, p) in self.props.iter().enumerate() {
            let dx = pos[0] - p.center[0];
            let dy = pos[1] - p.center[1];
            let dz = pos[2] - p.center[2];
            let d2 = dx * dx + dy * dy + dz * dz;
            if d2 <= best_d2 {
                best_d2 = d2;
                hit_idx = Some(i);
            }
        }
        let Some(hi) = hit_idx else {
            return 0;
        };
        let dlen = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2])
            .sqrt()
            .max(1.0e-6);
        let u = [dir[0] / dlen, dir[1] / dlen, dir[2] / dlen];
        let base = self.props[hi].center;
        let imp = (speed * 0.30).clamp(2.2, 6.8);
        let mut woke = 0usize;
        for (i, p) in self.props.iter_mut().enumerate() {
            let rx = p.center[0] - base[0];
            let rz = p.center[2] - base[2];
            let in_col = (rx * rx + rz * rz).sqrt() <= 0.65 && p.center[1] >= base[1] - 0.15;
            if i == hi || in_col {
                p.awake = true;
                let direct = if i == hi { 1.0 } else { 0.42 };
                let s = (i as f32 * 1.7 + 0.5).sin();
                p.vel = [
                    u[0] * imp * direct + 0.65 * s,
                    1.25 + 0.55 * (i as f32),
                    u[2] * imp * direct + 0.45 * (i as f32 * 2.1).cos(),
                ];
                p.omega = [
                    (u[2] * 3.8) * direct + s * 1.6,
                    s * 2.4,
                    (-u[0] * 3.8) * direct - s * 1.5,
                ];
                woke += 1;
            }
        }
        if woke > 0 {
            self.lifecycle.wake();
            self.props_gen = self.props_gen.wrapping_add(1);
            self.cached_props = None;
        }
        woke
    }

    pub fn step(&mut self, dt: f32) {
        if !self.lifecycle.is_unfolded() {
            return;
        }
        let mut any_moving = false;
        for p in &mut self.props {
            if !p.awake {
                continue;
            }
            p.vel[1] -= 9.81 * dt;
            let drag = (1.0 - 0.25 * dt).max(0.0);
            p.vel[0] *= drag;
            p.vel[2] *= drag;
            p.center[0] += p.vel[0] * dt;
            p.center[1] += p.vel[1] * dt;
            p.center[2] += p.vel[2] * dt;
            p.quat = quat_integrate(p.quat, p.omega, dt);

            // Keep props inside the hall walls.
            if p.center[0] > ROOM_MAX[0] - p.half[0] - 0.25 {
                p.center[0] = ROOM_MAX[0] - p.half[0] - 0.25;
                p.vel[0] = -p.vel[0] * 0.35;
            }
            if p.center[2] > 19.6 - p.half[2] {
                p.center[2] = 19.6 - p.half[2];
                p.vel[2] = -p.vel[2] * 0.35;
            }

            let basis = quat_basis(p.quat);
            let hy = basis[0][1].abs() * p.half[0]
                + basis[1][1].abs() * p.half[1]
                + basis[2][1].abs() * p.half[2];
            if p.center[1] - hy < 0.0 {
                p.center[1] = hy;
                if p.vel[1] < 0.0 {
                    if p.vel[1].abs() > 0.70 {
                        p.vel[1] = -p.vel[1] * 0.30;
                        p.vel[0] *= 0.62;
                        p.vel[2] *= 0.62;
                        p.omega[0] *= 0.56;
                        p.omega[1] *= 0.56;
                        p.omega[2] *= 0.56;
                    } else {
                        p.vel[1] = 0.0;
                        p.vel[0] *= 0.68;
                        p.vel[2] *= 0.68;
                        p.omega[0] *= 0.60;
                        p.omega[1] *= 0.60;
                        p.omega[2] *= 0.60;
                        if basis[1][1].abs() < 0.96 {
                            p.quat[0] *= 0.86;
                            p.quat[2] *= 0.86;
                            p.quat = quat_norm(p.quat);
                        }
                    }
                }
            }
            let speed2 = p.vel[0] * p.vel[0] + p.vel[1] * p.vel[1] + p.vel[2] * p.vel[2];
            let spin2 = p.omega[0] * p.omega[0] + p.omega[1] * p.omega[1] + p.omega[2] * p.omega[2];
            if p.center[1] - hy <= 0.015 && speed2 < 0.025 && spin2 < 0.12 {
                p.vel = [0.0; 3];
                p.omega = [0.0; 3];
                p.awake = false;
            } else {
                any_moving = true;
            }
        }
        self.props_gen = self.props_gen.wrapping_add(1);
        self.cached_props = None;
        let _refolded = self.lifecycle.tick(any_moving, dt);
    }

    /// Live world AABBs of the interactive crate & amphora props so collision
    /// moves with them when bumped or knocked across the room.
    pub fn prop_bounds(&self) -> Vec<([f32; 3], [f32; 3])> {
        self.props
            .iter()
            .map(|p| {
                let basis = quat_basis(p.quat);
                let hx = basis[0][0].abs() * p.half[0]
                    + basis[1][0].abs() * p.half[1]
                    + basis[2][0].abs() * p.half[2];
                let hy = basis[0][1].abs() * p.half[0]
                    + basis[1][1].abs() * p.half[1]
                    + basis[2][1].abs() * p.half[2];
                let hz = basis[0][2].abs() * p.half[0]
                    + basis[1][2].abs() * p.half[1]
                    + basis[2][2].abs() * p.half[2];
                (
                    [p.center[0] - hx, p.center[1] - hy, p.center[2] - hz],
                    [p.center[0] + hx, p.center[1] + hy, p.center[2] + hz],
                )
            })
            .collect()
    }

    /// Cached static hall trim, oak roof beams, forged lanterns, target frames,
    /// stone pedestals, and brass-trimmed floor runner (0 CPU rebuild while idle).
    pub fn static_piece(
        &mut self,
        wood_mat: Option<usize>,
        lamps: &[[f32; 2]],
        candles: &[[f32; 2]],
    ) -> DynamicPiece {
        if let Some((cached_mat, ref piece)) = self.static_piece
            && cached_mat == wood_mat
        {
            return piece.clone();
        }
        let slate = [0.16, 0.16, 0.18];
        let slate_cap = [0.22, 0.22, 0.24];
        let dark_oak = [0.20, 0.12, 0.065];
        let iron = [0.09, 0.09, 0.105];
        let brass = [0.78, 0.58, 0.22];
        let runner = [0.36, 0.09, 0.08];

        let mut boxes: Vec<ArchBox> = Vec::with_capacity(220);
        let mut add = |c: [f32; 3], h: [f32; 3], color: [f32; 3], mat: Option<usize>, em: f32| {
            boxes.push(ArchBox {
                c,
                h,
                color,
                mat,
                emission: em,
            });
        };

        // 1. Stepped slate plinth baseboard along walls (leaves MasonryBay clear!)
        for sx in [-7.94f32, 7.94] {
            if sx > 0.0 {
                // Split right wall cleanly around SIDE_DOOR (z = 14..17)
                add([sx, 0.12, 6.0], [0.06, 0.12, 8.0], slate, None, 0.0);
                add([sx, 0.26, 6.0], [0.08, 0.025, 8.0], slate_cap, None, 0.0);
                add([sx, 0.12, 20.5], [0.06, 0.12, 3.5], slate, None, 0.0);
                add([sx, 0.26, 20.5], [0.08, 0.025, 3.5], slate_cap, None, 0.0);
            } else {
                add([sx, 0.12, 11.0], [0.06, 0.12, 13.0], slate, None, 0.0);
                add([sx, 0.26, 11.0], [0.08, 0.025, 13.0], slate_cap, None, 0.0);
            }
        }
        // Back wall baseboard strictly outside MasonryBay (-7.92..-4.52) and door (4.8..7.2)
        add([0.14, 0.12, 19.90], [4.66, 0.12, 0.06], slate, None, 0.0);
        add([0.14, 0.26, 19.90], [4.66, 0.025, 0.08], slate_cap, None, 0.0);
        add([7.60, 0.12, 19.90], [0.40, 0.12, 0.06], slate, None, 0.0);
        add([7.60, 0.26, 19.90], [0.40, 0.025, 0.08], slate_cap, None, 0.0);

        // 2. Crown cornice molding framing ceiling-wall seams
        for sx in [-7.88f32, 7.88] {
            add([sx, 4.86, 11.0], [0.12, 0.14, 13.0], dark_oak, wood_mat, 0.0);
            add([sx * 0.992, 4.70, 11.0], [0.07, 0.04, 13.0], slate_cap, None, 0.0);
        }
        add([0.0, 4.86, 19.84], [8.0, 0.14, 0.12], dark_oak, wood_mat, 0.0);
        add([0.0, 4.70, 19.88], [8.0, 0.04, 0.07], slate_cap, None, 0.0);

        // 3. Tall dressed-stone pilasters + heavy oak ceiling beams + angled corbels
        for &bz in &[2.0f32, 8.0, 13.5, 19.55] {
            for &sx in &[-7.84f32, 7.84] {
                if bz == 19.55 && sx < 0.0 {
                    continue; // keep left breach corner completely clean
                }
                add([sx, 2.40, bz], [0.16, 2.15, 0.20], slate, None, 0.0);
                add([sx, 0.34, bz], [0.22, 0.10, 0.26], slate_cap, None, 0.0);
                add([sx, 4.58, bz], [0.22, 0.12, 0.26], slate_cap, None, 0.0);
                // Timber corbel bracket supporting cross-beam
                let inward = if sx < 0.0 { 0.36 } else { -0.36 };
                add([sx + inward, 4.46, bz], [0.34, 0.12, 0.13], dark_oak, wood_mat, 0.0);
            }
            // Heavy cross-beam spanning the hall
            add([0.0, 4.78, bz], [8.0, 0.18, 0.15], dark_oak, wood_mat, 0.0);
            add([0.0, 4.59, bz], [8.0, 0.025, 0.17], iron, None, 0.0);
        }
        // Central longitudinal ridge beam
        add([0.0, 4.82, 10.8], [0.18, 0.14, 11.2], dark_oak, wood_mat, 0.0);

        // 4. Pendant brass medallion & shade collar at spotlight [-2.2, 4.9, 20.0]
        add([-2.2, 4.94, 20.0], [0.32, 0.05, 0.32], brass, None, 0.08);
        add([-2.2, 4.86, 20.0], [0.20, 0.03, 0.20], iron, None, 0.0);

        // 4b. Recessed oak coffer surround & corner straps on ceiling panel (CEIL_MIN..CEIL_MAX)
        let cmx = 0.5 * (CEIL_MIN[0] + CEIL_MAX[0]);
        let cmz = 0.5 * (CEIL_MIN[2] + CEIL_MAX[2]);
        let chw = 0.5 * (CEIL_MAX[0] - CEIL_MIN[0]);
        let chd = 0.5 * (CEIL_MAX[2] - CEIL_MIN[2]);
        let cy = CEIL_MIN[1] - 0.04;
        add([cmx, cy, CEIL_MIN[2] - 0.05], [chw + 0.12, 0.06, 0.06], dark_oak, wood_mat, 0.0);
        add([cmx, cy, CEIL_MAX[2] + 0.05], [chw + 0.12, 0.06, 0.06], dark_oak, wood_mat, 0.0);
        add([CEIL_MIN[0] - 0.05, cy, cmz], [0.06, 0.06, chd], dark_oak, wood_mat, 0.0);
        add([CEIL_MAX[0] + 0.05, cy, cmz], [0.06, 0.06, chd], dark_oak, wood_mat, 0.0);
        for (sx, sz) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            add([cmx + sx * (chw + 0.05), cy - 0.015, cmz + sz * (chd + 0.05)], [0.09, 0.05, 0.09], iron, None, 0.0);
        }

        // 5. Molded oak architraves around SIDE_DOOR and OUTDOOR_PORTAL
        let sd_z0 = SIDE_DOOR_MIN[2];
        let sd_z1 = SIDE_DOOR_MAX[2];
        let sd_y1 = SIDE_DOOR_MAX[1];
        add([ROOM_MAX[0] - 0.06, sd_y1 * 0.5, sd_z0 - 0.07], [0.10, sd_y1 * 0.5, 0.07], dark_oak, wood_mat, 0.0);
        add([ROOM_MAX[0] - 0.06, sd_y1 * 0.5, sd_z1 + 0.07], [0.10, sd_y1 * 0.5, 0.07], dark_oak, wood_mat, 0.0);
        add([ROOM_MAX[0] - 0.06, sd_y1 + 0.08, 0.5 * (sd_z0 + sd_z1)], [0.13, 0.08, 0.5 * (sd_z1 - sd_z0) + 0.16], dark_oak, wood_mat, 0.0);
        let od_x0 = OUTDOOR_PORTAL_MIN[0];
        let od_x1 = OUTDOOR_PORTAL_MAX[0];
        let od_y1 = OUTDOOR_PORTAL_MAX[1];
        add([od_x0 - 0.07, od_y1 * 0.5, 23.86], [0.07, od_y1 * 0.5, 0.10], dark_oak, wood_mat, 0.0);
        add([od_x1 + 0.07, od_y1 * 0.5, 23.86], [0.07, od_y1 * 0.5, 0.10], dark_oak, wood_mat, 0.0);
        add([0.5 * (od_x0 + od_x1), od_y1 + 0.08, 23.86], [0.5 * (od_x1 - od_x0) + 0.16, 0.08, 0.12], dark_oak, wood_mat, 0.0);

        // 6. Framed oak surround on left wood target (WOOD_MIN..MAX)
        let wx_mid = 0.5 * (WOOD_MIN[0] + WOOD_MAX[0]);
        let wy_mid = 0.5 * (WOOD_MIN[1] + WOOD_MAX[1]);
        let wz = WOOD_MIN[2] - 0.03;
        add([wx_mid, WOOD_MAX[1] + 0.06, wz], [0.5 * (WOOD_MAX[0] - WOOD_MIN[0]) + 0.12, 0.06, 0.06], dark_oak, wood_mat, 0.0);
        add([wx_mid, WOOD_MIN[1] - 0.06, wz], [0.5 * (WOOD_MAX[0] - WOOD_MIN[0]) + 0.12, 0.06, 0.06], dark_oak, wood_mat, 0.0);
        add([WOOD_MIN[0] - 0.06, wy_mid, wz], [0.06, 0.5 * (WOOD_MAX[1] - WOOD_MIN[1]), 0.06], dark_oak, wood_mat, 0.0);
        add([WOOD_MAX[0] + 0.06, wy_mid, wz], [0.06, 0.5 * (WOOD_MAX[1] - WOOD_MIN[1]), 0.06], dark_oak, wood_mat, 0.0);

        // 7. Heavy oak crossbar, side tension posts & brass grommets on right cloth target
        let cx_mid = 0.5 * (CLOTH_MIN[0] + CLOTH_MAX[0]);
        let cy_mid = 0.5 * (CLOTH_MIN[1] + CLOTH_MAX[1]);
        let cz_t = CLOTH_MIN[2] - 0.01;
        add([cx_mid, CLOTH_MAX[1] + 0.07, cz_t], [0.5 * (CLOTH_MAX[0] - CLOTH_MIN[0]) + 0.18, 0.07, 0.07], dark_oak, wood_mat, 0.0);
        add([CLOTH_MIN[0] - 0.05, cy_mid, cz_t], [0.045, 0.5 * (CLOTH_MAX[1] - CLOTH_MIN[1]) + 0.06, 0.045], iron, None, 0.0);
        add([CLOTH_MAX[0] + 0.05, cy_mid, cz_t], [0.045, 0.5 * (CLOTH_MAX[1] - CLOTH_MIN[1]) + 0.06, 0.045], iron, None, 0.0);
        for i in 0..7 {
            let f = i as f32 / 6.0;
            let gx = CLOTH_MIN[0] + f * (CLOTH_MAX[0] - CLOTH_MIN[0]);
            add([gx, CLOTH_MAX[1] + 0.02, cz_t - 0.055], [0.028, 0.045, 0.022], brass, None, 0.08);
        }

        // 8. Woven crimson runner + brass border inlay leading into the oak double door
        let door_cx = 0.5 * (PORTAL_MIN[0] + PORTAL_MAX[0]);
        add([door_cx, 0.008, 15.8], [0.72, 0.008, 7.6], runner, None, 0.0);
        add([door_cx - 0.74, 0.010, 15.8], [0.032, 0.010, 7.6], brass, None, 0.06);
        add([door_cx + 0.74, 0.010, 15.8], [0.032, 0.010, 7.6], brass, None, 0.06);
        // Threshold sill flush under double oak door
        add([door_cx, 0.018, PORTAL_MIN[2]], [1.20, 0.018, 0.14], slate_cap, None, 0.0);

        // 9. Stepped stone pedestals beneath emerald crystal lens & chrome sphere
        for &[px, pz] in &[[SPHERE_CENTER[0], SPHERE_CENTER[2]], [-2.6, 14.0]] {
            add([px, 0.06, pz], [0.46, 0.06, 0.46], slate, None, 0.0);
            add([px, 0.15, pz], [0.36, 0.04, 0.36], slate_cap, None, 0.0);
            add([px, 0.205, pz], [0.28, 0.015, 0.28], brass, None, 0.05);
        }

        // 10. Forged-iron gallery lantern cages & brass finials on all floor lamps
        for &[lx, lz] in lamps {
            add([lx, 0.05, lz], [0.30, 0.05, 0.30], slate, None, 0.0);
            add([lx, 1.45, lz], [0.085, 0.03, 0.085], brass, None, 0.04);
            add([lx, 2.66, lz], [0.20, 0.025, 0.20], iron, None, 0.0);
            add([lx, 3.12, lz], [0.22, 0.025, 0.22], iron, None, 0.0);
            add([lx, 3.18, lz], [0.14, 0.04, 0.14], iron, None, 0.0);
            add([lx, 3.27, lz], [0.05, 0.06, 0.05], brass, None, 0.10);
            for (ox, oz) in [(-0.18, -0.18), (0.18, -0.18), (-0.18, 0.18), (0.18, 0.18)] {
                add([lx + ox, 2.89, lz + oz], [0.014, 0.22, 0.014], iron, None, 0.0);
            }
        }

        // 11. Brass brazier dishes under side-room candles
        for &[cx, cz] in candles {
            add([cx, 0.12, cz], [0.16, 0.022, 0.16], brass, None, 0.12);
            add([cx, 0.05, cz], [0.11, 0.05, 0.11], iron, None, 0.0);
        }

        // 12. Side-wall low timber wainscot rails for depth in ROOM_MIN..ROOM_MAX
        add([ROOM_MIN[0] + 0.04, 1.15, 10.0], [0.04, 0.04, 10.0], dark_oak, wood_mat, 0.0);
        add([ROOM_MAX[0] - 0.04, 1.15, 6.0], [0.04, 0.04, 8.0], dark_oak, wood_mat, 0.0);
        add([ROOM_MAX[0] - 0.04, 1.15, 18.5], [0.04, 0.04, 1.5], dark_oak, wood_mat, 0.0);

        let mut tris = Vec::with_capacity(boxes.len() * 12);
        let mut bmin = [f32::INFINITY; 3];
        let mut bmax = [f32::NEG_INFINITY; 3];
        for bx in boxes {
            push_arch_box(
                &mut tris,
                &mut bmin,
                &mut bmax,
                bx.c,
                bx.h,
                [0.0, 0.0, 0.0, 1.0],
                bx.c,
                bx.color,
                bx.mat,
                bx.emission,
            );
        }
        let piece = DynamicPiece {
            body: 0x3200_0000_0000_0000,
            key: 0x3200_0000_0000_0000,
            triangles: tris,
            bounds_min: bmin,
            bounds_max: bmax,
            generation: 1,
        };
        self.static_piece = Some((wood_mat, piece.clone()));
        piece
    }

    /// Cached cascading prop stack (rebuilt only when `Unfolded` moves props).
    pub fn props_piece(&mut self, wood_mat: Option<usize>) -> DynamicPiece {
        if let Some((g, m, ref piece)) = self.cached_props
            && g == self.props_gen
            && m == wood_mat
        {
            return piece.clone();
        }
        let mut tris = Vec::with_capacity(self.props.len() * 60);
        let mut bmin = [f32::INFINITY; 3];
        let mut bmax = [f32::NEG_INFINITY; 3];
        let iron = [0.10, 0.10, 0.12];
        let bronze = [0.44, 0.30, 0.12];
        let urn_rim = [0.20, 0.13, 0.06];
        for p in &self.props {
            let basis = quat_basis(p.quat);
            let offset_pt = |ly: f32| -> [f32; 3] {
                [
                    p.center[0] + basis[1][0] * ly,
                    p.center[1] + basis[1][1] * ly,
                    p.center[2] + basis[1][2] * ly,
                ]
            };
            if p.use_wood {
                push_arch_box(
                    &mut tris,
                    &mut bmin,
                    &mut bmax,
                    p.center,
                    p.half,
                    p.quat,
                    p.rest_center,
                    p.color,
                    wood_mat,
                    p.emission,
                );
                // Forged-iron upper & lower strap bands framing each oak crate.
                for band_y in [-p.half[1] * 0.72, p.half[1] * 0.72] {
                    push_arch_box(
                        &mut tris,
                        &mut bmin,
                        &mut bmax,
                        offset_pt(band_y),
                        [p.half[0] + 0.012, 0.022, p.half[2] + 0.012],
                        p.quat,
                        [p.rest_center[0], p.rest_center[1] + band_y, p.rest_center[2]],
                        iron,
                        None,
                        0.0,
                    );
                }
            } else {
                // Smooth 12-sided revolved burnished brass amphora (foot, lower
                // stem, belly, waist band, shoulder, neck, lip rim) rotating as
                // one heirloom vessel.
                let profile: [(f32, f32, [f32; 3]); 9] = [
                    (-0.150, 0.088, bronze),
                    (-0.125, 0.098, bronze),
                    (-0.095, 0.068, urn_rim),
                    (-0.035, 0.132, p.color),
                    (0.028, 0.138, p.color),
                    (0.052, 0.118, iron),
                    (0.082, 0.086, p.color),
                    (0.122, 0.096, bronze),
                    (0.148, 0.118, urn_rim),
                ];
                let segs = 12usize;
                let mut xf_pt = |lx: f32, ly: f32, lz: f32| -> [f32; 3] {
                    let pt = [
                        p.center[0] + basis[0][0] * lx + basis[1][0] * ly + basis[2][0] * lz,
                        p.center[1] + basis[0][1] * lx + basis[1][1] * ly + basis[2][1] * lz,
                        p.center[2] + basis[0][2] * lx + basis[1][2] * ly + basis[2][2] * lz,
                    ];
                    for a in 0..3 {
                        bmin[a] = bmin[a].min(pt[a]);
                        bmax[a] = bmax[a].max(pt[a]);
                    }
                    pt
                };
                let xf_n = |lx: f32, ly: f32, lz: f32| -> [f32; 3] {
                    let nx = basis[0][0] * lx + basis[1][0] * ly + basis[2][0] * lz;
                    let ny = basis[0][1] * lx + basis[1][1] * ly + basis[2][1] * lz;
                    let nz = basis[0][2] * lx + basis[1][2] * ly + basis[2][2] * lz;
                    let l = (nx * nx + ny * ny + nz * nz).sqrt().max(1.0e-6);
                    [nx / l, ny / l, nz / l]
                };
                for w in 0..(profile.len() - 1) {
                    let (y0, r0, c0) = profile[w];
                    let (y1, r1, c1) = profile[w + 1];
                    let dy = y1 - y0;
                    let dr = r1 - r0;
                    let col = [
                        0.5 * (c0[0] + c1[0]),
                        0.5 * (c0[1] + c1[1]),
                        0.5 * (c0[2] + c1[2]),
                    ];
                    for s in 0..segs {
                        let a0 = (s as f32 / segs as f32) * std::f32::consts::TAU;
                        let a1 = ((s + 1) as f32 / segs as f32) * std::f32::consts::TAU;
                        let am = 0.5 * (a0 + a1);
                        let (s0, cs0) = a0.sin_cos();
                        let (s1, cs1) = a1.sin_cos();
                        let q00 = xf_pt(cs0 * r0, y0, s0 * r0);
                        let q10 = xf_pt(cs1 * r0, y0, s1 * r0);
                        let q11 = xf_pt(cs1 * r1, y1, s1 * r1);
                        let q01 = xf_pt(cs0 * r1, y1, s0 * r1);
                        let fn_l = xf_n(am.cos() * dy, -dr, am.sin() * dy);
                        let n0 = xf_n(cs0 * dy, -dr, s0 * dy);
                        let n1 = xf_n(cs1 * dy, -dr, s1 * dy);
                        let shade = 0.78 + 0.24 * (am.cos() * 0.6 + 0.4);
                        let tc = [col[0] * shade, col[1] * shade, col[2] * shade, 0.0];
                        for (va, vb, vc, na, nb, nc) in [
                            (q00, q10, q11, n0, n1, n1),
                            (q00, q11, q01, n0, n1, n0),
                        ] {
                            tris.push(ObservedTriangle {
                                p0: [va[0], va[1], va[2], 0.0],
                                p1: [vb[0], vb[1], vb[2], 0.0],
                                p2: [vc[0], vc[1], vc[2], -1.0],
                                normal: [fn_l[0], fn_l[1], fn_l[2], -1.0],
                                albedo: tc,
                                uv0: [0.0; 4],
                                uv1: [0.0; 4],
                                uv2: [0.0; 4],
                                corner_normals: [
                                    [na[0], na[1], na[2], 1.0],
                                    [nb[0], nb[1], nb[2], 0.0],
                                    [nc[0], nc[1], nc[2], 0.0],
                                ],
                            });
                        }
                    }
                }
                // Dark hollow rim cap inside amphora mouth.
                let (top_y, top_r, _) = profile[profile.len() - 1];
                let center_top = xf_pt(0.0, top_y - 0.015, 0.0);
                let up_n = xf_n(0.0, 1.0, 0.0);
                for s in 0..segs {
                    let a0 = (s as f32 / segs as f32) * std::f32::consts::TAU;
                    let a1 = ((s + 1) as f32 / segs as f32) * std::f32::consts::TAU;
                    let q0 = xf_pt(a0.cos() * top_r * 0.78, top_y - 0.008, a0.sin() * top_r * 0.78);
                    let q1 = xf_pt(a1.cos() * top_r * 0.78, top_y - 0.008, a1.sin() * top_r * 0.78);
                    tris.push(ObservedTriangle {
                        p0: [center_top[0], center_top[1], center_top[2], 0.0],
                        p1: [q1[0], q1[1], q1[2], 0.0],
                        p2: [q0[0], q0[1], q0[2], -1.0],
                        normal: [up_n[0], up_n[1], up_n[2], -1.0],
                        albedo: [0.06, 0.04, 0.02, 0.0],
                        uv0: [0.0; 4],
                        uv1: [0.0; 4],
                        uv2: [0.0; 4],
                        corner_normals: [[0.0; 4]; 3],
                    });
                }
            }
        }
        let piece = DynamicPiece {
            body: 0x3300_0000_0000_0000,
            key: 0x3300_0000_0000_0000,
            triangles: tris,
            bounds_min: bmin,
            bounds_max: bmax,
            generation: self.props_gen,
        };
        self.cached_props = Some((self.props_gen, wood_mat, piece.clone()));
        piece
    }
}

impl Default for GrandHall {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grand_hall_builds_static_architecture_and_cascades_prop_column_wake_up() {
        let mut hall = GrandHall::new();
        let arch = hall.static_piece(Some(1), &[[-6.8, 18.6]], &[[-3.5, 22.0]]);
        assert!(arch.triangles.len() >= 600, "expected rich architecture, got {}", arch.triangles.len());
        assert!(!hall.lifecycle.is_unfolded());
        let woke = hall.strike_props([4.08, 0.28, 15.85], [0.0, 0.0, 1.0], 14.0);
        assert_eq!(woke, 3, "hitting bottom crate should wake entire 3-prop column");
        assert!(hall.lifecycle.is_unfolded());
        for _ in 0..480 {
            hall.step(1.0 / 120.0);
        }
        assert!(!hall.lifecycle.is_unfolded(), "props should settle and re-enfold");
        assert_eq!(hall.lifecycle.refolds, 1);
    }
}
