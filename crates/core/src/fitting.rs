//! Curve fitting applied to worksheet columns, and where the results go
//! (`docs/adr/0006-fit-results.md`).
//!
//! The numerics are in the `argos-fit` crate. This module connects them to
//! the project: it gathers the X, Y and Y-error values of one column over
//! the chosen rows, hands them to a fit engine, and places the resulting
//! [`FitReport`] in the workbook:
//!
//! - a parameter sheet (`FitLinear1`, `FitPolynomial1` or `FitNL1`) with one
//!   row per parameter: value, standard error, t-value, Prob>|t|, confidence
//!   limits, dependency, and whether the parameter was fixed;
//! - a statistics sheet with the same name plus `Stats`: model, equation,
//!   goodness of fit and the ANOVA table as name and value rows;
//! - the fitted values and the residuals as two new Y columns directly after
//!   the source column (missing outside the fitted rows);
//! - a sheet `FitCurve1` with the model evaluated on equally spaced X values
//!   over the fitted X range, for drawing;
//! - the fitted curve added as a line to every graph layer that plots the
//!   source column.
//!
//! Nothing changes in the project when the fit fails.

use std::hash::{Hash, Hasher};

use crate::analysis::{AnalysisError, RowRange, column_label, free_sheet_name, resolve_rows};
use crate::color::Color;
use crate::column::{Column, ColumnData, Designation};
use crate::graph::{Dash, ErrorStyle, LineStyle, Plot, PlotKind};
use crate::graph_data::DataCell;
use crate::ids::{ColumnId, WindowId};
use crate::project::Project;
use crate::worksheet::Worksheet;
pub use argos_fit::FitReport as Report;
pub use argos_fit::FitStatus;
pub use argos_fit::compare::{Comparison, Ranked, Verdict};
use argos_fit::xerr::XErrMethod;

#[cfg(test)]
mod concat_tests;
mod datasets;
pub mod find_xy;
mod more;
pub mod residuals;
mod surface;
use argos_fit::bands::FittedParameters;
pub use argos_fit::nlsf::Algorithm;
use argos_fit::residuals::{FitPoints, function_points, point_weights};
use argos_fit::{Bands, FitError, FitReport};
pub use datasets::{CompareDatasetsOptions, CompareDatasetsOutcome, ImplicitOutcome, ImplicitRequest};
pub use find_xy::FindOptions;
pub use more::{BestSubsetOutcome, BestSubsetRequest, CompareOutcome, MultiRegOutcome, MultiRegRequest, RankOutcome};
pub use residuals::{ResidualColumn, ResidualOptions, ResidualOutcome, ResidualPlot, ResidualType};
pub use surface::{SURFACE_CATEGORY, surface_columns, surface_functions};

/// Which kind of model is fitted. It decides the name of the report sheet
/// and which engine of `argos-fit` runs.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum FitModel {
    /// A straight line, parameters `Intercept` and `Slope` (Origin's "Linear Fit").
    Linear,
    /// A polynomial of the given order, parameters `Intercept`, `B1`, `B2`, ...
    Polynomial { order: usize },
    /// A straight line fitted with errors in x and y (Origin's "Linear Fit with X Error");
    /// needs an X-error column and uses the Y-error column when weighting is instrumental.
    LinearXError,
    /// A function of the built-in library, by name (for example `Gauss`).
    BuiltIn(String),
    /// A formula typed by the user, for example `y0 + A*exp(-x/t)`, with its parameter names.
    Formula { formula: String, params: Vec<String> },
    /// The text of an Origin `.FDF` fit-definition file.
    Fdf(String),
}

impl FitModel {
    /// Prefix of the report sheet's name, as Origin names its report sheets.
    pub fn sheet_prefix(&self) -> &'static str {
        match self {
            FitModel::Linear | FitModel::LinearXError => "FitLinear",
            FitModel::Polynomial { .. } => "FitPolynomial",
            _ => "FitNL",
        }
    }
}

/// Starting value, bounds and fixed flag of one parameter, by name.
/// Settings for names the model does not have are an error.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ParamSetting {
    pub name: String,
    /// Starting value; `None` keeps the model's own starting value (or initial guess).
    pub initial: Option<f64>,
    /// Hold the parameter at `initial` instead of fitting it.
    pub fixed: bool,
    pub lower: Option<f64>,
    pub upper: Option<f64>,
}

/// How points are weighted (Origin's names in brackets).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FitWeighting {
    /// Every point counts the same ("No Weighting").
    #[default]
    None,
    /// `w = 1 / err^2` from the Y-error column ("Instrumental").
    Instrumental,
    /// `w = 1 / abs(y)` ("Statistical").
    Statistical,
    /// `w` is the value in a weight column, used as given ("Direct Weighting"); a weight of zero
    /// or below leaves the point out.
    Direct,
}

/// Which bands around the fitted curve are computed (Origin's "Confidence Bands" and
/// "Prediction Bands" check boxes of the fit output).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BandChoice {
    #[default]
    None,
    /// The band that holds the true curve with the chosen probability.
    Confidence,
    /// The wider band that holds a new observation with the chosen probability.
    Prediction,
    Both,
}

impl BandChoice {
    pub fn confidence(self) -> bool {
        matches!(self, BandChoice::Confidence | BandChoice::Both)
    }
    pub fn prediction(self) -> bool {
        matches!(self, BandChoice::Prediction | BandChoice::Both)
    }
}

/// One fit: a Y column, its rows and the model.
#[derive(Debug, Clone, PartialEq)]
pub struct FitRequest {
    /// The column to fit. Its X column follows from the designations of the sheet.
    pub y: ColumnId,
    /// The Y-error column for instrumental weighting, or the weight column for direct weighting;
    /// `None` uses the error column that belongs to `y` in the sheet, if there is one.
    pub y_error: Option<ColumnId>,
    /// The X-error column of [`FitModel::LinearXError`] and of a nonlinear fit by orthogonal distance
    /// regression; `None` uses the one that belongs to the Y or the X column in the sheet.
    pub x_error: Option<ColumnId>,
    pub rows: RowRange,
    pub model: FitModel,
    pub params: Vec<ParamSetting>,
    pub weighting: FitWeighting,
    /// Confidence level of the parameter limits, for example 0.95.
    pub confidence_level: f64,
    /// Number of points of the fitted curve (ADR 0006: 1000).
    pub curve_points: usize,
    /// X range of the fitted curve: `None` takes the range of the points that took part in the
    /// fit (Origin's "Use Input Data Range"), `Some((from, to))` a range of one's own.
    pub curve_range: Option<(f64, f64)>,
    /// Add the fitted curve to the graphs that show the source column.
    pub add_to_graphs: bool,
    /// Make the legend of the graphs that receive the curve list it, also where the legend text
    /// was written by hand (that text is dropped, so the legend is made from the plots again).
    pub update_legend: bool,
    /// Bands around the fitted curve, written as extra columns of the curve sheet.
    pub bands: BandChoice,
    /// Confidence level of the bands (Origin's "Confidence Level for Curves", 0.95), kept apart
    /// from `confidence_level`, the level of the parameter limits.
    pub band_level: f64,
    /// Also draw the bands as dashed lines in the graphs that receive the fitted curve.
    pub plot_bands: bool,
    /// Most iterations of a nonlinear fit (Origin's default 400); 0 makes none and reports the
    /// starting values (what the NLFit window's Done button does). Ignored by linear and
    /// polynomial fits, which are solved in closed form.
    pub max_iterations: usize,
    /// Convergence tolerance of a nonlinear fit (Origin's default 1e-9).
    pub tolerance: f64,
    /// Multiply the covariance by the reduced chi-square ("Scale Errors with sqrt(Reduced
    /// Chi-Sqr)", Origin's default). Without weights Origin always scales, so the switch only
    /// matters for weighted fits.
    pub scale_errors: bool,
    /// Add Origin's "Covariance Matrix" to the parameter sheet: one column per parameter, named
    /// after it, with "Covariance" as comment (NLFit's Fit Parameters option, off by default as in
    /// Origin 2016's report). The matrix is the one the standard errors come from.
    pub covariance_matrix: bool,
    /// Add Origin's "Correlation Matrix" the same way (comment "Correlation"), see
    /// [`argos_fit::FitReport::correlation`].
    pub correlation_matrix: bool,
    /// Iteration algorithm of a nonlinear fit (Origin's "Iteration Algorithm").
    pub algorithm: Algorithm,
    /// Start a nonlinear fit from the function's guess from the data (Origin's "Auto Parameter
    /// Initialization", on by default, T331). Off, the parameters start from the values given in
    /// `params`, else the function's own starting values (1 for most library functions).
    pub auto_init: bool,
    /// A surface fit `z = f(x, y)`: `y` is then the Z column and this names the X and Y columns
    /// (`docs/spec/fitting.md` section 15). `None` is a curve fit.
    pub surface: Option<SurfaceColumns>,
    /// Robust fit and outlier removal by ROUT at this false discovery rate Q, for example 0.01 (T535; nonlinear
    /// unweighted fits only, see [`argos_fit::rout`]). `None`: an ordinary fit.
    pub rout: Option<f64>,
    /// Mask the Y cells of the outliers that ROUT leaves out (T535), so that graphs draw them in the mask colour and
    /// later analyses leave them out. Needs `rout`; without it nothing is masked. The masks are added after the fit,
    /// so the fit's numbers do not change. A rerun fits the unmasked rows only and adds its own masks; masks already
    /// there stay.
    pub mask_outliers: bool,
    /// Origin's "Find X from Y": a sheet that gives the X values for Y values on the fitted curve
    /// ([`find_xy`]). `None` makes none. Not for surface fits.
    pub find_x: Option<FindOptions>,
    /// Origin's "Find Y from X", the same the other way round.
    pub find_y: Option<FindOptions>,
    /// Residual analysis: further residuals, outliers, the lack-of-fit test and residual plots ([`residuals`]). Empty by
    /// default. Not for surface fits.
    pub residuals: ResidualOptions,
    /// The damping (lambda) a nonlinear fit starts from instead of Origin's 1e-3: the [`FitReport::damping`] of
    /// the last iteration, which the NLFit window hands on as long as nothing about the fit changes
    /// (`docs/spec/fitting.md` section 3). Not used with ROUT, the simplex algorithm or a closed-form fit.
    pub damping: Option<f64>,
    /// Origin's computation method and its options for [`FitModel::LinearXError`] (T832). Other models ignore it.
    pub xerr: XErrSettings,
}

impl FitRequest {
    /// A request with Origin's defaults: all rows, no weighting, 95 % confidence, a curve of
    /// 1000 points that is added to the graphs of the data.
    pub fn new(y: ColumnId, model: FitModel) -> Self {
        FitRequest {
            y,
            y_error: None,
            x_error: None,
            rows: RowRange::All,
            model,
            params: Vec::new(),
            weighting: FitWeighting::None,
            confidence_level: 0.95,
            curve_points: 1000,
            curve_range: None,
            add_to_graphs: true,
            update_legend: false,
            bands: BandChoice::None,
            band_level: 0.95,
            plot_bands: true,
            max_iterations: 400,
            tolerance: 1e-9,
            scale_errors: true,
            covariance_matrix: false,
            correlation_matrix: false,
            algorithm: Algorithm::LevenbergMarquardt,
            auto_init: true,
            surface: None,
            rout: None,
            mask_outliers: false,
            find_x: None,
            find_y: None,
            residuals: ResidualOptions::default(),
            damping: None,
            xerr: XErrSettings::default(),
        }
    }
}

/// Origin's options of Linear Fit with X Error beyond the error columns (T832): the computation method, the
/// correlation of the x and y errors (York only), and the standard deviations of x and y (Deming only).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct XErrSettings {
    pub method: XErrMethod,
    /// Between -1 and 1; 0 for unrelated errors.
    pub correlation: f64,
    /// Deming's standard deviation of x and of y (only their ratio matters).
    pub sd_x: f64,
    pub sd_y: f64,
}

impl Default for XErrSettings {
    fn default() -> Self {
        XErrSettings { method: XErrMethod::York, correlation: 0.0, sd_x: 1.0, sd_y: 1.0 }
    }
}

/// The X and Y columns of a surface fit; `None` takes the sheet's own: the X column to the left
/// of the Z column, and the nearest Y column to its left.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SurfaceColumns {
    pub x: Option<ColumnId>,
    pub y: Option<ColumnId>,
}

/// The values a fit engine receives, already restricted to the chosen rows. Missing values are
/// left in place (as NaN); the engine drops those points and reports fitted values and residuals
/// in the same order as these slices.
#[derive(Debug, Clone, PartialEq)]
pub struct FitData {
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    /// Present for instrumental weighting (errors) and direct weighting (weights).
    pub y_error: Option<Vec<f64>>,
    /// The X errors of a [`FitModel::LinearXError`] fit or of an orthogonal distance regression.
    pub x_error: Option<Vec<f64>>,
    pub weighting: FitWeighting,
    pub confidence_level: f64,
    /// Iteration limit and tolerance of a nonlinear fit (see [`FitRequest`]).
    pub max_iterations: usize,
    pub tolerance: f64,
    /// See [`FitRequest::scale_errors`].
    pub scale_errors: bool,
    pub algorithm: Algorithm,
    /// See [`FitRequest::auto_init`].
    pub auto_init: bool,
    /// See [`FitRequest::rout`].
    pub rout: Option<f64>,
    /// See [`FitRequest::damping`].
    pub damping: Option<f64>,
    /// See [`FitRequest::xerr`].
    pub xerr: XErrSettings,
}

/// Computes the bands of a fitted model at the given x values and confidence level.
pub type BandFn = Box<dyn Fn(&[f64], f64) -> Result<Bands, FitError>>;

/// Gives the points of a fit with their weights and leverages, one per row that the engine received.
pub type PointsFn = Box<dyn Fn() -> FitPoints>;

/// What a fit engine returns: the report and the fitted model as a function of x, for the curve.
pub struct FittedModel {
    pub report: FitReport,
    pub curve: Box<dyn Fn(f64) -> f64>,
    /// Bands of the fitted model; `None` for an engine that cannot compute them (a request for
    /// bands is then an error).
    pub bands: Option<BandFn>,
    /// Quantities computed from the fitted parameters, such as `FWHM` of a peak or the
    /// half-life of a decay, as (name, value).
    pub derived: Vec<(String, f64)>,
    /// The curve in the form that Find X from Y and Find Y from X keep; `None` for an engine without one (a request
    /// for them is then an error).
    pub saved: Option<find_xy::SavedCurve>,
    /// The points as the residual analysis needs them; `None` for an engine that knows the regular residuals only.
    pub points: Option<PointsFn>,
    /// Indices (into the points of the fit, from its first row) of the outliers that ROUT left out; empty for
    /// every other engine.
    pub left_out: Vec<usize>,
}

/// One band column of the curve sheet.
#[derive(Debug, Clone, PartialEq)]
pub struct BandColumn {
    pub id: ColumnId,
    /// Plain words for legends, for example "lower confidence limit".
    pub what: &'static str,
    /// Prediction limits are drawn dotted, confidence limits dashed.
    pub prediction: bool,
}

/// What [`Project::fit_with`] did.
#[derive(Debug, Clone, PartialEq)]
pub struct FitOutcome {
    pub report: FitReport,
    pub book: WindowId,
    /// Index of the sheet that holds the source column.
    pub sheet: usize,
    /// Index of the parameter sheet; the statistics sheet follows it, then the curve sheet.
    pub param_sheet: usize,
    pub stats_sheet: usize,
    pub curve_sheet: usize,
    /// Sheet rows (0-based) of the outliers that ROUT left out, in increasing order; empty without ROUT. They are
    /// masked in the Y column when [`FitRequest::mask_outliers`] is set.
    pub outlier_rows: Vec<usize>,
    /// Indices of the sheets of Find X from Y and Find Y from X, when they were asked for.
    pub find_x_sheet: Option<usize>,
    pub find_y_sheet: Option<usize>,
    /// The residual analysis, when one was asked for.
    pub residuals: Option<Box<ResidualOutcome>>,
    pub fitted_column: ColumnId,
    pub residual_column: ColumnId,
    /// The residual column of each fitted Y column, in the order of the columns (T836; one for a single fit).
    pub residual_columns: Vec<ColumnId>,
    pub curve_x: ColumnId,
    pub curve_y: ColumnId,
    /// Bands written to the curve sheet, in the order lower and upper confidence limit, lower and
    /// upper prediction limit (only the requested pairs), with the level they belong to.
    pub band_columns: Vec<BandColumn>,
    pub bands: Option<Bands>,
    /// Whether the band columns are drawn when the graph is made by [`Project::plot_fit`].
    pub plot_bands: bool,
    /// Graphs to which the fitted curve was added.
    pub graphs: Vec<WindowId>,
    /// Derived quantities (see [`FittedModel::derived`]); also on the statistics sheet.
    pub derived: Vec<(String, f64)>,
    /// One sentence for a status line.
    pub message: String,
    /// A surface fit: `curve_x` and `curve_y` are then the X and Z columns of the grid sheet
    /// `curve_sheet` (its Y column is between them), and there is no graph of the fit.
    pub surface: bool,
}

/// What [`Project::fit_multi`] did.
#[derive(Debug, Clone, PartialEq)]
pub struct MultiFitOutcome {
    /// One outcome per fitted column, in request order.
    pub outcomes: Vec<FitOutcome>,
    /// Index of the sheet with the combined parameter table of a global fit (its statistics sheet
    /// follows it).
    pub summary_sheet: Option<usize>,
    /// One sentence for a status line.
    pub message: String,
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum FitRequestError {
    #[error(transparent)]
    Column(#[from] AnalysisError),
    #[error("instrumental weighting needs a Y-error column for {0}; set one column's designation to Y error")]
    NoErrorColumn(String),
    #[error("column {0} holds text and cannot be used as Y errors")]
    ErrorColumnNotNumeric(String),
    #[error("column {0} holds text and cannot be used as X errors")]
    XErrorColumnNotNumeric(String),
    #[error("a linear fit with X error needs an X-error column for {0}; set one column's designation to X error")]
    NoXErrorColumn(String),
    #[error("the confidence level must be between 0 and 1 (exclusive), not {0}")]
    BadConfidence(f64),
    #[error("{0}")]
    BadOption(String),
    #[error(transparent)]
    Fit(#[from] FitError),
}

/// The colors tried for a fitted curve, in order; the first one that is not close to a color
/// already used in the layer is taken.
const CURVE_COLORS: [Color; 5] = [
    Color::rgb(220, 30, 30),
    Color::rgb(30, 80, 220),
    Color::rgb(0, 150, 70),
    Color::rgb(235, 140, 0),
    Color::rgb(0, 0, 0),
];

fn color_distance(a: Color, b: Color) -> i32 {
    let d = |p: u8, q: u8| (i32::from(p) - i32::from(q)).abs();
    d(a.r, b.r) + d(a.g, b.g) + d(a.b, b.b)
}

/// A band limit as a thin dashed (confidence) or dotted (prediction) line in the curve's colour.
fn band_plot(layer: &crate::graph::Layer, x: ColumnId, band: &BandColumn, color: Color, model: &str) -> Plot {
    let mut line = LineStyle::solid(color, (layer.default_line.width_pt * 0.75).max(1.0));
    line.dash = if band.prediction { Dash::Dot } else { Dash::Dash };
    Plot {
        x: Some(x),
        y: band.id,
        y_error: None,
        rows: None,
        kind: PlotKind::Line,
        line,
        symbol: crate::graph::SymbolStyle { color, ..layer.default_symbol.clone() },
        label: Some(format!("{model} {}", band.what)),
        visible: true,
        auto_color: false,
        group: None,
        x_error: None,
        y_base: None,
        error: ErrorStyle::default(),
        hist: Default::default(),
        ridge: Default::default(),
        hexbin: Default::default(),
        parallel: Default::default(),
        treemap: Default::default(),
        indexed: None,
        stat: None,
        sunburst: Default::default(),
        pie: Default::default(),
        sankey: Default::default(),
        size_from: None,
        color_from: None,
        decor: Default::default(),
    }
}

/// Equally spaced values from `lo` to `hi`, both included.
fn linspace(lo: f64, hi: f64, n: usize) -> Vec<f64> {
    match n {
        0 => Vec::new(),
        1 => vec![lo],
        _ => (0..n).map(|i| if i + 1 == n { hi } else { lo + (hi - lo) * i as f64 / (n - 1) as f64 }).collect(),
    }
}

fn status_text(s: &FitStatus) -> String {
    match s {
        FitStatus::Converged => "Converged".to_string(),
        FitStatus::MaxIterations => "Stopped at the iteration limit".to_string(),
        FitStatus::Exact => "Exact (closed form)".to_string(),
        FitStatus::Other(t) => t.clone(),
    }
}

/// A new column for a result sheet.
fn sheet_column(
    project: &mut Project,
    ws: &mut Worksheet,
    designation: Designation,
    long_name: &str,
    units: &str,
    data: ColumnData,
) -> ColumnId {
    let id = project.new_column_id();
    let name = ws.next_short_name();
    ws.columns.push(Column::new(id, name, designation, data).with_labels(long_name, units, ""));
    id
}

/// Appends the covariance and correlation matrices a request asks for to a parameter sheet: one
/// column per parameter (long name = the parameter, comment = which matrix), rows in parameter
/// order, as Origin's report tables "Covariance Matrix" and "Correlation Matrix".
fn matrix_columns(project: &mut Project, ws: &mut Worksheet, report: &FitReport, request: &FitRequest) {
    let n = report.params.len();
    let mut add = |what: &str, m: &[f64]| {
        if m.len() != n * n {
            return;
        }
        for (j, p) in report.params.iter().enumerate() {
            let column: Vec<f64> = (0..n).map(|i| m[i * n + j]).collect();
            let id = sheet_column(project, ws, Designation::Y, &p.name, "", ColumnData::numeric(column));
            if let Some(c) = ws.column_mut(id) {
                c.comments = what.to_string();
            }
        }
    };
    if request.covariance_matrix {
        add("Covariance", &report.covariance);
    }
    if request.correlation_matrix {
        add("Correlation", &report.correlation());
    }
}

/// Rows of the statistics sheet: name, number, text.
fn stats_rows(r: &FitReport, derived: &[(String, f64)], source: &str, rows_note: &str) -> Vec<(String, f64, String)> {
    let nan = f64::NAN;
    let t = |n: &str, s: &str| (n.to_string(), nan, s.to_string());
    let v = |n: &str, x: f64| (n.to_string(), x, String::new());
    let mut out = vec![
        t("Model", &r.model),
        t("Equation", &r.equation),
        t("Data", source),
        t("Rows", rows_note),
        v("Number of points", r.stats.n_points as f64),
        v("Degrees of freedom", r.stats.dof as f64),
        v("Residual sum of squares", r.stats.rss),
        v("Reduced chi-square", r.stats.reduced_chi_sqr),
        v("R-square (COD)", r.stats.r_squared),
        v("Adj. R-square", r.stats.adj_r_squared),
    ];
    if let Some(p) = r.stats.pearson_r {
        out.push(v("Pearson's r", p));
    }
    if let Some(i) = r.stats.iterations {
        out.push(v("Iterations", i as f64));
    }
    out.push(t("Status", &status_text(&r.status)));
    out.push(v("Confidence level", r.confidence_level));
    if let Some(a) = &r.anova {
        out.extend([
            v("ANOVA model DF", a.model_df as f64),
            v("ANOVA model sum of squares", a.model_ss),
            v("ANOVA model mean square", a.model_ms),
            v("ANOVA error DF", a.error_df as f64),
            v("ANOVA error sum of squares", a.error_ss),
            v("ANOVA error mean square", a.error_ms),
            v("ANOVA corrected total DF", a.total_df as f64),
            v("ANOVA corrected total sum of squares", a.total_ss),
        ]);
        if a.uncorrected_total_ss.is_finite() {
            out.push(v("ANOVA uncorrected total sum of squares", a.uncorrected_total_ss));
        }
        out.extend([v("F value", a.f_value), v("Prob>F", a.prob_f)]);
    }
    for (name, value) in derived {
        out.push((name.clone(), *value, "derived from the fitted parameters".to_string()));
    }
    for w in &r.warnings {
        out.push(t("Warning", w));
    }
    out
}

/// What one Y column contributes to a fit (T836): its rows in the sheet, its input values and the labels its results
/// carry. [`Project::fit_with`] gathers one; [`Project::fit_concatenated`] gathers several and joins them.
struct FitPart {
    id: ColumnId,
    book: WindowId,
    sheet_index: usize,
    /// The chosen rows, as indices into the column (inclusive).
    first: usize,
    last: usize,
    /// Rows of the column (the length of its results).
    n_rows: usize,
    source_label: String,
    source_name: String,
    y_units: String,
    x_name: String,
    x_units: String,
    x_error_label: String,
    rows_note: String,
    data: FitData,
}

/// The rows of a concatenated fit, in words: "all rows of each column" or the range the rows setting gave (T836).
fn joined_rows_note(parts: &[FitPart]) -> String {
    if parts.iter().all(|p| p.first == 0 && p.last + 1 == p.n_rows) {
        return "all rows of each column".to_string();
    }
    let same = parts.iter().all(|p| (p.first, p.last) == (parts[0].first, parts[0].last));
    if same {
        return format!("{} to {} of each column", parts[0].first + 1, parts[0].last + 1);
    }
    parts.iter().map(|p| format!("{} {} to {}", p.source_name, p.first + 1, p.last + 1)).collect::<Vec<_>>().join("; ")
}

/// The rows `first..=last` inside the data range (Set As Begin / Set As End, T87) of `column`. A column without a range
/// keeps them; a range that holds none of them is refused, as a fit without rows would be.
fn inside_data_range(column: &Column, first: usize, last: usize) -> Result<(usize, usize), FitRequestError> {
    let Some(range) = column.data_range else { return Ok((first, last)) };
    let (start, end) = range.clip(first, last + 1);
    if start >= end {
        return Err(FitRequestError::BadOption(format!(
            "the data range of column {} (Set As Begin / Set As End) has no row among the chosen rows",
            column.short_name
        )));
    }
    Ok((start, end - 1))
}

/// The first and last row a fit of `column` reads: the rows setting inside the data ranges of `column` and of its X
/// column (T87). `x` holds one X value for each row of `column`. An X interval is looked for among the rows inside the
/// ranges only: where X repeats, its first run on the whole column may lie outside them.
fn chosen_rows(
    rows: RowRange,
    column: &Column,
    x_col: Option<&Column>,
    x: &[f64],
) -> Result<(usize, usize), FitRequestError> {
    let n = x.len();
    let narrowed = |(first, last): (usize, usize)| -> Result<(usize, usize), FitRequestError> {
        let (first, last) = inside_data_range(column, first, last)?;
        x_col.map_or(Ok((first, last)), |c| inside_data_range(c, first, last))
    };
    if !matches!(rows, RowRange::XBetween(..)) {
        return narrowed(resolve_rows(rows, &column.short_name, x, n)?);
    }
    let (start, end) = narrowed((0, n - 1))?;
    match resolve_rows(rows, &column.short_name, &x[start..=end], end + 1 - start) {
        Ok((first, last)) => Ok((start + first, start + last)),
        // The interval has rows, but only outside the ranges: the message names the range.
        Err(_) if resolve_rows(rows, &column.short_name, x, n).is_ok() => Err(FitRequestError::BadOption(format!(
            "the data range of column {} (Set As Begin / Set As End) has no row among the chosen rows",
            column.short_name
        ))),
        Err(e) => Err(e.into()),
    }
}

/// Joins one optional value list per column: all of them present, or none; a mix is an error (T836).
fn join_optional(values: Vec<Option<&[f64]>>, what: &str) -> Result<Option<Vec<f64>>, FitRequestError> {
    if values.iter().all(Option::is_none) {
        return Ok(None);
    }
    if values.iter().any(Option::is_none) {
        return Err(FitRequestError::BadOption(format!(
            "{what} must be given for every column of a concatenated fit or for none of them"
        )));
    }
    Ok(Some(values.iter().flatten().flat_map(|v| v.iter().copied()).collect()))
}

impl Project {
    /// The options that every fit needs, checked before anything is read.
    fn check_fit_options(request: &FitRequest) -> Result<(), FitRequestError> {
        if !(request.confidence_level > 0.0 && request.confidence_level < 1.0) {
            return Err(FitRequestError::BadConfidence(request.confidence_level));
        }
        if !(request.band_level > 0.0 && request.band_level < 1.0) {
            return Err(FitRequestError::BadConfidence(request.band_level));
        }
        if let Some((a, b)) = request.curve_range
            && !(a.is_finite() && b.is_finite() && a < b)
        {
            return Err(FitRequestError::BadOption(format!(
                "the X range of the fitted curve must run from a smaller to a larger number, not {a} to {b}"
            )));
        }
        if !(request.tolerance > 0.0 && request.tolerance.is_finite()) {
            return Err(FitRequestError::BadOption(format!(
                "the tolerance must be a positive number, not {}",
                request.tolerance
            )));
        }
        if request.curve_points < 2 || request.curve_points > 1_000_000 {
            return Err(FitRequestError::BadOption(format!(
                "the fitted curve needs between 2 and 1000000 points, not {}",
                request.curve_points
            )));
        }
        find_xy::check(request)?;
        Ok(())
    }

    /// Reads the input of one column of a fit from its sheet: the chosen rows of the Y column with its X column,
    /// weights and errors. Changes nothing.
    fn gather_fit_input(&self, request: &FitRequest) -> Result<FitPart, FitRequestError> {
        let id = request.y;
        let (book, sheet, column) = self.locate(id).ok_or(AnalysisError::NoSuchColumn(id))?;
        let book_id = book.id;
        let sheet_index = book.sheets.iter().position(|s| s.column(id).is_some()).expect("located here");
        let index = sheet.column_index(id).expect("located here");
        let y_all =
            sheet.values_in_range(column).ok_or_else(|| AnalysisError::NotNumeric(column.short_name.clone()))?;
        if y_all.is_empty() {
            return Err(AnalysisError::Empty(column.short_name.clone()).into());
        }
        let x_col = sheet.x_for(index).filter(|x| x.id != id && x.data.is_numeric());
        let mut x_all: Vec<f64> = match x_col.and_then(Column::numeric) {
            Some(v) => (0..y_all.len()).map(|i| v.get(i).copied().unwrap_or(f64::NAN)).collect(),
            None => (1..=y_all.len()).map(|i| i as f64).collect(),
        };
        // Set As Begin / Set As End of the X column: its rows outside the range are missing (T87).
        if let Some(range) = x_col.and_then(|c| c.data_range) {
            for (i, v) in x_all.iter_mut().enumerate() {
                if !range.contains(i) {
                    *v = f64::NAN;
                }
            }
        }
        // The chosen rows are narrowed to the data ranges of Y and of X (T87): the fit, its notes and its fitted and
        // residual columns use only those rows.
        let (first, last) = chosen_rows(request.rows, column, x_col, &x_all)?;
        let y_error = match request.weighting {
            FitWeighting::Instrumental | FitWeighting::Direct => {
                let err_col = match request.y_error {
                    Some(e) => Some(self.column(e).ok_or(AnalysisError::NoSuchColumn(e))?),
                    None => sheet.y_error_for(index),
                }
                .ok_or_else(|| FitRequestError::NoErrorColumn(column.short_name.clone()))?;
                let e = err_col
                    .numeric()
                    .ok_or_else(|| FitRequestError::ErrorColumnNotNumeric(err_col.short_name.clone()))?;
                Some((first..=last).map(|i| e.get(i).copied().unwrap_or(f64::NAN)).collect())
            }
            _ => None,
        };
        let x_error = self.gather_x_error(request, sheet, index, column, first, last)?;
        let data = FitData {
            x: x_all[first..=last].to_vec(),
            y: y_all[first..=last].to_vec(),
            y_error,
            x_error,
            weighting: request.weighting,
            confidence_level: request.confidence_level,
            max_iterations: request.max_iterations,
            tolerance: request.tolerance,
            scale_errors: request.scale_errors,
            algorithm: request.algorithm,
            auto_init: request.auto_init,
            rout: request.rout,
            damping: request.damping,
            xerr: request.xerr,
        };
        let x_error_label =
            self.x_error_column(request, sheet, index)?.map_or_else(|| "none (1 for every point)".into(), column_label);
        let rows_note = if first == 0 && last + 1 == y_all.len() {
            format!("all {} rows", y_all.len())
        } else {
            format!("{} to {}", first + 1, last + 1)
        };
        Ok(FitPart {
            id,
            book: book_id,
            sheet_index,
            first,
            last,
            n_rows: y_all.len(),
            source_label: column_label(column),
            source_name: column.display_name().to_string(),
            y_units: column.units.clone(),
            x_name: x_col.map_or_else(|| "Row".to_string(), |c| c.display_name().to_string()),
            x_units: x_col.map_or_else(String::new, |c| c.units.clone()),
            x_error_label,
            rows_note,
            data,
        })
    }

    /// Fits one column with the given engine and places the results (see the module text).
    ///
    /// `engine` receives the X, Y and Y-error values of the chosen rows and returns the report
    /// with the fitted model. Callers normally use [`Project::fit`], which picks the engine of
    /// `argos-fit` from the request's model; tests and special models pass their own.
    pub fn fit_with(
        &mut self,
        request: &FitRequest,
        engine: impl FnOnce(&FitData) -> Result<FittedModel, FitError>,
    ) -> Result<FitOutcome, FitRequestError> {
        Self::check_fit_options(request)?;
        // ----- gather the input (no changes yet) -------------------------------------
        let part = self.gather_fit_input(request)?;
        // ----- fit (still no changes) ------------------------------------------------
        let fitted = engine(&part.data)?;
        let outlier_rows: Vec<usize> = fitted.left_out.iter().map(|i| part.first + i).collect();
        let mut outcome = self.place_fit(request, std::slice::from_ref(&part), &part.data, fitted)?;
        outcome.outlier_rows = outlier_rows;
        // The masks come after the fit, so the numbers above are those of the unmasked column (T535).
        if request.mask_outliers && request.rout.is_some() && !outcome.outlier_rows.is_empty() {
            let cells: Vec<DataCell> =
                outcome.outlier_rows.iter().map(|&row| DataCell { column: request.y, row }).collect();
            self.mask_data_cells(&cells, true).map_err(|e| FitRequestError::BadOption(e.to_string()))?;
            outcome.message = format!("{}; {} outlier(s) masked", outcome.message, outcome.outlier_rows.len());
        }
        Ok(outcome)
    }

    /// Fits several Y columns of one sheet as one data set (Origin's "Concatenate Fit", T836): the points of the
    /// columns, in the order given, are fitted once with one set of parameters and one curve. Each column keeps its
    /// own X column, rows and weights. One column is the same as [`Project::fit`].
    ///
    /// Refused with a message: a surface fit, ROUT, and residual columns, outliers and residual plots (they would
    /// need the rows of each column). The statistics are those of one data set holding all the points.
    pub fn fit_concatenated(&mut self, requests: &[FitRequest]) -> Result<FitOutcome, FitRequestError> {
        let first = requests.first().ok_or_else(|| FitRequestError::BadOption("no column to fit".into()))?;
        if requests.len() == 1 {
            return self.fit(first);
        }
        Self::check_fit_options(first)?;
        for (i, r) in requests.iter().enumerate() {
            if r.surface.is_some() {
                return Err(FitRequestError::BadOption("a concatenated fit cannot be a surface fit".into()));
            }
            if r.model != first.model {
                return Err(FitRequestError::BadOption("all columns of a concatenated fit need the same model".into()));
            }
            if requests[..i].iter().any(|q| q.y == r.y) {
                return Err(FitRequestError::BadOption("a column is listed twice in a concatenated fit".into()));
            }
            if r.rout.is_some() {
                return Err(FitRequestError::BadOption(
                    "ROUT (robust fit and outliers) is not available for a concatenated fit".into(),
                ));
            }
            if !r.residuals.columns.is_empty() || r.residuals.outliers || !r.residuals.plots.is_empty() {
                return Err(FitRequestError::BadOption(
                    "residual columns, outliers and residual plots are not available for a concatenated fit; \
                     R value, Root-MSE, norm and the lack-of-fit test are"
                        .into(),
                ));
            }
        }
        let mut parts = Vec::with_capacity(requests.len());
        for r in requests {
            Self::check_fit_options(r)?;
            parts.push(self.gather_fit_input(r)?);
        }
        let head = &parts[0];
        if parts.iter().any(|p| p.book != head.book || p.sheet_index != head.sheet_index) {
            return Err(FitRequestError::BadOption(
                "the columns of a concatenated fit must all be in one sheet".into(),
            ));
        }
        let mut data = head.data.clone();
        data.x = parts.iter().flat_map(|p| p.data.x.iter().copied()).collect();
        data.y = parts.iter().flat_map(|p| p.data.y.iter().copied()).collect();
        data.y_error = join_optional(parts.iter().map(|p| p.data.y_error.as_deref()).collect(), "the Y errors")?;
        data.x_error = join_optional(parts.iter().map(|p| p.data.x_error.as_deref()).collect(), "the X errors")?;
        let fitted = run_engine(&first.model, &first.params, &data)?;
        self.place_fit(first, &parts, &data, fitted)
    }

    /// Writes the results of a fit of one or more columns (T836): the fitted and residual columns beside each Y
    /// column, the parameter, statistics, curve and band sheets, the Find X and Find Y sheets, and the curve in every
    /// graph that shows one of the Y columns. `data` holds the points of all parts in order.
    fn place_fit(
        &mut self,
        request: &FitRequest,
        parts: &[FitPart],
        data: &FitData,
        fitted: FittedModel,
    ) -> Result<FitOutcome, FitRequestError> {
        let head = &parts[0];
        let joined = parts.len() > 1;
        let book_id = head.book;
        let sheet_index = head.sheet_index;
        let source_name = parts.iter().map(|p| p.source_name.as_str()).collect::<Vec<_>>().join(", ");
        let source_label = parts.iter().map(|p| p.source_label.as_str()).collect::<Vec<_>>().join("; ");
        let rows_note = if joined { joined_rows_note(parts) } else { head.rows_note.clone() };
        let y_units = head.y_units.clone();
        let x_name = head.x_name.clone();
        let x_units = head.x_units.clone();

        let mut report = fitted.report;
        if report.fitted.len() != data.y.len() || report.residuals.len() != data.y.len() {
            return Err(FitRequestError::BadOption(format!(
                "the fit engine returned {} fitted values for {} points",
                report.fitted.len(),
                data.y.len()
            )));
        }
        if (request.find_x.is_some() || request.find_y.is_some()) && fitted.saved.is_none() {
            return Err(FitRequestError::BadOption("this fit engine offers no Find X from Y and Find Y from X".into()));
        }
        // The curve spans the X range of the points that took part in the fit.
        let used = data.x.iter().zip(&data.y).zip(&report.fitted).filter(|(_, f)| f.is_finite());
        let range = argos_fit::find_xy::DataRange::of(used.map(|((x, y), _)| (*x, *y)))
            .ok_or(FitError::TooFewPoints { have: 0, need: report.params.len().max(1) })?;
        let (lo, hi) = request.curve_range.unwrap_or(range.x);
        let curve_x = linspace(lo, hi, request.curve_points);
        let curve_y: Vec<f64> = curve_x.iter().map(|x| (fitted.curve)(*x)).collect();
        let bands = if request.bands == BandChoice::None {
            None
        } else {
            let band_fn = fitted.bands.as_ref().ok_or_else(|| {
                FitRequestError::BadOption("this fit engine cannot compute confidence or prediction bands".into())
            })?;
            let computed = band_fn(&curve_x, request.band_level)?;
            // With no degrees of freedom (or a singular covariance) every limit is undefined:
            // write and draw nothing, and say so, instead of adding empty columns and plots.
            let any_finite = [&computed.conf_lower, &computed.conf_upper, &computed.pred_lower, &computed.pred_upper]
                .iter()
                .any(|v| v.iter().any(|x| x.is_finite()));
            if any_finite {
                Some(computed)
            } else {
                report.warnings.push(
                    "confidence and prediction bands are undefined (no degrees of freedom or a singular covariance), so none were written"
                        .into(),
                );
                None
            }
        };

        let independent =
            residuals::Independent { name: x_name.clone(), units: x_units.clone(), values: data.x.as_slice() };
        let points = fitted.points.as_ref().filter(|_| !request.residuals.is_empty()).map(|f| f());
        let mut analysis =
            residuals::prepare(&request.residuals, &mut report, &data.y, vec![independent], points, head.first)?;
        let residual_labels = residuals::Labels { source: &source_name, units: &y_units, model: &report.model };

        // ----- change the project ----------------------------------------------------------
        // One fitted and one residual column beside each Y column, its own rows padded with missing values.
        let mut result_ids = Vec::with_capacity(parts.len());
        let mut residual_at = 0;
        let mut start = 0;
        for (k, part) in parts.iter().enumerate() {
            let len = part.last + 1 - part.first;
            let align = |values: &[f64]| {
                let mut out = vec![f64::NAN; part.n_rows];
                out[part.first..=part.last].copy_from_slice(values);
                out
            };
            let fitted_values = align(&report.fitted[start..start + len]);
            let residual_values = align(&report.residuals[start..start + len]);
            start += len;
            let fitted_id = self.new_column_id();
            let residual_id = self.new_column_id();
            let at = {
                let ws = &mut self.workbook_mut(book_id).expect("workbook exists").sheets[sheet_index];
                let mut at = ws.column_index(part.id).expect("source column exists") + 1;
                while at < ws.columns.len()
                    && matches!(
                        ws.columns[at].designation,
                        Designation::YError | Designation::XError | Designation::Label
                    )
                {
                    at += 1;
                }
                let fitted_name = ws.next_short_name();
                ws.columns.insert(
                    at,
                    Column::new(fitted_id, fitted_name, Designation::Y, ColumnData::numeric(fitted_values))
                        .with_labels(&format!("Fitted {}", part.source_name), &part.y_units, &report.model)
                        .as_fit_result(),
                );
                let residual_name = ws.next_short_name();
                ws.columns.insert(
                    at + 1,
                    Column::new(residual_id, residual_name, Designation::Y, ColumnData::numeric(residual_values))
                        .with_labels(&format!("Residual of {}", part.source_name), &part.y_units, &report.model)
                        .as_fit_result(),
                );
                at + 1
            };
            if k == 0 {
                residual_at = at;
            }
            result_ids.push((fitted_id, residual_id));
        }
        if let Some(a) = &mut analysis {
            self.add_residual_columns(a, book_id, sheet_index, residual_at, &residual_labels);
        }

        let sheets = &self.workbook(book_id).expect("workbook exists").sheets;
        // The parameter sheet and its "Stats" companion share a number; take the first number
        // for which neither name is in use (a sheet may have been renamed or deleted since).
        let taken = |name: &str| sheets.iter().any(|s| s.name.eq_ignore_ascii_case(name));
        let param_name = (1..)
            .map(|n| format!("{}{n}", request.model.sheet_prefix()))
            .find(|name| !taken(name) && !taken(&format!("{name}Stats")))
            .expect("the name sequence is unbounded");
        let mut param_ws = Worksheet::new(param_name.clone());
        let mut stats_ws = Worksheet::new(format!("{param_name}Stats"));
        let mut curve_ws = Worksheet::new(free_sheet_name(sheets, "FitCurve"));

        let p = &report.params;
        let numbers = |f: &dyn Fn(&argos_fit::Parameter) -> f64| ColumnData::numeric(p.iter().map(f).collect());
        let level = format!("{}%", (report.confidence_level * 100.0 * 1e6).round() / 1e6);
        let param_columns: Vec<(Designation, String, ColumnData)> = vec![
            (Designation::Label, "Parameter".into(), ColumnData::text(p.iter().map(|q| q.name.clone()).collect())),
            (Designation::Y, "Value".into(), numbers(&|q| q.value)),
            (Designation::Y, "Standard Error".into(), numbers(&|q| q.std_error)),
            (Designation::Y, "t-Value".into(), numbers(&|q| q.t_value)),
            (Designation::Y, "Prob>|t|".into(), numbers(&|q| q.prob_t)),
            (Designation::Y, format!("LCL ({level})"), numbers(&|q| q.lcl)),
            (Designation::Y, format!("UCL ({level})"), numbers(&|q| q.ucl)),
            (Designation::Y, "Dependency".into(), numbers(&|q| q.dependency)),
            (
                Designation::Label,
                "Fixed".into(),
                ColumnData::text(p.iter().map(|q| if q.fixed { "Fixed".into() } else { String::new() }).collect()),
            ),
        ];
        for (designation, name, data) in param_columns {
            sheet_column(self, &mut param_ws, designation, &name, "", data);
        }
        matrix_columns(self, &mut param_ws, &report, request);

        let mut rows = stats_rows(&report, &fitted.derived, &source_label, &rows_note);
        if request.model == FitModel::LinearXError {
            let xerr = request.xerr;
            let mut extra =
                vec![("Computation method".to_string(), f64::NAN, xerr_method_label(xerr.method).to_string())];
            match xerr.method {
                XErrMethod::York => {
                    extra.push(("Correlation of X and Y errors".into(), xerr.correlation, String::new()))
                }
                XErrMethod::Deming => {
                    extra.push(("Standard deviation of X".into(), xerr.sd_x, String::new()));
                    extra.push(("Standard deviation of Y".into(), xerr.sd_y, String::new()));
                }
                XErrMethod::Fv => {}
            }
            rows.splice(4..4, extra);
        }
        if fits_x_errors(request) {
            rows.insert(4, ("Iteration algorithm".into(), f64::NAN, request.algorithm.label().into()));
            // Each column may have its own X-error column: the distinct ones, joined as the Data row joins the columns.
            let mut x_error_labels: Vec<&str> = Vec::new();
            for p in parts {
                if !x_error_labels.contains(&p.x_error_label.as_str()) {
                    x_error_labels.push(p.x_error_label.as_str());
                }
            }
            rows.insert(5, ("X errors".into(), f64::NAN, x_error_labels.join("; ")));
        }
        if joined {
            rows.insert(4, ("Multiple datasets".into(), f64::NAN, "Concatenate Fit".into()));
        }
        if let Some(a) = &analysis {
            a.add_rows(&mut rows);
        }
        sheet_column(
            self,
            &mut stats_ws,
            Designation::Label,
            "Quantity",
            "",
            ColumnData::text(rows.iter().map(|r| r.0.clone()).collect()),
        );
        sheet_column(
            self,
            &mut stats_ws,
            Designation::Y,
            "Value",
            "",
            ColumnData::numeric(rows.iter().map(|r| r.1).collect()),
        );
        sheet_column(
            self,
            &mut stats_ws,
            Designation::Label,
            "Text",
            "",
            ColumnData::text(rows.iter().map(|r| r.2.clone()).collect()),
        );

        let curve_x_id =
            sheet_column(self, &mut curve_ws, Designation::X, &x_name, &x_units, ColumnData::numeric(curve_x));
        let curve_y_id = sheet_column(
            self,
            &mut curve_ws,
            Designation::Y,
            &format!("Fit of {source_name}"),
            &y_units,
            ColumnData::numeric(curve_y),
        );
        if let Some(c) = curve_ws.column_mut(curve_y_id) {
            c.comments = report.model.clone();
        }
        // Bands: lower and upper confidence limit, then lower and upper prediction limit, as
        // Origin orders them. The level is part of the comment so that it survives renaming.
        let mut band_columns: Vec<BandColumn> = Vec::new();
        if let Some(b) = &bands {
            let level = format!("{}%", (b.level * 100.0 * 1e6).round() / 1e6);
            let mut add = |ws: &mut Worksheet, prefix: &str, what: &'static str, prediction: bool, values: &[f64]| {
                let id = sheet_column(
                    self,
                    ws,
                    Designation::Y,
                    &format!("{prefix} of {source_name} ({level})"),
                    &y_units,
                    ColumnData::numeric(values.to_vec()),
                );
                if let Some(c) = ws.column_mut(id) {
                    c.comments = format!("{what}, {level} confidence level");
                }
                band_columns.push(BandColumn { id, what, prediction });
            };
            if request.bands.confidence() {
                add(&mut curve_ws, "LCL", "lower confidence limit", false, &b.conf_lower);
                add(&mut curve_ws, "UCL", "upper confidence limit", false, &b.conf_upper);
            }
            if request.bands.prediction() {
                add(&mut curve_ws, "LPL", "lower prediction limit", true, &b.pred_lower);
                add(&mut curve_ws, "UPL", "upper prediction limit", true, &b.pred_upper);
            }
        }

        let param_name = param_ws.name.clone();
        let b = self.workbook_mut(book_id).expect("workbook exists");
        b.sheets.push(param_ws);
        let param_sheet = b.sheets.len() - 1;
        b.sheets.push(stats_ws);
        b.sheets.push(curve_ws);
        let (stats_sheet, curve_sheet) = (param_sheet + 1, param_sheet + 2);
        let labels = find_xy::FindLabels {
            x_units: &x_units,
            y_units: &y_units,
            comment: &format!("{} fit of {source_label}", report.model),
        };
        let (find_x_sheet, find_y_sheet) = self.add_find_sheets(book_id, request, fitted.saved, range, &labels)?;

        let mut graphs = Vec::new();
        if request.add_to_graphs {
            let label = format!("{} fit", report.model);
            let ids: Vec<ColumnId> = parts.iter().map(|p| p.id).collect();
            for window in &mut self.windows {
                let crate::project::Window::Graph(g) = window else { continue };
                let mut touched = false;
                for layer in &mut g.layers {
                    // The first of the columns (in the order given) that this layer plots owns the curve.
                    let Some(owner) = ids.iter().copied().find(|c| layer.plots.iter().any(|pl| pl.y == *c)) else {
                        continue;
                    };
                    let used: Vec<Color> = layer.plots.iter().map(|pl| pl.line.color).collect();
                    let color = CURVE_COLORS
                        .iter()
                        .copied()
                        .find(|c| used.iter().all(|u| color_distance(*c, *u) > 120))
                        .unwrap_or(CURVE_COLORS[0]);
                    layer.plots.push(Plot {
                        x: Some(curve_x_id),
                        y: curve_y_id,
                        y_error: None,
                        rows: None,
                        kind: PlotKind::Line,
                        line: LineStyle::solid(color, layer.default_line.width_pt.max(1.5)),
                        symbol: crate::graph::SymbolStyle { color, ..layer.default_symbol.clone() },
                        label: Some(label.clone()),
                        visible: true,
                        auto_color: false,
                        group: None,
                        x_error: None,
                        y_base: None,
                        error: ErrorStyle::default(),
                        hist: Default::default(),
                        ridge: Default::default(),
                        hexbin: Default::default(),
                        parallel: Default::default(),
                        treemap: Default::default(),
                        indexed: None,
                        stat: None,
                        sunburst: Default::default(),
                        pie: Default::default(),
                        sankey: Default::default(),
                        size_from: None,
                        color_from: None,
                        decor: Default::default(),
                    });
                    if request.update_legend {
                        layer.legend.reconstruct();
                    }
                    // In a stacked layer the fitted curve moves with its data.
                    layer.plot_offset_mut(curve_y_id).follows = Some(owner);
                    if request.plot_bands {
                        let line_color = layer.plots.last().map_or(CURVE_COLORS[0], |pl| pl.line.color);
                        for band in &band_columns {
                            let plot = band_plot(layer, curve_x_id, band, line_color, &report.model);
                            let band_y = plot.y;
                            layer.plots.push(plot);
                            // The confidence bands move with the data too.
                            layer.plot_offset_mut(band_y).follows = Some(owner);
                        }
                    }
                    touched = true;
                }
                if touched {
                    graphs.push(g.id);
                }
            }
        }

        let residuals = analysis.map(|a| Box::new(self.add_residual_results(a, book_id, &residual_labels)));

        let r2 = if report.stats.r_squared.is_finite() {
            format!(", R\u{b2} = {}", crate::format::format_general(report.stats.r_squared, 6))
        } else {
            String::new()
        };
        let curve_note = if graphs.is_empty() { String::new() } else { ", curve added to the graph".to_string() };
        let message = if joined {
            format!(
                "Concatenate fit {} to {} columns ({source_label}): {} points{r2}; parameters in sheet {param_name}{curve_note}",
                report.model,
                parts.len(),
                report.stats.n_points,
            )
        } else {
            format!(
                "Fit {} to {}: {} points{r2}; parameters in sheet {param_name}{curve_note}",
                report.model, source_label, report.stats.n_points,
            )
        };
        let (fitted_column, residual_column) = result_ids[0];
        Ok(FitOutcome {
            report,
            book: book_id,
            sheet: sheet_index,
            param_sheet,
            stats_sheet,
            curve_sheet,
            find_x_sheet,
            find_y_sheet,
            residuals,
            outlier_rows: Vec::new(),
            fitted_column,
            residual_column,
            residual_columns: result_ids.iter().map(|(_, r)| *r).collect(),
            curve_x: curve_x_id,
            curve_y: curve_y_id,
            band_columns,
            bands,
            plot_bands: request.plot_bands,
            graphs,
            derived: fitted.derived,
            message,
            surface: false,
        })
    }

    /// Fits one column with the engine of `argos-fit` that the request's model calls for, and
    /// places the results (see the module text and [`Project::fit_with`]).
    pub fn fit(&mut self, request: &FitRequest) -> Result<FitOutcome, FitRequestError> {
        if request.surface.is_some() {
            return self.fit_surface(request);
        }
        let model = request.model.clone();
        let settings = request.params.clone();
        self.fit_with(request, move |data| run_engine(&model, &settings, data))
    }

    /// The X-error column of a fit with X errors: the chosen one, else that of the Y column or of its X column.
    fn x_error_column<'a>(
        &'a self,
        request: &FitRequest,
        sheet: &'a Worksheet,
        index: usize,
    ) -> Result<Option<&'a Column>, FitRequestError> {
        if let Some(e) = request.x_error {
            return Ok(Some(self.column(e).ok_or(AnalysisError::NoSuchColumn(e))?));
        }
        Ok(own_x_error(sheet, index))
    }

    /// The X-error values of the chosen rows, for a fit with X errors. A straight line needs them; an orthogonal
    /// distance regression takes 1 without them.
    fn gather_x_error(
        &self,
        request: &FitRequest,
        sheet: &Worksheet,
        index: usize,
        column: &Column,
        first: usize,
        last: usize,
    ) -> Result<Option<Vec<f64>>, FitRequestError> {
        if request.model != FitModel::LinearXError && !fits_x_errors(request) {
            return Ok(None);
        }
        // Deming's method uses no error columns (T832).
        if request.model == FitModel::LinearXError && request.xerr.method == XErrMethod::Deming {
            return Ok(None);
        }
        let Some(err_col) = self.x_error_column(request, sheet, index)? else {
            return match request.model {
                FitModel::LinearXError => Err(FitRequestError::NoXErrorColumn(column.short_name.clone())),
                _ => Ok(None),
            };
        };
        let e = err_col.numeric().ok_or_else(|| FitRequestError::XErrorColumnNotNumeric(err_col.short_name.clone()))?;
        Ok(Some((first..=last).map(|i| e.get(i).copied().unwrap_or(f64::NAN)).collect()))
    }

    /// The values a fit of this request would hand to the engine: the X, Y and weight or error
    /// values of the chosen rows (the same gathering as [`Project::fit_with`]).
    fn collect_fit_data(&self, request: &FitRequest) -> Result<FitData, FitRequestError> {
        let id = request.y;
        let (_, sheet, column) = self.locate(id).ok_or(AnalysisError::NoSuchColumn(id))?;
        let index = sheet.column_index(id).expect("located here");
        // Masked cells and filter-hidden rows are missing values, as in fit_with (T256).
        let y_all =
            sheet.values_in_range(column).ok_or_else(|| AnalysisError::NotNumeric(column.short_name.clone()))?;
        if y_all.is_empty() {
            return Err(AnalysisError::Empty(column.short_name.clone()).into());
        }
        let x_col = sheet.x_for(index).filter(|x| x.id != id && x.data.is_numeric());
        let mut x_all: Vec<f64> = match x_col.and_then(Column::numeric) {
            Some(v) => (0..y_all.len()).map(|i| v.get(i).copied().unwrap_or(f64::NAN)).collect(),
            None => (1..=y_all.len()).map(|i| i as f64).collect(),
        };
        // Set As Begin / Set As End of the X column: its rows outside the range are missing (T87).
        if let Some(range) = x_col.and_then(|c| c.data_range) {
            for (i, v) in x_all.iter_mut().enumerate() {
                if !range.contains(i) {
                    *v = f64::NAN;
                }
            }
        }
        // The chosen rows are narrowed to the data ranges of Y and of X (T87): the fit, its notes and its fitted and
        // residual columns use only those rows.
        let (first, last) = chosen_rows(request.rows, column, x_col, &x_all)?;
        let y_error = match request.weighting {
            FitWeighting::Instrumental | FitWeighting::Direct => {
                let err_col = match request.y_error {
                    Some(e) => Some(self.column(e).ok_or(AnalysisError::NoSuchColumn(e))?),
                    None => sheet.y_error_for(index),
                }
                .ok_or_else(|| FitRequestError::NoErrorColumn(column.short_name.clone()))?;
                let e = err_col
                    .numeric()
                    .ok_or_else(|| FitRequestError::ErrorColumnNotNumeric(err_col.short_name.clone()))?;
                Some((first..=last).map(|i| e.get(i).copied().unwrap_or(f64::NAN)).collect())
            }
            _ => None,
        };
        let x_error = self.gather_x_error(request, sheet, index, column, first, last)?;
        Ok(FitData {
            x: x_all[first..=last].to_vec(),
            y: y_all[first..=last].to_vec(),
            y_error,
            x_error,
            weighting: request.weighting,
            confidence_level: request.confidence_level,
            max_iterations: request.max_iterations,
            tolerance: request.tolerance,
            scale_errors: request.scale_errors,
            algorithm: request.algorithm,
            auto_init: request.auto_init,
            rout: request.rout,
            damping: request.damping,
            xerr: request.xerr,
        })
    }

    /// A stamp of the numbers a fit of `request` reads: X, Y (and Z), weights and errors of the
    /// chosen rows, with masked and filtered cells missing. It changes when a fitted point or
    /// weight changes and not otherwise. `None` when they cannot be gathered.
    pub fn fit_data_stamp(&self, request: &FitRequest) -> Option<u64> {
        let (data, ys) = if request.surface.is_some() {
            let input = self.surface_input(request).ok()?;
            (input.data, input.ys)
        } else {
            (self.collect_fit_data(request).ok()?, Vec::new())
        };
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        for values in [Some(&data.x), Some(&data.y), Some(&ys), data.y_error.as_ref(), data.x_error.as_ref()] {
            values.map(Vec::len).hash(&mut hasher);
            for v in values.into_iter().flatten() {
                // Every NaN is the same missing value.
                if v.is_nan() { f64::NAN } else { *v }.to_bits().hash(&mut hasher);
            }
        }
        Some(hasher.finish())
    }

    /// Fits several columns with one model. With `shared` of `None` the fits are independent: each
    /// request is fitted as by [`Project::fit`] and gets its own result sheets. With the names of
    /// the shared parameters (possibly none) it is a global fit: one fit of all the datasets
    /// together (Origin's "Global Fit"), whose shared parameters take one value for all of them
    /// and whose statistics are those of all the points; every dataset still gets its result
    /// sheets, curve and fitted columns, and one more pair of sheets (`FitNLGlobal1` and its
    /// `Stats`) holds the combined table. All requests must use the model, parameter settings,
    /// weighting, iteration limit and tolerance of the first one.
    pub fn fit_multi(
        &mut self,
        requests: &[FitRequest],
        shared: Option<&[String]>,
    ) -> Result<MultiFitOutcome, FitRequestError> {
        let first = requests.first().ok_or_else(|| FitRequestError::BadOption("no column to fit".into()))?;
        let Some(shared) = shared else {
            let mut outcomes = Vec::new();
            for r in requests {
                outcomes.push(self.fit(r)?);
            }
            let message = format!("Fitted {} columns independently", outcomes.len());
            return Ok(MultiFitOutcome { outcomes, summary_sheet: None, message });
        };
        if !matches!(first.model, FitModel::BuiltIn(_) | FitModel::Formula { .. } | FitModel::Fdf(_)) {
            return Err(FitError::BadFunction(
                "a global fit needs a nonlinear function (a straight line or polynomial has no shared parameters)"
                    .into(),
            )
            .into());
        }
        let (func, library_name) = nl_function(&first.model, &first.params)?;
        if requests.iter().any(|r| r.residuals.lack_of_fit) {
            return Err(FitRequestError::BadOption(
                "the lack-of-fit test is for one fit of one column, not for a global fit".into(),
            ));
        }
        if let Some(bad) = shared.iter().find(|s| !func.params.iter().any(|p| &p.name == *s)) {
            let known: Vec<&str> = func.params.iter().map(|p| p.name.as_str()).collect();
            return Err(unknown_param(bad, &known).into());
        }
        let flags: Vec<bool> = func.params.iter().map(|p| shared.contains(&p.name)).collect();
        let mut sets = Vec::new();
        let mut extra = Vec::new();
        for r in requests {
            let d = self.collect_fit_data(r)?;
            extra.push(d.y_error.clone().unwrap_or_default());
            sets.push(argos_fit::global::GlobalDataset { x: d.x, y: d.y });
        }
        let weights: Vec<argos_fit::Weighting> = extra
            .iter()
            .map(|e: &Vec<f64>| match first.weighting {
                FitWeighting::None => argos_fit::Weighting::None,
                FitWeighting::Statistical => argos_fit::Weighting::Statistical,
                FitWeighting::Instrumental => argos_fit::Weighting::Instrumental(e.clone()),
                FitWeighting::Direct => argos_fit::Weighting::Direct(e.clone()),
            })
            .collect();
        let mut go = argos_fit::global::GlobalOptions::new(flags);
        go.weighting = match first.weighting {
            FitWeighting::None => argos_fit::global::GlobalWeighting::None,
            FitWeighting::Statistical => argos_fit::global::GlobalWeighting::Statistical,
            FitWeighting::Instrumental => argos_fit::global::GlobalWeighting::Instrumental(extra),
            FitWeighting::Direct => argos_fit::global::GlobalWeighting::Direct(extra),
        };
        go.max_iterations = first.max_iterations;
        go.algorithm = first.algorithm;
        go.damping = requests[0].damping;
        go.tolerance = first.tolerance;
        go.confidence_level = first.confidence_level;
        let scaled = first.scale_errors || first.weighting == FitWeighting::None;
        go.scale_errors = Some(scaled);
        let fit = argos_fit::global::fit_global(&func, &sets, &go)?;

        let points = if requests.iter().all(|r| r.residuals.is_empty()) {
            vec![None; sets.len()]
        } else {
            let weights: Vec<Vec<f64>> = weights
                .iter()
                .zip(&sets)
                .zip(&fit.datasets)
                .map(|((w, set), report)| point_weights(w, &set.y, &report.fitted))
                .collect();
            let all = argos_fit::residuals::global_points(&func, &fit.datasets, &sets, &weights, &go.shared);
            all.into_iter().map(Some).collect()
        };
        let func = std::rc::Rc::new(func);
        let mut outcomes = Vec::new();
        for ((request, report), points) in requests.iter().zip(fit.datasets.iter().cloned()).zip(points) {
            let values: Vec<f64> = report.params.iter().map(|p| p.value).collect();
            let derived = library_name
                .as_ref()
                .map(|n| argos_fit::library::derived_values(n, &report.params))
                .unwrap_or_default();
            let (for_curve, for_bands, view) = (func.clone(), func.clone(), report.clone());
            let model = FittedModel {
                points: points.map(|p| Box::new(move || p.clone()) as PointsFn),
                saved: Some(saved_function(&first.model, &report, scaled)),
                report,
                curve: Box::new(move |x| for_curve.eval(&values, x)),
                bands: Some(Box::new(move |xs, level| {
                    argos_fit::bands::nl_bands(&for_bands, &view, xs, level, scaled)
                })),
                derived,
                left_out: Vec::new(),
            };
            outcomes.push(self.fit_with(request, move |_| Ok(model))?);
        }

        // The combined table of all datasets.
        let book_id = outcomes[0].book;
        let sheets = &self.workbook(book_id).expect("workbook exists").sheets;
        let taken = |name: &str| sheets.iter().any(|s| s.name.eq_ignore_ascii_case(name));
        let name = (1..)
            .map(|n| format!("FitNLGlobal{n}"))
            .find(|name| !taken(name) && !taken(&format!("{name}Stats")))
            .expect("the name sequence is unbounded");
        let mut param_ws = Worksheet::new(name.clone());
        let mut stats_ws = Worksheet::new(format!("{name}Stats"));
        let c = &fit.combined;
        let p = &c.params;
        let numbers = |f: &dyn Fn(&argos_fit::Parameter) -> f64| ColumnData::numeric(p.iter().map(f).collect());
        let level = format!("{}%", (c.confidence_level * 100.0 * 1e6).round() / 1e6);
        let flag = |on: &dyn Fn(&argos_fit::Parameter) -> bool, word: &str| {
            ColumnData::text(p.iter().map(|q| if on(q) { word.to_string() } else { String::new() }).collect())
        };
        let cols: Vec<(Designation, String, ColumnData)> = vec![
            (Designation::Label, "Parameter".into(), ColumnData::text(p.iter().map(|q| q.name.clone()).collect())),
            (Designation::Y, "Value".into(), numbers(&|q| q.value)),
            (Designation::Y, "Standard Error".into(), numbers(&|q| q.std_error)),
            (Designation::Y, "t-Value".into(), numbers(&|q| q.t_value)),
            (Designation::Y, "Prob>|t|".into(), numbers(&|q| q.prob_t)),
            (Designation::Y, format!("LCL ({level})"), numbers(&|q| q.lcl)),
            (Designation::Y, format!("UCL ({level})"), numbers(&|q| q.ucl)),
            (Designation::Y, "Dependency".into(), numbers(&|q| q.dependency)),
            (Designation::Label, "Fixed".into(), flag(&|q| q.fixed, "Fixed")),
            (Designation::Label, "Shared".into(), flag(&|q| shared.contains(&q.name), "Shared")),
        ];
        for (designation, title, data) in cols {
            sheet_column(self, &mut param_ws, designation, &title, "", data);
        }
        let labels: Vec<String> = requests.iter().filter_map(|r| self.column(r.y).map(column_label)).collect();
        let rows = stats_rows(c, &[], &labels.join("; "), "all rows of each column");
        sheet_column(
            self,
            &mut stats_ws,
            Designation::Label,
            "Quantity",
            "",
            ColumnData::text(rows.iter().map(|r| r.0.clone()).collect()),
        );
        sheet_column(
            self,
            &mut stats_ws,
            Designation::Y,
            "Value",
            "",
            ColumnData::numeric(rows.iter().map(|r| r.1).collect()),
        );
        sheet_column(
            self,
            &mut stats_ws,
            Designation::Label,
            "Text",
            "",
            ColumnData::text(rows.iter().map(|r| r.2.clone()).collect()),
        );
        let b = self.workbook_mut(book_id).expect("workbook exists");
        b.sheets.push(param_ws);
        let summary = b.sheets.len() - 1;
        b.sheets.push(stats_ws);
        let message = format!(
            "Global fit of {} to {} columns: {} points, {} free parameters, reduced chi-square {}; combined table in sheet {name}",
            func.name,
            requests.len(),
            c.stats.n_points,
            c.stats.n_points - c.stats.dof,
            crate::format::format_general(c.stats.reduced_chi_sqr, 6),
        );
        Ok(MultiFitOutcome { outcomes, summary_sheet: Some(summary), message })
    }

    /// Makes a graph that shows the fitted data as symbols and the fitted curve as a line
    /// (for a fit whose data is not plotted anywhere yet). Returns the new graph.
    pub fn plot_fit(
        &mut self,
        outcome: &FitOutcome,
        source: ColumnId,
    ) -> Result<WindowId, crate::project::ProjectError> {
        self.plot_fit_columns(outcome, &[source])
    }

    /// Makes a graph with the fitted data of one or more columns as symbols (one plot per column, the first column
    /// owns the curve in stacked layers) and the fitted curve as one line (T836, a concatenated fit).
    pub fn plot_fit_columns(
        &mut self,
        outcome: &FitOutcome,
        sources: &[ColumnId],
    ) -> Result<WindowId, crate::project::ProjectError> {
        let Some(&source) = sources.first() else {
            return Err(crate::project::ProjectError::GraphMaker("the fit has no data column to plot"));
        };
        let graph = self.plot_columns(crate::template::Template::Scatter, sources)?;
        let g = self.graph_mut(graph).expect("just made");
        let layer = &mut g.layers[0];
        // The curve differs in colour from every data set of the graph (T836: several columns).
        let data_colors: Vec<Color> = layer.plots.iter().map(|pl| pl.line.color).collect();
        let color = CURVE_COLORS
            .iter()
            .copied()
            .find(|c| data_colors.iter().all(|u| color_distance(*c, *u) > 120))
            .unwrap_or(CURVE_COLORS[0]);
        layer.plots.push(Plot {
            x: Some(outcome.curve_x),
            y: outcome.curve_y,
            y_error: None,
            rows: None,
            kind: PlotKind::Line,
            line: LineStyle::solid(color, layer.default_line.width_pt.max(1.5)),
            symbol: crate::graph::SymbolStyle { color, ..layer.default_symbol.clone() },
            label: Some(format!("{} fit", outcome.report.model)),
            visible: true,
            auto_color: false,
            group: None,
            x_error: None,
            y_base: None,
            error: ErrorStyle::default(),
            hist: Default::default(),
            ridge: Default::default(),
            hexbin: Default::default(),
            parallel: Default::default(),
            treemap: Default::default(),
            indexed: None,
            stat: None,
            sunburst: Default::default(),
            pie: Default::default(),
            sankey: Default::default(),
            size_from: None,
            color_from: None,
            decor: Default::default(),
        });
        layer.plot_offset_mut(outcome.curve_y).follows = Some(source);
        if outcome.plot_bands {
            for band in &outcome.band_columns {
                let plot = band_plot(layer, outcome.curve_x, band, color, &outcome.report.model);
                let band_y = plot.y;
                layer.plots.push(plot);
                layer.plot_offset_mut(band_y).follows = Some(source);
            }
        }
        Ok(graph)
    }
}

pub use argos_fit::library::FunctionInfo;

/// The built-in fit functions with their category, parameters and formula, for menus and
/// `argos fit --list`.
pub fn builtin_functions() -> Vec<FunctionInfo> {
    argos_fit::library::list()
}

/// The parameter names of a model, in the order the report lists them. For an `.FDF` model the
/// text is parsed; a file that cannot be used gives an error that says why.
pub fn model_parameters(model: &FitModel) -> Result<Vec<String>, FitError> {
    Ok(match model {
        FitModel::Linear | FitModel::LinearXError => vec!["Intercept".into(), "Slope".into()],
        FitModel::Polynomial { order } => {
            std::iter::once("Intercept".to_string()).chain((1..=*order).map(|k| format!("B{k}"))).collect()
        }
        FitModel::BuiltIn(name) => argos_fit::library::get(name)
            .ok_or_else(|| FitError::BadFunction(format!("there is no built-in fit function named '{name}'")))?
            .params
            .into_iter()
            .map(|p| p.name)
            .collect(),
        FitModel::Formula { params, .. } => {
            argos_fit::nlsf::check_param_names("x", params.iter().map(String::as_str))
                .map_err(FitError::BadFunction)?;
            params.clone()
        }
        FitModel::Fdf(text) => {
            argos_fit::fdf::parse_fdf(text)?.to_fit_function()?.params.into_iter().map(|p| p.name).collect()
        }
    })
}

/// Turns the request's weighting into the engines' form.
fn weighting(d: &FitData) -> Result<argos_fit::Weighting, FitError> {
    Ok(match d.weighting {
        FitWeighting::None => argos_fit::Weighting::None,
        FitWeighting::Statistical => argos_fit::Weighting::Statistical,
        FitWeighting::Instrumental => argos_fit::Weighting::Instrumental(
            d.y_error.clone().ok_or_else(|| FitError::BadFunction("instrumental weighting needs Y errors".into()))?,
        ),
        FitWeighting::Direct => argos_fit::Weighting::Direct(
            d.y_error.clone().ok_or_else(|| FitError::BadFunction("direct weighting needs a weight column".into()))?,
        ),
    })
}

/// The X-error column of the Y column at `index`: the one after it, else the one after its X column.
pub fn own_x_error(sheet: &Worksheet, index: usize) -> Option<&Column> {
    let of_x = || sheet.x_error_for(sheet.column_index(sheet.x_for(index)?.id)?);
    sheet.x_error_for(index).or_else(of_x)
}

/// The scatter of the FV line about it, `sum W r^2 / (n - 2)` with `W = 1/(b^2 sx^2 + sy^2)`, over the points
/// that have all four values (T832).
fn fv_scatter(x: &[f64], y: &[f64], sx: &[f64], sy: &[f64], a: f64, b: f64, dof: usize) -> f64 {
    let s: f64 = (0..x.len())
        .filter(|&i| [x[i], y[i], sx[i], sy[i]].iter().all(|v| v.is_finite()))
        .map(|i| (y[i] - a - b * x[i]).powi(2) / (b * b * sx[i] * sx[i] + sy[i] * sy[i]))
        .sum();
    s / dof as f64
}

/// The name of a computation method as Origin's dialog gives it.
pub fn xerr_method_label(method: XErrMethod) -> &'static str {
    match method {
        XErrMethod::York => "York",
        XErrMethod::Fv => "FV",
        XErrMethod::Deming => "Deming",
    }
}

/// Whether the request is a nonlinear fit by orthogonal distance regression.
fn fits_x_errors(request: &FitRequest) -> bool {
    request.algorithm == Algorithm::OrthogonalDistance
        && matches!(request.model, FitModel::BuiltIn(_) | FitModel::Formula { .. } | FitModel::Fdf(_))
}

/// Whether the covariance is scaled by the reduced chi-square: as asked, but always without
/// weights (Origin ignores the switch there).
fn scale_errors(d: &FitData) -> bool {
    d.scale_errors || d.weighting == FitWeighting::None
}

/// Fails with a message that names the unknown parameter and the ones that exist.
fn unknown_param(name: &str, known: &[&str]) -> FitError {
    FitError::BadFunction(format!("the model has no parameter '{name}'; its parameters are {}", known.join(", ")))
}

/// The value a fixed parameter is held at.
fn fixed_value(s: &ParamSetting) -> Result<f64, FitError> {
    match s.initial {
        Some(v) if v.is_finite() => Ok(v),
        _ => Err(FitError::BadFunction(format!("parameter {} is fixed but has no value to hold it at", s.name))),
    }
}

/// Settings of a linear or polynomial fit: only fixed values are possible, for the named parameters.
fn closed_form_fixed(settings: &[ParamSetting], allowed: &[&str]) -> Result<Vec<(String, f64)>, FitError> {
    let mut fixed = Vec::new();
    for s in settings {
        if !allowed.contains(&s.name.as_str()) {
            return Err(if s.name == "Intercept" || s.name == "Slope" || s.name.starts_with('B') {
                FitError::BadFunction(format!(
                    "parameter {} cannot be fixed in this fit; only {} can",
                    s.name,
                    allowed.join(" and ")
                ))
            } else {
                unknown_param(&s.name, allowed)
            });
        }
        if s.lower.is_some() || s.upper.is_some() {
            return Err(FitError::BadFunction(format!(
                "a linear or polynomial fit has no bounds (parameter {}); use a nonlinear fit of the same formula",
                s.name
            )));
        }
        if s.fixed {
            fixed.push((s.name.clone(), fixed_value(s)?));
        } else if s.initial.is_some() {
            return Err(FitError::BadFunction(format!(
                "a linear or polynomial fit needs no start values (parameter {}); to hold it at a value, fix it",
                s.name
            )));
        }
    }
    Ok(fixed)
}

/// The function of a nonlinear model with the settings applied (start values, fixed values,
/// bounds), and its name in the library if it is a built-in one.
fn nl_function(
    model: &FitModel,
    settings: &[ParamSetting],
) -> Result<(argos_fit::nlsf::FitFunction, Option<String>), FitError> {
    use argos_fit::nlsf;
    let (mut func, library_name) = match model {
        FitModel::BuiltIn(name) => {
            let f = argos_fit::library::get(name).ok_or_else(|| {
                FitError::BadFunction(format!(
                    "there is no built-in fit function named '{name}' (argos fit --list shows them all)"
                ))
            })?;
            let n = f.name.clone();
            (f, Some(n))
        }
        FitModel::Formula { formula, params } => {
            let names: Vec<&str> = params.iter().map(String::as_str).collect();
            (nlsf::FitFunction::from_formula("User defined", formula, &names)?, None)
        }
        FitModel::Fdf(text) => (argos_fit::fdf::parse_fdf(text)?.to_fit_function()?, None),
        _ => unreachable!("matched above"),
    };
    apply_settings(&mut func, settings)?;
    Ok((func, library_name))
}

/// A fitted nonlinear function in the form that Find X from Y and Find Y from X keep. `scaled`: the covariance of the
/// report is the one scaled by the reduced chi-square.
fn saved_function(model: &FitModel, report: &FitReport, scaled: bool) -> find_xy::SavedCurve {
    find_xy::SavedCurve::Function { model: model.clone(), fitted: FittedParameters::of(report, scaled) }
}

/// Applies the start values, fixed values and bounds of `settings` to the parameters of `func`.
fn apply_settings(func: &mut argos_fit::nlsf::FitFunction, settings: &[ParamSetting]) -> Result<(), FitError> {
    for s in settings {
        let Some(at) = func.params.iter().position(|p| p.name == s.name) else {
            let known: Vec<&str> = func.params.iter().map(|p| p.name.as_str()).collect();
            return Err(unknown_param(&s.name, &known));
        };
        let p = &mut func.params[at];
        if let Some(v) = s.initial {
            p.initial = v;
        }
        if s.fixed {
            p.initial = fixed_value(s)?;
            p.fixed = true;
        }
        if s.lower.is_some() {
            p.lower = s.lower;
        }
        if s.upper.is_some() {
            p.upper = s.upper;
        }
        if let (Some(lo), Some(hi)) = (p.lower, p.upper)
            && lo > hi
        {
            return Err(FitError::BadFunction(format!(
                "the lower bound of {} ({lo}) is above its upper bound ({hi})",
                p.name
            )));
        }
        // A value the user gave must lie within the bounds (the function's own bounds
        // included); otherwise the fit would start, or stay, outside them.
        if s.initial.is_some() || s.fixed {
            let v = p.initial;
            let what = if p.fixed { "fixed value" } else { "start value" };
            if let Some(lo) = p.lower.filter(|lo| v < *lo) {
                return Err(FitError::BadFunction(format!(
                    "the {what} of {} ({v}) is below its lower bound ({lo})",
                    p.name
                )));
            }
            if let Some(hi) = p.upper.filter(|hi| v > *hi) {
                return Err(FitError::BadFunction(format!(
                    "the {what} of {} ({v}) is above its upper bound ({hi})",
                    p.name
                )));
            }
        }
    }
    Ok(())
}

/// The points of a straight line or polynomial for the residual analysis.
fn curve_points(curve: &std::rc::Rc<argos_fit::linear::FittedCurve>, d: &FitData, weights: Vec<f64>) -> PointsFn {
    let (curve, xs) = (curve.clone(), d.x.clone());
    Box::new(move || curve.points(&xs, weights.clone()))
}

fn run_engine(model: &FitModel, settings: &[ParamSetting], d: &FitData) -> Result<FittedModel, FitError> {
    use argos_fit::{linear, nlsf};
    let w = weighting(d)?;
    let for_points = w.clone();
    let weights = |report: &FitReport| point_weights(&for_points, &d.y, &report.fitted);
    if d.rout.is_some() && !matches!(model, FitModel::BuiltIn(_) | FitModel::Formula { .. } | FitModel::Fdf(_)) {
        return Err(FitError::Failed(
            "ROUT works with a nonlinear function (for a straight line fit the Line function instead)".into(),
        ));
    }
    if d.algorithm == Algorithm::OrthogonalDistance {
        if matches!(model, FitModel::Linear | FitModel::Polynomial { .. }) {
            return Err(FitError::Failed(
                "orthogonal distance regression needs a nonlinear function; for a straight line use Fit Linear with X \
                 Error or the Line function"
                    .into(),
            ));
        }
        if d.rout.is_some() {
            return Err(FitError::Failed("ROUT does not work with orthogonal distance regression".into()));
        }
    }
    match model {
        FitModel::Linear => {
            let fixed = closed_form_fixed(settings, &["Intercept", "Slope"])?;
            let get = |n: &str| fixed.iter().find(|(name, _)| name == n).map(|(_, v)| *v);
            let opts = linear::LinearOptions {
                fix_intercept: get("Intercept"),
                fix_slope: get("Slope"),
                weighting: w,
                confidence_level: d.confidence_level,
                scale_errors_by_reduced_chi_sqr: scale_errors(d),
            };
            let (report, curve) = linear::fit_linear_with_curve(&d.x, &d.y, &opts)?;
            let saved = find_xy::SavedCurve::Line { curve: curve.clone(), weighted: d.weighting != FitWeighting::None };
            let curve = std::rc::Rc::new(curve);
            let for_bands = curve.clone();
            Ok(FittedModel {
                points: Some(curve_points(&curve, d, weights(&report))),
                saved: Some(saved),
                report,
                curve: Box::new(move |x| curve.eval(x)),
                bands: Some(Box::new(move |xs, level| for_bands.bands(xs, level))),
                derived: Vec::new(),
                left_out: Vec::new(),
            })
        }
        FitModel::LinearXError => {
            if !settings.is_empty() {
                return Err(FitError::Failed("a linear fit with X error has no parameter settings".into()));
            }
            // Refused rather than ignored: Origin's dialog has no such switch for this fit.
            if !d.scale_errors {
                return Err(FitError::Failed(
                    "a linear fit with X error has no switch for scaling the errors: they are scaled when the reduced chi-square is above 1, as in Origin"
                        .into(),
                ));
            }
            let method = d.xerr.method;
            let sx: Vec<f64> = match (&d.x_error, method) {
                (Some(e), _) => e.clone(),
                // Deming's method takes no X errors: the engine ignores this column (T832).
                (None, XErrMethod::Deming) => vec![0.0; d.x.len()],
                (None, _) => return Err(FitError::Failed("no X errors were given".into())),
            };
            if method == XErrMethod::Deming && d.weighting != FitWeighting::None {
                return Err(FitError::Failed(
                    "Deming's method takes no weighting: choose no weights, or the X error method York or FV".into(),
                ));
            }
            let sy: Vec<f64> = match (d.weighting, &d.y_error) {
                (FitWeighting::None, _) => vec![1.0; d.x.len()],
                (FitWeighting::Instrumental, Some(e)) => e.clone(),
                _ => {
                    return Err(FitError::Failed(
                        "a linear fit with X error is weighted by the X and Y errors only (no weights, or instrumental)"
                            .into(),
                    ));
                }
            };
            let opts = argos_fit::xerr::XErrOptions {
                confidence_level: d.confidence_level,
                // Origin's linear fit with X error has no "scale error" option: it scales the errors
                // only when the reduced chi-square is above 1.
                scale_errors: None,
                method,
                correlation: d.xerr.correlation,
                sd_x: d.xerr.sd_x,
                sd_y: d.xerr.sd_y,
            };
            let report = argos_fit::xerr::fit_linear_xerr(&d.x, &d.y, &sx, &sy, &opts)?;
            let (a, b) = (report.params[0].value, report.params[1].value);
            let cov = report.covariance.clone();
            let (dof, s2) = (report.stats.dof, report.stats.reduced_chi_sqr);
            // The scatter of a new observation for the prediction bands: Origin's reduced chi-square for York;
            // for Deming `L` times it (Argos's choice from the help's formulas, T832); for FV the residual
            // sum of squares with the FV weights over n - 2, since FV reports no reduced chi-square.
            let scatter = match method {
                XErrMethod::York => s2,
                XErrMethod::Deming => {
                    let ratio = d.xerr.sd_y / d.xerr.sd_x;
                    ratio * ratio * s2
                }
                XErrMethod::Fv => fv_scatter(&d.x, &d.y, &sx, &sy, a, b, dof),
            };
            Ok(FittedModel {
                points: None,
                saved: Some(find_xy::SavedCurve::XErrorLine { intercept: a, slope: b }),
                report,
                curve: Box::new(move |x| a + b * x),
                // Origin builds these bands from the covariance matrix, which it scales by the reduced
                // chi-square also below 1, unlike the standard errors (fitting.md section 12).
                bands: Some(Box::new(move |xs, level| {
                    let fit: Vec<f64> = xs.iter().map(|x| a + b * x).collect();
                    let var: Vec<f64> = xs.iter().map(|x| cov[0] + 2.0 * x * cov[1] + x * x * cov[3]).collect();
                    Ok(Bands::from_variances(xs, &fit, &var, scatter, dof, level))
                })),
                derived: Vec::new(),
                left_out: Vec::new(),
            })
        }
        FitModel::Polynomial { order } => {
            let fixed = closed_form_fixed(settings, &["Intercept"])?;
            let opts = linear::PolyOptions {
                fix_intercept: fixed.first().map(|(_, v)| *v),
                weighting: w,
                confidence_level: d.confidence_level,
                scale_errors_by_reduced_chi_sqr: scale_errors(d),
            };
            let (report, curve) = linear::fit_polynomial_with_curve(&d.x, &d.y, *order, &opts)?;
            let saved = find_xy::SavedCurve::Polynomial(curve.clone());
            let curve = std::rc::Rc::new(curve);
            let for_bands = curve.clone();
            Ok(FittedModel {
                points: Some(curve_points(&curve, d, weights(&report))),
                saved: Some(saved),
                report,
                curve: Box::new(move |x| curve.eval(x)),
                bands: Some(Box::new(move |xs, level| for_bands.bands(xs, level))),
                derived: Vec::new(),
                left_out: Vec::new(),
            })
        }
        FitModel::BuiltIn(_) | FitModel::Formula { .. } | FitModel::Fdf(_) => {
            let (mut func, library_name) = nl_function(model, settings)?;
            if !d.auto_init {
                func.init = None;
            }
            let opts = nlsf::FitOptions {
                weighting: w,
                confidence_level: d.confidence_level,
                max_iterations: d.max_iterations,
                tolerance: d.tolerance,
                scale_errors: Some(scale_errors(d)),
                algorithm: d.algorithm,
                // ROUT runs several fits of its own; each starts afresh.
                damping: d.damping.filter(|_| d.rout.is_none()),
            };
            let (report, left_out) = match d.rout {
                Some(q) => {
                    let (report, info) = argos_fit::rout::rout(&func, &d.x, &d.y, &opts, q)?;
                    (report, info.outliers)
                }
                None if d.algorithm == Algorithm::OrthogonalDistance => {
                    let mut r = argos_fit::odr::fit_odr(&func, &d.x, &d.y, d.x_error.as_deref(), &opts)?;
                    // The result depends on the errors of X against those of Y, so say where they are made up.
                    let none = match (&d.x_error, d.weighting) {
                        (None, FitWeighting::None) => "no X or Y errors were used: every X and every Y has the error 1",
                        (None, _) => "no X errors were used: every X has the error 1",
                        (Some(_), FitWeighting::None) => "no Y errors were used: every Y has the error 1",
                        _ => "",
                    };
                    if !none.is_empty() {
                        r.warnings.push(format!("{none} (in its own unit)"));
                    }
                    (r, Vec::new())
                }
                None => (nlsf::fit(&func, &d.x, &d.y, &opts)?, Vec::new()),
            };
            let mut weights = weights(&report);
            for &i in &left_out {
                weights[i] = f64::NAN;
            }
            let values: Vec<f64> = report.params.iter().map(|p| p.value).collect();
            let derived =
                library_name.map(|n| argos_fit::library::derived_values(&n, &report.params)).unwrap_or_default();
            let func = std::rc::Rc::new(func);
            let for_curve = func.clone();
            let for_bands_report = report.clone();
            let scaled = scale_errors(d);
            let (for_points, points_report, xs) = (func.clone(), report.clone(), d.x.clone());
            Ok(FittedModel {
                // A fit that moves X has no leverages in this sense, like the line with X errors.
                points: (d.algorithm != Algorithm::OrthogonalDistance).then(|| {
                    let points = move || function_points(&for_points, &points_report, &xs, weights.clone());
                    Box::new(points) as PointsFn
                }),
                saved: Some(saved_function(model, &report, scaled)),
                report,
                curve: Box::new(move |x| for_curve.eval(&values, x)),
                bands: Some(Box::new(move |xs, level| {
                    argos_fit::bands::nl_bands(&func, &for_bands_report, xs, level, scaled)
                })),
                derived,
                left_out,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::template::Template;
    use argos_fit::{Anova, Parameter, Statistics};

    /// A straight-line least-squares engine written out by hand, enough to test the placement
    /// of results. The real engines live in `argos-fit`.
    fn line_engine(d: &FitData) -> Result<FittedModel, FitError> {
        let pts: Vec<(f64, f64)> =
            d.x.iter().zip(&d.y).filter(|(x, y)| x.is_finite() && y.is_finite()).map(|(x, y)| (*x, *y)).collect();
        let n = pts.len();
        if n < 3 {
            return Err(FitError::TooFewPoints { have: n, need: 2 });
        }
        let nf = n as f64;
        let (sx, sy) = pts.iter().fold((0.0, 0.0), |(a, b), (x, y)| (a + x, b + y));
        let (mx, my) = (sx / nf, sy / nf);
        let sxx: f64 = pts.iter().map(|(x, _)| (x - mx).powi(2)).sum();
        let sxy: f64 = pts.iter().map(|(x, y)| (x - mx) * (y - my)).sum();
        let slope = sxy / sxx;
        let intercept = my - slope * mx;
        let f = move |x: f64| intercept + slope * x;
        let fitted: Vec<f64> =
            d.x.iter().zip(&d.y).map(|(x, y)| if x.is_finite() && y.is_finite() { f(*x) } else { f64::NAN }).collect();
        let residuals: Vec<f64> = d.y.iter().zip(&fitted).map(|(y, f)| y - f).collect();
        let rss: f64 = residuals.iter().filter(|r| r.is_finite()).map(|r| r * r).sum();
        let param = |name: &str, value: f64| Parameter {
            name: name.into(),
            value,
            std_error: 0.1,
            fixed: false,
            t_value: value / 0.1,
            prob_t: 0.0,
            lcl: value - 0.2,
            ucl: value + 0.2,
            dependency: f64::NAN,
        };
        let report = FitReport {
            model: "Linear".into(),
            equation: "y = a + b*x".into(),
            params: vec![param("Intercept", intercept), param("Slope", slope)],
            stats: Statistics {
                n_points: n,
                dof: n - 2,
                rss,
                reduced_chi_sqr: rss / (n - 2) as f64,
                r_squared: 0.99,
                adj_r_squared: 0.98,
                pearson_r: Some(0.995),
                iterations: None,
            },
            anova: Some(Anova {
                model_df: 1,
                model_ss: 10.0,
                model_ms: 10.0,
                error_df: n - 2,
                error_ss: rss,
                error_ms: rss / (n - 2) as f64,
                total_df: n - 1,
                total_ss: 10.0 + rss,
                uncorrected_total_ss: f64::NAN,
                f_value: 100.0,
                prob_f: 1e-6,
            }),
            covariance: vec![0.0; 4],
            confidence_level: d.confidence_level,
            fitted,
            residuals,
            status: FitStatus::Exact,
            warnings: vec!["a test warning".into()],
            damping: None,
        };
        Ok(FittedModel {
            report,
            curve: Box::new(f),
            saved: None,
            points: None,
            bands: None,
            derived: vec![("Twice the slope".into(), 2.0 * slope)],
            left_out: Vec::new(),
        })
    }

    /// Book1 with X = 0..9 (V), Y = 2 + 3x with one missing value (mA), and Y errors.
    fn sample() -> (Project, WindowId, ColumnId, ColumnId, ColumnId) {
        let mut p = Project::new();
        let book = p.add_workbook("data");
        let xs: Vec<f64> = (0..10).map(f64::from).collect();
        let mut ys: Vec<f64> = xs.iter().map(|x| 2.0 + 3.0 * x).collect();
        ys[4] = f64::NAN;
        let x = p.add_column(book, 0, Designation::X, ColumnData::numeric(xs)).unwrap();
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(ys)).unwrap();
        let e = p.add_column(book, 0, Designation::YError, ColumnData::numeric(vec![0.5; 10])).unwrap();
        p.column_mut(x).unwrap().units = "V".into();
        let c = p.column_mut(y).unwrap();
        c.long_name = "Current".into();
        c.units = "mA".into();
        (p, book, x, y, e)
    }

    #[test]
    fn the_drawn_polynomial_matches_the_fitted_values_for_badly_scaled_x() {
        let x: Vec<f64> = (0..20).map(|i| 1e5 + f64::from(i)).collect();
        let y: Vec<f64> = (0..20).map(|i| 2e-3 * (1.0 + 0.3 * (0.7 * f64::from(i)).sin())).collect();
        let d = FitData {
            x: x.clone(),
            y,
            y_error: None,
            x_error: None,
            weighting: FitWeighting::None,
            confidence_level: 0.95,
            max_iterations: 400,
            tolerance: 1e-9,
            scale_errors: true,
            algorithm: Algorithm::LevenbergMarquardt,
            auto_init: true,
            rout: None,
            damping: None,
            xerr: XErrSettings::default(),
        };
        let m = run_engine(&FitModel::Polynomial { order: 5 }, &[], &d).unwrap();
        let worst = x.iter().zip(&m.report.fitted).map(|(x, f)| ((m.curve)(*x) - f).abs()).fold(0.0, f64::max);
        assert!(worst < 1e-12, "the curve differs from the fitted values by {worst}");
        let lin = run_engine(&FitModel::Linear, &[], &d).unwrap();
        let worst = x.iter().zip(&lin.report.fitted).map(|(x, f)| ((lin.curve)(*x) - f).abs()).fold(0.0, f64::max);
        assert!(worst < 1e-12, "linear: {worst}");
    }

    #[test]
    fn the_data_stamp_follows_the_values_a_fit_reads_and_nothing_else() {
        let (mut p, book, x, y, e) = sample();
        let mut request = FitRequest::new(y, FitModel::Linear);
        request.rows = RowRange::Rows(1, 6);
        let mut weighted = request.clone();
        weighted.weighting = FitWeighting::Instrumental;
        let mut surface = request.clone();
        let z = p.add_column(book, 0, Designation::Z, ColumnData::numeric(vec![1.0; 10])).unwrap();
        (surface.y, surface.surface) = (z, Some(SurfaceColumns { x: Some(x), y: Some(y) }));
        let stamps = |p: &Project| [&request, &weighted, &surface].map(|r| p.fit_data_stamp(r).expect("gathered"));
        let before = stamps(&p);
        p.column_mut(y).unwrap().set_cell_text(8, "99");
        assert_eq!(stamps(&p), before, "a row outside the range");
        p.column_mut(e).unwrap().set_cell_text(1, "7");
        let after = stamps(&p);
        assert_eq!((after[0], after[2]), (before[0], before[2]), "the unweighted fits do not read the errors");
        assert_ne!(after[1], before[1], "a weight");
        for (column, what) in [(x, "an X value"), (y, "a Y value, or the second variable of a surface")] {
            let before = stamps(&p);
            p.column_mut(column).unwrap().set_cell_text(2, "41");
            assert!(stamps(&p).iter().zip(before).all(|(a, b)| *a != b), "{what}");
        }
    }

    #[test]
    fn fit_result_columns_are_marked_and_left_out_of_the_default_fit_columns() {
        let (mut p, book, _, y, _) = sample();
        let out = p.fit_with(&FitRequest::new(y, FitModel::Linear), line_engine).unwrap();
        assert!(p.column(out.fitted_column).unwrap().fit_result);
        assert!(p.column(out.residual_column).unwrap().fit_result);
        assert!(!p.column(y).unwrap().fit_result);
        assert_eq!(p.default_fit_columns(book, 0), vec![y]);
        assert!(p.default_plot_columns(book, 0, Template::Line).contains(&out.fitted_column));
        // The mark survives saving to JSON, and a description without it still loads.
        let c = p.column(out.fitted_column).unwrap();
        let json = serde_json::to_string(c).unwrap();
        assert!(serde_json::from_str::<Column>(&json).unwrap().fit_result);
        let old = serde_json::to_string(p.column(y).unwrap()).unwrap();
        assert!(!old.contains("fit_result"));
        assert!(!serde_json::from_str::<Column>(&old).unwrap().fit_result);
    }

    #[test]
    fn results_go_beside_the_source_and_into_three_sheets() {
        let (mut p, book, _, y, e) = sample();
        let out = p.fit_with(&FitRequest::new(y, FitModel::Linear), line_engine).unwrap();
        let b = p.workbook(book).unwrap();
        let names: Vec<&str> = b.sheets.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["Sheet1", "FitLinear1", "FitLinear1Stats", "FitCurve1"]);
        assert_eq!((out.param_sheet, out.stats_sheet, out.curve_sheet), (1, 2, 3));

        // Fitted and residual columns come right after the source and its error column.
        let ws = &b.sheets[0];
        let order: Vec<ColumnId> = ws.columns.iter().map(|c| c.id).collect();
        let at = order.iter().position(|c| *c == e).unwrap();
        assert_eq!(order[at + 1], out.fitted_column);
        assert_eq!(order[at + 2], out.residual_column);
        let fitted = p.column(out.fitted_column).unwrap();
        assert_eq!(fitted.long_name, "Fitted Current");
        assert_eq!(fitted.units, "mA");
        let f = fitted.numeric().unwrap();
        assert!((f[9] - 29.0).abs() < 1e-12);
        assert!(f[4].is_nan(), "the missing point stays missing");
        assert!(p.numeric(out.residual_column).unwrap()[0].abs() < 1e-12);

        // Parameter sheet.
        let ps = &b.sheets[1];
        assert_eq!(ps.columns[0].text().unwrap(), ["Intercept", "Slope"]);
        let value = ps.column_by_name("Value").unwrap().numeric().unwrap();
        assert!((value[0] - 2.0).abs() < 1e-12 && (value[1] - 3.0).abs() < 1e-12);
        assert!(ps.columns.iter().any(|c| c.long_name == "LCL (95%)"));

        // Statistics sheet: names and values line up; text rows carry text.
        let ss = &b.sheets[2];
        let names = ss.columns[0].text().unwrap();
        let values = ss.columns[1].numeric().unwrap();
        let texts = ss.columns[2].text().unwrap();
        let row = |n: &str| names.iter().position(|x| x == n).unwrap();
        assert_eq!(values[row("Number of points")], 9.0);
        assert_eq!(values[row("Degrees of freedom")], 7.0);
        assert_eq!(texts[row("Model")], "Linear");
        assert_eq!(texts[row("Rows")], "all 10 rows");
        assert_eq!(texts[row("Warning")], "a test warning");
        assert!(names.iter().any(|n| n == "F value"));
        assert!(!names.iter().any(|n| n.contains("uncorrected")), "NaN uncorrected total is left out");

        // The curve: 1000 points over the fitted X range, with the model's values.
        let cx = p.numeric(out.curve_x).unwrap();
        let cy = p.numeric(out.curve_y).unwrap();
        assert_eq!(cx.len(), 1000);
        assert_eq!((cx[0], cx[999]), (0.0, 9.0));
        assert!((cy[999] - 29.0).abs() < 1e-12);
        assert_eq!(p.column(out.curve_x).unwrap().units, "V");
        assert!(out.message.contains("FitLinear1"), "{}", out.message);
    }

    #[test]
    fn the_curve_is_added_to_graphs_that_show_the_data_in_a_different_color() {
        let (mut p, _, _, y, _) = sample();
        let g = p.plot_columns(Template::Line, &[y]).unwrap();
        let other = p.add_graph(Template::Line);
        let out = p.fit_with(&FitRequest::new(y, FitModel::Linear), line_engine).unwrap();
        assert_eq!(out.graphs, vec![g]);
        let layer = &p.graph(g).unwrap().layers[0];
        assert_eq!(layer.plots.len(), 2);
        let fit = &layer.plots[1];
        assert_eq!((fit.x, fit.y, fit.kind), (Some(out.curve_x), out.curve_y, PlotKind::Line));
        assert!(color_distance(fit.line.color, layer.plots[0].line.color) > 120);
        assert!(!fit.auto_color, "adding more plots must not recolor the fit");
        assert_eq!(layer.follows(out.curve_y), Some(y), "in a stacked layer the fit moves with its data");
        assert!(p.graph(other).unwrap().layers[0].plots.is_empty());

        // Without add_to_graphs nothing is added.
        let mut req = FitRequest::new(y, FitModel::Linear);
        req.add_to_graphs = false;
        let out2 = p.fit_with(&req, line_engine).unwrap();
        assert!(out2.graphs.is_empty());
        assert_eq!(p.graph(g).unwrap().layers[0].plots.len(), 2);
        // Second fit numbers its sheets on.
        let b = p.workbook(out2.book).unwrap();
        assert_eq!(b.sheets[out2.param_sheet].name, "FitLinear2");
        assert_eq!(b.sheets[out2.curve_sheet].name, "FitCurve2");
    }

    #[test]
    fn report_sheet_names_never_collide_with_kept_stats_sheets() {
        let (mut p, book, _, y, _) = sample();
        let first = p.fit_with(&FitRequest::new(y, FitModel::Linear), line_engine).unwrap();
        // Rename the parameter sheet but keep its statistics sheet, then fit again.
        p.workbook_mut(book).unwrap().sheets[first.param_sheet].name = "My parameters".into();
        let second = p.fit_with(&FitRequest::new(y, FitModel::Linear), line_engine).unwrap();
        let b = p.workbook(book).unwrap();
        assert_eq!(b.sheets[second.param_sheet].name, "FitLinear2");
        assert_eq!(b.sheets[second.stats_sheet].name, "FitLinear2Stats");
        let mut names: Vec<String> = b.sheets.iter().map(|s| s.name.to_ascii_lowercase()).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), b.sheets.len(), "all sheet names differ");
    }

    #[test]
    fn a_new_graph_shows_data_as_symbols_and_the_fit_as_a_line() {
        let (mut p, _, _, y, _) = sample();
        let out = p.fit_with(&FitRequest::new(y, FitModel::Linear), line_engine).unwrap();
        let g = p.plot_fit(&out, y).unwrap();
        let plots = &p.graph(g).unwrap().layers[0].plots;
        assert_eq!(plots.len(), 2);
        assert_eq!(plots[0].kind, PlotKind::Scatter);
        assert_eq!(plots[1].kind, PlotKind::Line);
        assert_eq!(plots[1].y, out.curve_y);
        assert_eq!(p.graph(g).unwrap().layers[0].follows(out.curve_y), Some(y));
    }

    #[test]
    fn row_ranges_restrict_the_input_and_the_outputs() {
        let (mut p, _, _, y, _) = sample();
        let mut req = FitRequest::new(y, FitModel::Linear);
        req.rows = RowRange::Rows(6, 10);
        let mut seen = Vec::new();
        let out = p
            .fit_with(&req, |d| {
                seen = d.x.clone();
                line_engine(d)
            })
            .unwrap();
        assert_eq!(seen, [5.0, 6.0, 7.0, 8.0, 9.0]);
        let f = p.numeric(out.fitted_column).unwrap();
        assert!(f[..5].iter().all(|v| v.is_nan()));
        assert!(f[5..].iter().all(|v| v.is_finite()));
        assert_eq!(p.numeric(out.curve_x).unwrap()[0], 5.0);
    }

    #[test]
    fn instrumental_weighting_passes_the_error_column() {
        let (mut p, _, _, y, _) = sample();
        let mut req = FitRequest::new(y, FitModel::Linear);
        req.weighting = FitWeighting::Instrumental;
        let mut errors = None;
        p.fit_with(&req, |d| {
            errors = d.y_error.clone();
            line_engine(d)
        })
        .unwrap();
        assert_eq!(errors.unwrap(), vec![0.5; 10]);
    }

    #[test]
    fn failures_change_nothing() {
        let (mut p, book, _, y, e) = sample();
        let text = p.add_column(book, 0, Designation::Y, ColumnData::text(vec!["a".into()])).unwrap();
        let req = |f: &dyn Fn(&mut FitRequest)| {
            let mut r = FitRequest::new(y, FitModel::Linear);
            f(&mut r);
            r
        };
        let failing = |_: &FitData| -> Result<FittedModel, FitError> { Err(FitError::Failed("no convergence".into())) };

        let before = p.clone();
        let err = p.fit_with(&req(&|_| ()), failing).unwrap_err();
        assert!(matches!(err, FitRequestError::Fit(_)), "{err}");
        let err = p.fit_with(&req(&|r| r.confidence_level = 1.0), line_engine).unwrap_err();
        assert!(matches!(err, FitRequestError::BadConfidence(_)), "{err}");
        let err = p.fit_with(&req(&|r| r.curve_points = 1), line_engine).unwrap_err();
        assert!(matches!(err, FitRequestError::BadOption(_)), "{err}");
        let err = p.fit_with(&req(&|r| r.rows = RowRange::Rows(20, 30)), line_engine).unwrap_err();
        assert!(matches!(err, FitRequestError::Column(AnalysisError::BadRows(..))), "{err}");
        let err = p.fit_with(&req(&|r| r.y = text), line_engine).unwrap_err();
        assert!(matches!(err, FitRequestError::Column(AnalysisError::NotNumeric(_))), "{err}");
        // An engine that returns the wrong number of fitted values.
        let short = |d: &FitData| {
            let mut m = line_engine(d)?;
            m.report.fitted.pop();
            Ok(m)
        };
        assert!(matches!(p.fit_with(&req(&|_| ()), short).unwrap_err(), FitRequestError::BadOption(_)));
        assert_eq!(p, before);

        // Instrumental weighting without an error column.
        p.column_mut(e).unwrap().designation = Designation::Y;
        let before = p.clone();
        let err = p.fit_with(&req(&|r| r.weighting = FitWeighting::Instrumental), line_engine).unwrap_err();
        assert!(matches!(err, FitRequestError::NoErrorColumn(_)), "{err}");
        assert_eq!(p, before);
    }

    #[test]
    fn report_sheet_prefixes_follow_origin() {
        assert_eq!(FitModel::Linear.sheet_prefix(), "FitLinear");
        assert_eq!(FitModel::Polynomial { order: 3 }.sheet_prefix(), "FitPolynomial");
        assert_eq!(FitModel::BuiltIn("Gauss".into()).sheet_prefix(), "FitNL");
        assert_eq!(FitModel::Fdf(String::new()).sheet_prefix(), "FitNL");
    }

    /// A sheet with X = 0..40 step 0.25 and the given Y values.
    fn sheet_with(f: impl Fn(f64) -> f64) -> (Project, ColumnId) {
        let mut p = Project::new();
        let book = p.add_workbook("data");
        let xs: Vec<f64> = (0..=160).map(|i| f64::from(i) * 0.25).collect();
        let ys: Vec<f64> = xs.iter().map(|x| f(*x)).collect();
        p.add_column(book, 0, Designation::X, ColumnData::numeric(xs)).unwrap();
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(ys)).unwrap();
        (p, y)
    }

    fn value(out: &FitOutcome, name: &str) -> f64 {
        out.report.param(name).unwrap_or_else(|| panic!("no parameter {name}")).value
    }

    /// Inverse of a small symmetric positive definite matrix (Gauss-Jordan), row-major.
    fn invert(m: &[f64], n: usize) -> Vec<f64> {
        let mut a = m.to_vec();
        let mut inv: Vec<f64> = (0..n * n).map(|k| if k / n == k % n { 1.0 } else { 0.0 }).collect();
        for c in 0..n {
            let d = a[c * n + c];
            for k in 0..n {
                a[c * n + k] /= d;
                inv[c * n + k] /= d;
            }
            for r in (0..n).filter(|r| *r != c) {
                let f = a[r * n + c];
                for k in 0..n {
                    a[r * n + k] -= f * a[c * n + k];
                    inv[r * n + k] -= f * inv[c * n + k];
                }
            }
        }
        inv
    }

    #[test]
    fn covariance_and_correlation_matrices_match_origin_2016_and_are_off_by_default() {
        // Origin 2016, nlbegin iy:=(1,2) func:=Gauss; nlfit; nlend output:=1 (T320): the report has
        // no matrix tables by default; standard errors and Dependency as below.
        let mut p = Project::new();
        let book = p.add_workbook("data");
        let xs: Vec<f64> = (1..=20).map(|i| f64::from(i) * 0.5).collect();
        let ys: Vec<f64> = (1..=20)
            .map(|i| {
                let (x, d) = (f64::from(i) * 0.5, f64::from(i));
                1.0 + 3.0 * (-2.0 * ((x - 5.0) / 1.5).powi(2)).exp()
                    + 0.05 * (37.0 * d).sin()
                    + 0.04 * (101.3 * d).sin()
            })
            .collect();
        p.add_column(book, 0, Designation::X, ColumnData::numeric(xs)).unwrap();
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(ys)).unwrap();
        let plain = p.fit(&FitRequest::new(y, FitModel::BuiltIn("gauss".into()))).unwrap();
        assert_eq!(p.workbook(book).unwrap().sheets[plain.param_sheet].columns.len(), 9, "no matrices by default");

        let mut req = FitRequest::new(y, FitModel::BuiltIn("gauss".into()));
        (req.covariance_matrix, req.correlation_matrix) = (true, true);
        let out = p.fit(&req).unwrap();
        let ws = &p.workbook(book).unwrap().sheets[out.param_sheet];
        assert_eq!(ws.columns.len(), 9 + 8);
        let names: Vec<&str> = out.report.params.iter().map(|q| q.name.as_str()).collect();
        assert_eq!(names, ["y0", "xc", "w", "A"]);
        let block = |from: usize| -> Vec<f64> {
            let cols: Vec<&[f64]> = (0..4).map(|j| ws.columns[from + j].numeric().unwrap()).collect();
            (0..16).map(|k| cols[k % 4][k / 4]).collect()
        };
        for (j, name) in names.iter().enumerate() {
            assert_eq!(
                (ws.columns[9 + j].long_name.as_str(), ws.columns[9 + j].comments.as_str()),
                (*name, "Covariance")
            );
            assert_eq!(ws.columns[13 + j].comments, "Correlation");
        }
        let (cov, cor) = (block(9), block(13));
        let origin_se = [0.006510981167163748, 0.0048768140727527, 0.01076714034450624, 0.04097705561541124];
        let origin_dep = [0.3960852033978328, 4.440892098500626e-16, 0.45293338864003485, 0.5973900719326806];
        let cor_inv = invert(&cor, 4);
        for i in 0..4 {
            assert!(
                (cov[i * 4 + i].sqrt() / origin_se[i] - 1.0).abs() < 1e-6,
                "{}: {}",
                names[i],
                cov[i * 4 + i].sqrt()
            );
            assert_eq!(cor[i * 4 + i], 1.0);
            // Origin's Dependency is 1 - 1/(R^-1)_ii, so it checks the off-diagonal terms too.
            assert!((1.0 - 1.0 / cor_inv[i * 4 + i] - origin_dep[i]).abs() < 1e-6, "{}", names[i]);
            for j in 0..4 {
                assert!((cov[i * 4 + j] - cov[j * 4 + i]).abs() < 1e-15);
                assert!((cor[i * 4 + j] - cov[i * 4 + j] / (cov[i * 4 + i] * cov[j * 4 + j]).sqrt()).abs() < 1e-12);
            }
        }
    }

    #[test]
    fn real_engines_recover_known_models() {
        // Straight line, polynomial, a built-in peak and a typed formula, all without noise.
        let (mut p, y) = sheet_with(|x| 1.5 - 0.25 * x);
        let out = p.fit(&FitRequest::new(y, FitModel::Linear)).unwrap();
        assert!((value(&out, "Intercept") - 1.5).abs() < 1e-9 && (value(&out, "Slope") + 0.25).abs() < 1e-9);
        let curve = p.numeric(out.curve_y).unwrap();
        assert!((curve[999] - (1.5 - 0.25 * 40.0)).abs() < 1e-9);

        let (mut p, y) = sheet_with(|x| 2.0 - x + 0.05 * x * x);
        let out = p.fit(&FitRequest::new(y, FitModel::Polynomial { order: 2 })).unwrap();
        let c: Vec<f64> = out.report.params.iter().map(|q| q.value).collect();
        assert!((c[0] - 2.0).abs() < 1e-8 && (c[1] + 1.0).abs() < 1e-8 && (c[2] - 0.05).abs() < 1e-9, "{c:?}");
        assert_eq!(p.workbook(out.book).unwrap().sheets[out.param_sheet].name, "FitPolynomial1");

        // Gauss in Origin's area form: y0 + A/(w*sqrt(pi/2)) * exp(-2((x-xc)/w)^2).
        let gauss = |x: f64| {
            0.5 + 12.0 / (3.0 * (std::f64::consts::PI / 2.0).sqrt()) * (-2.0 * ((x - 18.0) / 3.0).powi(2)).exp()
        };
        let (mut p, y) = sheet_with(gauss);
        let out = p.fit(&FitRequest::new(y, FitModel::BuiltIn("gauss".into()))).unwrap();
        for (name, want) in [("y0", 0.5), ("xc", 18.0), ("w", 3.0), ("A", 12.0)] {
            assert!((value(&out, name) - want).abs() < 1e-6, "{name}: {}", value(&out, name));
        }
        assert_eq!(p.workbook(out.book).unwrap().sheets[out.param_sheet].name, "FitNL1");
        // The curve follows the fitted parameters.
        let (cx, cy) = (p.numeric(out.curve_x).unwrap(), p.numeric(out.curve_y).unwrap());
        assert!(cx.iter().zip(cy).all(|(x, y)| (gauss(*x) - y).abs() < 1e-6));

        let (mut p, y) = sheet_with(|x| 3.0 + 7.0 * (-x / 4.0).exp());
        let model =
            FitModel::Formula { formula: "y0 + A*exp(-x/t)".into(), params: vec!["y0".into(), "A".into(), "t".into()] };
        let mut req = FitRequest::new(y, model);
        req.params = vec![
            ParamSetting { name: "A".into(), initial: Some(5.0), ..Default::default() },
            ParamSetting { name: "t".into(), initial: Some(2.0), ..Default::default() },
        ];
        let out = p.fit(&req).unwrap();
        for (name, want) in [("y0", 3.0), ("A", 7.0), ("t", 4.0)] {
            assert!((value(&out, name) - want).abs() < 1e-6, "{name}: {}", value(&out, name));
        }
    }

    #[test]
    fn parameter_settings_are_applied_and_checked() {
        let (mut p, y) = sheet_with(|x| 1.0 + 2.0 * x);
        // A fixed intercept of a linear fit.
        let mut req = FitRequest::new(y, FitModel::Linear);
        req.params =
            vec![ParamSetting { name: "Intercept".into(), initial: Some(0.0), fixed: true, ..Default::default() }];
        let out = p.fit(&req).unwrap();
        assert_eq!(value(&out, "Intercept"), 0.0);
        assert!(out.report.param("Intercept").unwrap().fixed);

        // A fixed parameter of a nonlinear fit stays where it was put.
        let mut req =
            FitRequest::new(y, FitModel::Formula { formula: "a + b*x".into(), params: vec!["a".into(), "b".into()] });
        req.params = vec![ParamSetting { name: "a".into(), initial: Some(1.0), fixed: true, ..Default::default() }];
        let out = p.fit(&req).unwrap();
        assert_eq!(value(&out, "a"), 1.0);
        assert!((value(&out, "b") - 2.0).abs() < 1e-8);

        let before = p.clone();
        for (settings, model, why) in [
            (ParamSetting { name: "Nope".into(), ..Default::default() }, FitModel::Linear, "unknown name"),
            (
                ParamSetting { name: "B1".into(), initial: Some(1.0), fixed: true, ..Default::default() },
                FitModel::Polynomial { order: 2 },
                "only the intercept can be fixed",
            ),
            (
                ParamSetting { name: "Slope".into(), lower: Some(0.0), ..Default::default() },
                FitModel::Linear,
                "no bounds",
            ),
            (
                ParamSetting { name: "Slope".into(), fixed: true, ..Default::default() },
                FitModel::Linear,
                "fixed without a value",
            ),
            (
                ParamSetting { name: "w".into(), lower: Some(2.0), upper: Some(1.0), ..Default::default() },
                FitModel::BuiltIn("Gauss".into()),
                "crossed bounds",
            ),
        ] {
            let mut req = FitRequest::new(y, model);
            req.params = vec![settings];
            let err = p.fit(&req).unwrap_err();
            assert!(matches!(err, FitRequestError::Fit(FitError::BadFunction(_))), "{why}: {err}");
        }
        // Values outside the bounds, and start values of a closed-form fit.
        for (settings, model, why) in [
            (
                ParamSetting { name: "w".into(), initial: Some(3.0), fixed: true, lower: Some(5.0), upper: Some(6.0) },
                FitModel::BuiltIn("Gauss".into()),
                "fixed value below the lower bound",
            ),
            (
                ParamSetting { name: "w".into(), initial: Some(9.0), upper: Some(6.0), ..Default::default() },
                FitModel::BuiltIn("Gauss".into()),
                "start value above the upper bound",
            ),
            (
                ParamSetting { name: "w".into(), initial: Some(-1.0), ..Default::default() },
                FitModel::BuiltIn("Gauss".into()),
                "start value below the function's own lower bound of 0",
            ),
            (
                ParamSetting { name: "Intercept".into(), initial: Some(100.0), ..Default::default() },
                FitModel::Linear,
                "a start value for a closed-form fit",
            ),
        ] {
            let mut req = FitRequest::new(y, model);
            req.params = vec![settings];
            let err = p.fit(&req).unwrap_err();
            assert!(matches!(err, FitRequestError::Fit(FitError::BadFunction(_))), "{why}: {err}");
        }
        let err = p.fit(&FitRequest::new(y, FitModel::BuiltIn("NoSuchFunction".into()))).unwrap_err();
        assert!(err.to_string().contains("--list"), "{err}");
        assert_eq!(p, before, "failed fits change nothing");
    }

    #[test]
    fn built_in_peaks_report_derived_quantities() {
        let (mut p, y) = sheet_with(|x| {
            12.0 / (3.0 * (std::f64::consts::PI / 2.0).sqrt()) * (-2.0 * ((x - 18.0) / 3.0).powi(2)).exp()
        });
        let out = p.fit(&FitRequest::new(y, FitModel::BuiltIn("Gauss".into()))).unwrap();
        if let Some((_, fwhm)) = out.derived.iter().find(|(n, _)| n.eq_ignore_ascii_case("FWHM")) {
            // For Origin's Gauss, w is twice the standard deviation: FWHM = w * sqrt(ln 4).
            assert!((fwhm - 3.0 * 4f64.ln().sqrt()).abs() < 1e-5, "{fwhm}");
            let ss = &p.workbook(out.book).unwrap().sheets[out.stats_sheet];
            assert!(ss.columns[0].text().unwrap().iter().any(|n| n.eq_ignore_ascii_case("FWHM")));
        } else {
            panic!("Gauss has no FWHM among {:?}", out.derived);
        }
    }

    #[test]
    fn the_test_engine_derived_value_reaches_the_stats_sheet() {
        let (mut p, _, _, y, _) = sample();
        let out = p.fit_with(&FitRequest::new(y, FitModel::Linear), line_engine).unwrap();
        assert_eq!(out.derived.len(), 1);
        let ss = &p.workbook(out.book).unwrap().sheets[out.stats_sheet];
        let names = ss.columns[0].text().unwrap();
        let at = names.iter().position(|n| n == "Twice the slope").unwrap();
        assert!((ss.columns[1].numeric().unwrap()[at] - 6.0).abs() < 1e-12);
    }

    #[test]
    fn bands_become_curve_sheet_columns_and_dashed_plots() {
        let (mut p, y) = sheet_with(|x| 1.5 - 0.25 * x + 0.05 * (3.0 * x).sin());
        let g = p.plot_columns(Template::Line, &[y]).unwrap();
        let mut req = FitRequest::new(y, FitModel::Linear);
        req.curve_points = 50;
        let none = p.fit(&req).unwrap();
        assert!(none.band_columns.is_empty() && none.bands.is_none());
        assert_eq!(p.graph(g).unwrap().layers[0].plots.len(), 2);

        req.bands = BandChoice::Both;
        req.band_level = 0.9;
        let out = p.fit(&req).unwrap();
        let names: Vec<&str> = out.band_columns.iter().map(|b| b.what).collect();
        assert_eq!(
            names,
            ["lower confidence limit", "upper confidence limit", "lower prediction limit", "upper prediction limit"]
        );
        let b = out.bands.as_ref().unwrap();
        assert_eq!(b.level, 0.9);
        let curve = p.numeric(out.curve_y).unwrap().to_vec();
        let lcl = p.numeric(out.band_columns[0].id).unwrap().to_vec();
        let upl = p.numeric(out.band_columns[3].id).unwrap().to_vec();
        assert_eq!(lcl.len(), 50);
        for i in 0..50 {
            assert!(lcl[i] < curve[i] && upl[i] > curve[i]);
            assert!(b.pred_upper[i] > b.conf_upper[i]);
        }
        assert!(p.column(out.band_columns[0].id).unwrap().long_name.starts_with("LCL"));
        // The curve plus four band plots were added to the graph (the first fit added one curve).
        let plots = &p.graph(g).unwrap().layers[0].plots;
        assert_eq!(plots.len(), 2 + 1 + 4);
        assert_eq!(plots[3].line.dash, Dash::Dash);
        assert_eq!(plots[5].line.dash, Dash::Dot);

        // Only confidence bands, not drawn.
        req.bands = BandChoice::Confidence;
        req.plot_bands = false;
        let out = p.fit(&req).unwrap();
        assert_eq!(out.band_columns.len(), 2);
        assert_eq!(p.graph(g).unwrap().layers[0].plots.len(), 7 + 1);
        // A bad band level is refused and changes nothing.
        let before = p.clone();
        req.band_level = 1.5;
        assert!(p.fit(&req).is_err());
        assert_eq!(p, before);
    }

    #[test]
    fn bands_without_degrees_of_freedom_are_skipped_with_a_warning() {
        let mut p = Project::new();
        let book = p.add_workbook("data");
        p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![0.0, 1.0])).unwrap();
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 3.0])).unwrap();
        let g = p.plot_columns(Template::Line, &[y]).unwrap();
        let mut req = FitRequest::new(y, FitModel::Linear);
        req.bands = BandChoice::Both;
        let out = p.fit(&req).unwrap();
        assert!(out.band_columns.is_empty() && out.bands.is_none());
        assert!(out.report.warnings.iter().any(|w| w.contains("bands are undefined")));
        assert_eq!(p.graph(g).unwrap().layers[0].plots.len(), 2);
    }

    /// T331: Auto Parameter Initialization off starts from the function's own values (1 for
    /// ExpDec1) or the typed ones; on (the default) from the guess.
    #[test]
    fn auto_parameter_initialization_can_be_turned_off() {
        let (mut p, y) = sheet_with(|x| 2.0 + 3.0 * (-x / 6.0).exp());
        let mut req = FitRequest::new(y, FitModel::BuiltIn("ExpDec1".into()));
        req.max_iterations = 0;
        let starts = |p: &mut Project, r: &FitRequest| -> Vec<f64> {
            p.fit(r).unwrap().report.params.iter().map(|q| q.value).collect()
        };
        let guessed = starts(&mut p, &req);
        assert!(guessed.iter().any(|v| (v - 1.0).abs() > 1e-6), "{guessed:?}");
        req.auto_init = false;
        assert_eq!(starts(&mut p, &req), [1.0, 1.0, 1.0]);
        req.params = vec![ParamSetting { name: "t1".into(), initial: Some(4.0), ..Default::default() }];
        assert_eq!(starts(&mut p, &req), [1.0, 1.0, 4.0]);
        // Off, the fit still converges from those starts.
        req.max_iterations = 400;
        req.params.clear();
        let o = p.fit(&req).unwrap();
        assert_eq!(o.report.status, FitStatus::Converged);
        assert!((o.report.params[2].value - 6.0).abs() < 1e-4, "{:?}", o.report.params);
    }

    #[test]
    fn rout_leaves_planted_outliers_out_of_a_nonlinear_fit() {
        // T535: an exponential decay with two points pushed far off.
        let (mut p, y) = sheet_with(|x| {
            let off = if (x - 5.0).abs() < 1e-9 {
                2.0
            } else if (x - 20.0).abs() < 1e-9 {
                -1.5
            } else {
                0.0
            };
            2.0 + 3.0 * (-x / 6.0).exp() + 0.01 * (5.0 * x).sin() + off
        });
        let mut req = FitRequest::new(y, FitModel::BuiltIn("ExpDec1".into()));
        req.add_to_graphs = false;
        let plain = p.fit(&req).unwrap();
        req.rout = Some(0.01);
        let robust = p.fit(&req).unwrap();
        assert!(robust.report.warnings.iter().any(|w| w.contains("2 outlier(s)")), "{:?}", robust.report.warnings);
        // The fit without the outliers recovers the decay constant far better.
        assert!((value(&robust, "t1") - 6.0).abs() < 0.05, "{}", value(&robust, "t1"));
        assert!((value(&robust, "t1") - 6.0).abs() < (value(&plain, "t1") - 6.0).abs());
        // A straight-line fit is refused.
        let mut line = FitRequest::new(y, FitModel::Linear);
        line.rout = Some(0.01);
        assert!(p.fit(&line).is_err());
    }

    /// The decay of [`rout_leaves_planted_outliers_out_of_a_nonlinear_fit`]: outliers at x = 5 (sheet row 20) and
    /// x = 20 (sheet row 80); `clean` true leaves them out.
    fn decay_with_two_outliers(x: f64, clean: bool) -> f64 {
        let shift = |at: f64, by: f64| if !clean && (x - at).abs() < 1e-9 { by } else { 0.0 };
        2.0 + 3.0 * (-x / 6.0).exp() + 0.01 * (5.0 * x).sin() + shift(5.0, 2.0) + shift(20.0, -1.5)
    }

    #[test]
    fn rout_masks_the_outliers_it_leaves_out() {
        // T535: the planted outliers are masked in the Y column at their sheet rows, after the fit, which keeps
        // its numbers. Nothing is masked unless the request asks for it and ROUT is on.
        let (mut p, y) = sheet_with(|x| decay_with_two_outliers(x, false));
        let mut req = FitRequest::new(y, FitModel::BuiltIn("ExpDec1".into()));
        req.add_to_graphs = false;
        req.rout = Some(0.01);
        req.mask_outliers = true;
        let masked = p.fit(&req).unwrap();
        assert_eq!(masked.outlier_rows, vec![20, 80]);
        let mask: Vec<usize> = p.column(y).unwrap().mask.iter().copied().collect();
        assert_eq!(mask, vec![20, 80]);
        assert!(masked.message.ends_with("2 outlier(s) masked"), "{}", masked.message);

        // The same fit without masking has the same numbers and no masks.
        let (mut q, yq) = sheet_with(|x| decay_with_two_outliers(x, false));
        let mut plain = req.clone();
        plain.y = yq;
        plain.mask_outliers = false;
        let unmasked = q.fit(&plain).unwrap();
        assert_eq!(unmasked.outlier_rows, vec![20, 80]);
        assert!(q.column(yq).unwrap().mask.is_empty());
        assert_eq!(value(&masked, "t1"), value(&unmasked, "t1"));
        assert_eq!(masked.report.fitted, unmasked.report.fitted);
        assert_eq!(masked.report.residuals, unmasked.report.residuals);

        // A row range that does not start at the first row keeps the sheet rows, not the rows of the range.
        let (mut r, yr) = sheet_with(|x| decay_with_two_outliers(x, false));
        let mut ranged = req.clone();
        ranged.y = yr;
        ranged.rows = RowRange::Rows(11, 161);
        let o = r.fit(&ranged).unwrap();
        assert_eq!(o.outlier_rows, vec![20, 80]);
        let mask: Vec<usize> = r.column(yr).unwrap().mask.iter().copied().collect();
        assert_eq!(mask, vec![20, 80]);

        // A range that starts after the first outlier leaves only the second one, which keeps its sheet row.
        let (mut s, ys) = sheet_with(|x| decay_with_two_outliers(x, false));
        let mut later = req.clone();
        later.y = ys;
        later.rows = RowRange::Rows(31, 161);
        let l = s.fit(&later).unwrap();
        assert_eq!(l.outlier_rows, vec![80]);
        let mask: Vec<usize> = s.column(ys).unwrap().mask.iter().copied().collect();
        assert_eq!(mask, vec![80]);

        // A second run on the masked column fits the unmasked rows only: its masks add to the old ones.
        p.fit(&req).unwrap();
        assert!(p.column(y).unwrap().mask.contains(&20) && p.column(y).unwrap().mask.contains(&80));

        // Without the request, or without ROUT, no cell is masked.
        let (mut off, yo) = sheet_with(|x| decay_with_two_outliers(x, false));
        let mut no_flag = req.clone();
        no_flag.y = yo;
        no_flag.mask_outliers = false;
        off.fit(&no_flag).unwrap();
        assert!(off.column(yo).unwrap().mask.is_empty());
        let (mut no_rout, yn) = sheet_with(|x| decay_with_two_outliers(x, false));
        let mut without = req.clone();
        without.y = yn;
        without.rout = None;
        let plain_fit = no_rout.fit(&without).unwrap();
        assert!(plain_fit.outlier_rows.is_empty());
        assert!(no_rout.column(yn).unwrap().mask.is_empty());

        // Clean data: ROUT finds nothing, so nothing is masked even when asked.
        let (mut clean, yc) = sheet_with(|x| decay_with_two_outliers(x, true));
        let mut clean_req = req.clone();
        clean_req.y = yc;
        let c = clean.fit(&clean_req).unwrap();
        assert!(c.outlier_rows.is_empty());
        assert!(clean.column(yc).unwrap().mask.is_empty());
    }

    /// X, Y, Y error, X error: Pearson's data with York's weights (York 1966).
    fn york_sheet() -> (Project, [ColumnId; 4]) {
        let mut p = Project::new();
        let book = p.add_workbook("york");
        let wx = [1000.0, 1000.0, 500.0, 800.0, 200.0, 80.0, 60.0, 20.0, 1.8, 1.0];
        let wy = [1.0, 1.8, 4.0, 8.0, 20.0, 20.0, 70.0, 70.0, 100.0, 500.0];
        let error = |w: &[f64]| w.iter().map(|w| 1.0 / w.sqrt()).collect::<Vec<f64>>();
        let ids = [
            (Designation::X, vec![0.0, 0.9, 1.8, 2.6, 3.3, 4.4, 5.2, 6.1, 6.5, 7.4]),
            (Designation::Y, vec![5.9, 5.4, 4.4, 4.6, 3.5, 3.7, 2.8, 2.8, 2.4, 1.5]),
            (Designation::YError, error(&wy)),
            (Designation::XError, error(&wx)),
        ]
        .map(|(d, v)| p.add_column(book, 0, d, ColumnData::numeric(v)).unwrap());
        (p, ids)
    }

    #[test]
    fn orthogonal_distance_regression_takes_the_error_columns_of_the_sheet() {
        let (mut p, [_, y, ey, ex]) = york_sheet();
        let mut line = FitRequest::new(y, FitModel::LinearXError);
        line.weighting = FitWeighting::Instrumental;
        let york = p.fit(&line).unwrap();
        let mut req =
            FitRequest::new(y, FitModel::Formula { formula: "a + b*x".into(), params: vec!["a".into(), "b".into()] });
        req.algorithm = Algorithm::OrthogonalDistance;
        req.weighting = FitWeighting::Instrumental;
        let odr = p.fit(&req).unwrap();
        for (a, b) in odr.report.params.iter().zip(&york.report.params) {
            assert!((a.value - b.value).abs() < 1e-8 && (a.std_error - b.std_error).abs() < 1e-8, "{a:?} {b:?}");
        }
        assert!((odr.report.stats.rss - 11.866).abs() < 1e-3 && odr.report.stats.dof == 8);
        assert!(odr.report.warnings.is_empty(), "{:?}", odr.report.warnings);
        // The statistics sheet says how the fit was made and where the X errors came from.
        let ws = &p.workbook(odr.book).unwrap().sheets[odr.stats_sheet];
        let texts: Vec<String> = ws.columns.iter().flat_map(|c| (0..12).map(|i| c.cell_text(i))).collect();
        assert!(texts.iter().any(|t| t == "Orthogonal Distance Regression"), "{texts:?}");
        assert!(texts.iter().any(|t| t.contains("D")) && texts.iter().any(|t| t == "X errors"), "{texts:?}");

        // The regular residuals and their plots are there, as for the straight line.
        req.residuals = ResidualOptions { norm: true, plots: vec![ResidualPlot::Predicted], ..Default::default() };
        let r = p.fit(&req).unwrap().residuals.unwrap();
        assert!((r.statistics[0].1 - odr.report.stats.rss.sqrt()).abs() < 1e-12 && r.graphs.len() == 1, "{r:?}");
        req.residuals = ResidualOptions::default();

        // Chosen columns, without scaling: the errors of a and b of York's own formula.
        (req.x_error, req.y_error, req.scale_errors) = (Some(ex), Some(ey), false);
        let raw = p.fit(&req).unwrap();
        let k = odr.report.stats.reduced_chi_sqr.sqrt();
        assert!((raw.report.params[1].std_error * k - odr.report.params[1].std_error).abs() < 1e-12);

        // A masked point counts neither here nor in the straight-line fit.
        p.column_mut(y).unwrap().mask.insert(8);
        (req.scale_errors, req.x_error) = (true, None);
        let (a, b) = (p.fit(&req).unwrap(), p.fit(&line).unwrap());
        assert_eq!((a.report.stats.n_points, b.report.stats.n_points), (9, 9));
        assert!((a.report.params[1].value - b.report.params[1].value).abs() < 1e-8);

        // Without weights every Y has the error 1, and the report says so.
        req.weighting = FitWeighting::None;
        let w = p.fit(&req).unwrap().report.warnings;
        assert!(w.iter().any(|w| w.starts_with("no Y errors were used")), "{w:?}");
    }

    #[test]
    fn what_orthogonal_distance_regression_cannot_do_is_refused() {
        let (mut p, [_, y, ..]) = york_sheet();
        let before = p.clone();
        let formula = |f: &str| FitModel::Formula { formula: f.into(), params: vec!["a".into(), "b".into()] };
        let mut req = FitRequest::new(y, formula("a + b*x"));
        req.algorithm = Algorithm::OrthogonalDistance;
        let refused = |p: &mut Project, r: &FitRequest, why: &str| {
            let e = p.fit(r).map(|_| ()).unwrap_err().to_string();
            assert!(e.contains(why), "{e}");
        };
        for model in [FitModel::Linear, FitModel::Polynomial { order: 2 }] {
            refused(&mut p, &FitRequest { model, ..req.clone() }, "needs a nonlinear function");
        }
        refused(&mut p, &FitRequest { rout: Some(0.01), ..req.clone() }, "ROUT does not work");
        let leverage = ResidualOptions { columns: vec![ResidualColumn::Leverage], ..ResidualOptions::default() };
        refused(&mut p, &FitRequest { residuals: leverage, ..req.clone() }, "regular residuals only");
        let e = p.fit_multi(&[req.clone(), req.clone()], Some(&[])).map(|_| ()).unwrap_err().to_string();
        assert!(e.contains("one curve y = f(x) at a time"), "{e}");
        let other = FitRequest { algorithm: Algorithm::LevenbergMarquardt, ..req.clone() };
        let e = p.compare_models(&req, &other).map(|_| ()).unwrap_err().to_string();
        assert!(e.contains("another fit by it"), "{e}");
        assert_eq!(p, before);
        assert!(p.compare_models(&req, &FitRequest { model: formula("a*exp(-x/b)"), ..req.clone() }).is_ok());
    }

    #[test]
    fn nonlinear_fits_give_bands_and_obey_the_iteration_controls() {
        let (mut p, y) = sheet_with(|x| 2.0 + 3.0 * (-x / 6.0).exp() + 0.01 * (5.0 * x).sin());
        let mut req = FitRequest::new(y, FitModel::BuiltIn("ExpDec1".into()));
        req.curve_points = 20;
        req.bands = BandChoice::Prediction;
        let out = p.fit(&req).unwrap();
        assert_eq!(out.band_columns.len(), 2);
        assert!(out.band_columns.iter().all(|b| b.prediction));
        let (lo, hi) = (out.bands.as_ref().unwrap().pred_lower.clone(), out.bands.as_ref().unwrap().pred_upper.clone());
        assert!(lo.iter().zip(&hi).all(|(a, b)| a < b));
        // One iteration is not enough to converge, and the limit is reported.
        let mut one = req.clone();
        one.max_iterations = 1;
        one.bands = BandChoice::None;
        let r = p.fit(&one);
        let iterations = match &r {
            Ok(o) => o.report.stats.iterations.unwrap_or(0),
            Err(_) => 1,
        };
        assert!(iterations <= 1, "{iterations}");
        // The simplex algorithm reaches the same fit.
        let mut sx = req.clone();
        sx.bands = BandChoice::None;
        let lm_rss = p.fit(&sx).unwrap().report.stats.rss;
        sx.algorithm = Algorithm::Simplex;
        let o = p.fit(&sx).unwrap();
        assert_eq!(o.report.status, FitStatus::Converged);
        assert!((o.report.stats.rss - lm_rss).abs() <= 1e-6 * lm_rss.max(1e-12), "{} {lm_rss}", o.report.stats.rss);
        // No iterations at all reports the starting values and says the fit did not converge.
        let mut none = req.clone();
        none.bands = BandChoice::None;
        none.max_iterations = 0;
        let o = p.fit(&none).unwrap();
        assert_eq!(o.report.status, FitStatus::MaxIterations);
        assert_eq!(o.report.stats.iterations.unwrap_or(0), 0);
        // A curve of one's own X range.
        let mut ranged = req.clone();
        ranged.bands = BandChoice::None;
        ranged.curve_range = Some((-5.0, 40.0));
        let o = p.fit(&ranged).unwrap();
        let cx = p.numeric(o.curve_x).unwrap();
        assert_eq!((cx[0], cx[cx.len() - 1]), (-5.0, 40.0));
        ranged.curve_range = Some((3.0, 3.0));
        assert!(p.fit(&ranged).is_err());
        let mut bad = req.clone();
        bad.max_iterations = 400;
        bad.tolerance = 0.0;
        assert!(p.fit(&bad).is_err());
    }

    #[test]
    fn linspace_hits_both_ends() {
        assert_eq!(linspace(0.0, 1.0, 3), [0.0, 0.5, 1.0]);
        assert_eq!(linspace(2.0, 2.0, 1), [2.0]);
        let v = linspace(0.1, 0.7, 7);
        assert_eq!(v[6], 0.7);
    }

    fn weighted_data(weighting: FitWeighting, scale: bool) -> FitData {
        let x: Vec<f64> = (1..=20).map(f64::from).collect();
        let y: Vec<f64> = x.iter().map(|x| 1.0 + 0.5 * x + 0.1 * (2.3 * x).sin()).collect();
        let e: Vec<f64> = x.iter().map(|x| 0.05 + 0.01 * x).collect();
        let y_error = match weighting {
            FitWeighting::Direct => Some(e.iter().map(|e| 1.0 / (e * e)).collect()),
            FitWeighting::Instrumental => Some(e),
            _ => None,
        };
        FitData {
            x,
            y,
            y_error,
            x_error: None,
            weighting,
            confidence_level: 0.95,
            max_iterations: 400,
            tolerance: 1e-9,
            scale_errors: scale,
            algorithm: Algorithm::LevenbergMarquardt,
            auto_init: true,
            rout: None,
            damping: None,
            xerr: XErrSettings::default(),
        }
    }

    #[test]
    fn direct_weights_give_the_instrumental_fit_of_the_same_weights() {
        for model in [FitModel::Linear, FitModel::BuiltIn("Line".into())] {
            let a = run_engine(&model, &[], &weighted_data(FitWeighting::Instrumental, true)).unwrap().report;
            let b = run_engine(&model, &[], &weighted_data(FitWeighting::Direct, true)).unwrap().report;
            for (p, q) in a.params.iter().zip(&b.params) {
                assert!((p.value - q.value).abs() < 1e-9 * p.value.abs().max(1.0), "{model:?}");
                assert!((p.std_error - q.std_error).abs() < 1e-9 * p.std_error, "{model:?}");
            }
        }
    }

    /// Origin's FitLRXErrCurve sheet with Confidence Bands on (dialog runs, fitting.md section 12): three
    /// rows each of four runs. The reduced chi-square is 0.00017, 0.70, 6.4 and 0.00017 (level 80 %).
    #[test]
    fn x_error_bands_are_the_ones_origin_draws_also_below_a_reduced_chi_square_of_one() {
        type Run = (&'static [f64], &'static [f64], &'static [f64], &'static [f64], f64, [[f64; 3]; 3]);
        let runs: [Run; 4] = [
            (
                &[0.0, 1.0, 2.0, 3.0, 4.0, 5.0],
                &[1.01, 2.01, 3.02, 3.98, 5.01, 5.99],
                &[0.5, 0.5, 0.5, 0.5, 0.5, 0.5],
                &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
                0.95,
                [
                    [0.0, 0.9839591629776303, 1.0426588587755663],
                    [2.5025025025025025, 3.489270296355245, 3.5223814039900136],
                    [5.0, 5.964007807891101, 6.022707503689037],
                ],
            ),
            (
                &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0],
                &[2.3, 3.9, 6.4, 7.7, 10.6, 11.5, 14.4, 15.8],
                &[0.1, 0.2, 0.15, 0.3, 0.25, 0.2, 0.1, 0.35],
                &[0.2, 0.3, 0.25, 0.4, 0.3, 0.2, 0.45, 0.3],
                0.95,
                [
                    [1.0, 1.7777896421504944, 2.726124242468267],
                    [4.503503503503504, 8.764039746519044, 9.473779207003426],
                    [8.0, 15.260484623810168, 16.683771588478205],
                ],
            ),
            (
                &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0],
                &[2.9, 4.1, 8.4, 7.9, 13.1, 11.2, 17.5],
                &[0.2, 0.3, 0.1, 0.25, 0.2, 0.3, 0.15],
                &[0.3, 0.4, 0.2, 0.5, 0.3, 0.6, 0.25],
                0.95,
                [
                    [1.0, 0.5625895007842967, 5.212325056604196],
                    [4.003003003003003, 8.846522073645856, 11.407656636182386],
                    [7.0, 14.96129069954935, 19.74319363441376],
                ],
            ),
            (
                &[0.0, 1.0, 2.0, 3.0, 4.0, 5.0],
                &[1.01, 2.01, 3.02, 3.98, 5.01, 5.99],
                &[0.5, 0.5, 0.5, 0.5, 0.5, 0.5],
                &[1.0, 1.0, 1.0, 1.0, 1.0, 1.0],
                0.8,
                [
                    [0.0, 0.9971014615836781, 1.0295165601695184],
                    [2.5025025025025025, 3.496683555620013, 3.5149681447252457],
                    [5.0, 5.977150106497149, 6.009565205082989],
                ],
            ),
        ];
        for (x, y, sx, sy, level, rows) in runs {
            let mut d = weighted_data(FitWeighting::Instrumental, true);
            (d.x, d.y, d.x_error, d.y_error) = (x.to_vec(), y.to_vec(), Some(sx.to_vec()), Some(sy.to_vec()));
            let fitted = run_engine(&FitModel::LinearXError, &[], &d).unwrap();
            let at: Vec<f64> = rows.iter().map(|r| r[0]).collect();
            let bands = fitted.bands.as_ref().expect("bands")(&at, level).unwrap();
            for (i, [_, low, high]) in rows.into_iter().enumerate() {
                // Origin's own values agree with the formula to 2e-9 of the half width (its t quantile).
                let tolerance = 1e-8 * (high - low) / 2.0;
                assert!((bands.conf_lower[i] - low).abs() < tolerance, "{level} {i}: {} {low}", bands.conf_lower[i]);
                assert!((bands.conf_upper[i] - high).abs() < tolerance, "{level} {i}: {} {high}", bands.conf_upper[i]);
            }
        }
        let mut unscaled = weighted_data(FitWeighting::Instrumental, false);
        unscaled.x_error = Some(vec![0.1; unscaled.x.len()]);
        let error = run_engine(&FitModel::LinearXError, &[], &unscaled).err().expect("refused").to_string();
        assert!(error.contains("no switch"), "{error}");
    }

    /// The T832 data through the engine with the request options: York with correlation 0.5, FV and Deming. The
    /// expected slopes are from mpmath (the brief's table), not from this code.
    #[test]
    fn xerr_methods_take_the_options_of_the_request() {
        use argos_fit::xerr::XErrMethod;
        let slope = |r: &FitReport| r.params[1].value;
        let close = |got: f64, want: f64| assert!((got - want).abs() <= 1e-8 * want.abs(), "{got} != {want}");
        let base = |d: &mut FitData| {
            d.x = (1..=8).map(f64::from).collect();
            d.y = vec![2.3, 3.9, 6.4, 7.7, 10.6, 11.5, 14.4, 15.8];
            d.x_error = Some(vec![0.1, 0.2, 0.15, 0.3, 0.25, 0.2, 0.1, 0.35]);
            d.y_error = Some(vec![0.2, 0.3, 0.25, 0.4, 0.3, 0.2, 0.45, 0.3]);
        };
        let mut d = weighted_data(FitWeighting::Instrumental, true);
        base(&mut d);
        close(slope(&run_engine(&FitModel::LinearXError, &[], &d).unwrap().report), 1.960024452);
        d.xerr.correlation = 0.5;
        close(slope(&run_engine(&FitModel::LinearXError, &[], &d).unwrap().report), 1.960429865);
        d.xerr.correlation = 0.0;
        d.xerr.method = XErrMethod::Fv;
        close(slope(&run_engine(&FitModel::LinearXError, &[], &d).unwrap().report), 1.960024452);
        d.xerr.correlation = 0.5;
        let e = run_engine(&FitModel::LinearXError, &[], &d).err().expect("refused").to_string();
        assert!(e.contains("York"), "{e}");
        // FV's prediction bands use its own scatter, finite for these data.
        d.xerr.correlation = 0.0;
        d.xerr.method = XErrMethod::Fv;
        let fv = run_engine(&FitModel::LinearXError, &[], &d).unwrap();
        let bands = fv.bands.as_ref().expect("bands")(&[1.0, 8.0], 0.95).unwrap();
        assert!(bands.pred_upper.iter().chain(&bands.conf_upper).all(|v| v.is_finite()), "{bands:?}");
        // Deming: no weighting, and no X errors needed.
        d.xerr = XErrSettings { method: XErrMethod::Deming, ..Default::default() };
        let refused = run_engine(&FitModel::LinearXError, &[], &d).err().expect("refused").to_string();
        assert!(refused.contains("no weighting"), "{refused}");
        d.weighting = FitWeighting::None;
        d.y_error = None;
        d.x_error = None;
        let deming = run_engine(&FitModel::LinearXError, &[], &d).unwrap();
        close(slope(&deming.report), 1.976954455);
        assert!(deming.report.stats.pearson_r.is_some());
        let bands = deming.bands.as_ref().expect("bands")(&[1.0, 8.0], 0.95).unwrap();
        assert!(bands.conf_lower.iter().chain(&bands.pred_upper).all(|v| v.is_finite()));
        // FV's prediction bands use the FV scatter, which is finite.
        d.xerr.method = XErrMethod::Fv;
        assert!(run_engine(&FitModel::LinearXError, &[], &d).is_err(), "FV needs X errors");
    }

    /// Prediction bands of Deming (scatter `L s2`) and of FV (scatter `S/(n-2)`) with the numbers of the brief (T832):
    /// the half width is `t sqrt(var + scatter)` of the covariance, so a wrong scatter fails here.
    #[test]
    fn xerr_prediction_bands_use_the_scatter_of_each_method() {
        use argos_fit::xerr::XErrMethod;
        let x: Vec<f64> = (1..=8).map(f64::from).collect();
        let y = vec![2.3, 3.9, 6.4, 7.7, 10.6, 11.5, 14.4, 15.8];
        let check = |fitted: &FittedModel, scatter: f64| {
            let r = &fitted.report;
            let at = [1.0, 4.5, 8.0];
            let bands = fitted.bands.as_ref().expect("bands")(&at, 0.95).unwrap();
            let cov = &r.covariance;
            for (i, &xv) in at.iter().enumerate() {
                let var = cov[0] + 2.0 * xv * cov[1] + xv * xv * cov[3];
                let conf = bands.t * var.sqrt();
                let pred = bands.t * (var + scatter).sqrt();
                let (got_c, got_p) = (bands.conf_upper[i] - bands.fit[i], bands.pred_upper[i] - bands.fit[i]);
                assert!((got_c - conf).abs() <= 1e-9 * conf, "confidence at {xv}: {got_c} != {conf}");
                assert!((got_p - pred).abs() <= 1e-9 * pred, "prediction at {xv}: {got_p} != {pred}");
            }
        };
        // Deming with SDy = 2 (L = 4): reduced chi-square 0.02259501430 of the brief, scatter L s2.
        let mut d = weighted_data(FitWeighting::None, true);
        (d.x, d.y, d.x_error, d.y_error) = (x.clone(), y.clone(), None, None);
        d.xerr = XErrSettings { method: XErrMethod::Deming, sd_y: 2.0, ..Default::default() };
        let deming = run_engine(&FitModel::LinearXError, &[], &d).unwrap();
        assert!((deming.report.stats.reduced_chi_sqr - 0.02259501430).abs() < 1e-10);
        check(&deming, 4.0 * 0.02259501430);
        // FV: scatter S/(n-2) with the York S of the brief (4.179720733, six degrees of freedom).
        let mut d = weighted_data(FitWeighting::Instrumental, true);
        (d.x, d.y) = (x, y);
        d.x_error = Some(vec![0.1, 0.2, 0.15, 0.3, 0.25, 0.2, 0.1, 0.35]);
        d.y_error = Some(vec![0.2, 0.3, 0.25, 0.4, 0.3, 0.2, 0.45, 0.3]);
        d.xerr.method = XErrMethod::Fv;
        let fv = run_engine(&FitModel::LinearXError, &[], &d).unwrap();
        check(&fv, 4.179_720_733 / 6.0);
    }

    /// York with a correlation names it on the statistics sheet; the other methods do not (T832).
    #[test]
    fn york_with_a_correlation_names_it_on_the_statistics_sheet() {
        let (mut p, [_, y, _, _]) = york_sheet();
        let mut req = FitRequest::new(y, FitModel::LinearXError);
        req.weighting = FitWeighting::Instrumental;
        req.xerr.correlation = 0.5;
        let out = p.fit(&req).unwrap();
        let ws = &p.workbook(out.book).unwrap().sheets[out.stats_sheet];
        let texts: Vec<String> = ws.columns.iter().flat_map(|c| (0..16).map(|i| c.cell_text(i))).collect();
        assert!(texts.iter().any(|t| t == "Correlation of X and Y errors"), "{texts:?}");
        assert!(texts.iter().any(|t| t == "York"), "{texts:?}");
    }

    /// The statistics sheet names the computation method and the setting of Deming's method (T832).
    #[test]
    fn the_statistics_sheet_names_the_computation_method() {
        let (mut p, [_, y, _, _]) = york_sheet();
        let mut req = FitRequest::new(y, FitModel::LinearXError);
        req.xerr = XErrSettings { method: argos_fit::xerr::XErrMethod::Deming, sd_y: 2.0, ..Default::default() };
        let out = p.fit(&req).unwrap();
        let ws = &p.workbook(out.book).unwrap().sheets[out.stats_sheet];
        let texts: Vec<String> = ws.columns.iter().flat_map(|c| (0..16).map(|i| c.cell_text(i))).collect();
        assert!(texts.iter().any(|t| t == "Deming"), "{texts:?}");
        assert!(texts.iter().any(|t| t == "Standard deviation of Y"), "{texts:?}");
        assert!(!texts.iter().any(|t| t == "Correlation of X and Y errors"), "{texts:?}");
    }

    #[test]
    fn unscaled_errors_are_the_scaled_ones_over_sqrt_reduced_chi_square() {
        for model in [FitModel::Linear, FitModel::Polynomial { order: 2 }, FitModel::BuiltIn("Line".into())] {
            let on = run_engine(&model, &[], &weighted_data(FitWeighting::Instrumental, true)).unwrap().report;
            let off = run_engine(&model, &[], &weighted_data(FitWeighting::Instrumental, false)).unwrap().report;
            let s = on.stats.reduced_chi_sqr.sqrt();
            assert!((s - 1.0).abs() > 0.05, "the test data should not have a reduced chi-square near 1");
            for (p, q) in on.params.iter().zip(&off.params) {
                assert!((p.std_error / s - q.std_error).abs() < 1e-8 * q.std_error, "{model:?} {}", p.name);
            }
        }
    }

    #[test]
    fn without_weights_the_scale_switch_is_ignored() {
        for model in [FitModel::Linear, FitModel::BuiltIn("Line".into())] {
            let on = run_engine(&model, &[], &weighted_data(FitWeighting::None, true)).unwrap().report;
            let off = run_engine(&model, &[], &weighted_data(FitWeighting::None, false)).unwrap().report;
            for (p, q) in on.params.iter().zip(&off.params) {
                assert_eq!((p.value, p.std_error, p.lcl), (q.value, q.std_error, q.lcl), "{model:?}");
            }
        }
    }

    /// A workbook with X and two decaying columns that share their time constant.
    fn two_decays() -> (Project, ColumnId, ColumnId) {
        let mut p = Project::new();
        let book = p.add_workbook("decays");
        let xs: Vec<f64> = (0..30).map(|i| f64::from(i) * 0.3).collect();
        let y1: Vec<f64> =
            xs.iter().enumerate().map(|(i, x)| 1.0 + 4.0 * (-x / 2.0).exp() + 0.01 * (7.0 * i as f64).sin()).collect();
        let y2: Vec<f64> =
            xs.iter().enumerate().map(|(i, x)| 0.5 + 2.0 * (-x / 2.0).exp() + 0.01 * (5.0 * i as f64).sin()).collect();
        p.add_column(book, 0, Designation::X, ColumnData::numeric(xs)).unwrap();
        let a = p.add_column(book, 0, Designation::Y, ColumnData::numeric(y1)).unwrap();
        let b = p.add_column(book, 0, Designation::Y, ColumnData::numeric(y2)).unwrap();
        (p, a, b)
    }

    #[test]
    fn a_global_fit_shares_a_parameter_and_writes_one_table_for_all() {
        let (mut p, a, b) = two_decays();
        let reqs: Vec<FitRequest> =
            [a, b].iter().map(|y| FitRequest::new(*y, FitModel::BuiltIn("ExpDec1".into()))).collect();
        let out = p.fit_multi(&reqs, Some(&["t1".to_string()])).unwrap();
        assert_eq!(out.outcomes.len(), 2);
        let t = |i: usize| out.outcomes[i].report.param("t1").unwrap().clone();
        assert_eq!(t(0).value, t(1).value, "one shared time constant");
        assert!((t(0).value - 2.0).abs() < 0.05, "{}", t(0).value);
        assert_eq!(t(0).std_error, t(1).std_error);
        // 60 points, 5 free parameters: y0 and A1 of each dataset and the one t1.
        assert_eq!(out.outcomes[0].report.stats.dof, 55);
        let book = p.workbook(out.outcomes[0].book).unwrap();
        let summary = &book.sheets[out.summary_sheet.unwrap()];
        assert_eq!(summary.name, "FitNLGlobal1");
        assert_eq!(book.sheets[out.summary_sheet.unwrap() + 1].name, "FitNLGlobal1Stats");
        let names = summary.columns[0].text().unwrap().to_vec();
        assert_eq!(names, ["y0", "y0_2", "A1", "A1_2", "t1"]);
        // Each dataset has its own fitted column, residuals and curve sheet.
        assert!(out.outcomes[0].fitted_column != out.outcomes[1].fitted_column);
        assert!(out.message.contains("Global fit"));
    }

    #[test]
    fn independent_fits_of_several_columns_each_get_their_sheets_and_a_global_fit_needs_a_nonlinear_model() {
        let (mut p, a, b) = two_decays();
        let reqs: Vec<FitRequest> =
            [a, b].iter().map(|y| FitRequest::new(*y, FitModel::BuiltIn("ExpDec1".into()))).collect();
        let out = p.fit_multi(&reqs, None).unwrap();
        assert_eq!(out.outcomes.len(), 2);
        assert!(out.summary_sheet.is_none());
        assert_ne!(out.outcomes[0].param_sheet, out.outcomes[1].param_sheet);
        let lines: Vec<FitRequest> = [a, b].iter().map(|y| FitRequest::new(*y, FitModel::Linear)).collect();
        let e = p.fit_multi(&lines, Some(&[])).unwrap_err().to_string();
        assert!(e.contains("nonlinear"), "{e}");
        let e = p.fit_multi(&reqs, Some(&["nope".to_string()])).unwrap_err().to_string();
        assert!(e.contains("no parameter 'nope'"), "{e}");
    }
}
