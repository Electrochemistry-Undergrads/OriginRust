//! The single-level two-dimensional discrete wavelet transform of a matrix (Analysis > Signal
//! Processing > Wavelet: 2D Decompose and 2D Reconstruction; `docs/spec/analysis-tools.md` 19.8).
//!
//! OriginLab's help says the decomposition is separable, one 1D filtering and downsampling per
//! direction, and that the end extension is always periodic (2D Wavelet Decomposition page, DWT2
//! algorithm page). This module applies the 1D periodic transform of [`crate::wavelet::dwt`] first
//! along the row index (down the columns, for each column) and then along the column index, and the
//! inverse in the reverse order with [`crate::wavelet::idwt`]. The four quarter-size matrices are:
//!
//! * `ca`: low along the row index, low along the column index (approximation);
//! * `ch`: high along the row index, low along the column index (horizontal details: the variation
//!   runs down the rows, so the horizontal edges show; this is the `cH` of PyWavelets' `dwt2`);
//! * `cv`: low along the row index, high along the column index (vertical details; PyWavelets' `cV`);
//! * `cd`: high in both (diagonal details; PyWavelets' `cD`).
//!
//! The direction of each output is checked against PyWavelets (`cH` of a matrix that varies down the
//! rows only, `cV` of one that varies along the columns only: `wavelet2d` tests). OriginLab's
//! DWT2 algorithm diagram (Algorithm_DWT2.webp) agrees: its first stage is a low or high pass on
//! "rows", the second on "columns", and `ch` is the low pass then the high pass (low along the column
//! index, high along the row index), `cv` the high pass then the low pass.

use crate::wavelet::{Extension, Wavelet, WaveletError, dwt, idwt};

/// The four quarter-size matrices of one level, row-major, `half_rows x half_cols` each.
#[derive(Debug, Clone, PartialEq)]
pub struct Dwt2 {
    /// Rows of the input matrix (even).
    pub rows: usize,
    /// Columns of the input matrix (even).
    pub cols: usize,
    pub ca: Vec<f64>,
    pub ch: Vec<f64>,
    pub cv: Vec<f64>,
    pub cd: Vec<f64>,
}

impl Dwt2 {
    /// Rows of each coefficient matrix.
    pub fn half_rows(&self) -> usize {
        self.rows / 2
    }

    /// Columns of each coefficient matrix.
    pub fn half_cols(&self) -> usize {
        self.cols / 2
    }
}

/// Checks a matrix for the transform: `rows * cols` values, both sides at least 2 and even, finite.
fn check(m: &[f64], rows: usize, cols: usize) -> Result<(), WaveletError> {
    if rows < 2 || cols < 2 || m.len() != rows * cols {
        return Err(WaveletError::TooFewPoints);
    }
    if m.iter().any(|v| !v.is_finite()) {
        return Err(WaveletError::MissingValue);
    }
    if rows % 2 == 1 {
        return Err(WaveletError::OddLength(rows));
    }
    if cols % 2 == 1 {
        return Err(WaveletError::OddLength(cols));
    }
    Ok(())
}

/// One 1D periodic level applied to every column of the `rows x cols` matrix `m`: the low-pass and
/// high-pass results, each `rows / 2 x cols`.
fn columns_pass(m: &[f64], rows: usize, cols: usize, wavelet: Wavelet) -> Result<(Vec<f64>, Vec<f64>), WaveletError> {
    let half = rows / 2;
    let (mut lo, mut hi) = (vec![0.0; half * cols], vec![0.0; half * cols]);
    for j in 0..cols {
        let col: Vec<f64> = (0..rows).map(|i| m[i * cols + j]).collect();
        let (a, d) = dwt(&col, wavelet, Extension::Periodic)?;
        for i in 0..half {
            lo[i * cols + j] = a[i];
            hi[i * cols + j] = d[i];
        }
    }
    Ok((lo, hi))
}

/// One 1D periodic level applied along every row of the `rows x cols` matrix `m`: `(low, high)`, each
/// `rows x cols / 2`.
fn rows_pass(m: &[f64], rows: usize, cols: usize, wavelet: Wavelet) -> Result<(Vec<f64>, Vec<f64>), WaveletError> {
    let half = cols / 2;
    let (mut lo, mut hi) = (vec![0.0; rows * half], vec![0.0; rows * half]);
    for i in 0..rows {
        let (a, d) = dwt(&m[i * cols..(i + 1) * cols], wavelet, Extension::Periodic)?;
        lo[i * half..(i + 1) * half].copy_from_slice(&a);
        hi[i * half..(i + 1) * half].copy_from_slice(&d);
    }
    Ok((lo, hi))
}

/// One level of the 2D transform of the `rows x cols` matrix `m` (row-major), periodic extension.
/// Both sides must be even and at least 2; a missing value is refused.
pub fn dwt2(m: &[f64], rows: usize, cols: usize, wavelet: Wavelet) -> Result<Dwt2, WaveletError> {
    check(m, rows, cols)?;
    let (lo0, hi0) = columns_pass(m, rows, cols, wavelet)?;
    let (ca, cv) = rows_pass(&lo0, rows / 2, cols, wavelet)?;
    let (ch, cd) = rows_pass(&hi0, rows / 2, cols, wavelet)?;
    Ok(Dwt2 { rows, cols, ca, ch, cv, cd })
}

/// The inverse of [`dwt2`]: the `rows x cols` matrix the four quarter matrices came from. The four quarters
/// must have the same size (`half_rows x half_cols`) and no missing value.
pub fn idwt2(d: &Dwt2, wavelet: Wavelet) -> Result<Vec<f64>, WaveletError> {
    let (half_rows, half_cols) = (d.half_rows(), d.half_cols());
    if half_rows < 1 || half_cols < 1 {
        return Err(WaveletError::TooFewPoints);
    }
    let n = half_rows * half_cols;
    if [&d.ca, &d.ch, &d.cv, &d.cd].iter().any(|q| q.len() != n) {
        return Err(WaveletError::QuartersDiffer);
    }
    if [&d.ca, &d.ch, &d.cv, &d.cd].iter().any(|q| q.iter().any(|v| !v.is_finite())) {
        return Err(WaveletError::MissingValue);
    }
    // Each row of the approximation and vertical details gives one row of the low-row matrix; the
    // high-row matrix comes from the horizontal details and diagonal details.
    let (lo0, hi0) = (
        inverse_rows(&d.ca, &d.cv, half_rows, half_cols, wavelet)?,
        inverse_rows(&d.ch, &d.cd, half_rows, half_cols, wavelet)?,
    );
    inverse_columns(&lo0, &hi0, half_rows, 2 * half_cols, wavelet)
}

/// Rebuilds each row of a `(low, high)` pair of `half_rows x half_cols` matrices to `2 half_cols` values.
fn inverse_rows(
    lo: &[f64],
    hi: &[f64],
    half_rows: usize,
    half_cols: usize,
    wavelet: Wavelet,
) -> Result<Vec<f64>, WaveletError> {
    let cols = 2 * half_cols;
    let mut out = vec![0.0; half_rows * cols];
    for i in 0..half_rows {
        let row = idwt(
            &lo[i * half_cols..(i + 1) * half_cols],
            &hi[i * half_cols..(i + 1) * half_cols],
            wavelet,
            Extension::Periodic,
        )?;
        out[i * cols..(i + 1) * cols].copy_from_slice(&row[..cols]);
    }
    Ok(out)
}

/// Rebuilds each column of a `(low, high)` pair of `half_rows x cols` matrices to `2 half_rows` values.
fn inverse_columns(
    lo: &[f64],
    hi: &[f64],
    half_rows: usize,
    cols: usize,
    wavelet: Wavelet,
) -> Result<Vec<f64>, WaveletError> {
    let rows = 2 * half_rows;
    let mut out = vec![0.0; rows * cols];
    for j in 0..cols {
        let a: Vec<f64> = (0..half_rows).map(|i| lo[i * cols + j]).collect();
        let d: Vec<f64> = (0..half_rows).map(|i| hi[i * cols + j]).collect();
        let col = idwt(&a, &d, wavelet, Extension::Periodic)?;
        for i in 0..rows {
            out[i * cols + j] = col[i];
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn matrix(rows: usize, cols: usize) -> Vec<f64> {
        (0..rows * cols).map(|k| ((k * 7919) % 101) as f64 / 13.0 - 3.0).collect()
    }

    #[test]
    fn every_wavelet_reconstructs_the_matrix() {
        for w in Wavelet::all() {
            let m = matrix(8, 12);
            let d = dwt2(&m, 8, 12, w).unwrap();
            let back = idwt2(&d, w).unwrap();
            for (a, b) in m.iter().zip(&back) {
                assert!((a - b).abs() < 1e-10, "{w:?}: {a} vs {b}");
            }
        }
    }

    #[test]
    fn haar_quarters_are_the_block_sums_over_root_two() {
        // A 2 x 2 block [[1, 2], [3, 4]]: the approximation is the sum over 2 (two filter
        // gains of 1/sqrt(2)), and the details are the differences along each direction.
        let d = dwt2(&[1.0, 2.0, 3.0, 4.0], 2, 2, Wavelet::Haar).unwrap();
        assert!((d.ca[0] - 5.0).abs() < 1e-12);
        assert_eq!((d.ca.len(), d.ch.len(), d.cv.len(), d.cd.len()), (1, 1, 1, 1));
        // Top minus bottom is -2 in both columns (ch), left minus right is -1 in both rows (cv),
        // and the diagonal difference cancels (cd = 0).
        assert!((d.ch[0] + 2.0).abs() < 1e-12, "{}", d.ch[0]);
        assert!((d.cv[0] + 1.0).abs() < 1e-12, "{}", d.cv[0]);
        assert!(d.cd[0].abs() < 1e-12, "{}", d.cd[0]);
    }

    #[test]
    fn a_horizontal_stripe_only_gives_horizontal_details() {
        // Values change down the rows and are constant along each row: the column-direction
        // detail (ch) is nonzero and the row-direction detail (cv) and diagonal (cd) are zero.
        let (rows, cols) = (8, 8);
        let m: Vec<f64> = (0..rows * cols).map(|k| (k / cols) as f64 % 2.0).collect();
        let d = dwt2(&m, rows, cols, Wavelet::Haar).unwrap();
        assert!(d.ch.iter().any(|v| v.abs() > 0.5));
        assert!(d.cv.iter().all(|v| v.abs() < 1e-12));
        assert!(d.cd.iter().all(|v| v.abs() < 1e-12));
    }

    #[test]
    fn the_quarters_are_named_as_pywavelets_and_the_diagram_name_them() {
        // PyWavelets' dwt2 (haar, periodization) of f(i, j) = i, which varies down the rows only:
        // PyWavelets 1.x `dwt2(m, 'haar', mode='periodization')` with m[i, j] = i: cA = 1, 1, 1, 5, 5, 5 (the
        // block rows 0-1 and 2-3), cH = -1 everywhere, cV = cD = 0.
        let down: Vec<f64> = (0..24).map(|k| (k / 6) as f64).collect();
        let d = dwt2(&down, 4, 6, Wavelet::Haar).unwrap();
        let want_ca = [1.0, 1.0, 1.0, 5.0, 5.0, 5.0];
        assert!(d.ca.iter().zip(want_ca).all(|(v, w)| (v - w).abs() < 1e-12), "{:?}", d.ca);
        assert!(d.ch.iter().all(|v| (v + 1.0).abs() < 1e-12), "{:?}", d.ch);
        assert!(d.cv.iter().all(|v| v.abs() < 1e-12) && d.cd.iter().all(|v| v.abs() < 1e-12));
        // f(i, j) = j, which varies along the columns only: cV = -1, cH = cD = 0.
        let along: Vec<f64> = (0..24).map(|k| (k % 6) as f64).collect();
        let d = dwt2(&along, 4, 6, Wavelet::Haar).unwrap();
        assert!(d.cv.iter().all(|v| (v + 1.0).abs() < 1e-12), "{:?}", d.cv);
        assert!(d.ch.iter().all(|v| v.abs() < 1e-12) && d.cd.iter().all(|v| v.abs() < 1e-12));
    }

    #[test]
    fn reconstruction_refuses_quarters_of_other_sizes_and_missing_values() {
        let d = dwt2(&matrix(4, 6), 4, 6, Wavelet::Haar).unwrap();
        let mut short = d.clone();
        short.ch.pop();
        assert_eq!(idwt2(&short, Wavelet::Haar), Err(WaveletError::QuartersDiffer));
        let mut short_cv = d.clone();
        short_cv.cv.truncate(1);
        assert_eq!(idwt2(&short_cv, Wavelet::Haar), Err(WaveletError::QuartersDiffer));
        let mut holes = d.clone();
        holes.cd[2] = f64::NAN;
        assert_eq!(idwt2(&holes, Wavelet::Haar), Err(WaveletError::MissingValue));
    }

    #[test]
    fn odd_sides_and_missing_values_are_refused() {
        assert_eq!(dwt2(&matrix(3, 4), 3, 4, Wavelet::Haar), Err(WaveletError::OddLength(3)));
        assert_eq!(dwt2(&matrix(4, 5), 4, 5, Wavelet::Haar), Err(WaveletError::OddLength(5)));
        let mut m = matrix(4, 4);
        m[5] = f64::NAN;
        assert_eq!(dwt2(&m, 4, 4, Wavelet::Haar), Err(WaveletError::MissingValue));
        assert_eq!(dwt2(&[1.0; 6], 2, 2, Wavelet::Haar), Err(WaveletError::TooFewPoints));
    }
}
