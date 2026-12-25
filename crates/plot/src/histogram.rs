//! The bars of a histogram plot, the distribution curve over them and the parameter table (T806; graphing spec
//! 14.37). The bins and densities are `argos_calc::histogram`'s.

use argos_calc::freq::{BinSize, Freq, FreqOptions, freq_counts};
use argos_calc::histogram::{self, Bins};
use argos_calc::kde;
use argos_core::Color;
use argos_core::distribution_look::{DistributionCurve, HistHeight, HistogramCurve};
use argos_core::format::format_general;
use argos_core::graph::{FillStyle, HistogramStyle};

use crate::LayerGeometry;
use crate::data::PlotData;
use crate::fill::fill_polygon;
use crate::scene::{Anchor, Item, TextItem};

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
pub(crate) fn histogram_freq(values: &[f64], style: &HistogramStyle) -> Option<Freq> {
    let mut opts = FreqOptions { min: style.begin, max: style.end, size: size_of(style), below: false, above: false };
    if style.bins.is_some() {
        // A number of bins divides the range the automatic bins would cover.
        let b = histogram::bins(values, None, opts.size, style.begin, style.end)?;
        (opts.min, opts.max) = (b.edges.first().copied(), b.edges.last().copied());
    }
    freq_counts(values, &opts)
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
        return Some(CurveData { points, parameters: format!("Bandwidth = {}", number(w)) });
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
        let mut xs = spread(first, last, STEPS);
        // A density that starts at zero with a jump (exponential, or a gamma or Weibull shape of 1 or less).
        if first < 0.0 && last > 0.0 && kind.density(&params, -1.0) == 0.0 && kind.density(&params, 1.0) > 0.0 {
            let tiny = (last - first) * 1e-9;
            let at = xs.partition_point(|&x| x < 0.0);
            xs.splice(at..at, [-tiny, tiny]);
        }
        xs
    };
    let points = xs.into_iter().map(|x| (x, kind.density(&params, x) * factor(x))).collect::<Vec<_>>();
    Some(CurveData { points, parameters })
}

fn curve_color(pd: &PlotData) -> Color {
    pd.plot.decor.distribution_curve.as_ref().and_then(|c| c.color).unwrap_or(pd.plot.line.color)
}

/// The fitted distribution over the bars, in the line style of the plot.
pub(crate) fn draw_curve(out: &mut Vec<Item>, pd: &PlotData, geom: &LayerGeometry) {
    let Some(curve) = &pd.distribution else { return };
    let look = pd.plot.decor.distribution_curve.as_ref();
    let color = curve_color(pd);
    let placed: Vec<((f64, f64), (f64, f64))> = curve
        .iter()
        .filter_map(|&(x, y)| {
            let x = pd.display_x(x);
            Some((geom.checked_data_to_page(x, pd.display_y(y))?, geom.checked_data_to_page(x, pd.display_y(0.0))?))
        })
        .collect();
    if placed.len() < 2 {
        return;
    }
    if look.is_some_and(|c| c.fill_to_base) {
        let mut polygon: Vec<(f64, f64)> = vec![placed[0].1];
        polygon.extend(placed.iter().map(|p| p.0));
        polygon.push(placed[placed.len() - 1].1);
        let fill = FillStyle { transparency_pct: 70, ..FillStyle::default() };
        fill_polygon(out, &polygon, color, &fill);
    }
    let mut d = String::new();
    let points: Vec<(f64, f64)> = placed.iter().map(|p| p.0).collect();
    crate::plots::polyline_path(&mut d, &points, argos_core::graph::Connect::Straight);
    let width = look.and_then(|c| c.width_pt).unwrap_or(pd.plot.line.width_pt);
    out.push(Item::Path { d, fill: None, stroke: Some(crate::scene::Stroke::solid(color, width.max(0.5))) });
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
