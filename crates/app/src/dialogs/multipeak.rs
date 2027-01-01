//! Analysis > Peaks and Baseline > Multiple Peak Fit (Origin's `nlfitpeaks`): choose the peak
//! function for the active data plot, then pick the peak centres on the graph with the Data Reader
//! (double-click or Enter, as Origin's Get Points dialog), then Fit: the peaks are fitted together
//! with a constant offset `y0`, the results go to a sheet as the Peak Analyzer's do, and each fitted
//! peak and their sum are drawn on the graph, with a table of the results beside them. One undo step.

use super::frame::{DialogButton, button_row};
use crate::buttons::{PushButton as _, push};
use crate::reader;
use argos_core::analysis::{
    AnalysisError, ChainBaseline, ChainOptions, FitBaseline, PeakChainSpec, PeakFitSpec, PeakShape, Report, Request,
    RowRange, Tool,
};
use argos_core::color::Color;
use argos_core::graph::{LegendPosition, LineStyle, PlotKind, TextLabel, table_text};
use argos_core::worksheet::Worksheet;
use eframe::egui;

/// The colour of the fitted curve: the first curve colour of the fit tools (`fitting.rs`).
const FIT_RED: Color = Color::rgb(220, 30, 30);
/// The colours of the single peaks: the other curve colours of the fit tools.
const PEAK_COLORS: [Color; 3] = [Color::rgb(30, 80, 220), Color::rgb(0, 150, 70), Color::rgb(235, 140, 0)];
use argos_core::{ColumnId, Document, Project, WindowId};

/// The header row of the results table on the graph (T128).
const TABLE_HEADER: [&str; 5] = ["Peak", "Center", "Height", "FWHM", "Area"];

/// The results table of a multi-peak fit for the graph: a header row and one row per peak, with the
/// centre, height, FWHM and area of the result sheet's `Fit center`, `Fit height`, `Fit FWHM` and
/// `Fit area` columns. `None` when the sheet has no such column. Non-finite values show as `--`.
fn results_table(sheet: &Worksheet) -> Option<Vec<Vec<String>>> {
    fn numbers<'a>(sheet: &'a Worksheet, name: &str) -> Option<&'a [f64]> {
        sheet.columns.iter().find(|c| c.long_name == name)?.numeric()
    }
    let columns = [
        numbers(sheet, "Fit center")?,
        numbers(sheet, "Fit height")?,
        numbers(sheet, "Fit FWHM")?,
        numbers(sheet, "Fit area")?,
    ];
    let rows = columns[0].len();
    let shown = |v: f64| if v.is_finite() { argos_core::format::format_general(v, 6) } else { "--".to_string() };
    let mut cells = vec![TABLE_HEADER.iter().map(|s| s.to_string()).collect::<Vec<_>>()];
    for row in 0..rows {
        let mut line = vec![(row + 1).to_string()];
        line.extend(columns.iter().map(|c| c.get(row).map_or("--".to_string(), |v| shown(*v))));
        cells.push(line);
    }
    Some(cells)
}

/// Whether a label is a results table of a multi-peak fit (its header row is [`TABLE_HEADER`]).
fn is_results_table(label: &TextLabel) -> bool {
    label.table && label.cells().first().is_some_and(|row| row.iter().map(String::as_str).eq(TABLE_HEADER))
}

/// Puts the results table on a layer: the newest results table of the layer gets the new cells (it
/// keeps its place and its edits are lost only in its numbers), otherwise a new table goes at the top
/// of the frame, on the right of a legend that is at the top left and on the left of one at the top
/// right.
fn put_results_table(l: &mut argos_core::graph::Layer, cells: &[Vec<String>]) {
    let font = l.new_label_font();
    let left = l.legend.visible && matches!(l.legend.position, LegendPosition::TopRight);
    let x = if left { 0.03 } else { 0.5 };
    match l.labels.iter_mut().rev().find(|t| is_results_table(t)) {
        Some(t) => t.text = table_text(cells),
        None => l.labels.push(TextLabel::table(cells, x, 0.03, font)),
    }
}

/// What the window asks of the application after a frame.
pub enum MultiPeakOutcome {
    Open,
    /// Cancelled or closed: the Data Reader goes off again.
    Closed,
    /// The peak function is chosen: show the graph and turn its Data Reader on.
    StartPicking,
    /// The fit ran.
    Done(Box<Report>),
}

pub struct MultiPeakDialog {
    pub graph: WindowId,
    pub layer: usize,
    pub plot: usize,
    y: ColumnId,
    x: Option<ColumnId>,
    label: String,
    shape: PeakShape,
    /// False while the first window (input and peak function) is open; true in Get Points.
    pub picking: bool,
    /// The picked centres (X, Y), in picking order.
    pub centers: Vec<(f64, f64)>,
    problem: Option<String>,
    /// Where the Get Points window was drawn, so a double-click on it does not pick.
    pub window_rect: Option<egui::Rect>,
}

impl MultiPeakDialog {
    /// The window for the plot of `y` in `graph`, preferring `layer`.
    pub fn new(project: &Project, graph: WindowId, y: ColumnId, layer: usize) -> Option<Self> {
        let g = project.graph(graph)?;
        let found = |l: usize| g.layers.get(l)?.plots.iter().position(|p| p.y == y).map(|i| (l, i));
        let (layer, plot) = found(layer).or_else(|| (0..g.layers.len()).find_map(found))?;
        let x = g.layers[layer].plots[plot].x;
        let col = project.column(y)?;
        Some(MultiPeakDialog {
            graph,
            layer,
            plot,
            y,
            x,
            label: format!("{} of {}", col.display_name(), g.title()),
            shape: PeakShape::Gauss,
            picking: false,
            centers: Vec::new(),
            problem: None,
            window_rect: None,
        })
    }

    /// Picks the Data Reader's point as a centre when it is a point of this plot. True when added.
    pub fn pick(&mut self, project: &Project, p: reader::Point) -> bool {
        if !self.picking || p.layer != self.layer || p.plot != self.plot {
            return false;
        }
        let Some((x, y)) = crate::gadget::plot_xy(project, self.graph, p.layer, p.plot) else { return false };
        let (Some(&cx), Some(&cy)) = (x.get(p.row), y.get(p.row)) else { return false };
        if !cx.is_finite() || self.centers.iter().any(|(c, _)| *c == cx) {
            return false;
        }
        self.centers.push((cx, cy));
        true
    }

    fn request(&self) -> Request {
        Request {
            columns: vec![self.y],
            rows: RowRange::All,
            tool: Tool::PeakChain(PeakChainSpec {
                chain: ChainOptions { baseline: ChainBaseline::None, ..ChainOptions::default() },
                integrate: false,
                fit: Some(PeakFitSpec { peak_curves: true, ..PeakFitSpec::of(self.shape, FitBaseline::Constant) }),
                centers: self.centers.iter().map(|c| c.0).collect(),
                regions: Vec::new(),
                integral: Default::default(),
            }),
        }
    }

    /// Runs the fit and draws the fitted curve on the graph, as one undo step.
    fn fit(&self, doc: &mut Document) -> Result<Report, String> {
        let request = self.request();
        let (graph, layer, x) = (self.graph, self.layer, self.x);
        doc.edit("Multiple peak fit", |p| {
            let report = p.analyze(&request)?;
            let cells = report.new_sheet.and_then(|i| p.workbook(report.book)?.sheets.get(i)).and_then(results_table);
            let named = |prefix: &str| -> Vec<ColumnId> {
                report
                    .new_columns
                    .iter()
                    .copied()
                    .filter(|c| p.column(*c).is_some_and(|c| c.long_name.starts_with(prefix)))
                    .collect()
            };
            // Each peak first, then the sum on top in red, as the curves of the fit tools (ADR 0006).
            let curves: Vec<(ColumnId, Color, f64)> = named("Peak ")
                .into_iter()
                .filter(|c| !named("Peak fit of").contains(c))
                .enumerate()
                .map(|(k, c)| (c, PEAK_COLORS[k % PEAK_COLORS.len()], 1.0))
                .chain(named("Peak fit of").into_iter().map(|c| (c, FIT_RED, 1.5)))
                .collect();
            for (column, color, min_width) in curves {
                p.add_plot_xy(graph, layer, x, column, None).map_err(|e| AnalysisError::BadOption(e.to_string()))?;
                if let Some(l) = p.graph_mut(graph).and_then(|g| g.layers.get_mut(layer)) {
                    let width = l.default_line.width_pt.max(min_width);
                    if let Some(plot) = l.plots.last_mut() {
                        plot.kind = PlotKind::Line;
                        plot.line = LineStyle::solid(color, width);
                        plot.symbol.color = color;
                        plot.auto_color = false;
                    }
                }
            }
            // The results table goes beside the legend (the left corner when the legend is at the top
            // right). A table of an earlier fit on this layer is given the new numbers instead of a
            // second table, so that repeated fits do not pile tables up.
            if let (Some(cells), Some(l)) = (cells, p.graph_mut(graph).and_then(|g| g.layers.get_mut(layer))) {
                put_results_table(l, &cells);
            }
            Ok::<_, AnalysisError>(report)
        })
        .map_err(|e| e.to_string())
    }

    pub fn show(&mut self, ctx: &egui::Context, doc: &mut Document) -> MultiPeakOutcome {
        if doc.project().graph(self.graph).is_none() || doc.project().column(self.y).is_none() {
            return MultiPeakOutcome::Closed;
        }
        let mut open = true;
        let mut outcome = MultiPeakOutcome::Open;
        if !self.picking {
            let mut pressed = None;
            egui::Window::new("Multiple Peak Fit")
                .id(egui::Id::new("multi_peak_setup"))
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    egui::Grid::new("multi_peak_grid").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                        ui.label("Input");
                        ui.label(&self.label);
                        ui.end_row();
                        ui.label("Peak Function");
                        egui::ComboBox::from_id_salt("multi_peak_shape").selected_text(self.shape.name()).show_ui(
                            ui,
                            |ui| {
                                super::peak_results::shape_items(ui, |ui, s| {
                                    ui.selectable_value(&mut self.shape, s, s.name());
                                });
                            },
                        );
                        ui.end_row();
                    });
                    ui.add_enabled(false, egui::Checkbox::new(&mut false, "Use Peak Marker"));
                    ui.weak("OK shows the graph: pick the peak centres there.");
                    ui.add_space(6.0);
                    pressed = button_row(ui, false);
                });
            match pressed {
                Some(DialogButton::Ok) => {
                    self.picking = true;
                    outcome = MultiPeakOutcome::StartPicking;
                }
                Some(DialogButton::Cancel) => return MultiPeakOutcome::Closed,
                _ => {}
            }
        } else {
            let mut fit = false;
            let mut cancel = false;
            let response = egui::Window::new("Get Points")
                .id(egui::Id::new("multi_peak_points"))
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label("Click a data point, then double-click it or press Enter to pick a peak centre.");
                    ui.label(format!("Peak centres picked: {}", self.centers.len()));
                    if !self.centers.is_empty() {
                        egui::Grid::new("multi_peak_list").striped(true).num_columns(3).show(ui, |ui| {
                            ui.strong("Peak");
                            ui.strong("X");
                            ui.strong("Y");
                            ui.end_row();
                            for (i, (x, y)) in self.centers.iter().enumerate() {
                                ui.label(format!("{}", i + 1));
                                ui.label(format!("{x}"));
                                ui.label(format!("{y}"));
                                ui.end_row();
                            }
                        });
                    }
                    if let Some(p) = &self.problem {
                        ui.colored_label(egui::Color32::from_rgb(170, 30, 30), p);
                    }
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.add_enabled(!self.centers.is_empty(), push(egui::Button::new("Remove Last"))).clicked() {
                            self.centers.pop();
                        }
                        if ui.add_enabled(!self.centers.is_empty(), push(egui::Button::new("Fit"))).clicked() {
                            fit = true;
                        }
                        ui.add_enabled(false, push(egui::Button::new("Open NLFit")));
                        if ui.push_button("Cancel").clicked() {
                            cancel = true;
                        }
                    });
                });
            self.window_rect = response.map(|r| r.response.rect);
            if cancel {
                return MultiPeakOutcome::Closed;
            }
            if fit {
                match self.fit(doc) {
                    Ok(report) => return MultiPeakOutcome::Done(Box::new(report)),
                    Err(e) => self.problem = Some(e),
                }
            }
        }
        if open { outcome } else { MultiPeakOutcome::Closed }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use argos_core::graph::Layer;
    use argos_core::template::Template;

    fn layer() -> Layer {
        Template::Line.new_graph(WindowId(1), "G").layers.remove(0)
    }

    fn cells(centre: f64) -> Vec<Vec<String>> {
        vec![
            TABLE_HEADER.iter().map(|s| s.to_string()).collect(),
            vec!["1".into(), format!("{centre}"), "2".into(), "0.5".into(), "1.3".into()],
        ]
    }

    #[test]
    fn a_sheet_without_the_fit_columns_gives_no_table() {
        let mut sheet = Worksheet::new("Results");
        sheet.columns.push(argos_core::Column::new(
            ColumnId(1),
            "A",
            argos_core::Designation::Y,
            argos_core::ColumnData::numeric(vec![3.0]),
        ));
        assert_eq!(results_table(&sheet), None);
    }

    #[test]
    fn a_second_fit_replaces_the_table_and_a_handmade_table_stays() {
        let mut l = layer();
        put_results_table(&mut l, &cells(3.0));
        put_results_table(&mut l, &cells(7.0));
        let tables: Vec<_> = l.labels.iter().filter(|t| t.table).collect();
        assert_eq!(tables.len(), 1);
        assert_eq!(tables[0].cells()[1][1], "7");
        let other = TextLabel::table(&[vec!["a".into(), "b".into()]], 0.1, 0.1, l.new_label_font());
        l.labels.push(other);
        put_results_table(&mut l, &cells(9.0));
        assert_eq!(l.labels.iter().filter(|t| t.table).count(), 2);
        assert_eq!(l.labels.iter().filter(|t| is_results_table(t)).count(), 1);
    }
}
