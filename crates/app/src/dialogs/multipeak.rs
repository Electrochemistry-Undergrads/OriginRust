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
use argos_core::graph::{Font, LegendPosition, LineStyle, PlotKind, TextLabel, table_text};
use argos_core::worksheet::Worksheet;
use eframe::egui;

/// The colour of the fitted curve: the first curve colour of the fit tools (`fitting.rs`).
const FIT_RED: Color = Color::rgb(220, 30, 30);
/// The colours of the single peaks: the other curve colours of the fit tools.
const PEAK_COLORS: [Color; 3] = [Color::rgb(30, 80, 220), Color::rgb(0, 150, 70), Color::rgb(235, 140, 0)];
use argos_core::{ColumnId, Document, Project, WindowId};

/// The font size of a results table on the graph, in points: small enough for the table, with six-digit
/// numbers, to stay beside a legend at the top right of a stock graph (T128).
const TABLE_SIZE: f64 = 14.0;
/// The most peaks a results table on the graph lists; the rest are named by a last row `+N` (T128).
const TABLE_PEAKS: usize = 12;
/// The space between two results tables of a layer, as a fraction of the frame height.
const TABLE_GAP: f64 = 0.02;
/// The four headings after the first cell of a results table on the graph.
const TABLE_HEADINGS: [&str; 4] = ["Center", "Height", "FWHM", "Area"];

/// The first cell of a results table names the fitted data: the workbook, sheet and short name of its
/// Y column, as `[Book1]Sheet1!B`, so that a refit of the same data replaces its table and a fit of
/// another plot on the layer gets one of its own (T128).
fn source_name(project: &Project, y: ColumnId) -> String {
    project.locate(y).map_or_else(String::new, |(b, s, c)| format!("[{}]{}!{}", b.name, s.name, c.short_name))
}

/// The header row of a results table of `source`.
fn table_header(source: &str) -> Vec<String> {
    std::iter::once(source).chain(TABLE_HEADINGS).map(|s| s.replace(['\t', '\n'], " ")).collect()
}

/// The results table of a multi-peak fit for the graph: a header row, then a row per peak with the
/// centre, height, FWHM and area of the result sheet's `Fit center`, `Fit height`, `Fit FWHM` and `Fit
/// area` columns. After [`TABLE_PEAKS`] peaks a last row `+N` counts the rest, which are in the result
/// sheet. `None` when the sheet has no such column. Non-finite values show as `--`.
fn results_table(sheet: &Worksheet, source: &str) -> Option<Vec<Vec<String>>> {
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
    let mut cells = vec![table_header(source)];
    for row in 0..rows.min(TABLE_PEAKS) {
        let mut line = vec![(row + 1).to_string()];
        line.extend(columns.iter().map(|c| c.get(row).map_or("--".to_string(), |v| shown(*v))));
        cells.push(line);
    }
    if rows > TABLE_PEAKS {
        cells.push(vec![
            format!("+{}", rows - TABLE_PEAKS),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
        ]);
    }
    Some(cells)
}

/// Whether a label is a results table of a multi-peak fit, whatever its source.
fn is_results_table(label: &TextLabel) -> bool {
    label.table
        && label.cells().first().is_some_and(|row| {
            row.len() == TABLE_HEADINGS.len() + 1 && row[1..].iter().map(String::as_str).eq(TABLE_HEADINGS)
        })
}

/// Puts the results table of `source` on a layer. The results table of the same source is given the new
/// cells and keeps its place (a repeated fit of the same data); otherwise a new table goes at the top left
/// of the frame, or in the middle when the legend is at the top left, below the results tables already on
/// the layer. `page_height` is the page's height in points, which the frame's fractions are of.
fn put_results_table(l: &mut argos_core::graph::Layer, page_height: f64, source: &str, cells: &[Vec<String>]) {
    if let Some(t) =
        l.labels.iter_mut().rev().find(|t| is_results_table(t) && t.cells().first() == Some(&table_header(source)))
    {
        t.text = table_text(cells);
        return;
    }
    let legend_left = l.legend.visible
        && match l.legend.position {
            LegendPosition::TopLeft => true,
            LegendPosition::ManualTopLeft { x, .. } | LegendPosition::Manual { x, .. } => x < 0.5,
            _ => false,
        };
    let frame_height = (l.frame.height * page_height).max(1.0);
    let y = l.labels.iter().filter(|t| is_results_table(t)).fold(0.03_f64, |y, t| {
        let bottom = t.font.size_pt * 1.6 * t.cells().len() as f64 / frame_height;
        y.max(t.y + bottom + TABLE_GAP)
    });
    let font = Font { size_pt: TABLE_SIZE, ..l.new_label_font() };
    let x = if legend_left { 0.5 } else { 0.03 };
    l.labels.push(TextLabel::table(cells, x, y, font));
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
        let source = source_name(doc.project(), self.y);
        doc.edit("Multiple peak fit", |p| {
            let report = p.analyze(&request)?;
            let cells = report
                .new_sheet
                .and_then(|i| p.workbook(report.book)?.sheets.get(i))
                .and_then(|sheet| results_table(sheet, &source));
            let page_height = p.graph(graph).map_or(0.0, |g| g.page.height_pt);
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
            // The results table of these data is given the new numbers (a repeated fit), or a table of its own.
            if let (Some(cells), Some(l)) = (cells, p.graph_mut(graph).and_then(|g| g.layers.get_mut(layer))) {
                put_results_table(l, page_height, &source, &cells);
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
    use argos_core::graph::LegendPosition;
    use argos_core::template::Template;
    use argos_core::{Column, ColumnData, Designation};
    use argos_plot::Rect;
    use argos_plot::scene::ObjectKind;

    /// An X column and `ys` Y columns of two Gauss peaks (centres 3 and 7) on an offset of 1, the k-th
    /// one raised by k.
    fn peak_columns(p: &mut Project, ys: usize) -> Vec<ColumnId> {
        let b = p.add_workbook("");
        let xs: Vec<f64> = (0..=100).map(|i| i as f64 * 0.1).collect();
        p.add_column(b, 0, Designation::X, ColumnData::numeric(xs.clone())).unwrap();
        (0..ys)
            .map(|k| {
                let values = xs
                    .iter()
                    .map(|x| {
                        1.0 + k as f64
                            + 2.0 * (-(x - 3.0).powi(2) / (2.0 * 0.16)).exp()
                            + (-(x - 7.0).powi(2) / (2.0 * 0.25)).exp()
                    })
                    .collect();
                p.add_column(b, 0, Designation::Y, ColumnData::numeric(values)).unwrap()
            })
            .collect()
    }

    /// The Multiple Peak Fit of the peaks of `y` on its plot in `graph`, with the centres 3 and 7.
    fn fit_peaks(doc: &mut Document, graph: WindowId, y: ColumnId) {
        let mut dialog = MultiPeakDialog::new(doc.project(), graph, y, 0).expect("a plot of y");
        dialog.centers = vec![(3.0, 3.0), (7.0, 2.0)];
        dialog.fit(doc).expect("the fit");
    }

    /// The results tables of layer 0 of `graph`, as their cells.
    fn tables(p: &Project, graph: WindowId) -> Vec<Vec<Vec<String>>> {
        let layer = &p.graph(graph).unwrap().layers[0];
        layer.labels.iter().filter(|t| is_results_table(t)).map(TextLabel::cells).collect()
    }

    /// The page size and the boxes of the results tables and of the legend of layer 0 in the scene.
    fn boxes(p: &Project, graph: WindowId) -> (f64, f64, Vec<Rect>, Option<Rect>) {
        let scene = argos_plot::graph_scene(p, graph).unwrap();
        let layer = &p.graph(graph).unwrap().layers[0];
        let objects = &scene.layers[0].objects;
        let table =
            |o: &&argos_plot::scene::SceneObject| matches!(o.kind, ObjectKind::Label(k) if layer.labels[k].table);
        let tables = objects.iter().filter(table).map(|o| o.bounds).collect();
        let legend = objects.iter().find(|o| o.kind == ObjectKind::Legend).map(|o| o.bounds);
        (scene.width, scene.height, tables, legend)
    }

    fn overlaps(a: Rect, b: Rect) -> bool {
        a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
    }

    fn inside(r: Rect, width: f64, height: f64) -> bool {
        r.x >= 0.0 && r.y >= 0.0 && r.x + r.w <= width && r.y + r.h <= height
    }

    /// A results sheet of `n` peaks with the four fit columns.
    fn fit_sheet(n: usize) -> Worksheet {
        let mut sheet = Worksheet::new("Results");
        for (id, name) in [(1, "Fit center"), (2, "Fit height"), (3, "Fit FWHM"), (4, "Fit area")] {
            let mut c = Column::new(
                ColumnId(id),
                "A",
                Designation::Y,
                ColumnData::numeric((0..n).map(|i| i as f64 + 0.5).collect()),
            );
            c.long_name = name.to_string();
            sheet.columns.push(c);
        }
        sheet
    }

    #[test]
    fn a_sheet_without_the_fit_columns_gives_no_table() {
        let mut sheet = Worksheet::new("Results");
        sheet.columns.push(Column::new(ColumnId(1), "A", Designation::Y, ColumnData::numeric(vec![3.0])));
        assert_eq!(results_table(&sheet, "[Book1]Sheet1!A"), None);
    }

    #[test]
    fn a_fit_puts_its_table_on_the_graph_and_the_table_sits_inside_the_page_beside_the_legend() {
        let mut doc = Document::new(Project::new());
        let (mut ys, mut graph) = (Vec::new(), WindowId(0));
        doc.apply("data", |p| {
            ys = peak_columns(p, 1);
            graph = p.plot_columns(Template::Line, &ys).unwrap();
        });
        fit_peaks(&mut doc, graph, ys[0]);
        let source = source_name(doc.project(), ys[0]);
        assert_eq!(tables(doc.project(), graph).len(), 1);
        assert_eq!(tables(doc.project(), graph)[0][0][0], source);
        let (width, height, table, legend) = boxes(doc.project(), graph);
        let legend = legend.expect("the stock graph has a legend");
        assert_eq!(table.len(), 1);
        assert!(inside(table[0], width, height), "{:?} on a {width} x {height} page", table[0]);
        assert!(!overlaps(table[0], legend), "the table {:?} over the legend {legend:?}", table[0]);
    }

    #[test]
    fn a_refit_of_the_same_data_keeps_one_table_and_a_fit_of_another_plot_gets_its_own() {
        let mut doc = Document::new(Project::new());
        let (mut ys, mut graph) = (Vec::new(), WindowId(0));
        doc.apply("data", |p| {
            ys = peak_columns(p, 2);
            graph = p.plot_columns(Template::Line, &ys).unwrap();
        });
        assert_eq!(doc.project().graph(graph).unwrap().layers[0].plots.len(), 2, "two data plots on one layer");
        fit_peaks(&mut doc, graph, ys[0]);
        fit_peaks(&mut doc, graph, ys[0]);
        assert_eq!(tables(doc.project(), graph).len(), 1, "a refit replaces the table of its data");
        fit_peaks(&mut doc, graph, ys[1]);
        let found = tables(doc.project(), graph);
        assert_eq!(found.len(), 2, "the other plot's fit adds its own table");
        assert_eq!(found[0][0][0], source_name(doc.project(), ys[0]));
        assert_eq!(found[1][0][0], source_name(doc.project(), ys[1]));
        let (width, height, table, _) = boxes(doc.project(), graph);
        assert_eq!(table.len(), 2);
        assert!(!overlaps(table[0], table[1]), "the two tables {table:?} on one another");
        assert!(table.iter().all(|r| inside(*r, width, height)), "{table:?} on a {width} x {height} page");
    }

    #[test]
    fn twenty_peaks_list_twelve_and_count_the_rest_inside_the_page() {
        let mut doc = Document::new(Project::new());
        let mut graph = WindowId(0);
        doc.apply("data", |p| {
            let ys = peak_columns(p, 1);
            graph = p.plot_columns(Template::Line, &ys).unwrap();
        });
        let cells = results_table(&fit_sheet(20), "src").unwrap();
        assert_eq!(cells.len(), TABLE_PEAKS + 2, "header, 12 peaks and the count");
        assert_eq!(cells.last().unwrap()[0], "+8");
        doc.apply("table", |p| {
            let g = p.graph_mut(graph).unwrap();
            let page = g.page.height_pt;
            put_results_table(&mut g.layers[0], page, "src", &cells);
        });
        let (width, height, table, _) = boxes(doc.project(), graph);
        assert_eq!(table.len(), 1);
        assert!(inside(table[0], width, height), "{:?} on a {width} x {height} page", table[0]);
    }

    #[test]
    fn a_table_goes_to_the_middle_when_the_legend_is_at_the_top_left() {
        let mut l = Template::Line.new_graph(WindowId(1), "G").layers.remove(0);
        l.legend.position = LegendPosition::TopLeft;
        let page = 590.0;
        put_results_table(&mut l, page, "src", &[vec!["a".into(), "b".into()]]);
        assert_eq!((l.labels[0].x, l.labels[0].y), (0.5, 0.03));
        assert_eq!(l.labels[0].font.size_pt, TABLE_SIZE);
    }
}
