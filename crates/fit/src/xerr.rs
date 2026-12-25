//! Straight-line fit with errors in x and y (Analysis > Fitting > Linear Fit with X Error).
//!
//! The line minimises `S = sum (y_i - a - b x_i)^2 / (sy_i^2 + b^2 sx_i^2)`, which is the
//! orthogonal-distance (errors-in-variables) fit with weights `1/sx^2` and `1/sy^2`. The solution is
//! found with York's iteration (York 1966, in the form of York et al. 2004 without correlated
//! errors); the standard errors are York's `sb = 1/sqrt(sum W u^2)`, `sa = sqrt(1/sum W + xbar^2
//! sb^2)`, multiplied by `sqrt(S / (n - 2))` when that is above 1.
//!
//! As measured in Origin's York routine (`docs/spec/fitting.md`, section 12; case suite `linxerr`):
//! the variances behind the standard errors are multiplied by the reduced chi-square only when it
//! is above 1, the covariance matrix always is, and the correlation coefficient reported is the
//! plain (unweighted) one of x and y.

use crate::dist::{f_upper_p, t_critical, t_two_sided_p};
use crate::report::{Anova, FitError, FitReport, FitStatus, Parameter, Statistics};
use crate::rounding::{above, coefficient, mean_and_spread, rounding_ss};

#[derive(Debug, Clone, PartialEq)]
pub struct XErrOptions {
    pub confidence_level: f64,
    /// Multiply the variances of the standard errors and limits by the reduced chi-square:
    /// `Some(true)` always, `Some(false)` never. `None` (default) does what Origin does: only
    /// when the reduced chi-square is above 1.
    pub scale_errors: Option<bool>,
}

impl Default for XErrOptions {
    fn default() -> Self {
        XErrOptions { confidence_level: 0.95, scale_errors: None }
    }
}

/// Fits `y = Intercept + Slope * x` to points with the standard errors `sx` of x and `sy` of y. A
/// point with a missing x, y or error is left out.
pub fn fit_linear_xerr(
    x: &[f64],
    y: &[f64],
    sx: &[f64],
    sy: &[f64],
    opts: &XErrOptions,
) -> Result<FitReport, FitError> {
    let n_all = x.len();
    if y.len() != n_all || sx.len() != n_all || sy.len() != n_all {
        return Err(FitError::LengthMismatch { x: n_all, y: y.len().min(sx.len()).min(sy.len()) });
    }
    if !(opts.confidence_level > 0.0 && opts.confidence_level < 1.0) {
        return Err(FitError::Failed(format!(
            "the confidence level must be strictly between 0 and 1, not {}",
            opts.confidence_level
        )));
    }
    let used: Vec<usize> = (0..n_all)
        .filter(|&i| x[i].is_finite() && y[i].is_finite() && sx[i].is_finite() && sy[i].is_finite())
        .collect();
    let n = used.len();
    if n < 2 {
        return Err(FitError::TooFewPoints { have: n, need: 2 });
    }
    if used.iter().any(|&i| sx[i] < 0.0 || sy[i] < 0.0) {
        return Err(FitError::Failed("errors must not be negative".into()));
    }
    if used.iter().any(|&i| sx[i] == 0.0 && sy[i] == 0.0) {
        return Err(FitError::Failed("a point with an error of zero in both x and y cannot be weighted".into()));
    }
    let px: Vec<f64> = used.iter().map(|&i| x[i]).collect();
    let py: Vec<f64> = used.iter().map(|&i| y[i]).collect();
    let psx: Vec<f64> = used.iter().map(|&i| sx[i]).collect();
    let psy: Vec<f64> = used.iter().map(|&i| sy[i]).collect();

    let mx = px.iter().sum::<f64>() / n as f64;
    if px.iter().map(|v| (v - mx).powi(2)).sum::<f64>() == 0.0 {
        return Err(FitError::Failed("all x values are equal, so the slope is not determined".into()));
    }
    let b = york_slope(&px, &py, &psx, &psy).ok_or_else(|| {
        FitError::Failed(format!(
            "the iteration for the slope did not converge in {MAX_STEPS} steps, so there is no line to report \
             (Origin refuses this fit too); check the errors, or subtract a constant from x when its values are \
             large compared with their spread"
        ))
    })?;
    let (mut w, mut beta) = (vec![0.0; n], vec![0.0; n]);
    // Final weights and sums at the converged slope.
    for i in 0..n {
        w[i] = 1.0 / (psy[i] * psy[i] + b * b * psx[i] * psx[i]);
    }
    let sw: f64 = w.iter().sum();
    let xbar = (0..n).map(|i| w[i] * px[i]).sum::<f64>() / sw;
    let ybar = (0..n).map(|i| w[i] * py[i]).sum::<f64>() / sw;
    for i in 0..n {
        let (u, v) = (px[i] - xbar, py[i] - ybar);
        beta[i] = w[i] * (u * psy[i] * psy[i] + b * v * psx[i] * psx[i]);
    }
    let a = ybar - b * xbar;
    // Once more on what this leaves: exact data then leave only the rounding of the data.
    let a = a + (0..n).map(|i| w[i] * (py[i] - a - b * px[i])).sum::<f64>() / sw;
    let xadj: Vec<f64> = (0..n).map(|i| xbar + beta[i]).collect();
    let xadj_bar = (0..n).map(|i| w[i] * xadj[i]).sum::<f64>() / sw;
    let su: f64 = (0..n).map(|i| w[i] * (xadj[i] - xadj_bar).powi(2)).sum();
    let var_b = 1.0 / su;
    let var_a = 1.0 / sw + xadj_bar * xadj_bar * var_b;
    let cov_ab = -xadj_bar * var_b;

    let s: f64 = (0..n).map(|i| w[i] * (py[i] - a - b * px[i]).powi(2)).sum();
    let (_, tss) = mean_and_spread(&py, &w);
    // Points on the line but for the rounding of x and y have no error, and coefficients that are only rounding are 0.
    let noise = rounding_ss(&w, |i| py[i].abs() + (b * px[i]).abs(), tss);
    let s = above(s, noise);
    let (a, b) = if s == 0.0 { (coefficient(a, noise, var_a), coefficient(b, noise, var_b)) } else { (a, b) };
    let dof = n - 2;
    let reduced = if dof > 0 { s / dof as f64 } else { f64::NAN };
    let scale = match opts.scale_errors {
        _ if dof == 0 => 1.0,
        Some(true) => reduced,
        Some(false) => 1.0,
        None => reduced.max(1.0),
    };
    let (se_a, se_b) = ((var_a * scale).sqrt(), (var_b * scale).sqrt());
    let r2 = if tss > 0.0 { 1.0 - s / tss } else { f64::NAN };
    let adj = if dof > 0 && tss > 0.0 { 1.0 - reduced / (tss / (n - 1) as f64) } else { f64::NAN };
    let tcrit = if dof > 0 { t_critical(opts.confidence_level, dof) } else { f64::NAN };
    let param = |name: &str, value: f64, se: f64| -> Parameter {
        let t = value / se;
        Parameter {
            name: name.into(),
            value,
            std_error: se,
            fixed: false,
            t_value: t,
            prob_t: if dof > 0 { t_two_sided_p(t, dof) } else { f64::NAN },
            lcl: value - tcrit * se,
            ucl: value + tcrit * se,
            dependency: f64::NAN,
        }
    };
    let mut warnings = Vec::new();
    if n < n_all {
        warnings.push(format!("{} point(s) with a missing value were left out", n_all - n));
    }
    if dof == 0 {
        warnings.push(
            "there are no degrees of freedom left: the standard errors are those of the given errors alone, and \
             probabilities and confidence limits are not defined"
                .into(),
        );
    }
    let anova = (dof > 0).then(|| {
        let model_ss = (tss - s).max(0.0);
        let f = model_ss / (s / dof as f64);
        Anova {
            model_df: 1,
            model_ss,
            model_ms: model_ss,
            error_df: dof,
            error_ss: s,
            error_ms: reduced,
            total_df: n - 1,
            total_ss: tss,
            uncorrected_total_ss: f64::NAN,
            f_value: f,
            prob_f: f_upper_p(f, 1, dof),
        }
    });
    let mut fitted = vec![f64::NAN; n_all];
    let mut residuals = vec![f64::NAN; n_all];
    for &i in &used {
        fitted[i] = a + b * x[i];
        residuals[i] = y[i] - fitted[i];
    }
    Ok(FitReport {
        model: "Linear with X Error".into(),
        equation: "y = Intercept + Slope*x".into(),
        params: vec![param("Intercept", a, se_a), param("Slope", b, se_b)],
        stats: Statistics {
            n_points: n,
            dof,
            rss: s,
            reduced_chi_sqr: reduced,
            r_squared: r2,
            adj_r_squared: adj,
            pearson_r: pearson(&px, &py),
            iterations: None,
        },
        anova,
        // Origin always scales the covariance matrix, also when it does not scale the errors.
        covariance: {
            let s2 = if dof > 0 { reduced } else { 1.0 };
            vec![var_a * s2, cov_ab * s2, cov_ab * s2, var_b * s2]
        },
        confidence_level: opts.confidence_level,
        fitted,
        residuals,
        status: FitStatus::Exact,
        warnings,
        damping: None,
    })
}

/// Iteration limit of Origin's York routine.
const MAX_STEPS: usize = 500;
/// The iteration stops when `|b' - b| / (|b'| + |b|)` is below this.
const STEP_TOL: f64 = 1e-15;
/// The correlation-like constant in the slope Origin's York routine starts from.
const START_C: f64 = -0.5396;

/// The slope the iteration starts from. With `wx = 1/sx^2`, `wy = 1/sy^2`,
/// `lambda = sum wy^2 / sum wx^2` and `k = -0.5396 sqrt(lambda)`, it is the root
/// `(d1 + sqrt(d1^2 - 4 d2 d3)) / (2 d2)` with `d1 = Syy - lambda Sxx`, `d2 = Sxy - k Sxx` and
/// `d3 = k Syy - lambda Sxy` (the `S` are the unweighted sums of squares about the means). It matters:
/// the sum of squares can have several minima, and the start decides which one is found. It is
/// NaN when the square root does not exist, and the fit then fails, as Origin's does.
///
/// Origin refuses an error of zero; Argos accepts one (in x or in y), where the formula has no
/// value, and starts from the least-squares slope of y on x.
fn start_slope(x: &[f64], y: &[f64], sx: &[f64], sy: &[f64]) -> f64 {
    let n = x.len() as f64;
    let (mx, my) = (x.iter().sum::<f64>() / n, y.iter().sum::<f64>() / n);
    let (mut xx, mut yy, mut xy) = (0.0, 0.0, 0.0);
    for (&a, &c) in x.iter().zip(y) {
        let (u, v) = (a - mx, c - my);
        xx += u * u;
        yy += v * v;
        xy += u * v;
    }
    if sx.iter().chain(sy).any(|&e| e == 0.0) {
        return xy / xx;
    }
    let squares = |s: &[f64]| s.iter().map(|e| 1.0 / (e * e)).fold(0.0, |sum, w| sum + w * w);
    let lambda = (squares(sy) / (n - 1.0)) / (squares(sx) / (n - 1.0));
    let k = lambda.sqrt() * START_C;
    let (d1, d2, d3) = (yy - xx * lambda, xy - xx * k, yy * k - xy * lambda);
    ((d1 * d1 - d2 * 4.0 * d3).sqrt() + d1) * 0.5 / d2
}

/// York's iteration for the slope as Origin's routine runs it, or `None` when it has not stopped
/// after 500 steps. The order of the arithmetic is Origin's on purpose: the stopping test is at the
/// level of rounding, so another order would refuse other data.
fn york_slope(x: &[f64], y: &[f64], sx: &[f64], sy: &[f64]) -> Option<f64> {
    let n = x.len();
    let wx: Vec<f64> = sx.iter().map(|e| 1.0 / (e * e)).collect();
    let wy: Vec<f64> = sy.iter().map(|e| 1.0 / (e * e)).collect();
    let mut b = start_slope(x, y, sx, sy);
    let mut w = vec![0.0; n];
    for _ in 0..MAX_STEPS {
        for i in 0..n {
            w[i] = if sx[i] == 0.0 || sy[i] == 0.0 {
                1.0 / (sy[i] * sy[i] + b * b * sx[i] * sx[i])
            } else {
                (wx[i] * wy[i]) / (wy[i] * (b * b) + wx[i])
            };
        }
        let (mut xs, mut ys, mut sw) = (0.0, 0.0, 0.0);
        for i in 0..n {
            xs += x[i] * w[i];
            ys += y[i] * w[i];
            sw += w[i];
        }
        let (xbar, ybar) = (xs / sw, ys / sw);
        let (mut num, mut den) = (0.0, 0.0);
        for i in 0..n {
            let (u, v) = (x[i] - xbar, y[i] - ybar);
            let wb = w[i] * (((v * b) / wx[i] + u / wy[i]) * w[i]);
            num += v * wb;
            den += wb * u;
        }
        let next = num / den;
        let done =
            if next == 0.0 || b == 0.0 { next == b } else { ((next - b) / (next.abs() + b.abs())).abs() < STEP_TOL };
        b = next;
        if done {
            return Some(b);
        }
    }
    None
}

fn pearson(x: &[f64], y: &[f64]) -> Option<f64> {
    let n = x.len() as f64;
    let (mx, my) = (x.iter().sum::<f64>() / n, y.iter().sum::<f64>() / n);
    let (mut xx, mut xy, mut yy) = (0.0, 0.0, 0.0);
    for (&a, &b) in x.iter().zip(y) {
        xx += (a - mx) * (a - mx);
        xy += (a - mx) * (b - my);
        yy += (b - my) * (b - my);
    }
    let r = xy / (xx * yy).sqrt();
    r.is_finite().then_some(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::linear::{LinearOptions, fit_linear};
    use crate::report::Weighting;

    #[test]
    fn two_points_keep_the_errors_of_the_given_errors_and_no_probabilities() {
        // Origin's ocmath_linear_fit_xyerror_york2003 gives these standard errors.
        let (x, y) = ([-4.834, -3.536], [5.5088, 3.6642]);
        let (sx, sy) = ([0.00377, 0.00329], [0.00781, 0.00489]);
        let r = fit_linear_xerr(&x, &y, &sx, &sy, &XErrOptions { confidence_level: 0.95, scale_errors: None }).unwrap();
        let (a, b) = (r.param("Intercept").unwrap(), r.param("Slope").unwrap());
        assert!((a.std_error - 0.036_062_722_358_8).abs() < 1e-8, "{}", a.std_error);
        assert!((b.std_error - 0.008_967_050_846_6).abs() < 1e-8, "{}", b.std_error);
        assert!(a.prob_t.is_nan() && a.lcl.is_nan() && a.ucl.is_nan());
    }

    /// Pearson's data with York's weights (York 1966; York et al. 2004, Table 1): the slope is
    /// -0.4805 and the intercept 5.4799.
    #[test]
    fn york_data_give_the_published_line() {
        let x = [0.0, 0.9, 1.8, 2.6, 3.3, 4.4, 5.2, 6.1, 6.5, 7.4];
        let y = [5.9, 5.4, 4.4, 4.6, 3.5, 3.7, 2.8, 2.8, 2.4, 1.5];
        let wx = [1000.0, 1000.0, 500.0, 800.0, 200.0, 80.0, 60.0, 20.0, 1.8, 1.0];
        let wy = [1.0, 1.8, 4.0, 8.0, 20.0, 20.0, 70.0, 70.0, 100.0, 500.0];
        let sx: Vec<f64> = wx.iter().map(|w| 1.0 / f64::sqrt(*w)).collect();
        let sy: Vec<f64> = wy.iter().map(|w| 1.0 / f64::sqrt(*w)).collect();
        let r = fit_linear_xerr(&x, &y, &sx, &sy, &XErrOptions::default()).unwrap();
        assert!((r.param("Slope").unwrap().value + 0.48053).abs() < 2e-5, "{}", r.param("Slope").unwrap().value);
        assert!((r.param("Intercept").unwrap().value - 5.47991).abs() < 2e-5);
        // York et al. 2004: reduced chi-square 1.4833 (sum of 11.866 over 8 degrees of freedom).
        assert!((r.stats.reduced_chi_sqr - 1.4833).abs() < 2e-3, "{}", r.stats.reduced_chi_sqr);
    }

    #[test]
    fn without_x_errors_it_is_the_weighted_straight_line() {
        let x: Vec<f64> = (1..=10).map(f64::from).collect();
        let y: Vec<f64> = x.iter().map(|v| 2.0 + 0.5 * v + 0.3 * (3.0 * v).sin()).collect();
        let sy: Vec<f64> = x.iter().map(|v| 0.1 + 0.05 * v).collect();
        let sx = vec![0.0; x.len()];
        let scaled = XErrOptions { scale_errors: Some(true), ..Default::default() };
        let r = fit_linear_xerr(&x, &y, &sx, &sy, &scaled).unwrap();
        let lin =
            fit_linear(&x, &y, &LinearOptions { weighting: Weighting::Instrumental(sy.clone()), ..Default::default() })
                .unwrap();
        for name in ["Intercept", "Slope"] {
            let (a, b) = (r.param(name).unwrap(), lin.param(name).unwrap());
            assert!((a.value - b.value).abs() < 1e-10 * b.value.abs().max(1.0), "{name}");
            assert!((a.std_error - b.std_error).abs() < 1e-9 * b.std_error, "{name} error");
        }
        assert!((r.stats.rss - lin.stats.rss).abs() < 1e-9 * lin.stats.rss);
    }

    #[test]
    fn x_errors_flatten_the_slope_less_than_ignoring_them_would() {
        // Noisy x: the x-error fit is steeper than the ordinary fit of y on x (regression dilution).
        let x = [1.0, 2.2, 2.7, 4.3, 4.6, 6.4, 6.6, 8.4, 8.5, 10.4];
        let y: Vec<f64> = (1..=10).map(|i| 1.0 + 0.8 * i as f64).collect();
        let (sx, sy) = (vec![1.0; 10], vec![0.5; 10]);
        let r = fit_linear_xerr(&x, &y, &sx, &sy, &XErrOptions::default()).unwrap();
        let plain = fit_linear(&x, &y, &LinearOptions::default()).unwrap();
        assert!(r.param("Slope").unwrap().value > plain.param("Slope").unwrap().value);
    }

    /// Plain York steps go round between slopes 1.0717 and 1.3394 here (the minimum of the sum of
    /// squares is near 1.19), and Origin's routine returns -112: no line is reported.
    #[test]
    fn an_iteration_that_does_not_settle_is_refused() {
        let x = [53.661383, 50.4005, 49.648502, 50.559009, 54.321668];
        let y = [35.252954, 34.583819, 30.541403, 31.657196, 31.884578];
        let sx = [0.7774, 0.4435, 0.5324, 0.2328, 0.7213];
        let sy = [0.3333, 1.5843, 1.5742, 1.492, 0.0531];
        let e = fit_linear_xerr(&x, &y, &sx, &sy, &XErrOptions::default()).unwrap_err();
        assert!(e.to_string().contains("did not converge"), "{e}");
    }

    #[test]
    fn refuses_points_without_any_error() {
        let r = fit_linear_xerr(&[1.0, 2.0, 3.0], &[1.0, 2.0, 3.5], &[0.0; 3], &[0.0; 3], &XErrOptions::default());
        assert!(r.is_err());
    }
}
