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
    /// Its leverage, NaN where the point was left out.
    pub leverage: Vec<f64>,
    /// Free parameters.
    pub free: usize,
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

/// A direction of the design whose part outside the others is below this fraction of its length counts as dependent on
/// them. The derivatives of a nonlinear model are numeric and carry about 1e-9 of noise.
const DEPENDENT: f64 = 1e-8;

/// The leverages of a least-squares fit whose design matrix has these columns (one per free parameter, one entry per
/// input row). A row with a NaN weight or derivative was left out and gets NaN.
///
/// The columns are orthogonalised (Gram-Schmidt with column exchange, every projection done twice); a column that the
/// others already span adds nothing, so an over-parameterised model still gets its leverages.
pub fn leverages(columns: &[Vec<f64>], weights: &[f64]) -> Vec<f64> {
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
        if length <= DEPENDENT {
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
    for (&i, h) in rows.iter().zip(&h) {
        out[i] = h.min(1.0);
    }
    out
}

fn norm(v: &[f64]) -> f64 {
    v.iter().map(|x| x * x).sum::<f64>().sqrt()
}

/// Takes the part along the unit vector `q` out of `v`.
fn remove(v: &mut [f64], q: &[f64]) {
    let part: f64 = v.iter().zip(q).map(|(a, b)| a * b).sum();
    v.iter_mut().zip(q).for_each(|(a, b)| *a -= part * b);
}

/// The derivatives of a nonlinear model at the fitted parameters, one column per free parameter.
fn derivatives(func: &FitFunction, report: &FitReport, x: &[f64]) -> Vec<(usize, Vec<f64>)> {
    let p: Vec<f64> = report.params.iter().map(|q| q.value).collect();
    let f0: Vec<f64> = x.iter().map(|&x| func.eval(&p, x)).collect();
    (0..p.len())
        .filter(|&j| !report.params[j].fixed)
        .map(|j| {
            let mut q = p.clone();
            let column = crate::derivative::central(p[j], 6e-6 * p[j].abs().max(1e-3), &f0, |v| {
                q[j] = v;
                x.iter().map(|&x| func.eval(&q, x)).collect()
            });
            (j, column)
        })
        .collect()
}

/// The points of a nonlinear fit.
pub fn function_points(func: &FitFunction, report: &FitReport, x: &[f64], weights: Vec<f64>) -> FitPoints {
    let columns: Vec<Vec<f64>> = derivatives(func, report, &only(x, &weights)).into_iter().map(|c| c.1).collect();
    FitPoints { leverage: leverages(&columns, &weights), free: columns.len(), weights }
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
    let mut start = 0;
    for ((report, set), w) in reports.iter().zip(sets).zip(weights) {
        for (j, part) in derivatives(func, report, &only(&set.x, w)) {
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
    let h = leverages(&columns, &all);
    let mut start = 0;
    weights
        .iter()
        .map(|w| {
            let leverage = h[start..start + w.len()].to_vec();
            start += w.len();
            FitPoints { weights: w.clone(), leverage, free }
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
    /// Why the transformed residuals are all missing, when they are.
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
    if largest <= ROUNDING * size {
        out.note = Some(
            "the curve goes through every point (the residuals are only rounding), so standardized and studentized \
             residuals are not defined"
                .into(),
        );
        return out;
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

/// The rows whose studentized residual is above 2 or below -2, in row order.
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
    let (lack_df, pure_df) = (c - free, n - c);
    let (lack_ms, pure_ms) = (lack_ss / lack_df as f64, pure_ss / pure_df as f64);
    if pure_ss <= (ROUNDING * ROUNDING) * size {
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
