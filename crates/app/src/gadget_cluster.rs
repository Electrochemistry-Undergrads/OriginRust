//! The Cluster gadget's window and numbers (T146, measured against Origin 2026-12-11).
//!
//! Origin's gadget draws a yellow rectangle on the graph (no label, no right-click menu unless a Preferences
//! box is ticked) and shows its numbers in a window of its own, "Cluster Gadget: Editing Inner Points - All
//! Plots": a table of the Y values of the points inside the rectangle (or outside, on the Outer Points tab),
//! one row per plot and one for all plots, with buttons that copy those points, mask or unmask them and write
//! the table to the `[Cluster]RegionStats` sheet.

use crate::actions::{Action, DataEdit};
use crate::buttons::{PushButton as _, push};
use crate::gadget::{GadgetOp, Integrator};
use argos_core::graph::{Coords, PlotKind, Stack};
use argos_core::{ColumnData, ColumnId, DataCell, Designation, Project, WindowId};
use eframe::egui;

/// The workbook and sheet the report goes to (Origin's `[Cluster]RegionStats`).
pub const CLUSTER_BOOK: &str = "Cluster";
pub const CLUSTER_SHEET: &str = "RegionStats";
/// The report's columns: the first two are text.
pub const CLUSTER_COLUMNS: [&str; 9] =
    ["Region", "Data", "N", "Sum (Y)", "Mean (Y)", "Median (Y)", "SD (Y)", "Minimum (Y)", "Maximum (Y)"];

/// One point of a plot found by the rectangle: its 0-based worksheet row and its numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub row: usize,
    pub x: f64,
    pub y: f64,
}

/// The points of one plot that the rectangle takes.
#[derive(Clone, Debug, PartialEq)]
pub struct PlotHits {
    pub plot: usize,
    /// The Input Legend column: the long name of the Y column (its short name when it has none).
    pub legend: String,
    pub y_column: ColumnId,
    pub hits: Vec<Hit>,
}

/// N, sum, mean, median, SD (n - 1), minimum and maximum of some Y values. With no value N is 0 and the rest
/// is NaN (Origin shows "--"); the SD of one value is NaN too.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stats {
    pub n: usize,
    pub sum: f64,
    pub mean: f64,
    pub median: f64,
    pub sd: f64,
    pub min: f64,
    pub max: f64,
}

pub fn stats(values: &[f64]) -> Stats {
    let n = values.len();
    if n == 0 {
        let nan = f64::NAN;
        return Stats { n, sum: nan, mean: nan, median: nan, sd: nan, min: nan, max: nan };
    }
    let sum: f64 = values.iter().sum();
    let mean = sum / n as f64;
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let median = if n % 2 == 1 { sorted[n / 2] } else { (sorted[n / 2 - 1] + sorted[n / 2]) / 2.0 };
    let sd = if n > 1 {
        (values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n as f64 - 1.0)).sqrt()
    } else {
        f64::NAN
    };
    Stats { n, sum, mean, median, sd, min: sorted[0], max: sorted[n - 1] }
}

/// The table's rows: one per plot, then "All Plots" over all of their points.
pub fn table(found: &[PlotHits]) -> Vec<(String, Stats)> {
    let mut rows: Vec<(String, Stats)> =
        found.iter().map(|p| (p.legend.clone(), stats(&p.hits.iter().map(|h| h.y).collect::<Vec<_>>()))).collect();
    let all: Vec<f64> = found.iter().flat_map(|p| p.hits.iter().map(|h| h.y)).collect();
    rows.push(("All Plots".to_string(), stats(&all)));
    rows
}

impl Integrator {
    /// The points of every visible plot of the gadget's layer that the rectangle takes (its edges included):
    /// those inside, or with `outer` the others. Rows outside the Y column's data range, masked or filtered out (the
    /// graph's slicer too) are not seen, except with `masked`, which looks at the masked rows only (what Unmask Data
    /// Points works on). X is the value the point is drawn at. The rectangle is compared with the values before the
    /// offsets of a stacked layer, but whether a point is seen is decided where it is drawn, offset included.
    pub fn cluster_hits(&self, project: &Project, graph: WindowId, outer: bool, masked: bool) -> Vec<PlotHits> {
        let Some(g) = project.graph(graph) else { return Vec::new() };
        let Some(layer) = g.layers.get(self.layer) else { return Vec::new() };
        // The layer's geometry as it is drawn: linked, reversed and log axes and axis breaks count as the window draws them.
        let geometry = argos_plot::layout_geometry(project, graph).unwrap_or_default();
        let Some(geom) = geometry.get(self.layer) else { return Vec::new() };
        let places = argos_plot::stack_places(project, graph, self.layer).unwrap_or_default();
        let lifts = argos_core::stack::cumulative_add(project, layer);
        let (xl, xh) = (self.x0.min(self.x1), self.x0.max(self.x1));
        let (yl, yh) = (self.y0.min(self.y1), self.y0.max(self.y1));
        let mut out = Vec::new();
        for (i, p) in layer.plots.iter().enumerate() {
            // A hidden plot is not seen: its points are neither counted nor changed.
            if !p.visible {
                continue;
            }
            let Some(col) = project.column(p.y) else { continue };
            let Some(y) = col.numeric() else { continue };
            let Some(x) = argos_plot::region::plot_drawn_x(project, layer, p) else { continue };
            let mut filters = project.plot_row_filters(p);
            filters.extend(g.slicer_filter_in(project, self.layer, i, p.y));
            let place = places.get(i).copied().unwrap_or_default();
            let shift = argos_plot::waterfall_shift(project, graph, self.layer, &place, geom);
            let lift = |r: usize| lifts.get(i).and_then(|l| l.as_ref()).and_then(|l| l.get(r)).copied().unwrap_or(0.0);
            let (start, end) = argos_core::stack::row_range(p, x.len().min(y.len()));
            // Set As Begin / Set As End of the Y column (T87): the rows outside it are not drawn, so not counted.
            let (start, end) = col.data_range.map_or((start, end), |r| r.clip(start, end));
            let masked_in = |id: Option<ColumnId>, r: usize| {
                id.and_then(|id| project.column(id)).and_then(|c| c.active_mask()).is_some_and(|m| m.contains(&r))
            };
            let hits = (start..end)
                .filter(|&r| filters.iter().all(|f| f.passes(r)))
                .filter(|&r| {
                    let m = masked_in(Some(p.y), r) || masked_in(p.x, r);
                    m == masked
                })
                .filter(|&r| x[r].is_finite() && y[r].is_finite())
                // A point the layer does not draw (beyond a fixed limit, a value a log axis rejects, outside the frame)
                // is not seen either.
                .filter(|&r| drawn(geom, shift, place.x(x[r]), place.y(y[r] + lift(r))))
                .filter(|&r| {
                    let inside = x[r] >= xl && x[r] <= xh && y[r] >= yl && y[r] <= yh;
                    inside != outer
                })
                .map(|r| Hit { row: r, x: x[r], y: y[r] })
                .collect();
            let legend = if col.long_name.is_empty() { col.short_name.clone() } else { col.long_name.clone() };
            out.push(PlotHits { plot: i, legend, y_column: p.y, hits });
        }
        out
    }
}

/// Whether the layer draws the point (x, y), moved by `shift` on the page (a waterfall): its place is finite and inside
/// the area the curves are clipped to (the frame, for a waterfall the whole layer), edges included.
fn drawn(geom: &argos_plot::LayerGeometry, shift: (f64, f64), x: f64, y: f64) -> bool {
    const EDGE: f64 = 1e-6;
    let (px, py) = geom.data_to_page(x, y);
    let (px, py) = (px + shift.0, py + shift.1);
    let f = geom.clip;
    px.is_finite()
        && py.is_finite()
        && px >= f.x - EDGE
        && px <= f.x + f.w + EDGE
        && py >= f.y - EDGE
        && py <= f.y + f.h + EDGE
}

/// Why Clear Data and Delete Worksheet Rows cannot work on these points, if so: their places on the screen are not
/// those of the values in the worksheet, so the user would lose other points than the ones the rectangle surrounds.
/// The same rules as Delete Data in Region.
pub fn removal_refusal(layer: &argos_core::graph::Layer, found: &[PlotHits]) -> Option<&'static str> {
    if layer.stack != Stack::None {
        return Some("Does not work on a stacked layer: its points are drawn at offset places");
    }
    if !matches!(layer.coords, Coords::Cartesian) {
        return Some("Works on Cartesian layers only");
    }
    let other = |p: &argos_core::graph::Plot| {
        p.stat.is_some() || !matches!(p.kind, PlotKind::Line | PlotKind::Scatter | PlotKind::LineSymbol)
    };
    let hit = |h: &PlotHits| !h.hits.is_empty() && layer.plots.get(h.plot).is_none_or(other);
    found.iter().any(hit).then_some("Only points of line, scatter and line-and-symbol plots can be removed")
}

/// What Copy Data puts on the clipboard: a line per point, its 1-based worksheet row and its Y value in full
/// precision, separated by a tab (every plot's points, one after the other).
pub fn copy_text(found: &[PlotHits]) -> String {
    let mut text = String::new();
    for h in found.iter().flat_map(|p| &p.hits) {
        text.push_str(&format!("{}\t{}\n", h.row + 1, argos_core::format::format_general(h.y, 14)));
    }
    text
}

/// The cells Mask or Unmask Data Points works on: the Y cell of each point.
pub fn cells(found: &[PlotHits]) -> Vec<DataCell> {
    found.iter().flat_map(|p| p.hits.iter().map(|h| DataCell::new(p.y_column, h.row))).collect()
}

/// What the Result Log gets for one report: the region, then a column per row of the table.
pub fn log_lines(region: &str, rows: &[(String, Stats)]) -> Vec<String> {
    let g = |v: f64| argos_core::format::format_general(v, 6);
    let mut lines = vec![region.to_string()];
    for (name, s) in rows {
        lines.push(format!("Input Legend\t{name}"));
        lines.push(format!("N\t{}", s.n));
        for (label, v) in [
            ("Sum (Y)", s.sum),
            ("Mean (Y)", s.mean),
            ("Median (Y)", s.median),
            ("SD (Y)", s.sd),
            ("Minimum (Y)", s.min),
            ("Maximum (Y)", s.max),
        ] {
            lines.push(format!("{label}\t{}", g(v)));
        }
    }
    lines
}

/// Appends the table to the `[Cluster]RegionStats` sheet (made the first time): a row per table row, the region
/// name ("Inner Points" or "Outer Points") first. Returns the workbook.
pub fn write_report(p: &mut Project, region: &str, rows: &[(String, Stats)]) -> WindowId {
    let existing = p.workbooks().find(|b| b.long_name == CLUSTER_BOOK).map(|b| b.id);
    let book = match existing {
        Some(book) => book,
        None => {
            let book = p.add_workbook(CLUSTER_BOOK);
            if let Some(s) = p.workbook_mut(book).and_then(|b| b.sheets.first_mut()) {
                s.name = CLUSTER_SHEET.to_string();
            }
            for (k, name) in CLUSTER_COLUMNS.iter().enumerate() {
                let data = if k < 2 { ColumnData::text(Vec::new()) } else { ColumnData::numeric(Vec::new()) };
                if let Ok(id) = p.add_column(book, 0, if k == 0 { Designation::X } else { Designation::Y }, data)
                    && let Some(c) = p.column_mut(id)
                {
                    c.long_name = (*name).to_string();
                }
            }
            book
        }
    };
    let ids: Vec<ColumnId> = p
        .workbook(book)
        .and_then(|b| b.sheets.first())
        .map(|s| s.columns.iter().map(|c| c.id).collect())
        .unwrap_or_default();
    for (legend, s) in rows {
        let numbers = [s.n as f64, s.sum, s.mean, s.median, s.sd, s.min, s.max];
        for (k, id) in ids.iter().enumerate() {
            let Some(c) = p.column_mut(*id) else { continue };
            if k < 2 {
                let mut v = c.text().map(<[String]>::to_vec).unwrap_or_default();
                v.push(if k == 0 { region.to_string() } else { legend.clone() });
                c.data = ColumnData::text(v);
            } else {
                let mut v = c.numeric().map(<[f64]>::to_vec).unwrap_or_default();
                v.push(numbers[k - 2]);
                c.data = ColumnData::numeric(v);
            }
        }
    }
    book
}

/// The Outer Points tab is selected: kept in the gadget's `absolute` flag, which no other gadget but Integrate
/// reads.
pub fn is_outer(g: &Integrator) -> bool {
    g.absolute
}

/// "Inner Points" or "Outer Points".
pub fn region(g: &Integrator) -> &'static str {
    if is_outer(g) { "Outer Points" } else { "Inner Points" }
}

/// The window's title.
pub fn title(g: &Integrator) -> String {
    format!("Cluster Gadget: Editing {} - All Plots", region(g))
}

/// The Cluster Gadget window: the menus Edit, Data and Settings, the Inner/Outer Points tabs and the table (shown
/// once the rectangle has moved from where it opened; Reset ROI Position puts it back there).
pub fn window(ctx: &egui::Context, graph: WindowId, g: &mut Integrator, project: &Project, actions: &mut Vec<Action>) {
    let key = egui::Id::new(("cluster_origin", graph.0));
    let rect = [g.x0, g.x1, g.y0, g.y1];
    let origin = ctx.data_mut(|d| d.get_temp::<[f64; 4]>(key)).unwrap_or(rect);
    ctx.data_mut(|d| d.insert_temp(key, origin));
    let mut open = true;
    let mut copy = false;
    let mut mask = None;
    let mut output = false;
    let mut reset = false;
    let mut clear = false;
    let mut delete = false;
    let mut outer = g.absolute;
    let found_now = g.cluster_hits(project, graph, outer, false);
    // Clear Data and Delete Worksheet Rows work on the points the table counts, only when there are
    // some and only where the worksheet values are what is drawn.
    let any = found_now.iter().any(|p| !p.hits.is_empty());
    let layer = project.graph(graph).and_then(|p| p.layers.get(g.layer));
    let refusal = layer.and_then(|l| removal_refusal(l, &found_now));
    let removal = |ui: &mut egui::Ui, name: &str| {
        let response = ui.add_enabled(any && refusal.is_none(), push(egui::Button::new(name)));
        response.on_disabled_hover_text(refusal.unwrap_or("There are no points to remove")).clicked()
    };
    egui::Window::new(title(g))
        .id(egui::Id::new(("cluster_window", graph.0)))
        .open(&mut open)
        .collapsible(false)
        .default_pos([20.0, 60.0])
        .default_width(430.0)
        .show(ctx, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button("Edit", |ui| {
                    ui.add_enabled(false, push(egui::Button::new("Undo")));
                    copy |= ui.push_button("Copy Data").clicked();
                    clear |= removal(ui, "Clear Data");
                    delete |= removal(ui, "Delete Worksheet Rows");
                    if ui.push_button("Mask Data Points").clicked() {
                        mask = Some(true);
                    }
                    if ui.push_button("Unmask Data Points").clicked() {
                        mask = Some(false);
                    }
                    ui.add_enabled(false, push(egui::Button::new("Create Categories")));
                });
                ui.menu_button("Data", |ui| {
                    ui.add_enabled(false, push(egui::Button::new("Show Locked Analysis Plot(s)")));
                    ui.separator();
                    ui.radio_value(&mut outer, false, "Inner Points");
                    ui.radio_value(&mut outer, true, "Outer Points");
                });
                ui.menu_button("Settings", |ui| {
                    reset |= ui.push_button("Reset ROI Position").clicked();
                    ui.add_enabled(false, push(egui::Button::new("Preferences...")));
                });
            });
            ui.horizontal(|ui| {
                output |= ui.push_button("Output Statistics Report").clicked();
                copy |= ui.push_button("Copy Data").clicked();
                if ui.push_button("Mask Data Points").clicked() {
                    mask = Some(true);
                }
                if ui.push_button("Unmask Data Points").clicked() {
                    mask = Some(false);
                }
            });
            ui.horizontal(|ui| {
                ui.selectable_value(&mut outer, false, "Inner Points");
                ui.selectable_value(&mut outer, true, "Outer Points");
            });
            if rect == origin {
                ui.label("Move the ROI box to start computation.");
                return;
            }
            let rows = table(&found_now);
            let cell = |v: f64| if v.is_finite() { argos_core::format::format_general(v, 6) } else { "--".to_string() };
            egui::ScrollArea::horizontal().show(ui, |ui| {
                egui::Grid::new(("cluster_table", graph.0)).striped(true).show(ui, |ui| {
                    for head in [
                        "Input Legend",
                        "N",
                        "Sum (Y)",
                        "Mean (Y)",
                        "Median (Y)",
                        "SD (Y)",
                        "Minimum (Y)",
                        "Maximum (Y)",
                    ] {
                        ui.strong(head);
                    }
                    ui.end_row();
                    for (name, s) in &rows {
                        ui.label(name);
                        ui.label(s.n.to_string());
                        for v in [s.sum, s.mean, s.median, s.sd, s.min, s.max] {
                            ui.label(cell(v));
                        }
                        ui.end_row();
                    }
                });
            });
        });
    g.absolute = outer;
    if copy {
        ctx.copy_text(copy_text(&found_now));
    }
    if let Some(masked) = mask {
        // Unmask looks at the masked rows, which the table does not count.
        let found = g.cluster_hits(project, graph, outer, !masked);
        let cells = cells(&found);
        if !cells.is_empty() {
            actions.push(Action::DataEdit(DataEdit::Mask { cells, masked }));
        }
    }
    if clear || delete {
        let cells = cells(&found_now);
        if !cells.is_empty() {
            let edit = if clear { DataEdit::Clear { cells } } else { DataEdit::DeleteRows { cells } };
            actions.push(Action::DataEdit(edit));
        }
    }
    if output {
        actions.push(Action::Gadget { graph, op: GadgetOp::NewOutput });
    }
    if reset {
        [g.x0, g.x1, g.y0, g.y1] = origin;
    }
    if !open {
        actions.push(Action::Gadget { graph, op: GadgetOp::Close });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_statistics_match_what_origin_showed() {
        // The Y values Origin's gadget took in (rows 7 and 13 to 19 of 0.2 (x - 10)^2 + sin 2x), relative 1e-12.
        let y = [
            2.7906073556949,
            2.5625584504796,
            3.4709057883079,
            4.0119683759071,
            7.7514266812417,
            10.32908268612,
            11.808221146557,
            16.496368578709,
        ];
        let s = stats(&y);
        assert_eq!(s.n, 8);
        for (got, want) in [
            (s.sum, 59.221139063017),
            (s.mean, 7.4026423828772),
            (s.median, 5.8816975285744),
            (s.sd, 5.1052240210845),
            (s.min, 2.5625584504796),
            (s.max, 16.496368578709),
        ] {
            assert!((got - want).abs() <= 1e-10 * want.abs(), "{got} vs {want}");
        }
        let none = stats(&[]);
        assert_eq!(none.n, 0);
        assert!(none.sum.is_nan() && none.max.is_nan());
        assert!(stats(&[2.0]).sd.is_nan());
    }
}
