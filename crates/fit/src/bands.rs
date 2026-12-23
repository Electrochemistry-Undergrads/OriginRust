//! Confidence and prediction bands of a fitted curve (`docs/spec/fitting-bands.md`).
//!
//! At a point `x` the fitted curve `f(x; p)` has the variance `g' C g`, where `g` is the gradient
//! of `f` with respect to the parameters and `C` their covariance matrix scaled by the reduced
//! chi-square. With `t` the two-sided Student critical value for the chosen confidence level and
//! the degrees of freedom of the fit:
//!
//! - the confidence band is `f(x) +- t sqrt(g' C g)` and holds the true curve with the chosen
//!   probability;
//! - the prediction band is `f(x) +- t sqrt(s2 + g' C g)`, with `s2` the reduced chi-square, and
//!   holds a new observation with the chosen probability.
//!
//! For a straight line this is Origin's closed form `RMSE sqrt(1/W + (x - xbar)^2 / Sxx)` (and
//! with a leading `1` under the root for the prediction band), where `W` is the sum of weights.

use crate::dist::t_critical;
use crate::nlsf::FitFunction;
use crate::report::{FitError, FitReport};
use serde::{Deserialize, Serialize};

/// Bands of one fitted curve at the given x values. All vectors have the length of `x`; a value is
/// NaN where it is undefined (no degrees of freedom, singular covariance).
#[derive(Debug, Clone, PartialEq)]
pub struct Bands {
    /// Confidence level the bands belong to, for example 0.95.
    pub level: f64,
    /// The student-t value that was used.
    pub t: f64,
    pub x: Vec<f64>,
    /// The fitted curve at `x`.
    pub fit: Vec<f64>,
    pub conf_lower: Vec<f64>,
    pub conf_upper: Vec<f64>,
    pub pred_lower: Vec<f64>,
    pub pred_upper: Vec<f64>,
}

impl Bands {
    /// Builds the bands from the curve values and the variance of the curve at every x
    /// (`g' C g`, covariance already scaled by the reduced chi-square); `s2` is the reduced
    /// chi-square, the variance of a single new observation about the curve.
    pub fn from_variances(x: &[f64], fit: &[f64], var: &[f64], s2: f64, dof: usize, level: f64) -> Bands {
        let t = t_critical(level, dof);
        let half = |extra: f64| -> Vec<f64> {
            var.iter().map(|v| if *v >= 0.0 { t * (v + extra).sqrt() } else { f64::NAN }).collect()
        };
        let conf = half(0.0);
        let pred = half(s2);
        let minus = |h: &[f64]| fit.iter().zip(h).map(|(f, h)| f - h).collect::<Vec<f64>>();
        let plus = |h: &[f64]| fit.iter().zip(h).map(|(f, h)| f + h).collect::<Vec<f64>>();
        Bands {
            level,
            t,
            x: x.to_vec(),
            fit: fit.to_vec(),
            conf_lower: minus(&conf),
            conf_upper: plus(&conf),
            pred_lower: minus(&pred),
            pred_upper: plus(&pred),
        }
    }
}

/// Bands of a nonlinear fit at the given x values. `report` is the result of
/// [`crate::nlsf::fit`] for `func`. The gradient of the model is taken by central differences.
///
/// `covariance_scaled` says whether `report.covariance` was scaled by the reduced chi-square
/// (`FitOptions::scale_errors` of `None` or `Some(true)`); the bands always use the scaled
/// covariance, so an unscaled one is multiplied by the reduced chi-square here.
pub fn nl_bands(
    func: &FitFunction,
    report: &FitReport,
    xs: &[f64],
    level: f64,
    covariance_scaled: bool,
) -> Result<Bands, FitError> {
    if !(level > 0.0 && level < 1.0) {
        return Err(FitError::Failed(format!("the confidence level must be between 0 and 1, not {level}")));
    }
    let fitted = FittedParameters::of(report, covariance_scaled);
    function_bands(func, &fitted, xs, level)
}

/// What the bands of a nonlinear fit need of its result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FittedParameters {
    #[serde(with = "missing::list")]
    pub values: Vec<f64>,
    pub fixed: Vec<bool>,
    /// Covariance of all parameters, row by row (zero for fixed ones); times `factor` it is the one scaled by the
    /// reduced chi-square.
    #[serde(with = "missing::list")]
    pub covariance: Vec<f64>,
    #[serde(with = "missing::one")]
    pub factor: f64,
    #[serde(with = "missing::one")]
    pub reduced_chi_sqr: f64,
    pub dof: usize,
}

impl FittedParameters {
    /// Taken from a report; `covariance_scaled` as for [`nl_bands`].
    pub fn of(report: &FitReport, covariance_scaled: bool) -> Self {
        let s2 = report.stats.reduced_chi_sqr;
        FittedParameters {
            values: report.params.iter().map(|q| q.value).collect(),
            fixed: report.params.iter().map(|q| q.fixed).collect(),
            covariance: report.covariance.clone(),
            factor: if covariance_scaled { 1.0 } else { s2 },
            reduced_chi_sqr: s2,
            dof: report.stats.dof,
        }
    }
}

/// The bands of `func` at the fitted parameters.
pub fn function_bands(
    func: &FitFunction,
    fitted: &FittedParameters,
    xs: &[f64],
    level: f64,
) -> Result<Bands, FitError> {
    let np = fitted.values.len();
    if fitted.covariance.len() != np * np || fitted.fixed.len() != np {
        return Err(FitError::Failed("the fit report has no covariance matrix".to_string()));
    }
    let p = &fitted.values;
    let s2 = fitted.reduced_chi_sqr;
    let fit: Vec<f64> = xs.iter().map(|&x| func.eval(p, x)).collect();
    // The gradient by parameter, then by x.
    let gradient: Vec<Vec<f64>> = (0..np)
        .map(|j| {
            if fitted.fixed[j] {
                return vec![0.0; xs.len()];
            }
            let mut q = p.clone();
            crate::derivative::central(p[j], 6e-6 * p[j].abs().max(1e-3), &fit, |v| {
                q[j] = v;
                xs.iter().map(|&x| func.eval(&q, x)).collect()
            })
        })
        .collect();
    let var: Vec<f64> = (0..xs.len())
        .map(|at| {
            let mut v = 0.0;
            for (i, gi) in gradient.iter().enumerate() {
                for (j, gj) in gradient.iter().enumerate() {
                    v += gi[at] * fitted.covariance[i * np + j] * gj[at];
                }
            }
            v * fitted.factor
        })
        .collect();
    Ok(Bands::from_variances(xs, &fit, &var, s2, fitted.dof, level))
}

/// Saved form of numbers that may be missing: JSON has no NaN, so they are written as `null`.
pub mod missing {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    fn some(v: f64) -> Option<f64> {
        v.is_finite().then_some(v)
    }

    pub mod one {
        use super::*;
        pub fn serialize<S: Serializer>(v: &f64, s: S) -> Result<S::Ok, S::Error> {
            some(*v).serialize(s)
        }
        pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
            Ok(Option::<f64>::deserialize(d)?.unwrap_or(f64::NAN))
        }
    }

    pub mod list {
        use super::*;
        pub fn serialize<S: Serializer>(v: &[f64], s: S) -> Result<S::Ok, S::Error> {
            s.collect_seq(v.iter().map(|v| some(*v)))
        }
        pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<f64>, D::Error> {
            Ok(Vec::<Option<f64>>::deserialize(d)?.into_iter().map(|v| v.unwrap_or(f64::NAN)).collect())
        }
    }
}
