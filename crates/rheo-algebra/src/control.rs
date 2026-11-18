//! Domain-agnostic K-channel control signal.
//!
//! A project may use 2 buttons, a 6-channel controller, a 30-key keyboard, or an
//! arbitrary slice. `rheo` owns the concrete `Perturbation` record; this crate
//! owns only the reusable channel interface used by rotor construction.

/// A K-channel perturbation signal `u_t ∈ R^K`.
pub trait PerturbationSignal {
    /// Total number of perturbation channels.
    fn len(&self) -> usize;

    /// Scalar activation for channel `i`.
    fn channel(&self, i: usize) -> f32;

    fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl PerturbationSignal for [f32] {
    fn len(&self) -> usize {
        <[f32]>::len(self)
    }

    fn channel(&self, i: usize) -> f32 {
        self[i]
    }
}

impl<const N: usize> PerturbationSignal for [f32; N] {
    fn len(&self) -> usize {
        N
    }

    fn channel(&self, i: usize) -> f32 {
        self[i]
    }
}

impl PerturbationSignal for Vec<f32> {
    fn len(&self) -> usize {
        Vec::len(self)
    }

    fn channel(&self, i: usize) -> f32 {
        self[i]
    }
}
