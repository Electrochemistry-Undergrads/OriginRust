//! Weibull Fit (Statistics > Survival Analysis > Weibull Fit): the two-parameter Weibull distribution fitted to
//! right-censored times by maximum likelihood, with standard errors and confidence limits. OriginLab's published
//! "Weibull Fit" pages give the likelihood; the parameterisation of the report (intercept `ln scale`, extreme
//! value scale `1 / shape`, limits) follows the relations between the numbers printed in its tutorial
//! (`docs/spec/statistics.md` section 20.5). Not measured in Origin.
//!
//! With `w = ln t`, intercept `mu` and scale `s`, `z = (w - mu) / s` has the smallest extreme value distribution. A
//! failure adds `z - e^z - ln s` to the log-likelihood (of `ln t`), a censored case `-e^z`. The information matrix
//! at the maximum is `[[r, S1], [S1, r + S2]] / s^2` with `r` the failures, `S1 = sum z e^z` and `S2 = sum z^2 e^z`
//! over all cases.

use statrs::distribution::{ContinuousCDF, Normal};

use crate::lifedata::{LifeDist, LifeError, fit_right_censored};

/// An estimate with its standard error and confidence limits.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Estimate {
    pub value: f64,
    pub se: f64,
    pub lower: f64,
    pub upper: f64,
}

/// The result of [`weibull_fit`].
#[derive(Debug, Clone, PartialEq)]
pub struct WeibullFit {
    pub n: usize,
    pub failures: usize,
    /// `ln` of the Weibull scale.
    pub intercept: Estimate,
    /// The scale of `ln t`, one over the Weibull shape.
    pub scale: Estimate,
    pub weibull_scale: Estimate,
    pub weibull_shape: Estimate,
    /// Covariance matrix of (intercept, scale).
    pub covariance: [[f64; 2]; 2],
    /// Log-likelihood of `ln t`.
    pub log_likelihood: f64,
    /// Smallest and largest time.
    pub range: (f64, f64),
    z: f64,
}

impl WeibullFit {
    /// The survival function at `t > 0` with its confidence limits (from those of `ln(-ln S)`).
    pub fn survival(&self, t: f64) -> (f64, f64, f64) {
        let s = self.scale.value;
        let u = (t.ln() - self.intercept.value) / s;
        let c = &self.covariance;
        let var = (c[0][0] + u * u * c[1][1] + 2.0 * u * c[0][1]) / (s * s);
        let half = self.z * var.max(0.0).sqrt();
        let at = |u: f64| (-u.exp()).exp();
        (at(u), at(u + half), at(u - half))
    }

    /// The hazard `f(t) / S(t)`.
    pub fn hazard(&self, t: f64) -> f64 {
        let (shape, scale) = (self.weibull_shape.value, self.weibull_scale.value);
        shape / scale * (t / scale).powf(shape - 1.0)
    }
}

/// Fits the Weibull distribution to `times` (above 0), `censored[i]` marking a right-censored case; `confidence` in
/// percent.
pub fn weibull_fit(times: &[f64], censored: &[bool], confidence: f64) -> Result<WeibullFit, LifeError> {
    let fit = fit_right_censored(times, censored, LifeDist::Weibull)?;
    let (shape, lambda) = (fit.params[0], fit.params[1]);
    let (mu, s) = (lambda.ln(), 1.0 / shape);
    let (mut s1, mut s2, mut ll) = (0.0, 0.0, 0.0);
    let (mut lo, mut hi) = (f64::INFINITY, 0.0f64);
    for (&t, &c) in times.iter().zip(censored).filter(|(t, _)| t.is_finite()) {
        let w = (t.ln() - mu) / s;
        let e = w.exp();
        s1 += w * e;
        s2 += w * w * e;
        ll += if c { -e } else { w - e - s.ln() };
        lo = lo.min(t);
        hi = hi.max(t);
    }
    let r = fit.failures as f64;
    let det = r * (r + s2) - s1 * s1;
    if det <= 0.0 || !det.is_finite() {
        return Err(LifeError::NoConvergence);
    }
    let f = s * s / det;
    let covariance = [[f * (r + s2), -f * s1], [-f * s1, f * r]];
    let z = Normal::new(0.0, 1.0).expect("the standard normal").inverse_cdf(0.5 + confidence / 200.0);
    let (se_mu, se_s) = (covariance[0][0].sqrt(), covariance[1][1].sqrt());
    // Limits on the log scale for the positive parameters, symmetric ones for the intercept.
    let intercept = Estimate { value: mu, se: se_mu, lower: mu - z * se_mu, upper: mu + z * se_mu };
    let factor = (z * se_s / s).exp();
    let scale = Estimate { value: s, se: se_s, lower: s / factor, upper: s * factor };
    let weibull_scale =
        Estimate { value: lambda, se: lambda * se_mu, lower: intercept.lower.exp(), upper: intercept.upper.exp() };
    let weibull_shape =
        Estimate { value: shape, se: se_s / (s * s), lower: 1.0 / scale.upper, upper: 1.0 / scale.lower };
    Ok(WeibullFit {
        n: fit.n,
        failures: fit.failures,
        intercept,
        scale,
        weibull_scale,
        weibull_shape,
        covariance,
        log_likelihood: ll,
        range: (lo, hi),
        z,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol * b.abs().max(1.0), "{a} vs {b}");
    }

    /// Times 3, 5, 8, 12, 15+, 21, 30+, 34, 40+, 55 (+ censored), against scipy (`docs/tasks/T797-survival-roc.md`):
    /// the maximum by Nelder-Mead, the covariance from a finite-difference Hessian of the log-likelihood.
    /// Failures tied at 5 and three cases censored at 10 still have one maximum; the reference is scipy's root of the
    /// profile score.
    #[test]
    fn tied_failures_with_later_censored_cases_have_an_estimate() {
        let t = [5.0, 5.0, 10.0, 10.0, 10.0];
        let c = [false, false, true, true, true];
        let f = weibull_fit(&t, &c, 95.0).unwrap();
        near(f.weibull_shape.value, 1.7321906250362313, 1e-9);
        near(f.weibull_scale.value, 14.044563555876572, 1e-9);
        assert!(f.intercept.se.is_finite() && f.scale.se > 0.0);
        // Nothing outlasts the failures: no maximum.
        let none = weibull_fit(&[3.0, 5.0, 5.0], &[true, false, false], 95.0);
        assert_eq!(none, Err(LifeError::NoSpread));
    }

    #[test]
    fn matches_a_scipy_fit() {
        let t = [3.0, 5.0, 8.0, 12.0, 15.0, 21.0, 30.0, 34.0, 40.0, 55.0];
        let c = [false, false, false, false, true, false, true, false, true, false];
        let f = weibull_fit(&t, &c, 95.0).unwrap();
        const REF: [f64; 6] = [
            3.453761601494908,
            0.8765466019770014,
            0.10983383688940791,
            0.0023215150530939564,
            0.07501388417157441,
            -13.294276865013606,
        ];
        near(f.intercept.value, REF[0], 1e-8);
        near(f.scale.value, REF[1], 1e-8);
        near(f.covariance[0][0], REF[2], 1e-5);
        near(f.covariance[0][1], REF[3], 1e-5);
        near(f.covariance[1][1], REF[4], 1e-5);
        near(f.log_likelihood, REF[5], 1e-10);
        // The relations of the tutorial's table.
        near(f.weibull_scale.value, f.intercept.value.exp(), 1e-12);
        near(f.weibull_scale.se, f.weibull_scale.value * f.intercept.se, 1e-12);
        near(f.weibull_shape.value, 1.0 / f.scale.value, 1e-12);
        near(f.weibull_shape.lower, 1.0 / f.scale.upper, 1e-12);
        near(f.scale.upper * f.scale.lower, f.scale.value.powi(2), 1e-12);
        let (s, lo, hi) = f.survival(20.0);
        near(s, (-(20.0 / f.weibull_scale.value).powf(f.weibull_shape.value)).exp(), 1e-12);
        assert!(0.0 < lo && lo < s && s < hi && hi < 1.0, "{lo} {s} {hi}");
    }

    /// Changing the time unit moves the intercept by ln of the factor and nothing else.
    #[test]
    fn the_unit_of_time_does_not_matter() {
        let t = [3.0, 5.0, 8.0, 12.0, 15.0, 21.0, 30.0, 34.0];
        let c = [false, false, false, false, true, false, true, false];
        let a = weibull_fit(&t, &c, 95.0).unwrap();
        let big: Vec<f64> = t.iter().map(|v| v * 1e7).collect();
        let b = weibull_fit(&big, &c, 95.0).unwrap();
        near(b.intercept.value, a.intercept.value + 1e7f64.ln(), 1e-12);
        near(b.scale.value, a.scale.value, 1e-10);
        near(b.covariance[0][0], a.covariance[0][0], 1e-9);
        near(b.covariance[0][1], a.covariance[0][1], 1e-9);
        near(b.log_likelihood, a.log_likelihood, 1e-10);
    }

    #[test]
    fn too_little_data_is_refused() {
        assert_eq!(
            weibull_fit(&[1.0, 2.0], &[false, true], 95.0),
            Err(LifeError::TooFewFailures { found: 1, needed: 2 })
        );
        assert_eq!(weibull_fit(&[2.0, 2.0], &[false, false], 95.0), Err(LifeError::NoSpread));
        assert_eq!(weibull_fit(&[0.0, 2.0], &[false, false], 95.0), Err(LifeError::NotPositive(0.0)));
    }
}
