//! Violin plots (graphing spec 14.22): each plot's Y column drawn as a mirrored kernel density
//! silhouette standing at 1, 2, 3, ... like the box chart, with marks inside that depend on the
//! kind ([`ViolinInner`]).
//!
//! Origin documents the Gaussian kernel and the bandwidth rule (Scott, `argos_calc::kde`) and
//! that the curve extends past the data by a number of bandwidths; the look is not documented.
//! Every choice below that Origin does not give is Argos's own and unmeasured: they are named
//! `VIOLIN_*` and listed in the spec.

use crate::data::{BoxStats, PlotData, box_stats};
use crate::fill::{fill_polygon, fill_rect};
use crate::plots::{symbol_item, symbol_path};
use crate::scene::{Anchor, Item, Stroke, line_to, move_to};
use crate::{LayerGeometry, Rect, TextMeasurer};
use argos_calc::kde::kernel_density;
use argos_core::graph::{Font, Legend, LegendPosition, PlotKind, SymbolShape, SymbolStyle, ViolinInner};
use argos_core::violin_style::{MAX_EXTEND_PCT, MAX_SCALE_PCT, ViolinScale, ViolinStyle};
use argos_core::{Color, Project};

/// Width of the widest part of the largest violin at "Scale to Maximum" 100, in X axis units: the same
/// 0.8 of the spacing as a box (Argos's choice, unmeasured). With Origin's "Width" scaling (Argos's
/// default; Origin's is not documented) every violin has this width.
pub(crate) const VIOLIN_WIDTH: f64 = crate::data::BOX_WIDTH;
/// Width of the box inside a violin and of the half box of a half violin, in X axis units.
const VIOLIN_BOX_WIDTH: f64 = 0.12;
/// The tint of the silhouette's automatic fill: the plot colour this far towards white.
const VIOLIN_FILL_TINT: f64 = 0.6;
/// Diameter of the median marker and of the points of a violin with points, in pt.
const VIOLIN_MEDIAN_PT: f64 = 5.0;
const VIOLIN_POINT_PT: f64 = 3.0;
/// Width of the lines of the marks inside, in pt (sticks are thinner).
const VIOLIN_MARK_PT: f64 = 1.0;
const VIOLIN_STICK_PT: f64 = 0.5;
/// How far points spread across the local width of the silhouette (0.8 of it).
const VIOLIN_POINT_SPREAD: f64 = 0.8;
/// The half box of a half violin stands this far left of the middle line.
const VIOLIN_HALF_GAP: f64 = 0.04;

/// What a violin plot draws, from the finite, unmasked, visible values of its Y column.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ViolinData {
    /// The values, ascending.
    pub values: Vec<f64>,
    /// The Y values where the density was evaluated, ascending; empty when the column has no
    /// usable bandwidth (fewer than two values or no spread): then there is no silhouette. Also
    /// empty for a split violin, whose curves are in `split`.
    pub grid: Vec<f64>,
    /// The density at each grid point.
    pub density: Vec<f64>,
    /// Half the width of the silhouette at each grid point, in X axis units.
    pub half_width: Vec<f64>,
    /// The bandwidth of the kernel.
    pub bandwidth: Option<f64>,
    /// The left and right half of a split violin ("Inner Split by").
    pub split: Option<Box<[ViolinHalf; 2]>>,
}

/// One half of a split violin: the rows with one value of the split column.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ViolinHalf {
    /// The value of the split column, as the legend writes it.
    pub level: String,
    pub data: ViolinData,
    /// The box statistics of this half; `None` without values.
    pub stats: Option<BoxStats>,
}

/// The two halves of the rows of a split violin: the value of the split column and the data of its rows.
pub(crate) type Halves = [(String, Vec<f64>); 2];

/// The values of each half of a violin with "Inner Split by". `None` when the plot is not split:
/// no split column, a half violin (it has no second side), or a column that no longer holds
/// exactly two values. Masked rows are left out, and rows whose split cell is empty.
pub(crate) fn halves(project: &Project, pd: &PlotData) -> Option<Halves> {
    if pd.plot.kind == PlotKind::HalfViolin {
        return None;
    }
    // The split column must be in the sheet of the violin's Y column: its rows are the rows of the halves.
    let split = argos_core::violin_style::split_in_sheet(project, pd.plot.y, pd.plot.decor.violin.split_by);
    let by = project.column(split?)?;
    let levels = argos_core::violin_style::split_levels(by)?;
    let mut out = levels.map(|l| (l, Vec::new()));
    for r in pd.rows().filter(|r| !pd.mask.is_some_and(|m| m.contains(r))) {
        let v = pd.y[r];
        let Some(level) = argos_core::indexed::level_text(by, r) else { continue };
        if let Some(half) = out.iter_mut().find(|(l, _)| *l == level).filter(|_| v.is_finite()) {
            half.1.push(v);
        }
    }
    Some(out)
}

/// A percentage of the settings that can be used: at least 0 and at most `max`.
fn percent(v: f64, max: f64) -> f64 {
    if v.is_finite() { v.clamp(0.0, max) } else { 0.0 }
}

impl ViolinData {
    /// The curve of `values`, its widest part [`VIOLIN_WIDTH`] times "Scale to Maximum";
    /// [`scale_layer`] then applies the "Scale" mode.
    fn of(values: &[f64], style: &ViolinStyle) -> ViolinData {
        let mut v: Vec<f64> = values.iter().copied().filter(|x| x.is_finite()).collect();
        v.sort_by(|a, b| a.total_cmp(b));
        let mut out = ViolinData {
            values: v,
            grid: Vec::new(),
            density: Vec::new(),
            half_width: Vec::new(),
            bandwidth: None,
            split: None,
        };
        let extend = percent(style.extend_pct, MAX_EXTEND_PCT);
        let Some(d) = kernel_density(&out.values, style.bandwidth.to_calc(), extend) else { return out };
        let peak = d.density.iter().copied().fold(0.0, f64::max);
        if !(peak > 0.0 && peak.is_finite() && d.grid.iter().all(|y| y.is_finite())) {
            return out;
        }
        let max = percent(style.scale_max_pct, MAX_SCALE_PCT) / 100.0;
        out.half_width = d.density.iter().map(|f| f / peak * VIOLIN_WIDTH / 2.0 * max).collect();
        out.grid = d.grid;
        out.density = d.density;
        out.bandwidth = Some(d.bandwidth);
        out
    }

    /// The violin of a plot: one curve of `values`, or one for each of its `halves`.
    pub fn of_plot(values: &[f64], halves: Option<Halves>, style: &ViolinStyle, pos: f64, label: &str) -> ViolinData {
        let Some(halves) = halves else { return ViolinData::of(values, style) };
        let half = |(level, v): (String, Vec<f64>)| ViolinHalf {
            stats: box_stats(&v, pos, label.to_string()),
            data: ViolinData::of(&v, style),
            level,
        };
        let mut all: Vec<f64> = halves.iter().flat_map(|h| h.1.iter().copied()).collect();
        all.sort_by(|a, b| a.total_cmp(b));
        ViolinData {
            values: all,
            grid: Vec::new(),
            density: Vec::new(),
            half_width: Vec::new(),
            bandwidth: None,
            split: Some(Box::new(halves.map(half))),
        }
    }

    /// The curves: the violin's own, or those of its halves.
    fn curves(&self) -> Vec<&ViolinData> {
        match &self.split {
            Some(h) => h.iter().map(|h| &h.data).collect(),
            None => vec![self],
        }
    }

    /// The curves, mutably: see [`ViolinData::curves`].
    fn curves_mut(&mut self) -> Vec<&mut ViolinData> {
        if self.split.is_none() {
            return vec![self];
        }
        self.split.as_deref_mut().map_or_else(Vec::new, |h| h.iter_mut().map(|h| &mut h.data).collect())
    }

    /// The area of the silhouette of both sides, by the trapezoid rule over the grid.
    fn area(&self) -> f64 {
        self.grid.windows(2).zip(self.half_width.windows(2)).map(|(g, w)| (g[1] - g[0]) * (w[0] + w[1])).sum()
    }

    /// The lowest and highest Y the plot reaches: the ends of the curve, or of the data without one.
    pub fn y_extent(&self) -> Option<(f64, f64)> {
        let ends = self.curves().into_iter().filter_map(|c| match (c.grid.first(), c.grid.last()) {
            (Some(&lo), Some(&hi)) => Some((lo, hi)),
            _ => Some((*c.values.first()?, *c.values.last()?)),
        });
        ends.reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
    }

    /// The widest half width of the plot's curves.
    pub fn max_half_width(&self) -> f64 {
        self.curves().into_iter().flat_map(|c| c.half_width.iter().copied()).fold(0.0, f64::max)
    }

    /// Half the width of the silhouette at `y`, interpolated between grid points; 0 outside.
    pub fn half_width_at(&self, y: f64) -> f64 {
        let (Some(&lo), Some(&hi)) = (self.grid.first(), self.grid.last()) else { return 0.0 };
        if !(lo..=hi).contains(&y) {
            return 0.0;
        }
        let i = self.grid.partition_point(|g| *g <= y).clamp(1, self.grid.len() - 1);
        let (a, b) = (self.grid[i - 1], self.grid[i]);
        let t = if b > a { (y - a) / (b - a) } else { 0.0 };
        self.half_width[i - 1] + t * (self.half_width[i] - self.half_width[i - 1])
    }
}

/// The number of values and the area of each curve of `v` that is drawn.
fn sizes(v: &ViolinData) -> impl Iterator<Item = (f64, f64)> + '_ {
    v.curves().into_iter().filter(|c| !c.grid.is_empty()).map(|c| (c.values.len() as f64, c.area()))
}

/// The largest number of values and the largest area of the curves.
fn largest(of: impl Iterator<Item = (f64, f64)>) -> (f64, f64) {
    of.fold((0.0, 0.0), |m, c| (m.0.max(c.0), m.1.max(c.1)))
}

/// The widest half width of any curve of the violins of `plots`.
fn max_half_width(plots: &[PlotData]) -> f64 {
    plots.iter().filter_map(|pd| pd.violin.as_ref()).map(|v| v.max_half_width()).fold(0.0, f64::max)
}

/// Applies "Scale" to the violins of a layer, which [`ViolinData::of`] made equally wide. Count makes
/// the widest part of each curve proportional to its number of values; Area makes every curve as
/// large as the largest one, and the layer is then scaled so that its widest part is as wide as a
/// Width violin would be. The reference is the whole layer, or the violin itself when it is split and
/// "Scale within Plot" is on.
pub(crate) fn scale_layer(plots: &mut [PlotData]) {
    let layer = largest(plots.iter().filter_map(|pd| pd.violin.as_ref()).flat_map(sizes));
    let width = max_half_width(plots);
    let mut area = false;
    for pd in plots.iter_mut() {
        let style = &pd.plot.decor.violin;
        let Some(v) = &mut pd.violin else { continue };
        let (n_max, a_max) = if style.scale_within_plot && v.split.is_some() { largest(sizes(v)) } else { layer };
        let scale = style.scale;
        area |= scale == ViolinScale::Area;
        let apply = |c: &mut ViolinData| {
            if c.grid.is_empty() {
                return;
            }
            let factor = match scale {
                ViolinScale::Width => return,
                ViolinScale::Count => c.values.len() as f64 / n_max,
                ViolinScale::Area => a_max / c.area(),
            };
            for w in &mut c.half_width {
                *w *= factor;
            }
        };
        v.curves_mut().into_iter().for_each(apply);
    }
    if !area {
        return;
    }
    let widest = max_half_width(plots);
    if widest > 0.0 && width > 0.0 {
        for v in plots.iter_mut().filter_map(|pd| pd.violin.as_mut()) {
            for c in v.curves_mut() {
                c.half_width.iter_mut().for_each(|w| *w *= width / widest);
            }
        }
    }
}

/// The fill of a silhouette of `color`: that colour toward white while the Fill settings are plain
/// (Origin's Auto fill is not documented), the colour itself once the plot has a transparency,
/// pattern or gradient, which then apply to it.
pub(crate) fn violin_fill_color(plot: &argos_core::graph::Plot, color: Color) -> Color {
    if plot.decor.fill.is_plain() { color.lerp(&Color::WHITE, VIOLIN_FILL_TINT) } else { color }
}

/// The side of the middle line a curve and its marks take.
#[derive(Copy, Clone, PartialEq)]
enum Side {
    /// Mirrored about the middle.
    Both,
    /// The right half of a half violin, with its half box on the left.
    HalfViolin,
    /// The first and the second half of a split violin.
    Left,
    Right,
}

impl Side {
    /// The factors of the half width at the two edges.
    fn edges(self) -> (f64, f64) {
        match self {
            Side::Both => (-1.0, 1.0),
            Side::HalfViolin | Side::Right => (0.0, 1.0),
            Side::Left => (-1.0, 0.0),
        }
    }
}

/// One violin: the silhouette (filled, outlined in the plot colour), then the marks inside. A split
/// violin draws one half for each value of its split column, in the two colours of the settings.
pub(crate) fn draw_violin(out: &mut Vec<Item>, pd: &PlotData, geom: &LayerGeometry) {
    let (Some(v), Some(b)) = (&pd.violin, &pd.boxed) else { return };
    let at = |x: f64, y: f64| geom.checked_data_to_page(pd.display_x(x), pd.display_y(y));
    match &v.split {
        Some(halves) => {
            let colors = pd.plot.decor.violin.split_colors;
            for ((half, side), color) in halves.iter().zip([Side::Left, Side::Right]).zip(colors) {
                if let Some(stats) = &half.stats {
                    draw_side(out, pd, &half.data, stats, side, color, &at);
                }
            }
        }
        None => {
            let side = if pd.plot.kind == PlotKind::HalfViolin { Side::HalfViolin } else { Side::Both };
            draw_side(out, pd, v, b, side, pd.plot.symbol.color, &at);
        }
    }
}

/// The curve `v` with the statistics `b` on the side `side`, in `color`.
fn draw_side(
    out: &mut Vec<Item>,
    pd: &PlotData,
    v: &ViolinData,
    b: &BoxStats,
    side: Side,
    color: Color,
    at: &dyn Fn(f64, f64) -> Option<(f64, f64)>,
) {
    let Some(inner) = pd.plot.kind.violin_inner() else { return };
    let width = pd.plot.line.width_pt.max(0.5);
    let (lo, hi) = side.edges();

    if v.grid.len() >= 2 {
        let right = v.grid.iter().zip(&v.half_width).map(|(&y, &w)| (b.pos + hi * w, y));
        let left = v.grid.iter().zip(&v.half_width).rev().map(|(&y, &w)| (b.pos + lo * w, y));
        let poly: Vec<(f64, f64)> = right.chain(left).filter_map(|(x, y)| at(x, y)).collect();
        if poly.len() >= 3 {
            fill_polygon(out, &poly, violin_fill_color(pd.plot, color), &pd.plot.decor.fill);
            let mut d = String::new();
            move_to(&mut d, poly[0].0, poly[0].1);
            for p in &poly[1..] {
                line_to(&mut d, p.0, p.1);
            }
            d.push('Z');
            out.push(Item::Path { d, fill: None, stroke: Some(Stroke::solid(color, width)) });
        }
    }

    let line_at = |y: f64| {
        let w = v.half_width_at(y);
        (at(b.pos + lo * w, y), at(b.pos + hi * w, y))
    };
    let seg = |d: &mut String, p: Option<(f64, f64)>, q: Option<(f64, f64)>| {
        if let (Some(p), Some(q)) = (p, q) {
            move_to(d, p.0, p.1);
            line_to(d, q.0, q.1);
        }
    };
    // The median marker of a half of a split violin stands inside its half.
    let median_x = match side {
        Side::Both | Side::HalfViolin => b.pos,
        Side::Left => b.pos - VIOLIN_BOX_WIDTH / 2.0,
        Side::Right => b.pos + VIOLIN_BOX_WIDTH / 2.0,
    };
    match inner {
        ViolinInner::Median => draw_median(out, b, at, color, median_x),
        ViolinInner::Box => {
            // A narrow box on the middle line; the half violin's half box stands left of it, and
            // each half of a split violin has the half of the box on its side.
            let (l, r) = match side {
                Side::HalfViolin => (b.pos - VIOLIN_HALF_GAP - VIOLIN_BOX_WIDTH, b.pos - VIOLIN_HALF_GAP),
                _ => (b.pos + lo * VIOLIN_BOX_WIDTH / 2.0, b.pos + hi * VIOLIN_BOX_WIDTH / 2.0),
            };
            let mid = match side {
                Side::Left | Side::Right => b.pos,
                _ => (l + r) / 2.0,
            };
            let mut d = String::new();
            seg(&mut d, at(mid, b.whisker_low), at(mid, b.whisker_high));
            out.push(Item::Path { d, fill: None, stroke: Some(Stroke::solid(color, VIOLIN_MARK_PT)) });
            if let (Some(p), Some(q)) = (at(l, b.q1), at(r, b.q3)) {
                let rect = crate::Rect { x: p.0.min(q.0), y: p.1.min(q.1), w: (q.0 - p.0).abs(), h: (q.1 - p.1).abs() };
                out.push(Item::Rect { rect, fill: Some(color), stroke: Some(Stroke::solid(color, VIOLIN_MARK_PT)) });
            }
            if let (Some(p), Some(q)) = (at(l, b.median), at(r, b.median)) {
                let mut d = String::new();
                seg(&mut d, Some(p), Some(q));
                out.push(Item::Path { d, fill: None, stroke: Some(Stroke::solid(Color::WHITE, VIOLIN_MARK_PT)) });
            }
        }
        ViolinInner::Quartile => {
            let mut dashed = String::new();
            for y in [b.q1, b.q3] {
                let (p, q) = line_at(y);
                seg(&mut dashed, p, q);
            }
            let mut stroke = Stroke::solid(color, VIOLIN_MARK_PT);
            stroke.dash = vec![3.0, 2.0];
            out.push(Item::Path { d: dashed, fill: None, stroke: Some(stroke) });
            let mut solid = String::new();
            let (p, q) = line_at(b.median);
            seg(&mut solid, p, q);
            out.push(Item::Path { d: solid, fill: None, stroke: Some(Stroke::solid(color, 2.0 * VIOLIN_MARK_PT)) });
        }
        ViolinInner::Stick => {
            let mut d = String::new();
            for &y in &v.values {
                let (p, q) = line_at(y);
                seg(&mut d, p, q);
            }
            if !d.is_empty() {
                out.push(Item::Path { d, fill: None, stroke: Some(Stroke::solid(color, VIOLIN_STICK_PT)) });
            }
        }
        ViolinInner::Point => {
            // Each value a dot at its height, spread across the local width by the golden ratio
            // sequence, so the picture is the same every time.
            let mut d = String::new();
            for (i, &y) in v.values.iter().enumerate() {
                let t = (i as f64 * 0.618_033_988_749_894_9).fract();
                let w = v.half_width_at(y) * VIOLIN_POINT_SPREAD;
                let x = b.pos + (lo + t * (hi - lo)) * w;
                if let Some(p) = at(x, y) {
                    symbol_path(&mut d, SymbolShape::Circle, p.0, p.1, VIOLIN_POINT_PT);
                }
            }
            if !d.is_empty() {
                let style = SymbolStyle {
                    shape: SymbolShape::Circle,
                    size_pt: VIOLIN_POINT_PT,
                    color,
                    filled: true,
                    interior: None,
                    fill_color: None,
                    edge_width_pt: 0.5,
                    every: 1,
                };
                out.push(symbol_item(d, &style));
            }
            draw_median(out, b, at, color, median_x);
        }
    }
}

/// Draws the legend of split violins in frame `f`: the two values of the split column, each with a box
/// of its colour, instead of one entry per violin. Returns false, drawing nothing, when the legend
/// lists the plots as usual (no split violin, or a legend text of its own).
pub(crate) fn draw_split_legend(
    out: &mut Vec<Item>,
    lg: &Legend,
    entries: &[&PlotData],
    f: Rect,
    m: &dyn TextMeasurer,
) -> bool {
    // A legend text, a title or several columns are drawn by the usual legend, which lists the plots.
    if lg.text.is_some() || lg.title.is_some() || lg.columns > 1 {
        return false;
    }
    // The levels replace the plots only when every plot of the legend is a split violin with the same two
    // levels and colours; a scatter or an unsplit violin beside them keeps its entry.
    let Some(first) = entries.first().and_then(|pd| Some((pd.violin.as_ref()?.split.as_deref()?, pd.plot))) else {
        return false;
    };
    let levels = |halves: &[ViolinHalf]| halves.iter().map(|h| h.level.clone()).collect::<Vec<_>>();
    let same = entries.iter().all(|pd| {
        pd.plot.decor.violin.split_colors == first.1.decor.violin.split_colors
            && pd.violin.as_ref().and_then(|v| v.split.as_deref()).is_some_and(|h| levels(h) == levels(first.0))
    });
    if !same {
        return false;
    }
    let (halves, plot) = first;
    if let LegendPosition::ManualTopLeft { x, y } = lg.position {
        crate::legend_anchor::place(out, m, f, (x, y), |out, position| {
            let lg = Legend { position, ..lg.clone() };
            draw_split_legend(out, &lg, entries, f, m);
        });
        return true;
    }
    let fs = lg.font.size_pt;
    let (pad, row_h, sample) = (0.4 * fs, 1.3 * fs, 1.6 * fs);
    let text = halves.iter().map(|h| crate::text::width(m, &h.level, &lg.font, fs)).fold(0.0, f64::max);
    let (w, h) = (3.0 * pad + sample + text, 2.0 * pad + 2.0 * row_h);
    let edge = 0.8 * fs;
    let (x0, y0) = match lg.position {
        LegendPosition::Automatic => {
            let (x, y) = Legend::AUTOMATIC_ANCHOR;
            (f.x + x * f.w, f.y + y * f.h)
        }
        LegendPosition::TopLeft => (f.x + edge, f.y + edge),
        LegendPosition::TopRight => (f.x + f.w - edge - w, f.y + edge),
        LegendPosition::BottomLeft => (f.x + edge, f.y + f.h - edge - h),
        LegendPosition::BottomRight => (f.x + f.w - edge - w, f.y + f.h - edge - h),
        LegendPosition::ManualTopLeft { x, y } => (f.x + x * f.w, f.y + y * f.h),
        LegendPosition::Manual { x, y } => (f.x + x * f.w - w / 2.0, f.y + y * f.h - h / 2.0),
    };
    if lg.background.is_some() || lg.frame {
        let (color, width) = lg.frame_line.unwrap_or((lg.font.color, 0.75));
        let stroke = lg.frame.then(|| Stroke::solid(color, width));
        out.push(Item::Rect { rect: Rect { x: x0, y: y0, w, h }, fill: lg.background, stroke });
    }
    for (k, (half, color)) in halves.iter().zip(plot.decor.violin.split_colors).enumerate() {
        let cy = y0 + pad + row_h * (k as f64 + 0.5);
        fill_rect(
            out,
            Rect { x: x0 + pad, y: cy - fs / 2.0, w: sample, h: fs },
            violin_fill_color(plot, color),
            &plot.decor.fill,
            Some(Stroke::solid(color, plot.line.width_pt.max(0.5))),
        );
        let baseline = cy + (crate::text::ASCENT - crate::text::DESCENT) / 2.0 * fs;
        let font = if lg.text_color_follows_plot { Font { color, ..lg.font.clone() } } else { lg.font.clone() };
        crate::text::place(out, m, &half.level, &font, fs, (x0 + 2.0 * pad + sample, baseline), Anchor::Start, 0.0);
    }
    true
}

/// The median marker: a white dot with an outline in the plot colour.
fn draw_median(out: &mut Vec<Item>, b: &BoxStats, at: &dyn Fn(f64, f64) -> Option<(f64, f64)>, color: Color, x: f64) {
    if let Some(p) = at(x, b.median) {
        let mut d = String::new();
        symbol_path(&mut d, SymbolShape::Circle, p.0, p.1, VIOLIN_MEDIAN_PT);
        out.push(Item::Path { d, fill: Some(Color::WHITE), stroke: Some(Stroke::solid(color, VIOLIN_MARK_PT)) });
    }
}
