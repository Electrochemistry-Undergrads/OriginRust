//! Discrete distribution fit (Binomial and Poisson) of Distribution Fit (spec section 16.1).
//!
//! Each value of a column is a number of successes out of `N` trials (`N` is the sample size, one for the whole run).
//! The estimates, limits and standard errors follow OriginLab's published help "Algorithms (Distribution Fit)",
//! not measured in Origin. Where the help leaves a choice open, Argos's choice is written at each formula.
//! The likelihood and the criteria are Argos extras.

use statrs::function::factorial::ln_factorial;

/// The two discrete families. They are kept apart from [`crate::Family`]: the probability plots and the histogram
/// curves use that enum and have no discrete form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscreteFamily {
    Binomial,
    Poisson,
}

impl DiscreteFamily {
    /// Both families, in Origin's order.
    pub const ALL: [DiscreteFamily; 2] = [DiscreteFamily::Binomial, DiscreteFamily::Poisson];

    /// The family's name as the tables and notes print it.
    pub fn name(self) -> &'static str {
        match self {
            DiscreteFamily::Binomial => "Binomial",
            DiscreteFamily::Poisson => "Poisson",
        }
    }

    /// The name of the one parameter: `Probability p` (Binomial) or `Mean lambda` (Poisson).
    pub fn param_name(self) -> &'static str {
        match self {
            DiscreteFamily::Binomial => "Probability p",
            DiscreteFamily::Poisson => "Mean lambda",
        }
    }
}

/// Why a discrete fit is not possible.
#[derive(Debug, Clone, PartialEq)]
pub enum DiscreteError {
    /// No number in the data.
    Empty,
    /// The sample size is 0: a Binomial needs at least one trial.
    NoTrials,
    /// A value that is not a whole number (a count is needed).
    NotWhole(f64),
    /// A value below zero.
    Negative(f64),
    /// A Binomial value above the sample size.
    AboveTrials { value: f64, trials: u32 },
}

impl std::fmt::Display for DiscreteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DiscreteError::Empty => write!(f, "there are no numbers to fit"),
            DiscreteError::NoTrials => write!(f, "the sample size must be at least 1"),
            DiscreteError::NotWhole(v) => {
                write!(f, "the value {v} is not a whole number; the discrete distributions need counts")
            }
            DiscreteError::Negative(v) => write!(f, "the value {v} is below zero; the counts must be 0 or more"),
            DiscreteError::AboveTrials { value, trials } => write!(
                f,
                "the value {value} is above the sample size {trials}; a Binomial count cannot be more than the trials"
            ),
        }
    }
}

/// The result of [`fit_discrete`].
#[derive(Debug, Clone, PartialEq)]
pub struct DiscreteFit {
    pub family: DiscreteFamily,
    /// The number of values `m` (missing values left out).
    pub n: usize,
    /// The sample size `N` of a Binomial (the trials of each value); 1 for the Poisson, which does not use it.
    pub trials: u32,
    /// The estimate: `p` (Binomial) or `lambda` (Poisson).
    pub estimate: f64,
    /// The 95 % lower limit of the estimate.
    pub lower: f64,
    /// The 95 % upper limit of the estimate.
    pub upper: f64,
    /// The standard error of the estimate, Origin's "SD of Estimate".
    pub se: f64,
    /// The log-likelihood at the estimate (Argos extra).
    pub log_likelihood: f64,
    /// Akaike's criterion, with one parameter (Argos extra).
    pub aic: f64,
    /// Schwarz's criterion with `m` as the sample size (Argos extra).
    pub bic: f64,
}

/// The 0.975 quantile of the normal distribution (`qnorm(0.975)`).
const Z: f64 = 1.959_963_984_540_054;

/// Fits `family` to `data`. NaN is a missing value and is left out. For the Binomial each value is a number of
/// successes out of `sample_size` trials; the Poisson ignores `sample_size`.
pub fn fit_discrete(family: DiscreteFamily, data: &[f64], sample_size: u32) -> Result<DiscreteFit, DiscreteError> {
    let values: Vec<f64> = data.iter().copied().filter(|v| !v.is_nan()).collect();
    if values.is_empty() {
        return Err(DiscreteError::Empty);
    }
    // Every value is checked, so that a refusal names the first bad one.
    for &v in &values {
        if !v.is_finite() || v.fract() != 0.0 {
            return Err(DiscreteError::NotWhole(v));
        }
        if v < 0.0 {
            return Err(DiscreteError::Negative(v));
        }
    }
    match family {
        DiscreteFamily::Binomial => {
            if sample_size == 0 {
                return Err(DiscreteError::NoTrials);
            }
            if let Some(&v) = values.iter().find(|&&v| v > sample_size as f64) {
                return Err(DiscreteError::AboveTrials { value: v, trials: sample_size });
            }
            Ok(binomial(&values, sample_size))
        }
        DiscreteFamily::Poisson => Ok(poisson(&values)),
    }
}

/// The Binomial fit: `p` is the pooled proportion of the `m` values, the limits are Wilson's score interval for
/// `n = m N` trials (the help's formula), clamped to [0, 1].
fn binomial(values: &[f64], trials: u32) -> DiscreteFit {
    let m = values.len();
    let big_n = trials as f64;
    let total: f64 = values.iter().sum();
    let n = m as f64 * big_n;
    let p = total / n;
    let z2 = Z * Z;
    let centre = p + z2 / (2.0 * n);
    let half = Z * (p * (1.0 - p) / n + z2 / (4.0 * n * n)).sqrt();
    let scale = 1.0 + z2 / n;
    // At the edges the limit is exactly the edge: rounding leaves 3e-18 or 1 - 1e-16 there.
    let lower = if total == 0.0 { 0.0 } else { ((centre - half) / scale).clamp(0.0, 1.0) };
    let upper = if total == n { 1.0 } else { ((centre + half) / scale).clamp(0.0, 1.0) };
    let se = (p * (1.0 - p) / n).sqrt();
    // The log-likelihood: sum of ln C(N, x) + x ln p + (N - x) ln(1 - p), with 0 ln 0 = 0.
    let xlog = |k: f64, q: f64| if k == 0.0 { 0.0 } else { k * q.ln() };
    let ll: f64 = values.iter().map(|&x| ln_choose(trials, x as u32) + xlog(x, p) + xlog(big_n - x, 1.0 - p)).sum();
    let k = 1.0;
    DiscreteFit {
        family: DiscreteFamily::Binomial,
        n: m,
        trials,
        estimate: p,
        lower,
        upper,
        se,
        log_likelihood: ll,
        aic: -2.0 * ll + 2.0 * k,
        bic: -2.0 * ll + k * (m as f64).ln(),
    }
}

/// The Poisson fit: `lambda` is the mean of the values. The limits are `lambda -/+ z sqrt(lambda / m)`: the help
/// prints `sqrt(lambda)`; the division by `m` is Argos's choice for the mean of `m` values (equal for one value).
/// The lower limit is not clipped at 0.
fn poisson(values: &[f64]) -> DiscreteFit {
    let m = values.len();
    let lambda = values.iter().sum::<f64>() / m as f64;
    let se = (lambda / m as f64).sqrt();
    let half = Z * se;
    // sum of x ln lambda - lambda - ln x!, with 0 ln 0 = 0 (a zero count contributes -lambda only).
    let ll: f64 = values
        .iter()
        .map(|&x| {
            let log_term = if x == 0.0 { 0.0 } else { x * lambda.ln() };
            log_term - lambda - ln_factorial(x as u64)
        })
        .sum();
    let k = 1.0;
    DiscreteFit {
        family: DiscreteFamily::Poisson,
        n: m,
        trials: 1,
        estimate: lambda,
        lower: lambda - half,
        upper: lambda + half,
        se,
        log_likelihood: ll,
        aic: -2.0 * ll + 2.0 * k,
        bic: -2.0 * ll + k * (m as f64).ln(),
    }
}

/// `ln C(n, k)` for whole numbers with `k <= n`.
fn ln_choose(n: u32, k: u32) -> f64 {
    ln_factorial(n as u64) - ln_factorial(k as u64) - ln_factorial((n - k) as u64)
}
