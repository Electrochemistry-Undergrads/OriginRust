//! Small shared helpers.

/// How many threads a long calculation is divided over.
pub(crate) fn threads() -> usize {
    // Asked once: on Linux the answer is read from files, which takes longer than many a calculation.
    static THREADS: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *THREADS.get_or_init(|| std::thread::available_parallelism().map_or(1, |n| n.get()).clamp(1, 8))
}

/// `f` of every number below `n`, in order; computed on several threads when there are at least `fewest` for each.
pub(crate) fn on_threads<T: Send>(n: usize, fewest: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let parts = (n / fewest.max(1)).clamp(1, threads());
    if parts == 1 {
        return (0..n).map(f).collect();
    }
    let (f, share) = (&f, n.div_ceil(parts));
    std::thread::scope(|scope| {
        let run = |k: usize| (k * share..((k + 1) * share).min(n)).map(f).collect::<Vec<T>>();
        let others: Vec<_> = (1..parts).map(|k| scope.spawn(move || run(k))).collect();
        let mut all = run(0);
        for other in others {
            all.extend(other.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)));
        }
        all
    })
}

/// Mean of `v` (NaN when empty). Equal values give exactly that value: the rounding of their sum would leave them a
/// spread near 1e-17 instead of 0, and every quotient by it would be noise.
pub(crate) fn mean(v: &[f64]) -> f64 {
    match v.first() {
        Some(first) if v.iter().all(|x| x == first) => *first,
        _ => v.iter().sum::<f64>() / v.len() as f64,
    }
}

/// `v` minus its mean. The mean of the differences is taken off as well, so the result carries the rounding of the
/// spread of `v` and not of its level: values near 1e6 have a mean with an error near 1e-10.
pub(crate) fn centred(v: &[f64]) -> Vec<f64> {
    let about = |v: &[f64]| -> Vec<f64> {
        let m = mean(v);
        v.iter().map(|x| x - m).collect()
    };
    about(&about(v))
}

/// The largest sum of squares that rounding alone leaves where the exact one is 0, for sums over the numbers `y` that are
/// computed from `about`, the same numbers about a mean. The numbers themselves are rounded to about `EPSILON` times their
/// level; the arithmetic after the mean is taken off adds a few `EPSILON` times the spread.
pub(crate) fn rounding_ss(y: &[f64], about: &[f64]) -> f64 {
    let spread: f64 = about.iter().map(|v| v * v).sum();
    rounding_at(y.len(), largest(y), spread)
}

/// [`rounding_ss`] of `n` numbers rounded at `level`: that of the numbers they were computed from, when a difference or
/// a quotient is smaller than those.
pub(crate) fn rounding_at(n: usize, level: f64, spread: f64) -> f64 {
    n as f64 * (2.0 * f64::EPSILON * level).powi(2) + (64.0 * f64::EPSILON).powi(2) * spread
}

/// The largest absolute value.
pub(crate) fn largest(v: &[f64]) -> f64 {
    v.iter().fold(0.0_f64, |m, x| m.max(x.abs()))
}

/// Whether numbers rounded at `level` are equal but for that rounding; false when one is missing or infinite.
pub(crate) fn flat_at(v: &[f64], level: f64) -> bool {
    let about = centred(v);
    if about.iter().any(|x| !x.is_finite()) {
        return false;
    }
    let size = largest(&about);
    // Over their size, so that neither 1e200 nor 1e-200 leaves the range of the squares.
    let ss: f64 = about.iter().map(|x| (x / size).powi(2)).sum();
    size == 0.0 || ss <= rounding_at(v.len(), level / size, ss)
}

/// Whether the numbers are equal up to rounding.
pub(crate) fn flat(v: &[f64]) -> bool {
    flat_at(v, largest(v))
}

/// Sum of squares about the mean of numbers rounded at `level`; 0 where it is rounding.
pub(crate) fn spread_at(v: &[f64], level: f64) -> f64 {
    if flat_at(v, level) { 0.0 } else { centred(v).iter().map(|x| x * x).sum() }
}

/// Sum of squares about the mean; 0 for numbers that are equal up to rounding.
pub(crate) fn spread(v: &[f64]) -> f64 {
    spread_at(v, largest(v))
}

/// The columns of the rows `x` about their means and over their largest distance from it, with those means and sizes. A
/// model with a constant (or one that a shift of a covariate cannot change) is solved on these: exponentials and normal
/// equations of a covariate far from 0, a calendar year for one, lose their digits. The size of a constant column is 0
/// and its values stay 0.
pub(crate) fn standard_columns(x: &[Vec<f64>]) -> (Vec<Vec<f64>>, Vec<f64>, Vec<f64>) {
    let p = x.first().map_or(0, Vec::len);
    let (means, sizes): (Vec<f64>, Vec<f64>) = (0..p)
        .map(|j| {
            let column: Vec<f64> = x.iter().map(|r| r[j]).collect();
            let m = mean(&column);
            (m, if flat(&column) { 0.0 } else { column.iter().map(|v| (v - m).abs()).fold(0.0, f64::max) })
        })
        .unzip();
    let z = x
        .iter()
        .map(|r| (0..p).map(|j| if sizes[j] > 0.0 { (r[j] - means[j]) / sizes[j] } else { 0.0 }).collect())
        .collect();
    (z, means, sizes)
}

/// Least-squares polynomial fit of degree `deg` to `(xs, ys)`, returning the coefficients
/// `c[0] + c[1] u + c[2] u^2 + ...` in the variable `u = (x - x0) / scale`, together with `scale`.
/// Returns `None` when the system is singular.
pub(crate) fn polyfit_centered(xs: &[f64], ys: &[f64], x0: f64, deg: usize) -> Option<(Vec<f64>, f64)> {
    let scale = xs.iter().map(|v| (v - x0).abs()).fold(0.0_f64, f64::max);
    let scale = if scale > 0.0 { scale } else { 1.0 };
    let m = deg + 1;
    // normal equations on the scaled variable
    let mut a = vec![vec![0.0; m + 1]; m];
    for (xv, yv) in xs.iter().zip(ys) {
        let u = (xv - x0) / scale;
        let mut pw = vec![1.0; 2 * m];
        for k in 1..2 * m {
            pw[k] = pw[k - 1] * u;
        }
        for r in 0..m {
            for c in 0..m {
                a[r][c] += pw[r + c];
            }
            a[r][m] += pw[r] * yv;
        }
    }
    // Gaussian elimination with partial pivoting
    for col in 0..m {
        let mut piv = col;
        for r in col + 1..m {
            if a[r][col].abs() > a[piv][col].abs() {
                piv = r;
            }
        }
        if a[piv][col].abs() < 1e-300 {
            return None;
        }
        a.swap(col, piv);
        for r in col + 1..m {
            let f = a[r][col] / a[col][col];
            let pivot_row = a[col].clone();
            for (dst, src) in a[r].iter_mut().zip(&pivot_row).skip(col) {
                *dst -= f * src;
            }
        }
    }
    let mut sol = vec![0.0; m];
    for r in (0..m).rev() {
        let mut s = a[r][m];
        for c in r + 1..m {
            s -= a[r][c] * sol[c];
        }
        sol[r] = s / a[r][r];
    }
    Some((sol, scale))
}

/// Compresses the entries where `keep` is true; returns the kept indices.
pub(crate) fn valid_indices(n: usize, keep: impl Fn(usize) -> bool) -> Vec<usize> {
    (0..n).filter(|&i| keep(i)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn results_of_several_threads_are_in_order() {
        for n in [0, 1, 7, 100, 1001] {
            for fewest in [0, 1, 40, usize::MAX] {
                assert_eq!(
                    on_threads(n, fewest, |i| i * i),
                    (0..n).map(|i| i * i).collect::<Vec<_>>(),
                    "{n}, {fewest}"
                );
            }
        }
    }
}
