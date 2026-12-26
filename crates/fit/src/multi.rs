//! Multiple linear regression `y = b0 + b1 x1 + ... + bp xp` by ordinary least squares
//! (Origin's `fitMR`). Definitions, all confirmed against `fitMR` (`docs/spec/fitting.md`, section 12):
//!
//! - A row with a missing value in y or any x is left out. Degrees of freedom `n - p` with `p` the
//!   free coefficients (a fixed intercept is not counted).
//! - Standard errors `sqrt(diag((X'X)^-1) * rss / dof)`, t-values and `Prob>|t|` with `dof`.
//! - Free intercept: total sum of squares about the mean of y, `n - 1` degrees of freedom. Fixed
//!   intercept (at any value): total about zero (`sum y^2`), `n` degrees of freedom, as in the straight
//!   line fit (`fitting-linear.md`).
//! - R-square `1 - rss/tss`, adjusted `1 - (rss/dof)/(tss/total_df)`, R is its square root.
//! - ANOVA: model `tss - rss` with `total_df - dof` degrees of freedom, error `rss`, `F = MS(model) /
//!   MS(error)`.

use nalgebra::{DMatrix, DVector};

use crate::dist::{f_upper_p, t_critical, t_two_sided_p};
use crate::report::{Anova, FitError, FitReport, FitStatus, Parameter, Statistics};
use crate::residuals::{EXACT, FitPoints};
use crate::rounding::{above, coefficient, mean_and_spread, rounding_ss};

#[derive(Debug, Clone, PartialEq)]
pub struct MultiOptions {
    /// Hold the intercept at this value instead of fitting it.
    pub fix_intercept: Option<f64>,
    pub confidence_level: f64,
}

impl Default for MultiOptions {
    fn default() -> Self {
        MultiOptions { fix_intercept: None, confidence_level: 0.95 }
    }
}

/// The points of a fit made by [`fit_multiple`] with their leverages, for [`crate::residuals`].
pub fn points(xs: &[Vec<f64>], opts: &MultiOptions, report: &FitReport) -> FitPoints {
    let weights: Vec<f64> = report.fitted.iter().map(|v| if v.is_finite() { 1.0 } else { f64::NAN }).collect();
    let used = report.stats.n_points.max(1) as f64;
    let mut columns: Vec<Vec<f64>> = xs
        .iter()
        .map(|x| {
            // With a free intercept the variables may be shifted: the mean is taken off to keep the digits.
            let sum: f64 = x.iter().zip(&weights).filter(|p| p.1.is_finite()).map(|p| p.0).sum();
            let mid = if opts.fix_intercept.is_none() { sum / used } else { 0.0 };
            x.iter().map(|v| v - mid).collect()
        })
        .collect();
    if opts.fix_intercept.is_none() {
        columns.push(vec![1.0; weights.len()]);
    }
    FitPoints::new(&columns, EXACT, weights)
}

/// Fits `y` on the columns `xs` (one slice per independent variable, all as long as `y`). `names`
/// names the variables (`x1`, `x2`... when shorter than `xs`).
pub fn fit_multiple(xs: &[Vec<f64>], names: &[String], y: &[f64], opts: &MultiOptions) -> Result<FitReport, FitError> {
    let p = xs.len();
    if p == 0 {
        return Err(FitError::Failed("a multiple regression needs at least one independent variable".into()));
    }
    for x in xs {
        if x.len() != y.len() {
            return Err(FitError::LengthMismatch { x: x.len(), y: y.len() });
        }
    }
    if !(opts.confidence_level > 0.0 && opts.confidence_level < 1.0) {
        return Err(FitError::Failed(format!(
            "the confidence level must be strictly between 0 and 1, not {}",
            opts.confidence_level
        )));
    }
    let n_all = y.len();
    let used: Vec<usize> = (0..n_all).filter(|&i| y[i].is_finite() && xs.iter().all(|x| x[i].is_finite())).collect();
    let n = used.len();
    let fixed = opts.fix_intercept;
    let free_intercept = fixed.is_none();
    let ncoef = p + usize::from(free_intercept);
    if n < ncoef {
        return Err(FitError::TooFewPoints { have: n, need: ncoef });
    }
    let c0 = fixed.unwrap_or(0.0);

    let yv: Vec<f64> = used.iter().map(|&i| y[i]).collect();
    let ones = vec![1.0; n];
    let (mean_y, spread_y) = mean_and_spread(&yv, &ones);
    // With an intercept the fit is about the means, or numbers far from 0 would lose the digits of their spread.
    let off = usize::from(free_intercept);
    let mean_of = |x: &Vec<f64>| mean_and_spread(&used.iter().map(|&i| x[i]).collect::<Vec<_>>(), &ones).0;
    let (base, means) = if free_intercept { (mean_y, xs.iter().map(mean_of).collect()) } else { (c0, vec![0.0; p]) };

    // Design matrix, columns scaled to unit largest entry for the solve.
    let mut a = DMatrix::<f64>::zeros(n, ncoef);
    for (r, &i) in used.iter().enumerate() {
        if free_intercept {
            a[(r, 0)] = 1.0;
        }
        for j in 0..p {
            a[(r, off + j)] = xs[j][i] - means[j];
        }
    }
    let rhs = DVector::from_iterator(n, yv.iter().map(|y| y - base));
    let scale: Vec<f64> =
        (0..ncoef).map(|j| a.column(j).iter().fold(0.0f64, |m, v| m.max(v.abs())).max(f64::MIN_POSITIVE)).collect();
    for j in 0..ncoef {
        for r in 0..n {
            a[(r, j)] /= scale[j];
        }
    }
    let qr = a.clone().qr();
    let rmat = qr.r();
    let diag_max = (0..ncoef).map(|j| rmat[(j, j)].abs()).fold(0.0, f64::max);
    // What is left of a column that depends on others is the rounding of its values.
    let rounding = |j: usize| {
        let largest = if j < off { 0.0 } else { used.iter().map(|&i| xs[j - off][i].abs()).fold(0.0, f64::max) };
        8.0 * f64::EPSILON * (n as f64).sqrt() * largest / scale[j]
    };
    if (0..ncoef).any(|j| rmat[(j, j)].abs() <= (1e-12 * diag_max).max(rounding(j))) {
        return Err(FitError::Failed(
            "the independent variables are linearly dependent (or one is constant), so the coefficients are not determined"
                .into(),
        ));
    }
    let qtb = qr.q().transpose() * &rhs;
    let singular = || FitError::Failed("the least-squares problem is singular".into());
    let mut beta_scaled = rmat.solve_upper_triangular(&qtb.rows(0, ncoef).into_owned()).ok_or_else(singular)?;
    // Once more on what the first solution leaves: exact data then leave only the rounding of the data.
    let rest = qr.q().transpose() * (&rhs - &a * &beta_scaled);
    beta_scaled += rmat.solve_upper_triangular(&rest.rows(0, ncoef).into_owned()).ok_or_else(singular)?;
    let rest = &rhs - &a * &beta_scaled;
    // Back from the scaled columns about their means to the variables: the rows of `rinv` become those of the inverse of
    // R for them, and the intercept is that at the means minus what the means contribute.
    let mut rinv = rmat.clone().try_inverse().ok_or_else(singular)?;
    let mut beta = vec![0.0; ncoef];
    for j in 0..ncoef {
        beta[j] = beta_scaled[j] / scale[j];
        rinv.row_mut(j).scale_mut(1.0 / scale[j]);
    }
    if free_intercept {
        beta[0] += base;
        for j in 0..p {
            beta[0] -= beta[off + j] * means[j];
            let part = rinv.row(off + j) * means[j];
            rinv.set_row(0, &(rinv.row(0) - part));
        }
    }
    let xtx_inv = &rinv * rinv.transpose();
    let rss = rest.norm_squared();
    // Points on the plane but for the rounding of y and of the variables have no error, and coefficients that are only
    // rounding are 0.
    let level = |r: usize| yv[r].abs() + (0..p).map(|j| (beta[off + j] * xs[j][used[r]]).abs()).sum::<f64>();
    let noise = rounding_ss(&ones, level, spread_y);
    let rss = above(rss, noise);
    if rss == 0.0 {
        for j in 0..ncoef {
            beta[j] = coefficient(beta[j], noise, xtx_inv[(j, j)]);
        }
    }
    let dof = n - ncoef;
    let mse = if dof > 0 { rss / dof as f64 } else { f64::NAN };
    let (tss, total_df) =
        if free_intercept { (spread_y, n - 1) } else { (used.iter().map(|&i| y[i] * y[i]).sum::<f64>(), n) };
    let mut warnings = Vec::new();
    if n < n_all {
        warnings.push(format!("{} row(s) with a missing value were left out", n_all - n));
    }
    // A model sum of squares that comes out negative by rounding alone (a y unrelated to every x) is 0, and with it
    // R-square and F (as in the straight line, `linear.rs`).
    let level = rss > tss && rss - tss <= 1e-12 * tss;
    let model_ss = if level { 0.0 } else { tss - rss };
    let r2 = if tss > 0.0 && tss.is_finite() { if level { 0.0 } else { 1.0 - rss / tss } } else { f64::NAN };
    let adj = if dof > 0 && total_df > 0 && tss > 0.0 { 1.0 - mse / (tss / total_df as f64) } else { f64::NAN };
    if !r2.is_finite() {
        warnings.push("y does not vary, so R-square is undefined".into());
    }
    if dof == 0 {
        warnings.push("there are no degrees of freedom left; standard errors and probabilities are not defined".into());
    }
    let tcrit = if dof > 0 { t_critical(opts.confidence_level, dof) } else { f64::NAN };

    let var_name = |j: usize| names.get(j).cloned().filter(|s| !s.is_empty()).unwrap_or_else(|| format!("x{}", j + 1));
    let mut params = Vec::with_capacity(ncoef + usize::from(!free_intercept));
    let mut cov = vec![0.0; (p + 1) * (p + 1)];
    let mut cov_at = |row: usize, col: usize, v: f64| cov[row * (p + 1) + col] = v;
    // The report always lists the intercept first, then the variables.
    let mut push = |name: String, value: f64, k: Option<usize>| {
        let (se, t, prob, lcl, ucl, fixed_flag) = match k {
            Some(k) if dof > 0 => {
                let se = (xtx_inv[(k, k)] * mse).sqrt();
                let t = value / se;
                (se, t, t_two_sided_p(t, dof), value - tcrit * se, value + tcrit * se, false)
            }
            Some(_) => (f64::NAN, f64::NAN, f64::NAN, f64::NAN, f64::NAN, false),
            None => (0.0, f64::NAN, f64::NAN, f64::NAN, f64::NAN, true),
        };
        params.push(Parameter {
            name,
            value,
            std_error: se,
            fixed: fixed_flag,
            t_value: t,
            prob_t: prob,
            lcl,
            ucl,
            dependency: f64::NAN,
        });
    };
    match fixed {
        Some(c) => push("Intercept".into(), c, None),
        None => push("Intercept".into(), beta[0], Some(0)),
    }
    for j in 0..p {
        push(var_name(j), beta[off + j], Some(off + j));
    }
    if dof > 0 {
        // Covariance in report order (intercept row and column are zero when fixed).
        let idx: Vec<Option<usize>> =
            std::iter::once(if free_intercept { Some(0) } else { None }).chain((0..p).map(|j| Some(off + j))).collect();
        for (ri, rk) in idx.iter().enumerate() {
            for (ci, ck) in idx.iter().enumerate() {
                if let (Some(a), Some(b)) = (*rk, *ck) {
                    cov_at(ri, ci, xtx_inv[(a, b)] * mse);
                }
            }
        }
    }

    let model_df = total_df - dof;
    let anova = if dof > 0 && model_df > 0 {
        let model_ms = model_ss / model_df as f64;
        let f = model_ms / mse;
        Some(Anova {
            model_df,
            model_ss,
            model_ms,
            error_df: dof,
            error_ss: rss,
            error_ms: mse,
            total_df,
            total_ss: tss,
            uncorrected_total_ss: f64::NAN,
            f_value: f,
            prob_f: f_upper_p(f, model_df, dof),
        })
    } else {
        None
    };

    let mut fitted = vec![f64::NAN; n_all];
    let mut residuals = vec![f64::NAN; n_all];
    for (r, &i) in used.iter().enumerate() {
        fitted[i] = y[i] - rest[r];
        residuals[i] = rest[r];
    }
    let equation = (0..p).fold("y = Intercept".to_string(), |s, j| format!("{s} + b{}*{}", j + 1, var_name(j)));
    Ok(FitReport {
        model: "Multiple Linear Regression".into(),
        equation,
        params,
        stats: Statistics {
            n_points: n,
            dof,
            rss,
            reduced_chi_sqr: mse,
            r_squared: r2,
            adj_r_squared: adj,
            pearson_r: if r2 >= 0.0 { Some(r2.sqrt()) } else { None },
            iterations: None,
        },
        anova,
        covariance: cov,
        confidence_level: opts.confidence_level,
        fitted,
        residuals,
        status: FitStatus::Exact,
        warnings,
        damping: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_plane_is_recovered() {
        let x1: Vec<f64> = (0..10).map(|i| i as f64).collect();
        let x2: Vec<f64> = (0..10).map(|i| ((i * 7) % 5) as f64).collect();
        let y: Vec<f64> = x1.iter().zip(&x2).map(|(a, b)| 1.0 + 2.0 * a - 3.0 * b).collect();
        let r = fit_multiple(&[x1, x2], &[], &y, &MultiOptions::default()).unwrap();
        assert!((r.params[0].value - 1.0).abs() < 1e-10);
        assert!((r.params[1].value - 2.0).abs() < 1e-10);
        assert!((r.params[2].value + 3.0).abs() < 1e-10);
        assert_eq!(r.params[2].name, "x2");
    }

    #[test]
    fn dependent_columns_are_refused() {
        let x1: Vec<f64> = (0..10).map(|i| i as f64).collect();
        let x2: Vec<f64> = x1.iter().map(|v| 2.0 * v).collect();
        let y: Vec<f64> = x1.iter().map(|v| v * v).collect();
        assert!(fit_multiple(&[x1, x2], &[], &y, &MultiOptions::default()).is_err());
    }
}
