//! Robust fitting with outlier removal (T535): the ROUT method of Motulsky and Brown (BMC Bioinformatics 7:123,
//! 2006), as in GraphPad Prism; the gaps doc's "robust-regression outliers" of Origin 2027's assay tools. Argos's
//! own implementation; nothing here is measured in Origin.
//!
//! 1. **Robust fit:** minimize `sum ln(1 + (r / s)^2)` (a Cauchy, or Lorentzian, merit function) with `s` the
//!    robust standard deviation of the residuals (RSDR) of the current fit. It is solved by iteratively reweighted
//!    least squares: each round is a weighted least-squares fit with the weights `1 / (1 + (r / s)^2)` of the last
//!    round's residuals, `s` recomputed from them, starting from the ordinary least-squares fit, until the parameters
//!    change by less than `1e-9` relative (at most 200 rounds).
//! 2. **RSDR:** the 68.27th percentile of the absolute residuals (linear interpolation between order statistics, as
//!    numpy's default) times `N / (N - K)`, `K` the fitted parameters.
//! 3. **Outliers:** each point's two-sided P value of `t = |r| / RSDR` with `N - K` degrees of freedom; the false
//!    discovery rate procedure of Benjamini and Hochberg at `Q` (Motulsky and Brown's `alpha_i = Q (N - (i - 1)) / N`
//!    from the smallest residual up): with the P values in increasing order, the points up to the largest rank `j`
//!    with `P_(j) < Q j / N` are outliers.
//! 4. **Final fit:** the ordinary least-squares fit of the points that are not outliers.

use crate::nlsf::{FitFunction, FitOptions, fit};
use crate::report::{FitError, FitReport, Weighting};
use statrs::distribution::{ContinuousCDF, StudentsT};

/// What the robust step found.
#[derive(Debug, Clone, PartialEq)]
pub struct RoutInfo {
    /// Indices (into the given points) of the outliers, in increasing order.
    pub outliers: Vec<usize>,
    /// The robust fit's parameter values (in the function's parameter order).
    pub robust_params: Vec<f64>,
    /// The robust standard deviation of the residuals of the robust fit.
    pub rsdr: f64,
    /// Reweighting rounds used.
    pub rounds: usize,
}

/// The 68.27th percentile of `|r|` (finite values), linearly interpolated, times `n / (n - k)`.
pub fn rsdr(residuals: &[f64], k: usize) -> f64 {
    let mut a: Vec<f64> = residuals.iter().filter(|v| v.is_finite()).map(|v| v.abs()).collect();
    let n = a.len();
    if n <= k || n == 0 {
        return f64::NAN;
    }
    a.sort_by(f64::total_cmp);
    let pos = 0.6827 * (n - 1) as f64;
    let (lo, frac) = (pos.floor() as usize, pos.fract());
    let p = if lo + 1 < n { a[lo] + frac * (a[lo + 1] - a[lo]) } else { a[lo] };
    p * n as f64 / (n - k) as f64
}

/// The outliers among the residuals at the false discovery rate `q` (see the module notes): indices into `residuals`.
pub fn outliers(residuals: &[f64], scale: f64, k: usize, q: f64) -> Vec<usize> {
    let idx: Vec<usize> = (0..residuals.len()).filter(|&i| residuals[i].is_finite()).collect();
    let n = idx.len();
    if n <= k || scale.is_nan() || scale <= 0.0 {
        return Vec::new();
    }
    let Ok(t) = StudentsT::new(0.0, 1.0, (n - k) as f64) else { return Vec::new() };
    let mut p: Vec<(f64, usize)> = idx.iter().map(|&i| (2.0 * t.sf(residuals[i].abs() / scale), i)).collect();
    p.sort_by(|a, b| a.0.total_cmp(&b.0));
    let last = (0..n).rev().find(|&j| p[j].0 < q * (j + 1) as f64 / n as f64);
    let mut out: Vec<usize> = last.map_or_else(Vec::new, |j| p[..=j].iter().map(|v| v.1).collect());
    out.sort_unstable();
    out
}

/// The function with its free parameters starting at `values` and no initial-guess routine.
fn started(func: &FitFunction, values: &[f64]) -> FitFunction {
    let mut f = func.clone();
    f.init = None;
    for (p, v) in f.params.iter_mut().zip(values) {
        p.initial = *v;
    }
    f
}

/// ROUT (see the module notes) with the false discovery rate `q` (Prism's default is 0.01): the final least-squares
/// report of the points that are not outliers (left out of the fit and its statistics; the report's fitted values and
/// residuals keep the order of `x`, the outliers' from the final curve), and what the robust step found. Unweighted
/// fits only.
pub fn rout(
    func: &FitFunction,
    x: &[f64],
    y: &[f64],
    opts: &FitOptions,
    q: f64,
) -> Result<(FitReport, RoutInfo), FitError> {
    if !(q > 0.0 && q < 1.0) {
        return Err(FitError::Failed(format!("the ROUT Q must lie between 0 and 1 (got {q})")));
    }
    if opts.weighting != Weighting::None {
        return Err(FitError::Failed("ROUT works on unweighted fits only".into()));
    }
    let k = func.params.iter().filter(|p| !p.fixed).count();
    let first = fit(func, x, y, opts)?;
    let mut values: Vec<f64> = first.params.iter().map(|p| p.value).collect();
    let mut resid = first.residuals.clone();
    let mut rounds = 0;
    // Points on the curve but for rounding do not scatter by less than that, or the largest rounding would be an outlier.
    let rounding = 2.0 * f64::EPSILON * y.iter().filter(|v| v.is_finite()).fold(0.0, |m, v| v.abs().max(m));
    let scale = |resid: &[f64]| {
        let s = rsdr(resid, k);
        if s < rounding { rounding } else { s }
    };
    for _ in 0..200 {
        rounds += 1;
        let s = scale(&resid);
        if s.is_nan() || s <= 0.0 {
            break;
        }
        let w: Vec<f64> =
            resid.iter().map(|r| if r.is_finite() { 1.0 / (1.0 + (r / s).powi(2)) } else { 0.0 }).collect();
        let o = FitOptions { weighting: Weighting::Direct(w), ..opts.clone() };
        let next = fit(&started(func, &values), x, y, &o)?;
        let new: Vec<f64> = next.params.iter().map(|p| p.value).collect();
        let change = new.iter().zip(&values).map(|(a, b)| (a - b).abs() / b.abs().max(1e-12)).fold(0.0, f64::max);
        values = new;
        resid = func.values(&values, x, &[]).iter().zip(y).map(|(f, yi)| yi - f).collect();
        if change < 1e-9 {
            break;
        }
    }
    let s = scale(&resid);
    let out = outliers(&resid, s, k, q);
    let y_kept: Vec<f64> = y.iter().enumerate().map(|(i, v)| if out.contains(&i) { f64::NAN } else { *v }).collect();
    let mut report = fit(&started(func, &values), x, &y_kept, opts)?;
    // The outliers keep their fitted value and residual from the final curve (their distance from it), though the
    // fit and its statistics leave them out.
    let finals: Vec<f64> = report.params.iter().map(|p| p.value).collect();
    for &i in &out {
        if let (Some(f), Some(r)) = (report.fitted.get_mut(i), report.residuals.get_mut(i)) {
            *f = func.eval(&finals, x[i]);
            *r = y[i] - *f;
        }
    }
    report.warnings.push(if out.is_empty() {
        format!("ROUT (Q = {} %): no outliers", 100.0 * q)
    } else {
        format!(
            "ROUT (Q = {} %): {} outlier(s) left out of the fit: point(s) {}",
            100.0 * q,
            out.len(),
            out.iter().map(|i| (i + 1).to_string()).collect::<Vec<_>>().join(", ")
        )
    });
    Ok((report, RoutInfo { outliers: out, robust_params: values, rsdr: s, rounds }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rsdr_is_the_68th_percentile_scaled() {
        // |r| = 1..10: the 68.27th percentile at 0.6827 * 9 = 6.1443 -> 7.1443; times 10 / 8.
        let r: Vec<f64> = (1..=10).map(|i| if i % 2 == 0 { f64::from(i) } else { -f64::from(i) }).collect();
        assert!((rsdr(&r, 2) - 7.1443 * 10.0 / 8.0).abs() < 1e-12);
    }

    #[test]
    fn one_planted_outlier_is_found_and_left_out() {
        let func = FitFunction::from_formula("line", "a + b*x", &["a", "b"]).unwrap();
        let x: Vec<f64> = (0..20).map(f64::from).collect();
        let mut y: Vec<f64> = x.iter().map(|v| 1.0 + 2.0 * v + 0.1 * (v * 1.7).sin()).collect();
        y[7] += 15.0;
        let (report, info) = rout(&func, &x, &y, &FitOptions::default(), 0.01).unwrap();
        assert_eq!(info.outliers, [7]);
        assert!((report.params[1].value - 2.0).abs() < 0.01, "{}", report.params[1].value);
        // The outlier keeps its residual from the final curve: about the 15 it was pushed by.
        assert!((report.residuals[7] - 15.0).abs() < 0.5, "{}", report.residuals[7]);
        assert_eq!(report.stats.n_points, 19);
        assert!(report.warnings.iter().any(|w| w.contains("point(s) 8")), "{:?}", report.warnings);
        // Clean data: no outliers.
        let clean: Vec<f64> = x.iter().map(|v| 1.0 + 2.0 * v + 0.1 * (v * 1.7).sin()).collect();
        let (_, info) = rout(&func, &x, &clean, &FitOptions::default(), 0.01).unwrap();
        assert!(info.outliers.is_empty());
        assert!(rout(&func, &x, &y, &FitOptions::default(), 1.5).is_err());
    }
}
