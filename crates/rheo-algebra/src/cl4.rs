//! Clifford algebra `Cℓ(4,0)` core: 16-blade multivectors, bivectors, and rotors.
//!
//! This is the reusable algebra layer. Field/control semantics such as
//! `Perturbation` and `PerturbationSignal` stay in `rheo`; this module keeps the
//! geometric product, grade projections, reversion, norms, rotor exponential,
//! composition, and sandwich transform. All types are fixed-size `f32` and
//! `#[repr(C)]` so they can cross an explicit GPU buffer boundary.

use bytemuck::{Pod, Zeroable};
use serde::{Deserialize, Serialize};
use std::ops::{Add, AddAssign, Mul, Neg, Sub};

/// Number of basis blades in $\mathcal{C}\ell_{4,0}$ ($2^4 = 16$).
pub const BLADES: usize = 16;

/// Number of bivector generators in $\bigwedge^2 \mathbb{R}^4$ ($\binom{4}{2} = 6$).
pub const BIVECTORS: usize = 6;

// Canonical blade indices in Grade-Ordered SoA / AoS layout:
pub const B_S: usize = 0; // Grade 0: 1
pub const B_E1: usize = 1; // Grade 1: e1 (vx / x-flux)
pub const B_E2: usize = 2; // Grade 1: e2 (vy / y-flux)
pub const B_E3: usize = 3; // Grade 1: e3
pub const B_E4: usize = 4; // Grade 1: e4
pub const B_E12: usize = 5; // Grade 2: e12 (spatial curl / autonomous tick plane)
pub const B_E13: usize = 6; // Grade 2: e13 (horizontal control plane)
pub const B_E14: usize = 7; // Grade 2: e14
pub const B_E23: usize = 8; // Grade 2: e23 (vertical jump control plane)
pub const B_E24: usize = 9; // Grade 2: e24
pub const B_E34: usize = 10; // Grade 2: e34
pub const B_E123: usize = 11; // Grade 3: e123
pub const B_E124: usize = 12; // Grade 3: e124
pub const B_E134: usize = 13; // Grade 3: e134
pub const B_E234: usize = 14; // Grade 3: e234
pub const B_E1234: usize = 15; // Grade 4: e1234 (pseudoscalar I)

/// Mapping from canonical blade index `0..16` to 4-bit basis mask (`bit 0 = e1 .. bit 3 = e4`).
pub const IDX_TO_MASK: [u8; 16] = [
    0b0000, // 0: 1
    0b0001, // 1: e1
    0b0010, // 2: e2
    0b0100, // 3: e3
    0b1000, // 4: e4
    0b0011, // 5: e12
    0b0101, // 6: e13
    0b1001, // 7: e14
    0b0110, // 8: e23
    0b1010, // 9: e24
    0b1100, // 10: e34
    0b0111, // 11: e123
    0b1011, // 12: e124
    0b1101, // 13: e134
    0b1110, // 14: e234
    0b1111, // 15: e1234
];

/// Mapping from 4-bit basis mask `0..16` back to canonical grade-ordered blade index `0..16`.
pub const MASK_TO_IDX: [usize; 16] = [
    0,  // 0b0000 -> 1
    1,  // 0b0001 -> e1
    2,  // 0b0010 -> e2
    5,  // 0b0011 -> e12
    3,  // 0b0100 -> e3
    6,  // 0b0101 -> e13
    8,  // 0b0110 -> e23
    11, // 0b0111 -> e123
    4,  // 0b1000 -> e4
    7,  // 0b1001 -> e14
    9,  // 0b1010 -> e24
    12, // 0b1011 -> e124
    10, // 0b1100 -> e34
    13, // 0b1101 -> e134
    14, // 0b1110 -> e234
    15, // 0b1111 -> e1234
];

/// Compile-time geometric product sign for basis bitmasks `a` and `b` in $\mathcal{C}\ell_{4,0}$.
pub const fn basis_mul_sign(a: u8, b: u8) -> f32 {
    let mut swaps = 0u32;
    let mut i = 1u8;
    while i < 4 {
        if (a & (1 << i)) != 0 {
            let lower_mask = (1u8 << i) - 1;
            swaps += (b & lower_mask).count_ones();
        }
        i += 1;
    }
    if (swaps & 1) == 0 { 1.0 } else { -1.0 }
}

/// 16-blade multivector in $\mathcal{C}\ell_{4,0}$.
#[repr(C, align(64))]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable, Serialize, Deserialize)]
pub struct Cl4_0 {
    pub blades: [f32; BLADES],
}

impl Default for Cl4_0 {
    #[inline]
    fn default() -> Self {
        Self::zero()
    }
}

impl Cl4_0 {
    #[inline]
    pub const fn zero() -> Self {
        Self {
            blades: [0.0; BLADES],
        }
    }

    #[inline]
    pub const fn scalar(s: f32) -> Self {
        let mut b = [0.0; BLADES];
        b[B_S] = s;
        Self { blades: b }
    }

    #[inline]
    pub const fn basis(idx: usize, val: f32) -> Self {
        let mut b = [0.0; BLADES];
        b[idx] = val;
        Self { blades: b }
    }

    /// Grade-0 scalar part $\langle \Psi \rangle_0$.
    #[inline]
    pub fn grade_0(&self) -> f32 {
        self.blades[B_S]
    }

    /// Grade-1 spatial 2D vector part $(e_1, e_2)$ used for 2D lattice flux.
    #[inline]
    pub fn vector_2d(&self) -> [f32; 2] {
        [self.blades[B_E1], self.blades[B_E2]]
    }

    /// Grade-1 full 4D vector part $(e_1, e_2, e_3, e_4)$.
    #[inline]
    pub fn grade_1(&self) -> [f32; 4] {
        [
            self.blades[B_E1],
            self.blades[B_E2],
            self.blades[B_E3],
            self.blades[B_E4],
        ]
    }

    /// Grade-2 bivector part $(e_{12}, e_{13}, e_{14}, e_{23}, e_{24}, e_{34})$.
    #[inline]
    pub fn grade_2(&self) -> [f32; 6] {
        [
            self.blades[B_E12],
            self.blades[B_E13],
            self.blades[B_E14],
            self.blades[B_E23],
            self.blades[B_E24],
            self.blades[B_E34],
        ]
    }

    /// Total Euclidean multivector norm $\|\Psi\| = \sqrt{\sum_{A=0}^{15} \Psi_A^2}$.
    #[inline]
    pub fn norm(&self) -> f32 {
        self.norm_sq().sqrt()
    }

    /// Squared Euclidean multivector norm $\|\Psi\|^2 = \langle \Psi \tilde{\Psi} \rangle_0$.
    #[inline]
    pub fn norm_sq(&self) -> f32 {
        let mut sum = 0.0f32;
        for &v in &self.blades {
            sum += v * v;
        }
        sum
    }

    /// Regularized amplitude $R = \max(\|\Psi\|, 10^{-4})$ used for Bohm-Hiley $Q = -\nabla^2 R / R$.
    #[inline]
    pub fn amplitude_r(&self) -> f32 {
        self.norm().max(1e-4)
    }

    /// Clifford reversion $\tilde{\Psi}$:
    /// Grades 0, 1, 4 have sign $+1$; Grades 2, 3 have sign $-1$.
    #[inline]
    pub fn reverse(&self) -> Self {
        let b = &self.blades;
        Self {
            blades: [
                b[0],   // Grade 0 (+)
                b[1],   // Grade 1 (+)
                b[2],   // Grade 1 (+)
                b[3],   // Grade 1 (+)
                b[4],   // Grade 1 (+)
                -b[5],  // Grade 2 (-)
                -b[6],  // Grade 2 (-)
                -b[7],  // Grade 2 (-)
                -b[8],  // Grade 2 (-)
                -b[9],  // Grade 2 (-)
                -b[10], // Grade 2 (-)
                -b[11], // Grade 3 (-)
                -b[12], // Grade 3 (-)
                -b[13], // Grade 3 (-)
                -b[14], // Grade 3 (-)
                b[15],  // Grade 4 (+)
            ],
        }
    }

    /// Full 16x16 Clifford geometric product $\Psi_A \Psi_B$ in $\mathcal{C}\ell_{4,0}$.
    #[inline]
    pub fn geo_mul(&self, rhs: &Self) -> Self {
        let mut out = [0.0f32; BLADES];
        for i in 0..BLADES {
            let a = self.blades[i];
            if a == 0.0 {
                continue;
            }
            let mask_a = IDX_TO_MASK[i];
            for j in 0..BLADES {
                let b = rhs.blades[j];
                let mask_b = IDX_TO_MASK[j];
                let out_idx = MASK_TO_IDX[(mask_a ^ mask_b) as usize];
                let sign = basis_mul_sign(mask_a, mask_b);
                out[out_idx] += sign * a * b;
            }
        }
        Self { blades: out }
    }

    /// Scale all blades by scalar `s`.
    #[inline]
    pub fn scale(&self, s: f32) -> Self {
        let mut out = [0.0f32; BLADES];
        for i in 0..BLADES {
            out[i] = self.blades[i] * s;
        }
        Self { blades: out }
    }
}

impl Add for Cl4_0 {
    type Output = Self;
    #[inline]
    fn add(self, rhs: Self) -> Self {
        let mut out = [0.0f32; BLADES];
        for i in 0..BLADES {
            out[i] = self.blades[i] + rhs.blades[i];
        }
        Self { blades: out }
    }
}

impl AddAssign for Cl4_0 {
    #[inline]
    fn add_assign(&mut self, rhs: Self) {
        for i in 0..BLADES {
            self.blades[i] += rhs.blades[i];
        }
    }
}

impl Sub for Cl4_0 {
    type Output = Self;
    #[inline]
    fn sub(self, rhs: Self) -> Self {
        let mut out = [0.0f32; BLADES];
        for i in 0..BLADES {
            out[i] = self.blades[i] - rhs.blades[i];
        }
        Self { blades: out }
    }
}

impl Mul<f32> for Cl4_0 {
    type Output = Self;
    #[inline]
    fn mul(self, rhs: f32) -> Self {
        self.scale(rhs)
    }
}

impl Neg for Cl4_0 {
    type Output = Self;
    #[inline]
    fn neg(self) -> Self {
        self.scale(-1.0)
    }
}

/// 6-component bivector $B \in \bigwedge^2 \mathbb{R}^4$:
/// `[e12, e13, e14, e23, e24, e34]`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable, Serialize, Deserialize)]
pub struct Bivector4 {
    pub b: [f32; BIVECTORS],
}

impl Bivector4 {
    #[inline]
    pub const fn zero() -> Self {
        Self {
            b: [0.0; BIVECTORS],
        }
    }

    #[inline]
    pub const fn new(e12: f32, e13: f32, e14: f32, e23: f32, e24: f32, e34: f32) -> Self {
        Self {
            b: [e12, e13, e14, e23, e24, e34],
        }
    }

    #[inline]
    pub fn scale(&self, s: f32) -> Self {
        Self {
            b: [
                self.b[0] * s,
                self.b[1] * s,
                self.b[2] * s,
                self.b[3] * s,
                self.b[4] * s,
                self.b[5] * s,
            ],
        }
    }

    #[inline]
    pub fn add(&self, other: &Self) -> Self {
        Self {
            b: [
                self.b[0] + other.b[0],
                self.b[1] + other.b[1],
                self.b[2] + other.b[2],
                self.b[3] + other.b[3],
                self.b[4] + other.b[4],
                self.b[5] + other.b[5],
            ],
        }
    }
}

#[repr(C, align(32))]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable, Serialize, Deserialize)]
pub struct Rotor4 {
    pub s: f32,
    pub b: [f32; 6],
    pub p: f32,
}

impl Default for Rotor4 {
    #[inline]
    fn default() -> Self {
        Self::identity()
    }
}

impl Rotor4 {
    /// Identity rotor $U = 1$.
    #[inline]
    pub const fn identity() -> Self {
        Self {
            s: 1.0,
            b: [0.0; 6],
            p: 0.0,
        }
    }

    /// Exponential of a general bivector: `exp(B)`, without a factor of one half.
    /// Uses the commuting self-dual parts `B± = (B ± B I)/2` of Cl(4,0).
    /// Unlike ordered plane rotations, this handles noncommuting generators as
    /// one exponential. It does not change the legacy `from_*` constructors.
    pub fn exp(bivector: &Bivector4) -> Self {
        let b = bivector.b;
        // Right multiplication by I=e1234; I²=+1 and I commutes with bivectors.
        let dual = [-b[5], b[4], -b[3], -b[2], b[1], -b[0]];
        let plus: [f32; BIVECTORS] = std::array::from_fn(|i| 0.5 * (b[i] + dual[i]));
        let minus: [f32; BIVECTORS] = std::array::from_fn(|i| 0.5 * (b[i] - dual[i]));
        let angle =
            |part: &[f32; BIVECTORS]| (2.0 * part.iter().map(|v| v * v).sum::<f32>()).sqrt();
        let (a, c) = (angle(&plus), angle(&minus));
        let sinc = |x: f32| if x == 0.0 { 1.0 } else { x.sin() / x };
        let (sa, sc) = (sinc(a), sinc(c));
        Self {
            s: 0.5 * (a.cos() + c.cos()),
            b: std::array::from_fn(|i| sa * plus[i] + sc * minus[i]),
            p: 0.5 * (a.cos() - c.cos()),
        }
    }

    /// Legacy ordered plane rotations: `prod_k exp(b[k] e[k])` in basis order.
    /// This is unitary, but is not `exp(sum_k b[k] e[k])` when planes do not
    /// commute. Retained unchanged for saved-model/demo compatibility; use `exp`
    /// for the exponential of a general bivector.
    pub fn from_bivector_half_angle(half_b: &Bivector4) -> Self {
        let mut acc = Self::identity();
        for (plane_idx, &half_theta) in half_b.b.iter().enumerate() {
            if half_theta.abs() > 1e-9 {
                let mut b = [0.0f32; 6];
                b[plane_idx] = half_theta.sin();
                let plane_rotor = Self {
                    s: half_theta.cos(),
                    b,
                    p: 0.0,
                };
                acc = acc.compose(&plane_rotor);
            }
        }
        acc
    }

    /// Construct a rotor that rotates by `angle_rad` in a single bivector plane `plane_idx` (`0..6`).
    /// $U = \cos(\theta/2) + \sin(\theta/2)\,\mathbf{e}_{ij}$.
    #[inline]
    pub fn from_plane_angle(plane_idx: usize, angle_rad: f32) -> Self {
        let half = 0.5 * angle_rad;
        let mut b = [0.0f32; 6];
        b[plane_idx] = half.sin();
        Self {
            s: half.cos(),
            b,
            p: 0.0,
        }
    }

    /// Legacy broadcast: sum K-channel generators at half angle, then compose
    /// ordered basis-plane rotations. Not the exponential of the sum for mixed
    /// noncommuting planes. Existing runtime/weight behavior is preserved.
    #[inline]
    pub fn from_perturbation<P: crate::control::PerturbationSignal + ?Sized>(
        signal: &P,
        generators: &[Bivector4],
    ) -> Self {
        let n = signal.len().min(generators.len());
        let mut total_half = Bivector4::zero();
        for (i, gen_b) in generators.iter().enumerate().take(n) {
            let val = signal.channel(i);
            if val != 0.0 {
                let scaled = gen_b.scale(0.5 * val);
                total_half = total_half.add(&scaled);
            }
        }
        Self::from_bivector_half_angle(&total_half)
    }

    /// Alias for `from_perturbation` accepting any K-channel signal.
    #[inline]
    pub fn from_controls<P: crate::control::PerturbationSignal + ?Sized>(
        signal: &P,
        generators: &[Bivector4],
    ) -> Self {
        Self::from_perturbation(signal, generators)
    }

    /// Convert this even rotor into a full 16-blade `Cl4_0` multivector.
    #[inline]
    pub fn to_cl4_0(&self) -> Cl4_0 {
        let mut blades = [0.0f32; BLADES];
        blades[B_S] = self.s;
        blades[B_E12] = self.b[0];
        blades[B_E13] = self.b[1];
        blades[B_E14] = self.b[2];
        blades[B_E23] = self.b[3];
        blades[B_E24] = self.b[4];
        blades[B_E34] = self.b[5];
        blades[B_E1234] = self.p;
        Cl4_0 { blades }
    }

    /// Reverse of the rotor $\tilde{U} = s - B + p\,e_{1234}$.
    #[inline]
    pub fn reverse(&self) -> Self {
        Self {
            s: self.s,
            b: [
                -self.b[0], -self.b[1], -self.b[2], -self.b[3], -self.b[4], -self.b[5],
            ],
            p: self.p,
        }
    }

    /// Compose two even rotors $U_{\text{out}} = U_1 U_2$ in $\mathcal{C}\ell_{4,0}^+$.
    #[inline]
    pub fn compose(&self, rhs: &Self) -> Self {
        let m = self.to_cl4_0().geo_mul(&rhs.to_cl4_0());
        Self {
            s: m.blades[B_S],
            b: [
                m.blades[B_E12],
                m.blades[B_E13],
                m.blades[B_E14],
                m.blades[B_E23],
                m.blades[B_E24],
                m.blades[B_E34],
            ],
            p: m.blades[B_E1234],
        }
    }

    /// Branchless sandwich product $\Psi' = U \Psi \tilde{U}$.
    ///
    /// - Any state commuting with the unit rotor satisfies
    ///   $U \Psi_A \tilde{U} = \Psi_A U \tilde{U} = \Psi_A$ (100% invariant!).
    /// - For a single generating bivector B, an anticommuting state satisfies
    ///   `exp(B) psi exp(-B) = exp(2B) psi`. Mixed generators need not have one
    ///   common commuting/anticommuting decomposition.
    #[inline]
    pub fn sandwich(&self, psi: &Cl4_0) -> Cl4_0 {
        let u = self.to_cl4_0();
        let u_rev = self.reverse().to_cl4_0();
        u.geo_mul(psi).geo_mul(&u_rev)
    }
}
