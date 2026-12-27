//! Fourier transforms of `f64` data, from one non-generic entry point.
//!
//! The plans come from `rustfft`'s planner, which is generic: the crates that call it would compile the
//! whole library themselves. These functions are not generic, so the code is compiled here, once.

use std::sync::Arc;

pub use rustfft::{Fft, num_complex};

use rustfft::FftPlanner;

/// The forward transform of length `n`.
pub fn forward(n: usize) -> Arc<dyn Fft<f64>> {
    FftPlanner::new().plan_fft_forward(n)
}

/// The inverse transform of length `n`, without the division by `n`.
pub fn inverse(n: usize) -> Arc<dyn Fft<f64>> {
    FftPlanner::new().plan_fft_inverse(n)
}
