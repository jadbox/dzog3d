//! Projective geometric algebra `Cℓ(3,0,1)` and Plücker ray lines.
//!
//! The basis satisfies `e1² = e2² = e3² = +1` and `e0² = 0`. The 16 blades are
//! stored in grade order:
//!
//! | Grade | Blades |
//! | --- | --- |
//! | 0 | `1` |
//! | 1 | `e0 e1 e2 e3` |
//! | 2 | `e01 e02 e03 e12 e13 e23` |
//! | 3 | `e012 e013 e023 e123` |
//! | 4 | `e0123` |
//!
//! A finite line through point `c` with direction `d` is the Plücker bivector
//! `L = d + e0 m`, where `m = c × d` is the moment. [`Line3`] stores `(d, m)`;
//! [`Ray3`] adds a unit direction and an origin. The moment is perpendicular to
//! the direction, which is the Plücker relation that makes `L` decomposable.
//!
//! In the plane `z = 0`, `d_z = 0` and `m = (0, 0, c_x d_y - c_y d_x)`. The
//! representation therefore degenerates to the 2D line `(d_x, d_y, m_z)` with
//! no runtime branch.
//!
//! The 16 blade count matches the process field, but the field currently uses
//! the Euclidean `Cl(4,0)` layout in [`super`]. Mapping the two index orders is
//! a future integration step; this module defines the projective algebra only.

use bytemuck::{Pod, Zeroable};
use serde::{Deserialize, Serialize};
use std::ops::{Add, AddAssign, Mul, Neg, Sub};

/// Number of basis blades in `Cℓ(3,0,1)`.
pub const PGA_BLADES: usize = 16;

// Grade-ordered blade indices.
pub const P_S: usize = 0;
pub const P_E0: usize = 1;
pub const P_E1: usize = 2;
pub const P_E2: usize = 3;
pub const P_E3: usize = 4;
pub const P_E01: usize = 5;
pub const P_E02: usize = 6;
pub const P_E03: usize = 7;
pub const P_E12: usize = 8;
pub const P_E13: usize = 9;
pub const P_E23: usize = 10;
pub const P_E012: usize = 11;
pub const P_E013: usize = 12;
pub const P_E023: usize = 13;
pub const P_E123: usize = 14;
pub const P_E0123: usize = 15;

/// Relative tolerance for Plücker predicates under `f32` arithmetic.
pub const PLUCKER_EPS: f32 = 1e-5;

/// Grade of each blade in [`PGA_BLADES`] order.
pub const PGA_GRADE: [u8; PGA_BLADES] = [0, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2, 3, 3, 3, 3, 4];

/// True when the blade has no `e0` factor (the Euclidean bulk).
pub const PGA_BULK: [bool; PGA_BLADES] = [
    true, false, true, true, true, false, false, false, true, true, true, false, false, false,
    true, false,
];

/// Clifford reversion sign for each blade: `(-1)^(k(k-1)/2)`.
pub const PGA_REVERSE_SIGN: [f32; PGA_BLADES] = [
    1.0, 1.0, 1.0, 1.0, 1.0, -1.0, -1.0, -1.0, -1.0, -1.0, -1.0, -1.0, -1.0, -1.0, -1.0, 1.0,
];

/// Basis mask for each blade in [`PGA_BLADES`] order (`bit 0 = e0`).
pub const PGA_MASKS: [u8; PGA_BLADES] = MASKS;

/// Basis mask for `e0`, the only degenerate basis vector.
const E0_MASK: u8 = 0b0001;

/// Basis masks in grade order (`bit 0 = e0`, `bit 1 = e1`, `bit 2 = e2`, `bit 3 = e3`).
const MASKS: [u8; PGA_BLADES] = [
    0b0000, // 1
    0b0001, // e0
    0b0010, // e1
    0b0100, // e2
    0b1000, // e3
    0b0011, // e01
    0b0101, // e02
    0b1001, // e03
    0b0110, // e12
    0b1010, // e13
    0b1100, // e23
    0b0111, // e012
    0b1011, // e013
    0b1101, // e023
    0b1110, // e123
    0b1111, // e0123
];

/// Inverse of [`MASKS`].
const MASK_TO_IDX: [usize; PGA_BLADES] = [
    0,  // 0b0000 -> 1
    1,  // 0b0001 -> e0
    2,  // 0b0010 -> e1
    5,  // 0b0011 -> e01
    3,  // 0b0100 -> e2
    6,  // 0b0101 -> e02
    8,  // 0b0110 -> e12
    11, // 0b0111 -> e012
    4,  // 0b1000 -> e3
    7,  // 0b1001 -> e03
    9,  // 0b1010 -> e13
    12, // 0b1011 -> e013
    10, // 0b1100 -> e23
    13, // 0b1101 -> e023
    14, // 0b1110 -> e123
    15, // 0b1111 -> e0123
];

/// Product sign of two basis blades; zero when both contain `e0`.
const fn blade_product_sign(a: u8, b: u8) -> f32 {
    if (a & b & E0_MASK) != 0 {
        0.0
    } else {
        crate::cl4::basis_mul_sign(a, b)
    }
}

/// 16-blade multivector in `Cℓ(3,0,1)`.
#[repr(C, align(64))]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable, Serialize, Deserialize)]
pub struct Pga3 {
    pub blades: [f32; PGA_BLADES],
}

impl Default for Pga3 {
    #[inline]
    fn default() -> Self {
        Self::zero()
    }
}

impl Pga3 {
    #[inline]
    pub const fn zero() -> Self {
        Self {
            blades: [0.0; PGA_BLADES],
        }
    }

    #[inline]
    pub const fn scalar(s: f32) -> Self {
        let mut blades = [0.0; PGA_BLADES];
        blades[P_S] = s;
        Self { blades }
    }

    /// Multiplicative identity `1`.
    #[inline]
    pub const fn identity() -> Self {
        Self::scalar(1.0)
    }

    #[inline]
    pub const fn basis(idx: usize, val: f32) -> Self {
        let mut blades = [0.0; PGA_BLADES];
        blades[idx] = val;
        Self { blades }
    }

    /// Grade-0 component.
    #[inline]
    pub fn scalar_part(&self) -> f32 {
        self.blades[P_S]
    }

    /// Coefficient norm squared. In degenerate PGA this is a numerical
    /// magnitude, not a rotor invariant.
    #[inline]
    pub fn norm_sq(&self) -> f32 {
        self.blades.iter().map(|v| v * v).sum()
    }

    #[inline]
    pub fn norm(&self) -> f32 {
        self.norm_sq().sqrt()
    }

    #[inline]
    pub fn is_zero(&self, eps: f32) -> bool {
        self.norm_sq() <= eps * eps
    }

    /// Clifford reversion: grade `k` gains `(-1)^(k(k-1)/2)`.
    #[inline]
    pub fn reverse(&self) -> Self {
        let mut blades = self.blades;
        for (i, &mask) in MASKS.iter().enumerate() {
            if matches!(mask.count_ones(), 2 | 3) {
                blades[i] = -blades[i];
            }
        }
        Self { blades }
    }

    /// Full geometric product in `Cℓ(3,0,1)`.
    #[inline]
    pub fn geo_mul(&self, rhs: &Self) -> Self {
        let mut out = [0.0f32; PGA_BLADES];
        for i in 0..PGA_BLADES {
            let a = self.blades[i];
            if a == 0.0 {
                continue;
            }
            let mask_a = MASKS[i];
            for j in 0..PGA_BLADES {
                let b = rhs.blades[j];
                if b == 0.0 {
                    continue;
                }
                let mask_b = MASKS[j];
                let sign = blade_product_sign(mask_a, mask_b);
                if sign != 0.0 {
                    out[MASK_TO_IDX[(mask_a ^ mask_b) as usize]] += sign * a * b;
                }
            }
        }
        Self { blades: out }
    }

    /// Commutator `[A, B] = AB - BA`.
    #[inline]
    pub fn commutator(&self, rhs: &Self) -> Self {
        self.geo_mul(rhs) - rhs.geo_mul(self)
    }

    /// Euclidean rotor `R = exp(-½ θ B̂)` for a unit axis.
    ///
    /// The bivector is `B̂ = a_x e23 - a_y e13 + a_z e12`, the same direction
    /// mapping as [`Pga3::from_line`]. The rotor acts by `R L R~`.
    pub fn rotor(axis: [f32; 3], angle: f32) -> Option<Self> {
        let axis = normalize(axis)?;
        if !angle.is_finite() {
            return None;
        }
        let half = 0.5 * angle;
        let (sin, cos) = half.sin_cos();
        let mut blades = [0.0; PGA_BLADES];
        blades[P_S] = cos;
        blades[P_E23] = -sin * axis[0];
        blades[P_E13] = sin * axis[1];
        blades[P_E12] = -sin * axis[2];
        Some(Self { blades })
    }

    /// Translator `T = 1 - ½ e0 t`.
    ///
    /// Acting by `T L T~` on a line leaves the direction unchanged and adds
    /// `t × d` to the moment. `T T~ = 1` because `e0² = 0`. The sign places the
    /// translation on the same side as the ray origin update `c ↦ c + t`.
    pub fn translator(translation: [f32; 3]) -> Option<Self> {
        if !translation.iter().all(|v| v.is_finite()) {
            return None;
        }
        let mut blades = [0.0; PGA_BLADES];
        blades[P_S] = 1.0;
        blades[P_E01] = -0.5 * translation[0];
        blades[P_E02] = -0.5 * translation[1];
        blades[P_E03] = -0.5 * translation[2];
        Some(Self { blades })
    }

    /// Sandwich product `M X M~`.
    ///
    /// For a unit rotor or motor, `M~ = M⁻¹`. A non-unit even element scales
    /// the result by `M M~`; it does not conjugate.
    #[inline]
    pub fn sandwich(&self, x: &Self) -> Self {
        self.geo_mul(x).geo_mul(&self.reverse())
    }

    /// Transform a finite line by sandwich conjugation.
    pub fn transform_line(&self, line: &Line3) -> Option<Line3> {
        self.sandwich(&line.to_pga()).as_line()
    }

    /// Embed a Plücker line as the grade-2 bivector `d + e0 m`.
    #[inline]
    pub fn from_line(line: &Line3) -> Self {
        let [dx, dy, dz] = line.direction;
        let [mx, my, mz] = line.moment;
        let mut blades = [0.0; PGA_BLADES];
        blades[P_E23] = dx;
        blades[P_E13] = -dy; // e31 = -e13
        blades[P_E12] = dz;
        blades[P_E01] = mx;
        blades[P_E02] = my;
        blades[P_E03] = mz;
        Self { blades }
    }

    /// Recover a finite line from the grade-2 part. Higher grades are ignored.
    #[inline]
    pub fn as_line(&self) -> Option<Line3> {
        Line3::from_plucker(
            [self.blades[P_E23], -self.blades[P_E13], self.blades[P_E12]],
            [self.blades[P_E01], self.blades[P_E02], self.blades[P_E03]],
        )
    }

    #[inline]
    pub fn scale(&self, s: f32) -> Self {
        let mut blades = self.blades;
        for v in &mut blades {
            *v *= s;
        }
        Self { blades }
    }
}

impl Add for Pga3 {
    type Output = Self;
    #[inline]
    fn add(self, rhs: Self) -> Self {
        let mut blades = self.blades;
        for (v, r) in blades.iter_mut().zip(rhs.blades) {
            *v += r;
        }
        Self { blades }
    }
}

impl AddAssign for Pga3 {
    #[inline]
    fn add_assign(&mut self, rhs: Self) {
        for (v, r) in self.blades.iter_mut().zip(rhs.blades) {
            *v += r;
        }
    }
}

impl Sub for Pga3 {
    type Output = Self;
    #[inline]
    fn sub(self, rhs: Self) -> Self {
        let mut blades = self.blades;
        for (v, r) in blades.iter_mut().zip(rhs.blades) {
            *v -= r;
        }
        Self { blades }
    }
}

impl Mul<f32> for Pga3 {
    type Output = Self;
    #[inline]
    fn mul(self, rhs: f32) -> Self {
        self.scale(rhs)
    }
}

impl Neg for Pga3 {
    type Output = Self;
    #[inline]
    fn neg(self) -> Self {
        self.scale(-1.0)
    }
}

/// Finite Plücker line `L = d + e0 m`.
///
/// `direction` is homogeneous: any nonzero scale describes the same line, with
/// `moment` scaled by the same factor. Constructors preserve the caller's scale,
/// so [`Line3::to_pga`] and [`Pga3::as_line`] round-trip exactly. Use
/// [`Line3::unit_direction`] when world units matter.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable, Serialize, Deserialize)]
pub struct Line3 {
    direction: [f32; 3],
    moment: [f32; 3],
}

impl Line3 {
    /// Line through two finite points. `None` for coincident or non-finite input.
    pub fn through(a: [f32; 3], b: [f32; 3]) -> Option<Self> {
        let direction = sub(b, a);
        let moment = cross(a, direction);
        Self::from_plucker(direction, moment)
    }

    /// Validate homogeneous Plücker coordinates `(d, m)`.
    ///
    /// Requires a finite, nonzero direction and `d · m = 0`; the latter is the
    /// Plücker relation that makes the bivector decomposable as a line.
    pub fn from_plucker(direction: [f32; 3], moment: [f32; 3]) -> Option<Self> {
        let d2 = dot(direction, direction);
        let finite = direction.iter().chain(moment.iter()).all(|v| v.is_finite());
        if !finite || d2 <= 0.0 || !d2.is_finite() {
            return None;
        }
        let scale = d2.sqrt() * norm(moment);
        if dot(direction, moment).abs() > PLUCKER_EPS * scale {
            return None;
        }
        Some(Self { direction, moment })
    }

    #[inline]
    pub fn direction(&self) -> [f32; 3] {
        self.direction
    }

    #[inline]
    pub fn moment(&self) -> [f32; 3] {
        self.moment
    }

    #[inline]
    pub fn unit_direction(&self) -> [f32; 3] {
        scale(self.direction, 1.0 / norm(self.direction))
    }

    /// Scale `(d, m)` so `|d| = 1`; the same projective line.
    #[inline]
    pub fn normalized(&self) -> Self {
        let inv = 1.0 / norm(self.direction);
        Self {
            direction: scale(self.direction, inv),
            moment: scale(self.moment, inv),
        }
    }

    /// Euclidean distance from `p` to the line.
    #[inline]
    pub fn distance_to_point(&self, p: [f32; 3]) -> f32 {
        norm(sub(cross(p, self.direction), self.moment)) / norm(self.direction)
    }

    /// Point on the line closest to `p`.
    pub fn closest_point(&self, p: [f32; 3]) -> [f32; 3] {
        let origin = self.canonical_point();
        let d = self.unit_direction();
        add(origin, scale(d, dot(sub(p, origin), d)))
    }

    /// Symmetric Plücker reciprocal product `d1 · m2 + d2 · m1`.
    ///
    /// It vanishes for coplanar lines, including parallel lines that meet only
    /// at infinity. Swapping the operands leaves it unchanged.
    #[inline]
    pub fn reciprocal(&self, other: &Self) -> f32 {
        dot(self.direction, other.moment) + dot(other.direction, self.moment)
    }

    /// True when the lines are coplanar: they intersect, are parallel, or coincide.
    pub fn is_coplanar(&self, other: &Self) -> bool {
        let scale =
            norm(self.direction) * norm(other.moment) + norm(other.direction) * norm(self.moment);
        self.reciprocal(other).abs() <= PLUCKER_EPS * scale
    }

    /// Unique finite intersection point, or `None` for skew, parallel, or coincident lines.
    pub fn intersection(&self, other: &Self) -> Option<[f32; 3]> {
        if !self.is_coplanar(other) {
            return None;
        }
        let n = cross(self.direction, other.direction);
        let n2 = dot(n, n);
        if n2 == 0.0 {
            return None; // parallel or coincident: no unique finite point
        }
        let c1 = self.canonical_point();
        let c2 = other.canonical_point();
        let t = dot(cross(sub(c2, c1), other.direction), n) / n2;
        Some(add(c1, scale(self.direction, t)))
    }

    /// Embed as the grade-2 multivector `d + e0 m`.
    #[inline]
    pub fn to_pga(&self) -> Pga3 {
        Pga3::from_line(self)
    }

    /// Closest point on the line to the origin: `(d × m) / |d|²`.
    fn canonical_point(&self) -> [f32; 3] {
        scale(
            cross(self.direction, self.moment),
            1.0 / dot(self.direction, self.direction),
        )
    }
}

/// Unit ray: an origin and a normalized direction.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable, Serialize, Deserialize)]
pub struct Ray3 {
    origin: [f32; 3],
    direction: [f32; 3],
}

impl Ray3 {
    /// Normalize `direction`; `None` for zero or non-finite input.
    pub fn new(origin: [f32; 3], direction: [f32; 3]) -> Option<Self> {
        if !origin.iter().all(|v| v.is_finite()) {
            return None;
        }
        Some(Self {
            origin,
            direction: normalize(direction)?,
        })
    }

    /// Perspective ray through normalized device coordinates.
    ///
    /// `ndc` spans `[-1, 1]` with `+x` right and `+y` up. `fov_y` is the full
    /// vertical field of view in radians; `aspect` is `width / height`. The
    /// camera looks along `-z`, so the center ray is `(0, 0, -1)`.
    pub fn pinhole(origin: [f32; 3], ndc: [f32; 2], fov_y: f32, aspect: f32) -> Option<Self> {
        if !(fov_y > 0.0 && fov_y < std::f32::consts::PI && aspect > 0.0) {
            return None;
        }
        let tan_half = (0.5 * fov_y).tan();
        Self::new(
            origin,
            [ndc[0] * tan_half * aspect, ndc[1] * tan_half, -1.0],
        )
    }

    /// Orthographic ray: the image point is the origin, `view_direction` is shared.
    pub fn orthographic(image_point: [f32; 3], view_direction: [f32; 3]) -> Option<Self> {
        Self::new(image_point, view_direction)
    }

    #[inline]
    pub fn origin(&self) -> [f32; 3] {
        self.origin
    }

    #[inline]
    pub fn direction(&self) -> [f32; 3] {
        self.direction
    }

    /// Point at distance `t` along the unit direction.
    #[inline]
    pub fn at(&self, t: f32) -> [f32; 3] {
        add(self.origin, scale(self.direction, t))
    }

    /// Plücker line carrying this ray's direction and moment.
    #[inline]
    pub fn line(&self) -> Line3 {
        Line3 {
            direction: self.direction,
            moment: cross(self.origin, self.direction),
        }
    }
}

/// Normalize a finite, nonzero 3-vector.
#[inline]
pub fn normalize(v: [f32; 3]) -> Option<[f32; 3]> {
    let n2 = dot(v, v);
    if !v.iter().all(|c| c.is_finite()) || n2 <= 0.0 || !n2.is_finite() {
        return None;
    }
    Some(scale(v, 1.0 / n2.sqrt()))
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
fn norm(a: [f32; 3]) -> f32 {
    dot(a, a).sqrt()
}

#[inline]
fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[inline]
fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[inline]
fn scale(a: [f32; 3], s: f32) -> [f32; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}

/// A homogeneous image point `(x, y, w)`. `w = 0` is a direction at infinity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point2 {
    pub x: f32,
    pub y: f32,
    pub w: f32,
}

impl Point2 {
    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y, w: 1.0 }
    }

    pub fn from_homogeneous(x: f32, y: f32, w: f32) -> Self {
        Self { x, y, w }
    }

    pub fn euclidean(&self) -> Option<[f32; 2]> {
        if self.w.abs() <= 1.0e-6 {
            None
        } else {
            Some([self.x / self.w, self.y / self.w])
        }
    }
}

/// A projective image line `a x + b y + c = 0`. The normal is `(a, b)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line2 {
    pub a: f32,
    pub b: f32,
    pub c: f32,
}

impl Line2 {
    pub fn new(a: f32, b: f32, c: f32) -> Self {
        Self { a, b, c }
    }

    /// The join of two points (their homogeneous cross product).
    pub fn through(first: Point2, second: Point2) -> Option<Self> {
        let a = first.y * second.w - first.w * second.y;
        let b = first.w * second.x - first.x * second.w;
        let c = first.x * second.y - first.y * second.x;
        if a.abs() + b.abs() <= 1.0e-8 {
            return None;
        }
        Some(Self { a, b, c })
    }

    /// The meet of two lines. Parallel lines meet at a point with `w = 0`.
    pub fn meet(&self, other: &Self) -> Option<Point2> {
        let x = self.b * other.c - self.c * other.b;
        let y = self.c * other.a - self.a * other.c;
        let w = self.a * other.b - self.b * other.a;
        if x.abs() + y.abs() + w.abs() <= 1.0e-8 {
            return None;
        }
        Some(Point2 { x, y, w })
    }

    pub fn normal_angle(&self) -> f32 {
        self.b.atan2(self.a)
    }

    /// Signed distance from a finite point to the line, normalized.
    pub fn distance_to(&self, point: Point2) -> Option<f32> {
        let [x, y] = point.euclidean()?;
        let norm = (self.a * self.a + self.b * self.b).sqrt();
        if norm <= 1.0e-8 {
            return None;
        }
        Some((self.a * x + self.b * y + self.c) / norm)
    }

    pub fn normalized(&self) -> Option<Self> {
        let norm = (self.a * self.a + self.b * self.b).sqrt();
        if norm <= 1.0e-8 {
            return None;
        }
        Some(Self {
            a: self.a / norm,
            b: self.b / norm,
            c: self.c / norm,
        })
    }
}

#[cfg(test)]
mod projective_2d_tests {
    use super::*;

    #[test]
    fn lines_meet_at_known_point() {
        let horizontal = Line2::new(0.0, 1.0, -2.0); // y = 2
        let vertical = Line2::new(1.0, 0.0, -1.0); // x = 1
        let point = horizontal.meet(&vertical).expect("meet");
        let [x, y] = point.euclidean().expect("finite");
        assert!((x - 1.0).abs() < 1.0e-6);
        assert!((y - 2.0).abs() < 1.0e-6);
    }

    #[test]
    fn parallel_lines_meet_at_infinity() {
        let a = Line2::new(0.0, 1.0, -1.0);
        let b = Line2::new(0.0, 1.0, -3.0);
        let point = a.meet(&b).expect("direction");
        assert!(point.euclidean().is_none());
    }

    #[test]
    fn join_through_two_points() {
        let line = Line2::through(Point2::new(0.0, 0.0), Point2::new(2.0, 2.0)).expect("join");
        let d = line.distance_to(Point2::new(1.0, 1.0)).expect("distance");
        assert!(d.abs() < 1.0e-6);
    }
}

/// An oriented Euclidean plane `normal · x + offset = 0`, normalized.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plane3 {
    pub normal: [f32; 3],
    pub offset: f32,
}

impl Plane3 {
    pub fn new(normal: [f32; 3], offset: f32) -> Option<Self> {
        let length = norm(normal);
        if !normal.iter().all(|value| value.is_finite()) || !offset.is_finite() || length <= 1.0e-8
        {
            return None;
        }
        Some(Self {
            normal: scale(normal, 1.0 / length),
            offset: offset / length,
        })
    }

    /// The join of three points: the plane containing them.
    pub fn through(a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> Option<Self> {
        let normal = cross(sub(b, a), sub(c, a));
        if norm(normal) <= 1.0e-8 {
            return None;
        }
        Self::new(normal, -dot(normal, a))
    }

    /// Move the plane by `distance` along its normal.
    pub fn translated(&self, distance: f32) -> Self {
        Self {
            normal: self.normal,
            offset: self.offset - distance,
        }
    }

    pub fn signed_distance(&self, point: [f32; 3]) -> f32 {
        dot(self.normal, point) + self.offset
    }

    /// The meet of two planes: their common line, or `None` if parallel.
    pub fn meet(&self, other: &Self) -> Option<Line3> {
        let direction = cross(self.normal, other.normal);
        let length_sq = dot(direction, direction);
        if length_sq <= 1.0e-10 {
            return None;
        }
        let cosine = dot(self.normal, other.normal);
        let det = 1.0 - cosine * cosine;
        if det.abs() <= 1.0e-8 {
            return None;
        }
        let alpha = (-self.offset + cosine * other.offset) / det;
        let beta = (-other.offset + cosine * self.offset) / det;
        let point = add(scale(self.normal, alpha), scale(other.normal, beta));
        Line3::through(point, add(point, direction))
    }

    /// The meet of three planes: their common point, or `None` if degenerate.
    pub fn meet_three(&self, b: &Self, c: &Self) -> Option<[f32; 3]> {
        let bxc = cross(b.normal, c.normal);
        let det = dot(self.normal, bxc);
        if det.abs() <= 1.0e-8 {
            return None;
        }
        let cxa = cross(c.normal, self.normal);
        let axb = cross(self.normal, b.normal);
        let point = scale(
            add(
                add(scale(bxc, -self.offset), scale(cxa, -b.offset)),
                scale(axb, -c.offset),
            ),
            1.0 / det,
        );
        Some(point)
    }
}

#[cfg(test)]
mod plane_tests {
    use super::*;

    #[test]
    fn three_planes_meet_at_known_point() {
        let x = Plane3::new([1.0, 0.0, 0.0], -1.0).unwrap(); // x = 1
        let y = Plane3::new([0.0, 1.0, 0.0], -2.0).unwrap(); // y = 2
        let z = Plane3::new([0.0, 0.0, 1.0], -3.0).unwrap(); // z = 3
        let point = x.meet_three(&y, &z).expect("point");
        assert!((point[0] - 1.0).abs() < 1.0e-6);
        assert!((point[1] - 2.0).abs() < 1.0e-6);
        assert!((point[2] - 3.0).abs() < 1.0e-6);
    }

    #[test]
    fn two_planes_meet_in_the_z_line() {
        let x = Plane3::new([1.0, 0.0, 0.0], -1.0).unwrap();
        let y = Plane3::new([0.0, 1.0, 0.0], -2.0).unwrap();
        let line = x.meet(&y).expect("line");
        let direction = line.unit_direction();
        assert!(direction[2].abs() > 0.999);
        let distance = line.distance_to_point([1.0, 2.0, 9.0]);
        assert!(distance.abs() < 1.0e-5);
    }

    #[test]
    fn three_points_join_in_one_plane() {
        let plane =
            Plane3::through([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]).expect("plane");
        assert!((plane.normal[2] - 1.0).abs() < 1.0e-6);
        assert!(plane.signed_distance([3.0, 4.0, 0.0]).abs() < 1.0e-6);
    }
}
