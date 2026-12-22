//! Compact Clifford radiance density element (whitepaper §3.2).
//!
//! One side of an active `HolonRegion`: four `vec4<f16>` rows, 32 bytes,
//! `align(8)`. This module owns only the schema; transport consumes it later.

use half::f16;

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn length(a: [f32; 3]) -> f32 {
    dot(a, a).sqrt()
}

/// The reflection sandwich: `v' = -n v n` for a unit normal, the same
/// relation as the vector reflection. It is the grade-1 projection of one
/// reflection versor.
pub fn reflect_dir(v: [f32; 3], n: [f32; 3]) -> [f32; 3] {
    let d = dot(n, v);
    [
        v[0] - 2.0 * d * n[0],
        v[1] - 2.0 * d * n[1],
        v[2] - 2.0 * d * n[2],
    ]
}

/// The Snell versor `cos(delta/2) + sin(delta/2) B` as a rotor quaternion
/// `(w, x, y, z)`. `None` is total internal reflection.
pub fn snell_versor(rd: [f32; 3], n: [f32; 3], eta: f32) -> Option<[f32; 4]> {
    let cos_i = (-dot(rd, n)).clamp(-1.0, 1.0);
    let sin2_t = eta * eta * (1.0 - cos_i * cos_i);
    if sin2_t > 1.0 {
        return None;
    }
    let cos_t = (1.0 - sin2_t).max(0.0).sqrt();
    let delta = cos_t.clamp(-1.0, 1.0).acos() - cos_i.acos();
    let axis = cross(rd, n);
    let len = length(axis);
    let (axis, half) = if len < 1.0e-9 {
        ([0.0, 0.0, 1.0], 0.0)
    } else {
        ([axis[0] / len, axis[1] / len, axis[2] / len], 0.5 * delta)
    };
    Some([
        half.cos(),
        axis[0] * half.sin(),
        axis[1] * half.sin(),
        axis[2] * half.sin(),
    ])
}

/// Rotate `v` by the versor `q = w + u` (the quaternion sandwich).
pub fn versor_rotate(v: [f32; 3], q: [f32; 4]) -> [f32; 3] {
    let u = [q[1], q[2], q[3]];
    let uv = cross(u, v);
    let uuv = cross(u, uv);
    [
        v[0] + 2.0 * (q[0] * uv[0] + uuv[0]),
        v[1] + 2.0 * (q[0] * uv[1] + uuv[1]),
        v[2] + 2.0 * (q[0] * uv[2] + uuv[2]),
    ]
}

/// The vector Snell projection, the reference for the versor.
pub fn refract_vec(rd: [f32; 3], n: [f32; 3], eta: f32) -> Option<[f32; 3]> {
    let cos_i = (-dot(rd, n)).clamp(-1.0, 1.0);
    let k = 1.0 - eta * eta * (1.0 - cos_i * cos_i);
    if k < 0.0 {
        return None;
    }
    let t = [
        eta * rd[0] + (eta * cos_i - k.sqrt()) * n[0],
        eta * rd[1] + (eta * cos_i - k.sqrt()) * n[1],
        eta * rd[2] + (eta * cos_i - k.sqrt()) * n[2],
    ];
    let len = length(t).max(1.0e-9);
    Some([t[0] / len, t[1] / len, t[2] / len])
}

/// `|det DPhi|^-1` for a spherical refractor at the receiver distance. The
/// paraxial focus is `f = n R / (2 (n - 1))`; the inverse magnification is
/// the caustic Jacobian, singular at the focus.
pub fn curvature_jacobian(radius: f32, distance: f32, ior: f32) -> f32 {
    let r = radius.max(1.0e-4);
    let n = ior.max(1.0);
    let f = n * r / (2.0 * (n - 1.0));
    let m = (1.0 - distance / f).abs().max(1.0e-4);
    1.0 / (m * m)
}

/// The same Jacobian for a finite object distance. A receiver at `receiver`
/// from the principal plane sees the image at `1/s' = 1/f - 1/s`; the
/// two-axis concentration is `(1 - receiver / s')^-2`, which reduces to
/// [`curvature_jacobian`] as the object recedes. At the image it is singular.
pub fn imaging_jacobian(radius: f32, ior: f32, object: f32, receiver: f32) -> f32 {
    let r = radius.max(1.0e-4);
    let n = ior.max(1.0);
    let f = n * r / (2.0 * (n - 1.0));
    let s = object.max(1.0e-4);
    let inv_image = 1.0 / f - 1.0 / s;
    let m = (1.0 - receiver * inv_image).abs().max(1.0e-4);
    1.0 / (m * m)
}

/// Why a [`CliffordRadiance`] could not be constructed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RadianceError {
    /// A component is NaN or infinite.
    NonFinite(&'static str),
    /// A scalar is outside `[0, 1]`.
    OutOfRange(&'static str),
}

impl std::fmt::Display for RadianceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NonFinite(field) => write!(f, "{field} is not finite"),
            Self::OutOfRange(field) => write!(f, "{field} is outside [0, 1]"),
        }
    }
}

impl std::error::Error for RadianceError {}

/// Grade-0/1/2 radiance summary carried per region side.
///
/// ```
/// # use rheo_dzog::CliffordRadiance;
/// let r = CliffordRadiance::new(
///     [0.5, 0.25, 0.125, 0.75],
///     [0.0, 0.0, 1.0, 0.5],
///     [0.0, 0.0, 0.0, 0.0],
///     [2.0, 1.0, 0.0, 0.0],
/// ).unwrap();
/// assert_eq!(r.coherence(), 0.75);
/// assert_eq!(r.to_bytes().len(), 32);
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C, align(8))]
pub struct CliffordRadiance {
    /// `(L0_r, L0_g, L0_b, coherence)`, linear HDR fluence.
    pub scalar_coherence: [f16; 4],
    /// `(Jx, Jy, Jz, concentration)`, unit Poynting direction.
    pub flux_dir_conc: [f16; 4],
    /// `(Bx, By, Bz, secondary_ratio)`, second-order lobe.
    pub bivector_lobe: [f16; 4],
    /// `(mean_free_path, caustic_jacobian_inv, disp, age)`.
    pub horizon_disp: [f16; 4],
}

impl CliffordRadiance {
    /// Validate and encode one element. A non-zero direction is normalized
    /// before quantization; a zero direction stays zero (isotropic).
    pub fn new(
        scalar_coherence: [f32; 4],
        flux_dir_conc: [f32; 4],
        bivector_lobe: [f32; 4],
        horizon_disp: [f32; 4],
    ) -> Result<Self, RadianceError> {
        finite4(scalar_coherence, ["L0_r", "L0_g", "L0_b", "coherence"])?;
        finite4(flux_dir_conc, ["Jx", "Jy", "Jz", "concentration"])?;
        finite4(bivector_lobe, ["Bx", "By", "Bz", "secondary_ratio"])?;
        finite4(
            horizon_disp,
            ["mean_free_path", "caustic_jacobian_inv", "disp", "age"],
        )?;

        let direction = [flux_dir_conc[0], flux_dir_conc[1], flux_dir_conc[2]];
        let len_sq = direction.iter().map(|v| v * v).sum::<f32>();
        let len = len_sq.sqrt();
        let direction = if len > 0.0 {
            direction.map(|v| v / len)
        } else {
            [0.0; 3]
        };

        unit_range(scalar_coherence[3], "coherence")?;
        unit_range(flux_dir_conc[3], "concentration")?;
        unit_range(bivector_lobe[3], "secondary_ratio")?;

        Ok(Self {
            scalar_coherence: encode(scalar_coherence),
            flux_dir_conc: encode([direction[0], direction[1], direction[2], flux_dir_conc[3]]),
            bivector_lobe: encode(bivector_lobe),
            horizon_disp: encode(horizon_disp),
        })
    }

    pub fn l0_rgb(&self) -> [f32; 3] {
        decode3(self.scalar_coherence)
    }

    pub fn coherence(&self) -> f32 {
        self.scalar_coherence[3].to_f32()
    }

    pub fn flux_direction(&self) -> [f32; 3] {
        decode3(self.flux_dir_conc)
    }

    pub fn concentration(&self) -> f32 {
        self.flux_dir_conc[3].to_f32()
    }

    pub fn bivector(&self) -> [f32; 3] {
        decode3(self.bivector_lobe)
    }

    pub fn secondary_ratio(&self) -> f32 {
        self.bivector_lobe[3].to_f32()
    }

    pub fn mean_free_path(&self) -> f32 {
        self.horizon_disp[0].to_f32()
    }

    pub fn caustic_jacobian_inv(&self) -> f32 {
        self.horizon_disp[1].to_f32()
    }

    pub fn dispersion(&self) -> f32 {
        self.horizon_disp[2].to_f32()
    }

    pub fn age(&self) -> f32 {
        self.horizon_disp[3].to_f32()
    }

    /// Little-endian half bit patterns, row-major, exactly 32 bytes.
    pub fn to_bytes(self) -> [u8; 32] {
        let mut out = [0u8; 32];
        let rows = [
            self.scalar_coherence,
            self.flux_dir_conc,
            self.bivector_lobe,
            self.horizon_disp,
        ];
        for (i, bits) in rows.into_iter().flatten().enumerate() {
            out[i * 2..i * 2 + 2].copy_from_slice(&bits.to_bits().to_le_bytes());
        }
        out
    }

    /// Decode rows produced by [`Self::to_bytes`].
    pub fn from_bytes(bytes: &[u8; 32]) -> Self {
        let row = |i: usize| -> [f16; 4] {
            std::array::from_fn(|j| {
                let k = (i * 4 + j) * 2;
                f16::from_bits(u16::from_le_bytes([bytes[k], bytes[k + 1]]))
            })
        };
        Self {
            scalar_coherence: row(0),
            flux_dir_conc: row(1),
            bivector_lobe: row(2),
            horizon_disp: row(3),
        }
    }
}

fn encode(v: [f32; 4]) -> [f16; 4] {
    v.map(f16::from_f32)
}

fn decode3(v: [f16; 4]) -> [f32; 3] {
    [v[0].to_f32(), v[1].to_f32(), v[2].to_f32()]
}

fn finite4(v: [f32; 4], names: [&'static str; 4]) -> Result<(), RadianceError> {
    v.into_iter().zip(names).try_for_each(|(x, name)| {
        x.is_finite()
            .then_some(())
            .ok_or(RadianceError::NonFinite(name))
    })
}

fn unit_range(x: f32, name: &'static str) -> Result<(), RadianceError> {
    (0.0..=1.0)
        .contains(&x)
        .then_some(())
        .ok_or(RadianceError::OutOfRange(name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{align_of, offset_of, size_of};

    fn sample() -> CliffordRadiance {
        CliffordRadiance::new(
            [0.5, 0.25, 0.125, 0.75],
            [0.6, 0.8, 0.0, 0.5],
            [0.0, 0.0, 1.0, 0.25],
            [2.0, 1.5, 0.0, 0.5],
        )
        .unwrap()
    }

    #[test]
    fn layout_is_four_vec4_f16_rows() {
        assert_eq!(size_of::<CliffordRadiance>(), 32);
        assert_eq!(align_of::<CliffordRadiance>(), 8);
        assert_eq!(offset_of!(CliffordRadiance, scalar_coherence), 0);
        assert_eq!(offset_of!(CliffordRadiance, flux_dir_conc), 8);
        assert_eq!(offset_of!(CliffordRadiance, bivector_lobe), 16);
        assert_eq!(offset_of!(CliffordRadiance, horizon_disp), 24);
    }

    #[test]
    fn bytes_roundtrip() {
        let r = sample();
        assert_eq!(CliffordRadiance::from_bytes(&r.to_bytes()), r);
        assert_eq!(r.to_bytes(), r.to_bytes());
    }

    #[test]
    fn accessors_decode_rows() {
        let r = sample();
        let close = |a: f32, b: f32| (a - b).abs() < 1e-3;
        assert!(close(r.l0_rgb()[0], 0.5));
        assert_eq!(r.coherence(), 0.75);
        assert!(close(r.flux_direction()[0], 0.6));
        assert!(close(r.flux_direction()[1], 0.8));
        assert_eq!(r.concentration(), 0.5);
        assert_eq!(r.bivector()[2], 1.0);
        assert_eq!(r.secondary_ratio(), 0.25);
        assert_eq!(r.mean_free_path(), 2.0);
        assert_eq!(r.caustic_jacobian_inv(), 1.5);
        assert_eq!(r.age(), 0.5);
    }

    #[test]
    fn direction_normalizes_or_stays_zero() {
        let r = CliffordRadiance::new([0.0; 4], [3.0, 0.0, 0.0, 1.0], [0.0; 4], [0.0; 4]).unwrap();
        assert_eq!(r.flux_direction(), [1.0, 0.0, 0.0]);

        let zero = CliffordRadiance::new([0.0; 4], [0.0; 4], [0.0; 4], [0.0; 4]).unwrap();
        assert_eq!(zero.flux_direction(), [0.0; 3]);

        let diagonal =
            CliffordRadiance::new([0.0; 4], [1.0, 1.0, 0.0, 0.0], [0.0; 4], [0.0; 4]).unwrap();
        let d = diagonal.flux_direction();
        assert!((d[0] - d[1]).abs() < 1e-6);
        assert!((d[0] * d[0] + d[1] * d[1] - 1.0).abs() < 1e-3);
    }

    #[test]
    fn scalar_ranges_reject() {
        let mut row = [0.0; 4];
        row[3] = 1.5;
        assert_eq!(
            CliffordRadiance::new(row, [0.0; 4], [0.0; 4], [0.0; 4]),
            Err(RadianceError::OutOfRange("coherence"))
        );

        let mut flux = [0.0; 4];
        flux[3] = -0.1;
        assert_eq!(
            CliffordRadiance::new([0.0; 4], flux, [0.0; 4], [0.0; 4]),
            Err(RadianceError::OutOfRange("concentration"))
        );

        let mut lobe = [0.0; 4];
        lobe[3] = 2.0;
        assert_eq!(
            CliffordRadiance::new([0.0; 4], [0.0; 4], lobe, [0.0; 4]),
            Err(RadianceError::OutOfRange("secondary_ratio"))
        );
    }

    #[test]
    fn snell_versor_matches_the_vector_projection() {
        let n = [0.0, 1.0, 0.0];
        for eta in [1.0 / 1.5, 1.5] {
            for theta in [0.1f32, 0.4, 0.6] {
                let rd = [theta.sin(), -theta.cos(), 0.0];
                let versor = snell_versor(rd, n, eta).expect("below TIR");
                let rotated = versor_rotate(rd, versor);
                let reference = refract_vec(rd, n, eta).expect("below TIR");
                for axis in 0..3 {
                    assert!(
                        (rotated[axis] - reference[axis]).abs() < 1.0e-5,
                        "eta {eta} theta {theta} axis {axis}: {rotated:?} vs {reference:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn snell_versor_reports_total_internal_reflection() {
        let rd = [0.9f32.sin(), -0.9f32.cos(), 0.0];
        assert!(snell_versor(rd, [0.0, 1.0, 0.0], 1.5).is_none());
    }

    #[test]
    fn reflection_sandwich_matches_the_vector_reflection() {
        let n = [0.0, 1.0, 0.0];
        let v = [0.3, -0.8, 0.5];
        let reflected = reflect_dir(v, n);
        assert!((reflected[0] - 0.3).abs() < 1.0e-6);
        assert!((reflected[1] - 0.8).abs() < 1.0e-6);
        assert!((reflected[2] - 0.5).abs() < 1.0e-6);
    }

    #[test]
    fn curvature_jacobian_is_one_at_the_lens_and_singular_at_focus() {
        let ior = 1.5;
        let radius = 0.2f32;
        assert!((curvature_jacobian(radius, 0.0, ior) - 1.0).abs() < 1.0e-6);
        let focus = ior * radius / (2.0 * (ior - 1.0));
        assert!(curvature_jacobian(radius, focus, ior) > 1.0e6);
    }

    #[test]
    fn imaging_jacobian_reduces_to_the_parallel_law() {
        let (ior, radius) = (1.5, 0.2f32);
        for distance in [0.0, 0.3, 0.7] {
            let parallel = curvature_jacobian(radius, distance, ior);
            let finite = imaging_jacobian(radius, ior, 1.0e7, distance);
            assert!((finite - parallel).abs() < 1.0e-4, "{finite} vs {parallel}");
        }
    }

    #[test]
    fn imaging_jacobian_is_singular_at_the_finite_conjugate_image() {
        let (ior, radius, object) = (1.42, 0.7f32, 5.75f32);
        let f = ior * radius / (2.0 * (ior - 1.0));
        let image = 1.0 / (1.0 / f - 1.0 / object);
        assert!(imaging_jacobian(radius, ior, object, image) > 1.0e6);
        assert!(imaging_jacobian(radius, ior, object, image * 3.0) < 2.0);
    }

    #[test]
    fn non_finite_rejects() {
        assert_eq!(
            CliffordRadiance::new([f32::INFINITY, 0.0, 0.0, 0.0], [0.0; 4], [0.0; 4], [0.0; 4]),
            Err(RadianceError::NonFinite("L0_r"))
        );
        assert_eq!(
            CliffordRadiance::new([0.0; 4], [0.0; 4], [0.0; 4], [f32::NAN, 0.0, 0.0, 0.0]),
            Err(RadianceError::NonFinite("mean_free_path"))
        );
    }
}
