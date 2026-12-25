//! Sparse 3D implicate matter field (`MatterField3D`).
//!
//! Bodies are localized excitations inside one shared 3D field rather than
//! isolated Cartesian boxes bouncing off a 2.5D heightfield cheat. Each body
//! enfolds its oriented-box sample points (mass, position, momentum) into one
//! sparse cell-keyed field; active bodies read back the common pool (excluding
//! self) for:
//! - true 3D mid-air debris-to-debris collision and linear+angular momentum
//!   exchange (equal-and-opposite normal impulse + Coulomb friction),
//! - resting contact and stacking against static world boundaries (terrain,
//!   plinths, intact walls) and previously settled tilted rubble,
//! - natural disjoint resting poses emerging purely from corner/face torques.
//!
//! Settled (`sleeping`) bodies stay resident in `static_entries` with zero
//! per-step cost (`Enfolded`). Waking a body un-stamps it and wakes bodies
//! resting above it so unsupported stacks genuinely collapse into gaps.

use std::collections::HashMap;

/// Static world boundary sample returned at any 3D point `(x, y, z)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoundaryContact {
    /// Outward unit normal pushing out of the solid boundary.
    pub normal: [f32; 3],
    /// Positive penetration depth (metres).
    pub depth: f32,
}

/// One rigid-ish excitation projected in the shared 3D matter field.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MatterBody {
    pub id: u32,
    pub pos: [f32; 3],
    /// Unit quaternion `[x, y, z, w]`.
    pub quat: [f32; 4],
    pub vel: [f32; 3],
    pub omega: [f32; 3],
    pub half: [f32; 3],
    pub mass: f32,
    pub restitution: f32,
    pub friction: f32,
    pub drag: f32,
    pub gravity_scale: f32,
    /// True while held in place (bound wall/dent flap/cracked rim).
    pub pinned: bool,
    /// True once settled & enfolded into the static field (zero step cost).
    pub sleeping: bool,
    pub sleep_timer: f32,
}

impl MatterBody {
    pub fn dynamic_box(
        id: u32,
        pos: [f32; 3],
        quat: [f32; 4],
        vel: [f32; 3],
        omega: [f32; 3],
        half: [f32; 3],
        mass: f32,
    ) -> Self {
        Self {
            id,
            pos,
            quat: quat_norm(quat),
            vel,
            omega,
            half,
            mass: mass.max(0.05),
            restitution: 0.18,
            friction: 0.62,
            drag: 0.22,
            gravity_scale: 1.0,
            pinned: false,
            sleeping: false,
            sleep_timer: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct FieldEntry {
    body_id: u32,
    pos: [f32; 3],
    radius: f32,
    inv_mass: f32,
    restitution: f32,
    friction: f32,
    is_static: bool,
    next: u32,
}

#[derive(Clone, Copy, Debug)]
struct LocalSample {
    local: [f32; 3],
    radius: f32,
}

const NIL: u32 = u32::MAX;

/// Sparse cell-keyed 3D matter field with O(N) spatial-hash queries.
pub struct MatterField3D {
    cell: f32,
    gravity: f32,
    heads: HashMap<[i32; 3], u32>,
    entries: Vec<FieldEntry>,
    /// Persistent enfolded entries belonging to sleeping bodies (re-stamped
    /// without stepping them).
    static_bodies: HashMap<u32, Vec<FieldEntry>>,
    static_heads: HashMap<[i32; 3], u32>,
    static_flat: Vec<FieldEntry>,
    static_dirty: bool,
}

impl MatterField3D {
    pub fn new(cell: f32, gravity: f32) -> Self {
        Self {
            cell: cell.max(0.06),
            gravity: gravity.max(0.0),
            heads: HashMap::new(),
            entries: Vec::new(),
            static_bodies: HashMap::new(),
            static_heads: HashMap::new(),
            static_flat: Vec::new(),
            static_dirty: false,
        }
    }

    pub fn clear(&mut self) {
        self.heads.clear();
        self.entries.clear();
        self.static_bodies.clear();
        self.static_heads.clear();
        self.static_flat.clear();
        self.static_dirty = false;
    }

    #[inline]
    fn cell_of(&self, p: [f32; 3]) -> [i32; 3] {
        let inv = 1.0 / self.cell;
        [
            (p[0] * inv).floor() as i32,
            (p[1] * inv).floor() as i32,
            (p[2] * inv).floor() as i32,
        ]
    }

    /// Generate inset oriented-box sample points whose outer contact spheres
    /// lie flush with the box faces (corners + edge/face samples for wide slabs).
    fn box_samples(half: [f32; 3]) -> Vec<LocalSample> {
        // Smaller corner sphere radius keeps oriented collision faces flush
        // with visual box corners even when bricks tilt at 30-45°.
        let r = half[0].min(half[1]).min(half[2]).clamp(0.020, 0.055);
        let inset = [
            (half[0] - r).max(0.0),
            (half[1] - r).max(0.0),
            (half[2] - r).max(0.0),
        ];
        // Space samples tightly enough (<= 2r) that faces never leave holes
        // where a smaller brick corner could slip between two sample spheres.
        let spacing = (r * 1.9).max(0.05);
        let axis_pts = |full: f32| -> usize {
            if full <= 0.02 {
                1
            } else {
                ((full / spacing).ceil() as usize + 1).clamp(2, 5)
            }
        };
        let nx = axis_pts(2.0 * inset[0]);
        let ny = axis_pts(2.0 * inset[1]);
        let nz = axis_pts(2.0 * inset[2]);
        let mut out = Vec::with_capacity((nx * ny * nz).min(48));
        let lerp_axis = |i: usize, n: usize, h: f32| -> f32 {
            if n <= 1 {
                0.0
            } else {
                -h + 2.0 * h * (i as f32 / (n - 1) as f32)
            }
        };
        for iz in 0..nz {
            let z = lerp_axis(iz, nz, inset[2]);
            for iy in 0..ny {
                let y = lerp_axis(iy, ny, inset[1]);
                for ix in 0..nx {
                    let x = lerp_axis(ix, nx, inset[0]);
                    // Keep shell points (skip strictly interior points on 3D blocks).
                    let interior = ix > 0
                        && ix + 1 < nx
                        && iy > 0
                        && iy + 1 < ny
                        && iz > 0
                        && iz + 1 < nz;
                    if interior {
                        continue;
                    }
                    out.push(LocalSample {
                        local: [x, y, z],
                        radius: r,
                    });
                }
            }
        }
        if out.is_empty() {
            out.push(LocalSample {
                local: [0.0; 3],
                radius: r,
            });
        }
        out
    }

    /// Permanently enfold one sleeping/settled body into the static field.
    pub fn enfold_static(&mut self, body: &MatterBody) {
        let basis = quat_basis(body.quat);
        let samples = Self::box_samples(body.half);
        let mut list = Vec::with_capacity(samples.len());
        for s in samples {
            let p = add3(body.pos, rotate_by_basis(basis, s.local));
            list.push(FieldEntry {
                body_id: body.id,
                pos: p,
                radius: s.radius,
                inv_mass: 0.0,
                restitution: body.restitution,
                friction: body.friction,
                is_static: true,
                next: NIL,
            });
        }
        self.static_bodies.insert(body.id, list);
        self.static_dirty = true;
    }

    /// Remove a body from the static field when re-unfolded (e.g. kicked).
    pub fn unfold_static(&mut self, body_id: u32) -> bool {
        if self.static_bodies.remove(&body_id).is_some() {
            self.static_dirty = true;
            true
        } else {
            false
        }
    }

    pub fn static_body_count(&self) -> usize {
        self.static_bodies.len()
    }

    fn rebuild_static_hash(&mut self) {
        if !self.static_dirty {
            return;
        }
        self.static_heads.clear();
        self.static_flat.clear();
        // Sorted body-id order: HashMap iteration order is randomized per
        // process, and static entry order changes contact resolution order
        // (nondeterministic replay across runs).
        let mut ids: Vec<u32> = self.static_bodies.keys().copied().collect();
        ids.sort_unstable();
        for id in ids {
            let Some(list) = self.static_bodies.get(&id) else {
                continue;
            };
            for &entry in list {
                let key = self.cell_of(entry.pos);
                let idx = self.static_flat.len() as u32;
                let head = self.static_heads.get(&key).copied().unwrap_or(NIL);
                let mut e = entry;
                e.next = head;
                self.static_flat.push(e);
                self.static_heads.insert(key, idx);
            }
        }
        self.static_dirty = false;
    }

    /// Advance all active (`!pinned && !sleeping`) bodies by `dt` through the
    /// one shared 3D matter field. Static boundary contacts come from
    /// `boundary(world_pos, radius)`. Returns ids of bodies that transitioned
    /// to `sleeping` during this step so callers can re-enfold them cleanly.
    pub fn step<F>(&mut self, bodies: &mut [MatterBody], dt: f32, boundary: F) -> Vec<u32>
    where
        F: Fn([f32; 3], f32) -> Option<BoundaryContact>,
    {
        if dt <= 0.0 || bodies.is_empty() {
            return Vec::new();
        }
        self.rebuild_static_hash();
        let active_indices: Vec<usize> = bodies
            .iter()
            .enumerate()
            .filter(|(_, b)| !b.pinned && !b.sleeping)
            .map(|(i, _)| i)
            .collect();
        if active_indices.is_empty() {
            return Vec::new();
        }

        // 1. Predict motion under gravity & linear/angular drag.
        let mut prev_pos: Vec<[f32; 3]> = Vec::with_capacity(active_indices.len());
        let mut bases: Vec<[[f32; 3]; 3]> = vec![[[0.0; 3]; 3]; active_indices.len()];
        let mut samples_cache: Vec<Vec<LocalSample>> = Vec::with_capacity(active_indices.len());
        let mut inv_inertia: Vec<[f32; 3]> = Vec::with_capacity(active_indices.len());
        for (slot, &bi) in active_indices.iter().enumerate() {
            let b = &mut bodies[bi];
            prev_pos.push(b.pos);
            b.vel[1] -= self.gravity * b.gravity_scale * dt;
            let lin_drag = (-b.drag.max(0.0) * dt).exp();
            b.vel[0] *= lin_drag;
            b.vel[2] *= lin_drag;
            let ang_drag = (-0.55 * dt).exp();
            b.omega[0] *= ang_drag;
            b.omega[1] *= ang_drag;
            b.omega[2] *= ang_drag;
            clamp_speed(&mut b.vel, 22.0);
            clamp_speed(&mut b.omega, 16.0);
            b.pos[0] += b.vel[0] * dt;
            b.pos[1] += b.vel[1] * dt;
            b.pos[2] += b.vel[2] * dt;
            b.quat = quat_integrate(b.quat, b.omega, dt);
            bases[slot] = quat_basis(b.quat);
            samples_cache.push(Self::box_samples(b.half));
            let m = b.mass.max(0.05);
            let [hx, hy, hz] = b.half;
            inv_inertia.push([
                (3.0 / (m * (hy * hy + hz * hz).max(1.0e-4))).min(80.0),
                (3.0 / (m * (hx * hx + hz * hz).max(1.0e-4))).min(80.0),
                (3.0 / (m * (hx * hx + hy * hy).max(1.0e-4))).min(80.0),
            ]);
        }

        // 2. Deposit every active body's sample points into the common pool.
        self.heads.clear();
        self.entries.clear();
        for (slot, &bi) in active_indices.iter().enumerate() {
            let b = &bodies[bi];
            let basis = bases[slot];
            let inv_m = 1.0 / b.mass.max(0.05);
            for s in &samples_cache[slot] {
                let r = rotate_by_basis(basis, s.local);
                let p = add3(b.pos, r);
                let key = self.cell_of(p);
                let idx = self.entries.len() as u32;
                let head = self.heads.get(&key).copied().unwrap_or(NIL);
                self.entries.push(FieldEntry {
                    body_id: b.id,
                    pos: p,
                    radius: s.radius,
                    inv_mass: inv_m,
                    restitution: b.restitution,
                    friction: b.friction,
                    is_static: false,
                    next: head,
                });
                self.heads.insert(key, idx);
            }
        }

        // 3. Resolve boundary + common-pool 3D contacts (linear + angular impulse).
        let mut had_contact = vec![false; active_indices.len()];
        let mut id_to_slot: HashMap<u32, usize> = HashMap::with_capacity(active_indices.len());
        for (slot, &bi) in active_indices.iter().enumerate() {
            id_to_slot.insert(bodies[bi].id, slot);
        }
        // Snapshot velocities/positions so impulse updates remain symmetric.
        let mut dv: Vec<[f32; 3]> = vec![[0.0; 3]; active_indices.len()];
        let mut dw: Vec<[f32; 3]> = vec![[0.0; 3]; active_indices.len()];
        let mut dp: Vec<[f32; 3]> = vec![[0.0; 3]; active_indices.len()];

        for (slot, &bi) in active_indices.iter().enumerate() {
            let b = bodies[bi];
            let basis = bases[slot];
            let inv_m = 1.0 / b.mass.max(0.05);
            let inv_i = inv_inertia[slot];
            let mut b_contacts = 0u32;
            let mut b_dv = [0.0f32; 3];
            let mut b_dw = [0.0f32; 3];
            let mut b_dp = [0.0f32; 3];
            let mut s_contacts = 0u32;
            let mut s_dv = [0.0f32; 3];
            let mut s_dw = [0.0f32; 3];
            let mut s_dp = [0.0f32; 3];
            let mut d_contacts = 0u32;
            let mut d_dv = [0.0f32; 3];
            let mut d_dw = [0.0f32; 3];
            let mut d_dp = [0.0f32; 3];
            let id_basis = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

            for s in &samples_cache[slot] {
                let r_local = rotate_by_basis(basis, s.local);
                let p = add3(b.pos, r_local);

                // 3a. Continuous world boundary (floor/terrain/plinth/intact walls).
                if let Some(hit) = boundary(p, s.radius)
                    && hit.depth > 0.0
                {
                    // Contact point on the boundary surface.
                    let c = [
                        p[0] + hit.normal[0] * (hit.depth - s.radius),
                        p[1] + hit.normal[1] * (hit.depth - s.radius),
                        p[2] + hit.normal[2] * (hit.depth - s.radius),
                    ];
                    let r_a = sub3(c, b.pos);
                    let v_a = add3(b.vel, cross3(b.omega, r_a));
                    b_contacts += 1;
                    apply_contact_impulse(
                        ContactSide {
                            r: r_a,
                            v: v_a,
                            inv_m,
                            inv_i,
                            basis,
                        },
                        ContactSide {
                            r: [0.0; 3],
                            v: [0.0; 3],
                            inv_m: 0.0,
                            inv_i: [0.0; 3],
                            basis: id_basis,
                        },
                        hit.normal,
                        hit.depth,
                        b.restitution,
                        b.friction,
                        &mut b_dv,
                        &mut b_dw,
                        &mut b_dp,
                    );
                }

                // 3b. Common-pool 3D field contact (dynamic + static rubble).
                let c0 = self.cell_of(p);
                for dz in -1..=1 {
                    for dy in -1..=1 {
                        for dx in -1..=1 {
                            let key = [c0[0] + dx, c0[1] + dy, c0[2] + dz];
                            // Static enfolded rubble (immovable pool obstacle).
                            let mut cur = self.static_heads.get(&key).copied().unwrap_or(NIL);
                            while cur != NIL {
                                let e = self.static_flat[cur as usize];
                                cur = e.next;
                                if e.body_id == b.id {
                                    continue;
                                }
                                let diff = sub3(p, e.pos);
                                let min_d = s.radius + e.radius;
                                let d2 = dot3(diff, diff);
                                if d2 < min_d * min_d {
                                    let (n, depth) = normal_and_depth(diff, d2, min_d);
                                    let c = [
                                        p[0] - n[0] * (s.radius - 0.5 * depth),
                                        p[1] - n[1] * (s.radius - 0.5 * depth),
                                        p[2] - n[2] * (s.radius - 0.5 * depth),
                                    ];
                                    let r_a = sub3(c, b.pos);
                                    let v_a = add3(b.vel, cross3(b.omega, r_a));
                                    s_contacts += 1;
                                    apply_contact_impulse(
                                        ContactSide {
                                            r: r_a,
                                            v: v_a,
                                            inv_m,
                                            inv_i,
                                            basis,
                                        },
                                        ContactSide {
                                            r: [0.0; 3],
                                            v: [0.0; 3],
                                            inv_m: 0.0,
                                            inv_i: [0.0; 3],
                                            basis: id_basis,
                                        },
                                        n,
                                        depth,
                                        b.restitution.min(e.restitution),
                                        b.friction.max(e.friction),
                                        &mut s_dv,
                                        &mut s_dw,
                                        &mut s_dp,
                                    );
                                }
                            }
                            // Active dynamic debris (mid-air collision + momentum exchange).
                            let mut cur_a = self.heads.get(&key).copied().unwrap_or(NIL);
                            while cur_a != NIL {
                                let e = self.entries[cur_a as usize];
                                cur_a = e.next;
                                if e.body_id == b.id || e.is_static {
                                    continue;
                                }
                                let diff = sub3(p, e.pos);
                                let min_d = s.radius + e.radius;
                                let d2 = dot3(diff, diff);
                                if d2 < min_d * min_d {
                                    let (pair_n, depth) = normal_and_depth(diff, d2, min_d);
                                    let c = [
                                        0.5 * (p[0] + e.pos[0]),
                                        0.5 * (p[1] + e.pos[1]),
                                        0.5 * (p[2] + e.pos[2]),
                                    ];
                                    let r_a = sub3(c, b.pos);
                                    let v_a = add3(b.vel, cross3(b.omega, r_a));
                                    let slot_b = id_to_slot.get(&e.body_id).copied();
                                    let (n, r_b, v_b, inv_m_b, inv_i_b, basis_b) = if let Some(sb) =
                                        slot_b
                                    {
                                        let b_b = bodies[active_indices[sb]];
                                        let body_diff = sub3(b.pos, b_b.pos);
                                        let bd2 = dot3(body_diff, body_diff);
                                        let n = if bd2 > 1.0e-8 {
                                            let bd = bd2.sqrt();
                                            [
                                                body_diff[0] / bd,
                                                body_diff[1] / bd,
                                                body_diff[2] / bd,
                                            ]
                                        } else {
                                            pair_n
                                        };
                                        let r_b = sub3(c, b_b.pos);
                                        (
                                            n,
                                            r_b,
                                            add3(b_b.vel, cross3(b_b.omega, r_b)),
                                            e.inv_mass,
                                            inv_inertia[sb],
                                            bases[sb],
                                        )
                                    } else {
                                        (
                                            pair_n,
                                            [0.0; 3],
                                            [0.0; 3],
                                            0.0,
                                            [0.0; 3],
                                            id_basis,
                                        )
                                    };
                                    d_contacts += 1;
                                    apply_contact_impulse(
                                        ContactSide {
                                            r: r_a,
                                            v: v_a,
                                            inv_m,
                                            inv_i,
                                            basis,
                                        },
                                        ContactSide {
                                            r: r_b,
                                            v: v_b,
                                            inv_m: inv_m_b,
                                            inv_i: inv_i_b,
                                            basis: basis_b,
                                        },
                                        n,
                                        depth,
                                        0.5 * (b.restitution + e.restitution),
                                        0.5 * (b.friction + e.friction),
                                        &mut d_dv,
                                        &mut d_dw,
                                        &mut d_dp,
                                    );
                                }
                            }
                        }
                    }
                }
            }
            // Average simultaneous sample-manifold contacts by their exact
            // count (not sqrt(N)): a flat face has N overlapping sphere
            // pairs, and summing N single-pair impulses then dividing by
            // sqrt(N) amplified rebound velocity by sqrt(N) (up to 3-4x).
            let inv_b = 1.0 / (b_contacts.max(1) as f32);
            let inv_s = 1.0 / (s_contacts.max(1) as f32);
            let inv_d = 1.0 / (d_contacts.max(1) as f32);
            let mut total_dv = [
                b_dv[0] * inv_b + s_dv[0] * inv_s + d_dv[0] * inv_d,
                b_dv[1] * inv_b + s_dv[1] * inv_s + d_dv[1] * inv_d,
                b_dv[2] * inv_b + s_dv[2] * inv_s + d_dv[2] * inv_d,
            ];
            let mut total_dw = [
                b_dw[0] * inv_b + s_dw[0] * inv_s + d_dw[0] * inv_d,
                b_dw[1] * inv_b + s_dw[1] * inv_s + d_dw[1] * inv_d,
                b_dw[2] * inv_b + s_dw[2] * inv_s + d_dw[2] * inv_d,
            ];
            let total_dp = [
                b_dp[0] * inv_b + s_dp[0] * inv_s + d_dp[0] * inv_d,
                b_dp[1] * inv_b + s_dp[1] * inv_s + d_dp[1] * inv_d,
                b_dp[2] * inv_b + s_dp[2] * inv_s + d_dp[2] * inv_d,
            ];
            clamp_speed(&mut total_dv, 8.0);
            clamp_speed(&mut total_dw, 9.0);
            dv[slot] = total_dv;
            dw[slot] = total_dw;
            dp[slot] = total_dp;
            had_contact[slot] = b_contacts + s_contacts + d_contacts > 0;
        }

        // 4. Commit accumulated field response and check sleep/re-enfoldment.
        let mut newly_slept = Vec::new();
        for (slot, &bi) in active_indices.iter().enumerate() {
            let b = &mut bodies[bi];
            b.vel = add3(b.vel, dv[slot]);
            b.omega = add3(b.omega, dw[slot]);
            let corr_len = dot3(dp[slot], dp[slot]).sqrt();
            if corr_len > 0.045 {
                let s = 0.045 / corr_len;
                dp[slot] = [dp[slot][0] * s, dp[slot][1] * s, dp[slot][2] * s];
            }
            b.pos = add3(b.pos, dp[slot]);
            // Hard safety clamp against the exact world boundary so no corner
            // sinks beneath terrain/plinths even under extreme pile load.
            let basis = quat_basis(b.quat);
            let mut max_depth = 0.0f32;
            let mut best_n = [0.0f32, 1.0, 0.0];
            for s in &samples_cache[slot] {
                let p = add3(b.pos, rotate_by_basis(basis, s.local));
                if let Some(hit) = boundary(p, s.radius)
                    && hit.depth > max_depth
                {
                    max_depth = hit.depth;
                    best_n = hit.normal;
                }
            }
            if max_depth > 0.0 {
                b.pos[0] += best_n[0] * max_depth;
                b.pos[1] += best_n[1] * max_depth;
                b.pos[2] += best_n[2] * max_depth;
            }
            clamp_speed(&mut b.vel, 22.0);
            clamp_speed(&mut b.omega, 16.0);
            if had_contact[slot] {
                // Static/rolling friction damping kills residual corner
                // micro-torque so resting piles arrest cleanly into equilibrium.
                let disp = sub3(b.pos, prev_pos[slot]);
                let disp_speed = dot3(disp, disp).sqrt() / dt;
                let arrest = disp_speed < 0.45;
                let c_lin = (if arrest { -9.0 } else { -5.5 } * dt).exp();
                let c_ang = (if arrest { -11.0 } else { -6.5 } * dt).exp();
                let v2 = dot3(b.vel, b.vel);
                let w2 = dot3(b.omega, b.omega);
                if v2 < 1.2 * 1.2 || arrest {
                    b.vel[0] *= c_lin;
                    b.vel[1] *= c_lin;
                    b.vel[2] *= c_lin;
                }
                if w2 < 2.6 * 2.6 || arrest {
                    b.omega[0] *= c_ang;
                    b.omega[1] *= c_ang;
                    b.omega[2] *= c_ang;
                }
                // Sleep strictly on real contact-supported equilibrium (actual
                // displacement speed, never force-freezing mid-air bodies). A
                // pinched brick trapped below 0.20 m/s displacement arrests
                // cleanly even if one corner contact nudges its spin.
                if disp_speed < 0.20 || (disp_speed < 0.36 && w2 < 2.2 * 2.2) {
                    b.sleep_timer += dt;
                    if b.sleep_timer >= 0.22 {
                        b.vel = [0.0; 3];
                        b.omega = [0.0; 3];
                        b.sleeping = true;
                        newly_slept.push(b.id);
                    }
                } else {
                    b.sleep_timer = (b.sleep_timer - dt * 0.25).max(0.0);
                }
            } else {
                b.sleep_timer = (b.sleep_timer - dt * 0.5).max(0.0);
            }
        }
        for &id in &newly_slept {
            if let Some(&slot) = id_to_slot.get(&id) {
                let body = bodies[active_indices[slot]];
                self.enfold_static(&body);
            }
        }
        newly_slept
    }
}

#[derive(Clone, Copy)]
struct ContactSide {
    r: [f32; 3],
    v: [f32; 3],
    inv_m: f32,
    inv_i: [f32; 3],
    basis: [[f32; 3]; 3],
}

#[inline]
fn angular_inertia_term(r: [f32; 3], n: [f32; 3], inv_i: [f32; 3], basis: [[f32; 3]; 3]) -> f32 {
    if inv_i == [0.0; 3] {
        return 0.0;
    }
    let rn = cross3(r, n);
    let local = world_to_local(basis, rn);
    let scaled = [
        local[0] * inv_i[0],
        local[1] * inv_i[1],
        local[2] * inv_i[2],
    ];
    dot3(rn, rotate_by_basis(basis, scaled))
}

fn apply_contact_impulse(
    a: ContactSide,
    b: ContactSide,
    n: [f32; 3],
    depth: f32,
    restitution: f32,
    friction: f32,
    dv: &mut [f32; 3],
    dw: &mut [f32; 3],
    dp: &mut [f32; 3],
) {
    let v_rel = sub3(a.v, b.v);
    let vn = dot3(v_rel, n);
    let k_n = (a.inv_m
        + b.inv_m
        + angular_inertia_term(a.r, n, a.inv_i, a.basis)
        + angular_inertia_term(b.r, n, b.inv_i, b.basis))
        .max(1.0e-5);

    if vn < 0.0 {
        let e = if vn.abs() > 0.65 { restitution } else { 0.0 };
        let jn = -(1.0 + e) * vn / k_n;
        let impulse = [n[0] * jn, n[1] * jn, n[2] * jn];
        dv[0] += impulse[0] * a.inv_m;
        dv[1] += impulse[1] * a.inv_m;
        dv[2] += impulse[2] * a.inv_m;
        let tau = world_to_local(a.basis, cross3(a.r, impulse));
        let dw_local = [
            tau[0] * a.inv_i[0],
            tau[1] * a.inv_i[1],
            tau[2] * a.inv_i[2],
        ];
        let dw_w = rotate_by_basis(a.basis, dw_local);
        dw[0] += dw_w[0];
        dw[1] += dw_w[1];
        dw[2] += dw_w[2];

        // Tangential Coulomb friction opposes slip & settles rotation.
        let vt = [
            v_rel[0] - n[0] * vn,
            v_rel[1] - n[1] * vn,
            v_rel[2] - n[2] * vn,
        ];
        let vt_len = dot3(vt, vt).sqrt();
        if vt_len > 1.0e-4 {
            let t = [vt[0] / vt_len, vt[1] / vt_len, vt[2] / vt_len];
            let jt_raw = -vt_len / k_n;
            let jt = jt_raw.clamp(-friction * jn, friction * jn);
            let f_imp = [t[0] * jt, t[1] * jt, t[2] * jt];
            dv[0] += f_imp[0] * a.inv_m;
            dv[1] += f_imp[1] * a.inv_m;
            dv[2] += f_imp[2] * a.inv_m;
            let f_tau = world_to_local(a.basis, cross3(a.r, f_imp));
            let f_dw_w = rotate_by_basis(
                a.basis,
                [
                    f_tau[0] * a.inv_i[0],
                    f_tau[1] * a.inv_i[1],
                    f_tau[2] * a.inv_i[2],
                ],
            );
            dw[0] += f_dw_w[0];
            dw[1] += f_dw_w[1];
            dw[2] += f_dw_w[2];
        }
    }
    // Gentle positional separation inside the common pool to kill sinking.
    let share = a.inv_m / (a.inv_m + b.inv_m).max(1.0e-5);
    let sep = (depth - 0.002).max(0.0) * 0.42 * share;
    dp[0] += n[0] * sep;
    dp[1] += n[1] * sep;
    dp[2] += n[2] * sep;
}

#[inline]
fn normal_and_depth(diff: [f32; 3], d2: f32, min_d: f32) -> ([f32; 3], f32) {
    if d2 > 1.0e-8 {
        let d = d2.sqrt();
        ([diff[0] / d, diff[1] / d, diff[2] / d], min_d - d)
    } else {
        ([0.0, 1.0, 0.0], min_d)
    }
}

#[inline]
fn add3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[inline]
fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[inline]
fn clamp_speed(v: &mut [f32; 3], max_s: f32) {
    let s2 = dot3(*v, *v);
    if s2 > max_s * max_s {
        let k = max_s / s2.sqrt();
        v[0] *= k;
        v[1] *= k;
        v[2] *= k;
    }
}

#[inline]
fn quat_norm(q: [f32; 4]) -> [f32; 4] {
    let l = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3])
        .sqrt()
        .max(1.0e-8);
    [q[0] / l, q[1] / l, q[2] / l, q[3] / l]
}

#[inline]
fn quat_mul(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}

#[inline]
fn quat_integrate(q: [f32; 4], omega: [f32; 3], dt: f32) -> [f32; 4] {
    let dq = quat_mul([omega[0], omega[1], omega[2], 0.0], q);
    quat_norm([
        q[0] + 0.5 * dq[0] * dt,
        q[1] + 0.5 * dq[1] * dt,
        q[2] + 0.5 * dq[2] * dt,
        q[3] + 0.5 * dq[3] * dt,
    ])
}

#[inline]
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

#[inline]
fn rotate_by_basis(b: [[f32; 3]; 3], v: [f32; 3]) -> [f32; 3] {
    [
        b[0][0] * v[0] + b[1][0] * v[1] + b[2][0] * v[2],
        b[0][1] * v[0] + b[1][1] * v[1] + b[2][1] * v[2],
        b[0][2] * v[0] + b[1][2] * v[1] + b[2][2] * v[2],
    ]
}

#[inline]
fn world_to_local(b: [[f32; 3]; 3], v: [f32; 3]) -> [f32; 3] {
    [dot3(b[0], v), dot3(b[1], v), dot3(b[2], v)]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat_floor(p: [f32; 3], r: f32) -> Option<BoundaryContact> {
        let depth = r - p[1];
        (depth > 0.0).then_some(BoundaryContact {
            normal: [0.0, 1.0, 0.0],
            depth,
        })
    }

    #[test]
    fn mid_air_collision_exchanges_linear_and_angular_momentum() {
        let mut field = MatterField3D::new(0.16, 0.0);
        let mut bodies = [
            MatterBody::dynamic_box(
                1,
                [-0.5, 2.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
                [5.0, 0.0, 0.0],
                [0.0; 3],
                [0.14, 0.14, 0.14],
                2.0,
            ),
            MatterBody::dynamic_box(
                2,
                [0.5, 2.06, 0.0],
                [0.0, 0.0, 0.0, 1.0],
                [-5.0, 0.0, 0.0],
                [0.0; 3],
                [0.14, 0.14, 0.14],
                2.0,
            ),
        ];
        bodies[0].restitution = 0.8;
        bodies[1].restitution = 0.8;
        for _ in 0..40 {
            field.step(&mut bodies, 1.0 / 120.0, |_, _| None);
        }
        assert!(
            bodies[0].vel[0] < 0.0 && bodies[1].vel[0] > 0.0,
            "head-on offset collision must rebound both bodies: {:?} {:?}",
            bodies[0].vel,
            bodies[1].vel
        );
        assert!(
            dot3(bodies[0].omega, bodies[0].omega) > 0.01,
            "off-center mid-air impact must induce spin: {:?}",
            bodies[0].omega
        );
    }

    #[test]
    fn falling_slab_tips_naturally_over_a_resting_brick() {
        let mut field = MatterField3D::new(0.16, 9.81);
        let base_brick = MatterBody {
            sleeping: true,
            ..MatterBody::dynamic_box(
                1,
                [-0.45, 0.12, 0.0],
                [0.0, 0.0, 0.0, 1.0],
                [0.0; 3],
                [0.0; 3],
                [0.20, 0.12, 0.16],
                3.0,
            )
        };
        field.enfold_static(&base_brick);
        let mut bodies = [MatterBody::dynamic_box(
            2,
            [0.0, 0.9, 0.0],
            [0.0, 0.0, 0.0, 1.0],
            [0.0; 3],
            [0.0; 3],
            [0.65, 0.08, 0.35],
            2.5,
        )];
        for _ in 0..360 {
            field.step(&mut bodies, 1.0 / 120.0, flat_floor);
        }
        let b = quat_basis(bodies[0].quat);
        assert!(
            b[1][1] < 0.99 && b[1][1] > 0.5,
            "slab dropped onto off-center brick must tilt naturally without flipping over: up={:?} pos={:?}",
            b[1],
            bodies[0].pos
        );
        assert!(bodies[0].pos[1] > 0.08 && bodies[0].pos[1] < 0.6);
    }

    #[test]
    fn face_to_face_brick_collision_does_not_amplify_speed() {
        let half = [0.21, 0.07, 0.11];
        let mass = 8.0;
        let start_v = 3.0;
        let sep = 0.50;
        let dt = 1.0 / 120.0;
        let mut field = MatterField3D::new(0.16, 0.0);
        let mut bodies = [
            MatterBody {
                restitution: 0.2,
                drag: 0.0,
                ..MatterBody::dynamic_box(
                    1,
                    [-sep, 1.0, 0.0],
                    [0.0, 0.0, 0.0, 1.0],
                    [start_v, 0.0, 0.0],
                    [0.0; 3],
                    half,
                    mass,
                )
            },
            MatterBody {
                restitution: 0.2,
                drag: 0.0,
                ..MatterBody::dynamic_box(
                    2,
                    [sep, 1.0, 0.0],
                    [0.0, 0.0, 0.0, 1.0],
                    [-start_v, 0.0, 0.0],
                    [0.0; 3],
                    half,
                    mass,
                )
            },
        ];
        let mut max_speed = 0.0f32;
        let mut interacted = false;
        for _ in 0..300 {
            field.step(&mut bodies, dt, |_, _| None);
            for b in &bodies {
                max_speed = max_speed.max(dot3(b.vel, b.vel).sqrt());
            }
            if bodies[0].vel[0] < 0.0 {
                interacted = true;
            }
        }
        assert!(interacted, "bricks must collide head-on");
        assert!(
            max_speed <= start_v * 1.05,
            "collision amplified speed: {max_speed:.3} m/s from {start_v} m/s"
        );
    }

    #[test]
    fn falling_brick_does_not_bounce_above_release_height() {
        let half = [0.21, 0.07, 0.11];
        let start_y = 1.2f32;
        let dt = 1.0 / 120.0;
        let mut field = MatterField3D::new(0.16, 9.81);
        let mut bodies = [{
            let mut b = MatterBody::dynamic_box(
                1,
                [0.0, start_y, 0.0],
                [0.0, 0.0, 0.0, 1.0],
                [0.0; 3],
                [0.0; 3],
                half,
                3.0,
            );
            b.restitution = 0.16;
            b
        }];
        let mut touched = false;
        let mut max_y_after = 0.0f32;
        let mut max_speed_after = 0.0f32;
        for _ in 0..480 {
            field.step(&mut bodies, dt, flat_floor);
            if bodies[0].pos[1] < start_y * 0.5 {
                touched = true;
            }
            if touched {
                max_y_after = max_y_after.max(bodies[0].pos[1]);
                max_speed_after = max_speed_after.max(dot3(bodies[0].vel, bodies[0].vel).sqrt());
            }
        }
        assert!(touched, "brick should reach the floor");
        let impact_speed = (2.0 * 9.81 * (start_y - 0.07)).sqrt();
        assert!(
            max_y_after < start_y * 0.85,
            "brick bounced too high: {max_y_after:.3} m after release from {start_y} m"
        );
        assert!(
            max_speed_after <= impact_speed * 1.15,
            "floor contact amplified speed: {max_speed_after:.3} > impact {impact_speed:.3}"
        );
    }

    #[test]
    fn static_rebuild_is_order_independent() {
        let mut a = MatterField3D::new(0.16, 9.81);
        let mut b = MatterField3D::new(0.16, 9.81);
        let statics: Vec<MatterBody> = (1..=6u32)
            .map(|id| MatterBody {
                sleeping: true,
                ..MatterBody::dynamic_box(
                    id,
                    [(id as f32 - 3.5) * 0.18, 0.3, 0.0],
                    [0.0, 0.0, 0.0, 1.0],
                    [0.0; 3],
                    [0.0; 3],
                    [0.14, 0.14, 0.14],
                    2.0,
                )
            })
            .collect();
        for body in &statics {
            a.enfold_static(body);
        }
        for body in statics.iter().rev() {
            b.enfold_static(body);
        }
        let start = || {
            MatterBody::dynamic_box(
                99,
                [0.0, 1.0, 0.0],
                [0.0, 0.0, 0.0, 1.0],
                [0.4, 0.0, 0.25],
                [0.2, -0.3, 0.1],
                [0.16, 0.16, 0.16],
                2.0,
            )
        };
        let mut body_a = [start()];
        let mut body_b = [start()];
        for _ in 0..240 {
            a.step(&mut body_a, 1.0 / 120.0, flat_floor);
            b.step(&mut body_b, 1.0 / 120.0, flat_floor);
        }
        assert_eq!(body_a[0].pos, body_b[0].pos);
        assert_eq!(body_a[0].quat, body_b[0].quat);
        assert_eq!(body_a[0].vel, body_b[0].vel);
    }

    #[test]
    fn dense_brick_pile_does_not_explode_or_rocket_debris() {
        let half = [0.21, 0.07, 0.11];
        let dt = 1.0 / 120.0;
        let mut field = MatterField3D::new(0.16, 9.81);
        let mut bodies = Vec::new();
        let mut id = 1u32;
        for layer in 0..4 {
            for row in 0..3 {
                for col in 0..3 {
                    let x = -0.9 + col as f32 * 0.45 + (layer % 2) as f32 * 0.06;
                    let y = 0.30 + layer as f32 * 0.20;
                    let z = -0.25 + row as f32 * 0.25;
                    let mut b = MatterBody::dynamic_box(
                        id,
                        [x, y, z],
                        [0.0, 0.0, 0.0, 1.0],
                        [0.0; 3],
                        [0.0; 3],
                        half,
                        3.0,
                    );
                    b.restitution = 0.16;
                    bodies.push(b);
                    id += 1;
                }
            }
        }
        let mut peak_speed = 0.0f32;
        let mut max_y = 0.0f32;
        for _ in 0..600 {
            field.step(&mut bodies, dt, flat_floor);
            for b in &bodies {
                let s = dot3(b.vel, b.vel).sqrt();
                peak_speed = peak_speed.max(s);
                max_y = max_y.max(b.pos[1]);
            }
        }
        let resting = bodies.iter().filter(|b| b.sleeping).count();
        assert!(
            bodies.iter().all(|b| b.pos[1] < 2.5),
            "pile exploded vertically: max_y={max_y:.3}"
        );
        assert!(
            peak_speed < 6.0,
            "pile produced rocket debris speed: {peak_speed:.3} m/s"
        );
        assert!(
            resting >= bodies.len() / 2,
            "pile failed to settle: {resting}/{} sleeping",
            bodies.len()
        );
    }
}
