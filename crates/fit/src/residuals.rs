//! Residual analysis of a fit (`docs/spec/fitting-residuals.md`): leverages, the standardized, studentized and
//! studentized deleted residuals, Cook's distance and Atkinson's T, the lack-of-fit test for repeated X values, and the
//! positions of a normal probability plot.
//!
//! With `F` the matrix of the derivatives of the model with respect to its free parameters (the design matrix of a
//! linear model), `W` the weights, `p` the number of free parameters and `s` the square root of the reduced chi-square:
//!
//! - leverage `h_i`: the diagonal of `F (F'WF)^-1 F'W`;
//! - standardized `sqrt(w_i) r_i / s`; studentized (internally) `RI_i = sqrt(w_i) r_i / (s sqrt(1 - h_i))`;
//! - studentized deleted (externally) `RE_i = RI_i sqrt((n - p - 1) / (n - p - RI_i^2))`, the residual divided by the
//!   standard deviation of the fit without the point;
//! - Cook's distance `RI_i^2 h_i / (p (1 - h_i))`; Atkinson's T `|RE_i| sqrt((n - p) / p * h_i / (1 - h_i))`.
//!
//! Without weights these are the formulas of OriginLab's Linear Regression algorithm page. The page does not say what
//! happens to a weighted fit; the factor `sqrt(w_i)` is Argos's rule.

use crate::dist::f_upper_p;
use crate::global::GlobalDataset;
use crate::nlsf::FitFunction;
use crate::report::{FitReport, Weighting};

/// The points of a fit as the residual analysis needs them, one entry per input row.
#[derive(Debug, Clone, PartialEq)]
pub struct FitPoints {
    /// The weight of every point (1 without weights); NaN for a point that the fit left out.
    pub weights: Vec<f64>,
    /// Its leverage, NaN where the point was left out, and for every point when `rank` is below `free`.
    pub leverage: Vec<f64>,
    /// Free parameters.
    pub free: usize,
    /// How many of them have an effect of their own on the curve, as far as the numbers can tell.
    pub rank: usize,
}

impl FitPoints {
    /// The points of a fit whose design matrix has these columns, see [`leverages`].
    pub(crate) fn new(columns: &[Vec<f64>], error: f64, weights: Vec<f64>) -> Self {
        let (leverage, rank) = leverages(columns, &weights, error);
        FitPoints { leverage, free: columns.len(), rank, weights }
    }
}

/// The weight of every point as the fits use it: NaN for a point they leave out.
pub fn point_weights(weighting: &Weighting, y: &[f64], used: &[f64]) -> Vec<f64> {
    (0..y.len())
        .map(|i| {
            if !used.get(i).is_some_and(|v| v.is_finite()) {
                return f64::NAN;
            }
            match weighting {
                Weighting::None => 1.0,
                Weighting::Instrumental(e) => 1.0 / (e[i] * e[i]),
                Weighting::Statistical => 1.0 / y[i].abs(),
                Weighting::Direct(w) => w[i],
            }
        })
        .collect()
}

/// The accuracy of design columns that are computed from the X values alone. The fits themselves refuse a design whose
/// smallest direction is below 1e-13 (polynomials) or 1e-12 (multiple regression) of the largest.
pub(crate) const EXACT: f64 = 1e-15;
/// The part of a column outside the others must be this many times the error of the columns: the leverages are then
/// good to about 3 digits in the worst case.
const ABOVE_ERROR: f64 = 1e3;

/// The leverages of a least-squares fit whose design matrix has these columns (one per free parameter, one entry per
/// input row), and the rank of the matrix. `error` is the relative error of the columns. A row with a NaN weight or
/// derivative was left out and gets NaN.
///
/// The columns are orthogonalised (Gram-Schmidt with column exchange, every projection done twice). A column whose part
/// outside the others is lost in the error of the columns has no direction of its own that could be trusted. Whether
/// the parameter is superfluous or only badly determined cannot be told then, so all leverages are NaN.
pub fn leverages(columns: &[Vec<f64>], weights: &[f64], error: f64) -> (Vec<f64>, usize) {
    let dependent = ABOVE_ERROR * error.max(EXACT);
    let rows: Vec<usize> = (0..weights.len())
        .filter(|&i| weights[i].is_finite() && columns.iter().all(|c| c.get(i).is_some_and(|v| v.is_finite())))
        .collect();
    let mut left: Vec<Vec<f64>> = columns
        .iter()
        .filter_map(|c| {
            // Scaled by the largest entry first, so that squares neither overflow nor vanish.
            let size = rows.iter().fold(0.0f64, |m, &i| m.max(c[i].abs()));
            let mut v: Vec<f64> = rows.iter().map(|&i| weights[i].sqrt() * (c[i] / size)).collect();
            let length = norm(&v);
            v.iter_mut().for_each(|x| *x /= length);
            (size > 0.0 && length > 0.0 && length.is_finite()).then_some(v)
        })
        .collect();
    let mut h = vec![0.0; rows.len()];
    let mut basis: Vec<Vec<f64>> = Vec::new();
    while !left.is_empty() {
        let (at, length) =
            left.iter().map(|v| norm(v)).enumerate().fold((0, -1.0), |best, v| if v.1 > best.1 { v } else { best });
        if length.is_nan() || length <= dependent {
            break;
        }
        let mut q = left.swap_remove(at);
        for b in &basis {
            remove(&mut q, b);
        }
        let length = norm(&q);
        q.iter_mut().for_each(|x| *x /= length);
        for v in &mut left {
            remove(v, &q);
        }
        for (h, x) in h.iter_mut().zip(&q) {
            *h += x * x;
        }
        basis.push(q);
    }
    let mut out = vec![f64::NAN; weights.len()];
    if basis.len() == columns.len() {
        for (&i, h) in rows.iter().zip(&h) {
            out[i] = h.min(1.0);
        }
    }
    (out, basis.len())
}

fn norm(v: &[f64]) -> f64 {
    v.iter().map(|x| x * x).sum::<f64>().sqrt()
}

/// Takes the part along the unit vector `q` out of `v`.
fn remove(v: &mut [f64], q: &[f64]) {
    let part: f64 = v.iter().zip(q).map(|(a, b)| a * b).sum();
    v.iter_mut().zip(q).for_each(|(a, b)| *a -= part * b);
}

/// How far two lists are apart, relative to the second; infinite when only one of them has a value somewhere.
fn gap(a: &[f64], b: &[f64]) -> f64 {
    if a.iter().zip(b).any(|(a, b)| a.is_finite() != b.is_finite()) {
        return f64::INFINITY;
    }
    let size = b.iter().fold(0.0f64, |m, v| if v.is_finite() { m.max(v.abs()) } else { m });
    let sum = |f: &dyn Fn(f64, f64) -> f64| -> f64 {
        a.iter().zip(b).filter(|p| p.0.is_finite()).map(|(a, b)| (f(*a, *b) / size).powi(2)).sum()
    };
    let apart = sum(&|a, b| a - b);
    if size == 0.0 {
        if a.iter().all(|v| !v.is_finite() || *v == 0.0) { 0.0 } else { f64::INFINITY }
    } else {
        (apart / sum(&|_, b| b)).sqrt()
    }
}

/// The ratio of the two steps that a derivative is compared for.
const OTHER_STEP: f64 = 1.37;

/// The derivative of the model values by one parameter at `p`, and its relative error: the difference of the results of
/// two steps. `f0` are the values at `p`.
///
/// Most models are linear in some of their parameters. A short step gives such a derivative with about 1e-11 of rounding,
/// too much for a polynomial far from the origin; a step of the size of the parameter or longer gives all digits. A long
/// step counts only when two of them agree better than the short ones do and agree with the short ones too: far from
/// `p` a peak is flat, which says nothing of its slope.
fn derivative(p: f64, f0: &[f64], mut values: impl FnMut(f64) -> Vec<f64>) -> (Vec<f64>, f64) {
    let step = 6e-6 * p.abs().max(1e-3);
    let near = crate::derivative::central(p, step, f0, &mut values);
    let near_error = gap(&crate::derivative::central(p, OTHER_STEP * step, f0, &mut values), &near);
    let mut best = (near.clone(), near_error);
    let mut wide = |h: f64| -> Vec<f64> {
        let (hi, lo) = (p + h, p - h);
        let (up, down) = (values(hi), values(lo));
        let slope = |((u, d), f): ((&f64, &f64), &f64)| if f.is_finite() { (u - d) / (hi - lo) } else { f64::NAN };
        up.iter().zip(&down).zip(f0).map(slope).collect()
    };
    let size = if p == 0.0 { 1.0 } else { p.abs() };
    for far in [1.0, 1e3, 1e6] {
        let column = wide(far * size);
        // Short steps that are mostly rounding cannot speak against it.
        if gap(&column, &near) > (10.0 * near_error).clamp(1e-3, 0.5) {
            break;
        }
        let error = gap(&wide(OTHER_STEP * far * size), &column);
        if error < best.1 {
            best = (column, error);
        }
    }
    best
}

/// The derivatives of a nonlinear model at the fitted parameters, one column per free parameter with its index and its
/// relative error.
fn derivatives(func: &FitFunction, report: &FitReport, x: &[f64]) -> Vec<(usize, Vec<f64>, f64)> {
    let p: Vec<f64> = report.params.iter().map(|q| q.value).collect();
    let f0: Vec<f64> = x.iter().map(|&x| func.eval(&p, x)).collect();
    (0..p.len())
        .filter(|&j| !report.params[j].fixed)
        .map(|j| {
            let mut q = p.clone();
            let (column, error) = derivative(p[j], &f0, |v| {
                q[j] = v;
                x.iter().map(|&x| func.eval(&q, x)).collect()
            });
            (j, column, error)
        })
        .collect()
}

/// The points of a nonlinear fit.
pub fn function_points(func: &FitFunction, report: &FitReport, x: &[f64], weights: Vec<f64>) -> FitPoints {
    let found = derivatives(func, report, &only(x, &weights));
    let error = found.iter().fold(0.0f64, |m, c| m.max(c.2));
    let columns: Vec<Vec<f64>> = found.into_iter().map(|c| c.1).collect();
    FitPoints::new(&columns, error, weights)
}

/// `x` with NaN where the point was left out: the step of a derivative is chosen from the points of the fit.
fn only(x: &[f64], weights: &[f64]) -> Vec<f64> {
    x.iter().zip(weights).map(|(x, w)| if w.is_finite() { *x } else { f64::NAN }).collect()
}

/// The points of every dataset of a global fit: the leverages are those of the one fit of all datasets, in which a
/// shared parameter has one column of the design matrix.
pub fn global_points(
    func: &FitFunction,
    reports: &[FitReport],
    sets: &[GlobalDataset],
    weights: &[Vec<f64>],
    shared: &[bool],
) -> Vec<FitPoints> {
    let total: usize = sets.iter().map(|s| s.x.len()).sum();
    let mut columns: Vec<(Option<usize>, Vec<f64>)> = Vec::new();
    let (mut start, mut error) = (0, 0.0f64);
    for ((report, set), w) in reports.iter().zip(sets).zip(weights) {
        for (j, part, e) in derivatives(func, report, &only(&set.x, w)) {
            error = error.max(e);
            let shared = shared.get(j).copied().unwrap_or(false).then_some(j);
            let at = columns.iter().position(|c| shared.is_some() && c.0 == shared).unwrap_or_else(|| {
                columns.push((shared, vec![0.0; total]));
                columns.len() - 1
            });
            columns[at].1[start..start + part.len()].copy_from_slice(&part);
        }
        start += set.x.len();
    }
    let free = columns.len();
    let columns: Vec<Vec<f64>> = columns.into_iter().map(|c| c.1).collect();
    let all: Vec<f64> = weights.iter().flatten().copied().collect();
    let (h, rank) = leverages(&columns, &all, error);
    let mut start = 0;
    weights
        .iter()
        .map(|w| {
            let leverage = h[start..start + w.len()].to_vec();
            start += w.len();
            FitPoints { weights: w.clone(), leverage, free, rank }
        })
        .collect()
}

/// The residuals of a fit in every form. All lists have one entry per input row, NaN where a value is not defined.
#[derive(Debug, Clone, PartialEq)]
pub struct Analysis {
    /// `y - fitted` of the points in the fit.
    pub regular: Vec<f64>,
    pub standardized: Vec<f64>,
    pub studentized: Vec<f64>,
    pub deleted: Vec<f64>,
    pub leverage: Vec<f64>,
    pub cook: Vec<f64>,
    pub atkinson: Vec<f64>,
    /// Why the studentized residuals and what follows from them are missing for every point, when they are.
    pub note: Option<String>,
}

/// Residuals up to this part of the largest Y value are the rounding of the numbers, not scatter.
const ROUNDING: f64 = 5e-14;
/// A leverage this close to 1 means that the point alone fixes a parameter: the curve goes through it.
const PINNED: f64 = 1e-9;

/// The transformed residuals of a fit. `y` are the fitted data, `report` its result.
pub fn analyse(report: &FitReport, y: &[f64], points: &FitPoints) -> Analysis {
    let n = report.residuals.len();
    let used = |i: usize| points.weights.get(i).is_some_and(|w| w.is_finite());
    let nan = || vec![f64::NAN; n];
    let regular: Vec<f64> = (0..n).map(|i| if used(i) { report.residuals[i] } else { f64::NAN }).collect();
    let mut out = Analysis {
        regular,
        standardized: nan(),
        studentized: nan(),
        deleted: nan(),
        leverage: points.leverage.clone(),
        cook: nan(),
        atkinson: nan(),
        note: None,
    };
    let dof = report.stats.dof as f64;
    if report.stats.dof == 0 {
        out.note = Some(
            "there are no degrees of freedom left, so standardized and studentized residuals are not defined".into(),
        );
        return out;
    }
    let size = (0..n).filter(|&i| used(i)).fold(0.0f64, |m, i| m.max(y[i].abs()).max(report.fitted[i].abs()));
    let largest = out.regular.iter().fold(0.0f64, |m, r| if r.is_finite() { m.max(r.abs()) } else { m });
    // The fit itself sets a sum of squares that is only rounding to 0.
    if largest <= ROUNDING * size || report.stats.rss == 0.0 {
        out.note = Some(
            "the curve goes through every point (the residuals are only rounding), so standardized and studentized \
             residuals are not defined"
                .into(),
        );
        return out;
    }
    if points.rank < points.free {
        out.note = Some(
            "the parameters depend on each other so strongly that the pull of each point on the curve cannot be \
             computed, so leverages and studentized residuals are not defined"
                .into(),
        );
    }
    let s = report.stats.reduced_chi_sqr.sqrt();
    let p = points.free as f64;
    for i in (0..n).filter(|&i| used(i)) {
        let z = points.weights[i].sqrt() * out.regular[i] / s;
        out.standardized[i] = z;
        let (h, rest) = (points.leverage[i], 1.0 - points.leverage[i]);
        if rest.is_nan() || rest <= PINNED {
            continue;
        }
        let inner = z / rest.sqrt();
        out.studentized[i] = inner;
        let odds = h / rest;
        out.cook[i] = inner * inner * odds / p;
        // n - p - RI^2 is the residual sum of squares without the point, over s^2: none is left when the other points
        // lie on the curve.
        let without = dof - inner * inner;
        if dof > 1.0 && without > 1e-12 * dof {
            let outer = inner * ((dof - 1.0) / without).sqrt();
            out.deleted[i] = outer;
            out.atkinson[i] = outer.abs() * (dof / p * odds).sqrt();
        }
    }
    out
}

/// The limit of the studentized residual beyond which a point is listed as an outlier.
pub const OUTLIER_LIMIT: f64 = 2.0;

/// The rows whose studentized residual is above 2 or below -2, in row order. An empty list means "none" only without
/// [`Analysis::note`].
pub fn outliers(a: &Analysis) -> Vec<usize> {
    (0..a.studentized.len()).filter(|&i| a.studentized[i].abs() > OUTLIER_LIMIT).collect()
}

/// The lack-of-fit test: the residual sum of squares split into the scatter of repeated measurements about their mean
/// (pure error) and the distance of those means from the curve (lack of fit).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LackOfFit {
    /// Distinct X values.
    pub distinct: usize,
    pub lack_df: usize,
    pub lack_ss: f64,
    pub lack_ms: f64,
    pub pure_df: usize,
    pub pure_ss: f64,
    pub pure_ms: f64,
    pub error_df: usize,
    pub error_ss: f64,
    pub f_value: f64,
    pub prob_f: f64,
}

/// The lack-of-fit test of a fit on the independent variables `xs` (one list per variable), or why it cannot be made.
/// The degrees of freedom are `c - p` and `n - c` with `c` distinct X values and `p` free parameters. Weights: the
/// means and the sums are weighted (Argos's rule).
pub fn lack_of_fit(
    xs: &[&[f64]],
    y: &[f64],
    fitted: &[f64],
    weights: &[f64],
    free: usize,
) -> Result<LackOfFit, String> {
    let mut rows: Vec<usize> = (0..y.len()).filter(|&i| weights[i].is_finite()).collect();
    let order = |a: usize, b: usize| {
        // Adding 0 makes -0 and 0 the same X value.
        xs.iter()
            .map(|x| (x[a] + 0.0).total_cmp(&(x[b] + 0.0)))
            .find(|o| o.is_ne())
            .unwrap_or(std::cmp::Ordering::Equal)
    };
    rows.sort_by(|&a, &b| order(a, b));
    let groups: Vec<&[usize]> = rows.chunk_by(|&a, &b| order(a, b).is_eq()).collect();
    let (n, c) = (rows.len(), groups.len());
    if c == n {
        let what = if xs.len() == 1 { "X value" } else { "combination of X values" };
        return Err(format!("the lack-of-fit test needs repeated measurements: no {what} occurs more than once"));
    }
    if c <= free {
        return Err(format!(
            "the lack-of-fit test needs more distinct X values than parameters ({c} X values, {free} parameters)"
        ));
    }
    let (mut lack_ss, mut pure_ss) = (0.0, 0.0);
    let mut size = 0.0f64;
    for g in &groups {
        let w: f64 = g.iter().map(|&i| weights[i]).sum();
        // The mean as a distance from the first value, which keeps the digits of a large offset.
        let mean = y[g[0]] + g.iter().map(|&i| weights[i] * (y[i] - y[g[0]])).sum::<f64>() / w;
        pure_ss += g.iter().map(|&i| weights[i] * (y[i] - mean).powi(2)).sum::<f64>();
        lack_ss += w * (mean - fitted[g[0]]).powi(2);
        size += g.iter().map(|&i| weights[i] * y[i] * y[i]).sum::<f64>();
    }
    // Means that lie on the curve but for rounding have no distance from it.
    let noise = (ROUNDING * ROUNDING) * size;
    if lack_ss <= noise {
        lack_ss = 0.0;
    }
    let (lack_df, pure_df) = (c - free, n - c);
    let (lack_ms, pure_ms) = (lack_ss / lack_df as f64, pure_ss / pure_df as f64);
    if pure_ss <= noise {
        return Err("the lack-of-fit test needs scatter: repeated measurements at the same X are all equal".into());
    }
    let f_value = lack_ms / pure_ms;
    Ok(LackOfFit {
        distinct: c,
        lack_df,
        lack_ss,
        lack_ms,
        pure_df,
        pure_ss,
        pure_ms,
        error_df: lack_df + pure_df,
        error_ss: lack_ss + pure_ss,
        f_value,
        prob_f: f_upper_p(f_value, lack_df, pure_df),
    })
}

/// A normal probability plot of residuals.
#[derive(Debug, Clone, PartialEq)]
pub struct NormalPlot {
    /// The residuals in increasing order.
    pub ordered: Vec<f64>,
    /// Their percentiles `100 (i - 3/8) / (n + 1/4)`.
    pub percent: Vec<f64>,
}

/// The points of a normal probability plot; missing values are left out.
pub fn normal_plot(residuals: &[f64]) -> NormalPlot {
    let mut ordered: Vec<f64> = residuals.iter().copied().filter(|v| v.is_finite()).collect();
    ordered.sort_by(f64::total_cmp);
    let n = ordered.len() as f64;
    let percent = (0..ordered.len()).map(|i| 100.0 * (i as f64 + 1.0 - 0.375) / (n + 0.25)).collect();
    NormalPlot { ordered, percent }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The relative error that `derivative` states and the true one, against the exact `want`.
    fn errors(p: f64, x: &[f64], f: impl Fn(f64, f64) -> f64, want: impl Fn(f64) -> f64) -> (f64, f64) {
        let at = |v: f64| x.iter().map(|x| f(v, *x)).collect::<Vec<f64>>();
        let (got, stated) = derivative(p, &at(p), at);
        (stated, gap(&got, &x.iter().map(|x| want(*x)).collect::<Vec<f64>>()))
    }

    #[test]
    fn a_linear_parameter_has_a_derivative_with_all_digits() {
        let x: Vec<f64> = (2000..2015).map(f64::from).collect();
        // Large terms that cancel, one parameter near 0 and one at 0.
        for p in [-3e-3, 1e-12, 0.0] {
            let (stated, real) = errors(p, &x, |c, x| 2.4e7 - 1.2e4 * x + c * x * x * x, |x| x * x * x);
            assert!(stated < 1e-14 && real < 1e-14, "{p}: {stated:e} {real:e}");
        }
    }

    #[test]
    fn a_peak_that_is_flat_far_away_keeps_the_derivative_of_a_short_step() {
        let x: Vec<f64> = (-20..=20).map(|i| 1e3 + f64::from(i) / 10.0).collect();
        let peak = |c: f64, x: f64| (-0.5 * (x - c).powi(2)).exp();
        let (stated, real) = errors(1e3, &x, peak, |x| peak(1e3, x) * (x - 1e3));
        assert!(stated < 1e-6 && real < 1e-6, "{stated:e} {real:e}");
    }
}
