//! The bars of a histogram plot, the distribution curve over them and the parameter table (T806; graphing spec
//! 14.37). The bins and densities are `argos_calc::histogram`'s.

use argos_calc::freq::{BinSize, Freq, freq_counts};
use argos_calc::histogram::{self, Bins};
use argos_calc::kde;
use argos_core::Color;
use argos_core::distribution_look::{DistributionCurve, HistHeight, HistogramCurve};
use argos_core::format::format_general;
use argos_core::graph::{FillStyle, HistogramStyle, PlotKind, ScaleKind};

use crate::LayerGeometry;
use crate::data::PlotData;
use crate::fill::fill_polygon;
use crate::scene::{Anchor, Cap, Item, Join, Stroke, TextItem};

/// The points of a parametric curve, one more than this.
const STEPS: usize = 200;

/// The bins as the points of a column plot: where each bar stands and how high it is. On logarithmic bins the
/// bars are not equally wide, and `edges` has both ends of each.
pub(crate) struct Bars {
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub edges: Option<Vec<(f64, f64)>>,
}

fn size_of(style: &HistogramStyle) -> BinSize {
    match (style.bins, style.bin_size) {
        (Some(n), _) => BinSize::Count(n as usize),
        (None, Some(w)) => BinSize::Width(w),
        (None, None) => BinSize::Auto,
    }
}

/// The linear bins of a histogram plot (also those of a ridgeline's block bars and of the marginal histograms).
/// `None` also for bins that cannot be used, such as more than `histogram::MAX_BINS`.
pub(crate) fn histogram_freq(values: &[f64], style: &HistogramStyle) -> Option<Freq> {
    let values: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    freq_counts(&values, &histogram::bin_options(&values, size_of(style), style.begin, style.end)?)
}

/// The bins on the scale of the style.
fn log_bins(values: &[f64], style: &HistogramStyle) -> Option<Bins> {
    histogram::bins(values, style.scale.log_base(), size_of(style), style.begin, style.end)
}

fn height_of(count: usize, total: usize, width: f64, height: HistHeight) -> f64 {
    let count = count as f64;
    match height {
        HistHeight::Count => count,
        HistHeight::RelativeFrequency => count / total as f64,
        HistHeight::Density => count / total as f64 / width,
    }
}

/// `None` without numbers or with bins that cannot be used.
pub(crate) fn bars(values: &[f64], style: &HistogramStyle) -> Option<Bars> {
    if style.scale.log_base().is_some() {
        let b = log_bins(values, style)?;
        let y = (0..b.counts.len()).map(|i| height_of(b.counts[i], b.total, b.width(i), style.height)).collect();
        let edges: Vec<(f64, f64)> = b.edges.windows(2).map(|w| (w[0], w[1])).collect();
        return Some(Bars { x: edges.iter().map(|&(a, b)| a.sqrt() * b.sqrt()).collect(), y, edges: Some(edges) });
    }
    let f = histogram_freq(values, style)?;
    let total = values.iter().filter(|v| v.is_finite()).count();
    Some(Bars {
        x: f.rows.iter().map(|r| r.center).collect(),
        y: f.rows.iter().map(|r| height_of(r.count, total, f.bin_size, style.height)).collect(),
        edges: None,
    })
}

/// The bin centres and the cumulative percentage of the counted values at each (the probability layer).
pub(crate) fn cumulative(values: &[f64], style: &HistogramStyle) -> Option<(Vec<f64>, Vec<f64>)> {
    let (xs, counts): (Vec<f64>, Vec<usize>) = if style.scale.log_base().is_some() {
        let b = log_bins(values, style)?;
        (b.edges.windows(2).map(|w| w[0].sqrt() * w[1].sqrt()).collect(), b.counts)
    } else {
        let f = histogram_freq(values, style)?;
        f.rows.iter().filter(|r| r.end.is_finite()).map(|r| (r.center, r.count)).unzip()
    };
    let total: usize = counts.iter().sum();
    let mut sum = 0usize;
    let ys = counts
        .iter()
        .map(|c| {
            sum += c;
            100.0 * sum as f64 / total as f64
        })
        .collect();
    (total > 0).then_some((xs, ys))
}

/// A distribution curve laid over a histogram: its points in data units, at the height of the bars, and its
/// parameters as text.
pub(crate) struct CurveData {
    pub points: Vec<(f64, f64)>,
    pub parameters: String,
    /// The first and last edge of the bars: the curve is drawn over this span only (the kernel curve reaches past it).
    pub span: (f64, f64),
}

/// A curve may rise above the tallest bar by this factor at most in the Y range: a density that goes to infinity
/// at an edge (Weibull or Gamma below shape 1) is cut here rather than stretching the axis.
const RANGE_CAP: f64 = 3.0;

/// The height the Y range must reach for a curve: the highest sampled point of the curve inside the span of the bars,
/// but no more than `RANGE_CAP` times the tallest bar (T806). A curve that does not rise above the tallest bar
/// adds nothing, so `None`: the range only reaches higher, never lower (a low curve on a logarithmic axis would
/// otherwise pull the bottom of the axis down). `None` also without a usable curve.
pub(crate) fn range_top(curve: &CurveData, bar_heights: &[f64]) -> Option<f64> {
    let tallest = bar_heights.iter().copied().filter(|v| v.is_finite()).fold(0.0f64, f64::max);
    let (lo, hi) = curve.span;
    let top = curve
        .points
        .iter()
        .filter(|&&(x, y)| y.is_finite() && x >= lo && x <= hi)
        .map(|&(_, y)| y)
        .fold(None, |best: Option<f64>, y| Some(best.map_or(y, |b| b.max(y))))?;
    (tallest > 0.0 && top > tallest).then(|| top.min(RANGE_CAP * tallest))
}

/// A histogram shows its curve only when the curve was computed with at least two finite points
/// (T806): Hide Bins and the legend's line sample follow this, so a curve that cannot be drawn
/// never hides the bars.
pub(crate) fn shows_curve(pd: &PlotData) -> bool {
    pd.plot.kind == PlotKind::Histogram
        && pd.distribution.as_ref().is_some_and(|c| c.iter().filter(|p| p.1.is_finite()).count() >= 2)
}

/// Hide Bins applies to a histogram whose curve is drawn: its bars are not drawn (T806).
pub(crate) fn hides_bars(pd: &PlotData) -> bool {
    shows_curve(pd) && pd.plot.decor.distribution_curve.as_ref().is_some_and(|c| c.hide_bins)
}

/// The stroke of the curve and of its legend sample. A dash that is not solid takes round caps, as the data
/// lines do: `round_lengths` shortens each on length by one pen width on the assumption of round ends, so
/// with butt caps the dashes would come out short and the thin dots would vanish (T806).
fn curve_stroke(color: Color, width: f64, dash: argos_core::graph::Dash) -> Stroke {
    let lengths = crate::dash::round_lengths(dash, width);
    if lengths.is_empty() {
        Stroke::solid(color, width)
    } else {
        Stroke { color, width, dash: lengths, cap: Cap::Round, join: Join::Round }
    }
}

fn number(v: f64) -> String {
    format_general(v, 6)
}

/// `None` when the distribution does not suit the values (or a typed parameter is not usable).
pub(crate) fn curve(curve: &HistogramCurve, values: &[f64], style: &HistogramStyle) -> Option<CurveData> {
    let base = style.scale.log_base();
    let values: Vec<f64> = values.iter().copied().filter(|v| v.is_finite() && (base.is_none() || *v > 0.0)).collect();
    // The span of the bars and the width of a bin, on the scale of the bins.
    let span = |style: &HistogramStyle| -> Option<(f64, f64, f64)> {
        if base.is_some() {
            let b = log_bins(&values, style)?;
            Some((*b.edges.first()?, *b.edges.last()?, b.step))
        } else {
            let f = histogram_freq(&values, style)?;
            Some((f.bin_start, f.bin_start + f.bin_size * f.rows.len() as f64, f.bin_size))
        }
    };
    let (first, last, step) = span(style)?;
    // With a number of bins Origin counts the curve with the automatic bin size (opj-format spec, box settings).
    let counted = if curve.automatic_bin_size || style.bins.is_some() {
        span(&HistogramStyle { bin_size: None, bins: None, ..*style })?.2
    } else {
        step
    };
    // What a density is multiplied by to have the height of the bars at `x`: a bin of the logarithm is
    // `x ln b` times as wide as its step in the data.
    let factor = |x: f64| {
        let width = counted * base.map_or(1.0, |b| x * b.ln());
        match style.height {
            HistHeight::Count => values.len() as f64 * width,
            HistHeight::RelativeFrequency => width,
            HistHeight::Density => 1.0,
        }
    };
    // `n + 1` places from `lo` to `hi`, evenly on the scale of the bins.
    let spread = |lo: f64, hi: f64, n: usize| -> Vec<f64> {
        (0..=n)
            .map(|i| {
                let t = i as f64 / n as f64;
                match base {
                    Some(_) => (lo.ln() + (hi.ln() - lo.ln()) * t).exp(),
                    None => lo + (hi - lo) * t,
                }
            })
            .collect()
    };
    let Some(kind) = curve.curve.parametric() else {
        let w = kde::bandwidth(&values, curve.bandwidth.to_calc())?;
        let extend = curve.extend_pct.unwrap_or(HistogramCurve::EXTEND_PCT);
        let reach = extend.max(0.0) / 100.0 * w;
        let mut sorted = values.clone();
        sorted.sort_by(f64::total_cmp);
        let (lo, hi) = (sorted[0] - reach, sorted[sorted.len() - 1] + reach);
        let grid = match base {
            // On a logarithmic axis the curve starts where the bars do when it would reach zero or below.
            Some(_) => spread(if lo > 0.0 { lo } else { first }, hi, 2 * STEPS),
            None => kde::refined_grid(&sorted, w, (lo, hi), STEPS + 1),
        };
        let points = grid.into_iter().map(|x| (x, kde::density_at(&sorted, w, x) * factor(x))).collect();
        return Some(CurveData { points, parameters: format!("Bandwidth = {}", number(w)), span: (first, last) });
    };
    let params = kind.params(&values, [curve.p1, curve.p2])?;
    let parameters = kind
        .param_names()
        .iter()
        .zip(&params)
        .map(|(name, v)| format!("{name} = {}", number(*v)))
        .collect::<Vec<_>>()
        .join(", ");
    let xs: Vec<f64> = if kind.is_discrete() {
        let from = first.floor().max(0.0);
        let mut to = last.ceil();
        if curve.curve == DistributionCurve::Binomial {
            to = to.min(params[0]);
        }
        let skip = ((to - from) / histogram::MAX_BINS as f64).ceil().max(1.0);
        let n = if to >= from { ((to - from) / skip) as usize + 1 } else { 0 };
        (0..n).map(|i| from + skip * i as f64).collect()
    } else {
        // A density that can jump up at zero is drawn from there on: no line along the axis and up the jump.
        use histogram::Curve;
        let positive = matches!(kind, Curve::Weibull | Curve::Exponential | Curve::Gamma) && first <= 0.0;
        match base {
            None if positive && last > 0.0 => spread(last * 1e-9, last, STEPS),
            _ => spread(first, last, STEPS),
        }
    };
    let points = xs.into_iter().map(|x| (x, kind.density(&params, x) * factor(x))).collect::<Vec<_>>();
    Some(CurveData { points, parameters, span: (first, last) })
}

pub(crate) fn curve_color(pd: &PlotData) -> Color {
    pd.plot.decor.distribution_curve.as_ref().and_then(|c| c.color).unwrap_or(pd.plot.line.color)
}

/// The legend's sample of a histogram whose bars are hidden: a line in the curve's colour, width and dash.
pub(crate) fn legend_sample(out: &mut Vec<Item>, pd: &PlotData, x0: f64, x1: f64, y: f64) {
    let look = pd.plot.decor.distribution_curve.as_ref();
    let width = look.and_then(|c| c.width_pt).unwrap_or(pd.plot.line.width_pt).max(0.5);
    let dash = look.map_or(argos_core::graph::Dash::Solid, |c| c.dash);
    let mut d = String::new();
    crate::plots::polyline_path(&mut d, &[(x0, y), (x1, y)], argos_core::graph::Connect::Straight);
    out.push(Item::Path { d, fill: None, stroke: Some(curve_stroke(curve_color(pd), width, dash)) });
}

/// The fitted distribution over the bars, in the line style of the plot.
pub(crate) fn draw_curve(out: &mut Vec<Item>, pd: &PlotData, geom: &LayerGeometry) {
    let Some(curve) = &pd.distribution else { return };
    let look = pd.plot.decor.distribution_curve.as_ref();
    let color = curve_color(pd);
    // The display X of each point that has a place on the page, and that place.
    let placed: Vec<(f64, (f64, f64))> = curve
        .iter()
        .filter_map(|&(x, y)| {
            let x = pd.display_x(x);
            Some((x, geom.checked_data_to_page(x, pd.display_y(y))?))
        })
        .collect();
    if placed.len() < 2 {
        return;
    }
    // Zero has no place on a logarithmic Y axis: the fill stands on the lower limit there, as the bars do.
    let base = match geom.y.scale {
        ScaleKind::Linear => pd.display_y(0.0),
        _ => geom.y.min,
    };
    let feet =
        (geom.checked_data_to_page(placed[0].0, base), geom.checked_data_to_page(placed[placed.len() - 1].0, base));
    if let (true, (Some(first), Some(last))) = (look.is_some_and(|c| c.fill_to_base), feet) {
        let mut polygon: Vec<(f64, f64)> = vec![first];
        polygon.extend(placed.iter().map(|p| p.1));
        polygon.push(last);
        let fill = FillStyle { transparency_pct: 70, ..FillStyle::default() };
        fill_polygon(out, &polygon, color, &fill);
    }
    let mut d = String::new();
    let points: Vec<(f64, f64)> = placed.iter().map(|p| p.1).collect();
    crate::plots::polyline_path(&mut d, &points, argos_core::graph::Connect::Straight);
    let width = look.and_then(|c| c.width_pt).unwrap_or(pd.plot.line.width_pt).max(0.5);
    let stroke = curve_stroke(color, width, look.map_or(argos_core::graph::Dash::Solid, |c| c.dash));
    out.push(Item::Path { d, fill: None, stroke: Some(stroke) });
}

/// The parameter table: one line for each histogram of the layer that asks for it, at the top left in the
/// colour of its curve (Origin puts its table at the top right, where Argos has the legend).
pub(crate) fn draw_table(out: &mut Vec<Item>, pds: &[PlotData], geom: &LayerGeometry, family: &str) {
    const SIZE: f64 = 9.0;
    let shown = pds.iter().filter_map(|pd| {
        let look = pd.plot.decor.distribution_curve.as_ref()?;
        let text = pd.curve_note.as_ref()?;
        look.show_table.then_some((pd, look.curve, text))
    });
    for (line, (pd, kind, text)) in shown.enumerate() {
        out.push(Item::Text(TextItem {
            x: geom.frame.x + 6.0,
            y: geom.frame.y + 4.0 + SIZE + line as f64 * SIZE * 1.3,
            text: format!("{}: {text}", kind.label()),
            family: family.to_string(),
            size: SIZE,
            bold: false,
            italic: false,
            color: curve_color(pd),
            anchor: Anchor::Start,
            rotate_ccw: 0.0,
        }));
    }
}
