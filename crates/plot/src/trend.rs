//! On-graph trendlines (T43, graphing spec 18.11): the fitted or averaged curve of a plot and its
//! equation / R-squared label.
//!
//! The fit uses the plotted points as drawn (offsets, multipliers and stacking applied, before the
//! axis scale), left out when masked, filtered, or not finite. The curve is sampled at 200 places
//! evenly spaced along the X axis' own scale (so a log axis gets geometric spacing) between the
//! smallest and largest X of those points, and goes through the layer transform like the data.

use crate::LayerGeometry;
use crate::data::PlotData;
use crate::fonts::TextMeasurer;
use crate::plots::line_stroke;
use crate::scene::{Anchor, Item, ItemList, ObjectKind, SceneObject, line_to, move_to};
use argos_calc::correlation::{CorrKind, correlation};
use argos_calc::trend::{self, TrendKind};
use argos_core::Color;
use argos_core::graph::{Font, Layer, LineStyle, Trendline};
use std::collections::BTreeSet;

/// Number of places a fitted curve is evaluated at.
const SAMPLES: usize = 200;
/// Page coordinates are limited to this magnitude so a fast-growing curve stays finite.
const LIMIT: f64 = 1.0e5;
/// Gap between the layer's top-left corner and the first label line, in points.
const LABEL_MARGIN: f64 = 6.0;

/// The plotted, unmasked, finite points of a plot, as drawn.
pub(crate) fn points(pd: &PlotData) -> (Vec<f64>, Vec<f64>) {
    points_but(pd, None)
}

/// [`points`] without the rows of `left_out`.
pub(crate) fn points_but(pd: &PlotData, left_out: Option<&BTreeSet<usize>>) -> (Vec<f64>, Vec<f64>) {
    let mut xs = Vec::new();
    let mut ys = Vec::new();
    for r in pd.rows() {
        if [pd.mask, left_out].into_iter().flatten().any(|m| m.contains(&r)) {
            continue;
        }
        let (x, y) = (pd.x_at(r), pd.y_at(r));
        if x.is_finite() && y.is_finite() {
            xs.push(x);
            ys.push(y);
        }
    }
    (xs, ys)
}

/// The curve of one trendline as data points, and its label text (empty when nothing is shown).
pub(crate) fn curve(t: &Trendline, xs: &[f64], ys: &[f64], geom: &LayerGeometry) -> Option<(Vec<(f64, f64)>, String)> {
    if let TrendKind::MovingAverage { window } = t.kind {
        let pts = trend::moving_average(xs, ys, usize::from(window));
        return (pts.len() >= 2).then_some((pts, String::new()));
    }
    let fit = trend::fit(t.kind, xs, ys)?;
    let lo = xs.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let (u0, u1) = (geom.x.to_unit(lo), geom.x.to_unit(hi));
    let on_axis = u0.is_finite() && u1.is_finite() && geom.polar.is_none();
    let pts = (0..SAMPLES)
        .map(|i| {
            let f = i as f64 / (SAMPLES - 1) as f64;
            let x = if on_axis { geom.x.from_unit(u0 + f * (u1 - u0)) } else { lo + f * (hi - lo) };
            (x, fit.eval(x))
        })
        .collect();
    // The equation and R-square share the first line; Pearson's r and the adjusted R-square each take a line of
    // their own (T313), so the label lines are separated by '\n'.
    let mut parts = Vec::new();
    if t.show_equation {
        parts.push(fit.equation(4));
    }
    if t.show_r2
        && let Some(r2) = fit.r2
    {
        parts.push(format!("R\\+(2) = {}", trend::sig_str(r2, 4)));
    }
    let mut lines = Vec::new();
    if !parts.is_empty() {
        lines.push(parts.join(", "));
    }
    // Pearson's r and the adjusted R-square of a straight line (T313). Pearson's r is the correlation code's
    // (its sign is the slope's); the adjusted R-square uses the fit's R-square and its points.
    if t.kind == TrendKind::Linear
        && let Some(r2) = fit.r2
    {
        if t.show_r {
            let r = correlation(xs, ys, CorrKind::Pearson).r;
            if r.is_finite() {
                lines.push(format!("Pearson's r = {}", trend::sig_str(r, 4)));
            }
        }
        if t.show_adj_r2 && fit.n > 2 {
            let adj = 1.0 - (1.0 - r2) * (fit.n - 1) as f64 / (fit.n - 2) as f64;
            lines.push(format!("Adj. R\\+(2) = {}", trend::sig_str(adj, 4)));
        }
    }
    Some((pts, lines.join("\n")))
}

fn clamp(p: (f64, f64)) -> (f64, f64) {
    (p.0.clamp(-LIMIT, LIMIT), p.1.clamp(-LIMIT, LIMIT))
}

fn has_trendlines(pd: &PlotData) -> bool {
    !pd.plot.decor.trendlines.is_empty() && plots_data_pairs(pd)
}

/// Whether the plot draws its X and Y columns as the pairs of data they are (a scatter, a line, a symbol plot).
/// Not a pie, box, violin, ridge, hex or histogram plot, and not a column scatter, whose X is its column position with
/// a jitter. Trendlines and the prediction ellipse are drawn only where this holds.
pub(crate) fn plots_data_pairs(pd: &PlotData) -> bool {
    pd.pie.is_none()
        && pd.boxed.is_none()
        && pd.gboxes.is_empty()
        && pd.violin.is_none()
        && pd.ridge.is_none()
        && pd.hex.is_none()
        && pd.hist_raw.is_none()
        && pd.column_at.is_none()
}

/// The number of label lines a layer's trendlines write (the layers that share a frame stack their
/// labels, so a later layer starts below this many lines).
pub(crate) fn label_lines(pds: &[PlotData], geom: &LayerGeometry) -> usize {
    if geom.polar.is_some() || geom.ternary.is_some() {
        return 0;
    }
    let mut n = 0;
    for pd in pds.iter().filter(|pd| has_trendlines(pd)) {
        let (xs, ys) = points(pd);
        n += pd
            .plot
            .decor
            .trendlines
            .iter()
            .filter_map(|t| curve(t, &xs, &ys, geom))
            .map(|(_, text)| text.split('\n').filter(|line| !line.is_empty()).count())
            .sum::<usize>();
    }
    n
}

/// A computed label, deferred until the overlay is drawn so it can move outside the plot frame.
pub(crate) struct Label {
    plot: usize,
    trendline: usize,
    text: String,
    font: Font,
    at: (f64, f64),
}

pub(crate) struct Env<'a> {
    pub objects: &'a mut Vec<SceneObject>,
    pub layer: usize,
    pub measurer: &'a dyn TextMeasurer,
}

/// Draws the trendline curves and returns their labels, one label per written line: the
/// equation with R-square, Pearson's r and the adjusted R-square each take a line. They go from the top left
/// corner down, below the `first_line` lines that earlier layers of the same frame wrote.
pub(crate) fn draw(
    out: &mut Vec<Item>,
    layer: &Layer,
    pds: &[PlotData],
    geom: &LayerGeometry,
    first_line: usize,
    env: Env<'_>,
) -> Vec<Label> {
    let mut labels = Vec::new();
    if geom.polar.is_some() || geom.ternary.is_some() {
        return labels;
    }
    let font = &layer.legend.font;
    let mut line = first_line;
    for pd in pds {
        if !has_trendlines(pd) {
            continue;
        }
        let (xs, ys) = points(pd);
        let plot = layer.plots.iter().position(|p| std::ptr::eq(p, pd.plot)).unwrap_or(0);
        for (trendline, t) in pd.plot.decor.trendlines.iter().enumerate() {
            let Some((pts, text)) = curve(t, &xs, &ys, geom) else { continue };
            let color: Color = t.color.unwrap_or_else(|| crate::rug::plot_color(pd.plot));
            let mut d = String::new();
            let mut pen_down = false;
            for (x, y) in pts {
                match geom.checked_data_to_page(x, y) {
                    Some(p) => {
                        let (px, py) = clamp(p);
                        if pen_down {
                            line_to(&mut d, px, py);
                        } else {
                            move_to(&mut d, px, py);
                            pen_down = true;
                        }
                    }
                    None => pen_down = false,
                }
            }
            if !d.is_empty() && t.width_pt > 0.0 {
                let style = LineStyle { dash: t.dash, ..LineStyle::solid(color, t.width_pt) };
                let start = out.len();
                out.push(Item::Path { d, fill: None, stroke: Some(line_stroke(&style)) });
                let object = env.objects.len();
                crate::hit::record(
                    env.objects,
                    out,
                    start,
                    ObjectKind::TrendlineCurve { plot, trendline },
                    env.layer,
                    ItemList::Plots,
                    &[],
                    env.measurer,
                );
                if let Some(object) = env.objects.get_mut(object) {
                    // Include the visible stroke, including a thick horizontal constant fit.
                    let pad = t.width_pt / 2.0;
                    object.bounds.x -= pad;
                    object.bounds.y -= pad;
                    object.bounds.w += 2.0 * pad;
                    object.bounds.h += 2.0 * pad;
                }
            }
            let size = font.size_pt;
            let f = geom.frame;
            let font = Font { color, ..font.clone() };
            for text in text.split('\n').filter(|text| !text.is_empty()) {
                let at = (
                    f.x + LABEL_MARGIN + t.label_offset_pt.0,
                    f.y + LABEL_MARGIN + size + line as f64 * size * 1.3 + t.label_offset_pt.1,
                );
                labels.push(Label { plot, trendline, text: text.to_string(), font: font.clone(), at });
                line += 1;
            }
        }
    }
    labels
}

/// Draws the computed labels as pickable overlay objects without re-fitting their curves.
pub(crate) fn draw_labels(
    out: &mut Vec<Item>,
    objects: &mut Vec<SceneObject>,
    layer: usize,
    labels: Vec<Label>,
    m: &dyn TextMeasurer,
) {
    for label in labels {
        let start = out.len();
        crate::text::place(out, m, &label.text, &label.font, label.font.size_pt, label.at, Anchor::Start, 0.0);
        crate::hit::record(
            objects,
            out,
            start,
            ObjectKind::TrendlineLabel { plot: label.plot, trendline: label.trendline },
            layer,
            ItemList::Overlay,
            &[],
            m,
        );
    }
}
