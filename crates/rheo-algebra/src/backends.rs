//! Feature-gated availability smoke checks for the T0.9 bake-off.
//!
//! Private to the crate: these only prove that each candidate compiles at the
//! algebra seam and that its basic API is callable. They are not public API and
//! do not select a winner; `benches/bakeoff.rs` holds the measured comparison.

#[cfg(feature = "small-dense")]
pub fn nalgebra_smoke() -> f64 {
    let v = nalgebra::Vector3::new(1.0_f64, 2.0, 3.0);
    v.norm()
}

#[cfg(feature = "reference")]
pub fn clifford_smoke() -> f64 {
    use clifford::prelude::*;
    let v: Multivector<f64, Euclidean3> = Multivector::vector(&[1.0, 2.0, 3.0]);
    let _ = v;
    1.0
}

#[cfg(feature = "dense")]
pub fn faer_smoke() -> f64 {
    let m = faer::Mat::<f64>::zeros(2, 2);
    m.nrows() as f64
}

#[cfg(feature = "sparse")]
pub fn sprs_smoke() -> usize {
    let mut m = sprs::TriMat::new((2, 2));
    m.add_triplet(0, 0, 1.0_f64);
    m.to_csr::<usize>().nnz()
}

#[cfg(feature = "topology")]
pub fn dexterior_smoke() -> usize {
    let _: Option<dexterior::Cochain<0, dexterior::Primal>> = None;
    0
}

#[cfg(feature = "topology")]
pub fn petgraph_smoke() -> usize {
    petgraph::Graph::<(), ()>::new().node_count()
}

#[cfg(feature = "offline")]
pub fn rayon_smoke() -> i32 {
    use rayon::prelude::*;
    (0..4).into_par_iter().sum()
}

#[cfg(feature = "offline")]
pub fn rustfft_smoke() -> usize {
    let mut planner = rustfft::FftPlanner::<f64>::new();
    let fft = planner.plan_fft_forward(4);
    fft.get_inplace_scratch_len() + 4
}

#[cfg(test)]
mod tests {
    #[cfg(feature = "small-dense")]
    #[test]
    fn nalgebra_is_available() {
        assert!(super::nalgebra_smoke() > 0.0);
    }

    #[cfg(feature = "reference")]
    #[test]
    fn clifford_is_available() {
        assert_eq!(super::clifford_smoke(), 1.0);
    }

    #[cfg(feature = "dense")]
    #[test]
    fn faer_is_available() {
        assert_eq!(super::faer_smoke(), 2.0);
    }

    #[cfg(feature = "sparse")]
    #[test]
    fn sprs_is_available() {
        assert_eq!(super::sprs_smoke(), 1);
    }

    #[cfg(feature = "topology")]
    #[test]
    fn topology_crates_are_available() {
        assert_eq!(super::dexterior_smoke(), 0);
        assert_eq!(super::petgraph_smoke(), 0);
    }

    #[cfg(feature = "offline")]
    #[test]
    fn offline_crates_are_available() {
        assert_eq!(super::rayon_smoke(), 6);
        assert!(super::rustfft_smoke() >= 4);
    }
}
