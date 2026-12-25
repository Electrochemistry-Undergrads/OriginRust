//! Straight-line and polynomial fits (closed form, Origin's "Linear Fit" and "Polynomial Fit").
//!
//! The rules (weights, scaling of the errors, R-square and the analysis of variance when a
//! parameter is held fixed) are written down in `docs/spec/fitting-linear.md` together with the
//! Origin numbers they were checked against.
//!
//! Numerics: the weighted design matrix is decomposed by QR, never through the normal equations.
//! When every coefficient is free the basis is `u^k` with `u = (x - mean) / spread`, which stays
//! accurate when x is far from zero (for example 100000 to 100010); the coefficients and their
//! covariance are then converted to powers of the original x. When a coefficient is held fixed,
//! the free powers of `x / max|x|` are used. Fitted values and the residual sum of squares are
//! always evaluated in the basis that was solved, not from the converted coefficients, so the
//! cancellation in the conversion does not reach them.

use crate::bands::Bands;
use crate::dist::{f_upper_p, t_critical, t_two_sided_p};
use crate::find_xy::{Line, SimpleLine};
use crate::report::{Anova, FitError, FitReport, FitStatus, Parameter, Statistics, Weighting};
use crate::residuals::{EXACT, FitPoints};
use crate::rounding::{above, coefficient, mean_and_spread, rounding_ss};
use nalgebra::{DMatrix, DVector};
use serde::{Deserialize, Serialize};

/// Options of [`fit_linear`]. The defaults are those of Origin's Linear Fit dialog.
///
/// Instrumental weighting carries the y-error values inside [`Weighting::Instrumental`], one per
/// input row, so there is no separate error argument.
#[derive(Debug, Clone, PartialEq)]
pub struct LinearOptions {
    /// Hold the intercept at this value.
    pub fix_intercept: Option<f64>,
    /// Hold the slope at this value.
    pub fix_slope: Option<f64>,
    pub weighting: Weighting,
    /// Confidence level of the confidence limits.
    pub confidence_level: f64,
    /// Multiply the covariance by the reduced chi-square (the usual least-squares standard
    /// errors; Origin's default). If false, the covariance is `(X'WX)^-1` from the weights alone,
    /// which is only meaningful when the weights are true inverse variances.
    pub scale_errors_by_reduced_chi_sqr: bool,
}

impl Default for LinearOptions {
    fn default() -> Self {
        LinearOptions {
            fix_intercept: None,
            fix_slope: None,
            weighting: Weighting::None,
            confidence_level: 0.95,
            scale_errors_by_reduced_chi_sqr: true,
        }
    }
}

/// Options of [`fit_polynomial`].
#[derive(Debug, Clone, PartialEq)]
pub struct PolyOptions {
    /// Hold the intercept at this value.
    pub fix_intercept: Option<f64>,
    pub weighting: Weighting,
    pub confidence_level: f64,
    pub scale_errors_by_reduced_chi_sqr: bool,
}

impl Default for PolyOptions {
    fn default() -> Self {
        PolyOptions {
            fix_intercept: None,
            weighting: Weighting::None,
            confidence_level: 0.95,
            scale_errors_by_reduced_chi_sqr: true,
        }
    }
}

/// The usable points: indices kept, with x, y and weight.
struct Points {
    index: Vec<usize>,
    x: Vec<f64>,
    y: Vec<f64>,
    w: Vec<f64>,
}

fn collect_points(x: &[f64], y: &[f64], weighting: &Weighting) -> Result<Points, FitError> {
    if x.len() != y.len() {
        return Err(FitError::LengthMismatch { x: x.len(), y: y.len() });
    }
    let side: Option<&Vec<f64>> = match weighting {
        Weighting::Instrumental(v) | Weighting::Direct(v) => Some(v),
        _ => None,
    };
    if let Some(v) = side
        && v.len() != x.len()
    {
        return Err(FitError::LengthMismatch { x: x.len(), y: v.len() });
    }
    let mut p = Points { index: Vec::new(), x: Vec::new(), y: Vec::new(), w: Vec::new() };
    for i in 0..x.len() {
        let w = match weighting {
            Weighting::None => 1.0,
            Weighting::Instrumental(e) => 1.0 / (e[i] * e[i]),
            // Origin weights by 1 / |y| (checked with a negative y); a y of zero is refused.
            Weighting::Statistical => 1.0 / y[i].abs(),
            Weighting::Direct(w) => w[i],
        };
        if x[i].is_nan() || y[i].is_nan() || w.is_nan() {
            continue;
        }
        // A direct weight of zero or below leaves the point out (as in the nonlinear fits).
        if matches!(weighting, Weighting::Direct(_)) && w <= 0.0 {
            continue;
        }
        if x[i].is_infinite() || y[i].is_infinite() {
            return Err(FitError::Failed(
                "x and y must be finite numbers (use a missing value to leave a point out)".to_string(),
            ));
        }
        if w <= 0.0 || w.is_infinite() {
            return Err(FitError::Failed(
                "weights must be positive and finite (an error of zero or a statistical \
                 weight from a y that is not positive cannot be used)"
                    .to_string(),
            ));
        }
        p.index.push(i);
        p.x.push(x[i]);
        p.y.push(y[i]);
        p.w.push(w);
    }
    Ok(p)
}

/// The confidence level must lie strictly between 0 and 1; otherwise the limits would be NaN.
fn check_level(level: f64) -> Result<(), FitError> {
    if level > 0.0 && level < 1.0 {
        Ok(())
    } else {
        Err(FitError::Failed(format!("the confidence level must be strictly between 0 and 1, not {level}")))
    }
}

/// Fit a straight line `y = Intercept + Slope * x`.
pub fn fit_linear(x: &[f64], y: &[f64], opts: &LinearOptions) -> Result<FitReport, FitError> {
    fit_linear_with_curve(x, y, opts).map(|(report, _)| report)
}

/// Like [`fit_linear`], and also returns the fitted line as a curve evaluated in the solved basis.
pub fn fit_linear_with_curve(x: &[f64], y: &[f64], opts: &LinearOptions) -> Result<(FitReport, FittedCurve), FitError> {
    check_level(opts.confidence_level)?;
    let pts = collect_points(x, y, &opts.weighting)?;
    let fixed = [opts.fix_intercept, opts.fix_slope];
    let solved = solve(&pts, 1, &fixed, opts.scale_errors_by_reduced_chi_sqr)?;
    let curve = FittedCurve::new(solved.basis.clone(), solved.dof, solved.rss);
    let report = build_report(
        "Linear".to_string(),
        "y = Intercept + Slope*x".to_string(),
        vec!["Intercept".to_string(), "Slope".to_string()],
        &pts,
        x.len(),
        solved,
        opts.confidence_level,
        Kind::Line,
    );
    Ok((report, curve))
}

/// Fit a polynomial `y = Intercept + B1*x + B2*x^2 + ...` of the given order (at least 1).
pub fn fit_polynomial(x: &[f64], y: &[f64], order: usize, opts: &PolyOptions) -> Result<FitReport, FitError> {
    fit_polynomial_with_curve(x, y, order, opts).map(|(report, _)| report)
}

/// Like [`fit_polynomial`], and also returns the fitted polynomial as a curve evaluated in the
/// solved (centred or scaled) basis, which is accurate where the power-of-x coefficients are not.
pub fn fit_polynomial_with_curve(
    x: &[f64],
    y: &[f64],
    order: usize,
    opts: &PolyOptions,
) -> Result<(FitReport, FittedCurve), FitError> {
    if order == 0 {
        return Err(FitError::BadFunction("a polynomial needs order 1 or more".to_string()));
    }
    check_level(opts.confidence_level)?;
    let pts = collect_points(x, y, &opts.weighting)?;
    let mut fixed = vec![None; order + 1];
    fixed[0] = opts.fix_intercept;
    let solved = solve(&pts, order, &fixed, opts.scale_errors_by_reduced_chi_sqr)?;
    let curve = FittedCurve::new(solved.basis.clone(), solved.dof, solved.rss);
    let mut names = vec!["Intercept".to_string()];
    let mut eq = String::from("y = Intercept");
    for k in 1..=order {
        names.push(format!("B{k}"));
        eq.push_str(&format!(" + B{k}*x^{k}"));
    }
    let report = build_report(
        format!("Polynomial (order {order})"),
        eq,
        names,
        &pts,
        x.len(),
        solved,
        opts.confidence_level,
        Kind::Polynomial { order },
    );
    Ok((report, curve))
}

/// The fitted polynomial as a function of x, evaluated in the basis the fit was solved in
/// (centred and scaled x), not from the coefficients in powers of x, which lose digits when x is
/// far from zero relative to its spread.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FittedCurve {
    basis: Basis,
    dof: usize,
    /// Reduced chi-square: the weighted residual sum of squares over the degrees of freedom.
    #[serde(with = "crate::bands::missing::one")]
    reduced_chi_sqr: f64,
}

impl FittedCurve {
    fn new(basis: Basis, dof: usize, rss: f64) -> Self {
        FittedCurve { basis, dof, reduced_chi_sqr: if dof > 0 { rss / dof as f64 } else { f64::NAN } }
    }

    pub fn eval(&self, x: f64) -> f64 {
        self.basis.eval(x)
    }

    /// The points of the fit with their leverages, for [`crate::residuals`]; `weights` holds NaN where a point was
    /// left out.
    pub fn points(&self, xs: &[f64], weights: Vec<f64>) -> FitPoints {
        let columns = match &self.basis {
            Basis::Centred { centre, spread, c, .. } => {
                (0..c.len()).map(|k| xs.iter().map(|x| ((x - centre) / spread).powi(k as i32)).collect()).collect()
            }
            Basis::Scaled { scale, free, .. } => {
                // The powers m, m + 1, ... of x span the same curves as x^m times the powers of the centred x, which
                // stay apart when x is far from zero.
                let used = |v: &(&f64, &f64)| v.1.is_finite();
                let of_all: f64 = weights.iter().filter(|w| w.is_finite()).sum();
                let mean = xs.iter().zip(&weights).filter(used).map(|(x, w)| x * w).sum::<f64>() / of_all;
                let far = xs.iter().zip(&weights).filter(used).fold(0.0f64, |m, (x, _)| m.max((x - mean).abs()));
                let spread = if far > 0.0 { far } else { 1.0 };
                let first = free.first().copied().unwrap_or(0);
                let apart = free.iter().enumerate().all(|(j, k)| *k == first + j);
                let value = |x: f64, k: usize| match apart {
                    true => (x / scale).powi(first as i32) * ((x - mean) / spread).powi((k - first) as i32),
                    false => (x / scale).powi(k as i32),
                };
                free.iter().map(|&k| xs.iter().map(|&x| value(x, k)).collect()).collect::<Vec<Vec<f64>>>()
            }
        };
        FitPoints::new(&columns, EXACT, weights)
    }

    /// Confidence and prediction bands of the fitted line or polynomial at the given x values,
    /// at confidence `level` (0.95 for 95 %). See [`crate::bands`] for the formulas. The bands
    /// always use the covariance scaled by the reduced chi-square, whatever the option for the
    /// parameter errors was, as Origin does.
    pub fn bands(&self, xs: &[f64], level: f64) -> Result<Bands, FitError> {
        check_level(level)?;
        let mean: Vec<f64> = xs.iter().map(|&x| self.basis.eval(x)).collect();
        let var: Vec<f64> = xs.iter().map(|&x| self.basis.gradient_variance(x) * self.reduced_chi_sqr).collect();
        Ok(Bands::from_variances(xs, &mean, &var, self.reduced_chi_sqr, self.dof, level))
    }

    /// The straight line of [`fit_linear`], for Find X from Y ([`crate::find_xy`]); `None` for a polynomial of
    /// order 2 or more. `weighted` says whether the fit had weights: such a line, and one with a fixed parameter, has
    /// no limits of X.
    pub fn line(&self, weighted: bool, level: f64) -> Option<Line> {
        match &self.basis {
            Basis::Centred { centre, spread, c, .. } if c.len() == 2 => {
                let n = self.dof + 2;
                let simple = (!weighted).then(|| SimpleLine {
                    n,
                    s: self.reduced_chi_sqr.sqrt(),
                    sxx: spread * spread * n as f64,
                    t: t_critical(level, self.dof),
                });
                Some(Line { x_ref: *centre, y_ref: c[0], slope: c[1] / spread, simple })
            }
            Basis::Scaled { scale, free, c, fixed, .. }
                if free.iter().all(|k| *k < 2) && fixed.iter().all(|f| f.0 < 2) =>
            {
                let of = |k: usize| {
                    let free = free.iter().zip(c).find(|(p, _)| **p == k).map(|(_, c)| c / scale.powi(k as i32));
                    free.or(fixed.iter().find(|f| f.0 == k).map(|f| f.1)).unwrap_or(0.0)
                };
                Some(Line { x_ref: 0.0, y_ref: of(0), slope: of(1), simple: None })
            }
            _ => None,
        }
    }
}

/// How the solved coefficients are turned back into curve values.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
enum Basis {
    /// `y = sum c_j u^j` with `u = (x - centre) / spread`; every coefficient was free.
    Centred { centre: f64, spread: f64, c: Vec<f64>, cov: Vec<f64> },
    /// `y = fixed part + sum c_j (x / scale)^k_j` over the free powers `k_j`.
    Scaled { scale: f64, free: Vec<usize>, c: Vec<f64>, fixed: Vec<(usize, f64)>, cov: Vec<f64> },
}

impl Basis {
    /// `g' C g` for the gradient `g` of the curve value with respect to the solved coefficients and
    /// their covariance `C` before any scaling by the reduced chi-square.
    fn gradient_variance(&self, x: f64) -> f64 {
        let (Basis::Centred { cov, .. } | Basis::Scaled { cov, .. }) = self;
        let g = self.gradient(x);
        let m = g.len();
        let mut v = 0.0;
        for i in 0..m {
            for j in 0..m {
                v += g[i] * cov[i + j * m] * g[j];
            }
        }
        v
    }

    /// The derivatives of the curve value with respect to the solved coefficients.
    fn gradient(&self, x: f64) -> Vec<f64> {
        match self {
            Basis::Centred { centre, spread, c, .. } => {
                let u = (x - centre) / spread;
                std::iter::successors(Some(1.0), |p| Some(p * u)).take(c.len()).collect()
            }
            Basis::Scaled { scale, free, .. } => {
                let t = x / scale;
                free.iter().map(|&k| t.powi(k as i32)).collect()
            }
        }
    }

    /// How far the curve value moves when x changes by its own size, at most: the rounding of x is this times that of
    /// a number.
    fn shift_by_x(&self, x: f64) -> f64 {
        let term = |c: f64, u: f64, k: usize| if k == 0 { 0.0 } else { (k as f64 * c * u.powi(k as i32 - 1)).abs() };
        match self {
            Basis::Centred { centre, spread, c, .. } => {
                let u = (x - centre) / spread;
                (x / spread).abs() * c.iter().enumerate().map(|(k, c)| term(*c, u, k)).sum::<f64>()
            }
            Basis::Scaled { scale, free, c, fixed, .. } => {
                let of_free: f64 = c.iter().zip(free).map(|(c, k)| term(*c, x / scale, *k)).sum();
                (x / scale).abs() * of_free + x.abs() * fixed.iter().map(|(k, v)| term(*v, x, *k)).sum::<f64>()
            }
        }
    }

    fn eval(&self, x: f64) -> f64 {
        match self {
            Basis::Centred { centre, spread, c, .. } => {
                let u = (x - centre) / spread;
                c.iter().rev().fold(0.0, |s, cj| s * u + cj)
            }
            Basis::Scaled { scale, free, c, fixed, .. } => {
                let t = x / scale;
                let mut s: f64 = fixed.iter().map(|(k, v)| v * x.powi(*k as i32)).sum();
                for (cj, k) in c.iter().zip(free) {
                    s += cj * t.powi(*k as i32);
                }
                s
            }
        }
    }
}

/// Result of the numerical part, before it is laid out as a report.
struct Solved {
    /// All coefficients in powers of the original x, fixed ones included.
    coef: Vec<f64>,
    /// Covariance of all coefficients (fixed ones zero), row-major, after the optional scaling.
    cov: Vec<f64>,
    fixed: Vec<bool>,
    basis: Basis,
    dof: usize,
    /// Weighted residual sum of squares.
    rss: f64,
    /// Total sum of squares: about the weighted mean of y, or about zero when the intercept is
    /// held fixed.
    tss: f64,
    /// Degrees of freedom of the total sum of squares.
    total_df: usize,
    /// Weighted sum of y squared: the scale of the rounding of `tss`.
    tss_scale: f64,
}

/// Weighted least squares of a polynomial of `order`; `fixed[k]` holds coefficient k at a value.
fn solve(pts: &Points, order: usize, fixed: &[Option<f64>], scale_by_chi: bool) -> Result<Solved, FitError> {
    let n = pts.x.len();
    let m = order + 1;
    let free: Vec<usize> = (0..m).filter(|k| fixed[*k].is_none()).collect();
    let nfree = free.len();
    if nfree == 0 {
        return Err(FitError::BadFunction("at least one parameter must be left free".to_string()));
    }
    if n < nfree {
        return Err(FitError::TooFewPoints { have: n, need: nfree });
    }
    let dof = n - nfree;
    let sw: f64 = pts.w.iter().sum();
    let sqrt_w: Vec<f64> = pts.w.iter().map(|w| w.sqrt()).collect();
    let fixed_list: Vec<(usize, f64)> = (0..m).filter_map(|k| fixed[k].map(|v| (k, v))).collect();

    let (mean_y, spread_y) = mean_and_spread(&pts.y, &pts.w);
    // Fitted about the mean of y, or a y far from 0 would lose the digits of its spread. The constant gets it back below.
    let base = if fixed_list.is_empty() { mean_y } else { 0.0 };
    let (mut basis, mut coef, cov_unscaled) = if fixed_list.is_empty() {
        let xm: f64 = pts.x.iter().zip(&pts.w).map(|(x, w)| x * w).sum::<f64>() / sw;
        let sxx: f64 = pts.x.iter().zip(&pts.w).map(|(x, w)| w * (x - xm) * (x - xm)).sum();
        let spread = if sxx > 0.0 { (sxx / sw).sqrt() } else { 1.0 };
        let mut a = DMatrix::<f64>::zeros(n, m);
        for i in 0..n {
            let u = (pts.x[i] - xm) / spread;
            let mut up = 1.0;
            for j in 0..m {
                a[(i, j)] = sqrt_w[i] * up;
                up *= u;
            }
        }
        let b = DVector::from_iterator(n, (0..n).map(|i| sqrt_w[i] * (pts.y[i] - base)));
        let (c, cov_u) = solve_qr(&a, &b)?;
        // Powers of u to powers of x: coefficient k of x is
        // sum over j >= k of c_j * C(j, k) * (-centre)^(j-k) / spread^j.
        let mut t = DMatrix::<f64>::zeros(m, m);
        for j in 0..m {
            let mut binom = 1.0;
            for k in 0..=j {
                t[(k, j)] = binom * (-xm).powi((j - k) as i32) / spread.powi(j as i32);
                binom = binom * (j - k) as f64 / (k + 1) as f64;
            }
        }
        let coef: Vec<f64> = (&t * &c).iter().copied().collect();
        let cov = &t * &cov_u * t.transpose();
        (
            Basis::Centred { centre: xm, spread, c: c.iter().copied().collect(), cov: cov_u.iter().copied().collect() },
            coef,
            cov,
        )
    } else {
        let xmax = pts.x.iter().fold(0.0_f64, |acc, x| acc.max(x.abs()));
        let scale = if xmax > 0.0 { xmax } else { 1.0 };
        let mut a = DMatrix::<f64>::zeros(n, nfree);
        for i in 0..n {
            let t = pts.x[i] / scale;
            for (col, &k) in free.iter().enumerate() {
                a[(i, col)] = sqrt_w[i] * t.powi(k as i32);
            }
        }
        let b = DVector::from_iterator(
            n,
            (0..n).map(|i| {
                let off: f64 = fixed_list.iter().map(|(k, v)| v * pts.x[i].powi(*k as i32)).sum();
                sqrt_w[i] * (pts.y[i] - off)
            }),
        );
        let (c, cov_c) = solve_qr(&a, &b)?;
        let mut coef = vec![0.0; m];
        let mut cov = DMatrix::<f64>::zeros(m, m);
        for (col, &k) in free.iter().enumerate() {
            coef[k] = c[col] / scale.powi(k as i32);
            for (col2, &k2) in free.iter().enumerate() {
                cov[(k, k2)] = cov_c[(col, col2)] / (scale.powi(k as i32) * scale.powi(k2 as i32));
            }
        }
        for (k, v) in &fixed_list {
            coef[*k] = *v;
        }
        (
            Basis::Scaled {
                scale,
                free: free.clone(),
                c: c.iter().copied().collect(),
                fixed: fixed_list.clone(),
                cov: cov_c.iter().copied().collect(),
            },
            coef,
            cov,
        )
    };

    let mut rss = 0.0;
    for i in 0..n {
        let r = (pts.y[i] - base) - basis.eval(pts.x[i]);
        rss += pts.w[i] * r * r;
    }
    if let Basis::Centred { c, .. } = &mut basis {
        c[0] += base;
        coef[0] += base;
    }
    // Points on the curve but for rounding have no error, and coefficients that are only rounding are 0.
    let noise = rounding_ss(&pts.w, |i| pts.y[i].abs() + basis.shift_by_x(pts.x[i]), spread_y);
    rss = above(rss, noise);
    if rss == 0.0 {
        for &k in &free {
            coef[k] = coefficient(coef[k], noise, cov_unscaled[(k, k)]);
        }
    }

    // Origin measures the total about zero when the intercept is held fixed, and about the
    // weighted mean otherwise.
    let intercept_fixed = fixed[0].is_some();
    let (tss, total_df) = if intercept_fixed {
        let t: f64 = pts.y.iter().zip(&pts.w).map(|(y, w)| w * y * y).sum();
        (t, n)
    } else {
        (spread_y, n - 1)
    };

    let mut cov = cov_unscaled;
    if scale_by_chi {
        cov *= if dof > 0 { rss / dof as f64 } else { f64::NAN };
    }
    Ok(Solved {
        coef,
        cov: cov.transpose().iter().copied().collect(),
        fixed: (0..m).map(|k| fixed[k].is_some()).collect(),
        basis,
        dof,
        rss,
        tss,
        total_df,
        tss_scale: pts.y.iter().zip(&pts.w).map(|(y, w)| w * y * y).sum(),
    })
}

/// Least squares of `a * c = b` by QR; returns `c` and `(A'A)^-1`.
fn solve_qr(a: &DMatrix<f64>, b: &DVector<f64>) -> Result<(DVector<f64>, DMatrix<f64>), FitError> {
    let singular =
        || FitError::Failed("the fit is singular: the x values do not determine all the coefficients".to_string());
    let k = a.ncols();
    let qr = a.clone().qr();
    let r = qr.r();
    let rk = r.rows(0, k).into_owned();
    let diag: Vec<f64> = (0..k).map(|i| rk[(i, i)].abs()).collect();
    let diag_min = diag.iter().copied().fold(f64::INFINITY, f64::min);
    let diag_max = diag.iter().copied().fold(0.0, f64::max);
    if diag_min.is_nan() || diag_min <= diag_max * 1e-13 {
        return Err(singular());
    }
    let qtb = qr.q().transpose() * b;
    let rhs = qtb.rows(0, k).into_owned();
    let mut c = rk.clone().solve_upper_triangular(&rhs).ok_or_else(singular)?;
    // Once more on what the first solution leaves: exact data then leave only the rounding of the data.
    let rest = qr.q().transpose() * (b - a * &c);
    c += rk.clone().solve_upper_triangular(&rest.rows(0, k).into_owned()).ok_or_else(singular)?;
    let rinv = rk.solve_upper_triangular(&DMatrix::identity(k, k)).ok_or_else(singular)?;
    let cov = &rinv * rinv.transpose();
    Ok((c, cov))
}

/// Which of Origin's two library functions a report follows: `ocmath_linear_fit` or `ocmath_polynomial_fit`.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Line,
    Polynomial { order: usize },
}

#[allow(clippy::too_many_arguments)]
fn build_report(
    model: String,
    equation: String,
    names: Vec<String>,
    pts: &Points,
    n_input: usize,
    solved: Solved,
    level: f64,
    kind: Kind,
) -> FitReport {
    let m = names.len();
    let n = pts.x.len();
    let dof = solved.dof;
    let tcrit = t_critical(level, dof);
    let params: Vec<Parameter> = (0..m)
        .map(|k| {
            let value = solved.coef[k];
            if solved.fixed[k] {
                Parameter {
                    name: names[k].clone(),
                    value,
                    std_error: 0.0,
                    fixed: true,
                    t_value: f64::NAN,
                    prob_t: f64::NAN,
                    lcl: f64::NAN,
                    ucl: f64::NAN,
                    dependency: f64::NAN,
                }
            } else {
                // Without degrees of freedom there are no errors, also not the ones from the weights alone
                // (measured with ocmath_linear_fit).
                let var = if dof == 0 { f64::NAN } else { solved.cov[k * m + k] };
                let se = if var.is_nan() { f64::NAN } else { var.max(0.0).sqrt() };
                let t = value / se;
                Parameter {
                    name: names[k].clone(),
                    value,
                    std_error: se,
                    fixed: false,
                    t_value: t,
                    prob_t: t_two_sided_p(t, dof),
                    lcl: value - tcrit * se,
                    ucl: value + tcrit * se,
                    dependency: f64::NAN,
                }
            }
        })
        .collect();

    let rss = solved.rss;
    let reduced = if dof > 0 { rss / dof as f64 } else { f64::NAN };
    // A total sum of squares of zero means y does not vary: R-square is undefined, as in Origin (which gives an
    // adjusted R-square of -infinity where a held value misses the constant; left blank here).
    let degenerate = solved.tss.is_nan() || solved.tss <= 0.0;
    let model_df = solved.total_df - dof;
    let mut model_ss = solved.tss - rss;
    // A parameter held at a value can leave more in the residuals than the total holds. Origin then leaves R-square,
    // the model sum of squares, F and Prob>F blank; the straight line keeps its (negative) adjusted R-square and
    // model mean square, the polynomial blanks those too (measured with ocmath_linear_fit and
    // ocmath_polynomial_fit). A difference of rounding size is a fit as good as the total, not a worse one.
    // Rounding also grows with the size of y: each residual carries an error of some eps |y|, and the sum of squares
    // one of some eps sqrt(tss * sum w y^2).
    let noise = 4.0 * f64::EPSILON * (n as f64 * solved.tss + (solved.tss * solved.tss_scale).sqrt());
    let worse = model_ss < -(1e-12 * solved.tss + 1e-24 * solved.tss_scale).max(noise);
    // What is left of a difference of rounding size is no model sum of squares at all: it is 0, and with it R-square, r
    // and F (measured with ocmath_linear_fit). A negative one is always such noise here; a positive one is taken for
    // noise only with a held parameter, where a fit exactly as good as the total is met with (a slope held at 0).
    let held = solved.fixed.iter().any(|f| *f);
    let nil = !worse && (model_ss < 0.0 || (held && model_ss <= noise));
    if nil {
        model_ss = 0.0;
    }
    let line = kind == Kind::Line;
    let (r2, adj) = if degenerate {
        (f64::NAN, f64::NAN)
    } else {
        let r2 = match () {
            () if worse => f64::NAN,
            () if nil => 0.0,
            () => 1.0 - rss / solved.tss,
        };
        let error_ms = if nil { solved.tss / dof as f64 } else { reduced };
        let adj = 1.0 - error_ms / (solved.tss / solved.total_df as f64);
        (r2, if worse && !line { f64::NAN } else { adj })
    };
    // The model mean square stands without an error row (two points); F and Prob>F need both (measured with
    // ocmath_linear_fit).
    let model_ms = if model_df > 0 && (line || !worse) { model_ss / model_df as f64 } else { f64::NAN };
    let (f, prob_f) = if model_df > 0 && dof > 0 && !worse {
        let f = model_ms / reduced;
        (f, f_upper_p(f, model_df, dof))
    } else {
        (f64::NAN, f64::NAN)
    };
    let anova = Anova {
        model_df,
        model_ss: if worse { f64::NAN } else { model_ss },
        model_ms,
        error_df: dof,
        error_ss: rss,
        error_ms: reduced,
        total_df: solved.total_df,
        total_ss: solved.tss,
        uncorrected_total_ss: f64::NAN,
        f_value: f,
        prob_f,
    };

    let mut fitted = vec![f64::NAN; n_input];
    let mut residuals = vec![f64::NAN; n_input];
    for (j, &i) in pts.index.iter().enumerate() {
        let fv = solved.basis.eval(pts.x[j]);
        fitted[i] = fv;
        residuals[i] = pts.y[j] - fv;
    }
    // Pearson's r: the square root of R-square with the sign of the slope. For a free
    // straight line this is the usual correlation coefficient; Origin reports the same
    // definition when a parameter is held fixed.
    let pearson_r = if matches!(kind, Kind::Line | Kind::Polynomial { order: 1 }) {
        let sign = if solved.coef[1] < 0.0 { -1.0 } else { 1.0 };
        Some(sign * r2.sqrt())
    } else {
        None
    };
    let mut warnings = Vec::new();
    if degenerate {
        warnings
            .push("the y values do not vary, so R-square, adjusted R-square and Pearson's r are undefined".to_string());
    }
    if worse && !degenerate {
        warnings.push(
            "the fit is worse than the total (a parameter is held at a value far from the data), so R-square, the \
             model sum of squares and F are left out"
                .to_string(),
        );
    }
    if dof == 0 {
        warnings.push("as many free parameters as points: the errors and probabilities are undefined".to_string());
    }
    FitReport {
        model,
        equation,
        params,
        stats: Statistics {
            n_points: n,
            dof,
            rss,
            reduced_chi_sqr: reduced,
            r_squared: r2,
            adj_r_squared: adj,
            pearson_r,
            iterations: None,
        },
        anova: Some(anova),
        covariance: solved.cov,
        confidence_level: level,
        fitted,
        residuals,
        status: FitStatus::Exact,
        warnings,
        damping: None,
    }
}
