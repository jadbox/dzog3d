//! Articulated double paneled oak door occupying `PORTAL_MIN..PORTAL_MAX`.
//!
//! Shares the exact `Enfolded ⇄ Unfolded → Re-enfolded` lifecycle (`UnfoldHandle`)
//! and uses rest-anchored procedural coordinates (`corner0.w == 2.0`) so wood
//! grain stays locked to each swinging leaf with zero wake-up pop or swim.

use rheo_dzog_render::field_scene::DynamicPiece;
use rheo_dzog_render::room::ObservedTriangle;

use super::scene::{PORTAL_MAX, PORTAL_MIN};
use super::unfold::UnfoldHandle;

const DOOR_Z: f32 = PORTAL_MIN[2]; // 20.0
const DOOR_BOTTOM: f32 = PORTAL_MIN[1]; // 0.0
const DOOR_TOP: f32 = PORTAL_MAX[1]; // 2.80
const DOOR_LEFT: f32 = PORTAL_MIN[0]; // 4.80
const DOOR_RIGHT: f32 = PORTAL_MAX[0]; // 7.20
const FRAME_W: f32 = 0.10;
const FRAME_D: f32 = 0.14;
const LEAF_THICK: f32 = 0.07;
const MAX_OPEN_RAD: f32 = 1.76; // ~101 degrees inward into the golden chamber

#[derive(Clone, Copy, Debug)]
struct LocalBox {
    /// Center & half-extents in the leaf's hinge-local frame (x=0 at hinge).
    cx: f32,
    cy: f32,
    cz: f32,
    hx: f32,
    hy: f32,
    hz: f32,
    color: [f32; 3],
    use_wood_material: bool,
    emission: f32,
}

/// Rich double oak door inside the back-wall gallery portal.
pub struct ArticulatedDoor {
    pub lifecycle: UnfoldHandle,
    /// Current swing angle in `[0.0, MAX_OPEN_RAD]`.
    pub angle: f32,
    /// Target swing angle (`0.0` closed, `MAX_OPEN_RAD` open).
    pub target: f32,
    /// Angular velocity (rad/s).
    pub omega: f32,
    pub is_open_target: bool,
    generation: u64,
    cached_piece: Option<(u64, DynamicPiece)>,
    frame_boxes: Vec<LocalBox>,
    left_leaf_boxes: Vec<LocalBox>,
    right_leaf_boxes: Vec<LocalBox>,
}

fn build_leaf_boxes(sign: f32, leaf_w: f32, leaf_h: f32) -> Vec<LocalBox> {
    let mut b = Vec::with_capacity(14);
    let oak_frame = [0.28, 0.16, 0.085];
    let oak_panel = [0.36, 0.21, 0.11];
    let iron = [0.10, 0.10, 0.11];
    let brass = [0.78, 0.58, 0.22];
    let stile_w = 0.13;
    let rail_h = 0.14;
    let mid_rail_y = 1.12;
    let half_t = LEAF_THICK * 0.5;
    let x_inner = sign * leaf_w;
    let x_mid = sign * (leaf_w * 0.5);

    // Outer stiles (full height)
    b.push(LocalBox {
        cx: sign * (stile_w * 0.5),
        cy: leaf_h * 0.5,
        cz: 0.0,
        hx: stile_w * 0.5,
        hy: leaf_h * 0.5,
        hz: half_t,
        color: oak_frame,
        use_wood_material: true,
        emission: 0.0,
    });
    b.push(LocalBox {
        cx: x_inner - sign * (stile_w * 0.5),
        cy: leaf_h * 0.5,
        cz: 0.0,
        hx: stile_w * 0.5,
        hy: leaf_h * 0.5,
        hz: half_t,
        color: oak_frame,
        use_wood_material: true,
        emission: 0.0,
    });

    // Bottom, middle, and top rails
    let span_hx = (leaf_w - 2.0 * stile_w) * 0.5;
    for (ry, rh) in [
        (rail_h * 0.5, rail_h * 0.5),
        (mid_rail_y, 0.08),
        (leaf_h - rail_h * 0.5, rail_h * 0.5),
    ] {
        b.push(LocalBox {
            cx: x_mid,
            cy: ry,
            cz: 0.0,
            hx: span_hx,
            hy: rh,
            hz: half_t,
            color: oak_frame,
            use_wood_material: true,
            emission: 0.0,
        });
    }

    // Two recessed inner panels (slightly thinner so highlights catch the bevel)
    let lo_y0 = rail_h;
    let lo_y1 = mid_rail_y - 0.08;
    let hi_y0 = mid_rail_y + 0.08;
    let hi_y1 = leaf_h - rail_h;
    for (y0, y1) in [(lo_y0, lo_y1), (hi_y0, hi_y1)] {
        b.push(LocalBox {
            cx: x_mid,
            cy: 0.5 * (y0 + y1),
            cz: 0.0,
            hx: span_hx + 0.005,
            hy: 0.5 * (y1 - y0) + 0.005,
            hz: half_t * 0.58,
            color: oak_panel,
            use_wood_material: true,
            emission: 0.0,
        });
        // Raised inner beveled boss inside each panel
        b.push(LocalBox {
            cx: x_mid,
            cy: 0.5 * (y0 + y1),
            cz: 0.0,
            hx: (span_hx - 0.06).max(0.05),
            hy: (0.5 * (y1 - y0) - 0.06).max(0.05),
            hz: half_t * 0.84,
            color: oak_frame,
            use_wood_material: true,
            emission: 0.0,
        });
    }

    // Two forged dark-iron strap hinges on the hinge stile (both faces)
    for hy in [0.48, 2.18] {
        b.push(LocalBox {
            cx: sign * 0.16,
            cy: hy,
            cz: 0.0,
            hx: 0.16,
            hy: 0.032,
            hz: half_t + 0.012,
            color: iron,
            use_wood_material: false,
            emission: 0.0,
        });
        // Cylindrical-ish hinge knuckle barrel
        b.push(LocalBox {
            cx: sign * 0.012,
            cy: hy,
            cz: 0.0,
            hx: 0.022,
            hy: 0.065,
            hz: half_t + 0.020,
            color: iron,
            use_wood_material: false,
            emission: 0.0,
        });
    }

    // Brass escutcheon plate + lever handle on the inner meeting stile
    let hx_handle = x_inner - sign * 0.085;
    b.push(LocalBox {
        cx: hx_handle,
        cy: 1.05,
        cz: 0.0,
        hx: 0.028,
        hy: 0.095,
        hz: half_t + 0.011,
        color: brass,
        use_wood_material: false,
        emission: 0.04,
    });
    // Horizontal lever protruding toward the hinge side on both sides
    b.push(LocalBox {
        cx: hx_handle - sign * 0.045,
        cy: 1.06,
        cz: -(half_t + 0.042),
        hx: 0.068,
        hy: 0.016,
        hz: 0.016,
        color: brass,
        use_wood_material: false,
        emission: 0.06,
    });
    b.push(LocalBox {
        cx: hx_handle - sign * 0.045,
        cy: 1.06,
        cz: half_t + 0.042,
        hx: 0.068,
        hy: 0.016,
        hz: 0.016,
        color: brass,
        use_wood_material: false,
        emission: 0.06,
    });
    b
}

fn push_box(
    tris: &mut Vec<ObservedTriangle>,
    bmin: &mut [f32; 3],
    bmax: &mut [f32; 3],
    hinge: [f32; 3],
    yaw: f32,
    bx: LocalBox,
    wood_material: Option<usize>,
) {
    let (sy, cy) = yaw.sin_cos();
    let basis = [[cy, 0.0, sy], [0.0, 1.0, 0.0], [-sy, 0.0, cy]];
    let transform = |lx: f32, ly: f32, lz: f32| -> [f32; 3] {
        [
            hinge[0] + basis[0][0] * lx + basis[2][0] * lz,
            hinge[1] + ly,
            hinge[2] + basis[0][2] * lx + basis[2][2] * lz,
        ]
    };
    let rest_pt = |lx: f32, ly: f32, lz: f32| -> [f32; 3] {
        [hinge[0] + lx, hinge[1] + ly, hinge[2] + lz]
    };
    let [x0, x1] = [bx.cx - bx.hx, bx.cx + bx.hx];
    let [y0, y1] = [bx.cy - bx.hy, bx.cy + bx.hy];
    let [z0, z1] = [bx.cz - bx.hz, bx.cz + bx.hz];
    let v = [
        transform(x0, y0, z0),
        transform(x1, y0, z0),
        transform(x1, y1, z0),
        transform(x0, y1, z0),
        transform(x0, y0, z1),
        transform(x1, y0, z1),
        transform(x1, y1, z1),
        transform(x0, y1, z1),
    ];
    let rv = [
        rest_pt(x0, y0, z0),
        rest_pt(x1, y0, z0),
        rest_pt(x1, y1, z0),
        rest_pt(x0, y1, z0),
        rest_pt(x0, y0, z1),
        rest_pt(x1, y0, z1),
        rest_pt(x1, y1, z1),
        rest_pt(x0, y1, z1),
    ];
    for p in &v {
        for a in 0..3 {
            bmin[a] = bmin[a].min(p[a]);
            bmax[a] = bmax[a].max(p[a]);
        }
    }
    let use_synth = bx.use_wood_material && wood_material.is_some();
    let normal_w = if use_synth {
        -2.0 - wood_material.unwrap() as f32
    } else {
        -1.0
    };
    let faces: [([usize; 4], usize, f32, f32, [usize; 2]); 6] = [
        ([0, 3, 2, 1], 2, -1.0, 1.00, [0, 1]),
        ([4, 5, 6, 7], 2, 1.0, 0.96, [0, 1]),
        ([0, 4, 7, 3], 0, -1.0, 0.86, [2, 1]),
        ([1, 2, 6, 5], 0, 1.0, 0.86, [2, 1]),
        ([3, 7, 6, 2], 1, 1.0, 0.92, [0, 2]),
        ([0, 1, 5, 4], 1, -1.0, 0.74, [0, 2]),
    ];
    for (idx, axis, sign, shade, uv_axes) in faces {
        let n = [
            basis[axis][0] * sign,
            basis[axis][1] * sign,
            basis[axis][2] * sign,
        ];
        let col = [
            bx.color[0] * shade,
            bx.color[1] * shade,
            bx.color[2] * shade,
        ];
        let local_uv = |r: [f32; 3]| -> [f32; 2] {
            let ext = [2.0 * bx.hx, 2.0 * bx.hy, 2.0 * bx.hz];
            let ctr = [hinge[0] + bx.cx, hinge[1] + bx.cy, hinge[2] + bx.cz];
            [
                ((r[uv_axes[0]] - ctr[uv_axes[0]]) / ext[uv_axes[0]].max(0.05) + 0.5)
                    .clamp(0.0, 1.0),
                ((r[uv_axes[1]] - ctr[uv_axes[1]]) / ext[uv_axes[1]].max(0.05) + 0.5)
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
            let u0 = local_uv(r0);
            let u1 = local_uv(r1);
            let u2 = local_uv(r2);
            let corner_normals = if use_synth {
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
                albedo: [col[0], col[1], col[2], bx.emission],
                uv0: [0.0, 0.0, u0[0], u0[1]],
                uv1: [0.0, 0.0, u1[0], u1[1]],
                uv2: [0.0, 0.0, u2[0], u2[1]],
                corner_normals,
            });
        }
    }
}

impl ArticulatedDoor {
    pub fn new() -> Self {
        let clear_w = (DOOR_RIGHT - DOOR_LEFT) - 2.0 * FRAME_W;
        let leaf_w = clear_w * 0.5 - 0.004;
        let leaf_h = (DOOR_TOP - DOOR_BOTTOM) - FRAME_W - 0.01;
        let frame_col = [0.22, 0.13, 0.07];
        let arch_col = [0.26, 0.15, 0.08];
        let frame_boxes = vec![
            // Left & right jambs
            LocalBox {
                cx: DOOR_LEFT + FRAME_W * 0.5,
                cy: 0.5 * (DOOR_BOTTOM + DOOR_TOP),
                cz: DOOR_Z,
                hx: FRAME_W * 0.5,
                hy: 0.5 * (DOOR_TOP - DOOR_BOTTOM),
                hz: FRAME_D * 0.5,
                color: frame_col,
                use_wood_material: true,
                emission: 0.0,
            },
            LocalBox {
                cx: DOOR_RIGHT - FRAME_W * 0.5,
                cy: 0.5 * (DOOR_BOTTOM + DOOR_TOP),
                cz: DOOR_Z,
                hx: FRAME_W * 0.5,
                hy: 0.5 * (DOOR_TOP - DOOR_BOTTOM),
                hz: FRAME_D * 0.5,
                color: frame_col,
                use_wood_material: true,
                emission: 0.0,
            },
            // Top lintel & molded architrave header
            LocalBox {
                cx: 0.5 * (DOOR_LEFT + DOOR_RIGHT),
                cy: DOOR_TOP - FRAME_W * 0.5,
                cz: DOOR_Z,
                hx: 0.5 * (DOOR_RIGHT - DOOR_LEFT),
                hy: FRAME_W * 0.5,
                hz: FRAME_D * 0.5,
                color: frame_col,
                use_wood_material: true,
                emission: 0.0,
            },
            LocalBox {
                cx: 0.5 * (DOOR_LEFT + DOOR_RIGHT),
                cy: DOOR_TOP + 0.04,
                cz: DOOR_Z - 0.04,
                hx: 0.5 * (DOOR_RIGHT - DOOR_LEFT) + 0.09,
                hy: 0.055,
                hz: FRAME_D * 0.5 + 0.05,
                color: arch_col,
                use_wood_material: true,
                emission: 0.0,
            },
        ];
        Self {
            lifecycle: UnfoldHandle::new(0.18),
            angle: 0.0,
            target: 0.0,
            omega: 0.0,
            is_open_target: false,
            generation: 1,
            cached_piece: None,
            frame_boxes,
            left_leaf_boxes: build_leaf_boxes(1.0, leaf_w, leaf_h),
            right_leaf_boxes: build_leaf_boxes(-1.0, leaf_w, leaf_h),
        }
    }

    pub fn openness(&self) -> f32 {
        (self.angle / MAX_OPEN_RAD).clamp(0.0, 1.0)
    }

    pub fn toggle(&mut self) {
        self.is_open_target = !self.is_open_target;
        self.target = if self.is_open_target {
            MAX_OPEN_RAD
        } else {
            0.0
        };
        self.lifecycle.wake();
    }

    pub fn set_open(&mut self, open: bool) {
        if self.is_open_target != open {
            self.toggle();
        }
    }

    /// Nudge door slightly from a projectile impact.
    pub fn nudge(&mut self, impulse_rad_s: f32) {
        self.lifecycle.wake();
        self.omega += impulse_rad_s;
        if self.omega > 1.0 && !self.is_open_target {
            self.is_open_target = true;
            self.target = MAX_OPEN_RAD;
        }
    }

    /// Advance spring-damped hinge physics only while `Unfolded`.
    /// Returns `true` if openness changed or the door just re-enfolded.
    pub fn step(&mut self, dt: f32) -> bool {
        if !self.lifecycle.is_unfolded() {
            return false;
        }
        let stiffness = 14.0;
        let damping = 5.4;
        let err = self.target - self.angle;
        let accel = err * stiffness - self.omega * damping;
        self.omega += accel * dt;
        self.angle = (self.angle + self.omega * dt).clamp(0.0, MAX_OPEN_RAD + 0.04);
        let moving = err.abs() > 0.004 || self.omega.abs() > 0.012;
        if !moving {
            self.angle = self.target;
            self.omega = 0.0;
        }
        self.generation = self.generation.wrapping_add(1);
        self.cached_piece = None;
        let _refolded = self.lifecycle.tick(moving, dt);
        true
    }

    /// Single `DynamicPiece` (cached while `Enfolded` → zero CPU rebuild when idle).
    pub fn dynamic_piece(&mut self, wood_material: Option<usize>) -> DynamicPiece {
        if let Some((gen_key, ref piece)) = self.cached_piece
            && gen_key == self.generation
        {
            return piece.clone();
        }
        let count = (self.frame_boxes.len()
            + self.left_leaf_boxes.len()
            + self.right_leaf_boxes.len())
            * 12;
        let mut tris = Vec::with_capacity(count);
        let mut bmin = [f32::INFINITY; 3];
        let mut bmax = [f32::NEG_INFINITY; 3];
        for &bx in &self.frame_boxes {
            push_box(&mut tris, &mut bmin, &mut bmax, [0.0; 3], 0.0, bx, wood_material);
        }
        let left_hinge = [DOOR_LEFT + FRAME_W, DOOR_BOTTOM, DOOR_Z];
        let right_hinge = [DOOR_RIGHT - FRAME_W, DOOR_BOTTOM, DOOR_Z];
        // Both leaves swing inward (+z into the golden candle chamber).
        for &bx in &self.left_leaf_boxes {
            push_box(
                &mut tris,
                &mut bmin,
                &mut bmax,
                left_hinge,
                self.angle,
                bx,
                wood_material,
            );
        }
        for &bx in &self.right_leaf_boxes {
            push_box(
                &mut tris,
                &mut bmin,
                &mut bmax,
                right_hinge,
                -self.angle,
                bx,
                wood_material,
            );
        }
        let piece = DynamicPiece {
            body: 0x3100_0000_0000_0000,
            key: 0x3100_0000_0000_0000,
            triangles: tris,
            bounds_min: bmin,
            bounds_max: bmax,
            generation: self.generation,
        };
        self.cached_piece = Some((self.generation, piece.clone()));
        piece
    }
}

impl Default for ArticulatedDoor {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn door_unfolds_on_toggle_opens_smoothly_and_refolds_at_rest() {
        let mut door = ArticulatedDoor::new();
        assert!(!door.lifecycle.is_unfolded());
        assert_eq!(door.openness(), 0.0);
        door.toggle();
        assert!(door.lifecycle.is_unfolded());
        for _ in 0..360 {
            door.step(1.0 / 120.0);
        }
        assert!((door.openness() - 1.0).abs() < 0.02);
        assert!(!door.lifecycle.is_unfolded(), "door should re-enfold when settled");
        assert_eq!(door.lifecycle.refolds, 1);

        let piece = door.dynamic_piece(Some(1));
        assert!(piece.triangles.len() >= 300);
        assert!(piece.triangles.iter().any(|t| t.corner_normals[0][3] == 2.0));

        door.toggle();
        for _ in 0..360 {
            door.step(1.0 / 120.0);
        }
        assert!(door.openness() < 0.02);
        assert!(!door.lifecycle.is_unfolded());
        assert_eq!(door.lifecycle.refolds, 2);
    }
}
