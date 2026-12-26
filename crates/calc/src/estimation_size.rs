//! Sample size for estimation (T770, Origin's Statistics > Power and Sample Size > Sample Size for Estimation): the
//! margin of error of a confidence interval for a sample size, and the smallest sample whose margin of error is not
//! above a wanted one.
//!
//! OriginLab's page describes the inputs and prints no formula. Argos takes the exact intervals of the statistics it
//! reports elsewhere, around the planning value typed in (`g` is the share of the error in a tail, `(1 - level) / 2`
//! two-sided and `1 - level` for a bound):
//!
//! - **normal mean**, standard deviation `s`: `t(1 - g, n - 1) s / sqrt n`, or `z(1 - g) s / sqrt n` when the
//!   standard deviation is known;
//! - **normal standard deviation** `s`: limits `s sqrt((n - 1) / chi2(1 - g, n - 1))` and `s sqrt((n - 1) / chi2(g, n -
//!   1))`; the **variance** the squares of these factors;
//! - **proportion** `p`: the Clopper-Pearson limits with `x = n p` successes, which need not be whole: the `g` point of
//!   Beta(x, n - x + 1) and the `1 - g` point of Beta(x + 1, n - x);
//! - **Poisson rate** `l` of `n` observations with exposure `T` (the mean is the rate with `T = 1`): the limits `chi2(g,
//!   2x) / (2 n T)` and `chi2(1 - g, 2x + 2) / (2 n T)` with `x = n T l`.
//!
//! The margin is the distance from the planning value to the limit. Only the mean has equal margins on both sides; the
//! margin of error of a two-sided interval is the larger one. The sample size is the smallest whole number whose margin
//! does not exceed the wanted one (from 1 up; from 2 where the degrees of freedom are `n - 1`).

use crate::power::t_upper_point;
use crate::tails::{beta_point, chi2_point};
use statrs::distribution::{ContinuousCDF, Normal};

/// The parameter to estimate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstimatedParameter {
    /// The mean of a normal population; the planning value is the standard deviation.
    Mean {
        /// The standard deviation is known (normal instead of Student quantiles).
        sd_known: bool,
    },
    StandardDeviation,
    Variance,
    Proportion,
    PoissonRate,
    PoissonMean,
}

/// Which limits the interval has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntervalSide {
    TwoSided,
    /// A lower confidence bound only.
    LowerBound,
    /// An upper confidence bound only.
    UpperBound,
}

/// What to estimate and how surely.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EstimationPlan {
    pub parameter: EstimatedParameter,
    /// The planning value: the standard deviation, variance, proportion, rate or mean expected.
    pub value: f64,
    /// Confidence level, 0 to 1.
    pub level: f64,
    pub side: IntervalSide,
    /// Exposure of one observation (Poisson rate only).
    pub exposure: f64,
}

/// Why a margin or a sample size could not be computed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EstimationError {
    BadValue,
    BadProportion,
    BadLevel,
    /// A one-sided bound of less than 50 % would lie on the wrong side of the estimate.
    BoundLevel,
    BadExposure,
    /// The expected count of a Poisson parameter is not a number the computer can hold.
    BadCount,
    /// A sample size that is not a whole number or is below the smallest one.
    BadSize {
        smallest: f64,
    },
    BadMargin,
    TooLarge {
        limit: f64,
    },
}

impl std::fmt::Display for EstimationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EstimationError::BadValue => write!(f, "the value of the parameter must be above 0"),
            EstimationError::BadProportion => write!(f, "the proportion must lie between 0 and 1"),
            EstimationError::BadLevel => write!(f, "the confidence level must lie between 0 and 100 %"),
            EstimationError::BoundLevel => write!(f, "a confidence bound needs a confidence level of at least 50 %"),
            EstimationError::BadExposure => write!(f, "the exposure must be above 0"),
            EstimationError::BadCount => {
                write!(
                    f,
                    "the expected count (value x exposure x sample size) is too small or too large to compute with"
                )
            }
            EstimationError::BadSize { smallest } => {
                write!(f, "the sample sizes must be whole numbers of at least {smallest}")
            }
            EstimationError::BadMargin => write!(f, "the margins of error must be above 0"),
            EstimationError::TooLarge { limit } => {
                write!(f, "this needs a sample of more than {limit:.0} observations, the largest Argos computes")
            }
        }
    }
}

/// The largest sample size a margin is computed for, and searched up to. The margins keep eight digits up to there, for
/// any expected count of a Poisson parameter; those of a proportion take longer the larger the sample is.
pub const MAX_ESTIMATION_SIZE: f64 = 1e7;

impl EstimationPlan {
    /// The smallest sample the interval exists for.
    pub fn smallest(&self) -> f64 {
        match self.parameter {
            EstimatedParameter::Mean { sd_known: false }
            | EstimatedParameter::StandardDeviation
            | EstimatedParameter::Variance => 2.0,
            _ => 1.0,
        }
    }

    fn check(&self) -> Result<(), EstimationError> {
        if !(self.value > 0.0 && self.value.is_finite()) {
            return Err(EstimationError::BadValue);
        }
        if self.parameter == EstimatedParameter::Proportion && self.value >= 1.0 {
            return Err(EstimationError::BadProportion);
        }
        if !(self.level > 0.0 && self.level < 1.0) {
            return Err(EstimationError::BadLevel);
        }
        if self.side != IntervalSide::TwoSided && self.level < 0.5 {
            return Err(EstimationError::BoundLevel);
        }
        if self.parameter == EstimatedParameter::PoissonRate && !(self.exposure > 0.0 && self.exposure.is_finite()) {
            return Err(EstimationError::BadExposure);
        }
        Ok(())
    }

    /// The distances from the planning value down to the lower limit and up to the upper limit; NaN for a limit the
    /// interval does not have. `n` is a whole number of at least [`EstimationPlan::smallest`].
    pub fn margins(&self, n: f64) -> Result<(f64, f64), EstimationError> {
        self.check()?;
        if n.is_nan() || n.fract() != 0.0 || n < self.smallest() {
            return Err(EstimationError::BadSize { smallest: self.smallest() });
        }
        if n > MAX_ESTIMATION_SIZE {
            return Err(EstimationError::TooLarge { limit: MAX_ESTIMATION_SIZE });
        }
        let g = if self.side == IntervalSide::TwoSided { (1.0 - self.level) / 2.0 } else { 1.0 - self.level };
        let v = self.value;
        let (lower, upper): (Box<dyn Fn() -> f64>, Box<dyn Fn() -> f64>) = match self.parameter {
            EstimatedParameter::Mean { sd_known } => {
                let q = if sd_known {
                    -Normal::new(0.0, 1.0).expect("standard normal").inverse_cdf(g)
                } else {
                    t_upper_point(g, n - 1.0).expect("df > 0")
                };
                let m = q * v / n.sqrt();
                (Box::new(move || m), Box::new(move || m))
            }
            EstimatedParameter::StandardDeviation => {
                let df = n - 1.0;
                // 1 - sqrt(df / point), without the difference of two nearly equal numbers for large samples.
                let share = move |p: f64| {
                    let (point, excess) = chi2_point(df, p);
                    v * excess / point / ((df / point).sqrt() + 1.0)
                };
                (Box::new(move || share(1.0 - g)), Box::new(move || -share(g)))
            }
            EstimatedParameter::Variance => {
                let df = n - 1.0;
                let share = move |p: f64| {
                    let (point, excess) = chi2_point(df, p);
                    v * excess / point
                };
                (Box::new(move || share(1.0 - g)), Box::new(move || -share(g)))
            }
            EstimatedParameter::Proportion => {
                let x = n * v;
                (
                    Box::new(move || v - beta_point(x, n - x + 1.0, g)),
                    // The mirror image keeps the digits of a proportion next to 1.
                    Box::new(move || {
                        if v > 0.5 {
                            (1.0 - v) - beta_point(n - x, x + 1.0, g)
                        } else {
                            beta_point(x + 1.0, n - x, 1.0 - g) - v
                        }
                    }),
                )
            }
            EstimatedParameter::PoissonRate | EstimatedParameter::PoissonMean => {
                let units = if self.parameter == EstimatedParameter::PoissonRate { n * self.exposure } else { n };
                let x = units * v;
                if !(units.is_normal() && x.is_normal() && (2.0 * units).is_finite() && (2.0 * x).is_finite()) {
                    return Err(EstimationError::BadCount);
                }
                (
                    Box::new(move || -chi2_point(2.0 * x, g).1 / (2.0 * units)),
                    Box::new(move || (chi2_point(2.0 * x + 2.0, 1.0 - g).1 + 2.0) / (2.0 * units)),
                )
            }
        };
        Ok(match self.side {
            IntervalSide::TwoSided => (lower(), upper()),
            IntervalSide::LowerBound => (lower(), f64::NAN),
            IntervalSide::UpperBound => (f64::NAN, upper()),
        })
    }

    /// The margin of error: the larger of the margins the interval has.
    pub fn margin(&self, n: f64) -> Result<f64, EstimationError> {
        self.margins(n).map(|(l, u)| l.max(u))
    }

    /// The smallest sample whose margin of error is at most `margin`.
    pub fn sample_size(&self, margin: f64) -> Result<f64, EstimationError> {
        self.check()?;
        if !(margin > 0.0 && margin.is_finite()) {
            return Err(EstimationError::BadMargin);
        }
        let first = self.smallest();
        let fits = |n: f64| self.margin(n).map(|m| m <= margin);
        if fits(first)? {
            return Ok(first);
        }
        let (mut lo, mut hi) = (first, first * 2.0);
        while !fits(hi)? {
            if hi >= MAX_ESTIMATION_SIZE {
                return Err(EstimationError::TooLarge { limit: MAX_ESTIMATION_SIZE });
            }
            lo = hi;
            hi = (hi * 2.0).min(MAX_ESTIMATION_SIZE);
        }
        while hi - lo > 1.0 {
            let mid = ((lo + hi) / 2.0).floor();
            if fits(mid)? {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        Ok(hi)
    }
}
