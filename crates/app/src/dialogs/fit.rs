//! The Fit window (Analysis > Fit): fit a straight line, a polynomial, a built-in function, a
//! typed formula or an Origin `.FDF` function to one column.
//!
//! The window follows Origin's NLFit (`docs/spec/gui-look.md`, `docs/spec/fitting.md`
//! section 9): tabs Settings / Code / Parameters / Bounds, with the pages Function Selection, Data
//! Selection, Fitted Curves, Residual Plots, Find X/Y, Advanced and Output at the left of Settings, and a lower
//! panel (Fit Curve, Residual, Formula, Messages) that can be folded away. 1 Iteration and Fit
//! until converged work on the table of the Parameters tab and keep the window open; Fit runs
//! what is left and writes the results, Done writes them at the values of the table without
//! iterating, Cancel writes nothing. Writing is one undoable step; the results go where
//! `docs/adr/0006-fit-results.md` says, and if no graph shows the column yet a new graph with the
//! data and the fitted curve is made.

use super::fit_residuals::{Allowed, ResidualControls};
use crate::buttons::{PushButton as _, push};
use argos_core::analysis::RowRange;
use argos_core::fitting::Algorithm;
use argos_core::fitting::XErrSettings;
use argos_core::fitting::{
    BandChoice, FindOptions, FitModel, FitOutcome, FitRequest, FitRequestError, FitWeighting, FunctionInfo,
    MultiFitOutcome, ParamSetting, SurfaceColumns, builtin_functions, model_parameters, surface_columns,
    surface_functions,
};
use argos_core::{ColumnId, Designation, Document, Project, WindowId};
use argos_fit::xerr::XErrMethod;
use eframe::egui::{self, DragValue, RichText};
use std::path::PathBuf;

/// The model families of the window; also the entries of the Analysis menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FitKind {
    Linear,
    /// Analysis > Fitting > Linear Fit with X Error (needs an X-error column).
    LinearXError,
    Polynomial,
    BuiltIn,
    Formula,
    Fdf,
    /// Analysis > Fitting > Exponential Fit: NLFit limited to the exponential functions.
    Exponential,
    /// Sigmoidal Fit: NLFit limited to Boltzmann, Logistic, Hill and DoseResp.
    Sigmoidal,
    /// Single Peak Fit: NLFit limited to Gauss and Lorentz.
    SinglePeak,
    /// Analysis > Fitting > Nonlinear Surface Fit: NLFit on an X, a Y and a Z column, starting in
    /// the category Surface Fitting.
    Surface,
}

impl FitKind {
    /// What a quick fit offers: window title, category, functions (the first is the default).
    fn quick(self) -> Option<(&'static str, &'static str, &'static [&'static str])> {
        match self {
            FitKind::Exponential => {
                Some(("Fit Exponential", "Exponential", &["ExpDec1", "ExpDec2", "ExpDec3", "ExpGrow1"]))
            }
            FitKind::Sigmoidal => {
                Some(("Fit Sigmoidal", "Growth/Sigmoidal", &["Boltzmann", "Logistic", "Hill", "DoseResp"]))
            }
            FitKind::SinglePeak => Some(("Single Peak Fit", "Peak Functions", &["Gauss", "Lorentz"])),
            _ => None,
        }
    }

    /// Menu entries of the Analysis menu that open this window.
    pub const MENU: [(FitKind, &'static str); 4] = [
        (FitKind::Linear, "Fit Linear..."),
        (FitKind::LinearXError, "Fit Linear with X Error..."),
        (FitKind::Polynomial, "Fit Polynomial..."),
        (FitKind::BuiltIn, "Nonlinear Curve Fit..."),
    ];

    fn label(self) -> &'static str {
        match self {
            FitKind::Linear => "Straight line",
            FitKind::LinearXError => "Straight line with X error",
            FitKind::Polynomial => "Polynomial",
            FitKind::BuiltIn => "Built-in function",
            FitKind::Formula => "My own formula",
            FitKind::Fdf => "Origin .FDF file",
            FitKind::Exponential => "Exponential",
            FitKind::Sigmoidal => "Sigmoidal",
            FitKind::SinglePeak => "Single peak",
            FitKind::Surface => "Surface",
        }
    }

    /// The name used with `--show fit:NAME`.
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "linear" => FitKind::Linear,
            "linearx" | "xerror" => FitKind::LinearXError,
            "poly" | "polynomial" => FitKind::Polynomial,
            "nonlinear" | "builtin" => FitKind::BuiltIn,
            "formula" => FitKind::Formula,
            "fdf" => FitKind::Fdf,
            "exponential" | "exp" => FitKind::Exponential,
            "sigmoidal" => FitKind::Sigmoidal,
            "peak" | "singlepeak" => FitKind::SinglePeak,
            "surface" => FitKind::Surface,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RowMode {
    All,
    Rows,
    XRange,
}

/// One row of the parameter table.
#[derive(Debug, Clone, PartialEq)]
struct ParamRow {
    name: String,
    /// A starting value was typed (otherwise the function's own guess is used).
    set_initial: bool,
    initial: f64,
    fixed: bool,
    has_lower: bool,
    lower: f64,
    has_upper: bool,
    upper: f64,
    /// Global fit: one value for all datasets.
    shared: bool,
}

impl ParamRow {
    fn new(name: &str) -> Self {
        ParamRow {
            name: name.to_string(),
            set_initial: false,
            initial: 1.0,
            fixed: false,
            has_lower: false,
            lower: 0.0,
            has_upper: false,
            upper: 1.0,
            shared: false,
        }
    }

    fn setting(&self) -> Option<ParamSetting> {
        let s = ParamSetting {
            name: self.name.clone(),
            initial: (self.set_initial || self.fixed).then_some(self.initial),
            fixed: self.fixed,
            lower: self.has_lower.then_some(self.lower),
            upper: self.has_upper.then_some(self.upper),
        };
        (s.initial.is_some() || s.fixed || s.lower.is_some() || s.upper.is_some()).then_some(s)
    }
}

pub enum FitDialogOutcome {
    Open,
    Closed,
    /// The fit ran; the window closes. The graph is the one made for it, if any.
    Done(Box<FitOutcome>, Option<WindowId>),
    /// Several columns were fitted (independently or as a global fit); the graph is the one made
    /// for the first column, if any.
    DoneMulti(Box<MultiFitOutcome>, Option<WindowId>),
}

/// How several columns are fitted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MultiMode {
    /// One fit per column.
    Independent,
    /// One fit of all the columns joined together (Origin's "Concatenate Fit", T836).
    Concatenate,
    /// One fit of all columns together, with the parameters ticked "Shared" taking one value.
    Global,
}

/// One of the two groups of the Find X/Y page.
#[derive(Debug, Clone)]
pub(crate) struct FindGroup {
    x_from_y: bool,
    pub(crate) on: bool,
    pub(crate) x_columns: usize,
    limits: bool,
    /// The known values as typed.
    pub(crate) values: String,
}

impl FindGroup {
    pub(crate) fn new(x_from_y: bool) -> Self {
        FindGroup { x_from_y, on: false, x_columns: 1, limits: false, values: String::new() }
    }

    /// The options of this table; `has_limits` is false for a fit whose limits are not computed (a linear fit with X error).
    pub(crate) fn options(&self, has_limits: bool) -> Result<Option<FindOptions>, String> {
        if !self.on {
            return Ok(None);
        }
        let known = if self.x_from_y { "Y" } else { "X" };
        let values = self
            .values
            .split(|c: char| c.is_whitespace() || c == ';' || c == ',')
            .filter(|t| !t.is_empty())
            .map(|t| {
                t.parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite())
                    .ok_or_else(|| format!("Find X/Y: \"{t}\" in the {known} values is not a number."))
            })
            .collect::<Result<Vec<f64>, String>>()?;
        Ok(Some(FindOptions {
            values,
            x_columns: if self.x_from_y { self.x_columns } else { 1 },
            limits: self.limits && has_limits,
        }))
    }
}

/// The two tables of the Find X/Y page (Find X from Y and Find Y from X), as the fit dialog and the gadget
/// window show them. `line` is a straight line, which meets a Y once; `has_limits` is false where the limits are
/// not computed.
pub(crate) fn find_groups_ui(ui: &mut egui::Ui, groups: [&mut FindGroup; 2], line: bool, has_limits: bool) {
    for f in groups {
        let (what, known) = if f.x_from_y { ("Find X from Y", "Y") } else { ("Find Y from X", "X") };
        ui.checkbox(&mut f.on, RichText::new(what).strong());
        ui.add_enabled_ui(f.on, |ui| {
            ui.indent(what, |ui| {
                if f.x_from_y {
                    ui.add_enabled_ui(!line, |ui| {
                        ui.horizontal(|ui| {
                            let l = ui.label("Number of X Columns");
                            let max = argos_core::fitting::find_xy::MAX_X_COLUMNS;
                            ui.add(DragValue::new(&mut f.x_columns).range(1..=max).speed(0.05))
                                .labelled_by(l.id)
                                .on_hover_text(
                                    "For a curve that meets a Y value more than once, such as a peak: how many X \
                                     values are given, from the smallest on.",
                                );
                        });
                    });
                }
                let hover = if !f.x_from_y {
                    "From the confidence band of the fitted curve."
                } else if line {
                    "Not calculated (missing values) for a weighted fit or one with a fixed parameter. For a Y \
                     beyond the data Origin's published formula is the one of the X intercept (standard \
                     addition); its limits hold for Y = 0 only."
                } else {
                    "The X values between which the confidence band of the fitted curve holds the Y value."
                };
                let mut limits = f.limits && has_limits;
                if ui
                    .add_enabled(has_limits, egui::Checkbox::new(&mut limits, "Calculate 95% Confidence Interval"))
                    .on_hover_text(hover)
                    .on_disabled_hover_text("Not available for a linear fit with X error.")
                    .changed()
                {
                    f.limits = limits;
                }
                ui.horizontal(|ui| {
                    let l = ui.label(format!("{known} Values"));
                    ui.add(egui::TextEdit::singleline(&mut f.values).desired_width(260.0).hint_text("optional"))
                        .labelled_by(l.id)
                        .on_hover_text("Numbers separated by commas or spaces, for example 0.25, 0.5");
                });
            });
        });
        ui.add_space(4.0);
    }
}

pub struct FitDialog {
    /// The Find X/Y page: Find X from Y and Find Y from X.
    find_x: FindGroup,
    find_y: FindGroup,
    /// The Residual Plots page, and the residual quantities of the Advanced page.
    residuals: ResidualControls,
    book: WindowId,
    /// The numeric Y columns of the sheet: id and "B: Current" style label.
    choices: Vec<(ColumnId, String)>,
    y: ColumnId,
    /// Surface fit: the X and Y columns of `z = f(x, y)` (`y` above is the Z column).
    x_col: Option<ColumnId>,
    y2_col: Option<ColumnId>,
    /// Opened by Analysis > Fitting > Nonlinear Surface Fit: the category stays Surface Fitting
    /// (Origin greys the Category box there).
    surface_menu: bool,
    kind: FitKind,
    order: usize,
    functions: Vec<FunctionInfo>,
    function: String,
    formula: String,
    formula_params: String,
    fdf_path: Option<PathBuf>,
    fdf_text: Option<String>,
    params: Vec<ParamRow>,
    /// Why the parameter list could not be built, if it could not.
    model_problem: Option<String>,
    weighting: FitWeighting,
    has_error_column: bool,
    /// Scale Error with sqrt(Reduced Chi-Sqr) (Advanced > Fit Control).
    scale_errors: bool,
    /// Quantities > Fit Parameters > Covariance Matrix and Correlation Matrix (off, as in Origin).
    covariance_matrix: bool,
    correlation_matrix: bool,
    /// Every numeric column of the sheet, for the weight column of direct weighting.
    weight_choices: Vec<(ColumnId, String)>,
    weight_col: Option<ColumnId>,
    /// The X-error column of an orthogonal distance regression; `None` takes the sheet's own, whose label is
    /// `own_x_error`.
    x_error_col: Option<ColumnId>,
    own_x_error: Option<String>,
    /// Linear Fit with X Error: Origin's Computation Method and its options (T832). Not used by other fits.
    xerr: XErrSettings,
    /// The Y columns that can be fitted together with `y` (no fit results).
    dataset_choices: Vec<(ColumnId, String)>,
    /// Further columns fitted together with `y`.
    extra: Vec<ColumnId>,
    multi_mode: MultiMode,
    /// A quick fit: window title, category and the functions it offers.
    quick: Option<(&'static str, &'static str, &'static [&'static str])>,
    confidence: f64,
    bands: BandChoice,
    /// Confidence level of the bands, in percent.
    band_level: f64,
    max_iterations: usize,
    algorithm: Algorithm,
    /// Origin's "Auto Parameter Initialization" (on; T331).
    auto_init: bool,
    /// Robust fit with ROUT outlier removal (T535) and its Q in percent.
    rout: bool,
    rout_q: f64,
    /// Mask the outliers that ROUT leaves out in the Y column (T535); only with ROUT on.
    rout_mask: bool,
    /// The tolerance is 10^-digits (Origin's default 1e-9 is 9 digits).
    tolerance_digits: u32,
    row_mode: RowMode,
    rows_in_sheet: usize,
    from: usize,
    to: usize,
    x_from: f64,
    x_to: f64,
    problem: Option<String>,
    /// The tab along the top and the page of the Settings list that are shown.
    tab: FitTab,
    page: FitPage,
    /// Whether the lower panel is shown, and its tab.
    lower_open: bool,
    lower: LowerTab,
    /// Number of points of the fitted curve, and its X range ("Use Input Data Range" or custom).
    curve_points: usize,
    curve_custom: bool,
    curve_from: f64,
    curve_to: f64,
    /// Fitted Curves page: add the curve to the source graph, and rebuild its legend.
    plot_on_graph: bool,
    /// Mark the EC50 of a dose-response fit on the graph (T398; off by default, as Origin 2016 draws none).
    mark_ec50: bool,
    update_legend: bool,
    /// How the last trial fit (Fit until converged, 1 Iteration) went.
    message: Option<String>,
    /// Every message of the session, oldest first (the Messages tab).
    log: Vec<String>,
    /// The table and the data ([`Self::stamps`]) at the moment a trial converged; while both are
    /// still the same, the fit is converged and Done reports it as such.
    /// The table, the data stamps, the multi-dataset mode and the further columns of the converged fit (T836: a change
    /// of mode is not converged any more).
    converged_at: Option<(Vec<ParamRow>, Vec<Option<u64>>, MultiMode, Vec<ColumnId>)>,
    /// What the lower panel draws, with the request and data it was made for.
    preview: Option<(PreviewKey, Preview)>,
    /// What the fitted columns held when last read ([`Self::read_data`]).
    data: Option<DataRead>,
    /// Iterations made by the Fit and 1 Iteration buttons since the function was chosen.
    iterations: usize,
    /// The parameter table and iteration count before each Fit / 1 Iteration press, newest
    /// last, for Revert.
    history: Vec<(Vec<ParamRow>, usize)>,
    /// The damping (lambda) the last trial fit ended with and the fit it belongs to
    /// ([`Self::session_key`]). Like Origin's NLFit window, the next trial and the fit that is written go
    /// on with it; any change to what is fitted (the values of the points too) or to the table forgets it (T15,
    /// `docs/spec/fitting.md` section 3).
    damping: Option<(SessionKey, f64)>,
}

/// The requests of a fit without their output options, the shared parameters of a global fit and the
/// stamps of the fitted values.
type SessionKey = (Vec<FitRequest>, Option<Vec<String>>, Vec<Option<u64>>, bool);

/// What the preview of the lower panel was made from: the requests, every data stamp and whether the columns
/// are concatenated (T836).
type PreviewKey = (Vec<FitRequest>, Vec<Option<u64>>, bool);

/// [`Project::fit_data_stamp`] of each request, kept until the document or the requests change.
struct DataRead {
    revision: u64,
    requests: Vec<FitRequest>,
    stamps: Vec<Option<u64>>,
}

impl FitDialog {
    /// A Fit window for column `y` (or, when `None`, the first numeric Y column of the workbook's
    /// active sheet). `None` when there is nothing to fit.
    pub fn new(project: &Project, book: WindowId, y: Option<ColumnId>, kind: FitKind) -> Option<Self> {
        let b = project.workbook(book)?;
        let sheet = match y {
            Some(id) => b.sheets.iter().find(|s| s.column(id).is_some())?,
            None => b.sheets.get(b.active_sheet.min(b.sheets.len().checked_sub(1)?))?,
        };
        let choices: Vec<(ColumnId, String)> = sheet
            .columns
            .iter()
            .filter(|c| matches!(c.designation, Designation::Y | Designation::Z) && c.data.is_numeric())
            .map(|c| (c.id, format!("{}: {}", c.short_name, c.axis_title())))
            .collect();
        let y = if kind == FitKind::Surface {
            y.filter(|id| sheet.column(*id).is_some_and(|c| c.designation == Designation::Z))
        } else {
            y
        };
        let y = match y {
            Some(id) if choices.iter().any(|(c, _)| *c == id) => id,
            Some(_) => return None,
            None if kind == FitKind::Surface => sheet
                .columns
                .iter()
                .find(|c| c.designation == Designation::Z && c.data.is_numeric())
                .or_else(|| {
                    sheet
                        .columns
                        .iter()
                        .rev()
                        .find(|c| c.designation == Designation::Y && c.data.is_numeric() && !c.fit_result)
                })
                .map(|c| c.id)?,
            None => sheet
                .columns
                .iter()
                .find(|c| c.designation == Designation::Y && c.data.is_numeric() && !c.fit_result)
                .map(|c| c.id)
                .or_else(|| choices.first().map(|c| c.0))?,
        };
        let rows_in_sheet = sheet.row_count().max(1);
        let mut functions = builtin_functions();
        functions.extend(surface_functions());
        let quick = kind.quick();
        let wanted = if kind == FitKind::Surface { "Gauss2D" } else { quick.map_or("Gauss", |q| q.2[0]) };
        let kind = if quick.is_some() || kind == FitKind::Surface { FitKind::BuiltIn } else { kind };
        let function = functions.iter().find(|f| f.name == wanted).or(functions.first()).map(|f| f.name.clone())?;
        let weight_choices: Vec<(ColumnId, String)> = sheet
            .columns
            .iter()
            .filter(|c| c.data.is_numeric() && !c.fit_result)
            .map(|c| (c.id, format!("{}: {}", c.short_name, c.axis_title())))
            .collect();
        let weight_col = sheet
            .columns
            .iter()
            .find(|c| c.designation == Designation::YError && c.data.is_numeric())
            .map(|c| c.id)
            .or_else(|| {
                sheet
                    .columns
                    .iter()
                    .find(|c| c.designation == Designation::Y && c.data.is_numeric() && c.id != y)
                    .map(|c| c.id)
            });
        let dataset_choices: Vec<(ColumnId, String)> = sheet
            .columns
            .iter()
            .filter(|c| c.designation == Designation::Y && c.data.is_numeric() && !c.fit_result)
            .map(|c| (c.id, format!("{}: {}", c.short_name, c.axis_title())))
            .collect();
        let mut d = FitDialog {
            find_x: FindGroup::new(true),
            find_y: FindGroup::new(false),
            residuals: ResidualControls::default(),
            book,
            choices,
            y,
            x_col: None,
            y2_col: None,
            surface_menu: kind == FitKind::Surface,
            kind,
            order: 2,
            functions,
            function,
            formula: "y0 + A*exp(-x/t)".to_string(),
            formula_params: "y0, A, t".to_string(),
            fdf_path: None,
            fdf_text: None,
            params: Vec::new(),
            model_problem: None,
            weighting: FitWeighting::None,
            has_error_column: false,
            scale_errors: true,
            covariance_matrix: false,
            correlation_matrix: false,
            weight_choices,
            weight_col,
            x_error_col: None,
            xerr: XErrSettings::default(),
            own_x_error: None,
            dataset_choices,
            extra: Vec::new(),
            multi_mode: MultiMode::Independent,
            quick,
            confidence: 95.0,
            bands: BandChoice::None,
            band_level: 95.0,
            max_iterations: 400,
            algorithm: Algorithm::LevenbergMarquardt,
            auto_init: true,
            rout: false,
            rout_q: 1.0,
            rout_mask: false,
            tolerance_digits: 9,
            row_mode: RowMode::All,
            rows_in_sheet,
            from: 1,
            to: rows_in_sheet,
            x_from: 0.0,
            x_to: 1.0,
            problem: None,
            tab: FitTab::Settings,
            page: FitPage::FunctionSelection,
            lower_open: true,
            lower: LowerTab::FitCurve,
            curve_points: 1000,
            curve_custom: false,
            curve_from: 0.0,
            curve_to: 1.0,
            plot_on_graph: true,
            mark_ec50: false,
            update_legend: false,
            message: None,
            log: Vec::new(),
            converged_at: None,
            preview: None,
            data: None,

            iterations: 0,
            history: Vec::new(),
            damping: None,
        };
        d.column_changed(project);
        d.refresh_params();
        d.sync_surface_columns(project, true);
        Some(d)
    }

    /// Updates what depends on the chosen column: the X range and whether it has error bars.
    fn column_changed(&mut self, project: &Project) {
        let Some((_, sheet, _)) = project.locate(self.y) else {
            return;
        };
        let index = sheet.column_index(self.y).expect("located");
        self.has_error_column = sheet.y_error_for(index).is_some();
        self.own_x_error = argos_core::fitting::own_x_error(sheet, index)
            .map(|c| format!("{}: {} (the sheet's X error)", c.short_name, c.axis_title()));
        if !self.has_error_column && self.weighting == FitWeighting::Instrumental {
            self.weighting = FitWeighting::None;
        }
        self.sync_surface_columns(project, true);
        let x = sheet.x_for(index).and_then(|c| c.numeric());
        let (lo, hi) = match x {
            Some(v) => v
                .iter()
                .filter(|v| v.is_finite())
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(*v), b.max(*v))),
            None => (1.0, sheet.row_count() as f64),
        };
        if lo <= hi {
            (self.x_from, self.x_to) = (lo, hi);
            if !self.curve_custom {
                (self.curve_from, self.curve_to) = (lo, hi);
            }
        }
    }

    /// Whether the chosen function is a surface function `z = f(x, y)` (category Surface Fitting).
    fn surface(&self) -> bool {
        self.kind == FitKind::BuiltIn
            && self.functions.iter().any(|f| f.name == self.function && f.category == SURFACE_CATEGORY)
    }

    /// For a surface function, takes the X and Y columns of the Z column from the sheet's
    /// designations (the X column to its left and the nearest Y column before it) when they are
    /// not chosen yet or the Z column changed; falls back to the first other numeric columns.
    fn sync_surface_columns(&mut self, project: &Project, force: bool) {
        if !self.surface() || (!force && self.x_col.is_some() && self.y2_col.is_some()) {
            return;
        }
        if let Some((x, y)) = surface_columns(project, self.y) {
            (self.x_col, self.y2_col) = (Some(x), Some(y));
            return;
        }
        let others: Vec<ColumnId> = self.weight_choices.iter().map(|c| c.0).filter(|c| *c != self.y).collect();
        self.x_col = self.x_col.filter(|c| *c != self.y).or(others.first().copied());
        self.y2_col = self
            .y2_col
            .filter(|c| *c != self.y && Some(*c) != self.x_col)
            .or(others.iter().copied().find(|c| Some(*c) != self.x_col));
    }

    fn model(&self) -> Option<FitModel> {
        Some(match self.kind {
            FitKind::Linear => FitModel::Linear,
            FitKind::LinearXError => FitModel::LinearXError,
            FitKind::Polynomial => FitModel::Polynomial { order: self.order },
            FitKind::BuiltIn | FitKind::Exponential | FitKind::Sigmoidal | FitKind::SinglePeak | FitKind::Surface => {
                FitModel::BuiltIn(self.function.clone())
            }
            FitKind::Formula => FitModel::Formula {
                formula: self.formula.clone(),
                params: self
                    .formula_params
                    .split([',', ' ', ';'])
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(String::from)
                    .collect(),
            },
            FitKind::Fdf => FitModel::Fdf(self.fdf_text.clone()?),
        })
    }

    /// Rebuilds the parameter table for the current model, keeping what was typed for names
    /// that stay.
    fn refresh_params(&mut self) {
        let names = match self.model() {
            None => {
                self.model_problem = Some("Choose an .FDF file.".to_string());
                Vec::new()
            }
            Some(m) => match model_parameters(&m) {
                Ok(n) => {
                    self.model_problem = None;
                    n
                }
                Err(e) => {
                    self.model_problem = Some(e.to_string());
                    Vec::new()
                }
            },
        };
        let old = std::mem::take(&mut self.params);
        self.params = names
            .iter()
            .map(|n| old.iter().find(|p| &p.name == n).cloned().unwrap_or_else(|| ParamRow::new(n)))
            .collect();
    }

    /// Whether the model is fitted by iterating (everything but a line and a polynomial).
    fn iterative(&self) -> bool {
        !matches!(self.kind, FitKind::Linear | FitKind::LinearXError | FitKind::Polynomial)
    }

    /// Runs the fit on a copy of the project, from the values now in the Parameters table, for
    /// at most `max_iterations` iterations (the dialog's own limit when `None`), and puts the
    /// resulting values back into the table. Revert goes back to the table as it was.
    fn say(&mut self, text: String) {
        self.log.push(text.clone());
        self.message = Some(text);
    }

    fn trial(&mut self, project: &Project, max_iterations: Option<usize>) {
        let Some(mut request) = self.request() else { return };
        let one = max_iterations.is_some();
        if let Some(n) = max_iterations {
            request.max_iterations = n;
        }
        request.damping = self.carried_damping();
        self.problem = None;
        self.message = None;
        let mut copy = project.clone();
        let result = match self.requests() {
            Some((mut requests, _)) if self.concatenated() => {
                for r in &mut requests {
                    if let Some(n) = max_iterations {
                        r.max_iterations = n;
                    }
                }
                requests[0].damping = request.damping;
                copy.fit_concatenated(&requests).map(|o| {
                    let signs = o.report.warnings.clone();
                    (o.report, o.message, signs)
                })
            }
            Some((mut requests, shared)) if self.multi() => {
                for r in &mut requests {
                    if let Some(n) = max_iterations {
                        r.max_iterations = n;
                    }
                }
                // Only the first dataset's values go back into the table (and a global fit takes its
                // settings from the first request), so the damping is its own.
                requests[0].damping = request.damping;
                copy.fit_multi(&requests, shared.as_deref()).map(|m| {
                    let mut signs: Vec<String> = Vec::new();
                    for w in m.outcomes.iter().flat_map(|o| &o.report.warnings) {
                        // This one only names the data sets.
                        if !w.starts_with("global fit of") && !signs.contains(w) {
                            signs.push(w.clone());
                        }
                    }
                    (m.outcomes[0].report.clone(), m.message, signs)
                })
            }
            _ => copy.fit(&request).map(|o| {
                let signs = o.report.warnings.clone();
                (o.report, o.message, signs)
            }),
        };
        let (report, message, signs) = match result {
            Ok(o) => o,
            Err(e) => {
                self.problem = Some(e.to_string());
                return;
            }
        };
        let report = &report;
        let converged = report.status == argos_core::fitting::FitStatus::Converged;
        // No report is written here, so the message is the only place for the warnings. That the fit has not converged
        // it says anyway.
        let signs: Vec<String> =
            signs.into_iter().filter(|w| converged || !w.starts_with("the fit stopped before converging")).collect();
        let warning = if signs.is_empty() { String::new() } else { format!(" Warning: {}.", signs.join("; ")) };
        if !self.iterative() {
            self.say(message + &warning);
            return;
        }
        self.history.push((self.params.clone(), self.iterations));
        for q in &report.params {
            if let Some(row) = self.params.iter_mut().find(|r| r.name == q.name)
                && !row.fixed
                && q.value.is_finite()
            {
                row.set_initial = true;
                row.initial = q.value;
            }
        }
        let made = report.stats.iterations.unwrap_or(0);
        self.iterations += made;
        let chi = argos_core::format::format_general(report.stats.reduced_chi_sqr, 6);
        let text = match (converged, one) {
            (true, _) => format!(
                "The fit converged: {} iteration(s) in all, reduced chi-square {chi}. The Parameters page shows the values.",
                self.iterations
            ),
            (false, true) => format!(
                "Iteration {}: reduced chi-square {chi}; not converged yet. Press 1 Iteration or Fit until converged to go on.",
                self.iterations
            ),
            (false, false) => format!(
                "The fit did not converge: it stopped after {made} iteration(s), the limit set on the Advanced page; reduced chi-square {chi}. Fit until converged goes on from these values."
            ),
        };
        self.say(text + &warning);
        self.converged_at =
            converged.then(|| (self.params.clone(), self.stamps(), self.multi_mode, self.extra.clone()));
        // The key is taken after the values went back into the table.
        self.damping = report.damping.and_then(|l| Some((self.session_key()?, l)));
    }

    /// What the damping of a trial fit belongs to: everything that decides the iterations. The output
    /// options and the stopping limits do not (in an Origin script session the tolerance can be changed
    /// without restarting the damping).
    fn session_key(&self) -> Option<SessionKey> {
        let (mut requests, shared) = self.requests()?;
        for r in &mut requests {
            let d = FitRequest::new(r.y, r.model.clone());
            (r.confidence_level, r.curve_points, r.curve_range) = (d.confidence_level, d.curve_points, d.curve_range);
            (r.add_to_graphs, r.update_legend) = (d.add_to_graphs, d.update_legend);
            (r.bands, r.band_level, r.plot_bands) = (d.bands, d.band_level, d.plot_bands);
            (r.max_iterations, r.tolerance, r.scale_errors) = (d.max_iterations, d.tolerance, d.scale_errors);
            (r.covariance_matrix, r.correlation_matrix) = (d.covariance_matrix, d.correlation_matrix);
        }
        Some((requests, shared, self.stamps(), self.concatenated()))
    }

    /// Reads the fitted values again when the document or the requests changed. The window is not
    /// modal: cells can be edited or masked while it is open, without the requests changing.
    fn read_data(&mut self, doc: &Document) {
        let Some((requests, _)) = self.requests() else {
            self.data = None;
            return;
        };
        let revision = doc.revision();
        if self.data.as_ref().is_none_or(|d| d.revision != revision || d.requests != requests) {
            let stamps = requests.iter().map(|r| doc.project().fit_data_stamp(r)).collect();
            self.data = Some(DataRead { revision, requests, stamps });
        }
    }

    fn stamps(&self) -> Vec<Option<u64>> {
        self.data.as_ref().map(|d| d.stamps.clone()).unwrap_or_default()
    }

    fn carried_damping(&self) -> Option<f64> {
        let (key, lambda) = self.damping.as_ref()?;
        (self.session_key().as_ref() == Some(key)).then_some(*lambda)
    }

    /// Forgets the damping as soon as the fit differs from the one it came from, so that a change that is
    /// taken back (a box ticked and unticked) restarts it too, as in Origin.
    fn check_damping(&mut self) {
        if self.damping.is_some() && self.carried_damping().is_none() {
            self.damping = None;
        }
    }

    fn converged(&self) -> bool {
        self.converged_at.as_ref().is_some_and(|(rows, stamps, mode, extra)| {
            *rows == self.params && *stamps == self.stamps() && *mode == self.multi_mode && *extra == self.extra
        })
    }

    /// Ticks Mark EC50 on the Graph (for tests).
    #[cfg(test)]
    pub(crate) fn mark_ec50_for_test(&mut self, on: bool) {
        self.mark_ec50 = on;
    }

    /// Test hooks: the built-in function in use, the table, the status line.
    #[cfg(test)]
    pub(crate) fn choose_for_test(&mut self, name: &str) {
        self.function = name.to_string();
        self.refresh_params();
    }

    #[cfg(test)]
    pub(crate) fn rows_for_test(&self) -> Vec<(String, bool, f64)> {
        self.params.iter().map(|p| (p.name.clone(), p.set_initial, p.initial)).collect()
    }

    /// Test hook: starting values typed into the table, in its order.
    #[cfg(test)]
    pub(crate) fn set_initial_for_test(&mut self, values: &[f64]) {
        for (row, v) in self.params.iter_mut().zip(values) {
            row.set_initial = true;
            row.initial = *v;
        }
    }

    /// Test hook: ticks or unticks Fixed of the first parameter.
    #[cfg(test)]
    pub(crate) fn toggle_fixed_for_test(&mut self) {
        self.params[0].fixed = !self.params[0].fixed;
    }

    #[cfg(test)]
    pub(crate) fn weight_column_for_test(&mut self, id: ColumnId) {
        self.weight_col = Some(id);
    }

    #[cfg(test)]
    pub(crate) fn request_for_test(&self) -> Option<FitRequest> {
        self.request()
    }

    /// Test hook: fit these columns together with the chosen one, as a global fit sharing the
    /// named parameters (`None`: independent fits).
    #[cfg(test)]
    pub(crate) fn also_fit_for_test(&mut self, columns: &[ColumnId], shared: Option<&[&str]>) {
        self.extra = columns.to_vec();
        match shared {
            Some(names) => {
                self.multi_mode = MultiMode::Global;
                for p in &mut self.params {
                    p.shared = names.contains(&p.name.as_str());
                }
            }
            None => self.multi_mode = MultiMode::Independent,
        }
    }

    /// The Data Selection page, where the Multiple datasets radios are (for the pictures, `--show fit-concat`).
    pub fn open_data_page(&mut self) {
        (self.tab, self.page) = (FitTab::Settings, FitPage::DataSelection);
    }

    /// Sets Concatenate Fit with these further columns (T836); also how `--show fit-concat` opens the window.
    pub(crate) fn join_columns(&mut self, columns: &[ColumnId]) {
        self.extra = columns.to_vec();
        self.multi_mode = MultiMode::Concatenate;
    }

    /// Test hook: fit these columns joined together with the chosen one (Concatenate Fit, T836).
    #[cfg(test)]
    pub(crate) fn also_concatenate_for_test(&mut self, columns: &[ColumnId]) {
        self.join_columns(columns);
    }

    #[cfg(test)]
    pub(crate) fn function_for_test(&self) -> (String, Vec<String>, bool) {
        let only = self.quick.map(|q| q.2);
        let offered = self
            .functions
            .iter()
            .filter(|f| f.category == self.category() && only.is_none_or(|o| o.contains(&f.name.as_str())))
            .map(|f| f.name.clone())
            .collect();
        (self.function.clone(), offered, self.quick.is_some())
    }

    #[cfg(test)]
    #[cfg(test)]
    pub(crate) fn problem_for_test(&self) -> Option<String> {
        self.problem.clone()
    }

    #[cfg(test)]
    pub(crate) fn message_for_test(&self) -> String {
        self.message.clone().unwrap_or_default()
    }

    /// Puts the Parameters table back as it was before the last Fit or 1 Iteration.
    fn revert(&mut self) {
        if let Some((rows, iterations)) = self.history.pop() {
            self.damping = None;
            self.params = rows;
            self.iterations = iterations;
            self.problem = None;
            self.say("The parameter values are back to what they were before the last iteration.".into());
        }
    }

    fn request(&self) -> Option<FitRequest> {
        let mut r = FitRequest::new(self.y, self.model()?);
        let closed_form = matches!(self.kind, FitKind::Linear | FitKind::LinearXError | FitKind::Polynomial);
        r.params = self
            .params
            .iter()
            // A straight line or polynomial has only fixed values; start values and bounds typed
            // for another model with the same parameter names do not apply.
            .filter(|p| (!closed_form || p.fixed) && self.kind != FitKind::LinearXError)
            .map(|p| {
                if closed_form {
                    ParamRow { set_initial: false, has_lower: false, has_upper: false, ..p.clone() }
                } else {
                    p.clone()
                }
            })
            .filter_map(|p| p.setting())
            .collect();
        r.weighting = self.weighting;
        if self.weighting == FitWeighting::Direct {
            r.y_error = self.weight_col;
        }
        // Linear Fit with X Error: its computation method (T832). Deming's method takes no weights.
        if self.kind == FitKind::LinearXError {
            r.xerr = XErrSettings {
                correlation: if self.xerr.method == XErrMethod::York { self.xerr.correlation } else { 0.0 },
                ..self.xerr
            };
            if self.deming() {
                r.weighting = FitWeighting::None;
                r.y_error = None;
            }
        }
        // The X-error fit has no such switch (the box is hidden), so a state left from another fit must not reach it.
        r.scale_errors = self.scale_errors || self.kind == FitKind::LinearXError;
        r.covariance_matrix = self.covariance_matrix;
        r.correlation_matrix = self.correlation_matrix;
        r.confidence_level = self.confidence / 100.0;
        r.bands = self.bands;
        r.band_level = self.band_level / 100.0;
        r.max_iterations = self.max_iterations;
        r.algorithm = if closed_form { Algorithm::LevenbergMarquardt } else { self.algorithm };
        if self.odr() {
            r.x_error = self.x_error_col;
        }
        r.auto_init = self.auto_init;
        r.rout = self.rout.then_some(self.rout_q / 100.0);
        r.mask_outliers = self.can_mask_outliers() && self.rout_mask;
        r.curve_points = self.curve_points;
        r.curve_range = self.curve_custom.then_some((self.curve_from, self.curve_to));
        r.add_to_graphs = self.plot_on_graph;
        r.update_legend = self.update_legend;
        r.tolerance = 10f64.powi(-(self.tolerance_digits as i32));
        if self.surface() {
            r.surface = Some(SurfaceColumns { x: self.x_col, y: self.y2_col });
            r.bands = BandChoice::None;
            r.add_to_graphs = false;
        }
        r.rows = match self.row_mode {
            RowMode::All => RowRange::All,
            RowMode::Rows => RowRange::Rows(self.from, self.to),
            RowMode::XRange => RowRange::XBetween(self.x_from, self.x_to),
        };
        Some(r)
    }

    /// Opens the page Residual Plots.
    pub fn open_residual_plots(&mut self) {
        (self.tab, self.page) = (FitTab::Settings, FitPage::ResidualPlots);
    }

    /// The Advanced page of Linear Fit with X Error with the computation method `name` (york, fv or deming) chosen,
    /// for the pictures of the window (`--show fit-xerr:deming`). Other names keep York.
    pub fn open_xerr_method_page(&mut self, name: &str) {
        (self.tab, self.page) = (FitTab::Settings, FitPage::Advanced);
        self.xerr.method = match name.to_ascii_lowercase().as_str() {
            "fv" => XErrMethod::Fv,
            "deming" => XErrMethod::Deming,
            _ => XErrMethod::York,
        };
    }

    /// Which residual results the chosen model can have.
    fn residuals_allowed(&self) -> Allowed {
        if self.surface() {
            Allowed::Nothing
        } else if self.kind == FitKind::LinearXError || self.odr() {
            // A joined fit of these has no lack-of-fit test (its X errors differ per column) and no residual plots.
            if self.concatenated() { Allowed::SummaryOnly { lack_of_fit: false } } else { Allowed::RegularOnly }
        } else if self.concatenated() {
            Allowed::SummaryOnly { lack_of_fit: true }
        } else if self.global() {
            Allowed::NoLackOfFit
        } else {
            Allowed::Everything
        }
    }

    /// Puts what the Find X/Y page and the residual controls ask for into the requests that are written.
    fn add_find(&self, requests: &mut [FitRequest]) -> Result<(), String> {
        if self.surface() {
            return Ok(());
        }
        let has_limits = self.kind != FitKind::LinearXError;
        let (find_x, find_y) = (self.find_x.options(has_limits)?, self.find_y.options(has_limits)?);
        for r in requests {
            (r.find_x, r.find_y) = (find_x.clone(), find_y.clone());
            r.residuals = self.residuals.options(self.residuals_allowed());
        }
        Ok(())
    }

    /// Whether the fit counts errors of X as well (orthogonal distance regression).
    fn odr(&self) -> bool {
        self.iterative() && self.algorithm == Algorithm::OrthogonalDistance
    }

    /// Linear Fit with X Error by Deming's method, which takes no weights (T832).
    fn deming(&self) -> bool {
        self.kind == FitKind::LinearXError && self.xerr.method == XErrMethod::Deming
    }

    /// Whether the window fits several columns at once.
    fn multi(&self) -> bool {
        !self.surface() && !self.extra.is_empty() && self.iterative_or_global()
    }

    fn iterative_or_global(&self) -> bool {
        self.multi_mode != MultiMode::Global || self.iterative()
    }

    /// Whether the columns are joined into one data set (T836). It is allowed for every model.
    fn concatenated(&self) -> bool {
        !self.surface() && !self.extra.is_empty() && self.multi_mode == MultiMode::Concatenate
    }

    /// Whether a global fit was asked for (and the function allows it).
    fn global(&self) -> bool {
        self.multi() && self.multi_mode == MultiMode::Global
    }

    /// Whether the fit runs ROUT and so has outliers to mask (T535): a global or surface fit takes no notice of ROUT
    /// and a concatenated fit refuses it.
    fn can_mask_outliers(&self) -> bool {
        self.rout && !self.global() && !self.surface() && !self.concatenated()
    }

    /// One request per fitted column (the chosen column first) and, for a global fit, the names
    /// of the shared parameters.
    fn requests(&self) -> Option<(Vec<FitRequest>, Option<Vec<String>>)> {
        let base = self.request()?;
        let mut out = vec![base.clone()];
        if self.concatenated() {
            // One data set: no shared parameters, and the chosen column is not fitted twice.
            for id in self.extra.iter().filter(|id| **id != base.y) {
                out.push(FitRequest { y: *id, ..base.clone() });
            }
            return Some((out, None));
        }
        if self.multi() {
            for id in &self.extra {
                let mut r = base.clone();
                r.y = *id;
                out.push(r);
            }
        }
        let shared =
            self.global().then(|| self.params.iter().filter(|p| p.shared).map(|p| p.name.clone()).collect::<Vec<_>>());
        Some((out, shared))
    }

    /// The categories of the Category drop-down: the two closed-form fits, Origin's function
    /// categories, then the two ways to bring in a function of one's own.
    fn categories(&self) -> Vec<String> {
        let mut out = vec![CAT_LINEAR.to_string(), CAT_LINEAR_X.to_string(), CAT_POLY.to_string()];
        for f in &self.functions {
            if !out.contains(&f.category) {
                out.push(f.category.clone());
            }
        }
        out.push(CAT_FORMULA.to_string());
        out.push(CAT_FDF.to_string());
        out
    }

    /// The category the current model belongs to.
    fn category(&self) -> String {
        match self.kind {
            FitKind::Linear => CAT_LINEAR.to_string(),
            FitKind::LinearXError => CAT_LINEAR_X.to_string(),
            FitKind::Polynomial => CAT_POLY.to_string(),
            FitKind::Formula => CAT_FORMULA.to_string(),
            FitKind::Fdf => CAT_FDF.to_string(),
            FitKind::BuiltIn | FitKind::Exponential | FitKind::Sigmoidal | FitKind::SinglePeak | FitKind::Surface => {
                self.functions.iter().find(|f| f.name == self.function).map(|f| f.category.clone()).unwrap_or_default()
            }
        }
    }

    /// Chooses a category; a built-in category starts on its first function.
    fn set_category(&mut self, category: &str) {
        match category {
            CAT_LINEAR => self.kind = FitKind::Linear,
            CAT_LINEAR_X => self.kind = FitKind::LinearXError,
            CAT_POLY => self.kind = FitKind::Polynomial,
            CAT_FORMULA => self.kind = FitKind::Formula,
            CAT_FDF => self.kind = FitKind::Fdf,
            _ => {
                if let Some(f) = self.functions.iter().find(|f| f.category == category) {
                    self.kind = FitKind::BuiltIn;
                    self.function = f.name.clone();
                }
            }
        }
    }

    /// The name of the function in the Function drop-down and in the title.
    fn function_label(&self) -> String {
        match self.kind {
            FitKind::BuiltIn => self.function.clone(),
            FitKind::Fdf => self
                .fdf_path
                .as_ref()
                .and_then(|p| p.file_stem())
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "(no file)".to_string()),
            k => k.label().to_string(),
        }
    }

    /// The formula as text: what the Description and the Code page show.
    fn formula_text(&self) -> String {
        match self.kind {
            FitKind::Linear => "y = Intercept + Slope*x".to_string(),
            FitKind::LinearXError => "y = Intercept + Slope*x  (errors in x and y)".to_string(),
            FitKind::Polynomial => "y = Intercept + B1*x + B2*x^2 + ...".to_string(),
            FitKind::BuiltIn | FitKind::Exponential | FitKind::Sigmoidal | FitKind::SinglePeak | FitKind::Surface => {
                match self.functions.iter().find(|f| f.name == self.function) {
                    Some(f) => {
                        let lhs = if f.category == SURFACE_CATEGORY { "z" } else { "y" };
                        f.formula.as_deref().map_or_else(
                            || argos_fit::library::equation(&f.name).unwrap_or_else(|| "(computed in code)".into()),
                            |s| format!("{lhs} = {s}"),
                        )
                    }
                    None => String::new(),
                }
            }
            FitKind::Formula => format!("y = {}", self.formula),
            FitKind::Fdf => self.fdf_text.as_deref().map(|_| "(from the .FDF file)".to_string()).unwrap_or_default(),
        }
    }

    /// The top row: Category and Function drop-downs, and the formula. True when the model
    /// changed.
    fn top_ui(&mut self, ui: &mut egui::Ui) -> bool {
        let mut changed = false;
        ui.horizontal(|ui| {
            ui.label("Category");
            let current = self.category();
            let locked = self.quick.is_some() || self.surface_menu;
            ui.add_enabled_ui(!locked, |ui| {
                egui::ComboBox::from_id_salt("fit_category")
                    .selected_text(&current)
                    .width(190.0)
                    .height(420.0)
                    .show_ui(ui, |ui| {
                        for c in self.categories() {
                            if ui.selectable_label(c == current, &c).clicked() && c != current {
                                self.set_category(&c);
                                changed = true;
                            }
                        }
                    });
            });
            ui.add_space(12.0);
            ui.label("Function");
            let label = self.function_label();
            match self.kind {
                FitKind::BuiltIn => {
                    let category = self.category();
                    egui::ComboBox::from_id_salt("fit_function")
                        .selected_text(&label)
                        .width(190.0)
                        .height(420.0)
                        .show_ui(ui, |ui| {
                            let only = self.quick.map(|q| q.2);
                            for f in self
                                .functions
                                .iter()
                                .filter(|f| f.category == category && only.is_none_or(|o| o.contains(&f.name.as_str())))
                            {
                                if ui.selectable_label(f.name == self.function, &f.name).clicked() {
                                    self.function = f.name.clone();
                                    changed = true;
                                }
                            }
                        });
                }
                _ => {
                    // The only function of its category: shown, not chosen.
                    ui.add_enabled_ui(false, |ui| {
                        egui::ComboBox::from_id_salt("fit_function_fixed")
                            .selected_text(&label)
                            .width(190.0)
                            .show_ui(ui, |_| {});
                    });
                }
            }
        });
        changed
    }

    /// Function Selection: what belongs to the chosen function (order, file) and its description.
    fn function_selection_ui(&mut self, ui: &mut egui::Ui) -> bool {
        let mut changed = self.top_ui(ui);
        match self.kind {
            FitKind::Polynomial => {
                ui.horizontal(|ui| {
                    ui.label("Order");
                    changed |= ui.add(DragValue::new(&mut self.order).range(1..=9)).changed();
                });
            }
            FitKind::Fdf => {
                ui.horizontal(|ui| {
                    ui.label("File Name(.FDF)");
                    if ui.push_button("Choose file...").clicked()
                        && let Some(path) = crate::file_dialog::FileDialog::new()
                            .add_filter("Origin fit function", &["fdf", "FDF"])
                            .pick_file()
                    {
                        // Origin writes these files in the Windows code page or as UTF-16; the
                        // shared reader handles both, as in `argos fit --fdf`.
                        match argos_io::read_text_file(&path) {
                            Ok(text) => {
                                self.fdf_text = Some(text);
                                self.fdf_path = Some(path);
                                self.problem = None;
                            }
                            Err(e) => self.problem = Some(e.to_string()),
                        }
                        changed = true;
                    }
                    match &self.fdf_path {
                        Some(p) => {
                            ui.label(p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
                        }
                        None => ui.weak("no file chosen"),
                    };
                });
            }
            FitKind::Formula => {
                ui.weak("Write the formula on the Code page.");
            }
            _ => {}
        }
        if self.iterative() {
            ui.horizontal(|ui| {
                ui.label("Iteration Algorithm");
                egui::ComboBox::from_id_salt("fit_algorithm").selected_text(self.algorithm.label()).show_ui(ui, |ui| {
                    for a in Algorithm::ALL {
                        // A surface has no X errors here.
                        let possible = a != Algorithm::OrthogonalDistance || !self.surface();
                        if ui
                            .add_enabled_ui(possible, |ui| ui.selectable_value(&mut self.algorithm, a, a.label()))
                            .inner
                            .changed()
                        {
                            changed = true;
                            // The error columns of the sheet are the weights of X and Y, as in Origin.
                            if self.odr() && self.has_error_column && self.weighting == FitWeighting::None {
                                self.weighting = FitWeighting::Instrumental;
                            }
                        }
                    }
                });
            });
            if self.odr() {
                ui.weak("Errors in X and in Y: choose the error columns on the Data Selection page.");
            }
        }
        ui.horizontal_top(|ui| {
            ui.label("Description");
            ui.add(egui::Label::new(RichText::new(self.formula_text()).monospace().small()).wrap());
        });
        changed
    }

    /// Code: the formula. A formula of one's own is typed here; for the others it is read-only.
    fn code_ui(&mut self, ui: &mut egui::Ui) -> bool {
        let mut changed = false;
        if self.kind == FitKind::Formula {
            ui.horizontal(|ui| {
                ui.label("y =");
                changed |= ui
                    .add(
                        egui::TextEdit::singleline(&mut self.formula)
                            .font(egui::TextStyle::Monospace)
                            .desired_width(380.0),
                    )
                    .changed();
            });
            ui.horizontal(|ui| {
                ui.label("Parameters");
                changed |= ui
                    .add(
                        egui::TextEdit::singleline(&mut self.formula_params).desired_width(250.0).hint_text("y0, A, t"),
                    )
                    .changed();
            });
            ui.weak("The variable is x. Functions: exp, ln, log (base 10), sqrt, sin, cos, erf, ... and ^ for powers.");
        } else {
            ui.add(egui::Label::new(RichText::new(self.formula_text()).monospace()).wrap());
            ui.weak("Choose the category \"User Defined\" to type a formula of your own.");
        }
        changed
    }

    fn data_selection_ui(&mut self, ui: &mut egui::Ui) -> bool {
        let mut column_changed = false;
        // Deming's method takes no weights (T832): the weights are not offered for it.
        let weights_allowed = !self.deming();
        ui.add_enabled_ui(weights_allowed, |ui| {
            ui.horizontal(|ui| {
                ui.label("Weights");
                ui.radio_value(&mut self.weighting, FitWeighting::None, "None");
                ui.add_enabled_ui(self.has_error_column, |ui| {
                    ui.radio_value(&mut self.weighting, FitWeighting::Instrumental, "Error bars (1/err²)")
                        .on_disabled_hover_text("The column has no Y-error column next to it.");
                });
                ui.radio_value(&mut self.weighting, FitWeighting::Statistical, STATISTICAL_LABEL);
                ui.add_enabled_ui(!self.weight_choices.is_empty(), |ui| {
                    ui.radio_value(&mut self.weighting, FitWeighting::Direct, "Direct").on_hover_text(
                        "The weights are the values of a column, used as given (1/err\u{b2} for errors err).",
                    );
                });
            });
        });
        if self.weighting == FitWeighting::Direct && weights_allowed {
            ui.horizontal(|ui| {
                ui.label("Weight column");
                let label = self
                    .weight_col
                    .and_then(|w| self.weight_choices.iter().find(|(c, _)| *c == w))
                    .map(|(_, l)| l.clone())
                    .unwrap_or_else(|| "(choose)".to_string());
                egui::ComboBox::from_id_salt("fit_weight_column").selected_text(label).width(300.0).show_ui(ui, |ui| {
                    for (id, l) in &self.weight_choices {
                        ui.selectable_value(&mut self.weight_col, Some(*id), l);
                    }
                });
            });
        }
        if self.odr() {
            ui.horizontal(|ui| {
                ui.label("X errors");
                let own = self.own_x_error.clone().unwrap_or_else(|| "(none: 1 for every point)".to_string());
                let label = self
                    .x_error_col
                    .and_then(|w| self.weight_choices.iter().find(|(c, _)| *c == w))
                    .map_or(own.clone(), |(_, l)| l.clone());
                egui::ComboBox::from_id_salt("fit_x_error").selected_text(label).width(300.0).show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.x_error_col, None, own);
                    for (id, l) in &self.weight_choices {
                        ui.selectable_value(&mut self.x_error_col, Some(*id), l);
                    }
                });
            });
        }
        ui.add_space(4.0);
        ui.strong("Input Data");
        if self.surface() {
            let combo = |ui: &mut egui::Ui,
                         label: &str,
                         salt: &str,
                         value: &mut Option<ColumnId>,
                         list: &[(ColumnId, String)]| {
                ui.horizontal(|ui| {
                    ui.label(label);
                    let text = value
                        .and_then(|v| list.iter().find(|(c, _)| *c == v))
                        .map(|(_, l)| l.clone())
                        .unwrap_or_else(|| "(choose)".to_string());
                    egui::ComboBox::from_id_salt(salt).selected_text(text).width(300.0).show_ui(ui, |ui| {
                        for (id, l) in list {
                            ui.selectable_value(value, Some(*id), l);
                        }
                    });
                });
            };
            combo(ui, "X", "fit_surface_x", &mut self.x_col, &self.weight_choices);
            combo(ui, "Y", "fit_surface_y", &mut self.y2_col, &self.weight_choices);
        }
        ui.horizontal(|ui| {
            ui.label(if self.surface() { "Z" } else { "Column" });
            let label = self.choices.iter().find(|(c, _)| *c == self.y).map(|(_, l)| l.clone()).unwrap_or_default();
            egui::ComboBox::from_id_salt("fit_column").selected_text(label).width(300.0).show_ui(ui, |ui| {
                for (id, l) in &self.choices {
                    column_changed |= ui.selectable_value(&mut self.y, *id, l).changed();
                }
            });
        });
        let others: Vec<(ColumnId, String)> = if self.surface() {
            Vec::new()
        } else {
            self.dataset_choices.iter().filter(|(c, _)| *c != self.y).cloned().collect()
        };
        if !others.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.label("Also fit");
                for (id, l) in &others {
                    let mut on = self.extra.contains(id);
                    if ui.checkbox(&mut on, l).changed() {
                        if on {
                            self.extra.push(*id);
                        } else {
                            self.extra.retain(|c| c != id);
                        }
                    }
                }
            });
            if !self.extra.is_empty() {
                ui.horizontal(|ui| {
                    ui.label("Multiple datasets");
                    ui.radio_value(&mut self.multi_mode, MultiMode::Independent, "Independent Fit");
                    ui.radio_value(&mut self.multi_mode, MultiMode::Concatenate, "Concatenate Fit")
                        .on_hover_text("One fit of all the columns joined together.");
                    ui.add_enabled_ui(self.iterative(), |ui| {
                        ui.radio_value(&mut self.multi_mode, MultiMode::Global, "Global Fit")
                            .on_hover_text("One fit of all the columns; tick Shared on the Parameters tab.");
                    });
                });
                if self.multi_mode == MultiMode::Global && !self.iterative() {
                    ui.weak("A global fit needs a nonlinear function.");
                }
            }
        }
        ui.horizontal(|ui| {
            ui.label("Rows");
            ui.radio_value(&mut self.row_mode, RowMode::All, "All");
            ui.radio_value(&mut self.row_mode, RowMode::Rows, "From row");
            ui.add_enabled_ui(self.row_mode == RowMode::Rows, |ui| {
                ui.add(DragValue::new(&mut self.from).range(1..=self.rows_in_sheet));
                ui.label("to");
                ui.add(DragValue::new(&mut self.to).range(1..=self.rows_in_sheet));
            });
        });
        ui.horizontal(|ui| {
            ui.label("    ");
            ui.radio_value(&mut self.row_mode, RowMode::XRange, "X from")
                .on_hover_text("The first unbroken run of rows whose X value lies in the interval.");
            ui.add_enabled_ui(self.row_mode == RowMode::XRange, |ui| {
                ui.add(DragValue::new(&mut self.x_from).speed(0.01));
                ui.label("to");
                ui.add(DragValue::new(&mut self.x_to).speed(0.01));
            });
        });
        column_changed
    }

    fn fitted_curves_ui(&mut self, ui: &mut egui::Ui) {
        if self.surface() {
            ui.strong("Fitted Surface");
            ui.label("The fitted surface is written to a FitSurfaceCurve sheet (X, Y, Z on a 50 by 50 grid over the data range).");
            ui.weak("A surface fit has no bands and no curve to draw.");
            return;
        }
        ui.strong("Fitted Curves Plot");
        ui.horizontal(|ui| {
            ui.label("Bands");
            ui.radio_value(&mut self.bands, BandChoice::None, "No bands");
            ui.radio_value(&mut self.bands, BandChoice::Confidence, "Confidence bands");
            ui.radio_value(&mut self.bands, BandChoice::Prediction, "Prediction bands");
            ui.radio_value(&mut self.bands, BandChoice::Both, "Confidence and prediction");
        });
        ui.add_enabled_ui(self.bands != BandChoice::None, |ui| {
            ui.horizontal(|ui| {
                ui.label("Band confidence level");
                ui.add(DragValue::new(&mut self.band_level).range(50.0..=99.99).speed(0.1).suffix(" %"));
            });
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.label("Number of Points");
            ui.add(DragValue::new(&mut self.curve_points).range(2..=100_000).speed(10.0));
        });
        ui.horizontal(|ui| {
            ui.label("X Data Type");
            if ui.radio(!self.curve_custom, "Use Input Data Range").clicked() {
                self.curve_custom = false;
            }
            if ui.radio(self.curve_custom, "Custom").clicked() {
                self.curve_custom = true;
            }
        });
        ui.add_enabled_ui(self.curve_custom, |ui| {
            ui.horizontal(|ui| {
                ui.label("Min");
                ui.add(DragValue::new(&mut self.curve_from).speed(0.01));
                ui.label("Max");
                ui.add(DragValue::new(&mut self.curve_to).speed(0.01));
            });
        });
        ui.checkbox(&mut self.plot_on_graph, "Plot on Source Graph");
        ui.checkbox(&mut self.update_legend, "Update Legend on Source Graph");
        ui.checkbox(&mut self.mark_ec50, "Mark EC50 on the Graph (dose-response functions)");
        ui.weak(
            "Fitted values and residuals go next to the column; the curve is added to a graph that shows it.              Origin's other options here (plot type, stacking with the residual plot, preview on the graph) are not offered.",
        );
    }

    /// Find X/Y: the two tables of a standard curve (T779).
    fn find_xy_ui(&mut self, ui: &mut egui::Ui) {
        if self.surface() {
            ui.weak("Find Z from XY is not offered yet.");
            return;
        }
        // A straight line meets a Y once.
        let line = matches!(self.kind, FitKind::Linear | FitKind::LinearXError);
        let has_limits = self.kind != FitKind::LinearXError;
        find_groups_ui(ui, [&mut self.find_x, &mut self.find_y], line, has_limits);
        ui.weak(
            "Each table is a new sheet. Type further values into its first column at any time: the other columns follow.",
        );
        if !line {
            ui.weak("X from Y is found within the X and Y range of the fitted data.");
        }
    }

    fn output_ui(&mut self, ui: &mut egui::Ui) {
        ui.strong("Output");
        ui.label("The parameters, the statistics and the fitted curve go to new sheets of the workbook that holds the data; the fitted values and residuals go next to the fitted column.");
        ui.label("The whole result is one undoable step.");
        ui.weak("Origin's choices of names, tables and the results sheet arrangement are not offered.");
    }

    /// Origin's Computation Method of Linear Fit with X Error, and the options of the method chosen (T832). The
    /// FV and Deming methods follow OriginLab's published help, not measured results.
    fn xerr_method_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("Computation Method");
            let label = match self.xerr.method {
                XErrMethod::York => "York",
                XErrMethod::Fv => "FV",
                XErrMethod::Deming => "Deming",
            };
            egui::ComboBox::from_id_salt("fit_xerr_method").selected_text(label).width(160.0).show_ui(ui, |ui| {
                ui.selectable_value(&mut self.xerr.method, XErrMethod::York, "York");
                ui.selectable_value(&mut self.xerr.method, XErrMethod::Fv, "FV")
                    .on_hover_text("Fasano and Vio (1988). Argos follows OriginLab's published help; not measured.");
                ui.selectable_value(&mut self.xerr.method, XErrMethod::Deming, "Deming").on_hover_text(
                    "Needs no X-error column and no weights. Argos follows OriginLab's published help; not measured.",
                );
            });
        });
        match self.xerr.method {
            XErrMethod::York => {
                ui.horizontal(|ui| {
                    ui.label("Correlation Between X and Y Errors");
                    ui.add(DragValue::new(&mut self.xerr.correlation).range(-0.999..=0.999).speed(0.01)).on_hover_text(
                        "One value for all points: 0 for unrelated errors, up to 1 for errors that go together.",
                    );
                });
            }
            XErrMethod::Deming => {
                ui.horizontal(|ui| {
                    ui.label("Standard Deviation of X");
                    ui.add(DragValue::new(&mut self.xerr.sd_x).range(1e-9..=1e9).speed(0.01))
                        .on_hover_text("Only the ratio with the standard deviation of Y matters.");
                });
                ui.horizontal(|ui| {
                    ui.label("Standard Deviation of Y");
                    ui.add(DragValue::new(&mut self.xerr.sd_y).range(1e-9..=1e9).speed(0.01));
                });
            }
            XErrMethod::Fv => {}
        }
    }

    fn advanced_ui(&mut self, ui: &mut egui::Ui) {
        ui.strong("Fit Control");
        if self.kind == FitKind::LinearXError {
            self.xerr_method_ui(ui);
        }
        ui.horizontal(|ui| {
            ui.label("Maximum iterations");
            ui.add(DragValue::new(&mut self.max_iterations).range(1..=100_000).speed(1.0));
        });
        ui.horizontal(|ui| {
            ui.label("Tolerance 1e-");
            ui.add(DragValue::new(&mut self.tolerance_digits).range(3..=15))
                .on_hover_text("Nonlinear fits only; a straight line or polynomial is solved directly.");
        });
        // Origin's linear fit with X error has no such option.
        if self.kind != FitKind::LinearXError {
            ui.checkbox(&mut self.scale_errors, "Scale Error with sqrt(Reduced Chi-Sqr)").on_hover_text(
                "Multiplies the parameter variances by the reduced chi-square. Without weights Origin always scales, so this only matters with weights.",
            );
        }
        ui.add_space(4.0);
        ui.strong("Quantities");
        ui.horizontal(|ui| {
            ui.label("Confidence level");
            ui.add(DragValue::new(&mut self.confidence).range(50.0..=99.99).speed(0.1).suffix(" %"));
        });
        ui.checkbox(&mut self.covariance_matrix, "Covariance Matrix").on_hover_text(
            "Adds the covariance matrix of the parameters to the parameter sheet, one column per parameter.",
        );
        ui.checkbox(&mut self.correlation_matrix, "Correlation Matrix").on_hover_text(
            "Adds the correlation matrix of the parameters to the parameter sheet, one column per parameter.",
        );
        let allowed = self.residuals_allowed();
        self.residuals.quantities_ui(ui, allowed);
        ui.weak("Parameters and statistics go to new sheets.");
        ui.add_space(4.0);
        ui.strong("Residual Analysis");
        self.residuals.columns_ui(ui, allowed);
    }

    /// The Parameters page: starting or fixed values.
    fn parameters_ui(&mut self, ui: &mut egui::Ui) {
        if let Some(p) = &self.model_problem {
            ui.colored_label(egui::Color32::from_rgb(170, 30, 30), p);
            return;
        }
        if self.params.is_empty() {
            return;
        }
        // A linear fit can fix the intercept and the slope; a polynomial only the intercept.
        let closed_form = matches!(self.kind, FitKind::Linear | FitKind::LinearXError | FitKind::Polynomial);
        if !closed_form {
            // Origin's tick above the parameter table (T331): off, a fit starts from the values
            // typed here, else the function's own starting values, instead of the guess.
            ui.checkbox(&mut self.auto_init, "Auto Parameter Initialization").on_hover_text(
                "Start from values guessed from the data. Off: start from the typed values, else the function's own (1 for most).",
            );
            // T535: robust fit and outlier removal.
            ui.horizontal(|ui| {
                ui.checkbox(&mut self.rout, "Robust fit, leave out outliers (ROUT)").on_hover_text(
                    "A Cauchy-weighted robust fit finds outliers at the false discovery rate Q; the least-squares fit leaves them out.",
                );
                ui.add_enabled(self.rout, egui::DragValue::new(&mut self.rout_q).speed(0.1).range(0.01..=50.0).prefix("Q ").suffix(" %"));
                ui.add_enabled(self.can_mask_outliers(), egui::Checkbox::new(&mut self.rout_mask, "Mask the outliers"))
                    .on_hover_text(
                        "The outliers that ROUT leaves out are masked in the Y column: graphs draw them in the mask colour and later analyses leave them out.",
                    )
                    .on_disabled_hover_text(
                        "Only a nonlinear fit of one column at a time with ROUT masks outliers; a global, concatenated or surface fit does not.",
                    );
            });
        }
        let global = self.global();
        egui::Grid::new("fit_params").num_columns(if global { 4 } else { 3 }).spacing([14.0, 4.0]).striped(true).show(
            ui,
            |ui| {
                ui.strong("Meaning");
                ui.strong(if closed_form { "" } else { "Value" });
                ui.strong("Fixed");
                if global {
                    ui.strong("Shared");
                }
                ui.end_row();
                for p in self.params.iter_mut() {
                    let can_fix = !closed_form
                        || (self.kind != FitKind::LinearXError
                            && (p.name == "Intercept" || (self.kind == FitKind::Linear && p.name == "Slope")));
                    ui.label(&p.name);
                    if closed_form {
                        ui.label("");
                    } else {
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut p.set_initial, "")
                                .on_hover_text("Off: the function's own guess from the data");
                            if p.set_initial || p.fixed {
                                ui.add(DragValue::new(&mut p.initial).speed(0.01).max_decimals(10));
                            } else {
                                ui.weak("guess");
                            }
                        });
                    }
                    ui.add_enabled_ui(can_fix, |ui| {
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut p.fixed, "");
                            if closed_form && p.fixed {
                                ui.add(DragValue::new(&mut p.initial).speed(0.01).max_decimals(10));
                            }
                        });
                    });
                    if global {
                        ui.checkbox(&mut p.shared, "");
                    }
                    ui.end_row();
                }
            },
        );
    }

    /// The Bounds page: lower and upper limits of nonlinear fits.
    fn bounds_ui(&mut self, ui: &mut egui::Ui) {
        if let Some(p) = &self.model_problem {
            ui.colored_label(egui::Color32::from_rgb(170, 30, 30), p);
            return;
        }
        if matches!(self.kind, FitKind::Linear | FitKind::LinearXError | FitKind::Polynomial) {
            ui.add_enabled_ui(false, |ui| ui.label("A straight line or polynomial is solved directly: no bounds."));
            return;
        }
        egui::Grid::new("fit_bounds").num_columns(3).spacing([14.0, 4.0]).striped(true).show(ui, |ui| {
            ui.strong("Param");
            ui.strong("Lower Bounds");
            ui.strong("Upper Bounds");
            ui.end_row();
            for p in self.params.iter_mut() {
                ui.label(&p.name);
                for (on, value) in [(&mut p.has_lower, &mut p.lower), (&mut p.has_upper, &mut p.upper)] {
                    ui.horizontal(|ui| {
                        ui.checkbox(on, "");
                        if *on {
                            ui.add(DragValue::new(value).speed(0.01).max_decimals(10));
                        } else {
                            ui.weak("none");
                        }
                    });
                }
                ui.end_row();
            }
        });
    }

    /// Makes the lower panel's drawing for the table as it is now, unless it is up to date: the
    /// fit run with no iterations on a copy of the project, so the curve is the model at the
    /// values of the Parameters table.
    fn refresh_preview(&mut self, project: &Project) {
        let Some((requests, _)) = self.requests() else {
            self.preview = None;
            return;
        };
        let concatenated = self.concatenated();
        let key: PreviewKey = (requests.clone(), self.stamps(), concatenated);
        if self.preview.as_ref().map(|(k, _)| k) == Some(&key) {
            return;
        }
        if requests[0].surface.is_some() {
            let preview = Preview {
                error: Some("A surface fit has no curve to preview; Fit writes the fitted surface to a sheet.".into()),
                ..Preview::default()
            };
            self.preview = Some((key, preview));
            return;
        }
        // The columns that the preview shows: all of a concatenated fit, else the chosen one.
        let shown = if concatenated { requests.len() } else { 1 };
        let mut rs = requests.clone();
        for r in &mut rs {
            r.max_iterations = 0;
            r.curve_points = r.curve_points.min(400);
            r.bands = BandChoice::None;
            r.add_to_graphs = false;
        }
        let mut copy = project.clone();
        let mut preview = Preview::default();
        let made = if concatenated { copy.fit_concatenated(&rs[..shown]) } else { copy.fit(&rs[0]) };
        match made {
            Err(e) => preview.error = Some(e.to_string()),
            Ok(o) => {
                for (k, r) in rs[..shown].iter().enumerate() {
                    let Some((_, sheet, col)) = copy.locate(r.y) else { continue };
                    let index = sheet.column_index(r.y).expect("located");
                    let ys = col.numeric().unwrap_or(&[]);
                    let xs: Vec<f64> = match sheet.x_for(index).and_then(|c| c.numeric()) {
                        Some(x) => (0..ys.len()).map(|i| x.get(i).copied().unwrap_or(f64::NAN)).collect(),
                        None => (1..=ys.len()).map(|i| i as f64).collect(),
                    };
                    let finite = |p: &(f64, f64)| p.0.is_finite() && p.1.is_finite();
                    preview.data.extend(xs.iter().copied().zip(ys.iter().copied()).filter(finite));
                    if let Some(res) = o.residual_columns.get(k).and_then(|c| copy.numeric(*c)) {
                        preview.residual.extend(xs.iter().copied().zip(res.iter().copied()).filter(finite));
                    }
                }
                if let (Some(cx), Some(cy)) = (copy.numeric(o.curve_x), copy.numeric(o.curve_y)) {
                    preview.curve = cx
                        .iter()
                        .copied()
                        .zip(cy.iter().copied())
                        .filter(|p| p.0.is_finite() && p.1.is_finite())
                        .collect();
                }
            }
        }
        self.preview = Some((key, preview));
    }

    /// The lower panel: Fit Curve, Residual, Formula and Messages.
    fn lower_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            for t in LowerTab::ALL {
                ui.selectable_value(&mut self.lower, t, t.label());
            }
        });
        let size = egui::vec2(ui.available_width(), 150.0);
        let blue = egui::Color32::from_rgb(30, 60, 160);
        let red = egui::Color32::from_rgb(190, 30, 30);
        match self.lower {
            LowerTab::FitCurve | LowerTab::Residual => {
                let residual = self.lower == LowerTab::Residual;
                match self.preview.as_ref().map(|(_, p)| p) {
                    None => {
                        ui.weak("No Preview");
                    }
                    Some(p) if p.error.is_some() => {
                        ui.colored_label(egui::Color32::from_rgb(170, 30, 30), p.error.clone().unwrap_or_default());
                    }
                    Some(p) if residual => {
                        draw_xy(ui, size, &[(&p.residual, Series::Dots, blue)], true);
                        ui.weak(format!(
                            "Residuals at the values of the Parameters table: {} points",
                            p.residual.len()
                        ));
                    }
                    Some(p) => {
                        draw_xy(ui, size, &[(&p.data, Series::Dots, blue), (&p.curve, Series::Line, red)], false);
                        ui.weak(format!("Data: {} points; fit curve: {} points", p.data.len(), p.curve.len()));
                    }
                }
            }
            LowerTab::Formula => {
                ui.add(egui::Label::new(RichText::new(self.formula_text()).monospace()).wrap());
                let names: Vec<&str> = self.params.iter().map(|p| p.name.as_str()).collect();
                if !names.is_empty() {
                    ui.label(format!("Parameters: {}", names.join(", ")));
                }
            }
            LowerTab::Messages => {
                egui::ScrollArea::vertical()
                    .id_salt("fit_messages")
                    .max_height(size.y)
                    .auto_shrink([false, false])
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        if self.log.is_empty() {
                            ui.weak("Nothing yet: 1 Iteration and Fit until converged report here.");
                        }
                        for m in &self.log {
                            ui.label(m);
                        }
                    });
            }
        }
    }

    /// Test hook: ticks these residual plots (`set_plots_for_test` on the residual controls).
    #[cfg(test)]
    pub(crate) fn residual_plots_for_test(&mut self, plots: Vec<argos_core::fitting::ResidualPlot>) {
        self.residuals.set_plots_for_test(plots);
    }

    /// Test hook: the further columns of the fit.
    #[cfg(test)]
    pub(crate) fn extra_for_test(&self) -> Vec<ColumnId> {
        self.extra.clone()
    }

    /// Test hook: whether the last iterations converged on the table as it is now.
    #[cfg(test)]
    pub(crate) fn converged_for_test(&self) -> bool {
        self.converged()
    }

    /// Test hook: what a trial fit is keyed by (the damping is carried only for the same key).
    #[cfg(test)]
    pub(crate) fn session_key_for_test(&self) -> Option<SessionKey> {
        self.session_key()
    }

    /// Test hook: what the Fit Curve tab draws (points of the data, points of the curve).
    #[cfg(test)]
    pub(crate) fn preview_for_test(&self) -> Option<(usize, usize, Option<String>)> {
        self.preview.as_ref().map(|(_, p)| (p.data.len(), p.curve.len(), p.error.clone()))
    }

    #[cfg(test)]
    pub(crate) fn log_for_test(&self) -> Vec<String> {
        self.log.clone()
    }

    /// Draws the window. Fit until converged and 1 Iteration try the fit on a copy of the project
    /// and keep the window open; Fit finishes the iterations and writes the results; Done writes
    /// them at the values of the table; Cancel writes nothing.
    pub fn show(&mut self, ctx: &egui::Context, doc: &mut Document) -> FitDialogOutcome {
        if doc.project().column(self.y).is_none() || doc.project().workbook(self.book).is_none() {
            return FitDialogOutcome::Closed;
        }
        self.read_data(doc);
        if self.lower_open {
            self.refresh_preview(doc.project());
        }
        let mut open = true;
        let mut fit_and_write = false;
        let mut done = false;
        let mut trial = false;
        let mut one_iteration = false;
        let mut revert = false;
        let mut cancel = false;
        let mut column_changed = false;
        let title = match self.quick {
            Some((name, _, _)) => format!("{name} ({})", self.function_label()),
            None => format!("NLFit ({})", self.function_label()),
        };
        egui::Window::new(title)
            .id(egui::Id::new("fit"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(760.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    for t in FitTab::ALL {
                        ui.selectable_value(&mut self.tab, t, t.label());
                    }
                });
                ui.separator();
                let mut model_changed = false;
                ui.allocate_ui_with_layout(
                    egui::vec2(740.0, 250.0),
                    egui::Layout::left_to_right(egui::Align::Min),
                    |ui| {
                        if self.tab == FitTab::Settings {
                            ui.vertical(|ui| {
                                ui.set_width(150.0);
                                for page in FitPage::ALL {
                                    let label = if page == FitPage::FindXY && self.surface() {
                                        "Find Z"
                                    } else {
                                        page.label()
                                    };
                                    if ui.selectable_label(self.page == page, label).clicked() {
                                        self.page = page;
                                    }
                                }
                            });
                            ui.separator();
                        }
                        ui.vertical(|ui| {
                            ui.set_width(if self.tab == FitTab::Settings { 560.0 } else { 730.0 });
                            egui::ScrollArea::vertical()
                                .id_salt("fit_page")
                                .max_height(246.0)
                                .auto_shrink([false, false])
                                .show(ui, |ui| match self.tab {
                                    FitTab::Settings => match self.page {
                                        FitPage::FunctionSelection => model_changed |= self.function_selection_ui(ui),
                                        FitPage::DataSelection => column_changed |= self.data_selection_ui(ui),
                                        FitPage::FittedCurves => self.fitted_curves_ui(ui),
                                        FitPage::ResidualPlots => {
                                            let allowed = self.residuals_allowed();
                                            self.residuals.plots_ui(ui, allowed);
                                        }
                                        FitPage::FindXY => self.find_xy_ui(ui),
                                        FitPage::Advanced => self.advanced_ui(ui),
                                        FitPage::Output => self.output_ui(ui),
                                    },
                                    FitTab::Code => model_changed |= self.code_ui(ui),
                                    FitTab::Parameters => self.parameters_ui(ui),
                                    FitTab::Bounds => self.bounds_ui(ui),
                                });
                        });
                    },
                );
                if model_changed {
                    if self.surface() && self.odr() {
                        self.algorithm = Algorithm::LevenbergMarquardt;
                    }
                    self.refresh_params();
                    self.message = None;
                    self.history.clear();
                    self.iterations = 0;
                    self.converged_at = None;
                    self.damping = None;
                }
                ui.separator();
                if let Some(p) = self.model_problem.as_ref().or(self.problem.as_ref()) {
                    ui.colored_label(egui::Color32::from_rgb(170, 30, 30), p);
                } else if let Some(m) = &self.message {
                    ui.colored_label(egui::Color32::from_rgb(20, 70, 170), m);
                } else {
                    ui.weak(
                        "1 Iteration and Fit until converged try the fit and keep this window; Fit and Done write the results.",
                    );
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    let ok = self.model_problem.is_none();
                    let can_step = ok && self.iterative();
                    one_iteration = ui.add_enabled(can_step, push(egui::Button::new("1 Iteration"))).clicked();
                    trial = ui.add_enabled(ok, push(egui::Button::new("Fit until converged"))).clicked();
                    revert = ui.add_enabled(!self.history.is_empty(), push(egui::Button::new("Revert"))).clicked();
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        cancel = ui.push_button("Cancel").clicked();
                        done = ui.add_enabled(ok, push(egui::Button::new("Done"))).clicked();
                        fit_and_write = ui.add_enabled(ok, push(egui::Button::new("Fit"))).clicked();
                        let label = if self.lower_open { "Hide lower panel" } else { "Show lower panel" };
                        if ui.small_push_button(label).clicked() {
                            self.lower_open = !self.lower_open;
                        }
                    });
                });
                if self.lower_open {
                    ui.separator();
                    self.lower_ui(ui);
                }
            });
        if column_changed {
            self.column_changed(doc.project());
        }
        self.sync_surface_columns(doc.project(), false);
        self.read_data(doc);
        self.check_damping();

        if revert {
            self.revert();
        }
        if one_iteration {
            self.trial(doc.project(), Some(1));
        } else if trial {
            self.trial(doc.project(), None);
        }
        if (fit_and_write || done)
            && let Some(mut request) = self.request()
        {
            // Done makes no iterations of its own: it reports the values of the table. Once the
            // table holds a converged fit, one more pass changes nothing and gives the status.
            if done && self.iterative() && !self.converged() {
                request.max_iterations = 0;
            }
            request.damping = self.carried_damping();
            let y = self.y;
            let (mut requests, shared) = self.requests().unwrap_or_default();
            if let Err(e) =
                self.add_find(std::slice::from_mut(&mut request)).and_then(|()| self.add_find(&mut requests))
            {
                self.problem = Some(e);
                (self.tab, self.page) = (FitTab::Settings, FitPage::FindXY);
                return if open && !cancel { FitDialogOutcome::Open } else { FitDialogOutcome::Closed };
            }
            if self.concatenated() && !requests.is_empty() {
                for r in &mut requests {
                    r.max_iterations = request.max_iterations;
                }
                requests[0].damping = request.damping;
                let mark = self.mark_ec50;
                let sources: Vec<ColumnId> = requests.iter().map(|r| r.y).collect();
                let result = doc.edit("Fit", |p| -> Result<(FitOutcome, Option<WindowId>), FitRequestError> {
                    let outcome = p.fit_concatenated(&requests)?;
                    let graph = if outcome.graphs.is_empty() && !outcome.surface {
                        Some(
                            p.plot_fit_columns(&outcome, &sources)
                                .map_err(|e| FitRequestError::BadOption(e.to_string()))?,
                        )
                    } else {
                        None
                    };
                    if mark && let Some(g) = graph.or_else(|| outcome.graphs.first().copied()) {
                        p.mark_ec50(g, &outcome).map_err(FitRequestError::BadOption)?;
                    }
                    Ok((outcome, graph))
                });
                match result {
                    Ok((outcome, graph)) => return FitDialogOutcome::Done(Box::new(outcome), graph),
                    Err(e) => self.problem = Some(e.to_string()),
                }
                return if open && !cancel { FitDialogOutcome::Open } else { FitDialogOutcome::Closed };
            }
            if self.multi() && !requests.is_empty() {
                for r in &mut requests {
                    r.max_iterations = request.max_iterations;
                }
                requests[0].damping = request.damping;
                let mark = self.mark_ec50;
                let result = doc.edit("Fit", |p| -> Result<(MultiFitOutcome, Option<WindowId>), FitRequestError> {
                    let outcome = p.fit_multi(&requests, shared.as_deref())?;
                    let graph = if outcome.outcomes[0].graphs.is_empty() {
                        Some(
                            p.plot_fit(&outcome.outcomes[0], y)
                                .map_err(|e| FitRequestError::BadOption(e.to_string()))?,
                        )
                    } else {
                        None
                    };
                    // Every curve on a graph gets its marks (T398); an error undoes the whole fit, as for one curve.
                    if mark {
                        p.mark_ec50s(&outcome.outcomes, graph).map_err(FitRequestError::BadOption)?;
                    }
                    Ok((outcome, graph))
                });
                match result {
                    Ok((outcome, graph)) => return FitDialogOutcome::DoneMulti(Box::new(outcome), graph),
                    Err(e) => self.problem = Some(e.to_string()),
                }
                return if open && !cancel { FitDialogOutcome::Open } else { FitDialogOutcome::Closed };
            }
            let mark = self.mark_ec50;
            let result = doc.edit("Fit", |p| -> Result<(FitOutcome, Option<WindowId>), FitRequestError> {
                let outcome = p.fit(&request)?;
                let graph = if outcome.graphs.is_empty() && !outcome.surface {
                    Some(p.plot_fit(&outcome, y).map_err(|e| FitRequestError::BadOption(e.to_string()))?)
                } else {
                    None
                };
                // The marks go on the graph that shows the fitted curve (T398).
                if mark && let Some(g) = graph.or_else(|| outcome.graphs.first().copied()) {
                    p.mark_ec50(g, &outcome).map_err(FitRequestError::BadOption)?;
                }
                Ok((outcome, graph))
            });
            match result {
                Ok((outcome, graph)) => return FitDialogOutcome::Done(Box::new(outcome), graph),
                Err(e) => self.problem = Some(e.to_string()),
            }
        }
        if open && !cancel { FitDialogOutcome::Open } else { FitDialogOutcome::Closed }
    }
}

/// What the lower panel draws.
#[derive(Debug, Clone, Default)]
struct Preview {
    data: Vec<(f64, f64)>,
    curve: Vec<(f64, f64)>,
    residual: Vec<(f64, f64)>,
    error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Series {
    Dots,
    Line,
}

/// A small plot drawn with the painter: the series scaled to a frame with the end values of both
/// axes written at the edges, and a line at zero if asked.
pub(super) fn draw_xy(
    ui: &mut egui::Ui,
    size: egui::Vec2,
    series: &[(&[(f64, f64)], Series, egui::Color32)],
    zero_line: bool,
) {
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, ui.visuals().extreme_bg_color);
    painter.rect_stroke(rect, 0.0, ui.visuals().widgets.noninteractive.bg_stroke, egui::StrokeKind::Inside);
    let (mut x0, mut x1, mut y0, mut y1) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
    for (x, y) in series.iter().flat_map(|(p, _, _)| p.iter()) {
        (x0, x1, y0, y1) = (x0.min(*x), x1.max(*x), y0.min(*y), y1.max(*y));
    }
    if zero_line {
        (y0, y1) = (y0.min(0.0), y1.max(0.0));
    }
    if !(x0.is_finite() && y0.is_finite()) {
        return;
    }
    let (dx, dy) = ((x1 - x0).max(f64::MIN_POSITIVE), (y1 - y0).max(f64::MIN_POSITIVE));
    let inner = rect.shrink2(egui::vec2(46.0, 14.0));
    let map = |(x, y): (f64, f64)| {
        egui::pos2(
            inner.left() + ((x - x0) / dx) as f32 * inner.width(),
            inner.bottom() - ((y - y0) / dy) as f32 * inner.height(),
        )
    };
    let text = ui.visuals().text_color();
    let font = egui::FontId::proportional(10.0);
    let g = |v: f64| argos_core::format::format_general(v, 4);
    painter.text(inner.left_bottom() + egui::vec2(0.0, 2.0), egui::Align2::LEFT_TOP, g(x0), font.clone(), text);
    painter.text(inner.right_bottom() + egui::vec2(0.0, 2.0), egui::Align2::RIGHT_TOP, g(x1), font.clone(), text);
    painter.text(inner.left_bottom() + egui::vec2(-3.0, 0.0), egui::Align2::RIGHT_BOTTOM, g(y0), font.clone(), text);
    painter.text(inner.left_top() + egui::vec2(-3.0, 0.0), egui::Align2::RIGHT_TOP, g(y1), font, text);
    if zero_line {
        painter
            .line_segment([map((x0, 0.0)), map((x1, 0.0))], egui::Stroke::new(1.0_f32, ui.visuals().weak_text_color()));
    }
    for (points, kind, color) in series {
        match kind {
            Series::Dots => {
                for p in points.iter() {
                    painter.circle_filled(map(*p), 2.0, *color);
                }
            }
            Series::Line => {
                let line: Vec<egui::Pos2> = points.iter().map(|p| map(*p)).collect();
                painter.add(egui::Shape::line(line, egui::Stroke::new(1.5_f32, *color)));
            }
        }
    }
}

const SURFACE_CATEGORY: &str = argos_core::fitting::SURFACE_CATEGORY;
const CAT_LINEAR: &str = "Linear Fit";
const CAT_LINEAR_X: &str = "Linear Fit with X Error";
const CAT_POLY: &str = "Polynomial Fit";
const CAT_FORMULA: &str = "User Defined";
const CAT_FDF: &str = "Origin .FDF File";

/// The tabs along the top of the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FitTab {
    Settings,
    Code,
    Parameters,
    Bounds,
}

impl FitTab {
    const ALL: [FitTab; 4] = [FitTab::Settings, FitTab::Code, FitTab::Parameters, FitTab::Bounds];

    fn label(self) -> &'static str {
        match self {
            FitTab::Settings => "Settings",
            FitTab::Code => "Code",
            FitTab::Parameters => "Parameters",
            FitTab::Bounds => "Bounds",
        }
    }
}

/// The pages of the list at the left of the Settings tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FitPage {
    FunctionSelection,
    DataSelection,
    FittedCurves,
    ResidualPlots,
    FindXY,
    Advanced,
    Output,
}

impl FitPage {
    const ALL: [FitPage; 7] = [
        FitPage::FunctionSelection,
        FitPage::DataSelection,
        FitPage::FittedCurves,
        FitPage::ResidualPlots,
        FitPage::FindXY,
        FitPage::Advanced,
        FitPage::Output,
    ];

    fn label(self) -> &'static str {
        match self {
            FitPage::FunctionSelection => "Function Selection",
            FitPage::DataSelection => "Data Selection",
            FitPage::FittedCurves => "Fitted Curves",
            FitPage::ResidualPlots => "Residual Plots",
            FitPage::FindXY => "Find X/Y",
            FitPage::Advanced => "Advanced",
            FitPage::Output => "Output",
        }
    }
}

/// The tabs of the lower panel (Origin also has Sample Curve, Function File and Hints).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LowerTab {
    FitCurve,
    Residual,
    Formula,
    Messages,
}

impl LowerTab {
    const ALL: [LowerTab; 4] = [LowerTab::FitCurve, LowerTab::Residual, LowerTab::Formula, LowerTab::Messages];

    fn label(self) -> &'static str {
        match self {
            LowerTab::FitCurve => "Fit Curve",
            LowerTab::Residual => "Residual",
            LowerTab::Formula => "Formula",
            LowerTab::Messages => "Messages",
        }
    }
}

/// Label of the statistical weighting radio button: the weight is 1/|y|, so
/// it works for negative currents too.
const STATISTICAL_LABEL: &str = "1/|y|";

#[cfg(test)]
mod tests {
    use super::*;
    use argos_core::ColumnData;

    fn project() -> (Project, WindowId, ColumnId) {
        let mut p = Project::new();
        let book = p.add_workbook("data");
        p.add_column(book, 0, Designation::X, ColumnData::numeric((0..20).map(f64::from).collect())).unwrap();
        let y = p
            .add_column(
                book,
                0,
                Designation::Y,
                ColumnData::numeric((0..20).map(|i| 1.0 + 2.0 * f64::from(i)).collect()),
            )
            .unwrap();
        (p, book, y)
    }

    #[test]
    fn statistical_weighting_label_names_the_absolute_value() {
        assert!(STATISTICAL_LABEL.contains("|y|"));
    }

    #[test]
    fn parameter_table_follows_the_model_and_keeps_typed_values() {
        let (p, book, y) = project();
        let mut d = FitDialog::new(&p, book, Some(y), FitKind::Linear).unwrap();
        let names = |d: &FitDialog| d.params.iter().map(|r| r.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&d), ["Intercept", "Slope"]);
        d.params[0].fixed = true;
        d.params[0].initial = 0.5;
        d.kind = FitKind::Polynomial;
        d.order = 3;
        d.refresh_params();
        assert_eq!(names(&d), ["Intercept", "B1", "B2", "B3"]);
        assert!(d.params[0].fixed && d.params[0].initial == 0.5, "the intercept setting stays");
        d.kind = FitKind::BuiltIn;
        d.function = "ExpDec1".into();
        d.refresh_params();
        assert_eq!(names(&d), ["y0", "A1", "t1"]);
        d.kind = FitKind::Formula;
        d.formula = "a + b*x".into();
        d.formula_params = "a, b".into();
        d.refresh_params();
        assert_eq!(names(&d), ["a", "b"]);
        d.kind = FitKind::Fdf;
        d.refresh_params();
        assert!(d.model_problem.is_some(), "no file chosen yet");
    }

    /// Fit until converged writes no report, so its message is the only place for the warnings.
    #[test]
    fn the_message_of_a_trial_fit_shows_its_warnings() {
        let (p, book, y) = project();
        let mut d = FitDialog::new(&p, book, Some(y), FitKind::BuiltIn).unwrap();
        d.function = "ExpDec1".into();
        d.refresh_params();
        let t = d.params.iter_mut().find(|r| r.name == "t1").unwrap();
        (t.has_upper, t.upper) = (true, 5.0);
        d.trial(&p, None);
        let text = d.message_for_test();
        assert!(text.contains("Warning: ") && text.contains("parameter t1 reached its"), "{text}");
        // A plain line gives none.
        d.function = "Line".into();
        d.refresh_params();
        d.trial(&p, None);
        assert!(!d.message_for_test().contains("Warning"), "{}", d.message_for_test());
        // A linear fit shows them too, here with the intercept held far from the data.
        let mut d = FitDialog::new(&p, book, Some(y), FitKind::Linear).unwrap();
        (d.params[0].fixed, d.params[0].initial) = (true, 1000.0);
        d.trial(&p, None);
        let text = d.message_for_test();
        assert!(text.contains("Warning: the fit is worse than the total"), "{text}");
    }

    #[test]
    fn the_request_carries_only_the_settings_that_were_made() {
        let (p, book, y) = project();
        let mut d = FitDialog::new(&p, book, None, FitKind::BuiltIn).unwrap();
        assert_eq!(d.y, y, "without a column the first Y column is taken");
        d.function = "Gauss".into();
        d.refresh_params();
        let w = d.params.iter_mut().find(|r| r.name == "w").unwrap();
        w.has_lower = true;
        w.lower = 0.1;
        let r = d.request().unwrap();
        assert_eq!(r.params.len(), 1);
        assert_eq!(r.params[0].lower, Some(0.1));
        assert!(r.params[0].initial.is_none());
        assert_eq!(r.confidence_level, 0.95);
        assert_eq!((r.bands, r.band_level, r.max_iterations, r.tolerance), (BandChoice::None, 0.95, 400, 1e-9));
        d.bands = BandChoice::Both;
        d.band_level = 90.0;
        d.max_iterations = 50;
        d.tolerance_digits = 12;
        let r = d.request().unwrap();
        assert_eq!((r.bands, r.band_level, r.max_iterations, r.tolerance), (BandChoice::Both, 0.9, 50, 1e-12));
        assert_eq!(r.algorithm, Algorithm::LevenbergMarquardt);
        d.algorithm = Algorithm::Simplex;
        assert_eq!(d.request().unwrap().algorithm, Algorithm::Simplex);
        assert!(d.request().unwrap().auto_init, "Auto Parameter Initialization is on by default");
        d.auto_init = false;
        assert!(!d.request().unwrap().auto_init);

        // Switching to a straight line keeps only fixed values.
        let (p, book, y) = project();
        let mut d = FitDialog::new(&p, book, Some(y), FitKind::Formula).unwrap();
        d.formula = "Intercept + Slope*x".into();
        d.formula_params = "Intercept, Slope".into();
        d.refresh_params();
        d.params[0].set_initial = true;
        d.params[0].initial = 7.0;
        d.params[1].has_lower = true;
        d.kind = FitKind::Linear;
        d.refresh_params();
        assert!(d.request().unwrap().params.is_empty());
        d.params[1].fixed = true;
        d.params[1].initial = 2.0;
        let r = d.request().unwrap();
        assert_eq!(r.params.len(), 1);
        assert_eq!((r.params[0].initial, r.params[0].fixed, r.params[0].lower), (Some(2.0), true, None));
    }

    #[test]
    fn the_fitted_curves_page_reaches_the_request() {
        let (p, book, y) = project();
        let mut d = FitDialog::new(&p, book, Some(y), FitKind::Linear).unwrap();
        let r = d.request().unwrap();
        assert_eq!((r.curve_points, r.curve_range, r.add_to_graphs, r.update_legend), (1000, None, true, false));
        d.curve_points = 50;
        d.curve_custom = true;
        d.curve_from = -2.0;
        d.curve_to = 30.0;
        d.plot_on_graph = false;
        d.update_legend = true;
        let r = d.request().unwrap();
        assert_eq!(
            (r.curve_points, r.curve_range, r.add_to_graphs, r.update_legend),
            (50, Some((-2.0, 30.0)), false, true)
        );
    }
}
