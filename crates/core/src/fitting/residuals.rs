//! Residual analysis of a fit (`docs/spec/fitting-residuals.md`): which of its results a request asks for, and where
//! they go in the workbook. The numbers come from [`argos_fit::residuals`].
//!
//! - chosen residuals and influence measures: columns beside the data, after the residual column;
//! - R value, Root-MSE, norm of residuals, the lack-of-fit test and the number of outliers: rows of the statistics
//!   sheet;
//! - the outliers: a sheet `FitOutliers<n>`;
//! - residual plots: a graph with one panel per plot (or one graph per plot) and the sheet `FitResidual<n>` it is
//!   drawn from.

use argos_fit::FitReport;
use argos_fit::residuals::{self, FitPoints, NormalPlot};
pub use argos_fit::residuals::{Analysis, LackOfFit, OUTLIER_LIMIT};

use super::{FitRequestError, sheet_column};
use crate::analysis::free_sheet_name;
use crate::column::{Column, ColumnData, Designation};
use crate::graph::{Font, Frame, Page, PlotKind, ScaleKind};
use crate::ids::{ColumnId, WindowId};
use crate::project::Project;
use crate::template::Template;
use crate::worksheet::Worksheet;

/// The residual that is plotted (Origin's "Residual Type").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ResidualType {
    #[default]
    Regular,
    Standardized,
    Studentized,
    Deleted,
}

impl ResidualType {
    pub const ALL: [ResidualType; 4] =
        [ResidualType::Regular, ResidualType::Standardized, ResidualType::Studentized, ResidualType::Deleted];

    /// Origin's name.
    pub fn label(self) -> &'static str {
        match self {
            ResidualType::Regular => "Regular",
            ResidualType::Standardized => "Standardized",
            ResidualType::Studentized => "Studentized",
            ResidualType::Deleted => "Studentized Deleted",
        }
    }

    fn values(self, a: &Analysis) -> &[f64] {
        match self {
            ResidualType::Regular => &a.regular,
            ResidualType::Standardized => &a.standardized,
            ResidualType::Studentized => &a.studentized,
            ResidualType::Deleted => &a.deleted,
        }
    }
}

/// A column that can be added beside the regular residuals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResidualColumn {
    Standardized,
    Studentized,
    Deleted,
    Leverage,
    Cook,
    Atkinson,
}

impl ResidualColumn {
    pub const ALL: [ResidualColumn; 6] = [
        ResidualColumn::Standardized,
        ResidualColumn::Studentized,
        ResidualColumn::Deleted,
        ResidualColumn::Leverage,
        ResidualColumn::Cook,
        ResidualColumn::Atkinson,
    ];

    /// Origin's name.
    pub fn label(self) -> &'static str {
        match self {
            ResidualColumn::Standardized => "Standardized",
            ResidualColumn::Studentized => "Studentized",
            ResidualColumn::Deleted => "Studentized Deleted",
            ResidualColumn::Leverage => "Leverages",
            ResidualColumn::Cook => "Cook's Distance",
            ResidualColumn::Atkinson => "Atkinson's T",
        }
    }

    /// The long name of the column.
    fn title(self, source: &str) -> String {
        match self {
            ResidualColumn::Standardized | ResidualColumn::Studentized | ResidualColumn::Deleted => {
                format!("{} Residual of {source}", self.label())
            }
            ResidualColumn::Leverage => format!("Leverage of {source}"),
            _ => format!("{} of {source}", self.label()),
        }
    }

    pub fn values(self, a: &Analysis) -> &[f64] {
        match self {
            ResidualColumn::Standardized => &a.standardized,
            ResidualColumn::Studentized => &a.studentized,
            ResidualColumn::Deleted => &a.deleted,
            ResidualColumn::Leverage => &a.leverage,
            ResidualColumn::Cook => &a.cook,
            ResidualColumn::Atkinson => &a.atkinson,
        }
    }
}

/// The residual plots, in the order of Origin's dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResidualPlot {
    /// Against the independent variable (each of them for a multiple regression).
    Independent,
    Histogram,
    /// Against the fitted values.
    Predicted,
    /// Against the row number.
    Order,
    /// Every residual against the one before it.
    Lag,
    /// The percentiles of the ordered residuals on a probability axis.
    Normal,
}

impl ResidualPlot {
    pub const ALL: [ResidualPlot; 6] = [
        ResidualPlot::Independent,
        ResidualPlot::Histogram,
        ResidualPlot::Predicted,
        ResidualPlot::Order,
        ResidualPlot::Lag,
        ResidualPlot::Normal,
    ];

    /// Origin's name.
    pub fn label(self) -> &'static str {
        match self {
            ResidualPlot::Independent => "Residual vs. Independents Plot",
            ResidualPlot::Histogram => "Histogram of the Residual Plot",
            ResidualPlot::Predicted => "Residual vs. Predicted Values Plot",
            ResidualPlot::Order => "Residual vs. the Order of the Data Plot",
            ResidualPlot::Lag => "Residual Lag Plot",
            ResidualPlot::Normal => "Normal Probability Plot of Residuals",
        }
    }
}

/// What a fit reports beyond the regular residuals. The default is nothing.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ResidualOptions {
    /// Columns beside the data.
    pub columns: Vec<ResidualColumn>,
    /// List the points whose studentized residual is beyond 2.
    pub outliers: bool,
    pub lack_of_fit: bool,
    pub r_value: bool,
    pub root_mse: bool,
    pub norm: bool,
    pub plot_type: ResidualType,
    pub plots: Vec<ResidualPlot>,
    /// One graph per plot instead of one graph with panels.
    pub separate_graphs: bool,
}

impl ResidualOptions {
    /// Whether nothing is asked for (a type or arrangement without a plot is nothing).
    pub fn is_empty(&self) -> bool {
        self.columns.is_empty()
            && !(self.outliers || self.lack_of_fit || self.r_value || self.root_mse || self.norm)
            && self.plots.is_empty()
    }

    /// Whether the leverages or the number of parameters are needed.
    fn needs_design(&self) -> bool {
        !self.columns.is_empty()
            || self.outliers
            || self.lack_of_fit
            || (!self.plots.is_empty() && self.plot_type != ResidualType::Regular)
    }
}

/// One point of the outlier list.
#[derive(Debug, Clone, PartialEq)]
pub struct Outlier {
    /// Worksheet row, counted from 1.
    pub row: usize,
    pub x: Vec<f64>,
    pub y: f64,
    pub fitted: f64,
    pub regular: f64,
    pub standardized: f64,
    pub studentized: f64,
}

/// The residual analysis that a fit made.
#[derive(Debug, Clone, PartialEq)]
pub struct ResidualOutcome {
    /// Every residual and influence measure, one entry per fitted row.
    pub analysis: Analysis,
    /// The columns beside the data.
    pub columns: Vec<(ResidualColumn, ColumnId)>,
    /// The outliers, when they were asked for and the studentized residuals are defined (empty: there are none).
    pub outliers: Option<Vec<Outlier>>,
    /// The sheet that lists them; none is made for an empty list.
    pub outlier_sheet: Option<usize>,
    pub lack_of_fit: Option<LackOfFit>,
    /// R value, Root-MSE and norm of residuals, those that were asked for.
    pub statistics: Vec<(&'static str, f64)>,
    /// The sheet of the residual plots, and their graphs.
    pub plot_sheet: Option<usize>,
    pub graphs: Vec<WindowId>,
}

/// An independent variable of the fit.
pub(super) struct Independent<'a> {
    pub name: String,
    pub units: String,
    pub values: &'a [f64],
}

/// The names that the results carry.
pub(super) struct Labels<'a> {
    pub source: &'a str,
    pub units: &'a str,
    pub model: &'a str,
}

/// The analysis of a fit before anything is written.
pub(super) struct Ready<'a> {
    options: &'a ResidualOptions,
    independents: Vec<Independent<'a>>,
    fitted: Vec<f64>,
    first_row: usize,
    out: ResidualOutcome,
}

/// Works out what `options` asks for. `report` gets a warning for everything that is not defined; `points` is what the
/// engine knows of the design (`None`: only regular residuals can be had). `first_row` is the worksheet row (from 0) of
/// the first value.
pub(super) fn prepare<'a>(
    options: &'a ResidualOptions,
    report: &mut FitReport,
    y: &[f64],
    independents: Vec<Independent<'a>>,
    points: Option<FitPoints>,
    first_row: usize,
) -> Result<Option<Ready<'a>>, FitRequestError> {
    if options.is_empty() {
        return Ok(None);
    }
    if options.needs_design() && points.is_none() {
        return Err(FitRequestError::BadOption(format!(
            "a {} fit has regular residuals only; choose no other residual type, no outliers and no lack-of-fit test",
            report.model
        )));
    }
    let points = points.unwrap_or_else(|| {
        let weights: Vec<f64> = report.fitted.iter().map(|v| if v.is_finite() { 1.0 } else { f64::NAN }).collect();
        let free = report.stats.n_points - report.stats.dof;
        FitPoints { leverage: vec![f64::NAN; weights.len()], weights, free, rank: free }
    });
    let analysis = residuals::analyse(report, y, &points);
    if options.needs_design()
        && let Some(note) = &analysis.note
    {
        report.warnings.push(note.clone());
    }
    let lack_of_fit = if options.lack_of_fit {
        let xs: Vec<&[f64]> = independents.iter().map(|x| x.values).collect();
        residuals::lack_of_fit(&xs, y, &report.fitted, &points.weights, points.free)
            .map_err(|why| report.warnings.push(why))
            .ok()
    } else {
        None
    };
    // Without studentized residuals the list would be empty, which means that there are none.
    let outliers = (options.outliers && analysis.note.is_none()).then(|| {
        residuals::outliers(&analysis)
            .into_iter()
            .map(|i| Outlier {
                row: first_row + i + 1,
                x: independents.iter().map(|x| x.values[i]).collect(),
                y: y[i],
                fitted: report.fitted[i],
                regular: analysis.regular[i],
                standardized: analysis.standardized[i],
                studentized: analysis.studentized[i],
            })
            .collect()
    });
    let s = &report.stats;
    let statistics = [
        (options.r_value, "R value", s.r_squared.sqrt()),
        (options.root_mse, "Root-MSE (SD)", s.reduced_chi_sqr.sqrt()),
        (options.norm, "Norm of residuals", s.rss.sqrt()),
    ]
    .into_iter()
    .filter_map(|(on, name, v)| on.then_some((name, v)))
    .collect();
    Ok(Some(Ready {
        options,
        independents,
        fitted: report.fitted.clone(),
        first_row,
        out: ResidualOutcome {
            analysis,
            columns: Vec::new(),
            outliers,
            outlier_sheet: None,
            lack_of_fit,
            statistics,
            plot_sheet: None,
            graphs: Vec::new(),
        },
    }))
}

impl Ready<'_> {
    /// Adds the chosen quantities to the rows of the statistics sheet: the single values before the status of the fit,
    /// the tests after its analysis of variance.
    pub fn add_rows(&self, rows: &mut Vec<(String, f64, String)>) {
        let row = |name: &str, v: f64| (name.to_string(), v, String::new());
        let at = rows.iter().position(|r| r.0 == "Iterations" || r.0 == "Status").unwrap_or(rows.len());
        rows.splice(at..at, self.out.statistics.iter().map(|(name, v)| row(name, *v)));
        let mut tests = Vec::new();
        if let Some(l) = &self.out.lack_of_fit {
            tests.extend([
                row("Lack of fit DF", l.lack_df as f64),
                row("Lack of fit sum of squares", l.lack_ss),
                row("Lack of fit mean square", l.lack_ms),
                row("Pure error DF", l.pure_df as f64),
                row("Pure error sum of squares", l.pure_ss),
                row("Pure error mean square", l.pure_ms),
                row("Lack of fit F value", l.f_value),
                row("Lack of fit Prob>F", l.prob_f),
            ]);
        }
        if let Some(o) = &self.out.outliers {
            let found: Vec<String> = o.iter().map(|o| o.row.to_string()).collect();
            let text = if found.is_empty() { String::new() } else { format!("rows {}", found.join(", ")) };
            tests.push((format!("Outliers (|studentized residual| > {OUTLIER_LIMIT})"), o.len() as f64, text));
        }
        let at = rows.iter().position(|r| r.0 == "Prob>F").map_or(rows.len(), |i| i + 1);
        rows.splice(at..at, tests);
    }
}

impl Project {
    /// Puts the chosen columns after the column at `at` of the sheet that holds the data.
    pub(super) fn add_residual_columns(
        &mut self,
        ready: &mut Ready<'_>,
        book: WindowId,
        sheet: usize,
        mut at: usize,
        labels: &Labels<'_>,
    ) {
        for &kind in &ready.options.columns {
            let id = self.new_column_id();
            let ws = &mut self.workbook_mut(book).expect("workbook exists").sheets[sheet];
            let values = kind.values(&ready.out.analysis);
            let mut all = vec![f64::NAN; ws.row_count().max(ready.first_row + values.len())];
            all[ready.first_row..ready.first_row + values.len()].copy_from_slice(values);
            let name = ws.next_short_name();
            at += 1;
            ws.columns.insert(
                at,
                Column::new(id, name, Designation::Y, ColumnData::numeric(all))
                    .with_labels(&kind.title(labels.source), "", labels.model)
                    .as_fit_result(),
            );
            ready.out.columns.push((kind, id));
        }
    }

    /// Writes the outlier list and the residual plots.
    pub(super) fn add_residual_results(
        &mut self,
        mut ready: Ready<'_>,
        book: WindowId,
        labels: &Labels<'_>,
    ) -> ResidualOutcome {
        ready.out.outlier_sheet = self.add_outlier_sheet(&ready, book, labels);
        if !ready.options.plots.is_empty() {
            self.add_residual_plots(&mut ready, book, labels);
        }
        ready.out
    }

    fn add_outlier_sheet(&mut self, ready: &Ready<'_>, book: WindowId, labels: &Labels<'_>) -> Option<usize> {
        let found = ready.out.outliers.as_ref().filter(|o| !o.is_empty())?;
        let mut ws = Worksheet::new(free_sheet_name(&self.workbook(book)?.sheets, "FitOutliers"));
        let numbers = |f: &dyn Fn(&Outlier) -> f64| ColumnData::numeric(found.iter().map(f).collect());
        sheet_column(self, &mut ws, Designation::X, "Row", "", numbers(&|o| o.row as f64));
        for (k, x) in ready.independents.iter().enumerate() {
            sheet_column(self, &mut ws, Designation::Y, &x.name, &x.units, numbers(&|o| o.x[k]));
        }
        sheet_column(self, &mut ws, Designation::Y, labels.source, labels.units, numbers(&|o| o.y));
        let fitted = format!("Fitted {}", labels.source);
        sheet_column(self, &mut ws, Designation::Y, &fitted, labels.units, numbers(&|o| o.fitted));
        sheet_column(self, &mut ws, Designation::Y, "Regular Residual", labels.units, numbers(&|o| o.regular));
        sheet_column(self, &mut ws, Designation::Y, "Standardized Residual", "", numbers(&|o| o.standardized));
        sheet_column(self, &mut ws, Designation::Y, "Studentized Residual", "", numbers(&|o| o.studentized));
        let sheets = &mut self.workbook_mut(book)?.sheets;
        sheets.push(ws);
        Some(sheets.len() - 1)
    }

    fn add_residual_plots(&mut self, ready: &mut Ready<'_>, book: WindowId, labels: &Labels<'_>) {
        let kind = ready.options.plot_type;
        let values = kind.values(&ready.out.analysis);
        let rows: Vec<usize> = (0..values.len()).filter(|&i| values[i].is_finite()).collect();
        if rows.is_empty() {
            // The reason is among the warnings of the report.
            return;
        }
        let sheets = &self.workbook(book).expect("workbook exists").sheets;
        let mut ws = Worksheet::new(free_sheet_name(sheets, "FitResidual"));
        let units = if kind == ResidualType::Regular { labels.units } else { "" };
        let residual = format!("{} Residual", kind.label());
        let y: Vec<f64> = rows.iter().map(|&i| values[i]).collect();
        let normal = residuals::normal_plot(&y);
        let mut panels = Vec::new();
        let mut column = |designation, name: &str, units: &str, data: Vec<f64>| {
            (sheet_column(self, &mut ws, designation, name, units, ColumnData::numeric(data)), axis_title(name, units))
        };
        let wants = |p| ready.options.plots.contains(&p);
        // The columns stand in the order of the dialog, every X before the residuals they share.
        let mut against = Vec::new();
        if wants(ResidualPlot::Independent) {
            for x in &ready.independents {
                let data = rows.iter().map(|&i| x.values[i]).collect();
                against.push((ResidualPlot::Independent, column(Designation::X, &x.name, &x.units, data)));
            }
        }
        if wants(ResidualPlot::Predicted) {
            let data = rows.iter().map(|&i| ready.fitted[i]).collect();
            let name = format!("Fitted {}", labels.source);
            against.push((ResidualPlot::Predicted, column(Designation::X, &name, labels.units, data)));
        }
        if wants(ResidualPlot::Order) {
            let data = rows.iter().map(|&i| (ready.first_row + i + 1) as f64).collect();
            against.push((ResidualPlot::Order, column(Designation::X, "Order of the Data", "", data)));
        }
        if wants(ResidualPlot::Lag) {
            let data = std::iter::once(f64::NAN).chain(y.iter().copied()).take(y.len()).collect();
            against.push((ResidualPlot::Lag, column(Designation::X, &format!("Previous {residual}"), units, data)));
        }
        let y = column(Designation::Y, &residual, units, y);
        for plot in ResidualPlot::ALL.into_iter().filter(|p| wants(*p)) {
            match plot {
                ResidualPlot::Histogram => panels.push(Panel {
                    plot,
                    x: None,
                    y: y.0,
                    line: None,
                    x_title: y.1.clone(),
                    y_title: "Counts".into(),
                }),
                ResidualPlot::Normal => {
                    let (lx, ly) = reference_line(&normal);
                    let x = column(Designation::X, &format!("Ordered {residual}"), units, normal.ordered.clone());
                    let p = column(Designation::Y, "Percentiles", "", normal.percent.clone());
                    let lx = column(Designation::X, "Reference Line", units, lx);
                    let ly = column(Designation::Y, "Reference Percentiles", "", ly);
                    panels.push(Panel {
                        plot,
                        x: Some(x.0),
                        y: p.0,
                        line: Some((lx.0, ly.0)),
                        x_title: y.1.clone(),
                        y_title: p.1,
                    });
                }
                _ => panels.extend(against.iter().filter(|a| a.0 == plot).map(|(_, x)| Panel {
                    plot,
                    x: Some(x.0),
                    y: y.0,
                    line: None,
                    x_title: x.1.clone(),
                    y_title: y.1.clone(),
                })),
            }
        }
        let sheets = &mut self.workbook_mut(book).expect("workbook exists").sheets;
        sheets.push(ws);
        ready.out.plot_sheet = Some(sheets.len() - 1);
        let title = format!("{} fit of {}", labels.model, labels.source);
        ready.out.graphs = if ready.options.separate_graphs {
            let several = ready.independents.len() > 1;
            let name = |p: &Panel| match p.plot {
                ResidualPlot::Independent if several => format!("{} ({})", p.plot.label(), p.x_title),
                _ => p.plot.label().to_string(),
            };
            panels.chunks(1).map(|p| self.residual_graph(p, &format!("{}, {title}", name(&p[0])))).collect()
        } else {
            vec![self.residual_graph(&panels, &format!("Residual plots, {title}"))]
        };
    }

    /// A graph with one panel per plot, up to three beside each other.
    fn residual_graph(&mut self, panels: &[Panel], title: &str) -> WindowId {
        let id = self.add_graph(Template::Scatter);
        let bars = self.add_graph(Template::Histogram);
        let bar_layer = self.graph(bars).expect("just made").layers[0].clone();
        self.remove_window(bars).expect("just made");
        let single = panels.len() == 1;
        let columns = if single { 1 } else { panels.len().div_ceil(2).clamp(2, 3) };
        let cells = panels.len().div_ceil(columns);
        let g = self.graph_mut(id).expect("just made");
        g.long_name = title.to_string();
        let base = g.layers[0].clone();
        g.layers.clear();
        if !single {
            g.page = Page::inches(4.2 * columns as f64, 3.5 * cells as f64);
        }
        for (k, panel) in panels.iter().enumerate() {
            let histogram = panel.plot == ResidualPlot::Histogram;
            let mut l = if histogram { bar_layer.clone() } else { base.clone() };
            l.legend.visible = false;
            if !single {
                let (w, h) = (1.0 / columns as f64, 1.0 / cells as f64);
                l.frame = Frame {
                    left: w * ((k % columns) as f64 + 0.22),
                    top: h * ((k / columns) as f64 + 0.07),
                    width: w * 0.70,
                    height: h * 0.70,
                };
                for a in [&mut l.x_axis, &mut l.y_axis] {
                    a.title_font = Font::new("Arial", 12.0);
                    a.tick_font = Font::new("Arial", 10.0);
                }
                l.default_symbol.size_pt = 5.0;
            }
            l.x_axis.title = Some(panel.x_title.clone());
            l.y_axis.title = Some(panel.y_title.clone());
            match panel.plot {
                ResidualPlot::Histogram => {}
                ResidualPlot::Normal => l.y_axis.scale = ScaleKind::Probability,
                ResidualPlot::Lag => {
                    l.x_axis.additional_line = Some(0.0);
                    l.y_axis.additional_line = Some(0.0);
                }
                // The line Y = 0 belongs to the X axis (Origin's Additional Lines page).
                _ => l.x_axis.additional_line = Some(0.0),
            }
            g.layers.push(l);
        }
        for (k, panel) in panels.iter().enumerate() {
            self.add_plot_xy(id, k, panel.x, panel.y, None).expect("the graph and the columns exist");
            if let Some((x, y)) = panel.line {
                self.add_plot_xy(id, k, Some(x), y, None).expect("the graph and the columns exist");
                let line = self.graph_mut(id).expect("just made").layers[k].plots.last_mut().expect("just added");
                line.kind = PlotKind::Line;
            }
        }
        id
    }
}

/// One plot of a residual graph.
struct Panel {
    plot: ResidualPlot,
    x: Option<ColumnId>,
    y: ColumnId,
    /// The reference line of the normal probability plot.
    line: Option<(ColumnId, ColumnId)>,
    x_title: String,
    y_title: String,
}

fn axis_title(name: &str, units: &str) -> String {
    if units.is_empty() { name.to_string() } else { format!("{name} ({units})") }
}

/// The ends of the reference line: the normal distribution with the mean and standard deviation of the residuals, from
/// half the percentile of the first point to 100 minus that, the ends of the Probability Plot tool.
fn reference_line(p: &NormalPlot) -> (Vec<f64>, Vec<f64>) {
    let n = p.ordered.len() as f64;
    let mean = p.ordered.iter().sum::<f64>() / n;
    let sd = (p.ordered.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n - 1.0)).sqrt();
    let z = argos_calc::standard_quantile(argos_calc::Family::Normal, 1.0, p.percent[0] / 200.0);
    let ends = if sd > 0.0 && z.is_finite() { vec![mean + sd * z, mean - sd * z] } else { vec![f64::NAN; 2] };
    (ends, vec![p.percent[0] / 2.0, 100.0 - p.percent[0] / 2.0])
}
