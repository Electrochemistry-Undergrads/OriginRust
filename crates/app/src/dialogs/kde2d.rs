//! Plot > Statistics > 2D Kernel Density... (T782; `docs/spec/graphing.md`, section 38): the settings of Origin's
//! `plot_kde2` dialog, and the same settings on the Density tab of Plot Details.

use crate::buttons::PushButton as _;
use argos_calc::kde2d::{Kde2dDensity, Kde2dMethod, MAX_GRID_2D, MIN_GRID_2D, extent_2d};
use argos_core::graph::{FieldKind, Layer};
use argos_core::kde2d::{Kde2dPoints, Kde2dStyle};
use argos_core::project::ProjectError;
use argos_core::{Column, ColumnId, Project, WindowId};
use eframe::egui::{self, DragValue};

/// What the settings show about the data: the number of points and the automatic grid range.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kde2dData {
    pub points: usize,
    pub x: (f64, f64),
    pub y: (f64, f64),
}

impl Kde2dData {
    /// `None` without two numeric columns that have a value in the same row. Masked cells do not count.
    pub fn new(project: &Project, x: ColumnId, y: ColumnId) -> Option<Self> {
        let numbers = |id| project.column(id).and_then(Column::numeric_unmasked);
        let (xs, ys) = (numbers(x)?, numbers(y)?);
        let (a, b): (Vec<f64>, Vec<f64>) =
            xs.iter().zip(ys.iter()).filter(|(x, y)| x.is_finite() && y.is_finite()).map(|(x, y)| (*x, *y)).unzip();
        (!a.is_empty()).then(|| Kde2dData { points: a.len(), x: extent_2d(&a), y: extent_2d(&b) })
    }

    /// Why the grid range has no area, if it has none.
    fn problem(&self, s: &Kde2dStyle) -> Option<&'static str> {
        let upside_down = |lo: Option<f64>, hi: Option<f64>, auto: (f64, f64)| {
            let (lo, hi) = (lo.unwrap_or(auto.0), hi.unwrap_or(auto.1));
            lo.partial_cmp(&hi) != Some(std::cmp::Ordering::Less)
        };
        if upside_down(s.x_min, s.x_max, self.x) {
            Some("X Minimum must be below X Maximum.")
        } else if upside_down(s.y_min, s.y_max, self.y) {
            Some("Y Minimum must be below Y Maximum.")
        } else {
            None
        }
    }
}

fn method_name(m: Kde2dMethod) -> &'static str {
    match m {
        Kde2dMethod::Bivariate => "Bivariate Kernel Density Estimator",
        Kde2dMethod::RuleOfThumb => "Rule of Thumb",
    }
}

fn density_name(d: Kde2dDensity) -> &'static str {
    match d {
        Kde2dDensity::Exact => "Exact Estimation",
        Kde2dDensity::Binned => "Binned Approximate Estimation",
    }
}

/// One end of the grid range: its number and Auto, as in Origin's dialog.
fn range_row(ui: &mut egui::Ui, name: &str, v: &mut Option<f64>, auto: f64, span: f64) {
    let label = ui.label(name);
    ui.horizontal(|ui| {
        let mut shown = v.unwrap_or(auto);
        let speed = if span > 0.0 && span.is_finite() { span / 200.0 } else { 0.01 };
        let field =
            ui.add_enabled(v.is_some(), DragValue::new(&mut shown).speed(speed).max_decimals(10)).labelled_by(label.id);
        if field.changed() {
            *v = Some(shown);
        }
        let mut on = v.is_none();
        if ui.checkbox(&mut on, "Auto").changed() {
            *v = (!on).then_some(auto);
        }
    });
    ui.end_row();
}

/// The settings that the window and Plot Details share. Returns why they cannot be used, if they cannot.
fn settings(ui: &mut egui::Ui, s: &mut Kde2dStyle, data: &Kde2dData) -> Option<&'static str> {
    egui::Grid::new("kde2d_settings").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
        let label = ui.label("Bandwidth Method");
        egui::ComboBox::from_id_salt("kde2d_method")
            .width(250.0)
            .selected_text(method_name(s.method))
            .show_ui(ui, |ui| {
                for m in [Kde2dMethod::Bivariate, Kde2dMethod::RuleOfThumb] {
                    ui.selectable_value(&mut s.method, m, method_name(m));
                }
            })
            .response
            .labelled_by(label.id);
        ui.end_row();
        let label = ui.label("Density Method");
        egui::ComboBox::from_id_salt("kde2d_density")
            .width(250.0)
            .selected_text(density_name(s.density))
            .show_ui(ui, |ui| {
                for d in [Kde2dDensity::Exact, Kde2dDensity::Binned] {
                    ui.selectable_value(&mut s.density, d, density_name(d));
                }
            })
            .response
            .labelled_by(label.id)
            .on_hover_text("The binned estimate is faster for many points.");
        ui.end_row();
        let label = ui.label("Number of Grid Points in X/Y");
        ui.add(DragValue::new(&mut s.grid).range(MIN_GRID_2D as u32..=MAX_GRID_2D as u32).speed(0.2))
            .labelled_by(label.id);
        ui.end_row();
        let label = ui.label("Number of Points to Display");
        ui.horizontal(|ui| {
            let mut all = s.points == Kde2dPoints::All;
            let most = u32::try_from(data.points).unwrap_or(u32::MAX);
            let mut n = if let Kde2dPoints::Lowest(n) = s.points { n } else { most };
            let field = ui.add_enabled(!all, DragValue::new(&mut n).range(0..=most).speed(0.2)).labelled_by(label.id);
            if field.changed() {
                s.points = Kde2dPoints::Lowest(n);
            }
            if ui.checkbox(&mut all, "All").changed() {
                s.points = if all { Kde2dPoints::All } else { Kde2dPoints::default() };
            }
        });
        ui.end_row();
        ui.label("");
        let interpolate = egui::Checkbox::new(&mut s.interpolate, "Interpolate Density Points");
        ui.add_enabled(matches!(s.points, Kde2dPoints::Lowest(1..)), interpolate)
            .on_hover_text("Rank the points by the density read from the grid (faster for many points).");
        ui.end_row();
    });
    ui.weak(format!("The first N (N <= {}) lowest density points will be displayed.", data.points));
    ui.add_space(4.0);
    ui.strong("Grid Range");
    egui::Grid::new("kde2d_range").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
        let (sx, sy) = (data.x.1 - data.x.0, data.y.1 - data.y.0);
        range_row(ui, "X Minimum", &mut s.x_min, data.x.0, sx);
        range_row(ui, "X Maximum", &mut s.x_max, data.x.1, sx);
        range_row(ui, "Y Minimum", &mut s.y_min, data.y.0, sy);
        range_row(ui, "Y Maximum", &mut s.y_max, data.y.1, sy);
    });
    ui.horizontal(|ui| {
        ui.label("Plot Type");
        for (kind, name) in [(FieldKind::Contour, "Contour"), (FieldKind::Cells, "Image")] {
            if ui.radio(s.kind == kind, name).clicked() && s.kind != kind {
                s.set_kind(kind);
            }
        }
    });
    let problem = data.problem(s);
    if let Some(text) = problem {
        ui.colored_label(ui.visuals().error_fg_color, text);
    }
    problem
}

/// The Density tab of Plot Details for plot `p` of `layer`. Settings that cannot be used (a grid range without an area)
/// wait in `draft`, and the plot keeps its last good ones.
pub fn details_tab(
    ui: &mut egui::Ui,
    layer: &mut Layer,
    p: usize,
    data: Option<Kde2dData>,
    draft: &mut Option<Kde2dStyle>,
) {
    let Some(data) = data else {
        ui.weak("The plot's columns have no numbers.");
        return;
    };
    let Some(style) = &mut layer.plots[p].decor.kde2d else {
        ui.weak("This plot was saved by an earlier version of Argos and keeps its look. Its points are a plot of their own.");
        let use_settings = ui.push_button("Use Settings");
        if use_settings
            .on_hover_text("The density plot takes over the points and its look follows the settings.")
            .clicked()
        {
            layer.give_kde2d_settings(p);
        }
        return;
    };
    let mut s = draft.unwrap_or(*style);
    let problem = settings(ui, &mut s, &data);
    ui.add_space(4.0);
    ui.checkbox(&mut s.fourth_root, "Color by the 4th root of the density");
    ui.checkbox(&mut s.scale, "Color Scale");
    if problem.is_some() {
        *draft = Some(s);
    } else {
        *draft = None;
        *style = s;
    }
}

pub enum Kde2dOutcome {
    Open,
    Closed,
    Make,
}

/// The window that Plot > Statistics > 2D Kernel Density... opens.
pub struct Kde2dDialog {
    pub y: ColumnId,
    /// The input as shown: the short names of the X and the Y column.
    range: String,
    data: Kde2dData,
    pub style: Kde2dStyle,
    /// Density Estimation Data: also put the density into a new matrix book.
    pub matrix: bool,
}

impl Kde2dDialog {
    /// The window for the Y columns `ys`; the error says why there is no density.
    pub fn new(project: &Project, ys: &[ColumnId]) -> Result<Self, ProjectError> {
        let (x, y) = project.kde2d_columns(ys)?;
        let style = Kde2dStyle::default();
        match project.check_kde2d(x, y, &style) {
            // Another grid may meet the points: the window can set it.
            Ok(()) | Err(ProjectError::Kde2dEmpty(_)) => {}
            Err(e) => return Err(e),
        }
        let data = Kde2dData::new(project, x, y).ok_or(ProjectError::Kde2dColumns)?;
        let name = |id| project.locate(id).map_or_else(String::new, |(_, _, c)| c.short_name.clone());
        let book = project.locate(y).map_or_else(String::new, |(b, _, _)| b.name.clone());
        let range = format!("[{book}]({},{})", name(x), name(y));
        Ok(Kde2dDialog { y, range, data, style, matrix: false })
    }

    pub fn show(&mut self, ctx: &egui::Context) -> Kde2dOutcome {
        let mut open = true;
        let mut outcome = Kde2dOutcome::Open;
        egui::Window::new("Plotting: plot_kde2")
            .id(egui::Id::new("kde2d"))
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Input");
                    ui.label(&self.range);
                });
                ui.separator();
                let problem = settings(ui, &mut self.style, &self.data);
                ui.checkbox(&mut self.matrix, "Density Estimation Data in a new matrix book");
                ui.separator();
                ui.horizontal(|ui| {
                    ui.add_enabled_ui(problem.is_none(), |ui| {
                        if ui.push_button("OK").clicked()
                            || (problem.is_none() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                        {
                            outcome = Kde2dOutcome::Make;
                        }
                    });
                    if ui.push_button("Cancel").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        outcome = Kde2dOutcome::Closed;
                    }
                });
            });
        if open { outcome } else { Kde2dOutcome::Closed }
    }

    /// Makes the graph and, if asked for, the matrix book.
    pub fn make(&self, project: &mut Project) -> Result<WindowId, ProjectError> {
        let graph = project.plot_kde2d_with(&[self.y], self.style)?;
        if self.matrix {
            argos_plot::kde2d_matrix(project, graph, 0, 0)?;
        }
        Ok(graph)
    }
}
