//! Nonlinear least squares (Levenberg-Marquardt) with bounds and fixed parameters.
//! See `docs/spec/fitting.md`.
//!
//! A [`FitFunction`] describes the model: parameter names, a formula in the `argos-expr`
//! language or a Rust closure, an optional routine that guesses starting values from the data,
//! and for each parameter an optional lower and upper bound and a "fixed" flag. [`fit`] minimises
//! the (weighted) sum of squared residuals and returns the shared [`FitReport`].
//!
//! Numerical details that matter for matching Origin:
//! - The covariance matrix of the parameters is `(J' W J)^-1`, multiplied by the reduced
//!   chi-square when errors are scaled (Origin's default, also for weighted fits).
//! - A parameter sitting on a bound stays a free parameter in the statistics (it counts in the
//!   degrees of freedom and gets a standard error); a warning names it.
//! - Points with a missing x, y or weight are dropped.

use std::cell::{Cell, RefCell};
use std::sync::Arc;

use argos_expr::{Curve, Expr, Host, Read};
use nalgebra::{DMatrix, DVector};

use crate::choose::Starts;
use crate::dist::{f_upper_p, t_critical, t_two_sided_p};
use crate::report::{Anova, FitError, FitReport, FitStatus, Parameter, Statistics, Weighting};
use crate::rounding::{above, coefficient, mean_and_spread, rounding_ss};

/// A model evaluated by Rust code: `(parameter values, x) -> y`.
pub type ModelFn = Arc<dyn Fn(&[f64], f64) -> f64 + Send + Sync>;

/// Guesses starting parameter values from the data: `(x, y) -> one value per parameter`. The
/// data passed in have the missing points already removed. A NaN in the result means "no
/// guess; use 1".
pub type InitFn = Arc<dyn Fn(&[f64], &[f64]) -> Vec<f64> + Send + Sync>;

/// Like [`ModelFn`] for a surface `z = f(x, y)`: `(parameter values, x, y) -> z`.
pub type ModelFn2 = Arc<dyn Fn(&[f64], f64, f64) -> f64 + Send + Sync>;

/// Guesses starting values of a surface fit: `(x, y, z) -> one value per parameter`.
pub type InitFn2 = Arc<dyn Fn(&[f64], &[f64], &[f64]) -> Vec<f64> + Send + Sync>;

/// How the model is computed.
#[derive(Clone)]
pub enum Model {
    /// A formula in the expression language. The parameters and the independent variable are
    /// variables of the formula.
    Formula(Expr),
    /// Rust code.
    Closure(ModelFn),
    /// Rust code of a function of two independent variables.
    Closure2(ModelFn2),
    /// Several datasets as one problem ([`crate::global`]); x is the position in the stacked points.
    Stacked(Arc<crate::global::Stacked>),
}

/// The curve of a formula at the points of a fit, in parts that are computed at the same time when there are many points.
pub(crate) struct CurveParts(Vec<Curve>);

impl CurveParts {
    /// See [`Curve::values`].
    pub(crate) fn values(&mut self, params: &[f64]) -> Vec<f64> {
        on_threads(self.0.iter_mut().collect(), |part| part.values(params))
    }
}

/// How many of `points` one thread computes: at least `fewest`, as starting a thread takes longer than those.
fn share(points: usize, fewest: usize) -> usize {
    // Asked once: on Linux the answer is read from files, which takes longer than many a calculation.
    static THREADS: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    let threads = *THREADS.get_or_init(|| std::thread::available_parallelism().map_or(1, |n| n.get()).min(8));
    points.div_ceil((points / fewest).clamp(1, threads)).max(1)
}

/// `run` for each of `parts`, the first on this thread and every other one on a thread of its own; the results in order.
fn on_threads<T: Send>(parts: Vec<T>, run: impl Fn(T) -> Vec<f64> + Sync) -> Vec<f64> {
    let mut parts = parts.into_iter();
    let Some(first) = parts.next() else { return Vec::new() };
    std::thread::scope(|scope| {
        let run = &run;
        let others: Vec<_> = parts.map(|part| scope.spawn(move || run(part))).collect();
        let mut all = run(first);
        for other in others {
            all.extend(other.join().unwrap_or_else(|panic| std::panic::resume_unwind(panic)));
        }
        all
    })
}

/// One parameter of a [`FitFunction`] with its constraints.
#[derive(Debug, Clone, PartialEq)]
pub struct ParamSpec {
    pub name: String,
    /// Starting value. NaN means "use the function's initial-guess routine, else 1".
    pub initial: f64,
    pub lower: Option<f64>,
    pub upper: Option<f64>,
    /// Held at `initial` and not fitted.
    pub fixed: bool,
}

impl ParamSpec {
    /// A free, unbounded parameter without a starting value.
    pub fn new(name: &str) -> Self {
        ParamSpec { name: name.to_string(), initial: f64::NAN, lower: None, upper: None, fixed: false }
    }
}

/// Checks parameter names of a user-written function: none may repeat (names are case
/// sensitive, as in the expression language), none may equal the independent variable, and none
/// may be a constant of the expression language (`pi` and `e`, in any case), because the
/// formula would read the constant and the parameter would never be used.
pub fn check_param_names<'a>(x_name: &str, names: impl IntoIterator<Item = &'a str>) -> Result<(), String> {
    let mut seen: Vec<&str> = Vec::new();
    for n in names {
        if n == x_name {
            return Err(format!("the parameter '{n}' has the same name as the independent variable"));
        }
        if n.eq_ignore_ascii_case("pi") || n.eq_ignore_ascii_case("e") {
            return Err(format!(
                "'{n}' cannot be a parameter name: the formula language reads it as the constant {}",
                if n.eq_ignore_ascii_case("pi") { "pi" } else { "e" }
            ));
        }
        if seen.contains(&n) {
            return Err(format!("the parameter name '{n}' is used twice"));
        }
        seen.push(n);
    }
    Ok(())
}

/// A fit function: the model and everything known about its parameters.
#[derive(Clone)]
pub struct FitFunction {
    /// Name shown in the report, for example `Gauss` or `User defined`.
    pub name: String,
    /// The model written as mathematics, for example `y = y0 + A*exp(-x/t)`.
    pub equation: String,
    /// Name of the independent variable in the formula (`x`).
    pub x_name: String,
    pub params: Vec<ParamSpec>,
    pub model: Model,
    pub init: Option<InitFn>,
    /// Name of the second independent variable of a surface function `z = f(x, y)` (`y`);
    /// `None` for the usual one-variable functions. Such a function is fitted with [`fit_xyz`].
    pub x2_name: Option<String>,
    /// Starting values from the data of a surface fit; used instead of `init`.
    pub init2: Option<InitFn2>,
    /// How a library function finds its starting values; `init` must be there too (without it nothing is guessed).
    pub(crate) starts: Option<Starts>,
}

impl std::fmt::Debug for FitFunction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FitFunction")
            .field("name", &self.name)
            .field("equation", &self.equation)
            .field("params", &self.params)
            .finish_non_exhaustive()
    }
}

impl FitFunction {
    /// A user-defined function from a formula such as `y0 + A*exp(-x/t)` (the right-hand side
    /// only; a leading `y =` is accepted and removed) and its parameter names. The independent
    /// variable is `x`.
    pub fn from_formula(name: &str, formula: &str, params: &[&str]) -> Result<Self, FitError> {
        let rhs = strip_lhs(formula);
        let expr = Expr::parse(&rhs).map_err(|e| FitError::BadFunction(e.to_string()))?;
        check_param_names("x", params.iter().copied()).map_err(FitError::BadFunction)?;
        for v in expr.variables() {
            if v != "x" && !params.iter().any(|p| *p == v) {
                return Err(FitError::BadFunction(format!(
                    "the formula uses '{v}', which is neither x nor a parameter"
                )));
            }
        }
        let used = expr.variables();
        if let Some(p) = params.iter().find(|p| !used.iter().any(|v| v == *p)) {
            return Err(FitError::BadFunction(format!("the parameter '{p}' does not appear in the formula")));
        }
        Ok(FitFunction {
            name: name.to_string(),
            equation: format!("y = {rhs}"),
            x_name: "x".to_string(),
            params: params.iter().map(|p| ParamSpec::new(p)).collect(),
            model: Model::Formula(expr),
            init: None,
            x2_name: None,
            init2: None,
            starts: None,
        })
    }

    /// A surface function from a formula in `x` and `y` such as `z0 + a*x + b*y` (the right-hand
    /// side; a leading `z =` is accepted) and its parameter names. Fit it with [`fit_xyz`].
    pub fn from_formula_xy(name: &str, formula: &str, params: &[&str]) -> Result<Self, FitError> {
        Self::xy_formula(name, formula, params, false)
    }

    /// [`FitFunction::from_formula_xy`] for the built-in table: a parameter named `E` (which the
    /// formula language reads as Euler's number) is written `E__` in the formula and keeps its
    /// name `E` in the report.
    pub(crate) fn from_formula_xy_builtin(name: &str, formula: &str, params: &[&str]) -> Result<Self, FitError> {
        Self::xy_formula(name, formula, params, true)
    }

    fn xy_formula(name: &str, formula: &str, params: &[&str], builtin: bool) -> Result<Self, FitError> {
        let rhs = strip_lhs(formula);
        let expr = Expr::parse(&rhs).map_err(|e| FitError::BadFunction(e.to_string()))?;
        let checked = params.iter().copied().filter(|p| !(builtin && p.eq_ignore_ascii_case("e")));
        check_param_names("x", checked.clone()).map_err(FitError::BadFunction)?;
        check_param_names("y", checked).map_err(FitError::BadFunction)?;
        let alias = |p: &str| if builtin && p.eq_ignore_ascii_case("e") { format!("{p}__") } else { p.to_string() };
        for v in expr.variables() {
            if v != "x" && v != "y" && !params.iter().any(|p| alias(p) == v) {
                return Err(FitError::BadFunction(format!(
                    "the formula uses '{v}', which is neither x, y nor a parameter"
                )));
            }
        }
        let used = expr.variables();
        if let Some(p) = params.iter().find(|p| !used.iter().any(|v| *v == alias(p))) {
            return Err(FitError::BadFunction(format!("the parameter '{p}' does not appear in the formula")));
        }
        Ok(FitFunction {
            name: name.to_string(),
            equation: format!("z = {}", rhs.replace("E__", "E")),
            x_name: "x".to_string(),
            params: params.iter().map(|p| ParamSpec::new(p)).collect(),
            model: Model::Formula(expr),
            init: None,
            x2_name: Some("y".to_string()),
            init2: None,
            starts: None,
        })
    }

    /// A function computed by Rust code.
    pub fn from_closure(name: &str, equation: &str, params: &[&str], f: ModelFn) -> Self {
        FitFunction {
            name: name.to_string(),
            equation: equation.to_string(),
            x_name: "x".to_string(),
            params: params.iter().map(|p| ParamSpec::new(p)).collect(),
            model: Model::Closure(f),
            init: None,
            x2_name: None,
            init2: None,
            starts: None,
        }
    }

    /// Sets the starting value of a parameter (builder style). Unknown names are ignored.
    pub fn with_initial(mut self, name: &str, value: f64) -> Self {
        if let Some(p) = self.params.iter_mut().find(|p| p.name == name) {
            p.initial = value;
        }
        self
    }

    /// Sets bounds of a parameter (builder style).
    pub fn with_bounds(mut self, name: &str, lower: Option<f64>, upper: Option<f64>) -> Self {
        if let Some(p) = self.params.iter_mut().find(|p| p.name == name) {
            p.lower = lower;
            p.upper = upper;
        }
        self
    }

    /// Holds a parameter at `value` (builder style).
    pub fn with_fixed(mut self, name: &str, value: f64) -> Self {
        if let Some(p) = self.params.iter_mut().find(|p| p.name == name) {
            p.initial = value;
            p.fixed = true;
        }
        self
    }

    /// The values a fit starts from: the typed one, else that of `guess`, else 1, each within its bounds.
    pub(crate) fn start_vector(&self, guess: &[f64]) -> Vec<f64> {
        self.params
            .iter()
            .enumerate()
            .map(|(j, s)| {
                let guessed = guess.get(j).copied().filter(|g| g.is_finite()).unwrap_or(1.0);
                let v = if s.initial.is_finite() { s.initial } else { guessed };
                if s.fixed {
                    return v;
                }
                v.max(s.lower.unwrap_or(f64::NEG_INFINITY)).min(s.upper.unwrap_or(f64::INFINITY))
            })
            .collect()
    }

    /// The model value at `x` for the given parameter values (in `params` order). NaN if the
    /// formula cannot be evaluated.
    pub fn eval(&self, params: &[f64], x: f64) -> f64 {
        self.eval2(params, x, f64::NAN)
    }

    /// The model value at `(x, y)` of a surface function (`y` is ignored by a one-variable one).
    pub fn eval2(&self, params: &[f64], x: f64, y: f64) -> f64 {
        match &self.model {
            Model::Closure(f) => f(params, x),
            Model::Closure2(f) => f(params, x, y),
            Model::Stacked(s) => s.values(params, &[x])[0],
            Model::Formula(e) => {
                let host = PointHost {
                    names: &self.params,
                    vals: params,
                    x_name: &self.x_name,
                    x: Cell::new(x),
                    live: false,
                    x2_name: self.x2_name.as_deref(),
                    x2: y,
                };
                e.eval(&host).unwrap_or(f64::NAN)
            }
        }
    }

    /// Gives `run` the curve for these parameters. Quicker than [`eval`](Self::eval) for many x, because a formula is
    /// prepared only once.
    pub(crate) fn with_curve<R>(&self, params: &[f64], run: impl FnOnce(&dyn Fn(f64) -> f64) -> R) -> R {
        if let Model::Formula(e) = &self.model {
            let (x_name, x2_name) = (self.x_name.as_str(), self.x2_name.as_deref());
            let host = PointHost {
                names: &self.params,
                vals: params,
                x_name,
                x: Cell::new(f64::NAN),
                live: true,
                x2_name,
                x2: f64::NAN,
            };
            if !e.involves_text(&host)
                && let Ok(c) = e.compile(&host)
            {
                return run(&|x| {
                    host.x.set(x);
                    c.eval_row(0)
                });
            }
        }
        run(&|x| self.eval(params, x))
    }

    /// The model values at all points; `x2s` is empty for a one-variable fit.
    pub(crate) fn values(&self, params: &[f64], xs: &[f64], x2s: &[f64]) -> Vec<f64> {
        if let Model::Stacked(s) = &self.model {
            return s.values(params, xs);
        }
        if x2s.is_empty() {
            return on_threads(xs.chunks(share(xs.len(), 1024)).collect(), |xs| {
                self.with_curve(params, |curve| xs.iter().map(|&x| curve(x)).collect())
            });
        }
        xs.iter().zip(x2s).map(|(&x, &y)| self.eval2(params, x, y)).collect()
    }

    /// The formula prepared for many sets of parameters at the same points, if the model is one that can be.
    pub(crate) fn curve(&self, xs: &[f64]) -> Option<RefCell<CurveParts>> {
        let Model::Formula(e) = &self.model else { return None };
        if self.x2_name.is_some() {
            return None;
        }
        // The names mean what they do in `PointHost`.
        let read = |name: &str| {
            if name == self.x_name {
                return Some(Read::X);
            }
            let name = name.strip_suffix("__").unwrap_or(name);
            self.params.iter().position(|p| p.name == name).map(Read::Param)
        };
        let parts: Option<Vec<Curve>> = xs.chunks(share(xs.len(), 8192)).map(|xs| e.curve(xs, &read)).collect();
        parts.map(|parts| RefCell::new(CurveParts(parts)))
    }

    /// [`values`](Self::values) of a one-variable function for many sets of parameters at the same points: much quicker
    /// than one by one, with the same results.
    pub(crate) fn sampled<'s>(&'s self, xs: &'s [f64]) -> impl Fn(&[f64]) -> Vec<f64> + 's {
        let curve = self.curve(xs);
        move |p| curve.as_ref().map_or_else(|| self.values(p, xs, &[]), |c| c.borrow_mut().values(p))
    }
}

/// Removes a leading `name =` from a formula typed as an equation.
fn strip_lhs(formula: &str) -> String {
    let t = formula.trim();
    if let Some(eq) = t.find('=') {
        let (lhs, rest) = t.split_at(eq);
        let rest_ok = !rest.starts_with("==");
        let lhs_ok = !lhs.trim().is_empty()
            && lhs.trim().chars().all(|c| c.is_alphanumeric() || c == '_' || c == '(' || c == ')');
        if rest_ok && lhs_ok {
            return rest[1..].trim().to_string();
        }
    }
    t.to_string()
}

struct PointHost<'a> {
    names: &'a [ParamSpec],
    vals: &'a [f64],
    x_name: &'a str,
    x: Cell<f64>,
    /// Whether x changes while a compiled formula lives.
    live: bool,
    x2_name: Option<&'a str>,
    x2: f64,
}

impl Host for PointHost<'_> {
    fn variable(&self, name: &str) -> Option<f64> {
        if name == self.x_name {
            return Some(self.x.get());
        }
        if self.x2_name == Some(name) {
            return Some(self.x2);
        }
        let name = name.strip_suffix("__").unwrap_or(name);
        self.names.iter().position(|p| p.name == name).map(|i| self.vals[i])
    }
    fn varies(&self, name: &str) -> bool {
        self.live && name == self.x_name
    }
    fn cell(&self, _col: &argos_expr::ColumnRef, _row: usize) -> Option<f64> {
        None
    }
    fn fitting_power(&self) -> bool {
        true
    }
}

/// The iteration algorithm of a nonlinear fit (Origin's "Iteration Algorithm" box).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Algorithm {
    /// Levenberg-Marquardt (Origin's default).
    #[default]
    LevenbergMarquardt,
    /// The Nelder-Mead simplex method: no derivatives; a bound is kept by clamping every vertex.
    /// One iteration is [`SIMPLEX_STEPS_PER_ITERATION`] simplex steps. See `docs/spec/fitting.md`.
    Simplex,
    /// Orthogonal distance regression: errors in x and in y. Done by [`crate::odr::fit_odr`], for one curve
    /// `y = f(x)`; [`fit`], [`fit_xyz`] and the global fit refuse it.
    OrthogonalDistance,
}

impl Algorithm {
    pub const ALL: [Algorithm; 3] = [Algorithm::LevenbergMarquardt, Algorithm::Simplex, Algorithm::OrthogonalDistance];

    /// The name in Origin's Iteration Algorithm box.
    pub fn label(self) -> &'static str {
        match self {
            Algorithm::LevenbergMarquardt => "Levenberg Marquardt",
            Algorithm::Simplex => "Simplex",
            Algorithm::OrthogonalDistance => "Orthogonal Distance Regression",
        }
    }
}

/// Simplex steps (one reflection, expansion, contraction or shrink each) that one iteration of
/// [`Algorithm::Simplex`] makes. Origin does not document its unit; with this value the default
/// limit of 400 iterations is ample.
pub const SIMPLEX_STEPS_PER_ITERATION: usize = 10;

/// Settings of a fit. The defaults are Origin's: tolerance 1e-9, at most 400 iterations,
/// 95 % confidence limits, errors scaled by the reduced chi-square (also with instrumental weights).
#[derive(Debug, Clone)]
pub struct FitOptions {
    pub weighting: Weighting,
    pub max_iterations: usize,
    /// Convergence tolerance on the relative decrease of the (weighted) sum of squares.
    pub tolerance: f64,
    pub confidence_level: f64,
    /// Scale the covariance matrix by the reduced chi-square. `None`: on, as in Origin (also for
    /// instrumental weighting).
    pub scale_errors: Option<bool>,
    pub algorithm: Algorithm,
    /// The damping (lambda) the first iteration starts from: `None` is Origin's 1e-3 for a new fit.
    /// Give the [`FitReport::damping`] of the last one to go on with it, as Origin's NLFit window does
    /// between presses of 1 Iteration.
    pub damping: Option<f64>,
}

impl Default for FitOptions {
    fn default() -> Self {
        FitOptions {
            weighting: Weighting::None,
            max_iterations: 400,
            tolerance: 1e-9,
            confidence_level: 0.95,
            scale_errors: None,
            algorithm: Algorithm::LevenbergMarquardt,
            damping: None,
        }
    }
}

/// Fits `func` to the points `(x, y)`: runs [`Fitter`] until it converges or `max_iterations`
/// iterations were made.
pub fn fit(func: &FitFunction, x: &[f64], y: &[f64], opts: &FitOptions) -> Result<FitReport, FitError> {
    let mut f = Fitter::new(func, x, y, opts)?;
    for _ in 0..opts.max_iterations {
        if f.step().converged {
            break;
        }
    }
    Ok(f.finish())
}

/// Fits a surface function `z = f(x, y)` to the points `(x, y, z)` (three worksheet columns).
/// Points with a missing x, y, z or weight are dropped. The report lists the fitted values and
/// residuals per input row.
pub fn fit_xyz(func: &FitFunction, x: &[f64], y: &[f64], z: &[f64], opts: &FitOptions) -> Result<FitReport, FitError> {
    let mut f = Fitter::new_xyz(func, x, y, z, opts)?;
    for _ in 0..opts.max_iterations {
        if f.step().converged {
            break;
        }
    }
    Ok(f.finish())
}

/// The state after one iteration of a [`Fitter`].
#[derive(Debug, Clone, PartialEq)]
pub struct StepOutcome {
    /// Iterations made so far.
    pub iteration: usize,
    /// The (weighted) sum of squared residuals at `params`.
    pub chi2: f64,
    /// Reduced chi-square (`chi2` over the degrees of freedom); NaN with no degrees of freedom.
    pub reduced_chi2: f64,
    /// The damping factor the next iteration starts from.
    pub lambda: f64,
    /// The fit has reached its tolerance; further steps change nothing.
    pub converged: bool,
    /// Parameter values, one per parameter of the function (fixed ones included).
    pub params: Vec<f64>,
}

/// A nonlinear fit that can be advanced one Levenberg-Marquardt iteration at a time, so that a
/// dialog can show the curve move. [`fit`] is a loop over it. Bounds and fixed parameters
/// behave exactly as in [`fit`].
pub struct Fitter<'a> {
    pub(crate) func: &'a FitFunction,
    pub(crate) opts: FitOptions,
    n_all: usize,
    /// Indices of the input points that take part.
    pub(crate) used: Vec<usize>,
    pub(crate) xs: Vec<f64>,
    /// The second independent variable of a surface fit; empty for a one-variable fit.
    x2s: Vec<f64>,
    /// The formula prepared for these points.
    curve: Option<RefCell<CurveParts>>,
    pub(crate) ys: Vec<f64>,
    pub(crate) ws: Vec<f64>,
    pub(crate) sw: Vec<f64>,
    /// Indices of the free parameters.
    pub(crate) free: Vec<usize>,
    pub(crate) p: Vec<f64>,
    pub(crate) cost: f64,
    lambda: f64,
    pub(crate) iterations: usize,
    pub(crate) converged: bool,
    pub(crate) warnings: Vec<String>,
    simplex: Option<Simplex>,
}

impl<'a> Fitter<'a> {
    /// Prepares a fit: checks the function, drops invalid points and sets the starting values.
    pub fn new(func: &'a FitFunction, x: &[f64], y: &[f64], opts: &FitOptions) -> Result<Self, FitError> {
        if func.x2_name.is_some() {
            return Err(FitError::BadFunction(format!(
                "{} is a function of two variables; fit it to x, y and z columns",
                func.name
            )));
        }
        Self::build(func, x, None, y, opts)
    }

    /// Prepares a surface fit `z = f(x, y)`, like [`Fitter::new`].
    pub fn new_xyz(
        func: &'a FitFunction,
        x: &[f64],
        y: &[f64],
        z: &[f64],
        opts: &FitOptions,
    ) -> Result<Self, FitError> {
        if func.x2_name.is_none() {
            return Err(FitError::BadFunction(format!("{} is a function of one variable", func.name)));
        }
        if y.len() != x.len() {
            return Err(FitError::LengthMismatch { x: x.len(), y: y.len() });
        }
        Self::build(func, x, Some(y), z, opts)
    }

    fn build(
        func: &'a FitFunction,
        x: &[f64],
        x2: Option<&[f64]>,
        y: &[f64],
        opts: &FitOptions,
    ) -> Result<Self, FitError> {
        if x.len() != y.len() {
            return Err(FitError::LengthMismatch { x: x.len(), y: y.len() });
        }
        if opts.algorithm == Algorithm::OrthogonalDistance {
            return Err(FitError::Failed(
                "orthogonal distance regression fits one curve y = f(x) at a time; use Levenberg Marquardt for a \
                 surface or a global fit"
                    .into(),
            ));
        }
        let n_all = x.len();
        let mut warnings = Vec::new();

        for s in &func.params {
            if s.fixed && !s.initial.is_finite() {
                return Err(FitError::BadFunction(format!(
                    "parameter {} is fixed at a value that is not a finite number",
                    s.name
                )));
            }
            if s.lower.is_some_and(f64::is_nan) || s.upper.is_some_and(f64::is_nan) {
                return Err(FitError::BadFunction(format!("parameter {} has a bound that is not a number", s.name)));
            }
            if let (Some(lo), Some(hi)) = (s.lower, s.upper)
                && lo > hi
            {
                return Err(FitError::BadFunction(format!(
                    "parameter {} has its lower bound ({lo}) above its upper bound ({hi})",
                    s.name
                )));
            }
        }

        // Weights, one per input point (sqrt applied later).
        let raw_w: Vec<f64> = match &opts.weighting {
            Weighting::None => vec![1.0; n_all],
            Weighting::Instrumental(err) => {
                check_len(err.len(), n_all)?;
                // Origin 2016 (T705): a negative error weighs as its absolute value, and an error of 0 stops
                // the fit; a missing error leaves the point out (Argos's choice: Origin's fit did not run). Only
                // points that take part count: a 0 error on a masked or empty row leaves that row out as before.
                let takes_part = |i: usize| x[i].is_finite() && y[i].is_finite() && x2.is_none_or(|v| v[i].is_finite());
                if (0..n_all).any(|i| err[i] == 0.0 && takes_part(i)) {
                    return Err(FitError::Failed(
                        "instrumental weighting needs errors other than zero (the weight is 1/err^2); \
                         a point with an error of 0 cannot be weighted"
                            .to_string(),
                    ));
                }
                err.iter().map(|e| 1.0 / (e * e)).collect()
            }
            Weighting::Statistical => {
                // Same rule as the linear fits: w = 1 / |y| (Origin's result for a negative y equals
                // this), and a y of exactly zero cannot be weighted.
                if y.contains(&0.0) {
                    return Err(FitError::Failed(
                        "statistical weighting needs y different from zero (the weight is 1/|y|); \
                         a point with y = 0 cannot be weighted"
                            .to_string(),
                    ));
                }
                y.iter().map(|v| 1.0 / v.abs()).collect()
            }
            Weighting::Direct(w) => {
                check_len(w.len(), n_all)?;
                // A weight of zero means the point does not take part in the fit; it is left out
                // like a missing value so that it does not count in the degrees of freedom.
                w.iter().map(|w| if *w > 0.0 { *w } else { f64::NAN }).collect()
            }
        };
        let used: Vec<usize> = (0..n_all)
            .filter(|&i| {
                x[i].is_finite() && y[i].is_finite() && raw_w[i].is_finite() && x2.is_none_or(|v| v[i].is_finite())
            })
            .collect();
        if used.len() < n_all {
            warnings.push(format!(
                "{} point(s) with a missing or invalid x, y or weight were left out",
                n_all - used.len()
            ));
        }
        let xs: Vec<f64> = used.iter().map(|&i| x[i]).collect();
        let x2s: Vec<f64> = x2.map(|v| used.iter().map(|&i| v[i]).collect()).unwrap_or_default();
        let ys: Vec<f64> = used.iter().map(|&i| y[i]).collect();
        let ws: Vec<f64> = used.iter().map(|&i| raw_w[i]).collect();
        let sw: Vec<f64> = ws.iter().map(|w| w.sqrt()).collect();
        let n = xs.len();

        let np = func.params.len();
        let free: Vec<usize> = (0..np).filter(|&j| !func.params[j].fixed).collect();
        let nfree = free.len();
        if n < nfree || nfree == 0 && n == 0 {
            return Err(FitError::TooFewPoints { have: n, need: nfree });
        }

        // Starting values: explicit, else from the guess routine, else 1.
        let guess = match (&func.init2, &func.init) {
            _ if func.params.iter().all(|s| s.initial.is_finite()) => Vec::new(),
            (Some(f), _) if x2.is_some() => f(&xs, &x2s, &ys),
            (_, Some(f)) if x2.is_none() => match &func.starts {
                Some(s) => s.choose(func, &xs, &ys, &sw, opts),
                None => f(&xs, &ys),
            },
            _ => Vec::new(),
        };
        let p = func.start_vector(&guess);

        let cost_of = |p: &[f64]| -> f64 {
            let f = func.values(p, &xs, &x2s);
            (0..n).map(|i| sw[i] * (ys[i] - f[i])).fold(0.0, |c, r| c + r * r)
        };
        let cost = cost_of(&p);
        if !cost.is_finite() {
            if func.values(&p, &xs, &x2s).iter().all(|f| f.is_finite()) {
                return Err(FitError::Failed(
                    "the sum of squared residuals is too large to be computed (it overflows); scale the data".into(),
                ));
            }
            let (lo, hi) = crate::library::min_max(&xs);
            let far = if x2.is_none() && lo == hi {
                "; all X values are equal"
            } else if x2.is_none() && lo.abs() > hi - lo {
                "; X lies far from zero: if the function has no offset of X, subtract a constant from X"
            } else {
                ""
            };
            return Err(FitError::Failed(format!(
                "the model is not defined (gives a missing value) at the starting parameters{far}"
            )));
        }

        Ok(Fitter {
            curve: func.curve(&xs),
            func,
            opts: opts.clone(),
            n_all,
            used,
            xs,
            x2s,
            ys,
            ws,
            sw,
            free,
            p,
            cost,
            // Origin's damping: the diagonal of J'J is scaled by (1 + lambda). Lambda starts at 1e-3,
            // is divided by 10 after every step that does not raise the sum of squares and
            // multiplied by 10 after a step that does. See docs/spec/fitting.md.
            lambda: opts.damping.filter(|l| l.is_finite() && *l > 0.0).unwrap_or(INITIAL_DAMPING),
            iterations: 0,
            converged: nfree == 0,
            warnings,
            simplex: None,
        })
    }

    /// A fit of points that all take part, with `sw` the square roots of their weights, from the values `p`. `None`
    /// where the sum of squares cannot be computed. For comparing starting values.
    pub(crate) fn from_start(
        func: &'a FitFunction,
        (xs, ys, sw): (&[f64], &[f64], &[f64]),
        opts: &FitOptions,
        p: Vec<f64>,
    ) -> Option<Self> {
        let free: Vec<usize> = (0..p.len()).filter(|&j| !func.params[j].fixed).collect();
        let converged = free.is_empty();
        let mut fit = Fitter {
            curve: func.curve(xs),
            func,
            opts: FitOptions { weighting: Weighting::None, ..opts.clone() },
            n_all: xs.len(),
            used: Vec::new(),
            xs: xs.to_vec(),
            x2s: Vec::new(),
            ys: ys.to_vec(),
            ws: Vec::new(),
            sw: sw.to_vec(),
            free,
            p,
            cost: f64::NAN,
            lambda: INITIAL_DAMPING,
            iterations: 0,
            converged,
            warnings: Vec::new(),
            simplex: None,
        };
        fit.cost = fit.cost_of(&fit.p);
        fit.cost.is_finite().then_some(fit)
    }

    /// The values of the model at the points of the fit.
    fn values(&self, p: &[f64]) -> Vec<f64> {
        match &self.curve {
            Some(c) => c.borrow_mut().values(p),
            None => self.func.values(p, &self.xs, &self.x2s),
        }
    }

    fn jacobian(&self) -> (DMatrix<f64>, DVector<f64>) {
        jacobian(&|p| self.values(p), &self.p, &self.free, &self.ys, &self.sw)
    }

    fn cost_of(&self, p: &[f64]) -> f64 {
        let f = self.values(p);
        (0..f.len()).map(|i| self.sw[i] * (self.ys[i] - f[i])).fold(0.0, |c, r| c + r * r)
    }

    fn outcome(&self) -> StepOutcome {
        let dof = self.xs.len().saturating_sub(self.free.len());
        StepOutcome {
            iteration: self.iterations,
            chi2: self.cost,
            reduced_chi2: if dof > 0 { self.cost / dof as f64 } else { f64::NAN },
            lambda: self.lambda,
            converged: self.converged,
            params: self.p.clone(),
        }
    }

    /// Whether some free parameters replace each other completely at the current values, for each of the limits `least`:
    /// the part of a parameter's effect that the others leave over is then below it.
    pub(crate) fn is_dependent<const N: usize>(&self, least: [f64; N]) -> [bool; N] {
        if self.free.is_empty() {
            return [false; N];
        }
        let (jac, _) = self.jacobian();
        let a = jac.transpose() * &jac;
        least.map(|least| dependent_below(&a, &jac, least))
    }

    /// Iterations made so far, and whether the fit has converged.
    pub(crate) fn progress(&self) -> (usize, bool) {
        (self.iterations, self.converged)
    }

    /// The current sum of squares.
    pub(crate) fn cost(&self) -> f64 {
        self.cost
    }

    /// The current parameter values.
    pub fn params(&self) -> &[f64] {
        &self.p
    }

    /// Makes one iteration (a no-op once converged) and returns the state after it.
    pub fn step(&mut self) -> StepOutcome {
        if self.converged {
            return self.outcome();
        }
        if self.opts.algorithm == Algorithm::Simplex {
            return self.simplex_iteration();
        }
        let func = self.func;
        let nfree = self.free.len();
        self.iterations += 1;
        let (jac, res) = self.jacobian();
        let turned = jac.transpose();
        let g = &turned * &res;
        let a = turned * &jac;
        // Only where the step comes from `J` itself; the same for every damping.
        let unit = nearly_dependent(&a, &jac).then(|| unit_columns(&jac));
        let mut accepted = false;
        while self.lambda < 1e14 {
            let solved = if let Some(unit) = &unit {
                damped_step(unit, &res, self.lambda)
            } else {
                let mut am = a.clone();
                for k in 0..nfree {
                    am[(k, k)] += self.lambda * a[(k, k)].max(1e-300);
                }
                am.lu().solve(&g)
            };
            let step = match solved {
                Some(s) if s.iter().all(|v| v.is_finite()) => s,
                _ => {
                    self.lambda *= 10.0;
                    continue;
                }
            };
            // The whole step is computed as if no parameter were bounded; each component is
            // then cut back to its bounds. A parameter held on its bound therefore still
            // takes part in the step of the others.
            let mut pn = self.p.clone();
            for (k, &j) in self.free.iter().enumerate() {
                let mut v = self.p[j] + step[k];
                if let Some(lo) = func.params[j].lower {
                    v = v.max(lo);
                }
                if let Some(hi) = func.params[j].upper {
                    v = v.min(hi);
                }
                pn[j] = v;
            }
            let cn = self.cost_of(&pn);
            if cn.is_finite() && cn <= self.cost {
                let prev = self.cost;
                self.lambda = (self.lambda / 10.0).max(1e-15);
                self.p = pn;
                self.cost = cn;
                accepted = true;
                if prev - cn <= self.opts.tolerance * (prev + cn) || self.cost == 0.0 {
                    self.converged = true;
                }
                break;
            }
            self.lambda *= 10.0;
        }
        if !accepted {
            // No step can lower the sum of squares any more: at the minimum to machine precision.
            self.converged = true;
        }
        self.outcome()
    }

    /// One iteration of the simplex algorithm: [`SIMPLEX_STEPS_PER_ITERATION`] Nelder-Mead steps.
    fn simplex_iteration(&mut self) -> StepOutcome {
        self.iterations += 1;
        if self.simplex.is_none() {
            let base: Vec<f64> = self.free.iter().map(|&j| self.p[j]).collect();
            self.simplex = Some(self.new_simplex(&base, self.cost));
        }
        let mut sx = self.simplex.take().expect("built above");
        for _ in 0..SIMPLEX_STEPS_PER_ITERATION {
            if !self.simplex_step(&mut sx) {
                // The simplex has collapsed onto a point. Start again from the best vertex; when
                // that no longer lowers the sum of squares the fit has converged.
                let best = sx.f[sx.order[0]];
                let improved = sx.last_restart.is_none_or(|prev| prev - best > SIMPLEX_RESTART_GAIN * best.abs());
                if !improved || best == 0.0 {
                    self.converged = true;
                    break;
                }
                let base = sx.pts[sx.order[0]].clone();
                sx = self.new_simplex(&base, best);
                sx.last_restart = Some(best);
            }
        }
        let b = sx.order[0];
        for (k, &j) in self.free.iter().enumerate() {
            self.p[j] = sx.pts[b][k];
        }
        self.cost = sx.f[b];
        self.simplex = Some(sx);
        self.outcome()
    }

    fn clamp_free(&self, v: &mut [f64]) {
        for (k, &j) in self.free.iter().enumerate() {
            if let Some(lo) = self.func.params[j].lower {
                v[k] = v[k].max(lo);
            }
            if let Some(hi) = self.func.params[j].upper {
                v[k] = v[k].min(hi);
            }
        }
    }

    fn cost_free(&self, v: &[f64]) -> f64 {
        let mut p = self.p.clone();
        for (k, &j) in self.free.iter().enumerate() {
            p[j] = v[k];
        }
        let c = self.cost_of(&p);
        if c.is_finite() { c } else { f64::INFINITY }
    }

    /// A simplex around `base` (whose cost is `base_cost`): one vertex moved by 20 % along each
    /// axis (inwards when that axis is held on a bound).
    fn new_simplex(&self, base: &[f64], base_cost: f64) -> Simplex {
        let n = base.len();
        let mut pts = vec![base.to_vec()];
        let mut f = vec![base_cost];
        for k in 0..n {
            let mut v = base.to_vec();
            let h = if base[k] != 0.0 { SIMPLEX_INIT_STEP * base[k].abs() } else { 0.00025 };
            v[k] += h;
            self.clamp_free(&mut v);
            if v[k] == base[k] {
                v[k] -= h;
                self.clamp_free(&mut v);
            }
            f.push(self.cost_free(&v));
            pts.push(v);
        }
        let mut sx = Simplex { pts, f, order: Vec::new(), last_restart: None };
        sx.sort();
        sx
    }

    /// One Nelder-Mead step with the adaptive coefficients of Gao and Han. False when the simplex
    /// has collapsed onto a point.
    fn simplex_step(&self, sx: &mut Simplex) -> bool {
        let n = sx.pts[0].len();
        if n == 0 {
            return false;
        }
        let nf = n as f64;
        let (best, worst) = (sx.order[0], sx.order[n]);
        let second_worst = sx.order[n - 1];
        let spread = sx.f[worst] - sx.f[best];
        let mut size = 0.0f64;
        for v in &sx.pts {
            for (a, b) in v.iter().zip(&sx.pts[best]) {
                size = size.max((a - b).abs() / b.abs().max(1e-12));
            }
        }
        if sx.f[best] == 0.0 || (spread <= SIMPLEX_F_TOL * sx.f[best].abs() && size <= SIMPLEX_X_TOL) {
            return false;
        }
        let mut centroid = vec![0.0; n];
        for &i in &sx.order[..n] {
            for (c, p) in centroid.iter_mut().zip(&sx.pts[i]) {
                *c += p / nf;
            }
        }
        let along = |t: f64| -> Vec<f64> {
            let mut v: Vec<f64> = (0..n).map(|k| centroid[k] + t * (sx.pts[worst][k] - centroid[k])).collect();
            self.clamp_free(&mut v);
            v
        };
        let (beta, gamma, delta) = (1.0 + 2.0 / nf, 0.75 - 1.0 / (2.0 * nf), 1.0 - 1.0 / nf);
        let xr = along(-1.0);
        let fr = self.cost_free(&xr);
        if fr < sx.f[best] {
            let xe = along(-beta);
            let fe = self.cost_free(&xe);
            if fe < fr {
                sx.replace(worst, xe, fe);
            } else {
                sx.replace(worst, xr, fr);
            }
        } else if fr < sx.f[second_worst] {
            sx.replace(worst, xr, fr);
        } else {
            let x = if fr < sx.f[worst] { along(-gamma) } else { along(gamma) };
            let fc = self.cost_free(&x);
            if fc < fr.min(sx.f[worst]) {
                sx.replace(worst, x, fc);
            } else {
                let b = sx.pts[best].clone();
                for i in 0..=n {
                    if i == best {
                        continue;
                    }
                    let mut v: Vec<f64> = (0..n).map(|k| b[k] + delta * (sx.pts[i][k] - b[k])).collect();
                    self.clamp_free(&mut v);
                    sx.f[i] = self.cost_free(&v);
                    sx.pts[i] = v;
                }
                sx.sort();
            }
        }
        true
    }

    /// The report at the current parameters. A fit that was not stepped to convergence is
    /// reported as stopped at the maximum number of iterations.
    pub fn finish(self) -> FitReport {
        let (jac, res) = self.jacobian();
        let inverse = inverse_normal(&jac);
        let (_, tss) = mean_and_spread(&self.ys, &self.ws);
        let noise = rounding_ss(&self.ws, |i| self.ys[i], tss);
        self.report(&jac, inverse, noise, Some(&res))
    }

    /// The report for the weighted Jacobian `jac` of the model at the current parameters, the inverse of `J'J`
    /// (`None`: singular), the sum of squares `cost` and the weights `ws`. A sum of squares up to `noise` is rounding.
    /// With the weighted residuals `res` of an ordinary fit the report says where that fit did not reach a minimum; the
    /// checks do not suit a fit with x errors.
    pub(crate) fn report(
        self,
        jac: &DMatrix<f64>,
        inverse: Option<DMatrix<f64>>,
        noise: f64,
        res: Option<&DVector<f64>>,
    ) -> FitReport {
        let Fitter {
            func,
            opts,
            n_all,
            used,
            xs,
            x2s,
            ys,
            ws,
            sw,
            free,
            p,
            cost,
            iterations,
            converged,
            mut warnings,
            lambda,
            ..
        } = self;
        let status = if converged { FitStatus::Converged } else { FitStatus::MaxIterations };
        let n = xs.len();
        let np = func.params.len();
        let nfree = free.len();
        let opts = &opts;
        // Statistics at the optimum.
        let dof = n.saturating_sub(nfree);
        // Points on the curve but for rounding have no error.
        let (_, tss) = mean_and_spread(&ys, &ws);
        let rss = above(cost, noise);
        let reduced = if dof > 0 { rss / dof as f64 } else { f64::NAN };

        let jtj = jac.transpose() * jac;
        let scale = opts.scale_errors.unwrap_or(true);
        let mut cov_free: Option<DMatrix<f64>> = None;
        let mut inv_free: Option<DMatrix<f64>> = None;
        if nfree > 0 {
            match inverse {
                Some(inv) if inv.iter().all(|v| v.is_finite()) => {
                    let factor = if scale { reduced } else { 1.0 };
                    cov_free = Some(&inv * factor);
                    inv_free = Some(inv);
                }
                _ => warnings.push("the covariance matrix is singular; standard errors are not available".into()),
            }
        }
        let level = opts.confidence_level;
        let tcrit = t_critical(level, dof);
        let mut params = Vec::with_capacity(np);
        let mut covariance = vec![0.0; np * np];
        for (j, s) in func.params.iter().enumerate() {
            let k = free.iter().position(|&f| f == j);
            let (mut se, mut dep) = (f64::NAN, f64::NAN);
            if let (Some(k), Some(cov)) = (k, cov_free.as_ref()) {
                let var = cov[(k, k)];
                se = if var >= 0.0 { var.sqrt() } else { f64::NAN };
                // Dependency is 1 - 1/(C_ii (C^-1)_ii); the scale factor cancels.
                if let Some(ci) = inv_free.as_ref() {
                    // (JtJ^-1)_ii * (JtJ)_ii is the same product as C_ii (C^-1)_ii.
                    let prod = ci[(k, k)] * jtj[(k, k)];
                    if prod.is_finite() && prod != 0.0 {
                        dep = 1.0 - 1.0 / prod;
                    }
                }
                for (k2, &j2) in free.iter().enumerate() {
                    covariance[j * np + j2] = cov[(k, k2)];
                }
            }
            let fixed = s.fixed;
            let value = match (k, inv_free.as_ref()) {
                (Some(k), Some(inv)) if rss == 0.0 => coefficient(p[j], noise, inv[(k, k)]),
                _ => p[j],
            };
            let (t, prob, lcl, ucl) = if fixed || !se.is_finite() {
                (f64::NAN, f64::NAN, f64::NAN, f64::NAN)
            } else {
                let t = value / se;
                (t, t_two_sided_p(t, dof), value - tcrit * se, value + tcrit * se)
            };
            if !fixed {
                if s.lower.is_some_and(|lo| value <= lo) {
                    warnings.push(format!("parameter {} reached its lower bound", s.name));
                }
                if s.upper.is_some_and(|hi| value >= hi) {
                    warnings.push(format!("parameter {} reached its upper bound", s.name));
                }
            }
            params.push(Parameter {
                name: s.name.clone(),
                value,
                std_error: if fixed { 0.0 } else { se },
                fixed,
                t_value: t,
                prob_t: prob,
                lcl,
                ucl,
                dependency: if fixed { 0.0 } else { dep },
            });
        }
        if status == FitStatus::MaxIterations {
            warnings.push(
                "the fit stopped before converging (iteration limit reached, or no iterations were asked for)".into(),
            );
        }
        if params.iter().any(|q| q.dependency.is_finite() && q.dependency > 0.9999) {
            warnings.push("some parameters are strongly dependent on each other (dependency above 0.9999)".into());
        }

        // R-square and ANOVA, weighted by the fit weights.
        let utss: f64 = ws.iter().zip(&ys).map(|(w, v)| w * v * v).sum();
        let r2 = if tss > 0.0 { 1.0 - rss / tss } else { f64::NAN };
        // Not for a value that is 0 but for rounding, as that of the function Constant.
        if r2 < -1e-9 {
            warnings.push(
                "the curve fits worse than a horizontal line at the mean of Y (R-Square below 0): try other starting values"
                    .into(),
            );
        }
        if let Some(res) = res {
            let on = crate::choose::on_bound(func, &p);
            let inside: Vec<usize> = (0..nfree).filter(|&k| !on[free[k]]).collect();
            let falls = |which: &[usize]| {
                let some: Vec<usize> = which.iter().map(|&k| free[k]).collect();
                still_falls(func, &p, &some, &xs, &x2s, &ys, (&jac.select_columns(which), res, &sw))
            };
            if tss > 0.0 && nfree > 1 && is_level(func, &p, &xs, &x2s, &ys, jac, &sw) {
                warnings.push(
                    "the curve is a horizontal line here and no parameter changes its shape, so the fit cannot go on: if X \
                     lies far from zero subtract a constant from X, else try other starting values"
                        .into(),
                );
            } else if let Some(k) = (0..nfree).find(|&k| {
                tss > 0.0 && jac.column(k).iter().all(|v| *v == 0.0) && has_no_effect(func, &p, free[k], &xs, &x2s)
            }) {
                warnings.push(format!(
                    "parameter {} has no effect on the curve here, so the fit cannot find it: if X lies far from zero \
                     subtract a constant from X, else try other starting values",
                    func.params[free[k]].name
                ));
            } else if converged && !inside.is_empty() && rss > 1e-20 * utss && falls(&inside) {
                // With a parameter on its bound the fit stops short on purpose, as in Origin (docs/spec/fitting.md, 6).
                warnings.push(if inside.len() == nfree {
                    "the fit stopped where the sum of squares still falls: this is not a minimum, try other starting values"
                        .into()
                } else {
                    "with a parameter on its bound the fit stopped where the sum of squares still falls: this is not a \
                     minimum within the bounds, hold that parameter at its bound or try other starting values"
                        .into()
                });
            }
            // The last digit of a parameter should not move the curve by a visible part of the residuals.
            for (k, &j) in free.iter().enumerate() {
                let moved = if p[j] == 0.0 {
                    // Rounded to 0: a base `b` of `b^x` that is really exp(-1e9). Does a tiny number instead change the curve?
                    let mut q = p.clone();
                    q[j] = 1e-300;
                    (0..n)
                        .map(|i| {
                            let y = x2s.get(i).copied().unwrap_or(f64::NAN);
                            sw[i] * (func.eval2(&q, xs[i], y) - func.eval2(&p, xs[i], y)).abs()
                        })
                        .fold(0.0, f64::max)
                } else {
                    jac.column(k).iter().fold(0.0f64, |m, v| m.max(v.abs())) * f64::EPSILON * p[j].abs()
                };
                // With equal Y both sums are rounding only: the change must also be visible beside Y itself.
                let seen = moved * moved;
                if seen * n as f64 > 0.004 * rss && seen > 1e-12 * tss && seen > 1e-24 * utss {
                    warnings.push(format!(
                        "a number does not hold enough digits for parameter {} (its last digit changes the curve visibly): \
                         subtract a constant from X or give X in another unit",
                        func.params[j].name
                    ));
                }
            }
        }
        let adj =
            if dof > 0 && n > 1 && tss > 0.0 { 1.0 - (rss / dof as f64) / (tss / (n - 1) as f64) } else { f64::NAN };
        let anova = if dof > 0 && n > 1 {
            let model_df = nfree;
            let model_ss = utss - rss;
            let model_ms = model_ss / model_df.max(1) as f64;
            let err_ms = rss / dof as f64;
            let f = model_ms / err_ms;
            Some(Anova {
                model_df,
                model_ss,
                model_ms,
                error_df: dof,
                error_ss: rss,
                error_ms: err_ms,
                total_df: n - 1,
                total_ss: tss,
                uncorrected_total_ss: utss,
                f_value: f,
                prob_f: f_upper_p(f, model_df.max(1), dof),
            })
        } else {
            None
        };

        // Fitted values and residuals for every input row.
        let mut fitted = vec![f64::NAN; n_all];
        let mut residuals = vec![f64::NAN; n_all];
        for (k, &i) in used.iter().enumerate() {
            let f = func.eval2(&p, xs[k], x2s.get(k).copied().unwrap_or(f64::NAN));
            fitted[i] = f;
            residuals[i] = ys[k] - f;
        }

        FitReport {
            model: func.name.clone(),
            equation: func.equation.clone(),
            params,
            stats: Statistics {
                n_points: n,
                dof,
                rss,
                reduced_chi_sqr: reduced,
                r_squared: r2,
                adj_r_squared: adj,
                pearson_r: None,
                iterations: Some(iterations),
            },
            anova,
            covariance,
            confidence_level: level,
            fitted,
            residuals,
            status,
            warnings,
            damping: (opts.algorithm == Algorithm::LevenbergMarquardt).then_some(lambda),
        }
    }
}

/// Size of the first simplex along each axis, relative to the parameter.
const SIMPLEX_INIT_STEP: f64 = 0.2;
/// A simplex stops when the costs of its vertices agree to this fraction ...
const SIMPLEX_F_TOL: f64 = 1e-13;
/// ... and the vertices lie this close together (relative to the best vertex).
const SIMPLEX_X_TOL: f64 = 1e-8;
/// A restart from the best vertex must lower the cost by this fraction to go on.
const SIMPLEX_RESTART_GAIN: f64 = 1e-12;

/// The vertices of a simplex over the free parameters, their costs, and their order (best first).
struct Simplex {
    pts: Vec<Vec<f64>>,
    f: Vec<f64>,
    order: Vec<usize>,
    last_restart: Option<f64>,
}

impl Simplex {
    fn sort(&mut self) {
        let mut o: Vec<usize> = (0..self.pts.len()).collect();
        o.sort_by(|&a, &b| self.f[a].total_cmp(&self.f[b]));
        self.order = o;
    }
    fn replace(&mut self, i: usize, v: Vec<f64>, f: f64) {
        self.pts[i] = v;
        self.f[i] = f;
        self.sort();
    }
}

/// Starting value of the damping factor of every Levenberg-Marquardt iteration.
const INITIAL_DAMPING: f64 = 1e-3;

/// A pivot of the normal matrix, with its diagonal scaled to 1, below which a step from it has lost too many digits.
pub(crate) const SMALL_PIVOT: f64 = 1e-11;

/// Whether the normal matrix `a = J'J` is no longer good for a step: columns of `J` that almost depend on
/// each other, or so large or small that their squares leave the range of the numbers. The step then comes from `J`
/// itself. Mathematically the two are the same; every fit that is not near this limit keeps the arithmetic with which
/// Origin's iterations were matched.
fn nearly_dependent(a: &DMatrix<f64>, jac: &DMatrix<f64>) -> bool {
    dependent_below(a, jac, SMALL_PIVOT)
}

fn dependent_below(a: &DMatrix<f64>, jac: &DMatrix<f64>, least: f64) -> bool {
    let k = a.nrows();
    let size: Vec<f64> = (0..k).map(|j| a[(j, j)].sqrt()).collect();
    if (0..k).any(|j| !(1e-140..1e140).contains(&size[j]) && jac.column(j).iter().any(|v| *v != 0.0)) {
        return true;
    }
    // Cholesky factor of the scaled matrix.
    let mut l = DMatrix::<f64>::zeros(k, k);
    for j in (0..k).filter(|&j| size[j] > 0.0) {
        let pivot = 1.0 - (0..j).map(|i| l[(j, i)] * l[(j, i)]).sum::<f64>();
        if pivot.is_nan() || pivot < least {
            return true;
        }
        l[(j, j)] = pivot.sqrt();
        for m in (j + 1..k).filter(|&m| size[m] > 0.0) {
            let s: f64 = (0..j).map(|i| l[(m, i)] * l[(j, i)]).sum();
            l[(m, j)] = (a[(m, j)] / size[m] / size[j] - s) / l[(j, j)];
        }
    }
    false
}

/// `J` with its columns brought to length 1, and their lengths (1 for a column of zeros).
fn unit_columns(jac: &DMatrix<f64>) -> (DMatrix<f64>, Vec<f64>) {
    let mut u = jac.clone();
    let size = (0..jac.ncols())
        .map(|j| {
            let big = jac.column(j).iter().fold(0.0f64, |m, v| m.max(v.abs()));
            if !(big > 0.0 && big.is_finite()) {
                return 1.0;
            }
            u.column_mut(j).iter_mut().for_each(|v| *v /= big);
            let norm = u.column(j).norm();
            u.column_mut(j).iter_mut().for_each(|v| *v /= norm);
            big * norm
        })
        .collect();
    (u, size)
}

/// The step `(J'J + lambda diag(J'J)) d = J'r` from a QR decomposition of `J`, given by its
/// [`unit_columns`], with `sqrt(lambda)` rows below it.
fn damped_step((u, size): &(DMatrix<f64>, Vec<f64>), res: &DVector<f64>, lambda: f64) -> Option<DVector<f64>> {
    let (n, k) = u.shape();
    let m = DMatrix::from_fn(n + k, k, |i, j| {
        if i < n {
            u[(i, j)]
        } else if i - n == j {
            lambda.sqrt()
        } else {
            0.0
        }
    });
    let mut b = DVector::from_fn(n + k, |i, _| if i < n { res[i] } else { 0.0 });
    let qr = m.qr();
    qr.q_tr_mul(&mut b);
    let mut d = qr.r().solve_upper_triangular(&b.rows(0, k).into_owned())?;
    d.iter_mut().zip(size).for_each(|(d, s)| *d /= s);
    Some(d)
}

/// Whether the sum of squares still falls visibly from `p` along the way to the minimum of the linearised model.
/// Directions in which the parameters almost replace each other are left out: there the derivatives are mostly rounding.
fn still_falls(
    func: &FitFunction,
    p: &[f64],
    free: &[usize],
    xs: &[f64],
    x2s: &[f64],
    ys: &[f64],
    (jac, res, sw): (&DMatrix<f64>, &DVector<f64>, &[f64]),
) -> bool {
    let columns: Vec<Vec<f64>> = jac.column_iter().map(|c| c.iter().copied().collect()).collect();
    let r: Vec<f64> = res.iter().copied().collect();
    let step = crate::start::solve(&columns, &r, 1e-6);
    let cost: f64 = r.iter().map(|v| v * v).sum();
    let gain: f64 = (0..r.len()).map(|i| columns.iter().zip(&step).map(|(c, s)| c[i] * s).sum::<f64>().powi(2)).sum();
    // The derivatives may be wrong; what counts is that a part of the step really helps.
    gain > 0.01 * cost
        && (0..12).any(|k| {
            let part = 0.1f64.powi(k);
            let mut q = p.to_vec();
            for (&j, s) in free.iter().zip(&step) {
                q[j] += part * s;
            }
            let outside =
                |(s, &v): (&ParamSpec, &f64)| s.lower.is_some_and(|lo| v < lo) || s.upper.is_some_and(|hi| v > hi);
            if func.params.iter().zip(&q).any(outside) {
                return false;
            }
            let f = func.values(&q, xs, x2s);
            let there = (0..xs.len()).map(|i| (sw[i] * (ys[i] - f[i])).powi(2)).sum::<f64>();
            there < cost * (1.0 - 1e-5)
        })
}

/// Whether larger changes of parameter `j` leave the curve as it is too. A step function does not change when its place
/// moves between two points, but does when it moves farther. A change that leaves the range of the numbers says nothing.
fn has_no_effect(func: &FitFunction, p: &[f64], j: usize, xs: &[f64], x2s: &[f64]) -> bool {
    let (lo, hi) = crate::library::min_max(xs);
    let (v, span) = (p[j], hi - lo);
    [0.5 * v, 0.9 * v, 1.1 * v, 2.0 * v, v - span, v + span].iter().all(|&other| {
        let mut q = p.to_vec();
        q[j] = other;
        (0..xs.len()).all(|i| {
            let y = x2s.get(i).copied().unwrap_or(f64::NAN);
            let change = func.eval2(&q, xs[i], y) - func.eval2(p, xs[i], y);
            change == 0.0 || !change.is_finite()
        })
    })
}

/// The curve has the same value at every point although the data differ, and to first order it keeps doing so whatever
/// parameter changes.
fn is_level(
    func: &FitFunction,
    p: &[f64],
    xs: &[f64],
    x2s: &[f64],
    ys: &[f64],
    jac: &DMatrix<f64>,
    sw: &[f64],
) -> bool {
    let range = |v: &mut dyn Iterator<Item = f64>| {
        let (lo, hi) = v.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)));
        (hi - lo, lo.abs().max(hi.abs()))
    };
    let curve = range(&mut (0..xs.len()).map(|i| func.eval2(p, xs[i], x2s.get(i).copied().unwrap_or(f64::NAN))));
    curve.0 <= 1e-6 * range(&mut ys.iter().copied()).0
        && jac.column_iter().all(|c| {
            let (spread, size) = range(&mut c.iter().zip(sw).map(|(d, w)| d / w));
            spread <= 1e-6 * size
        })
}

fn check_len(have: usize, want: usize) -> Result<(), FitError> {
    if have != want { Err(FitError::LengthMismatch { x: want, y: have }) } else { Ok(()) }
}

/// Weighted residual vector `sqrt(w) (y - f)` and the weighted Jacobian of the model with
/// respect to the free parameters (central differences). The Jacobian is of `f`, so that
/// `J' r` is the descent direction of the sum of squares.
fn jacobian(
    values: &dyn Fn(&[f64]) -> Vec<f64>,
    p: &[f64],
    free: &[usize],
    ys: &[f64],
    sw: &[f64],
) -> (DMatrix<f64>, DVector<f64>) {
    let n = ys.len();
    let mut jac = DMatrix::<f64>::zeros(n, free.len());
    let mut res = DVector::<f64>::zeros(n);
    let f0 = values(p);
    for i in 0..n {
        res[i] = sw[i] * (ys[i] - f0[i]);
    }
    for (k, &j) in free.iter().enumerate() {
        // Central differences, also across a bound: Origin differentiates the model itself, so a
        // parameter resting on its bound must not get a one-sided (less accurate) derivative.
        let mut q = p.to_vec();
        let mut at = |v: f64| -> Vec<f64> {
            q[j] = v;
            values(&q)
        };
        let mut d = crate::derivative::central(p[j], 6e-6 * p[j].abs().max(1e-3), &f0, &mut at);
        // Where the model is smooth, remove the rounding noise of the short step: a bounded fit
        // stops after the same iteration as Origin only with a derivative this exact.
        crate::derivative::refine(p[j], &mut d, &mut at);
        for i in 0..n {
            jac[(i, k)] = sw[i] * d[i];
        }
    }
    (jac, res)
}

/// `(J^T J)^-1`, or `None` when `J` does not have full column rank. It is computed from the singular
/// values of `J` with its columns scaled to length 1, not by inverting `J^T J`, which squares the
/// condition number: on a nearly dependent set of parameters that gave negative variances. Here
/// every variance is positive.
fn inverse_normal(jac: &DMatrix<f64>) -> Option<DMatrix<f64>> {
    let (n, p) = jac.shape();
    // With every parameter held there is nothing to invert, and no singular values to ask for.
    if p == 0 {
        return Some(DMatrix::zeros(0, 0));
    }
    if n < p || jac.iter().any(|v| !v.is_finite()) {
        return None;
    }
    if jac.column_iter().any(|c| c.iter().all(|v| *v == 0.0)) {
        return None;
    }
    let (unit, norms) = unit_columns(jac);
    let svd = unit.svd(false, true);
    let s = &svd.singular_values;
    if s.min() <= s.max() * n as f64 * f64::EPSILON {
        return None;
    }
    let vt = svd.v_t?;
    let inv = DMatrix::from_fn(p, p, |a, b| {
        (0..p).map(|k| vt[(k, a)] * vt[(k, b)] / (s[k] * s[k])).sum::<f64>() / (norms[a] * norms[b])
    });
    inv.iter().all(|v| v.is_finite()).then_some(inv)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ExpDec2 with `t1 >= 1.5` and `t2 <= 5` on data whose slow term has no time constant of its
    /// own: `t1` runs far out and `y0` and `A1` cancel. Origin, from the same starting values,
    /// stops at t1 = 1.5e5 and reports standard errors of 9.4e5, 9.4e5 and 1.6e7 for y0, A1 and t1;
    /// Argos stops at t1 = 1.0e5 of the same flat valley. The standard errors at Argos's point,
    /// from 60-digit arithmetic, are 1.08e8, 1.08e8 and 1.86e9 (at Origin's point 2.4e8, so
    /// Origin's numbers are limited by its derivative); Argos is held to the exact ones within 20 %.
    #[test]
    fn nearly_dependent_parameters_still_get_standard_errors() {
        let x: Vec<f64> = (1..=33).map(|i| (f64::from(i) * 8.0 / 33.0 * 1e8).round() / 1e8).collect();
        let y = [
            4.89521976, 4.07731553, 3.33483141, 2.78017154, 2.32436265, 1.96379313, 1.69040385, 1.44264842, 1.23842624,
            1.08446836, 0.95504017, 0.89859471, 0.82541172, 0.78870973, 0.69577078, 0.63896605, 0.60772027, 0.54984585,
            0.45995738, 0.52036349, 0.44813759, 0.4454058, 0.40890774, 0.48669102, 0.41435294, 0.37503155, 0.31146935,
            0.3590065, 0.28999369, 0.34011272, 0.2450571, 0.27726363, 0.29751078,
        ];
        let mut f = crate::library::get("ExpDec2")
            .expect("in the library")
            .with_bounds("t1", Some(1.5), None)
            .with_bounds("t2", None, Some(5.0));
        for (name, v) in [
            ("y0", 0.294430162364549),
            ("A1", 2.89065296845244),
            ("t1", 0.955254959629954),
            ("A2", 2.89065296845244),
            ("t2", 1.16753383954772),
        ] {
            f = f.with_initial(name, v);
        }
        let r = fit(&f, &x, &y, &FitOptions::default()).unwrap();
        for p in &r.params {
            assert!(p.std_error.is_finite() && p.std_error > 0.0, "{}: {}", p.name, p.std_error);
        }
        // Where in the valley the iteration stops depends on the last bits of the platform's `exp` (1.0e5 on Windows,
        // 8.4e4 on Linux); the errors of the three that cancel grow with the square of t1.
        let t1 = r.param("t1").unwrap().value;
        let far = (t1 / 1.0e5).powi(2);
        assert!((5e4..2e5).contains(&t1), "{t1}");
        for (name, exact) in
            [("y0", 1.078e8 * far), ("A1", 1.078e8 * far), ("t1", 1.86e9 * far), ("A2", 0.181), ("t2", 0.04933)]
        {
            let se = r.param(name).unwrap().std_error;
            assert!((se - exact).abs() < 0.2 * exact, "{name}: {se}");
        }
    }

    #[test]
    fn unusable_parameter_names_are_refused() {
        for (formula, params) in
            [("E*x+3", vec!["E"]), ("pi*a*x", vec!["a", "Pi"]), ("a*x", vec!["a", "a"]), ("a*x", vec!["x", "a"])]
        {
            let e = FitFunction::from_formula("U", formula, &params).unwrap_err().to_string();
            assert!(e.contains("parameter"), "{formula} {params:?}: {e}");
        }
        let e = FitFunction::from_formula("U", "a*x", &["a", "e1"]).unwrap_err().to_string();
        assert!(e.contains("'e1' does not appear"), "{e}");
        // Names differ by case in the expression language, so these are two parameters.
        assert!(FitFunction::from_formula("U", "a*x + A", &["a", "A"]).is_ok());
    }

    fn data() -> (Vec<f64>, Vec<f64>) {
        let x: Vec<f64> = (1..=30).map(|i| i as f64 * 0.3).collect();
        let y: Vec<f64> = x
            .iter()
            .enumerate()
            .map(|(i, &x)| 1.5 + 4.0 * (-x / 2.0).exp() + 0.01 * (37.0 * (i + 1) as f64).sin())
            .collect();
        (x, y)
    }

    #[test]
    fn exponential_decay_is_recovered() {
        let (x, y) = data();
        let f = FitFunction::from_formula("User", "y0 + A*exp(-x/t)", &["y0", "A", "t"]).unwrap();
        let r = fit(&f, &x, &y, &FitOptions::default()).unwrap();
        assert_eq!(r.status, FitStatus::Converged);
        assert!((r.param("y0").unwrap().value - 1.5).abs() < 0.02);
        assert!((r.param("t").unwrap().value - 2.0).abs() < 0.05);
        assert_eq!(r.stats.dof, 27);
        assert!(r.param("t").unwrap().std_error > 0.0);
        assert!(r.stats.r_squared > 0.99);
    }

    #[test]
    fn fixed_parameter_stays_put() {
        let (x, y) = data();
        let f = FitFunction::from_formula("User", "y0 + A*exp(-x/t)", &["y0", "A", "t"]).unwrap().with_fixed("y0", 1.5);
        let r = fit(&f, &x, &y, &FitOptions::default()).unwrap();
        let p = r.param("y0").unwrap();
        assert!(p.fixed && p.value == 1.5 && p.std_error == 0.0 && p.dependency == 0.0);
        assert_eq!(r.stats.dof, 28);
    }

    #[test]
    fn active_bound_is_reported() {
        let (x, y) = data();
        let f = FitFunction::from_formula("User", "y0 + A*exp(-x/t)", &["y0", "A", "t"]).unwrap().with_bounds(
            "t",
            None,
            Some(1.5),
        );
        let r = fit(&f, &x, &y, &FitOptions::default()).unwrap();
        assert!((r.param("t").unwrap().value - 1.5).abs() < 1e-9);
        assert!(r.warnings.iter().any(|w| w.contains("upper bound")));
    }

    #[test]
    fn too_few_points_is_an_error() {
        let f = FitFunction::from_formula("User", "a + b*x", &["a", "b"]).unwrap();
        let e = fit(&f, &[1.0], &[1.0], &FitOptions::default()).unwrap_err();
        assert!(matches!(e, FitError::TooFewPoints { .. }));
    }

    #[test]
    fn formula_with_unknown_name_is_rejected() {
        assert!(FitFunction::from_formula("U", "a + q*x", &["a", "b"]).is_err());
        assert!(FitFunction::from_formula("U", "y = a + b*x", &["a", "b"]).is_ok());
    }

    fn user() -> FitFunction {
        FitFunction::from_formula("User", "y0 + A*exp(-x/t)", &["y0", "A", "t"]).unwrap()
    }

    #[test]
    fn direct_weight_of_zero_leaves_the_point_out() {
        let (x, y) = data();
        let mut w = vec![1.0; x.len()];
        w[5] = 0.0;
        let opts = FitOptions { weighting: Weighting::Direct(w), ..FitOptions::default() };
        let r = fit(&user(), &x, &y, &opts).unwrap();
        assert_eq!(r.stats.n_points, 29);
        assert_eq!(r.stats.dof, 26);
    }

    #[test]
    fn direct_weights_all_zero_is_an_error() {
        let (x, y) = data();
        let opts = FitOptions { weighting: Weighting::Direct(vec![0.0; x.len()]), ..FitOptions::default() };
        assert!(matches!(fit(&user(), &x, &y, &opts), Err(FitError::TooFewPoints { .. })));
    }

    #[test]
    fn statistical_weights_use_the_absolute_value_of_y() {
        // Cathodic currents: all y negative. The weight is 1/|y|, so the fit equals the fit of the
        // mirrored data (y -> -y) with the same weights.
        let t: Vec<f64> = (0..40).map(|i| 0.25 * i as f64).collect();
        let y: Vec<f64> = t
            .iter()
            .enumerate()
            .map(|(i, t)| -2e-6 - 1e-5 * (-t / 1.5).exp() + 1e-8 * (37.0 * i as f64).sin())
            .collect();
        let mirrored: Vec<f64> = y.iter().map(|v| -v).collect();
        let opts = FitOptions { weighting: Weighting::Statistical, ..FitOptions::default() };
        let neg = fit(&user(), &t, &y, &opts).unwrap();
        let pos = fit(&user(), &t, &mirrored, &opts).unwrap();
        assert_eq!(neg.stats.n_points, 40);
        assert!((neg.param("t").unwrap().value - 1.5).abs() < 0.05, "{}", neg.param("t").unwrap().value);
        assert!((neg.param("t").unwrap().value - pos.param("t").unwrap().value).abs() < 1e-6);
        assert!((neg.param("y0").unwrap().value + pos.param("y0").unwrap().value).abs() < 1e-12);
    }

    #[test]
    fn statistical_weights_on_negative_y_match_origin() {
        // Origin, nlfit ExpDec1 with statistical weights on this data (script
        // tools/origin-ref/nlfit-negative-stat.lines.txt): the fit of the negated data gives the
        // negated parameters of the fit of the positive data, t1 unchanged.
        let t: Vec<f64> = (1..=30).map(|i| 0.3 * i as f64).collect();
        let y: Vec<f64> = t
            .iter()
            .enumerate()
            .map(|(k, t)| {
                let d = (k + 1) as f64;
                -(1.5 + 4.0 * (-t / 2.0).exp() + 0.02 * (37.0 * d).sin() + 0.015 * (101.3 * d).sin())
            })
            .collect();
        let opts = FitOptions { weighting: Weighting::Statistical, ..FitOptions::default() };
        // ExpDec1 from the library, so that its starting-value routine is used (a start at 1 for
        // every parameter ends in a different, worse minimum).
        let f = crate::library::get("ExpDec1").unwrap();
        let r = fit(&f, &t, &y, &opts).unwrap();
        let v = |n: &str| r.param(n).unwrap().value;
        assert!((v("y0") + 1.495_489_362_101_76).abs() < 1e-6, "{}", v("y0"));
        assert!((v("A1") + 3.993_133_656_464_53).abs() < 1e-6, "{}", v("A1"));
        assert!((v("t1") - 2.011_509_367_437_72).abs() < 1e-6, "{}", v("t1"));
    }

    #[test]
    fn statistical_weights_refuse_a_zero_y_and_say_why() {
        let (x, mut y) = data();
        y[7] = 0.0;
        let opts = FitOptions { weighting: Weighting::Statistical, ..FitOptions::default() };
        match fit(&user(), &x, &y, &opts) {
            Err(FitError::Failed(m)) => assert!(m.contains("statistical weighting") && m.contains("zero"), "{m}"),
            other => panic!("expected a clear error, got {other:?}"),
        }
    }

    #[test]
    fn contradictory_or_non_finite_settings_are_errors() {
        let (x, y) = data();
        let o = FitOptions::default();
        let f = user().with_bounds("t", Some(5.0), Some(1.0));
        assert!(matches!(fit(&f, &x, &y, &o), Err(FitError::BadFunction(_))));
        let f = user().with_fixed("y0", f64::NAN);
        assert!(matches!(fit(&f, &x, &y, &o), Err(FitError::BadFunction(_))));
        let f = user().with_bounds("t", Some(f64::NAN), None);
        assert!(matches!(fit(&f, &x, &y, &o), Err(FitError::BadFunction(_))));
    }

    #[test]
    fn overflowing_cost_is_reported_as_such() {
        let (x, y) = data();
        let big: Vec<f64> = y.iter().map(|v| v * 1e200).collect();
        match fit(&user(), &x, &big, &FitOptions::default()) {
            Err(FitError::Failed(m)) => assert!(m.contains("overflow"), "{m}"),
            other => panic!("expected an overflow error, got {other:?}"),
        }
    }

    #[test]
    fn missing_points_are_dropped() {
        let (mut x, y) = data();
        x[3] = f64::NAN;
        let f = FitFunction::from_formula("U", "y0 + A*exp(-x/t)", &["y0", "A", "t"]).unwrap();
        let r = fit(&f, &x, &y, &FitOptions::default()).unwrap();
        assert_eq!(r.stats.n_points, 29);
        assert!(r.fitted[3].is_nan() && r.residuals[3].is_nan() && r.fitted[4].is_finite());
    }

    fn start_func() -> FitFunction {
        FitFunction::from_formula("User", "y0 + A*exp(-x/t)", &["y0", "A", "t"])
            .unwrap()
            .with_initial("y0", 1.0)
            .with_initial("A", 3.0)
            .with_initial("t", 1.0)
            .with_bounds("t", Some(0.2), Some(5.0))
    }

    #[test]
    fn n_single_steps_equal_a_fit_limited_to_n_iterations() {
        let (x, y) = data();
        let f = start_func();
        for n in 1..=5 {
            let opts = FitOptions { max_iterations: n, ..FitOptions::default() };
            let whole = fit(&f, &x, &y, &opts).unwrap();
            let mut s = Fitter::new(&f, &x, &y, &FitOptions::default()).unwrap();
            let mut last = None;
            for _ in 0..n {
                last = Some(s.step());
            }
            let last = last.unwrap();
            for (a, b) in whole.params.iter().zip(&last.params) {
                assert_eq!(a.value, *b, "{} after {n} steps", a.name);
            }
            assert_eq!(whole.stats.rss, last.chi2);
            let report = s.finish();
            assert_eq!(report.stats.iterations, whole.stats.iterations);
            assert_eq!(report.status, whole.status);
        }
    }

    #[test]
    fn stepping_to_convergence_equals_fit() {
        let (x, y) = data();
        let f = start_func();
        let whole = fit(&f, &x, &y, &FitOptions::default()).unwrap();
        let mut s = Fitter::new(&f, &x, &y, &FitOptions::default()).unwrap();
        let mut steps = 0;
        while !s.step().converged {
            steps += 1;
            assert!(steps < 400);
        }
        let again = s.step();
        assert!(again.converged);
        let report = s.finish();
        assert_eq!(report.status, FitStatus::Converged);
        assert_eq!(report.stats.iterations, whole.stats.iterations);
        for (a, b) in whole.params.iter().zip(&report.params) {
            assert_eq!((a.value, a.std_error), (b.value, b.std_error));
        }
        assert_eq!(whole.covariance, report.covariance);
    }
}
