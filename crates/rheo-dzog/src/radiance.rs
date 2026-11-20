//! Compact Clifford radiance density element (whitepaper §3.2).
//!
//! One side of an active `HolonRegion`: four `vec4<f16>` rows, 32 bytes,
//! `align(8)`. This module owns only the schema; transport consumes it later.

use half::f16;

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
