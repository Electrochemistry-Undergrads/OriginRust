//! Find X from Y and Find Y from X (standard curves; `docs/spec/fitting-find-xy.md`): one worksheet each, whose first
//! column takes the known values. The other columns are computed from the fitted curve, at once for values given with
//! the fit and again whenever a value is typed into the first column.
//!
//! The sheets keep the fitted curve itself, as an analysis link ([`crate::analysis_link`]) with the first column as
//! input. A later change of the fitted data does not change them, like every other result of a fit.

use super::{FitModel, FitRequest, FitRequestError, Project, nl_function, sheet_column};
use crate::analysis::{AnalysisError, OutputTarget, RowRange, free_sheet_name};
use crate::analysis_link::{AnalysisLink, LinkTool};
use crate::column::{ColumnData, Designation, RecalcMode};
use crate::ids::{ColumnId, WindowId};
use crate::worksheet::Worksheet;
use argos_fit::bands::{FittedParameters, function_bands};
use argos_fit::find_xy::{CurveSearch, DataRange, Found, Line};
use argos_fit::linear::FittedCurve;
use argos_fit::{Bands, FitError};
use serde::{Deserialize, Serialize};

/// Most X columns of one Find X from Y sheet.
pub const MAX_X_COLUMNS: usize = 20;

/// The level of the limits: Origin's check box is "Calculate 95% Confidence Interval".
const LEVEL: f64 = 0.95;

/// One of the two tables, as asked for with a fit.
#[derive(Debug, Clone, PartialEq)]
pub struct FindOptions {
    /// The known values that are written into the first column. More can be typed there later.
    pub values: Vec<f64>,
    /// Find X from Y: how many solutions are written, from the smallest X on (Origin's "Number of X Columns").
    pub x_columns: usize,
    /// Origin's "Calculate 95% Confidence Interval".
    pub limits: bool,
}

impl Default for FindOptions {
    fn default() -> Self {
        FindOptions { values: Vec::new(), x_columns: 1, limits: false }
    }
}

/// Which of the two tables a sheet holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FindKind {
    XFromY,
    YFromX,
}

/// A fitted curve in a form that is saved with the project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SavedCurve {
    /// A straight line ([`FitModel::Linear`]); `weighted` when the fit had weights.
    Line {
        curve: FittedCurve,
        weighted: bool,
    },
    Polynomial(FittedCurve),
    /// A straight line fitted with X errors.
    XErrorLine {
        intercept: f64,
        slope: f64,
    },
    /// A nonlinear function at its fitted parameters.
    Function {
        model: FitModel,
        fitted: FittedParameters,
    },
}

/// What a sheet of Find X from Y or Find Y from X computes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FindTable {
    pub kind: FindKind,
    pub x_columns: usize,
    pub limits: bool,
    pub curve: SavedCurve,
    /// X and Y range of the fitted points.
    pub range: DataRange,
}

impl FindTable {
    /// Number of computed columns.
    fn width(&self) -> usize {
        self.x_columns * if self.limits { 3 } else { 1 }
    }

    /// One line for lists of operations.
    pub fn summary(&self) -> String {
        let curve = match &self.curve {
            SavedCurve::Line { .. } => "straight line".to_string(),
            SavedCurve::Polynomial(_) => "polynomial".to_string(),
            SavedCurve::XErrorLine { .. } => "straight line with X error".to_string(),
            SavedCurve::Function { model: FitModel::BuiltIn(name), .. } => name.clone(),
            SavedCurve::Function { .. } => "user-defined function".to_string(),
        };
        let what = match self.kind {
            FindKind::XFromY if self.x_columns > 1 => format!("X from Y, up to {} solutions", self.x_columns),
            FindKind::XFromY => "X from Y".to_string(),
            FindKind::YFromX => "Y from X".to_string(),
        };
        format!("{what}; fitted curve: {curve}{}", if self.limits { "; 95% confidence limits" } else { "" })
    }

    /// The computed columns for the known values, in sheet order.
    pub fn compute(&self, known: &[f64]) -> Result<Vec<Vec<f64>>, FitError> {
        match &self.curve {
            SavedCurve::Line { curve, weighted } => {
                let line = curve.line(*weighted, LEVEL);
                self.table(known, line, &|x| curve.eval(x), &|xs| curve.bands(xs, LEVEL))
            }
            SavedCurve::Polynomial(curve) => self.table(known, None, &|x| curve.eval(x), &|xs| curve.bands(xs, LEVEL)),
            SavedCurve::XErrorLine { intercept, slope } => {
                let line = Line { x_ref: 0.0, y_ref: *intercept, slope: *slope, simple: None };
                let none = |_: &[f64]| Err(FitError::Failed("no limits for a line with X error".into()));
                self.table(known, Some(line), &|x| intercept + slope * x, &none)
            }
            SavedCurve::Function { model, fitted } => {
                let (func, _) = nl_function(model, &[])?;
                self.table(known, None, &|x| func.eval(&fitted.values, x), &|xs| {
                    function_bands(&func, fitted, xs, LEVEL)
                })
            }
        }
    }

    fn table(
        &self,
        known: &[f64],
        line: Option<Line>,
        curve: &dyn Fn(f64) -> f64,
        bands: &dyn Fn(&[f64]) -> Result<Bands, FitError>,
    ) -> Result<Vec<Vec<f64>>, FitError> {
        let limits = |xs: &[f64]| match bands(xs) {
            Ok(b) => (b.conf_lower, b.conf_upper),
            Err(_) => (vec![f64::NAN; xs.len()], vec![f64::NAN; xs.len()]),
        };
        let mut rows: Vec<Vec<Found>> = Vec::with_capacity(known.len());
        match (self.kind, line) {
            (FindKind::YFromX, _) => {
                let (lower, upper) = if self.limits { limits(known) } else { Default::default() };
                for (i, x) in known.iter().enumerate() {
                    let at = |v: &[f64]| v.get(i).copied().unwrap_or(f64::NAN);
                    rows.push(vec![Found { value: curve(*x), lower: at(&lower), upper: at(&upper) }]);
                }
            }
            (FindKind::XFromY, Some(line)) => {
                rows.extend(known.iter().map(|y| vec![line.x_at(*y, &self.range)]));
            }
            (FindKind::XFromY, None) if known.iter().all(|y| y.is_nan()) => rows.resize(known.len(), Vec::new()),
            (FindKind::XFromY, None) => {
                let with: Option<argos_fit::find_xy::Limits> = if self.limits { Some(&limits) } else { None };
                let search = CurveSearch::new(curve, with, self.range);
                rows.extend(known.iter().map(|y| search.find(*y, self.x_columns)));
            }
        }
        let mut out = Vec::with_capacity(self.width());
        for k in 0..self.x_columns {
            let mut add = |pick: fn(&Found) -> f64| {
                // A curve that overflows has no value there.
                out.push(
                    rows.iter().map(|r| r.get(k).map(pick).filter(|v| v.is_finite()).unwrap_or(f64::NAN)).collect(),
                );
            };
            add(|f| f.value);
            if self.limits {
                add(|f| f.lower);
                add(|f| f.upper);
            }
        }
        Ok(out)
    }
}

/// The names and units a sheet takes from the fitted columns.
pub(super) struct FindLabels<'a> {
    pub x_units: &'a str,
    pub y_units: &'a str,
    /// The comment of the computed columns: which fit they belong to.
    pub comment: &'a str,
}

/// Checks the options of a fit before anything is computed.
pub(super) fn check(request: &FitRequest) -> Result<(), FitRequestError> {
    for f in [&request.find_x, &request.find_y].into_iter().flatten() {
        if f.limits && request.model == FitModel::LinearXError {
            return Err(FitRequestError::BadOption(
                "a linear fit with X error has no confidence limits of the X or Y values found on the line".into(),
            ));
        }
        if f.x_columns == 0 || f.x_columns > MAX_X_COLUMNS {
            return Err(FitRequestError::BadOption(format!(
                "the number of X columns must be between 1 and {MAX_X_COLUMNS}, not {}",
                f.x_columns
            )));
        }
    }
    Ok(())
}

impl Project {
    /// Adds the sheets of Find X from Y and Find Y from X that `request` asks for at the end of `book`. Returns their
    /// indices.
    pub(super) fn add_find_sheets(
        &mut self,
        book: WindowId,
        request: &FitRequest,
        curve: Option<SavedCurve>,
        range: DataRange,
        labels: &FindLabels,
    ) -> Result<(Option<usize>, Option<usize>), FitRequestError> {
        let Some(curve) = curve else { return Ok((None, None)) };
        let mut place = |options: &Option<FindOptions>, kind: FindKind| -> Result<Option<usize>, FitRequestError> {
            let Some(o) = options else { return Ok(None) };
            let straight = matches!(curve, SavedCurve::Line { .. } | SavedCurve::XErrorLine { .. });
            let table = FindTable {
                kind,
                x_columns: if kind == FindKind::YFromX || straight { 1 } else { o.x_columns },
                limits: o.limits,
                curve: curve.clone(),
                range,
            };
            self.add_find_sheet(book, request.model.sheet_prefix(), table, &o.values, labels).map(Some)
        };
        Ok((place(&request.find_x, FindKind::XFromY)?, place(&request.find_y, FindKind::YFromX)?))
    }

    fn add_find_sheet(
        &mut self,
        book: WindowId,
        prefix: &str,
        table: FindTable,
        values: &[f64],
        labels: &FindLabels,
    ) -> Result<usize, FitRequestError> {
        let computed = table.compute(values)?;
        let (name, enter, known, found, known_units, units, known_as, found_as) = match table.kind {
            FindKind::XFromY => {
                let (x, y) = (Designation::X, Designation::Y);
                ("FindXfromY", "Enter Y values:", "Y", "X", labels.y_units, labels.x_units, y, x)
            }
            FindKind::YFromX => {
                let (x, y) = (Designation::X, Designation::Y);
                ("FindYfromX", "Enter X values:", "X", "Y", labels.x_units, labels.y_units, x, y)
            }
        };
        let sheets = &self.workbook(book).expect("workbook exists").sheets;
        let mut ws = Worksheet::new(free_sheet_name(sheets, &format!("{prefix}{name}")));
        let input = sheet_column(self, &mut ws, known_as, enter, known_units, ColumnData::numeric(values.to_vec()));
        if let Some(c) = ws.column_mut(input) {
            c.comments = format!("Type {known} values into this column");
        }
        let per = if table.limits { 3 } else { 1 };
        let mut outputs = Vec::new();
        for (i, data) in computed.into_iter().enumerate() {
            let number = if table.x_columns > 1 { format!(" {}", i / per + 1) } else { String::new() };
            let title = match i % per {
                0 => format!("{found} Value{number}"),
                1 => format!("95% Lower Confidence Limit of {found} Value{number}"),
                _ => format!("95% Upper Confidence Limit of {found} Value{number}"),
            };
            let id = sheet_column(self, &mut ws, found_as, &title, units, ColumnData::numeric(data));
            if let Some(c) = ws.column_mut(id).filter(|_| i % per == 0) {
                c.comments = labels.comment.to_string();
            }
            outputs.push(id);
        }
        let b = self.workbook_mut(book).expect("workbook exists");
        b.sheets.push(ws);
        let at = b.sheets.len() - 1;
        self.add_analysis_link(AnalysisLink {
            mode: RecalcMode::Auto,
            columns: vec![input],
            rows: RowRange::All,
            tool: LinkTool::FindXY(Box::new(table)),
            output: OutputTarget::NewSheet,
            outputs,
        });
        Ok(at)
    }

    /// Computes the columns of a sheet of Find X from Y or Find Y from X again from its first column.
    pub(crate) fn recompute_find_table(
        &mut self,
        table: &FindTable,
        input: ColumnId,
        outputs: &[ColumnId],
    ) -> Result<(), AnalysisError> {
        let (_, sheet, column) = self.locate(input).ok_or(AnalysisError::NoSuchColumn(input))?;
        let known = if column.is_empty() {
            Vec::new()
        } else {
            sheet.values_of(column).ok_or_else(|| AnalysisError::NotNumeric(column.short_name.clone()))?.into_owned()
        };
        let computed = table.compute(&known).map_err(|e| AnalysisError::BadOption(e.to_string()))?;
        for (id, data) in outputs.iter().zip(computed) {
            // A column the user deleted is left out.
            if let Some(c) = self.column_mut(*id) {
                c.data = ColumnData::numeric(data);
            }
        }
        Ok(())
    }
}

/// Find X from Y and Find Y from X for a curve that is already fitted, made by a gadget (T779): the same sheets as
/// [`Project::fit`] writes for the fit with these options, from the curve and the range of its points.
#[derive(Debug, Clone, PartialEq)]
pub struct FindRequest {
    /// The Y column of the points; its book gets the sheets.
    pub y: ColumnId,
    /// The model the curve was fitted with (names the sheets, as for a fit).
    pub model: FitModel,
    /// The fitted curve, as a fit saves it.
    pub curve: SavedCurve,
    /// X and Y range of the points the curve was fitted to.
    pub range: DataRange,
    /// The comment of the computed columns, which says which fit they belong to.
    pub comment: String,
    pub find_x: Option<FindOptions>,
    pub find_y: Option<FindOptions>,
}

impl Project {
    /// Adds the sheets of a [`FindRequest`] at the end of the book of its Y column, as one new step of the caller's
    /// undo. Returns the book and the indices of the Find X from Y and Find Y from X sheets. The curve is kept in the
    /// sheets, so a later change of the data does not change them.
    pub fn add_find_xy(
        &mut self,
        request: &FindRequest,
    ) -> Result<(WindowId, Option<usize>, Option<usize>), FitRequestError> {
        let (book, x_units, y_units) = {
            let (book, sheet, column) = self.locate(request.y).ok_or(AnalysisError::NoSuchColumn(request.y))?;
            let x_units =
                sheet.column_index(request.y).and_then(|i| sheet.x_for(i)).map(|c| c.units.clone()).unwrap_or_default();
            (book.id, x_units, column.units.clone())
        };
        let mut fit = FitRequest::new(request.y, request.model.clone());
        fit.find_x = request.find_x.clone();
        fit.find_y = request.find_y.clone();
        check(&fit)?;
        let labels = FindLabels { x_units: &x_units, y_units: &y_units, comment: &request.comment };
        let (x, y) = self.add_find_sheets(book, &fit, Some(request.curve.clone()), request.range, &labels)?;
        Ok((book, x, y))
    }
}
