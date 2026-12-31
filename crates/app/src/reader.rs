//! The Data Reader tool of a graph window (Origin's Tools toolbar): while it is on, the pointer
//! snaps to the nearest data point of any shown plot, a click pins that point, the Left and Right
//! arrow keys step through the rows of the pinned plot, and a label shows the plot, the row and
//! the X and Y values. A separate Data Info window reports the selected point.

use crate::gadget::plot_xy;
use argos_core::graph::{Plot, PlotKind};
use argos_core::stack::Place;
use argos_core::{Project, WindowId};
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

/// The value (X, Y) of a row of `plot` as it is drawn: the row's Y is moved up by the Cumulative
/// stacking lift, so a mark sits on the curve. `None` when no row of the plot holds that value any
/// more (the data changed or the row is out of its range).
pub fn lifted(project: &Project, graph: WindowId, layer: usize, plot: usize, (x, y): (f64, f64)) -> Option<(f64, f64)> {
    let (xs, ys) = plot_xy(project, graph, layer, plot)?;
    let row = xs.iter().zip(&ys).position(|(&xv, &yv)| xv == x && yv == y)?;
    let lift = cumulative_add(project, graph, layer, plot).and_then(|a| a.get(row).copied()).unwrap_or(0.0);
    Some((x, y + lift))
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
    let finite = |p: Pos2| p.x.is_finite() && p.y.is_finite();
    for [a, b] in &marks.lines {
        // Sampled along X: a straight line in the data bends on a log or reciprocal axis.
        let curve: Vec<Pos2> =
            (0..=50).map(|k| f64::from(k) / 50.0).map(|t| at((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t))).collect();
        for pair in curve.windows(2).filter(|w| finite(w[0]) && finite(w[1])) {
            painter.line_segment([pair[0], pair[1]], stroke);
        }
    }
    for [a, b] in &marks.bands {
        let (pa, pb) = (at(*a), at(*b));
        if finite(pa) && finite(pb) {
            let band =
                Rect::from_min_max(egui::pos2(pa.x.min(pb.x), frame.top()), egui::pos2(pa.x.max(pb.x), frame.bottom()));
            painter.rect_filled(band, 0.0, Color32::from_rgba_unmultiplied(0, 90, 200, 40));
        }
    }
    for &l in &marks.limits {
        let p = at(l);
        if finite(p) {
            painter.vline(p.x, frame.y_range(), stroke);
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
