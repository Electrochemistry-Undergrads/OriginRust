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
//!
//! Origin's other two computation methods (help pages only, not measured; `docs/spec/fitting.md`,
//! section 12) are here too: the FV method of Fasano and Vio (1988), with York's errors and the
//! same line, and Deming's regression with the ratio of the standard deviations of y and x. York
//! also takes a correlation between the x and y errors (York et al. 2004). The choices of Argos
//! that the help does not give are written in `docs/spec/fitting.md` as well.

use crate::dist::{f_upper_p, t_critical, t_two_sided_p};
use crate::report::{Anova, FitError, FitReport, FitStatus, Parameter, Statistics};
use crate::rounding::{above, coefficient, mean_and_spread, rounding_ss};

/// The computation method of the straight line (Origin's "Computation Method").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum XErrMethod {
    /// York's iteration, the least-squares line of errors in both variables (the default).
    #[default]
    York,
    /// Fasano and Vio (1988): the same line as York's, found by a quadratic in the slope.
    Fv,
    /// Deming's regression: x and y errors that are the same for all points, in the ratio of
    /// `sd_y` to `sd_x`. It needs no error column.
    Deming,
}

#[derive(Debug, Clone, PartialEq)]
pub struct XErrOptions {
    pub confidence_level: f64,
    /// Multiply the variances of the standard errors and limits by the reduced chi-square:
    /// `Some(true)` always, `Some(false)` never. `None` (default) does what Origin does: only
    /// when the reduced chi-square is above 1. York only.
    pub scale_errors: Option<bool>,
    /// The computation method. York by default.
    pub method: XErrMethod,
    /// The correlation between the x and y errors, the same for every point: between -1 and 1,
    /// 0 for unrelated errors. York only; 0 for the other methods.
    pub correlation: f64,
    /// Deming: the standard deviation of x, the same for every point. Only the ratio with `sd_y`
    /// matters. Must be above 0.
    pub sd_x: f64,
    /// Deming: the standard deviation of y, the same for every point. Must be above 0.
    pub sd_y: f64,
}

impl Default for XErrOptions {
    fn default() -> Self {
        XErrOptions {
            confidence_level: 0.95,
            scale_errors: None,
            method: XErrMethod::York,
            correlation: 0.0,
            sd_x: 1.0,
            sd_y: 1.0,
        }
    }
}

/// Fits `y = Intercept + Slope * x` to points with the standard errors `sx` of x and `sy` of y. A
/// point with a missing x, y or error is left out. Deming's method ignores the error columns
/// (`sx` and `sy` may be anything of the same length); only a missing x or y leaves a point out.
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
    if opts.method != XErrMethod::York && opts.correlation != 0.0 {
        return Err(FitError::Failed(
            "a correlation between the x and y errors is used only with York's method".into(),
        ));
    }
    if opts.method == XErrMethod::Deming {
        return fit_deming(x, y, opts);
    }
    if !(opts.correlation.is_finite() && opts.correlation > -1.0 && opts.correlation < 1.0) {
        return Err(FitError::Failed(format!(
            "the correlation between the x and y errors must be between -1 and 1, not {}",
            opts.correlation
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

    // York keeps its exact check (its r = 0 path is measured); FV decides with the rounding-aware spread (T832).
    let all_x_equal = if opts.method == XErrMethod::Fv {
        mean_and_spread(&px, &vec![1.0; n]).1 == 0.0
    } else {
        let mx = px.iter().sum::<f64>() / n as f64;
        px.iter().map(|v| (v - mx).powi(2)).sum::<f64>() == 0.0
    };
    if all_x_equal {
        return Err(FitError::Failed("all x values are equal, so the slope is not determined".into()));
    }
    if opts.method == XErrMethod::Fv {
        let report = fit_fv(&px, &py, &psx, &psy, opts.confidence_level)?;
        return Ok(expand(report, x, y, &used));
    }
    let rho = opts.correlation;
    let b = york_slope(&px, &py, &psx, &psy, rho).ok_or_else(|| {
        FitError::Failed(format!(
            "the iteration for the slope did not converge in {MAX_STEPS} steps, so there is no line to report \
             (Origin refuses this fit too); check the errors, or subtract a constant from x when its values are \
             large compared with their spread"
        ))
    })?;
    let (mut w, mut beta) = (vec![0.0; n], vec![0.0; n]);
    // Final weights and sums at the converged slope.
    for i in 0..n {
        w[i] = if rho == 0.0 {
            1.0 / (psy[i] * psy[i] + b * b * psx[i] * psx[i])
        } else {
            1.0 / york_denominator(psx[i], psy[i], b, rho)
        };
    }
    let sw: f64 = w.iter().sum();
    let xbar = (0..n).map(|i| w[i] * px[i]).sum::<f64>() / sw;
    let ybar = (0..n).map(|i| w[i] * py[i]).sum::<f64>() / sw;
    for i in 0..n {
        let (u, v) = (px[i] - xbar, py[i] - ybar);
        beta[i] = if rho == 0.0 {
            w[i] * (u * psy[i] * psy[i] + b * v * psx[i] * psx[i])
        } else {
            w[i] * (u * psy[i] * psy[i] + b * v * psx[i] * psx[i] - (b * u + v) * rho * psx[i] * psy[i])
        };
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

/// Stop of the FV iteration: `|b' - b| <= FV_TOL (|b'| + |b|)`.
const FV_TOL: f64 = 1e-13;

/// The FV method (Fasano and Vio 1988), on points that have x and y errors. The weights are
/// `W = 1/(b^2 sx^2 + sy^2)`, the means are weighted, and the slope is the root with the `+` sign
/// of `A b^2 + B b - C = 0` with `A = sum W^2 sx^2 U V`, `B = sum W^2 (sy^2 U^2 - sx^2 V^2)`,
/// `C = sum W^2 sy^2 U V` (U, V: deviations from the weighted means). It starts from the unweighted
/// slope. The standard errors are those of the weighted straight line with the final weights,
/// scaled by `S / (n - 2)` always (Argos's choice; the help only says "see Linear Regression Model").
/// Only the parameters, their standard errors and the covariance matrix are reported, as Origin
/// does: t, probabilities, limits and the statistics are blank (NaN).
fn fit_fv(x: &[f64], y: &[f64], sx: &[f64], sy: &[f64], level: f64) -> Result<FitReport, FitError> {
    let n = x.len();
    if n < 3 {
        return Err(FitError::TooFewPoints { have: n, need: 3 });
    }
    let nf = n as f64;
    let (mx, my) = (x.iter().sum::<f64>() / nf, y.iter().sum::<f64>() / nf);
    let (mut xx, mut xy) = (0.0, 0.0);
    for i in 0..n {
        xx += (x[i] - mx) * (x[i] - mx);
        xy += (x[i] - mx) * (y[i] - my);
    }
    let not_converged = || {
        FitError::Failed(format!(
            "the FV iteration for the slope did not converge in {MAX_STEPS} steps, so there is no line to report; \
             check the errors"
        ))
    };
    let weights = |b: f64| -> Vec<f64> { (0..n).map(|i| 1.0 / (b * b * sx[i] * sx[i] + sy[i] * sy[i])).collect() };
    let means = |w: &[f64], sw: f64| -> (f64, f64) {
        let xbar = (0..n).map(|i| w[i] * x[i]).sum::<f64>() / sw;
        let ybar = (0..n).map(|i| w[i] * y[i]).sum::<f64>() / sw;
        (xbar, ybar)
    };
    let mut b = xy / xx;
    let mut steps_done = false;
    for _ in 0..MAX_STEPS {
        let w = weights(b);
        let sw: f64 = w.iter().sum();
        let (xbar, ybar) = means(&w, sw);
        let (mut qa, mut qb, mut qc) = (0.0, 0.0, 0.0);
        for i in 0..n {
            let (u, v) = (x[i] - xbar, y[i] - ybar);
            let w2 = w[i] * w[i];
            qa += w2 * sx[i] * sx[i] * u * v;
            qb += w2 * (sy[i] * sy[i] * u * u - sx[i] * sx[i] * v * v);
            qc += w2 * sy[i] * sy[i] * u * v;
        }
        let root = (qb * qb + 4.0 * qa * qc).sqrt();
        let next = if qb >= 0.0 { 2.0 * qc / (qb + root) } else { (root - qb) / (2.0 * qa) };
        if !next.is_finite() {
            break;
        }
        let done = (next - b).abs() <= FV_TOL * (next.abs() + b.abs());
        b = next;
        if done {
            steps_done = true;
            break;
        }
    }
    if !steps_done {
        return Err(not_converged());
    }
    let w = weights(b);
    let sw: f64 = w.iter().sum();
    let (xbar, ybar) = means(&w, sw);
    let a = ybar - b * xbar;
    let suu: f64 = (0..n).map(|i| w[i] * (x[i] - xbar).powi(2)).sum();
    let s: f64 = (0..n).map(|i| w[i] * (y[i] - a - b * x[i]).powi(2)).sum();
    let (_, tss) = mean_and_spread(y, &w);
    // Points on the line but for the rounding of x and y have no residual sum of squares.
    let noise = rounding_ss(&w, |i| y[i].abs() + (b * x[i]).abs(), tss);
    let s = above(s, noise);
    // Exact data: a coefficient that is only rounding is 0 (T832, review).
    let (a, b) = if s == 0.0 {
        (coefficient(a, noise, 1.0 / sw + xbar * xbar / suu), coefficient(b, noise, 1.0 / suu))
    } else {
        (a, b)
    };
    let dof = n - 2;
    let s2 = s / dof as f64;
    let var_b = s2 / suu;
    let var_a = s2 * (1.0 / sw + xbar * xbar / suu);
    let cov_ab = -s2 * xbar / suu;
    let report = FitReport {
        model: "Linear with X Error".into(),
        equation: "y = Intercept + Slope*x".into(),
        params: vec![fv_parameter("Intercept", a, var_a.sqrt()), fv_parameter("Slope", b, var_b.sqrt())],
        stats: Statistics {
            n_points: n,
            dof,
            rss: f64::NAN,
            reduced_chi_sqr: f64::NAN,
            r_squared: f64::NAN,
            adj_r_squared: f64::NAN,
            pearson_r: None,
            iterations: None,
        },
        anova: None,
        covariance: vec![var_a, cov_ab, cov_ab, var_b],
        confidence_level: level,
        fitted: vec![],
        residuals: vec![],
        status: FitStatus::Exact,
        warnings: vec![],
        damping: None,
    };
    Ok(report)
}

/// A parameter of a method that reports only value and standard error.
fn fv_parameter(name: &str, value: f64, se: f64) -> Parameter {
    Parameter {
        name: name.into(),
        value,
        std_error: se,
        fixed: false,
        t_value: f64::NAN,
        prob_t: f64::NAN,
        lcl: f64::NAN,
        ucl: f64::NAN,
        dependency: f64::NAN,
    }
}

/// Deming's regression on the points with a finite x and y (the error columns are not used).
/// With `L = (sd_y / sd_x)^2`, unweighted means and sums of squares `SXX`, `SYY`, `SXY` about them,
/// `b = (SYY - L SXX + sqrt((SYY - L SXX)^2 + 4 L SXY^2)) / (2 SXY)` and `a = ym - b xm`. The
/// residual sum of squares is `RSS = sum (y - a - b x)^2 / (L + b^2)`, `s2 = RSS / (n - 2)`, and the
/// standard errors follow Deming's error propagation as in `docs/spec/fitting.md` (section 12):
/// with `k = L + b^2`, `z = (L u + b v) / k`, `T = sum (u v / b + 4 (z - zb)(z - u))` and
/// `G = sum (L u^2 + v^2)`, `var b = s2 G / T^2`, `var a = s2 k / n + 2 (xm + 2 zb) zb Q + (xm + 2 zb)^2 var b`
/// with `Q = s2 k / T`, and `cov(a, b) = -xm var b`.
fn fit_deming(x: &[f64], y: &[f64], opts: &XErrOptions) -> Result<FitReport, FitError> {
    let n_all = x.len();
    let used: Vec<usize> = (0..n_all).filter(|&i| x[i].is_finite() && y[i].is_finite()).collect();
    let n = used.len();
    if !(opts.sd_x.is_finite() && opts.sd_x > 0.0 && opts.sd_y.is_finite() && opts.sd_y > 0.0) {
        return Err(FitError::Failed("the standard deviations of x and of y must be finite and above 0".into()));
    }
    if n < 3 {
        return Err(FitError::TooFewPoints { have: n, need: 3 });
    }
    let px: Vec<f64> = used.iter().map(|&i| x[i]).collect();
    let py: Vec<f64> = used.iter().map(|&i| y[i]).collect();
    let nf = n as f64;
    let (xm, ym) = (px.iter().sum::<f64>() / nf, py.iter().sum::<f64>() / nf);
    let (mut sxx, mut syy, mut sxy, mut sxy_noise) = (0.0, 0.0, 0.0, 0.0);
    for i in 0..n {
        let (u, v) = (px[i] - xm, py[i] - ym);
        sxx += u * u;
        syy += v * v;
        sxy += u * v;
        sxy_noise += px[i].abs() * v.abs() + py[i].abs() * u.abs();
    }
    let ones = vec![1.0; n];
    // Rounding-aware: equal values whose mean is rounded have a spread of 0 here (T832, review).
    let (_, sxx_spread) = mean_and_spread(&px, &ones);
    let (_, syy_spread) = mean_and_spread(&py, &ones);
    if sxx_spread == 0.0 {
        return Err(FitError::Failed("all x values are equal, so the slope is not determined".into()));
    }
    // An SXY that is only the rounding of the deviations counts as 0; the limit grows and shrinks with the data.
    if sxy.abs() <= 4.0 * f64::EPSILON * sxy_noise || syy_spread == 0.0 {
        return Err(FitError::Failed(
            "x and y are not correlated (SXY = 0), so Deming's slope is 0 or infinite and there is no line to report"
                .into(),
        ));
    }
    let l = (opts.sd_y / opts.sd_x).powi(2);
    let d = syy - l * sxx;
    // s = sqrt(d^2 + 4 L sxy^2) without squares that overflow or underflow. For d < 0 the root (d + s)/(2 sxy)
    // cancels, so it is written as 2 L sxy / (s - d), the same number (T832, review).
    let s_root = d.hypot(2.0 * l.sqrt() * sxy);
    let b = if d >= 0.0 { (d + s_root) / (2.0 * sxy) } else { 2.0 * l * sxy / (s_root - d) };
    let a = ym - b * xm;
    let k = l + b * b;
    let (_, tss) = mean_and_spread(&py, &ones);
    let w: Vec<f64> = vec![1.0 / k; n];
    let raw_rss: f64 = (0..n).map(|i| (py[i] - a - b * px[i]).powi(2) / k).sum();
    // Points on the line but for the rounding of x and y have no residual sum of squares.
    let noise = rounding_ss(&w, |i| py[i].abs() + (b * px[i]).abs(), tss);
    let rss = above(raw_rss, noise);
    let dof = n - 2;
    let s2 = rss / dof as f64;
    let z: Vec<f64> = (0..n).map(|i| (l * (px[i] - xm) + b * (py[i] - ym)) / k).collect();
    let zb = z.iter().sum::<f64>() / nf;
    let (mut t_sum, mut g) = (0.0, 0.0);
    for i in 0..n {
        let (u, v) = (px[i] - xm, py[i] - ym);
        t_sum += u * v / b + 4.0 * (z[i] - zb) * (z[i] - u);
        g += l * u * u + v * v;
    }
    if t_sum == 0.0 || !t_sum.is_finite() {
        return Err(FitError::Failed("the standard errors of Deming's line are not defined for these points".into()));
    }
    let var_b = s2 * g / (t_sum * t_sum);
    let q = s2 * k / t_sum;
    let var_a = s2 * k / nf + 2.0 * (xm + 2.0 * zb) * zb * q + (xm + 2.0 * zb).powi(2) * var_b;
    let cov_ab = -xm * var_b;
    // Exact data: a coefficient that is only rounding is 0, as in York's and the straight line (T762). The test uses
    // the unscaled variances, the diagonal of the (unscaled) covariance.
    let (a, b) = if rss == 0.0 {
        let var_b_u = g / (t_sum * t_sum);
        let var_a_u = k / nf + 2.0 * (xm + 2.0 * zb) * zb * (k / t_sum) + (xm + 2.0 * zb).powi(2) * var_b_u;
        (coefficient(a, noise, var_a_u), coefficient(b, noise, var_b_u))
    } else {
        (a, b)
    };
    let tcrit = t_critical(opts.confidence_level, dof);
    let param = |name: &str, value: f64, var: f64| -> Parameter {
        let se = var.sqrt();
        let t = value / se;
        Parameter {
            name: name.into(),
            value,
            std_error: se,
            fixed: false,
            t_value: t,
            prob_t: t_two_sided_p(t, dof),
            lcl: value - tcrit * se,
            ucl: value + tcrit * se,
            dependency: f64::NAN,
        }
    };
    let r2 = if tss > 0.0 { 1.0 - rss / tss } else { f64::NAN };
    Ok(FitReport {
        model: "Linear with X Error".into(),
        equation: "y = Intercept + Slope*x".into(),
        params: vec![param("Intercept", a, var_a), param("Slope", b, var_b)],
        stats: Statistics {
            n_points: n,
            dof,
            rss,
            reduced_chi_sqr: s2,
            r_squared: r2,
            adj_r_squared: f64::NAN,
            pearson_r: pearson(&px, &py),
            iterations: None,
        },
        anova: None,
        covariance: vec![var_a, cov_ab, cov_ab, var_b],
        confidence_level: opts.confidence_level,
        fitted: vec![],
        residuals: vec![],
        status: FitStatus::Exact,
        warnings: vec![],
        damping: None,
    })
    .map(|report| expand(report, x, y, &used))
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
fn york_slope(x: &[f64], y: &[f64], sx: &[f64], sy: &[f64], rho: f64) -> Option<f64> {
    let n = x.len();
    let wx: Vec<f64> = sx.iter().map(|e| 1.0 / (e * e)).collect();
    let wy: Vec<f64> = sy.iter().map(|e| 1.0 / (e * e)).collect();
    let mut b = start_slope(x, y, sx, sy);
    let mut w = vec![0.0; n];
    for _ in 0..MAX_STEPS {
        for i in 0..n {
            w[i] = if rho != 0.0 {
                1.0 / york_denominator(sx[i], sy[i], b, rho)
            } else if sx[i] == 0.0 || sy[i] == 0.0 {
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
            let wb = if rho != 0.0 {
                let bi = sy[i] * sy[i] * u + b * sx[i] * sx[i] * v - (b * u + v) * rho * sx[i] * sy[i];
                w[i] * (bi * w[i])
            } else {
                w[i] * (((v * b) / wx[i] + u / wy[i]) * w[i])
            };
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

/// York's `1/W = sy^2 + b^2 sx^2 - 2 b r sx sy` (York et al. 2004), the denominator of a weight.
fn york_denominator(sx: f64, sy: f64, b: f64, rho: f64) -> f64 {
    sy * sy + b * b * sx * sx - 2.0 * b * rho * sx * sy
}

/// Fills in the fitted values and residuals of every point from the points that were used, the
/// missing ones being left out with a warning.
fn expand(mut report: FitReport, x: &[f64], y: &[f64], used: &[usize]) -> FitReport {
    let (a, b) =
        (report.param("Intercept").map_or(f64::NAN, |p| p.value), report.param("Slope").map_or(f64::NAN, |p| p.value));
    report.fitted = vec![f64::NAN; x.len()];
    report.residuals = vec![f64::NAN; x.len()];
    for &i in used {
        report.fitted[i] = a + b * x[i];
        report.residuals[i] = y[i] - report.fitted[i];
    }
    if used.len() < x.len() {
        report.warnings.insert(0, format!("{} point(s) with a missing value were left out", x.len() - used.len()));
    }
    report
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
        let r = fit_linear_xerr(
            &x,
            &y,
            &sx,
            &sy,
            &XErrOptions { confidence_level: 0.95, scale_errors: None, ..Default::default() },
        )
        .unwrap();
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

/// The methods on the data of the brief (T832): x = 1..8, the errors given there. The expected numbers are
/// from mpmath at 50 digits (York and FV by direct minimisation, Deming's standard errors by error propagation
/// through the estimator), not from this code.
#[cfg(test)]
mod method_tests {
    use super::*;

    const X: [f64; 8] = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0];
    const Y: [f64; 8] = [2.3, 3.9, 6.4, 7.7, 10.6, 11.5, 14.4, 15.8];
    const SX: [f64; 8] = [0.1, 0.2, 0.15, 0.3, 0.25, 0.2, 0.1, 0.35];
    const SY: [f64; 8] = [0.2, 0.3, 0.25, 0.4, 0.3, 0.2, 0.45, 0.3];

    fn close(got: f64, want: f64, what: &str) {
        assert!((got - want).abs() <= 1e-8 * want.abs(), "{what}: got {got}, want {want}");
    }

    fn with(method: XErrMethod, correlation: f64) -> XErrOptions {
        XErrOptions { method, correlation, ..Default::default() }
    }

    #[test]
    fn york_without_correlation_matches_the_reference() {
        let r = fit_linear_xerr(&X, &Y, &SX, &SY, &XErrOptions::default()).unwrap();
        close(r.param("Intercept").unwrap().value, 0.2919324903, "intercept");
        close(r.param("Slope").unwrap().value, 1.960024452, "slope");
        close(r.param("Intercept").unwrap().std_error, 0.2860308219, "se intercept");
        close(r.param("Slope").unwrap().std_error, 0.06851414294, "se slope");
        close(r.stats.rss, 4.179720733, "S");
        close(r.stats.reduced_chi_sqr, 0.6966201222, "reduced chi-square");
        close(r.covariance[0], 0.05699302168, "cov aa");
        close(r.covariance[1], -0.01135582548, "cov ab");
        close(r.covariance[3], 0.003270065667, "cov bb");
    }

    #[test]
    fn york_with_correlation_half_matches_the_reference() {
        let r = fit_linear_xerr(&X, &Y, &SX, &SY, &with(XErrMethod::York, 0.5)).unwrap();
        close(r.param("Intercept").unwrap().value, 0.2935273080, "intercept");
        close(r.param("Slope").unwrap().value, 1.960429865, "slope");
        close(r.param("Intercept").unwrap().std_error, 0.2275666565, "se intercept");
        close(r.param("Slope").unwrap().std_error, 0.05736207067, "se slope");
        close(r.stats.rss, 7.331264251, "S");
        close(r.stats.reduced_chi_sqr, 1.221877375, "reduced chi-square");
        close(r.covariance[0], 0.05178658315, "cov aa");
        close(r.covariance[1], -0.01076900086, "cov ab");
        close(r.covariance[3], 0.003290407152, "cov bb");
    }

    /// The reference of FV: the same line as York without correlation, its own standard errors (Argos's choice).
    #[test]
    fn fv_matches_the_reference_and_the_york_slope() {
        let r = fit_linear_xerr(&X, &Y, &SX, &SY, &with(XErrMethod::Fv, 0.0)).unwrap();
        let york = fit_linear_xerr(&X, &Y, &SX, &SY, &XErrOptions::default()).unwrap();
        close(r.param("Intercept").unwrap().value, 0.2919324903, "intercept");
        close(r.param("Slope").unwrap().value, 1.960024452, "slope");
        assert!((r.param("Slope").unwrap().value - york.param("Slope").unwrap().value).abs() < 1e-10);
        close(r.param("Intercept").unwrap().std_error, 0.2379693217, "se intercept");
        close(r.param("Slope").unwrap().std_error, 0.05663782074, "se slope");
        close(r.covariance[0], 0.05662939809, "cov aa");
        close(r.covariance[1], -0.01119529226, "cov ab");
        close(r.covariance[3], 0.003207842738, "cov bb");
    }

    #[test]
    fn fv_reports_only_values_and_standard_errors() {
        let r = fit_linear_xerr(&X, &Y, &SX, &SY, &with(XErrMethod::Fv, 0.0)).unwrap();
        let slope = r.param("Slope").unwrap();
        assert!(slope.t_value.is_nan() && slope.prob_t.is_nan() && slope.lcl.is_nan() && slope.ucl.is_nan());
        assert!(r.stats.rss.is_nan() && r.stats.reduced_chi_sqr.is_nan() && r.stats.r_squared.is_nan());
        assert!(r.stats.pearson_r.is_none() && r.anova.is_none());
    }

    #[test]
    fn fv_needs_three_points() {
        let e = fit_linear_xerr(&X[..2], &Y[..2], &SX[..2], &SY[..2], &with(XErrMethod::Fv, 0.0)).unwrap_err();
        assert!(e.to_string().contains("2 usable points"), "{e}");
    }

    /// Deming with SDx = 1, SDy = 1 (L = 1): the reference values of the brief.
    #[test]
    fn deming_matches_the_reference_for_equal_standard_deviations() {
        let r = fit_linear_xerr(&X, &Y, &SX, &SY, &with(XErrMethod::Deming, 0.0)).unwrap();
        check_deming(
            &r,
            0.1787049516,
            1.976954455,
            0.3304400526,
            0.06548624402,
            0.2185619996,
            0.03642699993,
            0.9986633520,
        );
        close(r.covariance[1], -0.01929801670, "cov ab");
        close(r.stats.pearson_r.unwrap(), 0.9967278719, "pearson r");
        close(r.param("Slope").unwrap().t_value, 30.18885083, "t slope");
        let (lo, hi) = (r.param("Slope").unwrap().lcl, r.param("Slope").unwrap().ucl);
        close(lo, 1.816715389, "lower limit slope");
        close(hi, 2.137193522, "upper limit slope");
        close(r.param("Intercept").unwrap().prob_t, 0.6081157582, "prob intercept");
        close(r.param("Slope").unwrap().prob_t, 8.764817967e-8, "prob slope");
        assert!(r.anova.is_none() && r.stats.adj_r_squared.is_nan());
    }

    /// Deming with SDx = 1, SDy = 2 (L = 4): the second column of the reference.
    #[test]
    fn deming_matches_the_reference_for_sd_y_twice_sd_x() {
        let opts = XErrOptions { sd_y: 2.0, ..with(XErrMethod::Deming, 0.0) };
        let r = fit_linear_xerr(&X, &Y, &SX, &SY, &opts).unwrap();
        check_deming(
            &r,
            0.1963409388,
            1.973035347,
            0.3299077532,
            0.06537515333,
            0.1355700858,
            0.02259501430,
            0.9991709012,
        );
        close(r.covariance[1], -0.01923259803, "cov ab");
        close(r.param("Slope").unwrap().t_value, 30.18020221, "t slope");
        close(r.param("Slope").unwrap().lcl, 1.813068109, "lower limit slope");
        close(r.param("Slope").unwrap().ucl, 2.133002585, "upper limit slope");
    }

    fn check_deming(r: &FitReport, a: f64, b: f64, se_a: f64, se_b: f64, rss: f64, s2: f64, r2: f64) {
        close(r.param("Intercept").unwrap().value, a, "intercept");
        close(r.param("Slope").unwrap().value, b, "slope");
        close(r.param("Intercept").unwrap().std_error, se_a, "se intercept");
        close(r.param("Slope").unwrap().std_error, se_b, "se slope");
        close(r.stats.rss, rss, "RSS");
        close(r.stats.reduced_chi_sqr, s2, "reduced chi-square");
        close(r.stats.r_squared, r2, "R^2");
        assert_eq!(r.stats.dof, 6);
    }

    /// Deming's line does not depend on the error columns: they may be anything.
    #[test]
    fn deming_needs_no_error_columns() {
        let with_cols = fit_linear_xerr(&X, &Y, &SX, &SY, &with(XErrMethod::Deming, 0.0)).unwrap();
        let zeros = [0.0; 8];
        let without = fit_linear_xerr(&X, &Y, &zeros, &zeros, &with(XErrMethod::Deming, 0.0)).unwrap();
        assert_eq!(with_cols.param("Slope").unwrap().value, without.param("Slope").unwrap().value);
    }

    /// Swapping x and y and their standard deviations gives the inverse line (the slope is 1/b).
    #[test]
    fn deming_with_x_and_y_swapped_gives_the_inverse_slope() {
        let opts = XErrOptions { sd_y: 2.0, ..with(XErrMethod::Deming, 0.0) };
        let r = fit_linear_xerr(&X, &Y, &SX, &SY, &opts).unwrap();
        let swapped = XErrOptions { sd_x: 2.0, sd_y: 1.0, ..with(XErrMethod::Deming, 0.0) };
        let s = fit_linear_xerr(&Y, &X, &SY, &SX, &swapped).unwrap();
        let (b, bs) = (r.param("Slope").unwrap().value, s.param("Slope").unwrap().value);
        assert!((b * bs - 1.0).abs() < 1e-10, "{b} {bs}");
    }

    #[test]
    fn deming_drops_only_rows_with_missing_x_or_y() {
        let mut x = X.to_vec();
        let mut y = Y.to_vec();
        x[3] = f64::NAN;
        y[5] = f64::NAN;
        let r = fit_linear_xerr(&x, &y, &SX, &SY, &with(XErrMethod::Deming, 0.0)).unwrap();
        assert_eq!(r.stats.n_points, 6);
        assert!(r.fitted[3].is_nan() && r.fitted[5].is_nan() && r.fitted[0].is_finite());
        assert!(r.warnings.iter().any(|w| w.contains("left out")));
    }

    #[test]
    fn correlation_is_refused_for_fv_and_deming_and_outside_minus_one_and_one() {
        for method in [XErrMethod::Fv, XErrMethod::Deming] {
            let e = fit_linear_xerr(&X, &Y, &SX, &SY, &with(method, 0.5)).unwrap_err();
            assert!(e.to_string().contains("York"), "{e}");
        }
        for rho in [1.0, -1.0, 1.5, f64::NAN] {
            assert!(fit_linear_xerr(&X, &Y, &SX, &SY, &with(XErrMethod::York, rho)).is_err(), "{rho}");
        }
    }

    #[test]
    fn negative_correlation_is_accepted_for_york() {
        let r = fit_linear_xerr(&X, &Y, &SX, &SY, &with(XErrMethod::York, -0.3)).unwrap();
        assert!(r.param("Slope").unwrap().value.is_finite());
    }

    #[test]
    fn deming_refuses_bad_standard_deviations_and_no_correlation() {
        for (sdx, sdy) in [(0.0, 1.0), (1.0, -2.0), (f64::NAN, 1.0)] {
            let opts = XErrOptions { sd_x: sdx, sd_y: sdy, ..with(XErrMethod::Deming, 0.0) };
            assert!(fit_linear_xerr(&X, &Y, &SX, &SY, &opts).is_err(), "{sdx} {sdy}");
        }
        let flat = [3.0; 8];
        let e = fit_linear_xerr(&X, &flat, &SX, &SY, &with(XErrMethod::Deming, 0.0)).unwrap_err();
        assert!(e.to_string().contains("SXY = 0"), "{e}");
    }

    /// Deming's slope for y times 1e-8 and 1e-9 (L = 1): the exact values are 1.96666666666667 times the scale
    /// (mpmath, 50 digits, the closed form of the help). The naive formula cancels here, so this checks the fix.
    #[test]
    fn deming_slope_survives_very_small_y() {
        for (scale, want) in [(1e-8, 1.966_666_666_666_67e-8), (1e-9, 1.966_666_666_666_67e-9)] {
            let ys: Vec<f64> = Y.iter().map(|v| v * scale).collect();
            let r = fit_linear_xerr(&X, &ys, &SX, &SY, &with(XErrMethod::Deming, 0.0)).unwrap();
            let b = r.param("Slope").unwrap().value;
            assert!((b - want).abs() <= 1e-8 * want, "scale {scale}: {b} != {want}");
        }
    }

    #[test]
    fn deming_equal_x_with_a_rounded_mean_is_refused() {
        let x = [0.1, 0.1, 0.1];
        let y = [2.3, 3.9, 6.4];
        let e = fit_linear_xerr(&x, &y, &[0.0; 3], &[0.0; 3], &with(XErrMethod::Deming, 0.0)).unwrap_err();
        assert!(e.to_string().contains("all x values are equal"), "{e}");
    }

    #[test]
    fn deming_constant_y_with_a_rounded_mean_is_refused() {
        let x = [1.0, 2.5, 3.1];
        let y = [0.1, 0.1, 0.1];
        let e = fit_linear_xerr(&x, &y, &[0.0; 3], &[0.0; 3], &with(XErrMethod::Deming, 0.0)).unwrap_err();
        assert!(e.to_string().contains("SXY = 0"), "{e}");
    }

    #[test]
    fn deming_symmetric_points_have_no_line_when_sxy_is_only_rounding() {
        // SXY is exactly 0 by symmetry, but about 1.4e-17 in floating point.
        for (x, y) in [
            (&[0.1, 0.2, 0.3][..], &[1.0, 2.0, 1.0][..]),
            (&[0.1, 0.2, 0.3, 0.4][..], &[1.0, 2.0, 2.0, 1.0][..]),
            (&[1000.1, 1000.2, 1000.3][..], &[1e-9, 2e-9, 1e-9][..]),
        ] {
            let zero = vec![0.0; x.len()];
            let e = fit_linear_xerr(x, y, &zero, &zero, &with(XErrMethod::Deming, 0.0)).unwrap_err();
            assert!(e.to_string().contains("SXY = 0"), "{x:?}: {e}");
        }
    }

    #[test]
    fn fv_equal_x_with_a_rounded_mean_is_refused() {
        let x = [0.1, 0.1, 0.1];
        let y = [2.3, 3.9, 6.4];
        let e = fit_linear_xerr(&x, &y, &[0.1; 3], &[0.1; 3], &with(XErrMethod::Fv, 0.0)).unwrap_err();
        assert!(e.to_string().contains("all x values are equal"), "{e}");
    }

    #[test]
    fn deming_needs_three_points() {
        let e = fit_linear_xerr(&X[..2], &Y[..2], &SX[..2], &SY[..2], &with(XErrMethod::Deming, 0.0)).unwrap_err();
        assert!(e.to_string().contains("2 usable points"), "{e}");
    }

    /// Exact data on a line through the origin: the intercept is 0, as the coefficient rule gives, not rounding.
    #[test]
    fn exact_line_through_the_origin_has_intercept_0() {
        let x: Vec<f64> = (1..=6).map(f64::from).collect();
        let y: Vec<f64> = x.iter().map(|v| 0.1 * v).collect();
        let zeros = [0.0; 6];
        let d = fit_linear_xerr(&x, &y, &zeros, &zeros, &with(XErrMethod::Deming, 0.0)).unwrap();
        assert_eq!(d.param("Intercept").unwrap().value, 0.0, "Deming");
        assert!((d.param("Slope").unwrap().value - 0.1).abs() < 1e-14);
        let e = [0.1; 6];
        let f = fit_linear_xerr(&x, &y, &e, &e, &with(XErrMethod::Fv, 0.0)).unwrap();
        assert_eq!(f.param("Intercept").unwrap().value, 0.0, "FV");
        assert!((f.param("Slope").unwrap().value - 0.1).abs() < 1e-14);
    }

    #[test]
    fn deming_exact_line_has_no_residual() {
        let x: Vec<f64> = (1..=6).map(f64::from).collect();
        let y: Vec<f64> = x.iter().map(|v| 2.0 + 3.0 * v).collect();
        let r = fit_linear_xerr(&x, &y, &[0.0; 6], &[0.0; 6], &with(XErrMethod::Deming, 0.0)).unwrap();
        assert!((r.param("Slope").unwrap().value - 3.0).abs() < 1e-12);
        assert_eq!(r.stats.rss, 0.0);
    }
}
