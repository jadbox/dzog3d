//! Implicate-order masonry fracture bay for `demo3d` showcase mode.
//!
//! No rigid-body engine, no constraint solver, no brick-brick broadphase:
//! - One expanding scalar fracture wave `Φ(p, t)` sweeps outward from the
//!   cannonball impact along mortar-anisotropic running-bond courses.
//! - Each real 3D rectangular brick holon reads that wave and unfolds from
//!   `Bound` into `Free` with momentum transfer from the shot + `∇Φ`, and
//!   angular velocity from the PGA bivector torque `r × v̂`.
//! - A brief amber active-information glow rides the wave front via
//!   `tri.albedo.w` (emission), rendered by the exact same BVH/raytracer.
//! - Free bricks resolve analytically against the single room floor `y = 0`
//!   with bounce, friction, and broad-face flattening, settling cleanly.

use rheo_dzog_render::field_scene::DynamicPiece;
use rheo_dzog_render::room::{Capsule, ObservedTriangle};

use super::unfold::UnfoldHandle;

/// Exact match to `room.wgsl`'s `BRICK_PITCH = 0.44` running-bond courses.
pub const BRICK_W: f32 = 0.44;
pub const BRICK_H: f32 = 0.22;
pub const BRICK_D: f32 = 0.22;
/// Zero mortar gap on rest-anchored bricks: `room.wgsl`'s `brick_color()`
/// draws the exact mortar joints so intact bricks vanish seamlessly into the wall.
const MORTAR_GAP_X: f32 = 0.0;
const MORTAR_GAP_Y: f32 = 0.0;

/// Breachable bay inside the left back brick wall (front face flush with static
/// panels at `z = 19.96`, extending `BRICK_D = 0.22 m` backward).
pub const BAY_MIN_X: f32 = -7.92;
pub const BAY_MAX_X: f32 = -4.52;
pub const BAY_MIN_Y: f32 = 0.0;
pub const BAY_MAX_Y: f32 = 3.52; // 16 exact courses
pub const BAY_CENTER_Z: f32 = 20.07;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BrickState {
    Bound,
    Free,
    Settled,
}

#[derive(Clone, Copy, Debug)]
struct BrickHolon {
    center: [f32; 3],
    /// Original rest-space center so `room.wgsl` (`corner0.w == 2.0`) anchors
    /// procedural `brick_color()` to the brick as it flies and tumbles.
    rest_center: [f32; 3],
    half: [f32; 3],
    /// Unit quaternion `[x, y, z, w]`.
    quat: [f32; 4],
    vel: [f32; 3],
    omega: [f32; 3],
    albedo: [f32; 3],
    state: BrickState,
    /// Arrival delay (s) from the active fracture wave, or `f32::INFINITY`.
    trigger_time: f32,
    /// Time elapsed since release (drives active-info wave-front emission).
    age: f32,
    /// Pending impact impulse applied when the wave unlocks this brick.
    pending_vel: [f32; 3],
    pending_omega: [f32; 3],
    /// Core bricks cleave into 2-3 chipped half-bricks on release.
    cleave_on_release: bool,
    emission: f32,
    seed: u32,
}

#[derive(Clone, Copy, Debug)]
struct DustPuff {
    pos: [f32; 3],
    vel: [f32; 3],
    radius: f32,
    age: f32,
    life: f32,
    color: [f32; 3],
}

#[derive(Clone, Copy, Debug)]
struct FractureWave {
    origin: [f32; 3],
    age: f32,
    speed: f32,
}

/// Real 3D running-bond brick bay driven by a single expanding fracture wave.
pub struct MasonryBay {
    pub lifecycle: UnfoldHandle,
    bricks: Vec<BrickHolon>,
    waves: Vec<FractureWave>,
    dust: Vec<DustPuff>,
    generation: u64,
    dirty: bool,
    hits: u32,
}

fn push_circle_out_aabb_xz(
    mut xz: [f32; 2],
    radius: f32,
    bmin: [f32; 2],
    bmax: [f32; 2],
) -> [f32; 2] {
    let cx = xz[0].clamp(bmin[0], bmax[0]);
    let cz = xz[1].clamp(bmin[1], bmax[1]);
    let dx = xz[0] - cx;
    let dz = xz[1] - cz;
    let d2 = dx * dx + dz * dz;
    if d2 >= radius * radius {
        return xz;
    }
    if d2 > 1.0e-8 {
        let d = d2.sqrt();
        let push = radius - d;
        xz[0] += (dx / d) * push;
        xz[1] += (dz / d) * push;
    } else {
        // Inside the box: push out through the nearest face.
        let left = (xz[0] - bmin[0]).abs();
        let right = (bmax[0] - xz[0]).abs();
        let back = (xz[1] - bmin[1]).abs();
        let front = (bmax[1] - xz[1]).abs();
        let m = left.min(right).min(back).min(front);
        if m == left {
            xz[0] = bmin[0] - radius;
        } else if m == right {
            xz[0] = bmax[0] + radius;
        } else if m == back {
            xz[1] = bmin[1] - radius;
        } else {
            xz[1] = bmax[1] + radius;
        }
    }
    xz
}

fn hash_u32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    x
}

fn hash_f32(seed: u32) -> f32 {
    (hash_u32(seed) & 0x00ff_ffff) as f32 / 0x0100_0000 as f32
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

/// Rotation matrix columns `(rx, ry, rz)` from a unit quaternion.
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

fn brick_albedo(col: i32, row: i32) -> [f32; 3] {
    let base = [0.30f32, 0.17, 0.115];
    let id = ((col as u32).wrapping_mul(73856093)) ^ ((row as u32).wrapping_mul(19349663));
    let tone = if hash_f32(id) > 0.5 { 0.78 } else { 0.56 };
    let overfired = if hash_f32(id ^ 0x53a1) > 0.85 { 0.58 } else { 1.0 };
    let warm = hash_f32(id ^ 0x91e7);
    let tint = [
        0.88 + 0.26 * warm,
        0.96 - 0.08 * warm,
        1.06 - 0.24 * warm,
    ];
    let grain = 0.90 + 0.20 * hash_f32(id ^ 0xc77d);
    [
        (base[0] * tone * overfired * tint[0] * grain).clamp(0.04, 0.90),
        (base[1] * tone * overfired * tint[1] * grain).clamp(0.03, 0.80),
        (base[2] * tone * overfired * tint[2] * grain).clamp(0.02, 0.70),
    ]
}

impl MasonryBay {
    pub fn new() -> Self {
        let mut bricks = Vec::with_capacity(140);
        let rows = ((BAY_MAX_Y - BAY_MIN_Y) / BRICK_H).round() as i32;
        for row in 0..rows {
            let cy = BAY_MIN_Y + (row as f32 + 0.5) * BRICK_H;
            let row_offset = if row % 2 != 0 { BRICK_W * 0.5 } else { 0.0 };
            let mut col = -1i32;
            loop {
                let x0 = (BAY_MIN_X + col as f32 * BRICK_W + row_offset).max(BAY_MIN_X);
                let x1 = (BAY_MIN_X + (col + 1) as f32 * BRICK_W + row_offset).min(BAY_MAX_X);
                if x0 >= BAY_MAX_X - 1.0e-3 {
                    break;
                }
                col += 1;
                let w = x1 - x0;
                if w < 0.08 {
                    continue;
                }
                let seed = hash_u32(((col as u32) << 8) ^ (row as u32) ^ 0x4b1c_2026);
                let cx = 0.5 * (x0 + x1);
                let hx = (w * 0.5 - MORTAR_GAP_X * 0.5).max(0.02);
                let hy = BRICK_H * 0.5 - MORTAR_GAP_Y * 0.5;
                let hz = BRICK_D * 0.5;
                // Exact flush front face at z = 19.96 (zero seam vs static panels).
                bricks.push(BrickHolon {
                    center: [cx, cy, BAY_CENTER_Z],
                    rest_center: [cx, cy, BAY_CENTER_Z],
                    half: [hx, hy, hz],
                    quat: [0.0, 0.0, 0.0, 1.0],
                    vel: [0.0; 3],
                    omega: [0.0; 3],
                    albedo: brick_albedo(col, row),
                    state: BrickState::Bound,
                    trigger_time: f32::INFINITY,
                    age: 0.0,
                    pending_vel: [0.0; 3],
                    pending_omega: [0.0; 3],
                    cleave_on_release: false,
                    emission: 0.0,
                    seed,
                });
            }
        }
        Self {
            lifecycle: UnfoldHandle::new(0.25),
            bricks,
            waves: Vec::new(),
            dust: Vec::new(),
            generation: 1,
            dirty: true,
            hits: 0,
        }
    }

    /// Push a player circle `(x, z, radius)` spanning `[y_min, y_max]` out of
    /// every still-`Bound` brick in the bay. Once a cannonball opens a hole
    /// wide and tall enough for the capsule, the player walks straight through.
    pub fn push_out_bound(
        &self,
        mut xz: [f32; 2],
        radius: f32,
        y_min: f32,
        y_max: f32,
    ) -> [f32; 2] {
        for b in &self.bricks {
            if b.state != BrickState::Bound {
                continue;
            }
            if b.center[1] + b.half[1] < y_min || b.center[1] - b.half[1] > y_max {
                continue;
            }
            xz = push_circle_out_aabb_xz(
                xz,
                radius,
                [b.center[0] - b.half[0], b.center[2] - b.half[2]],
                [b.center[0] + b.half[0], b.center[2] + b.half[2]],
            );
        }
        xz
    }

    pub fn in_bay(p: [f32; 3], pad: f32) -> bool {
        p[0] >= BAY_MIN_X - pad
            && p[0] <= BAY_MAX_X + pad
            && p[1] >= BAY_MIN_Y - pad
            && p[1] <= BAY_MAX_Y + pad
    }

    pub fn hits(&self) -> u32 {
        self.hits
    }

    pub fn bound_count(&self) -> usize {
        self.bricks
            .iter()
            .filter(|b| b.state == BrickState::Bound)
            .count()
    }

    pub fn free_count(&self) -> usize {
        self.bricks
            .iter()
            .filter(|b| b.state == BrickState::Free)
            .count()
    }

    pub fn settled_count(&self) -> usize {
        self.bricks
            .iter()
            .filter(|b| b.state == BrickState::Settled)
            .count()
    }

    /// Seed one expanding implicate fracture wave from a cannonball impact.
    /// Returns the number of bricks scheduled to unfold from the wall.
    pub fn strike(&mut self, origin: [f32; 3], direction: [f32; 3], speed: f32) -> usize {
        self.lifecycle.wake();
        self.hits += 1;
        let dlen = (direction[0] * direction[0]
            + direction[1] * direction[1]
            + direction[2] * direction[2])
            .sqrt()
            .max(1.0e-6);
        let dir = [direction[0] / dlen, direction[1] / dlen, direction[2] / dlen];
        let wave_speed = 9.2f32;
        self.waves.push(FractureWave {
            origin: [origin[0], origin[1], BAY_CENTER_Z],
            age: 0.0,
            speed: wave_speed,
        });

        let mut scheduled = 0usize;
        let shot_scale = (speed / 17.0).clamp(0.6, 1.8);
        for brick in &mut self.bricks {
            if brick.state != BrickState::Bound {
                continue;
            }
            let rx = brick.center[0] - origin[0];
            let ry = brick.center[1] - origin[1];
            // Running-bond anisotropy: cracks propagate slightly wider along
            // horizontal bed mortar joints than vertically across bricks.
            let aniso_r = ((rx * 0.86) * (rx * 0.86) + ry * ry).sqrt();
            let j = hash_f32(brick.seed ^ self.hits.wrapping_mul(0x9e37));
            let threshold_r = 0.94 + 0.34 * j;
            if aniso_r > threshold_r {
                continue;
            }
            let delay = (aniso_r / wave_speed).max(0.0);
            if delay >= brick.trigger_time {
                continue;
            }
            brick.trigger_time = delay;

            let rlen = (rx * rx + ry * ry).sqrt().max(0.08);
            let ux = rx / rlen;
            let uy = ry / rlen;
            let core_w = (1.0 - (aniso_r / threshold_r).clamp(0.0, 1.0)).powf(0.85);
            // Core bricks blast cleanly forward into the lit chamber; outer
            // stepped bricks spill both forward and back onto the main floor!
            let back_spill = aniso_r > 0.46 && j > 0.56;
            let z_sign = if back_spill { -1.0 } else { 1.0 };
            let thru = if back_spill {
                (1.1 + 1.5 * j) * shot_scale
            } else {
                (2.2 + 5.8 * core_w + 1.4 * j) * shot_scale
            };
            let radial = (1.0 + 2.4 * core_w) * (0.65 + 0.7 * j) * shot_scale;
            let vel = [
                dir[0] * thru * z_sign + ux * radial,
                dir[1] * thru * z_sign + uy * radial * 0.72 + 0.65 + 1.2 * core_w,
                dir[2] * thru * z_sign,
            ];
            // Pure PGA bivector torque: ω = κ (r × v̂) + small brick-corner asymmetry.
            let tscale = (2.6 + 5.2 * core_w) * shot_scale;
            let omega = [
                (ry * dir[2] * z_sign) * tscale + (hash_f32(brick.seed ^ 0x31) - 0.5) * 3.8,
                (-rx * dir[2] * z_sign) * tscale + (hash_f32(brick.seed ^ 0x73) - 0.5) * 3.8,
                (rx * uy - ry * ux) * 1.4 + (hash_f32(brick.seed ^ 0xa9) - 0.5) * 3.0,
            ];
            brick.pending_vel = vel;
            brick.pending_omega = omega;
            brick.cleave_on_release = aniso_r < 0.52;
            scheduled += 1;
        }

        // Spawn fine mortar grit & brick chips ejected along the breach wave.
        for i in 0..24u32 {
            let s = hash_u32(i.wrapping_mul(0x27d4_eb2d) ^ self.hits.wrapping_mul(0x85eb_ca6b));
            let ang = hash_f32(s) * std::f32::consts::TAU;
            let sp = 0.9 + 3.2 * hash_f32(s ^ 0x17);
            let side = if hash_f32(s ^ 0x29) > 0.38 { -1.0 } else { 1.0 };
            self.dust.push(DustPuff {
                pos: [
                    origin[0] + ang.cos() * 0.20,
                    origin[1] + ang.sin() * 0.20,
                    BAY_CENTER_Z + side * 0.14,
                ],
                vel: [
                    ang.cos() * sp * 0.90,
                    ang.sin() * sp * 0.65 + 1.1,
                    side * (1.2 + 2.8 * hash_f32(s ^ 0x41)),
                ],
                radius: 0.016 + 0.018 * hash_f32(s ^ 0x55),
                age: 0.0,
                life: 0.55 + 0.55 * hash_f32(s ^ 0x6b),
                color: [0.68, 0.46, 0.30],
            });
        }
        self.dirty = true;
        scheduled
    }

    pub fn step(&mut self, dt: f32) {
        if dt <= 0.0 {
            return;
        }
        let mut any_moved = false;
        let mut cleaved: Vec<BrickHolon> = Vec::new();
        for wave in &mut self.waves {
            wave.age += dt;
        }

        // 1. Check active-information wave front glow & unlock scheduled bricks.
        for brick in &mut self.bricks {
            if brick.state != BrickState::Bound {
                continue;
            }
            let mut glow = 0.0f32;
            for wave in &self.waves {
                let rx = brick.center[0] - wave.origin[0];
                let ry = brick.center[1] - wave.origin[1];
                let d = ((rx * 0.86) * (rx * 0.86) + ry * ry).sqrt();
                let front = wave.age * wave.speed;
                let band = (d - front).abs();
                if band < 0.36 && wave.age < 0.42 {
                    let w = 1.0 - band / 0.36;
                    let fade = (1.0 - wave.age / 0.42).max(0.0);
                    glow = glow.max(w * w * fade * 0.55);
                }
            }
            if (glow - brick.emission).abs() > 0.01 {
                brick.emission = glow;
                any_moved = true;
            }
            if brick.trigger_time.is_finite() {
                brick.trigger_time -= dt;
                if brick.trigger_time <= 0.0 {
                    brick.state = BrickState::Free;
                    brick.trigger_time = f32::INFINITY;
                    brick.vel = brick.pending_vel;
                    brick.omega = brick.pending_omega;
                    brick.age = 0.0;
                    brick.emission = 0.42;
                    any_moved = true;

                    // Core bricks cleave cleanly into 2 chipped half-bricks so
                    // the breach core feels shattered rather than purely whole blocks.
                    if brick.cleave_on_release && brick.half[0] > 0.12 {
                        let split_x = brick.half[0] * (0.42 + 0.18 * hash_f32(brick.seed ^ 0x99));
                        let left_hx = split_x - 0.004;
                        let right_hx = brick.half[0] - split_x - 0.004;
                        if left_hx > 0.05 && right_hx > 0.05 {
                            let orig_cx = brick.center[0];
                            let orig_rcx = brick.rest_center[0];
                            let mut shard = *brick;
                            brick.half[0] = left_hx;
                            let dl = (brick.half[0] + 0.008) * 0.5;
                            brick.center[0] = orig_cx - dl;
                            brick.rest_center[0] = orig_rcx - dl;
                            brick.vel[0] -= 0.7;
                            shard.half[0] = right_hx;
                            let dr = (shard.half[0] + 0.008) * 0.5;
                            shard.center[0] = orig_cx + dr;
                            shard.rest_center[0] = orig_rcx + dr;
                            shard.vel[0] += 0.85;
                            shard.vel[1] += 0.45;
                            shard.omega[0] += 2.2;
                            shard.omega[2] -= 2.4;
                            shard.cleave_on_release = false;
                            shard.seed = hash_u32(brick.seed ^ 0xdead_beef);
                            shard.albedo = shard.albedo.map(|c| (c * 0.86).max(0.05));
                            cleaved.push(shard);
                        }
                        brick.cleave_on_release = false;
                    }
                }
            }
        }
        self.bricks.extend(cleaved);

        // 2. Integrate free 3D bricks with analytic floor bounce & broad-face settle.
        for brick in &mut self.bricks {
            if brick.state != BrickState::Free {
                continue;
            }
            any_moved = true;
            brick.age += dt;
            brick.emission = (0.42 * (1.0 - brick.age * 2.8)).max(0.0);
            brick.vel[1] -= 9.81 * dt;
            let drag = (1.0 - 0.20 * dt).max(0.0);
            brick.vel[0] *= drag;
            brick.vel[2] *= drag;
            brick.center[0] += brick.vel[0] * dt;
            brick.center[1] += brick.vel[1] * dt;
            brick.center[2] += brick.vel[2] * dt;
            brick.quat = quat_integrate(brick.quat, brick.omega, dt);

            // Keep rubble inside the room side walls.
            if brick.center[0] < -7.75 {
                brick.center[0] = -7.75;
                brick.vel[0] = -brick.vel[0] * 0.35;
            }
            if brick.center[2] > 23.65 {
                brick.center[2] = 23.65;
                brick.vel[2] = -brick.vel[2] * 0.32;
            }

            // Analytic floor contact using rotated box lowest extent `hy`.
            let basis = quat_basis(brick.quat);
            let hy = basis[0][1].abs() * brick.half[0]
                + basis[1][1].abs() * brick.half[1]
                + basis[2][1].abs() * brick.half[2];
            if brick.center[1] - hy < 0.0 {
                brick.center[1] = hy;
                if brick.vel[1] < 0.0 {
                    if brick.vel[1].abs() > 0.75 {
                        brick.vel[1] = -brick.vel[1] * 0.26;
                        brick.vel[0] *= 0.64;
                        brick.vel[2] *= 0.64;
                        brick.omega[0] *= 0.56;
                        brick.omega[1] *= 0.56;
                        brick.omega[2] *= 0.56;
                    } else {
                        brick.vel[1] = 0.0;
                        brick.vel[0] *= 0.72;
                        brick.vel[2] *= 0.72;
                        brick.omega[0] *= 0.65;
                        brick.omega[1] *= 0.65;
                        brick.omega[2] *= 0.65;
                        // Gentle flattening torque pulls settled bricks onto a broad face.
                        let tilt_x = basis[1][1];
                        if tilt_x.abs() < 0.96 {
                            brick.quat[0] *= 0.88;
                            brick.quat[2] *= 0.88;
                            brick.quat = quat_norm(brick.quat);
                        }
                    }
                }
                let speed2 = brick.vel[0] * brick.vel[0]
                    + brick.vel[1] * brick.vel[1]
                    + brick.vel[2] * brick.vel[2];
                let spin2 = brick.omega[0] * brick.omega[0]
                    + brick.omega[1] * brick.omega[1]
                    + brick.omega[2] * brick.omega[2];
                if speed2 < 0.04 && spin2 < 0.16 && brick.age > 0.45 {
                    brick.vel = [0.0; 3];
                    brick.omega = [0.0; 3];
                    brick.emission = 0.0;
                    brick.state = BrickState::Settled;
                }
            }
        }

        // 3. Step fine mortar grit & chips under gravity.
        if !self.dust.is_empty() {
            any_moved = true;
            for puff in &mut self.dust {
                puff.age += dt;
                puff.vel[1] -= 7.8 * dt;
                let d = (1.0 - 0.8 * dt).max(0.0);
                puff.vel[0] *= d;
                puff.vel[2] *= d;
                puff.pos[0] += puff.vel[0] * dt;
                puff.pos[1] = (puff.pos[1] + puff.vel[1] * dt).max(0.02);
                puff.pos[2] += puff.vel[2] * dt;
            }
            self.dust.retain(|p| p.age < p.life);
        }

        self.waves.retain(|w| w.age < 0.55);
        let active = !self.waves.is_empty()
            || !self.dust.is_empty()
            || self.bricks.iter().any(|b| b.state == BrickState::Free);
        let _refolded = self.lifecycle.tick(active, dt);
        if any_moved {
            self.generation = self.generation.wrapping_add(1);
            self.dirty = true;
        }
    }

    pub fn dust_capsules(&self) -> Vec<Capsule> {
        self.dust
            .iter()
            .map(|p| {
                let fade = (1.0 - p.age / p.life).clamp(0.0, 1.0);
                Capsule::new(
                    p.pos,
                    p.pos,
                    p.radius * (0.4 + 0.6 * fade),
                    p.color,
                    0.55 * fade * fade,
                )
            })
            .collect()
    }

    /// Pack all 3D bricks (Bound + Free + Settled) into a single `DynamicPiece`.
    /// When `brick_material` is `Some(idx)`, every brick uses the exact same
    /// `hit.synth` slot as the static wall and stores rest-space corners in
    /// `corner_normals` (`corner0.w == 2.0`) for **0 px** wake-up seam.
    pub fn dynamic_piece(&mut self, brick_material: Option<usize>) -> DynamicPiece {
        let normal_w = brick_material.map_or(-1.0, |idx| -2.0 - idx as f32);
        let use_rest = brick_material.is_some();
        let mut tris = Vec::with_capacity(self.bricks.len() * 12);
        let mut bmin = [f32::INFINITY; 3];
        let mut bmax = [f32::NEG_INFINITY; 3];
        for brick in &self.bricks {
            let basis = quat_basis(brick.quat);
            let [hx, hy, hz] = brick.half;
            let c = brick.center;
            let rc = brick.rest_center;
            let corner = |sx: f32, sy: f32, sz: f32| -> [f32; 3] {
                [
                    c[0] + basis[0][0] * sx * hx + basis[1][0] * sy * hy + basis[2][0] * sz * hz,
                    c[1] + basis[0][1] * sx * hx + basis[1][1] * sy * hy + basis[2][1] * sz * hz,
                    c[2] + basis[0][2] * sx * hx + basis[1][2] * sy * hy + basis[2][2] * sz * hz,
                ]
            };
            let rest_corner = |sx: f32, sy: f32, sz: f32| -> [f32; 3] {
                [rc[0] + sx * hx, rc[1] + sy * hy, rc[2] + sz * hz]
            };
            let v = [
                corner(-1.0, -1.0, -1.0), // 0
                corner(1.0, -1.0, -1.0),  // 1
                corner(1.0, 1.0, -1.0),   // 2
                corner(-1.0, 1.0, -1.0),  // 3
                corner(-1.0, -1.0, 1.0),  // 4
                corner(1.0, -1.0, 1.0),   // 5
                corner(1.0, 1.0, 1.0),    // 6
                corner(-1.0, 1.0, 1.0),   // 7
            ];
            let rv = [
                rest_corner(-1.0, -1.0, -1.0),
                rest_corner(1.0, -1.0, -1.0),
                rest_corner(1.0, 1.0, -1.0),
                rest_corner(-1.0, 1.0, -1.0),
                rest_corner(-1.0, -1.0, 1.0),
                rest_corner(1.0, -1.0, 1.0),
                rest_corner(1.0, 1.0, 1.0),
                rest_corner(-1.0, 1.0, 1.0),
            ];
            for p in &v {
                for a in 0..3 {
                    bmin[a] = bmin[a].min(p[a]);
                    bmax[a] = bmax[a].max(p[a]);
                }
            }
            // Outward face quads `(i0, i1, i2, i3, local_normal_axis, sign, shade)`.
            let faces: [([usize; 4], usize, f32, f32); 6] = [
                ([0, 3, 2, 1], 2, -1.0, 1.00), // front (-z facing main hall)
                ([4, 5, 6, 7], 2, 1.0, 0.96),  // back (+z facing golden room)
                ([0, 4, 7, 3], 0, -1.0, 0.84), // left (-x cut end-cap)
                ([1, 2, 6, 5], 0, 1.0, 0.84),  // right (+x cut end-cap)
                ([3, 7, 6, 2], 1, 1.0, 0.92),  // top (+y bed face)
                ([0, 1, 5, 4], 1, -1.0, 0.72), // bottom (-y bed face)
            ];
            for (idx, axis, sign, shade) in faces {
                let n = [
                    basis[axis][0] * sign,
                    basis[axis][1] * sign,
                    basis[axis][2] * sign,
                ];
                let col = [
                    brick.albedo[0] * shade,
                    brick.albedo[1] * shade,
                    brick.albedo[2] * shade,
                ];
                let em = brick.emission;
                for tri in [[idx[0], idx[1], idx[2]], [idx[0], idx[2], idx[3]]] {
                    let p0 = v[tri[0]];
                    let p1 = v[tri[1]];
                    let p2 = v[tri[2]];
                    let corner_normals = if use_rest {
                        let r0 = rv[tri[0]];
                        let r1 = rv[tri[1]];
                        let r2 = rv[tri[2]];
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
                        albedo: [col[0], col[1], col[2], em],
                        uv0: [0.0; 4],
                        uv1: [0.0; 4],
                        uv2: [0.0; 4],
                        corner_normals,
                    });
                }
            }
        }
        self.dirty = false;
        DynamicPiece {
            body: 0x3000_0000_0000_0000,
            key: 0x3000_0000_0000_0000,
            triangles: tris,
            bounds_min: bmin,
            bounds_max: bmax,
            generation: self.generation,
        }
    }
}

impl Default for MasonryBay {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masonry_bay_builds_running_bond_lattice_and_breaches_into_settling_3d_bricks() {
        let mut bay = MasonryBay::new();
        let initial = bay.bound_count();
        assert!(initial >= 100, "expected >= 100 running-bond bricks, got {initial}");
        let scheduled = bay.strike([-6.0, 1.85, BAY_CENTER_Z], [0.0, 0.0, 1.0], 17.0);
        assert!(scheduled >= 12, "expected radial breach to schedule >= 12 bricks, got {scheduled}");
        for _ in 0..240 {
            bay.step(1.0 / 120.0);
        }
        assert!(bay.bound_count() < initial);
        assert!(bay.bricks.len() > initial, "core bricks should cleave into half-bricks");
        assert!(bay.settled_count() >= 6, "bricks should settle cleanly onto floor y=0");
        assert!(
            bay.bricks
                .iter()
                .all(|b| b.center[1] >= 0.04 && b.center.iter().all(|v| v.is_finite()))
        );
        let piece = bay.dynamic_piece(Some(3));
        assert_eq!(piece.triangles.len(), bay.bricks.len() * 12);
        assert_eq!(piece.triangles[0].corner_normals[0][3], 2.0);
        assert_eq!(piece.triangles[0].normal[3], -5.0);
    }
}
