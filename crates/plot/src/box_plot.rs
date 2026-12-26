//! Drawing the boxes of box charts, or the bars in their place, and the lines from box to box (graphing spec 14.15 and
//! 14.36).

use crate::LayerGeometry;
use crate::Rect;
use crate::data::{BoxStats, PlotData};
use crate::plots::{line_stroke, symbol_item, symbol_path};
use crate::scene::{Item, Stroke, line_to, move_to};
use argos_calc::boxstats::is_extreme;
use argos_calc::stats::quantile_origin;
use argos_core::Color;
use argos_core::box_form::{BoxForm, BoxStyle, ConnectLine, OutlierLook, RangeKind};
use argos_core::distribution_look::BoxLook;
use argos_core::graph::{Connect, ErrorDirection, LineStyle, PlotKind, SymbolShape, SymbolStyle};

/// Width of a box's whisker caps, in X axis units (measured: a tenth of the box spacing).
const BOX_CAP: f64 = 0.1;
/// Size of the cross at the whisker ends, in pt.
const BOX_CROSS_PT: f64 = 7.0;
/// The part of the width of a box over which its data points are spread.
const BOX_POINTS_WIDTH: f64 = 0.8;
/// How deep each notch cuts into the box, in widths of the box (read off the picture on Origin's Box tab page).
const NOTCH_DEPTH: f64 = 0.375;

type Point = (f64, f64);

/// Gives the boxes of a layer the width their form asks for.
pub(crate) fn set_widths(plots: &mut [PlotData]) {
    let is_box = |pd: &PlotData| pd.plot.kind == PlotKind::Box;
    let boxes = plots.iter().filter(|pd| is_box(pd)).flat_map(|pd| pd.boxed.iter().chain(&pd.gboxes));
    let most = boxes.map(|b| b.values.len()).max().unwrap_or(0);
    for pd in plots.iter_mut().filter(|pd| is_box(pd)) {
        let form = &pd.plot.decor.boxes.form;
        for b in pd.boxed.iter_mut().chain(&mut pd.gboxes) {
            b.width *= form.width_share(b.values.len(), most);
        }
    }
}

/// Whether the plot draws bars from 0 in place of boxes.
pub(crate) fn has_bars(pd: &PlotData) -> bool {
    pd.plot.kind == PlotKind::Box && pd.boxed.iter().chain(&pd.gboxes).any(|b| b.bar.is_some())
}

/// The ends of the whiskers or error bars that are drawn, low and high.
fn whisker_ends(b: &BoxStats, form: &BoxForm) -> (Option<f64>, Option<f64>) {
    let direction = match &form.bar {
        Some(bar) => bar.direction,
        None if form.style == BoxStyle::NoBox => form.direction,
        None => ErrorDirection::Both,
    };
    // The upper half of an error bar is above the top of the bar: percentiles can be on one side of it.
    let (below, above) = (b.bar.unwrap_or(f64::INFINITY), b.bar.unwrap_or(f64::NEG_INFINITY));
    let end = |v: f64, on: bool| Some(v).filter(|v| on && v.is_finite());
    let low = end(b.whisker_low, direction != ErrorDirection::Plus && b.whisker_low <= below);
    (low, end(b.whisker_high, direction != ErrorDirection::Minus && b.whisker_high >= above))
}

fn shows_outliers(form: &BoxForm) -> bool {
    form.bar.map_or(form.outliers.show, |bar| bar.outliers)
}

/// What a line from box to box joins.
#[derive(Copy, Clone)]
enum Joined {
    Mean,
    /// In percent.
    Percentile(f64),
}

impl Joined {
    fn of(self, b: &BoxStats) -> f64 {
        match self {
            Joined::Mean => b.mean,
            Joined::Percentile(p) => quantile_origin(&b.values, p.clamp(0.0, 100.0) / 100.0),
        }
    }
}

/// The lines from box to box that are drawn. There are none on bars that are not on the scale of the data.
fn joined(form: &BoxForm) -> Vec<(ConnectLine, Joined)> {
    let c = &form.connect;
    let percentiles = c.at.iter().map(|p| (c.percentiles, Joined::Percentile(*p)));
    let all = [(c.mean, Joined::Mean), (c.median, Joined::Percentile(50.0))].into_iter().chain(percentiles);
    let on = form.bar.is_none_or(|bar| bar.value.is_location());
    all.filter_map(|(line, what)| Some((line.filter(|l| on && l.width_pt > 0.0)?, what))).collect()
}

/// The values that the picture of a box reaches to, for the range of the axis.
pub(crate) fn extent(b: &BoxStats, look: &BoxLook) -> impl Iterator<Item = f64> {
    let form = &look.form;
    let mut ends = Vec::new();
    let mut add_pair = |p: Option<(f64, f64)>| ends.extend(p.iter().flat_map(|p| [p.0, p.1]));
    let data = b.values.first().copied().zip(b.values.last().copied());
    add_pair(data.filter(|_| look.show_points || !look.show_box));
    let (low, high) = whisker_ends(b, form);
    if form.bar.is_none() {
        add_pair(b.range.filter(|_| form.style != BoxStyle::NoBox));
        add_pair(b.notch);
        let marks = form.marks.shown();
        ends.extend(marks.map(|(p, _)| quantile_origin(&b.values, p / 100.0)));
    }
    ends.extend(low.into_iter().chain(high));
    ends.extend(b.outliers.iter().filter(|_| shows_outliers(form)));
    // A bar can stand for a number that is not on the scale of the data.
    ends.extend(b.bar);
    let mut inner = Vec::new();
    if form.bar.is_none() {
        inner.extend([b.median, b.mean]);
    }
    inner.extend(joined(form).iter().map(|(_, what)| what.of(b)));
    // Only what is further out than the rest: a mean between values that a log axis cannot show is no end of the axis.
    for v in inner {
        if !(ends.iter().any(|e| *e <= v) && ends.iter().any(|e| *e >= v)) {
            ends.push(v);
        }
    }
    ends.into_iter()
}

/// The page points of one box: `x` in axis units, `y` in the units of the data.
struct Place<'a> {
    pd: &'a PlotData<'a>,
    geom: &'a LayerGeometry,
}

impl Place<'_> {
    fn at(&self, x: f64, y: f64) -> Option<Point> {
        self.geom.checked_data_to_page(self.pd.display_x(x), self.pd.display_y(y))
    }

    /// As [`Place::at`] for the end of a shape that is computed as a distance: one that the axis cannot show (the mean
    /// less an SD below zero on a log axis) is at the end of the axis. `computed` is false for the ends that are among
    /// the data; what the axis cannot show of those is left out, as a point is.
    fn edge(&self, x: f64, y: f64, computed: bool) -> Option<Point> {
        let shown = self.pd.display_y(y);
        if computed && shown.is_finite() && !self.geom.y.scale.accepts(shown) {
            let (low, high) = (self.geom.y.min.min(self.geom.y.max), self.geom.y.min.max(self.geom.y.max));
            return self.geom.checked_data_to_page(self.pd.display_x(x), if shown >= high { high } else { low });
        }
        self.at(x, y)
    }
}

/// Path data of lines and shapes on the page. A line whose end cannot be placed is left out.
#[derive(Default)]
struct Path(String);

impl Path {
    fn line(&mut self, p: Option<Point>, q: Option<Point>) {
        if let (Some(p), Some(q)) = (p, q) {
            move_to(&mut self.0, p.0, p.1);
            line_to(&mut self.0, q.0, q.1);
        }
    }

    fn polygon(points: &[Option<Point>]) -> Option<Path> {
        let mut path = Path::default();
        for (k, p) in points.iter().enumerate() {
            let (x, y) = (*p)?;
            if k == 0 { move_to(&mut path.0, x, y) } else { line_to(&mut path.0, x, y) }
        }
        path.0.push('Z');
        Some(path)
    }
}

/// Symbols in the order they are drawn; neighbours of one style are one item.
struct Symbols<'a> {
    place: &'a Place<'a>,
    x: f64,
    edge_width: f64,
    items: Vec<(SymbolStyle, String)>,
}

impl Symbols<'_> {
    fn add(
        &mut self,
        values: impl IntoIterator<Item = f64>,
        shape: SymbolShape,
        size: f64,
        filled: bool,
        color: Color,
    ) {
        for v in values {
            let Some(p) = self.place.at(self.x, v) else { continue };
            let style = SymbolStyle {
                shape,
                size_pt: size,
                color,
                filled,
                interior: None,
                fill_color: None,
                edge_width_pt: self.edge_width,
                every: 1,
            };
            if self.items.last().is_none_or(|(s, _)| *s != style) {
                self.items.push((style, String::new()));
            }
            let (_, d) = self.items.last_mut().expect("one was just added");
            symbol_path(d, shape, p.0, p.1, size);
        }
    }

    fn draw(self, out: &mut Vec<Item>) {
        out.extend(self.items.into_iter().filter(|(_, d)| !d.is_empty()).map(|(style, d)| symbol_item(d, &style)));
    }
}

/// The boxes of a plot. With Origin's defaults each is a box from the 25th to the 75th percentile with the median across
/// it, whiskers with caps and a cross at their ends, the mean as a small open square and the outliers as crosses, all in
/// the plot's colour (measured in Origin).
pub(crate) fn draw_box(out: &mut Vec<Item>, pd: &PlotData, geom: &LayerGeometry) {
    for b in pd.boxed.iter().chain(&pd.gboxes) {
        draw_one_box(out, &Place { pd, geom }, b);
    }
}

fn draw_one_box(out: &mut Vec<Item>, place: &Place, b: &BoxStats) {
    let look = &place.pd.plot.decor.boxes;
    let form = &look.form;
    let color = place.pd.plot.symbol.color;
    let width = place.pd.plot.line.width_pt.max(0.5);
    let symbols = || Symbols { place, x: b.pos, edge_width: width, items: Vec::new() };
    if look.show_box {
        match b.bar {
            Some(top) => draw_shape(out, look.fill, Stroke::solid(color, width), bar_shape(place, b, top)),
            None if form.bar.is_none() => {
                draw_shape(out, look.fill, Stroke::solid(color, width), box_shape(place, b, form))
            }
            // The data do not have the value of the bar.
            None => {}
        }
        let lines = box_lines(place, b, form);
        if !lines.0.is_empty() {
            out.push(Item::Path { d: lines.0, fill: None, stroke: Some(Stroke::solid(color, width)) });
        }
        let mut marks = symbols();
        draw_ends_and_outliers(&mut marks, b, form, color);
        marks.draw(out);
    }
    if look.show_points {
        let mut d = String::new();
        for (k, v) in b.values.iter().enumerate() {
            if let Some(p) = place.at(b.pos + crate::data::spread(k) * b.width * BOX_POINTS_WIDTH, *v) {
                symbol_path(&mut d, look.point_shape, p.0, p.1, look.point_size_pt);
            }
        }
        if !d.is_empty() {
            let style = SymbolStyle {
                shape: look.point_shape,
                size_pt: look.point_size_pt,
                color,
                filled: true,
                interior: None,
                fill_color: None,
                edge_width_pt: width,
                every: 1,
            };
            out.push(symbol_item(d, &style));
        }
    }
    if form.bar.is_some() {
        return;
    }
    let mut marks = symbols();
    for (p, shape) in form.marks.shown() {
        let m = &form.marks;
        marks.add([quantile_origin(&b.values, p / 100.0)], shape, m.size_pt, m.filled, m.color.unwrap_or(color));
    }
    if form.mean_symbol {
        let mean_color = look.mean_color.unwrap_or(color);
        marks.add([b.mean], look.mean_shape, look.mean_size_pt, look.mean_filled, mean_color);
    }
    marks.draw(out);
}

enum Shape {
    Rect(Rect),
    Path(Path),
}

fn draw_shape(out: &mut Vec<Item>, fill: Option<Color>, stroke: Stroke, shape: Option<Shape>) {
    match shape {
        Some(Shape::Rect(rect)) => out.push(Item::Rect { rect, fill, stroke: Some(stroke) }),
        Some(Shape::Path(path)) => out.push(Item::Path { d: path.0, fill, stroke: Some(stroke) }),
        None => {}
    }
}

fn rect((a, c): (Point, Point)) -> Shape {
    Shape::Rect(Rect { x: a.0.min(c.0), y: a.1.min(c.1), w: (c.0 - a.0).abs(), h: (c.1 - a.1).abs() })
}

/// The left and right edge of a box.
fn sides(b: &BoxStats) -> (f64, f64) {
    (b.pos - b.width / 2.0, b.pos + b.width / 2.0)
}

/// The outline of the box; `None` for the styles without one.
fn box_shape(place: &Place, b: &BoxStats, form: &BoxForm) -> Option<Shape> {
    let (low, high) = b.range?;
    let (l, r) = sides(b);
    let computed = form.style.has_range() && form.range.kind.is_distance();
    match form.style {
        BoxStyle::NoBox | BoxStyle::IShaped => None,
        BoxStyle::Box => Some(rect(place.edge(l, low, computed).zip(place.edge(r, high, computed))?)),
        BoxStyle::Diamond => {
            let middle = (low + high) / 2.0;
            let corners = [(b.pos, high), (r, middle), (b.pos, low), (l, middle)];
            Path::polygon(&corners.map(|(x, y)| place.edge(x, y, computed))).map(Shape::Path)
        }
        BoxStyle::Notched => {
            let (a, c) = b.notch?;
            let depth = b.width * NOTCH_DEPTH;
            // Clockwise from the upper left corner. The notch of a small sample goes beyond the box, as in the paper.
            // The quartiles and the median are among the data, the ends of the notch are computed.
            let corners = [
                (l, high, false),
                (r, high, false),
                (r, c, true),
                (r - depth, b.median, false),
                (r, a, true),
                (r, low, false),
                (l, low, false),
                (l, a, true),
                (l + depth, b.median, false),
                (l, c, true),
            ];
            Path::polygon(&corners.map(|(x, y, computed)| place.edge(x, y, computed))).map(Shape::Path)
        }
    }
}

/// The bar from 0, or from the lower end of an axis without a 0.
fn bar_shape(place: &Place, b: &BoxStats, top: f64) -> Option<Shape> {
    let (l, r) = sides(b);
    Some(rect(place.edge(l, 0.0, true).zip(place.at(r, top))?))
}

/// Half the width of a box at the height `y`.
fn half_width(b: &BoxStats, form: &BoxForm, y: f64) -> f64 {
    let half = b.width / 2.0;
    match (form.style, b.range) {
        (BoxStyle::Diamond, Some((low, high))) if high > low => {
            half * (1.0 - ((2.0 * y - low - high) / (high - low)).abs()).max(0.0)
        }
        (BoxStyle::Notched, _) => half - b.width * NOTCH_DEPTH,
        _ => half,
    }
}

/// The lines of a box: those of an I-shaped box, the median and mean lines and the whiskers with their caps.
fn box_lines(place: &Place, b: &BoxStats, form: &BoxForm) -> Path {
    let mut path = Path::default();
    let mut across = |y: f64, half: f64| path.line(place.at(b.pos - half, y), place.at(b.pos + half, y));
    if form.bar.is_none() {
        let half = b.width / 2.0;
        if let Some((low, high)) = b.range.filter(|_| form.style == BoxStyle::IShaped) {
            across(low, half);
            across(high, half);
        }
        if form.style.has_range() && form.range.kind == RangeKind::Perc10_25_75_90 {
            across(b.q1, half_width(b, form, b.q1));
            across(b.q3, half_width(b, form, b.q3));
        }
        // The notches point at the median: Origin draws no line between them.
        if form.median_line && form.style != BoxStyle::Notched {
            across(b.median, half_width(b, form, b.median));
        }
        if form.mean_line {
            across(b.mean, half_width(b, form, b.mean));
        }
    }
    let (low, high) = whisker_ends(b, form);
    // A whisker starts at the edge of the box. Without a box, or where it ends inside the box, it starts in the middle.
    let spread = form.bar.as_ref().map_or(&form.whisker, |bar| &bar.error);
    let computed = spread.kind.is_distance();
    let middle = b.bar.unwrap_or(if computed { b.mean } else { b.median });
    let closed = form.bar.is_none() && !matches!(form.style, BoxStyle::NoBox | BoxStyle::IShaped);
    let (from_low, from_high) = b.range.filter(|_| closed).unwrap_or((f64::INFINITY, f64::NEG_INFINITY));
    let mut whisker = |end: f64, edge: Option<f64>| {
        let from = match edge {
            Some(edge) => place.edge(b.pos, edge, form.style.has_range() && form.range.kind.is_distance()),
            None => place.edge(b.pos, middle, computed),
        };
        path.line(from, place.edge(b.pos, end, computed));
    };
    if let Some(high) = high {
        whisker(high, Some(from_high).filter(|from| high >= *from && from.is_finite()));
    }
    if let Some(low) = low {
        whisker(low, Some(from_low).filter(|from| low <= *from && from.is_finite()));
    }
    let cap = form.caps_pct.map_or(BOX_CAP, |pct| b.width * pct.clamp(0.0, 100.0) / 100.0) / 2.0;
    if cap > 0.0 {
        for end in [low, high].into_iter().flatten() {
            path.line(place.at(b.pos - cap, end), place.at(b.pos + cap, end));
        }
    }
    path
}

fn draw_ends_and_outliers(marks: &mut Symbols, b: &BoxStats, form: &BoxForm, color: Color) {
    let at_data = matches!(form.whisker.kind, RangeKind::Outlier | RangeKind::MinMax);
    if form.end_marks && at_data && form.bar.is_none() {
        let (low, high) = whisker_ends(b, form);
        marks.add(low.into_iter().chain(high), SymbolShape::Cross, BOX_CROSS_PT, false, color);
    }
    if !shows_outliers(form) {
        return;
    }
    let OutlierLook { shape, size_pt, filled, extreme_shape, .. } = form.outliers;
    let usual = form.outliers.color.unwrap_or(color);
    let (extreme, others): (Vec<f64>, Vec<f64>) = b.outliers.iter().partition(|v| is_extreme(**v, (b.q1, b.q3)));
    if extreme_shape.is_none() && form.outliers.extreme_color.is_none() {
        marks.add(b.outliers.iter().copied(), shape, size_pt, filled, usual);
    } else {
        marks.add(others, shape, size_pt, filled, usual);
        let own = form.outliers.extreme_color.unwrap_or(usual);
        marks.add(extreme, extreme_shape.unwrap_or(shape), size_pt, filled, own);
    }
}

/// The lines that join the means, medians or percentiles of the boxes of a layer. A box chart with one plot for each box
/// is joined from plot to plot; the settings are those of its first plot.
pub(crate) fn draw_connect_lines(out: &mut Vec<Item>, pds: &[PlotData], geom: &LayerGeometry) {
    let boxes = || pds.iter().filter(|pd| pd.plot.kind == PlotKind::Box);
    let mut chains: Vec<Vec<(&PlotData, &BoxStats)>> = Vec::new();
    chains.push(boxes().filter_map(|pd| Some((pd, pd.boxed.as_ref()?))).collect());
    let mut together: Vec<(&PlotData, &BoxStats)> = Vec::new();
    for pd in boxes() {
        let own = pd.gboxes.iter().map(|b| (pd, b));
        if pd.plot.decor.boxes.form.connect.within_subgroup {
            chains.push(own.collect());
        } else {
            together.extend(own);
        }
    }
    together.sort_by(|a, b| a.1.pos.total_cmp(&b.1.pos));
    chains.push(together);
    for chain in chains.iter().filter(|c| c.len() > 1) {
        let color = chain[0].0.plot.symbol.color;
        for (line, what) in joined(&chain[0].0.plot.decor.boxes.form) {
            // One path for each run of boxes, so that the dashes go on from box to box.
            let mut path = Path::default();
            let points: Vec<Option<Point>> =
                chain.iter().map(|(pd, b)| Place { pd, geom }.at(b.pos, what.of(b))).collect();
            for run in points.split(Option::is_none).filter(|r| r.len() > 1) {
                for (k, (x, y)) in run.iter().flatten().enumerate() {
                    if k == 0 { move_to(&mut path.0, *x, *y) } else { line_to(&mut path.0, *x, *y) }
                }
            }
            if !path.0.is_empty() {
                let style = LineStyle {
                    color: line.color.unwrap_or(color),
                    width_pt: line.width_pt,
                    dash: line.dash,
                    connect: Connect::Straight,
                    sort_x: false,
                };
                out.push(Item::Path { d: path.0, fill: None, stroke: Some(line_stroke(&style)) });
            }
        }
    }
}
