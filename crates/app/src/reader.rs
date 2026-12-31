//! The Data Reader tool of a graph window (Origin's Tools toolbar): while it is on, the pointer
//! snaps to the nearest data point of any shown plot, a click pins that point, the Left and Right
//! arrow keys step through the rows of the pinned plot, and a label shows the plot, the row and
//! the X and Y values. A separate Data Info window reports the selected point.

use crate::gadget::plot_xy;
use argos_core::graph::{Plot, PlotKind};
use argos_core::stack::Place;
use argos_core::{ColumnId, Project, WindowId};
use argos_plot::LayerGeometry;
use eframe::egui::{self, Color32, Pos2, Rect, Stroke};

/// A data point of a graph: layer, plot and row (counted from 0).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Point {
    pub layer: usize,
    pub plot: usize,
    pub row: usize,
}

/// The session's floating report. The menu preference and the latest reading have separate lifetimes.
pub struct DataInfo {
    pub enabled: bool,
    report: Option<(WindowId, Option<Point>)>,
}

impl Default for DataInfo {
    fn default() -> Self {
        Self { enabled: true, report: None }
    }
}

impl DataInfo {
    pub fn start(&mut self, project: &Project, graph: WindowId, layer: usize) {
        self.report = Some((graph, first(project, graph, layer)));
    }

    pub fn select(&mut self, graph: WindowId, point: Point) {
        self.report = Some((graph, Some(point)));
    }

    pub fn toggle(&mut self, project: &Project, graph: WindowId, layer: usize) {
        self.enabled = !self.enabled;
        if self.enabled && self.report.is_none_or(|(source, _)| source != graph) {
            self.start(project, graph, layer);
        }
    }

    pub fn clear(&mut self) {
        self.report = None;
    }

    pub fn show(&mut self, ctx: &egui::Context, project: &Project) {
        let Some((graph, point)) = self.report else { return };
        if project.graph(graph).is_none() {
            self.clear();
            return;
        }
        if !self.enabled {
            return;
        }
        let pos = ctx.content_rect().right_top() + egui::vec2(-240.0, 145.0);
        egui::Window::new("Data Info").default_pos(pos).open(&mut self.enabled).show(ctx, |ui| {
            let Some((p, plot, x, y)) =
                point.and_then(|p| point_data(project, graph, p).map(|(plot, x, y)| (p, plot, x, y)))
            else {
                ui.label("Click a plotted point with the Data Reader.");
                return;
            };
            let Some((book, sheet, column)) = project.locate(plot.y) else { return };
            let x_column = plot.x.and_then(|id| project.column(id)).filter(|c| c.numeric().is_some());
            ui.label(format!("[{}]{}!{}", book.name, sheet.name, column.short_name));
            ui.label(format!("Row {}", p.row + 1));
            egui::Grid::new("data_info_coordinates").show(ui, |ui| {
                ui.label(x_column.map_or_else(|| "X (row)".to_owned(), |c| format!("X ({})", c.short_name)));
                ui.label(argos_core::format::format_general(x, 6));
                ui.end_row();
                ui.label(format!("Y ({})", column.short_name));
                ui.label(argos_core::format::format_general(y, 6));
                ui.end_row();
            });
        });
    }
}

fn samples<'a>(project: &'a Project, plot: &Plot) -> Option<(Option<&'a [f64]>, &'a [f64])> {
    let y = project.column(plot.y)?.numeric()?;
    let x = plot.x.and_then(|id| project.column(id)).and_then(|c| c.numeric());
    Some((x, y))
}

fn point_data(project: &Project, graph: WindowId, p: Point) -> Option<(&Plot, f64, f64)> {
    let layer = project.graph(graph)?.layers.get(p.layer)?;
    let plot = layer.plots.get(p.plot)?;
    if layer.display.hidden || !plot.visible || !project.plot_row_filters(plot).iter().all(|f| f.passes(p.row)) {
        return None;
    }
    let (x, y) = samples(project, plot)?;
    let (start, end) = argos_core::stack::row_range(plot, x.map_or(y.len(), |x| x.len().min(y.len())));
    if !(start..end).contains(&p.row) {
        return None;
    }
    let xv = x.map_or(p.row as f64 + 1.0, |x| x[p.row]);
    let yv = y[p.row];
    (xv.is_finite() && yv.is_finite()).then_some((plot, xv, yv))
}

/// The first readable row of the active layer, for the initial report.
fn first(project: &Project, graph: WindowId, layer: usize) -> Option<Point> {
    let lay = project.graph(graph)?.layers.get(layer)?;
    if lay.display.hidden {
        return None;
    }
    for (index, plot) in lay.plots.iter().enumerate().filter(|(_, p)| p.visible) {
        let Some((x, y)) = samples(project, plot) else { continue };
        let (start, end) = argos_core::stack::row_range(plot, x.map_or(y.len(), |x| x.len().min(y.len())));
        let filters = project.plot_row_filters(plot);
        if let Some(row) = (start..end)
            .find(|&r| y[r].is_finite() && x.is_none_or(|x| x[r].is_finite()) && filters.iter().all(|f| f.passes(r)))
        {
            return Some(Point { layer, plot: index, row });
        }
    }
    None
}

/// How far from the pointer, in screen points, a data point is still picked.
const SNAP: f32 = 30.0;

/// How far from a point the Data menu tools still pick it, in screen points: Origin 2016 picked up
/// to 8 to 9 pixels from the default symbol and 14 at symbol size 24 (spec 20.4, M7), about half
/// the symbol plus a margin and not below 9.
fn edit_reach(project: &Project, graph: WindowId, p: Point) -> f32 {
    let size = project
        .graph(graph)
        .and_then(|g| g.layers.get(p.layer))
        .and_then(|l| l.plots.get(p.plot))
        .map_or(0.0, |plot| plot.symbol.size_pt);
    (size as f32 / 2.0 + 2.0).max(9.0)
}

/// How far outside the frame, in page points, a point still counts as drawn (a symbol on the axis
/// limit sits on the frame edge).
const CLIP_TOLERANCE: f64 = 0.5;

/// Where a data point is on the screen, and its values.
pub fn place(
    project: &Project,
    graph: WindowId,
    geometry: &[LayerGeometry],
    to_screen: &dyn Fn((f64, f64)) -> Pos2,
    p: Point,
) -> Option<(Pos2, f64, f64)> {
    let (_, xv, yv) = point_data(project, graph, p)?;
    let geom = geometry.get(p.layer)?;
    let placement = placement(project, graph, p.layer, p.plot);
    let shift = argos_plot::waterfall_shift(project, graph, p.layer, &placement, geom);
    let lift = cumulative_add(project, graph, p.layer, p.plot).and_then(|a| a.get(p.row).copied()).unwrap_or(0.0);
    let at = to_screen(page_of(geom, &placement, shift, xv, yv + lift));
    (at.x.is_finite() && at.y.is_finite()).then_some((at, xv, yv))
}

/// Where a value of a plot is on the page: the plot's place in the stack, the layer's axes and the
/// plot's waterfall shift.
fn page_of(geom: &LayerGeometry, place: &Place, shift: (f64, f64), xv: f64, yv: f64) -> (f64, f64) {
    let (px, py) = geom.data_to_page(place.x(xv), place.y(yv));
    (px + shift.0, py + shift.1)
}

/// How far the plot of a point is moved on the page from its layer's frame: the waterfall shift of
/// its member, `(0, 0)` outside a waterfall.
pub fn shift(project: &Project, graph: WindowId, geometry: &[LayerGeometry], p: Point) -> (f64, f64) {
    let Some(geom) = geometry.get(p.layer) else { return (0.0, 0.0) };
    argos_plot::waterfall_shift(project, graph, p.layer, &placement(project, graph, p.layer, p.plot), geom)
}

/// What Cumulative stacking adds to each row of a plot's Y values when it is drawn (`None` in the
/// other modes), so a picked point is where the curve is drawn.
pub fn cumulative_add(project: &Project, graph: WindowId, layer: usize, plot: usize) -> Option<Vec<f64>> {
    let l = project.graph(graph)?.layers.get(layer)?;
    argos_core::stack::cumulative_add(project, l).get_mut(plot)?.take()
}

pub fn placement(project: &Project, graph: WindowId, layer: usize, plot: usize) -> Place {
    argos_plot::stack_places(project, graph, layer).ok().and_then(|o| o.get(plot).copied()).unwrap_or_default()
}

/// Which points of a graph a tool can pick.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Pick {
    /// The Data Reader: every shown point.
    Reader,
    /// The Data menu tools (Mask, Move, Remove Bad): the points the graph draws, of line, scatter and
    /// line + symbol plots of rectangular layers. Not picked: layers with Show Elements Data off,
    /// rows that Skip Points leaves without a symbol, masked points that Hide Masked Points does not
    /// draw, and points the frame clips (outside the axis range).
    Edit,
}

/// Calls `f` with the screen position and the point of every point of the graph that `pick` allows.
fn each_point(
    project: &Project,
    graph: WindowId,
    geometry: &[LayerGeometry],
    to_screen: &dyn Fn((f64, f64)) -> Pos2,
    pick: Pick,
    mut f: impl FnMut(Pos2, Point),
) {
    let Some(g) = project.graph(graph) else { return };
    for (li, layer) in g.layers.iter().enumerate() {
        if layer.display.hidden {
            continue;
        }
        let Some(geom) = geometry.get(li) else { continue };
        if pick == Pick::Edit && (geom.polar.is_some() || geom.ternary.is_some() || !layer.display.show_data) {
            continue;
        }
        // Data outside the clip rectangle is not drawn; with Clip Data to Frame off it is.
        let clip = geom.clip;
        let clipped = |(px, py): (f64, f64)| {
            pick == Pick::Edit
                && layer.display.clip_data
                && !(px >= clip.x - CLIP_TOLERANCE
                    && px <= clip.x + clip.w + CLIP_TOLERANCE
                    && py >= clip.y - CLIP_TOLERANCE
                    && py <= clip.y + clip.h + CLIP_TOLERANCE)
        };
        for (pi, plot) in layer.plots.iter().enumerate() {
            if !plot.visible {
                continue;
            }
            if pick == Pick::Edit && !matches!(plot.kind, PlotKind::Line | PlotKind::Scatter | PlotKind::LineSymbol) {
                continue;
            }
            let Some((x, y)) = plot_xy(project, graph, li, pi) else { continue };
            let filters = project.plot_row_filters(plot);
            let (start, end) = argos_core::stack::row_range(plot, x.len().min(y.len()));
            let placement = placement(project, graph, li, pi);
            let lift = cumulative_add(project, graph, li, pi);
            let shift = argos_plot::waterfall_shift(project, graph, li, &placement, geom);
            let hidden = if pick == Pick::Edit && project.hide_masked {
                project.column(plot.y).and_then(|c| c.active_mask())
            } else {
                None
            };
            // Skip Points draws a symbol on every n-th shown row (missing values count), from the first.
            let every = if pick == Pick::Edit && plot.kind.supports_skip_points() {
                plot.symbol.every.max(1) as usize
            } else {
                1
            };
            let mut shown = 0_usize;
            for (row, (xv, yv)) in x.iter().zip(&y).enumerate().take(end).skip(start) {
                if !filters.iter().all(|f| f.passes(row)) {
                    continue;
                }
                shown += 1;
                if !(shown - 1).is_multiple_of(every)
                    || !(xv.is_finite() && yv.is_finite())
                    || hidden.is_some_and(|m| m.contains(&row))
                {
                    continue;
                }
                let add = lift.as_ref().and_then(|a| a.get(row)).copied().unwrap_or(0.0);
                let page = page_of(geom, &placement, shift, *xv, *yv + add);
                let at = to_screen(page);
                if at.x.is_finite() && at.y.is_finite() && !clipped(page) {
                    f(at, Point { layer: li, plot: pi, row });
                }
            }
        }
    }
}

/// The data point of a shown plot nearest to `pointer`, if one is within reach.
pub fn nearest(
    project: &Project,
    graph: WindowId,
    geometry: &[LayerGeometry],
    to_screen: &dyn Fn((f64, f64)) -> Pos2,
    pointer: Pos2,
) -> Option<Point> {
    nearest_of(project, graph, geometry, to_screen, Pick::Reader, pointer)
}

/// Like [`nearest`] for the points that `pick` allows.
pub fn nearest_of(
    project: &Project,
    graph: WindowId,
    geometry: &[LayerGeometry],
    to_screen: &dyn Fn((f64, f64)) -> Pos2,
    pick: Pick,
    pointer: Pos2,
) -> Option<Point> {
    nearest_where(project, graph, geometry, to_screen, pick, pointer, false, |_| true)
}

/// The nearest point within reach among those that `pick` allows and `keep` accepts. With
/// `measured_reach` the reach is the one measured for Origin's Mask click ([`edit_reach`]); the
/// other callers keep [`SNAP`] (Move's grab and Remove Bad's click were not measured).
pub fn nearest_where(
    project: &Project,
    graph: WindowId,
    geometry: &[LayerGeometry],
    to_screen: &dyn Fn((f64, f64)) -> Pos2,
    pick: Pick,
    pointer: Pos2,
    measured_reach: bool,
    keep: impl Fn(Point) -> bool,
) -> Option<Point> {
    let mut best: Option<(f32, Point)> = None;
    each_point(project, graph, geometry, to_screen, pick, |at, p| {
        let d = at.distance(pointer);
        let reach = if measured_reach { edit_reach(project, graph, p) } else { SNAP };
        if d <= reach && best.is_none_or(|(b, _)| d < b) && keep(p) {
            best = Some((d, p));
        }
    });
    best.map(|(_, p)| p)
}

/// Where a data point is on the screen (`None` when it is not shown or not a number).
pub fn screen_point(
    project: &Project,
    graph: WindowId,
    geometry: &[LayerGeometry],
    to_screen: &dyn Fn((f64, f64)) -> Pos2,
    p: Point,
) -> Option<Pos2> {
    place(project, graph, geometry, to_screen, p).map(|(at, _, _)| at)
}

/// Like [`nearest`], limited to the plot `only` (layer and plot index) when given: the Slope tool's
/// second click.
pub fn nearest_in(
    project: &Project,
    graph: WindowId,
    geometry: &[LayerGeometry],
    to_screen: &dyn Fn((f64, f64)) -> Pos2,
    pointer: Pos2,
    only: Option<(usize, usize)>,
) -> Option<Point> {
    nearest_where(project, graph, geometry, to_screen, Pick::Reader, pointer, false, |p| {
        only.is_none_or(|o| o == (p.layer, p.plot))
    })
}

/// The points that `pick` allows whose screen position is inside `area` (edges included), with
/// their positions.
pub fn inside(
    project: &Project,
    graph: WindowId,
    geometry: &[LayerGeometry],
    to_screen: &dyn Fn((f64, f64)) -> Pos2,
    pick: Pick,
    area: Rect,
) -> Vec<(Pos2, Point)> {
    let mut found = Vec::new();
    each_point(project, graph, geometry, to_screen, pick, |at, p| {
        if area.contains(at) {
            found.push((at, p));
        }
    });
    found
}

/// The next row of the pinned plot in direction `step` (+1 or -1) that has a value.
pub fn step(project: &Project, graph: WindowId, p: Point, step: isize) -> Point {
    if step == 0 {
        return p;
    }
    let Some(plot) = project.graph(graph).and_then(|g| g.layers.get(p.layer)).and_then(|l| l.plots.get(p.plot)) else {
        return p;
    };
    let Some((x, y)) = plot_xy(project, graph, p.layer, p.plot) else { return p };
    let filters = project.plot_row_filters(plot);
    let (start, end) = argos_core::stack::row_range(plot, x.len().min(y.len()));
    let mut row = p.row as isize;
    loop {
        row += step;
        if row < start as isize || row as usize >= end {
            return p;
        }
        let r = row as usize;
        if filters.iter().all(|f| f.passes(r)) && x[r].is_finite() && y[r].is_finite() {
            return Point { row: r, ..p };
        }
    }
}

/// Draws the cross hair over the point's layer frame, the marker and the label of a data point.
pub fn draw(
    painter: &egui::Painter,
    project: &Project,
    graph: WindowId,
    geometry: &[LayerGeometry],
    to_screen: &dyn Fn((f64, f64)) -> Pos2,
    p: Point,
    pinned: bool,
) {
    let Some((at, xv, yv)) = place(project, graph, geometry, to_screen, p) else { return };
    let Some(geom) = geometry.get(p.layer) else { return };
    let f = geom.frame;
    let frame = Rect::from_min_max(to_screen((f.x, f.y)), to_screen((f.x + f.w, f.y + f.h)));
    let hair = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0, 90, 200, if pinned { 200 } else { 110 }));
    painter.line_segment([egui::pos2(frame.left(), at.y), egui::pos2(frame.right(), at.y)], hair);
    painter.line_segment([egui::pos2(at.x, frame.top()), egui::pos2(at.x, frame.bottom())], hair);
    let marker = Rect::from_center_size(at, egui::vec2(7.0, 7.0));
    painter.rect_stroke(marker, 0.0, Stroke::new(1.5_f32, Color32::from_rgb(0, 90, 200)), egui::StrokeKind::Middle);

    let name = project
        .graph(graph)
        .and_then(|g| g.layers.get(p.layer))
        .and_then(|l| l.plots.get(p.plot))
        .map(|pl| project.plot_label(pl))
        .unwrap_or_default();
    let fmt = |v: f64| argos_core::format::format_general(v, 6);
    let text = format!("{name} [{}]\nX = {}\nY = {}", p.row + 1, fmt(xv), fmt(yv));
    let font = egui::FontId::proportional(12.0);
    let galley = painter.layout_no_wrap(text, font, Color32::BLACK);
    // Right of and above the point, kept inside the frame.
    let size = galley.size() + egui::vec2(8.0, 6.0);
    let mut min = at + egui::vec2(10.0, -10.0 - size.y);
    min.x = min.x.min(frame.right() - size.x).max(frame.left());
    min.y = min.y.max(frame.top()).min(frame.bottom() - size.y);
    let label = Rect::from_min_size(min, size);
    painter.rect_filled(label, 0.0, Color32::from_rgba_unmultiplied(255, 255, 225, 235));
    painter.rect_stroke(label, 0.0, Stroke::new(1.0_f32, Color32::from_gray(120)), egui::StrokeKind::Inside);
    painter.galley(label.min + egui::vec2(4.0, 3.0), galley, Color32::BLACK);
}

/// The points a picking window has taken on a plot, drawn on the graph while the user picks (T353).
/// The values are data coordinates; they are only on screen, never in an export, a copy or the saved
/// project, and they have no undo step.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PickMarks {
    pub layer: usize,
    pub plot: usize,
    /// Picked points (X, Y), each drawn as a square.
    pub points: Vec<(f64, f64)>,
    /// Straight lines between two points (X, Y), each drawn through its ends.
    pub lines: Vec<[(f64, f64); 2]>,
    /// Range limits (X, Y), each drawn as a vertical line over the frame.
    pub limits: Vec<(f64, f64)>,
    /// Ranges, from the limit at one end to the limit at the other, drawn as a light band.
    pub bands: Vec<[(f64, f64); 2]>,
}

/// Whether the plot at `layer` and `plot` of `graph` still plots the column `y`: a picking window
/// keeps its plot's place, and the graph may have changed under it (T353).
pub fn plot_holds(project: &Project, graph: WindowId, layer: usize, plot: usize, y: ColumnId) -> bool {
    project.graph(graph).and_then(|g| g.layers.get(layer)).and_then(|l| l.plots.get(plot)).is_some_and(|p| p.y == y)
}

/// The Cumulative stacking lift of a row, `0` outside that stacking.
fn lift_of(lift: Option<&Vec<f64>>, row: usize) -> f64 {
    lift.and_then(|a| a.get(row).copied()).unwrap_or(0.0)
}

/// The values (X, Y) of the rows of a plot as they are drawn (T353): each Y is moved up by the
/// Cumulative stacking lift, so a mark sits on the curve. `None` for a row that is not drawn (hidden,
/// filtered, outside the plot's row range, or not finite).
pub fn lifted_rows(
    project: &Project,
    graph: WindowId,
    layer: usize,
    plot: usize,
    rows: &[usize],
) -> Vec<Option<(f64, f64)>> {
    let lift = cumulative_add(project, graph, layer, plot);
    rows.iter()
        .map(|&row| {
            let (_, x, y) = point_data(project, graph, Point { layer, plot, row })?;
            Some((x, y + lift_of(lift.as_ref(), row)))
        })
        .collect()
}

/// As [`lifted_rows`], for points picked with their row (row, X, Y): a row counts only while it still holds
/// the picked X and Y, for a tool that works on the rows (T353). `None` for the others.
pub fn lifted_picks(
    project: &Project,
    graph: WindowId,
    layer: usize,
    plot: usize,
    picks: &[(usize, f64, f64)],
) -> Vec<Option<(f64, f64)>> {
    let lift = cumulative_add(project, graph, layer, plot);
    picks
        .iter()
        .map(|&(row, px, py)| {
            let (_, x, y) = point_data(project, graph, Point { layer, plot, row })?;
            (x == px && y == py).then(|| (x, y + lift_of(lift.as_ref(), row)))
        })
        .collect()
}

/// The values (X, Y) of picked points as they are drawn (T353), each lifted as [`lifted_rows`]. A point
/// is taken from the first drawn row that holds its value; `None` when no drawn row holds it any more.
/// The plot's columns are read in place, once for all points, and the lift is computed once.
pub fn lifted_all(
    project: &Project,
    graph: WindowId,
    layer: usize,
    plot: usize,
    points: &[(f64, f64)],
) -> Vec<Option<(f64, f64)>> {
    let Some(p) = project.graph(graph).and_then(|g| g.layers.get(layer)).and_then(|l| l.plots.get(plot)) else {
        return vec![None; points.len()];
    };
    let Some((x, y)) = samples(project, p) else { return vec![None; points.len()] };
    if points.is_empty() {
        return Vec::new();
    }
    let (start, end) = argos_core::stack::row_range(p, x.map_or(y.len(), |x| x.len().min(y.len())));
    let xv = |row: usize| x.map_or(row as f64 + 1.0, |x| x[row]);
    let rows: Vec<Option<usize>> = points
        .iter()
        .map(|&(px, py)| {
            (start..end).find(|&row| {
                xv(row) == px && y[row] == py && point_data(project, graph, Point { layer, plot, row }).is_some()
            })
        })
        .collect();
    let lift = cumulative_add(project, graph, layer, plot);
    rows.iter().zip(points).map(|(row, &(px, py))| row.map(|row| (px, py + lift_of(lift.as_ref(), row)))).collect()
}

/// Where a data value of a plot is on the screen, as [`place`] puts a data point.
fn mark_pos(
    geom: &LayerGeometry,
    placement: &Place,
    shift: (f64, f64),
    to_screen: &dyn Fn((f64, f64)) -> Pos2,
    (x, y): (f64, f64),
) -> Pos2 {
    to_screen(page_of(geom, placement, shift, x, y))
}

/// The straight line between two picked points as it is drawn on the page (T353): it is straight in the
/// data, so it bends on a log, reciprocal or other scale.
struct MarkLine<'a> {
    geom: &'a LayerGeometry,
    placement: &'a Place,
    shift: (f64, f64),
    to_screen: &'a dyn Fn((f64, f64)) -> Pos2,
    /// The clip rectangle on the screen: a piece outside it need not follow the bend.
    clip: Rect,
}

/// A point of a [`MarkLine`]: its axis positions and its place on the screen.
#[derive(Copy, Clone)]
struct LineSample {
    unit: (f64, f64),
    at: Pos2,
}

impl MarkLine<'_> {
    /// The number of equal steps along the line, before the bent ones are halved.
    const STEPS: u32 = 50;
    /// How often a step may be halved: enough to reach the edge of a break or of a log axis' domain.
    const HALVINGS: u32 = 40;
    /// A step is halved while its middle lies further than this from the chord, in screen points.
    const TOLERANCE: f32 = 0.5;

    /// The drawn pieces from `a` to `b`, without the parts that have no place on the axes.
    fn pieces(&self, a: (f64, f64), b: (f64, f64)) -> Vec<[Pos2; 2]> {
        let axis = &self.geom.x;
        let (ua, ub) = (axis.to_unit(self.placement.x(a.0)), axis.to_unit(self.placement.x(b.0)));
        let x_of = |k: f64| self.placement.source_x(axis.from_unit(ua + (ub - ua) * k));
        let in_break = |u: f64| axis.gaps.iter().map(|g| g.span(axis.reversed)).any(|(from, to)| u > from && u < to);
        // Even steps on the page, so that none is a long chord. Even steps in the data X where an end has no
        // place, the line is vertical, or the scale cannot be read back.
        let on_page = ua.is_finite()
            && ub.is_finite()
            && ua != ub
            && (1..Self::STEPS).all(|k| {
                let k = f64::from(k) / f64::from(Self::STEPS);
                let u = ua + (ub - ua) * k;
                in_break(u) || (axis.to_unit(self.placement.x(x_of(k))) - u).abs() <= 1e-6 * u.abs().max(1.0)
            });
        let sample = |k: f64| -> Option<LineSample> {
            let v = if k <= 0.0 {
                a
            } else if k >= 1.0 {
                b
            } else if on_page {
                if in_break(ua + (ub - ua) * k) {
                    return None;
                }
                let x = x_of(k);
                (x, a.1 + (b.1 - a.1) * ((x - a.0) / (b.0 - a.0)))
            } else {
                (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k)
            };
            let unit = (axis.to_unit(self.placement.x(v.0)), self.geom.y.to_unit(self.placement.y(v.1)));
            let at = mark_pos(self.geom, self.placement, self.shift, self.to_screen, v);
            (at.x.is_finite() && at.y.is_finite()).then_some(LineSample { unit, at })
        };
        let mut out = Vec::new();
        let mut from = (0.0, sample(0.0));
        for k in 1..=Self::STEPS {
            let k = f64::from(k) / f64::from(Self::STEPS);
            let to = (k, sample(k));
            self.add_step(&sample, from, to, Self::HALVINGS, &mut out);
            from = to;
        }
        out
    }

    /// Adds the step between two samples, halved until it follows the line and ends where the line does.
    fn add_step(
        &self,
        sample: &dyn Fn(f64) -> Option<LineSample>,
        from: (f64, Option<LineSample>),
        to: (f64, Option<LineSample>),
        halvings: u32,
        out: &mut Vec<[Pos2; 2]>,
    ) {
        let middle = (from.0 + to.0) / 2.0;
        let mid = (middle, sample(middle));
        let halve = match (from.1, mid.1, to.1) {
            (None, None, None) => return,
            (Some(a), Some(m), Some(b)) => self.over_break(a, b) || self.bends(a.at, m.at, b.at),
            _ => true,
        };
        if halve && halvings > 0 {
            self.add_step(sample, from, mid, halvings - 1, out);
            self.add_step(sample, mid, to, halvings - 1, out);
        } else if let (Some(a), Some(b)) = (from.1, to.1)
            && !self.over_break(a, b)
        {
            out.push([a.at, b.at]);
        }
    }

    /// Whether a break of an axis lies between two samples.
    fn over_break(&self, a: LineSample, b: LineSample) -> bool {
        let over = |axis: &argos_plot::ticks::ResolvedAxis, a: f64, b: f64| {
            axis.gaps.iter().map(|g| g.span(axis.reversed)).any(|(from, to)| a.min(b) <= from && a.max(b) >= to)
        };
        over(&self.geom.x, a.unit.0, b.unit.0) || over(&self.geom.y, a.unit.1, b.unit.1)
    }

    /// Whether the middle `m` of a step lies visibly beside the chord from `a` to `b`.
    fn bends(&self, a: Pos2, m: Pos2, b: Pos2) -> bool {
        let c = self.clip;
        let all = |outside: &dyn Fn(Pos2) -> bool| outside(a) && outside(m) && outside(b);
        if all(&|p| p.x < c.left())
            || all(&|p| p.x > c.right())
            || all(&|p| p.y < c.top())
            || all(&|p| p.y > c.bottom())
        {
            return false;
        }
        let (chord, to_m) = (b - a, m - a);
        let length = chord.length();
        let distance = if length > 0.0 { (chord.x * to_m.y - chord.y * to_m.x).abs() / length } else { to_m.length() };
        distance > Self::TOLERANCE
    }
}

/// Draws the picks of a picking window on its graph (T353): squares at the points, the line through
/// two points, a vertical line at each limit and a band for each range. Clipped to the layer's clip
/// rectangle, so a waterfall's moved curves are marked where they are drawn.
pub fn draw_marks(
    painter: &egui::Painter,
    project: &Project,
    graph: WindowId,
    geometry: &[LayerGeometry],
    to_screen: &dyn Fn((f64, f64)) -> Pos2,
    marks: &PickMarks,
) {
    let Some(geom) = geometry.get(marks.layer) else { return };
    if geom.polar.is_some() || geom.ternary.is_some() {
        return;
    }
    let placement = placement(project, graph, marks.layer, marks.plot);
    let shift = argos_plot::waterfall_shift(project, graph, marks.layer, &placement, geom);
    let c = geom.clip;
    let clip = Rect::from_two_pos(to_screen((c.x, c.y)), to_screen((c.x + c.w, c.y + c.h)));
    let painter = painter.with_clip_rect(painter.clip_rect().intersect(clip.expand(1.0)));
    let f = geom.frame;
    let frame = Rect::from_two_pos(to_screen((f.x, f.y)), to_screen((f.x + f.w, f.y + f.h)));
    let blue = Color32::from_rgb(0, 90, 200);
    let stroke = Stroke::new(1.0_f32, blue);
    let at = |v: (f64, f64)| mark_pos(geom, &placement, shift, to_screen, v);
    // A limit and a band need only X: the Y of the picked point may have no place (0 on a log axis).
    let x_at = |v: (f64, f64)| {
        let page_x = f.x + geom.x.to_unit(placement.x(v.0)) * f.w + shift.0;
        to_screen((page_x, f.y)).x
    };
    let finite = |p: Pos2| p.x.is_finite() && p.y.is_finite();
    let line = MarkLine { geom, placement: &placement, shift, to_screen, clip };
    for &[a, b] in &marks.lines {
        for piece in line.pieces(a, b) {
            painter.line_segment(piece, stroke);
        }
    }
    for [a, b] in &marks.bands {
        let (xa, xb) = (x_at(*a), x_at(*b));
        if xa.is_finite() && xb.is_finite() {
            let band = Rect::from_min_max(egui::pos2(xa.min(xb), frame.top()), egui::pos2(xa.max(xb), frame.bottom()));
            painter.rect_filled(band, 0.0, Color32::from_rgba_unmultiplied(0, 90, 200, 40));
        }
    }
    for &l in &marks.limits {
        let x = x_at(l);
        if x.is_finite() {
            painter.vline(x, frame.y_range(), stroke);
        }
    }
    for &p in &marks.points {
        let s = at(p);
        if finite(s) {
            let square = Rect::from_center_size(s, egui::vec2(7.0, 7.0));
            painter.rect_stroke(square, 0.0, Stroke::new(1.5_f32, blue), egui::StrokeKind::Middle);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use argos_core::{ColumnData, Designation, graph::ScaleKind, template::Template};

    #[test]
    fn a_pick_mark_sits_where_the_data_reader_draws_the_point_also_on_a_log_axis() {
        let mut p = Project::new();
        let b = p.add_workbook("Data");
        let x = p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![1.0, 10.0, 100.0])).unwrap();
        let y = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![2.0, 4.0, 8.0])).unwrap();
        let g = p.add_graph(Template::Scatter);
        p.add_plot_xy(g, 0, Some(x), y, None).unwrap();
        let layer = &mut p.graph_mut(g).unwrap().layers[0];
        layer.x_axis.scale = ScaleKind::Log10;
        layer.x_axis.min = Some(1.0);
        layer.x_axis.max = Some(100.0);
        layer.y_axis.min = Some(0.0);
        layer.y_axis.max = Some(10.0);
        let geometry = argos_plot::layout_geometry(&p, g).unwrap();
        let to_screen = |(x, y)| egui::pos2(x as f32, y as f32);
        let placement = placement(&p, g, 0, 0);
        for row in 0..3 {
            let point = Point { layer: 0, plot: 0, row };
            let shift = shift(&p, g, &geometry, point);
            let (xv, yv) = (p.column(x).unwrap().numeric().unwrap()[row], p.column(y).unwrap().numeric().unwrap()[row]);
            let mark = mark_pos(&geometry[0], &placement, shift, &to_screen, (xv, yv));
            assert_eq!(Some(mark), screen_point(&p, g, &geometry, &to_screen, point), "row {row}");
        }
    }

    #[test]
    fn reader_follows_scaled_points_but_returns_original_values() {
        let mut p = Project::new();
        let b = p.add_workbook("Data");
        let x = p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        let y = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![2.0, 4.0, 6.0])).unwrap();
        let g = p.add_graph(Template::Scatter);
        p.add_plot_xy(g, 0, Some(x), y, None).unwrap();
        let layer = &mut p.graph_mut(g).unwrap().layers[0];
        layer.stack = argos_core::graph::Stack::Individual;
        layer.x_axis.min = Some(0.0);
        layer.x_axis.max = Some(20.0);
        layer.y_axis.min = Some(0.0);
        layer.y_axis.max = Some(30.0);
        let o = layer.plot_offset_mut(y);
        (o.x, o.y, o.x_multiplier, o.y_multiplier) = (5.0, 7.0, 2.0, 3.0);
        let geometry = argos_plot::layout_geometry(&p, g).unwrap();
        let to_screen = |(x, y)| egui::pos2(x as f32, y as f32);
        let point = Point { layer: 0, plot: 0, row: 1 };
        let at = to_screen(geometry[0].data_to_page(9.0, 19.0));
        assert_eq!(nearest(&p, g, &geometry, &to_screen, at), Some(point));
        let (marker, xv, yv) = place(&p, g, &geometry, &to_screen, point).unwrap();
        assert_eq!((marker, xv, yv), (at, 2.0, 4.0));
        let unscaled = to_screen(geometry[0].data_to_page(2.0, 4.0));
        assert!(nearest(&p, g, &geometry, &to_screen, unscaled).is_none());
        assert_eq!(step(&p, g, point, 1), Point { row: 2, ..point });
    }

    #[test]
    fn filtered_rows_cannot_be_picked_drawn_or_stepped_to_by_the_data_reader() {
        let mut p = Project::new();
        let book = p.add_workbook("");
        p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![0.0, 100.0, 200.0])).unwrap();
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![0.0, 500.0, 0.0])).unwrap();
        let graph = p.add_graph(Template::Scatter);
        p.add_plot(graph, 0, y).unwrap();
        p.set_row_filter(book, 0, "col(A) != 100").unwrap();
        let geometry = argos_plot::layout_geometry(&p, graph).unwrap();
        let to_screen = |(x, y)| egui::pos2(x as f32, y as f32);
        let a = Point { layer: 0, plot: 0, row: 0 };
        let hidden = Point { row: 1, ..a };
        let last = Point { row: 2, ..a };
        assert!(place(&p, graph, &geometry, &to_screen, hidden).is_none());
        let at = to_screen(geometry[0].data_to_page(100.0, 500.0));
        assert!(nearest(&p, graph, &geometry, &to_screen, at).is_none());
        assert_eq!(step(&p, graph, a, 1), last);
        assert_eq!(step(&p, graph, last, -1), a);
        assert_eq!(step(&p, graph, hidden, 0), hidden);
        p.workbook_mut(book).unwrap().sheet_mut().filter.as_mut().unwrap().enabled = false;
        assert_eq!(step(&p, graph, a, 1), hidden);
        p.graph_mut(graph).unwrap().layers[0].plots[0].rows = Some((1, 3));
        assert!(place(&p, graph, &geometry, &to_screen, a).is_none());
        assert_eq!(step(&p, graph, hidden, -1), hidden, "the reader stays within the plot range");
    }
}

#[cfg(test)]
mod pick_mark_tests {
    use super::*;
    use argos_core::{ColumnData, Designation, template::Template};

    const BLUE: Color32 = Color32::from_rgb(0, 90, 200);

    /// A straight-line plot of 20 rows: row i (0-based) is (i + 1, 0.5 (i + 1)).
    fn line_plot() -> (Project, WindowId, Vec<LayerGeometry>) {
        let mut p = Project::new();
        let b = p.add_workbook("Data");
        let x = p.add_column(b, 0, Designation::X, ColumnData::numeric((1..=20).map(f64::from).collect())).unwrap();
        let y = p
            .add_column(b, 0, Designation::Y, ColumnData::numeric((1..=20).map(|v| 0.5 * f64::from(v)).collect()))
            .unwrap();
        let g = p.add_graph(Template::Scatter);
        p.add_plot_xy(g, 0, Some(x), y, None).unwrap();
        let layer = &mut p.graph_mut(g).unwrap().layers[0];
        layer.x_axis.min = Some(0.0);
        layer.x_axis.max = Some(21.0);
        layer.y_axis.min = Some(0.0);
        layer.y_axis.max = Some(11.0);
        let geometry = argos_plot::layout_geometry(&p, g).unwrap();
        (p, g, geometry)
    }

    /// The shapes a picking window's marks paint on the graph, in paint order.
    fn painted(p: &Project, g: WindowId, geometry: &[LayerGeometry], marks: &PickMarks) -> Vec<egui::Shape> {
        let to_screen = |(x, y): (f64, f64)| egui::pos2(x as f32, y as f32);
        let ctx = egui::Context::default();
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0))),
            ..Default::default()
        };
        let out = ctx.run(raw, |ctx| {
            let painter = ctx.layer_painter(egui::LayerId::background());
            draw_marks(&painter, p, g, geometry, &to_screen, marks);
        });
        out.shapes.into_iter().map(|c| c.shape).collect()
    }

    fn close(a: Pos2, b: Pos2) -> bool {
        (a.x - b.x).abs() < 1e-3 && (a.y - b.y).abs() < 1e-3
    }

    #[test]
    fn the_picks_are_painted_on_the_points_the_data_reader_marks() {
        let (p, g, geometry) = line_plot();
        let to_screen = |(x, y): (f64, f64)| egui::pos2(x as f32, y as f32);
        let at = |row: usize| screen_point(&p, g, &geometry, &to_screen, Point { layer: 0, plot: 0, row }).unwrap();
        // Rows 2 and 18 (0-based), joined by one line.
        let picked = lifted_all(&p, g, 0, 0, &[(3.0, 1.5), (19.0, 9.5)]);
        let [Some(a), Some(b)] = picked[..] else { panic!("both rows are drawn") };
        let marks = PickMarks { points: vec![a, b], lines: vec![[a, b]], ..Default::default() };
        let shapes = painted(&p, g, &geometry, &marks);

        let squares: Vec<Rect> = shapes
            .iter()
            .filter_map(|s| match s {
                egui::Shape::Rect(r) if r.fill == Color32::TRANSPARENT && r.stroke.color == BLUE => Some(r.rect),
                _ => None,
            })
            .collect();
        assert_eq!(squares.len(), 2, "one square per point");
        assert!(close(squares[0].center(), at(2)), "{:?} at {:?}", squares[0], at(2));
        assert!(close(squares[1].center(), at(18)), "{:?} at {:?}", squares[1], at(18));

        let segments: Vec<[Pos2; 2]> = shapes
            .iter()
            .filter_map(|s| match s {
                egui::Shape::LineSegment { points, stroke } if stroke.color == BLUE => Some(*points),
                _ => None,
            })
            .collect();
        assert!(segments.len() > 1, "the line is sampled along X");
        assert!(close(segments[0][0], at(2)), "the line starts at the first point");
        assert!(close(segments[segments.len() - 1][1], at(18)), "the line ends at the second point");
    }

    /// The pieces painted for the line from `a` to `b` on [`line_plot`] after `change` set up its axes.
    fn painted_line(
        a: (f64, f64),
        b: (f64, f64),
        change: impl Fn(&mut argos_core::graph::Layer),
    ) -> (LayerGeometry, Vec<[Pos2; 2]>) {
        let (mut p, g, _) = line_plot();
        change(&mut p.graph_mut(g).unwrap().layers[0]);
        let geometry = argos_plot::layout_geometry(&p, g).unwrap();
        let marks = PickMarks { lines: vec![[a, b]], ..Default::default() };
        let pieces = painted(&p, g, &geometry, &marks)
            .iter()
            .filter_map(|s| match s {
                egui::Shape::LineSegment { points, .. } => Some(*points),
                _ => None,
            })
            .collect();
        (geometry[0].clone(), pieces)
    }

    fn set_axis(axis: &mut argos_core::graph::Axis, scale: argos_core::graph::ScaleKind, min: f64, max: f64) {
        axis.scale = scale;
        (axis.min, axis.max) = (Some(min), Some(max));
    }

    /// The largest distance from the true line to the painted pieces, over 2000 places along the X axis
    /// between the data values `from` and `to`.
    fn worst_error(geom: &LayerGeometry, pieces: &[[Pos2; 2]], line: impl Fn(f64) -> f64, from: f64, to: f64) -> f32 {
        let (ua, ub) = (geom.x.to_unit(from), geom.x.to_unit(to));
        (0..=2000)
            .map(|k| {
                let x = geom.x.from_unit(ua + (ub - ua) * f64::from(k) / 2000.0);
                let (px, py) = geom.data_to_page(x, line(x));
                let p = egui::pos2(px as f32, py as f32);
                let to_piece = |&[a, b]: &[Pos2; 2]| {
                    let along = (b - a).dot(p - a) / (b - a).length_sq().max(1e-9);
                    p.distance(a + (b - a) * along.clamp(0.0, 1.0))
                };
                pieces.iter().map(to_piece).fold(f32::INFINITY, f32::min)
            })
            .fold(0.0, f32::max)
    }

    #[test]
    fn a_line_over_many_decades_follows_the_true_line_on_a_log_log_graph() {
        use argos_core::graph::ScaleKind::Log10;
        let (a, b) = ((1.0, 1.0), (1e6, 1000.0));
        let line = |x: f64| 1.0 + 999.0 * (x - 1.0) / 999_999.0;
        let (geom, pieces) = painted_line(a, b, |l| {
            set_axis(&mut l.x_axis, Log10, 1.0, 1e6);
            set_axis(&mut l.y_axis, Log10, 1.0, 1000.0);
        });
        let pos = |x: f64, y: f64| {
            let (x, y) = geom.data_to_page(x, y);
            egui::pos2(x as f32, y as f32)
        };
        assert!(close(pieces[0][0], pos(1.0, 1.0)) && close(pieces[pieces.len() - 1][1], pos(1e6, 1000.0)));
        // The middle of the axis is x = 1000, where the line has y = 2.0.
        let middle = pos(1000.0, line(1000.0));
        assert!(pieces.iter().any(|s| close(s[1], middle)), "a vertex at {middle:?}: {pieces:?}");
        let worst = worst_error(&geom, &pieces, line, 1.0, 1e6);
        assert!(worst < 1.0, "{worst} points beside the line");
    }

    #[test]
    fn a_line_on_a_log_y_axis_follows_the_bend_and_is_painted_only_where_y_is_positive() {
        use argos_core::graph::ScaleKind::{Linear, Log10};
        let axes = |l: &mut argos_core::graph::Layer| {
            set_axis(&mut l.x_axis, Linear, 0.0, 21.0);
            set_axis(&mut l.y_axis, Log10, 1e-3, 1e3);
        };
        // Strongly bent at the left end.
        let (geom, pieces) = painted_line((1.0, 1e-3), (20.0, 1000.0), axes);
        let line = |x: f64| 1e-3 + (1000.0 - 1e-3) * (x - 1.0) / 19.0;
        let worst = worst_error(&geom, &pieces, line, 1.0, 20.0);
        assert!(worst < 1.0, "{worst} points beside the line");
        assert!(pieces.len() > 50, "the bent steps are halved");
        // Y is 0 at x = 5: nothing left of it, and the line comes up from below the frame there.
        let (geom, pieces) = painted_line((1.0, -4.0), (20.0, 15.0), axes);
        let zero = geom.data_to_page(5.0, 1.0).0 as f32;
        assert!(pieces.iter().flatten().all(|p| p.x >= zero - 1e-3), "{pieces:?}");
        assert!((pieces[0][0].x - zero).abs() < 0.1, "{:?} starts at {zero}", pieces[0]);
        assert!(f64::from(pieces[0][0].y) > geom.frame.y + geom.frame.h, "it leaves through the bottom");
        let worst = worst_error(&geom, &pieces, |x| x - 5.0, 5.001, 20.0);
        assert!(worst < 1.0, "{worst} points beside the line");
    }

    #[test]
    fn a_line_on_linear_axes_has_fifty_equal_steps_and_a_vertical_one_is_painted() {
        let (a, b) = ((2.0, 1.0), (18.0, 9.0));
        let (geom, pieces) = painted_line(a, b, |_| {});
        assert_eq!(pieces.len(), 50);
        for (k, piece) in pieces.iter().enumerate() {
            let t = (k + 1) as f64 / 50.0;
            let (x, y) = geom.data_to_page(2.0 + 16.0 * t, 1.0 + 8.0 * t);
            assert!(close(piece[1], egui::pos2(x as f32, y as f32)), "vertex {k}");
        }
        let (geom, pieces) = painted_line((5.0, 1.0), (5.0, 9.0), |_| {});
        let end = |y: f64| {
            let (x, y) = geom.data_to_page(5.0, y);
            egui::pos2(x as f32, y as f32)
        };
        assert!(close(pieces[0][0], end(1.0)) && close(pieces[pieces.len() - 1][1], end(9.0)));
    }

    #[test]
    fn a_line_is_cut_at_an_axis_break() {
        for vertical in [false, true] {
            let (geom, pieces) = painted_line((2.0, 1.0), (18.0, 10.0), |l| {
                let axis = if vertical { &mut l.y_axis } else { &mut l.x_axis };
                axis.axis_breaks = vec![argos_core::graph::AxisBreak::new(8.0, if vertical { 8.5 } else { 12.0 })];
            });
            let (axis, start, length) =
                if vertical { (&geom.y, geom.frame.y, geom.frame.h) } else { (&geom.x, geom.frame.x, geom.frame.w) };
            let (from, to) = axis.gaps[0].span(axis.reversed);
            let unit = |p: Pos2| {
                if vertical { 1.0 - (f64::from(p.y) - start) / length } else { (f64::from(p.x) - start) / length }
            };
            let below = pieces.iter().filter(|s| unit(s[1]) <= from + 1e-4).count();
            let above = pieces.iter().filter(|s| unit(s[0]) >= to - 1e-4).count();
            assert!(below > 0 && above > 0);
            assert_eq!(below + above, pieces.len(), "no piece crosses the break");
        }
    }

    #[test]
    fn the_limits_and_bands_of_a_range_are_painted_at_their_x() {
        let (p, g, geometry) = line_plot();
        let to_screen = |(x, y): (f64, f64)| egui::pos2(x as f32, y as f32);
        let at = |row: usize| screen_point(&p, g, &geometry, &to_screen, Point { layer: 0, plot: 0, row }).unwrap();
        // Limits at rows 2 and 6, one range between them.
        let limits = lifted_rows(&p, g, 0, 0, &[2, 6]);
        let [Some(a), Some(b)] = limits[..] else { panic!("both rows are drawn") };
        let marks = PickMarks { limits: vec![a, b], bands: vec![[a, b]], ..Default::default() };
        let shapes = painted(&p, g, &geometry, &marks);

        let vlines: Vec<[Pos2; 2]> = shapes
            .iter()
            .filter_map(|s| match s {
                egui::Shape::LineSegment { points, stroke } if stroke.color == BLUE => Some(*points),
                _ => None,
            })
            .collect();
        assert_eq!(vlines.len(), 2, "a vertical line at each limit");
        assert!((vlines[0][0].x - at(2).x).abs() < 1e-3 && (vlines[1][0].x - at(6).x).abs() < 1e-3);
        assert!(vlines.iter().all(|v| v[0].y < v[1].y), "each line spans the frame");

        let bands: Vec<Rect> = shapes
            .iter()
            .filter_map(|s| match s {
                egui::Shape::Rect(r) if r.fill == Color32::from_rgba_unmultiplied(0, 90, 200, 40) => Some(r.rect),
                _ => None,
            })
            .collect();
        assert_eq!(bands.len(), 1, "one band for the range");
        assert!((bands[0].left() - at(2).x).abs() < 1e-3 && (bands[0].right() - at(6).x).abs() < 1e-3);
    }

    #[test]
    fn a_limit_whose_y_has_no_place_on_a_log_axis_is_still_painted_at_its_x() {
        let (mut p, g, linear) = line_plot();
        let to_screen = |(x, y): (f64, f64)| egui::pos2(x as f32, y as f32);
        let at = |row: usize| screen_point(&p, g, &linear, &to_screen, Point { layer: 0, plot: 0, row }).unwrap();
        let (x2, x6) = (at(2).x, at(6).x);
        let y = p.graph(g).unwrap().layers[0].plots[0].y;
        p.column_mut(y).unwrap().set_cell_text(2, "0");
        p.column_mut(y).unwrap().set_cell_text(6, "-1");
        let axis = &mut p.graph_mut(g).unwrap().layers[0].y_axis;
        axis.scale = argos_core::graph::ScaleKind::Log10;
        axis.min = Some(0.1);
        let mut geometry = linear.clone();
        geometry[0].y = argos_plot::layout_geometry(&p, g).unwrap()[0].y.clone();
        assert!(geometry[0].y.to_unit(0.0).is_nan(), "0 has no place on this axis");
        let limits = lifted_rows(&p, g, 0, 0, &[2, 6]);
        let [Some(a), Some(b)] = limits[..] else { panic!("both rows hold numbers") };
        let marks = PickMarks { limits: vec![a, b], bands: vec![[a, b]], ..Default::default() };
        let shapes = painted(&p, g, &geometry, &marks);
        let lines: Vec<f32> = shapes
            .iter()
            .filter_map(|s| match s {
                egui::Shape::LineSegment { points, .. } => Some(points[0].x),
                _ => None,
            })
            .collect();
        assert_eq!(lines.len(), 2, "{shapes:?}");
        assert!((lines[0] - x2).abs() < 1e-3 && (lines[1] - x6).abs() < 1e-3, "{lines:?}");
        let bands: Vec<Rect> = shapes
            .iter()
            .filter_map(|s| match s {
                egui::Shape::Rect(r) => Some(r.rect),
                _ => None,
            })
            .collect();
        assert_eq!(bands.len(), 1);
        assert!((bands[0].left() - x2).abs() < 1e-3 && (bands[0].right() - x6).abs() < 1e-3, "{bands:?}");
    }

    #[test]
    fn a_picked_point_is_kept_only_while_its_row_is_drawn() {
        let (mut p, g, _) = line_plot();
        let point = (3.0, 1.5);
        assert_eq!(lifted_all(&p, g, 0, 0, &[point]), vec![Some(point)]);
        assert!(plot_holds(&p, g, 0, 0, p.graph(g).unwrap().layers[0].plots[0].y));
        // A hidden plot draws no row, so its picks are not drawn.
        p.graph_mut(g).unwrap().layers[0].plots[0].visible = false;
        assert_eq!(lifted_all(&p, g, 0, 0, &[point]), vec![None]);
        assert_eq!(lifted_rows(&p, g, 0, 0, &[2]), vec![None]);
    }
}
