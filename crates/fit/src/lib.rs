//! Curve fitting for Argos: linear and polynomial regression, nonlinear least squares
//! (Levenberg-Marquardt) with bounds and fixed parameters, a library of built-in fit functions,
//! user-defined functions and import of Origin `.FDF` fit definitions.
//!
//! Every fit returns the same [`FitReport`]: parameter values with standard errors, t-values and
//! confidence limits, goodness-of-fit statistics, an analysis-of-variance table where Origin shows
//! one, and the fitted curve with its residuals. The numbers follow what Origin reports for
//! the same input; the rules are in `docs/spec/fitting.md` and `docs/spec/fitting-linear.md`, and
//! the tests compare against numbers produced by the installed Origin (see `tools/origin-ref/`).
//!
//! Missing values (NaN) in x, y or the weights drop that point from the fit.

pub mod bands;
mod choose;
pub mod compare;
pub mod compare_data;
mod derivative;
pub mod dist;
pub mod fdf;
pub mod find_xy;
pub mod global;
pub mod implicit;
pub mod library;
pub mod linear;
pub mod multi;
pub mod multipeak;
pub mod nlsf;
pub mod odr;
pub mod peak_properties;
pub mod peak_shapes;
pub mod report;
pub mod residuals;
mod rounding;
pub mod rout;
pub mod simsurface;
pub mod simulate;
mod start;
pub mod subset;
pub mod surface;
pub mod xerr;

pub use bands::Bands;
pub use report::{Anova, FitError, FitReport, FitStatus, Parameter, Statistics, Weighting};
