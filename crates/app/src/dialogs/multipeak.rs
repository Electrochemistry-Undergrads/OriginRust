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
use argos_core::graph::{Font, LineStyle, PlotKind, TextLabel, table_text};
use argos_core::worksheet::Worksheet;
use argos_plot::Rect;
use argos_plot::scene::ObjectKind;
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
/// The least space between a results table and the edge of the page, in points.
const PAGE_MARGIN: f64 = 2.0;
/// The most characters of the fitted data's name a results table shows; a longer name is cut in its middle.
const SOURCE_CHARS: usize = 24;
/// The four headings after the first cell of a results table on the graph.
const TABLE_HEADINGS: [&str; 4] = ["Center", "Height", "FWHM", "Area"];

/// The first cell of a results table names the fitted data: the workbook, sheet and short name of its
/// Y column, as `[Book1]Sheet1!B`, so that a refit of the same data replaces its table and a fit of
/// another plot on the layer gets one of its own (T128). A long name, as imported files give, is cut in the
/// middle so that the table stays narrow; the column's number then keeps it apart from a name that is cut
/// to the same text.
fn source_name(project: &Project, y: ColumnId) -> String {
    let Some((b, s, c)) = project.locate(y) else { return String::new() };
    let name: Vec<char> = format!("[{}]{}!{}", b.name, s.name, c.short_name).chars().collect();
    if name.len() <= SOURCE_CHARS {
        return name.into_iter().collect();
    }
    let tail = (SOURCE_CHARS - 3) / 2;
    let head: String = name[..SOURCE_CHARS - 3 - tail].iter().collect();
    let tail: String = name[name.len() - tail..].iter().collect();
    format!("{head}...{tail} ({})", y.0)
}

/// The header row of a results table of `source`.
fn table_header(source: &str) -> Vec<String> {
    std::iter::once(source).chain(TABLE_HEADINGS).map(|s| s.replace(['\t', '\n'], " ")).collect()
}

/// The results table of a multi-peak fit for the graph: a header row, then a row per peak with the
/// centre, height, FWHM and area of the result sheet's `Fit center`, `Fit height`, `Fit FWHM` and `Fit
/// area` columns. [`listed`] cuts it to the rows that are shown. `None` when the sheet has no such column. Non-finite values show as `--`.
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
    for row in 0..rows {
        let mut line = vec![(row + 1).to_string()];
        line.extend(columns.iter().map(|c| c.get(row).map_or("--".to_string(), |v| shown(*v))));
        cells.push(line);
    }
    Some(cells)
}

/// A results table with at most `peaks` of its peaks; a last row `+N` counts the rest, which are in the result
/// sheet.
fn listed(all: &[Vec<String>], peaks: usize) -> Vec<Vec<String>> {
    let rows = all.len().saturating_sub(1);
    let mut cells = all[..all.len().min(peaks + 1)].to_vec();
    if rows > peaks {
        let mut rest = vec![String::new(); TABLE_HEADINGS.len() + 1];
        rest[0] = format!("+{}", rows - peaks);
        cells.push(rest);
    }
    cells
}

/// Whether a label is a results table of a multi-peak fit, whatever its source. One whose headings or columns the
/// user edited is the user's own table from then on.
fn is_results_table(label: &TextLabel) -> bool {
    label.table
        && label.cells().first().is_some_and(|row| {
            row.len() == TABLE_HEADINGS.len() + 1 && row[1..].iter().map(String::as_str).eq(TABLE_HEADINGS)
        })
}

fn overlaps(a: Rect, b: Rect) -> bool {
    a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
}

/// The part of the page that results tables may take.
#[derive(Clone, Copy)]
struct Page {
    width: f64,
    height: f64,
}

impl Page {
    /// With a little slack, as a table moved to the edge may miss it by rounding.
    fn holds(self, r: Rect) -> bool {
        let m = PAGE_MARGIN - 1e-3;
        r.x >= m && r.y >= m && r.x + r.w <= self.width - m && r.y + r.h <= self.height - m
    }

    /// `x` moved so that a table `w` wide from there is inside the page (at its left edge if it is too wide).
    fn clamp_x(self, x: f64, w: f64) -> f64 {
        x.min(self.width - PAGE_MARGIN - w).max(PAGE_MARGIN)
    }

    /// A place inside the page for a table of the size of `table` that touches none of `tables` and `legends`:
    /// first at the top or below one of them, at each of the wanted `xs`, then beside them.
    fn free_place(
        self,
        table: Rect,
        xs: &[f64],
        top: f64,
        tables: &[Rect],
        legends: &[Rect],
        gap: f64,
    ) -> Option<Rect> {
        let taken = || tables.iter().chain(legends).copied();
        let xs = xs.iter().copied().chain(taken().map(|r| r.x + r.w + gap)).chain([self.width]);
        xs.map(|x| self.clamp_x(x, table.w)).find_map(|x| {
            let mut ys: Vec<f64> = taken().map(|r| r.y + r.h + gap).filter(|y| *y > top).collect();
            ys.sort_by(f64::total_cmp);
            std::iter::once(top)
                .chain(ys)
                .map(|y| Rect { x, y, ..table })
                .find(|r| self.holds(*r) && !taken().any(|t| overlaps(*r, t)))
        })
    }
}

/// A results table of the graph: its layer, its number among the layer's labels and its box on the page.
type TableBox = (usize, usize, Rect);

/// The new places of the results tables `others` that a table grown from `old` to `new` would cover: below it
/// where the page has room, otherwise beside it, and off the user's own tables `fixed`, which never move. `None`
/// when one of them has no place, or when the table would grow over one of `fixed`.
fn make_room(
    page: Page,
    old: Rect,
    new: Rect,
    others: &[TableBox],
    fixed: &[Rect],
    legends: &[Rect],
    gap: f64,
) -> Option<Vec<TableBox>> {
    if fixed.iter().any(|r| overlaps(new, *r) && !overlaps(old, *r)) {
        return None;
    }
    let mut order: Vec<&TableBox> = others.iter().collect();
    order.sort_by(|a, b| a.2.y.total_cmp(&b.2.y));
    // The tables that have their place: where each was, and where it is now.
    let mut placed = vec![(old, new)];
    let mut moved = Vec::new();
    for &&(layer, label, r) in &order {
        let mut now = r;
        // Tables that the user laid on one another stay so.
        if placed.iter().any(|(was, is)| overlaps(*is, r) && !overlaps(*was, r)) {
            let tables: Vec<Rect> = placed.iter().map(|(_, is)| *is).chain(fixed.iter().copied()).collect();
            now = page
                .free_place(r, &[r.x], r.y, &tables, legends, gap)
                .or_else(|| page.free_place(r, &[r.x], r.y, &tables, &[], gap))
                .or_else(|| page.free_place(r, &[r.x], PAGE_MARGIN, &tables, &[], gap))?;
            moved.push((layer, label, now));
        }
        placed.push((r, now));
    }
    Some(moved)
}

/// Puts a results table (`all`: the header and every peak) on a layer, inside the page.
///
/// The results table with the same header, of a fit of the same data, is given the new rows and keeps its place;
/// the results tables it would grow over are moved, but never a table of the user's own. Otherwise a new table
/// goes at the top left of the frame, or in the middle when the legend is there, below the tables already on the
/// graph or beside them, clear of the legends if it can be. Where the page has no room for it, it lists fewer
/// peaks, then it is set smaller.
fn put_results_table(p: &mut Project, graph: WindowId, layer: usize, all: &[Vec<String>]) {
    let most = all.len().saturating_sub(1).min(TABLE_PEAKS);
    let Some(l) = p.graph_mut(graph).and_then(|g| g.layers.get_mut(layer)) else { return };
    let same = l.labels.iter().rposition(|t| is_results_table(t) && t.cells().first() == all.first());
    // The table is laid on the graph once with all its rows, so that one drawing of the graph says how large it
    // is and where the legends and the other tables are.
    let font = Font { size_pt: TABLE_SIZE, ..l.new_label_font() };
    let trial = match same {
        Some(k) => TextLabel { text: table_text(&listed(all, most)), ..l.labels[k].clone() },
        None => TextLabel::table(&listed(all, most), 0.03, 0.03, font),
    };
    let trial_rows = trial.cells().len() as f64;
    let at = l.labels.len();
    l.labels.push(trial);
    let (Ok(scene), Ok(frames)) = (argos_plot::graph_scene(p, graph), argos_plot::layout_geometry(p, graph)) else {
        // Nothing can be measured: the table of the same data is replaced, a new one stays where it is.
        if let (Some(k), Some(l)) = (same, p.graph_mut(graph).and_then(|g| g.layers.get_mut(layer))) {
            l.labels.swap_remove(k);
        }
        return;
    };
    let Some(g) = p.graph_mut(graph) else { return };
    let page = Page { width: scene.width, height: scene.height };
    // The results tables may be moved; the other tables, the user's own or edited ones, stay where they are.
    let (mut tables, mut fixed, mut legends) = (Vec::<TableBox>::new(), Vec::<Rect>::new(), Vec::<Rect>::new());
    for o in scene.layers.iter().flat_map(|l| &l.objects) {
        match o.kind {
            ObjectKind::Label(k) => match g.layers[o.layer].labels.get(k) {
                Some(t) if is_results_table(t) => tables.push((o.layer, k, o.bounds)),
                Some(t) if t.table => fixed.push(o.bounds),
                _ => {}
            },
            ObjectKind::Legend => legends.push(o.bounds),
            _ => {}
        }
    }
    let boxed = |k: usize| tables.iter().find(|t| (t.0, t.1) == (layer, k)).map(|t| t.2);
    let (new, old) = (boxed(at), same.and_then(boxed));
    tables.retain(|t| t.0 != layer || (t.1 != at && Some(t.1) != same));
    let trial = g.layers[layer].labels.remove(at);
    let Some(frame) = frames.get(layer).map(|f| f.frame).filter(|f| f.w > 0.0 && f.h > 0.0) else {
        return put_back(&mut g.layers[layer].labels, same, trial);
    };
    let Some(new) = new else { return put_back(&mut g.layers[layer].labels, same, trial) };
    let gap = TABLE_GAP * frame.h;
    let sized = |cells: &[Vec<String>], scale: f64| Rect {
        w: new.w * scale,
        h: new.h / trial_rows * cells.len() as f64 * scale,
        ..new
    };
    let (mut moved, place, cells, scale);
    if let Some(old) = old {
        let old_rows = same.map_or(0, |k| g.layers[layer].labels[k].cells().len());
        let inside = page.holds(old);
        let x = if inside { page.clamp_x(old.x, new.w) } else { old.x };
        // Fewer peaks are listed only where the page has no room for more rows than the table had.
        let found = (1..=most).rev().find_map(|peaks| {
            let cells = listed(all, peaks);
            let r = Rect { x, y: old.y, ..sized(&cells, 1.0) };
            let fits = !inside || r.y + r.h <= page.height - PAGE_MARGIN;
            let moved = if fits { make_room(page, old, r, &tables, &fixed, &legends, gap) } else { None };
            match moved {
                Some(moved) => Some((moved, r, cells)),
                None if cells.len() <= old_rows => Some((Vec::new(), r, cells)),
                None => None,
            }
        });
        (moved, place, cells) = found.unwrap_or_else(|| (Vec::new(), old, listed(all, most)));
        scale = 1.0;
    } else {
        let others: Vec<Rect> = tables.iter().map(|t| t.2).chain(fixed).collect();
        let mut xs = [new.x, frame.x + 0.5 * frame.w];
        if legends.iter().any(|r| overlaps(*r, Rect { x: page.clamp_x(new.x, new.w), w: 0.25 * frame.w, ..new })) {
            xs.swap(0, 1);
        }
        let whole = ((page.width - 2.0 * PAGE_MARGIN) / new.w).min(1.0);
        let find = |legends: &[Rect]| {
            [1.0, 0.8, 0.65, 0.5].into_iter().find_map(|s| {
                (most.min(3)..=most).rev().find_map(|peaks| {
                    let cells = listed(all, peaks);
                    let r = page.free_place(sized(&cells, s * whole), &xs, new.y, &others, legends, gap)?;
                    Some((r, cells, s * whole))
                })
            })
        };
        (place, cells, scale) = find(&legends).or_else(|| find(&[])).unwrap_or_else(|| {
            // No room at all, as on a page full of tables: over them, but on the page where it can be.
            let cells = listed(all, most);
            let r = sized(&cells, whole);
            (Rect { x: page.clamp_x(xs[0], r.w), ..r }, cells, whole)
        });
        moved = Vec::new();
    }
    let mut label = TextLabel { text: table_text(&cells), ..trial };
    label.font.size_pt *= scale;
    let k = same.unwrap_or(at);
    put_back(&mut g.layers[layer].labels, same, label);
    if old.is_none_or(|r| (r.x, r.y) != (place.x, place.y)) {
        moved.push((layer, k, place));
    }
    // The boxes are drawn to a thousandth of a point; the rounding gives 0.03 back.
    let part = |v: f64| (v * 1e5).round() / 1e5;
    for (layer, label, r) in moved {
        let Some(f) = frames.get(layer).map(|f| f.frame).filter(|f| f.w > 0.0 && f.h > 0.0) else { continue };
        let label = &mut g.layers[layer].labels[label];
        (label.x, label.y) = (part((r.x - f.x) / f.w), part((r.y - f.y) / f.h));
    }
}

/// Puts `label` in the place of label `same`, or at the end.
fn put_back(labels: &mut Vec<TextLabel>, same: Option<usize>, label: TextLabel) {
    match same {
        Some(k) => labels[k] = label,
        None => labels.push(label),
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
        let source = source_name(doc.project(), self.y);
        doc.edit("Multiple peak fit", |p| {
            let report = p.analyze(&request)?;
            let cells = report
                .new_sheet
                .and_then(|i| p.workbook(report.book)?.sheets.get(i))
                .and_then(|sheet| results_table(sheet, &source));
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
            if let Some(cells) = cells {
                put_results_table(p, graph, layer, &cells);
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
    use crate::dialogs::table_editor::{NEW_COLS, NEW_ROWS};
    use argos_core::graph::LegendPosition;
    use argos_core::template::Template;
    use argos_core::{Column, ColumnData, Designation};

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

    /// A document with a line graph of `ys` columns of peaks.
    fn graph_of(ys: usize) -> (Document, Vec<ColumnId>, WindowId) {
        let mut doc = Document::new(Project::new());
        let (mut columns, mut graph) = (Vec::new(), WindowId(0));
        doc.apply("data", |p| {
            columns = peak_columns(p, ys);
            graph = p.plot_columns(Template::Line, &columns).unwrap();
        });
        (doc, columns, graph)
    }

    /// A results table of `source` with `n` peaks of six-digit values.
    fn wide_table(source: &str, n: usize) -> Vec<Vec<String>> {
        let row =
            |k: usize| [&k.to_string(), "1234.57", "0.000123457", "0.942478", "12345.7"].map(str::to_string).to_vec();
        std::iter::once(table_header(source)).chain((1..=n).map(row)).collect()
    }

    /// Puts the tables on layer 0 one after another, as fits do.
    fn put(doc: &mut Document, graph: WindowId, tables: &[Vec<Vec<String>>]) {
        doc.apply("tables", |p| tables.iter().for_each(|t| put_results_table(p, graph, 0, t)));
    }

    /// Checks that the results tables are on the page and not on one another, and gives their boxes.
    fn clear_tables(p: &Project, graph: WindowId) -> Vec<Rect> {
        let (width, height, table, _) = boxes(p, graph);
        for (k, a) in table.iter().enumerate() {
            assert!(inside(*a, width, height), "{a:?} on a {width} x {height} page");
            assert!(table[..k].iter().all(|b| !overlaps(*a, *b)), "tables on one another: {table:?}");
        }
        table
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
        let all = results_table(&fit_sheet(20), "src").unwrap();
        let cells = listed(&all, TABLE_PEAKS);
        assert_eq!(cells.len(), TABLE_PEAKS + 2, "header, 12 peaks and the count");
        assert_eq!(cells.last().unwrap()[0], "+8");
        put(&mut doc, graph, &[all]);
        assert_eq!(tables(doc.project(), graph), [cells]);
        let (width, height, table, _) = boxes(doc.project(), graph);
        assert_eq!(table.len(), 1);
        assert!(inside(table[0], width, height), "{:?} on a {width} x {height} page", table[0]);
    }

    #[test]
    fn a_table_goes_to_the_middle_when_the_legend_is_at_the_top_left() {
        let (mut doc, _, graph) = graph_of(1);
        let mut at = |position: LegendPosition, all: Vec<Vec<String>>| {
            doc.apply("legend", |p| {
                let l = &mut p.graph_mut(graph).unwrap().layers[0];
                l.labels.clear();
                l.legend.position = position;
            });
            put(&mut doc, graph, &[all]);
            let table = clear_tables(doc.project(), graph)[0];
            let legend = boxes(doc.project(), graph).3.unwrap();
            assert!(!overlaps(table, legend), "the table {table:?} over the legend {legend:?}");
            let l = &doc.project().graph(graph).unwrap().layers[0];
            (l.labels[0].x, l.labels[0].y, l.labels[0].font.size_pt)
        };
        let small = || vec![table_header("s"), vec!["1".to_string(); 5]];
        assert_eq!(at(LegendPosition::TopLeft, small()), (0.5, 0.03, TABLE_SIZE));
        // A legend at the bottom left leaves the top left free.
        assert_eq!(at(LegendPosition::Manual { x: 0.2, y: 0.9 }, small()), (0.03, 0.03, TABLE_SIZE));
        // Six-digit numbers: the table is moved left as far as the page needs.
        let (x, y, size) = at(LegendPosition::TopLeft, wide_table("[Book1]Sheet1!B", 2));
        assert!(x < 0.5 && y == 0.03 && size == TABLE_SIZE, "{x} {y} {size}");
    }

    #[test]
    fn a_refit_with_more_peaks_moves_the_table_below_down() {
        let (mut doc, ys, graph) = graph_of(2);
        fit_peaks(&mut doc, graph, ys[0]);
        fit_peaks(&mut doc, graph, ys[1]);
        let before = clear_tables(doc.project(), graph);
        let mut dialog = MultiPeakDialog::new(doc.project(), graph, ys[0], 0).unwrap();
        dialog.centers = vec![(3.0, 3.0), (5.0, 1.0), (7.0, 2.0)];
        dialog.fit(&mut doc).unwrap();
        let after = clear_tables(doc.project(), graph);
        assert_eq!(tables(doc.project(), graph)[0].len(), 4);
        assert_eq!((after[0].x, after[0].y), (before[0].x, before[0].y), "the refitted table keeps its place");
        assert!(after[1].y > before[1].y && (after[1].x - before[1].x).abs() < 1e-3, "{before:?} {after:?}");
        // One step, the move of the other table included.
        doc.undo();
        assert_eq!(clear_tables(doc.project(), graph), before);
    }

    #[test]
    fn a_refit_lists_fewer_peaks_when_the_page_has_no_room_for_both_tables() {
        let (mut doc, _, graph) = graph_of(1);
        put(&mut doc, graph, &[wide_table("a", 4), wide_table("b", 11), wide_table("a", 12)]);
        clear_tables(doc.project(), graph);
        let a = &tables(doc.project(), graph)[0];
        assert!(a.len() > 5 && a.len() < 13 && a.last().unwrap()[0].starts_with('+'), "{a:?}");
        // Fewer peaks again: the table shrinks, the other stays.
        put(&mut doc, graph, &[wide_table("a", 2)]);
        clear_tables(doc.project(), graph);
        assert_eq!(tables(doc.project(), graph)[0].len(), 3);
    }

    #[test]
    fn tables_of_many_peaks_stay_inside_the_page() {
        for n in 2..=4 {
            let (mut doc, _, graph) = graph_of(1);
            let all: Vec<_> = (0..n).map(|k| wide_table(&format!("[Book1]Sheet1!{k}"), 12)).collect();
            put(&mut doc, graph, &all);
            assert_eq!(clear_tables(doc.project(), graph).len(), n);
            let second = &tables(doc.project(), graph)[1];
            assert!(second.len() > 4 && second.last().unwrap()[0].starts_with('+'), "{second:?}");
        }
    }

    #[test]
    fn long_sheet_names_are_cut_and_still_tell_the_data_apart() {
        let (mut doc, ys, graph) = graph_of(1);
        let mut other = ColumnId(0);
        doc.apply("names", |p| {
            let book = p.locate(ys[0]).unwrap().0.id;
            p.workbook_mut(book).unwrap().sheets[0].name = "temperature_sweep_run3_sample_B".into();
            // A second sheet of the same book: its name differs only in the part that is cut, so that only the
            // column's number tells the two apart.
            let sheets = &mut p.workbook_mut(book).unwrap().sheets;
            sheets.push(Worksheet::new("temperature_sweep_run4_sample_B"));
            let sheet = sheets.len() - 1;
            p.add_column(book, sheet, Designation::X, ColumnData::numeric(vec![1.0, 2.0])).unwrap();
            other = p.add_column(book, sheet, Designation::Y, ColumnData::numeric(vec![1.0, 2.0])).unwrap();
        });
        let (a, b) = (source_name(doc.project(), ys[0]), source_name(doc.project(), other));
        assert!(a != b && a.starts_with("[Book1]temp") && a.contains("...") && a.contains("sample_B!B"), "{a} {b}");
        assert!(a.chars().count() <= SOURCE_CHARS + 8, "{a}");
        put(&mut doc, graph, &[wide_table(&a, 3)]);
        let table = clear_tables(doc.project(), graph)[0];
        let legend = boxes(doc.project(), graph).3.unwrap();
        assert!(!overlaps(table, legend), "the table {table:?} over the legend {legend:?}");
        fit_peaks(&mut doc, graph, ys[0]);
        assert_eq!(tables(doc.project(), graph).len(), 1, "the fit finds the table of its data");
        assert_eq!(doc.project().graph(graph).unwrap().layers[0].labels[0].font.size_pt, TABLE_SIZE);
    }

    #[test]
    fn a_table_too_wide_for_the_page_is_set_smaller() {
        let (mut doc, _, graph) = graph_of(1);
        put(&mut doc, graph, &[wide_table(&"W".repeat(60), 2)]);
        clear_tables(doc.project(), graph);
        assert!(doc.project().graph(graph).unwrap().layers[0].labels[0].font.size_pt < TABLE_SIZE);
    }

    /// Table `user` stays as it is on the graph when the fit of `y` runs, and the fit's own table, of `rows` rows,
    /// is beside or below it.
    fn fit_beside(doc: &mut Document, graph: WindowId, y: ColumnId, user: usize, rows: usize) {
        let label = |doc: &Document, k: usize| doc.project().graph(graph).unwrap().layers[0].labels[k].clone();
        let (kept, place) = (label(doc, user), boxes(doc.project(), graph).2[user]);
        fit_peaks(doc, graph, y);
        let table = clear_tables(doc.project(), graph);
        assert_eq!(table.len(), 2, "the user's table and the fit's");
        assert_eq!(label(doc, user), kept, "the user's table is left alone");
        assert_eq!(table[user], place);
        let fitted = tables(doc.project(), graph);
        assert_eq!(fitted.len(), 1);
        assert_eq!((fitted[0].len(), &fitted[0][0]), (rows, &table_header(&source_name(doc.project(), y))));
    }

    /// Graph > New Table with the cells `rows` by `columns`, at `y` of the frame.
    fn new_grid(doc: &mut Document, graph: WindowId, rows: usize, columns: usize, y: f64) {
        doc.apply("new table", |p| {
            let l = &mut p.graph_mut(graph).unwrap().layers[0];
            let font = l.new_label_font();
            l.labels.push(TextLabel::table(&vec![vec![String::new(); columns]; rows], 0.1, y, font));
        });
    }

    #[test]
    fn a_new_fit_leaves_a_results_table_with_an_edited_heading_or_column_alone_and_does_not_cover_it() {
        let edits: [fn(&mut Vec<Vec<String>>); 2] =
            [|cells| cells[0][1] = "Position".into(), |cells| cells.iter_mut().for_each(|row| row.truncate(4))];
        for edit in edits {
            let (mut doc, ys, graph) = graph_of(1);
            fit_peaks(&mut doc, graph, ys[0]);
            doc.apply("edit", |p| {
                let label = &mut p.graph_mut(graph).unwrap().layers[0].labels[0];
                let mut cells = label.cells();
                edit(&mut cells);
                label.text = table_text(&cells);
            });
            fit_beside(&mut doc, graph, ys[0], 0, 3);
        }
    }

    #[test]
    fn a_fit_does_not_cover_a_table_of_the_users_own() {
        let (mut doc, ys, graph) = graph_of(1);
        new_grid(&mut doc, graph, NEW_ROWS, NEW_COLS, 0.1);
        fit_beside(&mut doc, graph, ys[0], 0, 3);
    }

    #[test]
    fn a_refit_with_more_peaks_neither_moves_nor_covers_a_table_of_the_users_own() {
        let (mut doc, ys, graph) = graph_of(1);
        let source = source_name(doc.project(), ys[0]);
        put(&mut doc, graph, &[wide_table(&source, 2)]);
        new_grid(&mut doc, graph, 3, 3, 0.35);
        let before = clear_tables(doc.project(), graph);
        put(&mut doc, graph, &[wide_table(&source, 12)]);
        let after = clear_tables(doc.project(), graph);
        assert_eq!(after[1], before[1], "the user's table stays");
        assert_eq!((after[0].x, after[0].y), (before[0].x, before[0].y), "the refitted table keeps its place");
        let cells = &tables(doc.project(), graph)[0];
        assert!(cells.last().unwrap()[0].starts_with('+'), "it lists the peaks it has room for: {cells:?}");
    }

    #[test]
    fn a_results_table_that_makes_room_does_not_go_onto_a_table_of_the_users_own() {
        let (mut doc, _, graph) = graph_of(1);
        put(&mut doc, graph, &[wide_table("a", 2), wide_table("b", 2)]);
        // Below the second table, where that one would go.
        new_grid(&mut doc, graph, 2, 2, 0.38);
        let before = clear_tables(doc.project(), graph);
        put(&mut doc, graph, &[wide_table("a", 4)]);
        let after = clear_tables(doc.project(), graph);
        assert_eq!(after[2], before[2], "the user's table stays");
        assert_ne!(after[1], before[1], "the other results table makes room");
        assert_eq!(tables(doc.project(), graph)[0].len(), 5);
    }
}
