//! XYZ gridding of scattered points by methods of Origin (`xyz_tps`, thin plate spline), written to a matrix
//! over the bounding box of the points. Origin's other random methods (`xyz_shep`, `xyz_renka`) and `xyz_sparse`
//! are not implemented; see `docs/spec/matrices.md`, section 5.

use crate::matrix::{MAX_CELLS, MatrixError, MatrixSheet};

/// The most points the thin plate spline takes (a dense system of `n + 3` equations is solved).
pub const MAX_TPS_POINTS: usize = 3000;

/// The size of the matrix Origin's thin plate spline makes when no size is given (35 x 35).
pub const TPS_DEFAULT_SIZE: usize = 35;

/// Origin's `xyz_tps`: a smoothing thin plate spline through the points, read off a `cols` x `rows` grid over the
/// bounding box of the points (0 means 35). The coordinates are first scaled to the unit square, each by its own
/// range; the spline is `f(p) = a + b.p + sum w_i U(|p - p_i|)` with `U(r) = r^2 ln r`, and its weights solve
/// `(K + lambda I) w + P c = z`, `P^T w = 0` (`K` the kernel matrix of the points, `P` the rows `1, x, y`).
/// `lambda` is half the square of the mean distance between the scaled points (measured, matrices spec 5a).
/// A point with a missing Z counts with Z = 0 (Origin's missing number is next to 0; measured). Points with a
/// missing X or Y are left out, which is not what Origin does (matrices spec).
pub fn tps_to_matrix(
    x: &[f64],
    y: &[f64],
    z: &[f64],
    cols: usize,
    rows: usize,
    name: &str,
) -> Result<MatrixSheet, MatrixError> {
    let n = x.len().min(y.len()).min(z.len());
    let pts: Vec<(f64, f64, f64)> = (0..n)
        .filter(|&i| x[i].is_finite() && y[i].is_finite())
        .map(|i| (x[i], y[i], if z[i].is_finite() { z[i] } else { 0.0 }))
        .collect();
    if pts.len() < 3 {
        return Err(MatrixError::Invalid("at least three points are needed for a thin plate spline".into()));
    }
    if pts.len() > MAX_TPS_POINTS {
        return Err(MatrixError::Invalid(format!(
            "more than {MAX_TPS_POINTS} points are too many for a thin plate spline"
        )));
    }
    let (mut x1, mut x2, mut y1, mut y2) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
    for p in &pts {
        x1 = x1.min(p.0);
        x2 = x2.max(p.0);
        y1 = y1.min(p.1);
        y2 = y2.max(p.1);
    }
    if x1 == x2 || y1 == y2 {
        return Err(MatrixError::Invalid("the points lie on a line, so they enclose no area".into()));
    }
    let (cols, rows) =
        (if cols == 0 { TPS_DEFAULT_SIZE } else { cols }, if rows == 0 { TPS_DEFAULT_SIZE } else { rows });
    if rows.checked_mul(cols).is_none_or(|c| c > MAX_CELLS) {
        return Err(MatrixError::TooLarge { rows, cols });
    }
    let unit = |p: &(f64, f64, f64)| ((p.0 - x1) / (x2 - x1), (p.1 - y1) / (y2 - y1));
    let u: Vec<(f64, f64)> = pts.iter().map(unit).collect();
    let m = u.len() + 3;
    let kernel = |a: (f64, f64), b: (f64, f64)| {
        let r2 = (a.0 - b.0).powi(2) + (a.1 - b.1).powi(2);
        if r2 > 0.0 { 0.5 * r2 * r2.ln() } else { 0.0 }
    };
    // The mean is over all ordered pairs, each point with itself included.
    let sum: f64 = u.iter().map(|a| u.iter().map(|b| (a.0 - b.0).hypot(a.1 - b.1)).sum::<f64>()).sum();
    let mean = sum / (u.len() * u.len()) as f64;
    let smoothing = 0.5 * mean * mean;
    let mut a = vec![0.0; m * m];
    let mut rhs = vec![0.0; m];
    for i in 0..u.len() {
        for j in 0..u.len() {
            a[i * m + j] = kernel(u[i], u[j]) + if i == j { smoothing } else { 0.0 };
        }
        for (k, v) in [1.0, u[i].0, u[i].1].into_iter().enumerate() {
            a[i * m + u.len() + k] = v;
            a[(u.len() + k) * m + i] = v;
        }
        rhs[i] = pts[i].2;
    }
    let w = solve(&mut a, &mut rhs, m)
        .ok_or_else(|| MatrixError::Invalid("the thin plate spline system is singular".into()))?;
    let (dx, dy) = (1.0 / (cols - 1).max(1) as f64, 1.0 / (rows - 1).max(1) as f64);
    let mut out = Vec::with_capacity(rows * cols);
    for r in 0..rows {
        for c in 0..cols {
            let p = (c as f64 * dx, r as f64 * dy);
            let mut v = w[u.len()] + w[u.len() + 1] * p.0 + w[u.len() + 2] * p.1;
            for (i, q) in u.iter().enumerate() {
                v += w[i] * kernel(p, *q);
            }
            out.push(v);
        }
    }
    MatrixSheet::from_values(name, 0, rows, cols, out, (x1, x2), (y1, y2))
}

/// Solves `a x = b` (`a` is `m` x `m`, row-major) by elimination with partial pivoting; `None` when singular.
fn solve(a: &mut [f64], b: &mut [f64], m: usize) -> Option<Vec<f64>> {
    for col in 0..m {
        let piv = (col..m).max_by(|&i, &j| a[i * m + col].abs().total_cmp(&a[j * m + col].abs()))?;
        if a[piv * m + col].abs() < 1e-300 {
            return None;
        }
        if piv != col {
            for k in 0..m {
                a.swap(piv * m + k, col * m + k);
            }
            b.swap(piv, col);
        }
        for i in col + 1..m {
            let f = a[i * m + col] / a[col * m + col];
            if f != 0.0 {
                for k in col..m {
                    a[i * m + k] -= f * a[col * m + k];
                }
                b[i] -= f * b[col];
            }
        }
    }
    let mut x = vec![0.0; m];
    for i in (0..m).rev() {
        let s: f64 = (i + 1..m).map(|k| a[i * m + k] * x[k]).sum();
        x[i] = (b[i] - s) / a[i * m + i];
    }
    Some(x)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Origin's `xyz_tps` gives the same numbers for a missing Z as for a Z of 0 (measured).
    #[test]
    fn a_missing_z_counts_as_zero() {
        let (x, y) = ([0.0, 4.0, 1.0, 3.0, 9.0], [0.0, 1.0, 5.0, 4.0, 2.0]);
        let missing = tps_to_matrix(&x, &y, &[1.0, 2.0, 3.0, 4.0, f64::NAN], 4, 3, "M").unwrap();
        let zero = tps_to_matrix(&x, &y, &[1.0, 2.0, 3.0, 4.0, 0.0], 4, 3, "M").unwrap();
        assert_eq!(missing.x_to, 9.0);
        assert_eq!(missing, zero);
    }
}
