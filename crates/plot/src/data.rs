//! Reading the numbers of the plots of a layer.

use crate::{Rect, stack};
use argos_core::box_form::BoxForm;
use argos_core::datetime::DatePattern;
use argos_core::format::NumberFormat;
use argos_core::graph::{
    Axis, BarSpacing, Coords, ErrorDirection, Frame, LabelForm, Layer, Page, Plot, PlotKind, ScaleKind, StatPlot,
    TickFormat, TickLabelSource,
};
use argos_core::{Column, Project};
use std::borrow::Cow;
use std::cell::Cell;

/// Where the bars of one column plot stand at each X position (graphing spec 14.4), in X axis units.
#[derive(Copy, Clone, Debug, PartialEq)]
pub(crate) struct BarSlot {
    /// Left edge of the bar, relative to the row's X.
    pub left: f64,
    /// Width of the bar.
    pub width: f64,
    /// The X spacing s of the layer's bars.
    pub spacing: f64,
}

impl BarSlot {
    /// The middle of the bar, relative to the row's X; error bars are drawn there.
    pub fn centre(&self) -> f64 {
        self.left + self.width / 2.0
    }
}

/// A visible plot whose Y column holds numbers, with its data resolved.
pub(crate) struct PlotData<'a> {
    pub plot: &'a Plot,
    /// The X values are the numbers of the categories of a text column ([`TickLabelSource::Categories`]).
    pub by_category: bool,
    /// X values; `None` plots against the row number (1, 2, 3, ...).
    pub x: Option<Cow<'a, [f64]>>,
    /// How the X column shows its values (a date format makes a date axis).
    pub x_format: Option<NumberFormat>,
    pub y: Cow<'a, [f64]>,
    /// The Y values before stacking, set for the members of a cumulative layer that has two or more: the
    /// automatic range then takes these in beside the drawn values (see [`axis_range`]). Row for row with `y`:
    /// `None` in layers of other coordinates and for statistic plots, which replace the column's values.
    pub stacked_raw: Option<Cow<'a, [f64]>>,
    /// Rows of the Y column that are masked (none while masking is disabled): drawn in
    /// `mask_color`, red unless Column > Mask > Change Color chose another, as Origin does.
    pub mask: Option<&'a std::collections::BTreeSet<usize>>,
    pub mask_color: argos_core::Color,
    /// Rows of the X column that are masked (none while masking is disabled, or when X is not read from a column).
    /// The points are drawn all the same; the prediction ellipse leaves these rows out.
    pub x_mask: Option<&'a std::collections::BTreeSet<usize>>,
    /// Active filters on the source worksheets. Indices remain original worksheet rows.
    pub filters: Vec<&'a argos_core::rowfilter::RowFilter>,
    pub err: Option<Cow<'a, [f64]>>,
    /// X error values, drawn as horizontal error bars.
    pub xerr: Option<&'a [f64]>,
    /// The lower half of the Y errors when it has a column of its own.
    pub err_minus: Option<&'a [f64]>,
    /// The colours of the points from the plot's colour list, by row.
    pub list_colors: Option<Vec<Option<argos_core::Color>>>,
    /// The lower ends of the bars of a floating column plot.
    pub base: Option<&'a [f64]>,
    /// Bottom and top of every bar of a stacked column plot, per row (100 % plots scaled).
    pub stack: Option<(Vec<f64>, Vec<f64>)>,
    /// Half-open row range that is drawn.
    pub start: usize,
    pub end: usize,
    /// Offsets of a stacked layer, in axis units, added to every point (graphing spec 13).
    pub ox: f64,
    pub oy: f64,
    /// Individual plot multipliers, applied before offsets. Errors and label values stay unscaled.
    pub mx: f64,
    pub my: f64,
    /// The plot's place in the stack, for the waterfall shift.
    pub member: Option<usize>,
    /// Where the bars of a column plot stand; `None` for other kinds.
    pub bar: Option<BarSlot>,
    /// The statistics a box chart plot draws; `None` for other kinds.
    pub boxed: Option<BoxStats>,
    /// For a column scatter plot, `(position, column name)`: the plot stands at 1, 2, 3, ... in plot order
    /// and its X values are the position plus a jitter; `None` for other kinds.
    pub column_at: Option<(f64, String)>,
    /// The boxes of a grouped box chart plot of indexed data (T76), one per level of the main group present in
    /// its subset, at dodged positions; empty for other plots.
    pub gboxes: Vec<BoxStats>,
    /// The names of the categories at 1, 2, ... of a plot of indexed data (the levels of its main group).
    pub categories: Option<Vec<String>>,
    /// The name of the one position of an interval plot point (T83): its column's name.
    pub slot_label: Option<String>,
    /// The density silhouette a violin plot draws (its box statistics are in `boxed`); `None`
    /// for other kinds.
    pub violin: Option<crate::violin::ViolinData>,
    /// The density curve (or bars) a ridgeline plot draws; `None` for other kinds.
    pub ridge: Option<crate::ridgeline::RidgeData>,
    /// What a pie chart plot draws; `None` for other kinds.
    pub pie: Option<PieData>,
    /// The values that set the size of each symbol of a bubble plot.
    pub size_z: Option<&'a [f64]>,
    /// The values that set the colour of each symbol of a colour mapped plot.
    pub color_z: Option<&'a [f64]>,
    /// The spoke names of a plot of a radar layer (graphing spec 14.19); `None` elsewhere.
    pub spokes: Option<Vec<String>>,
    /// Source row repeated at the end to close a radar polygon. The line runs to the synthetic
    /// point, but no extra symbol, label or mask belongs to it.
    pub closing: Option<usize>,
    /// The cells of the label column of a plot whose data labels come from a column, one per row.
    pub label_texts: Option<Vec<String>>,
    /// How the worksheet shows the Y values, for data labels.
    pub label_format: argos_core::format::NumberFormat,
    /// The observations a histogram plot bins (shown, unmasked rows of its Y column), kept for rugs
    /// because `x`/`y` hold bin centres and counts; `None` for other kinds.
    pub hist_raw: Option<Vec<f64>>,
    /// The points a hexbin plot bins and their first binning; `None` for other kinds.
    pub hex: Option<crate::hexbin::HexData>,
    /// The arrows of a vector plot (T107); `None` for other kinds.
    pub vector: Option<crate::vector_plot::VectorData>,
    /// The prices of a stock plot (T108); `None` for other kinds.
    pub stock: Option<crate::stock_plot::StockData>,
    /// The bins or box of a marginal plot (T110); `None` for other kinds.
    pub marginal: Option<crate::marginal_plot::MarginalData>,
    /// The sectors of a wind rose band (T113); `None` for other kinds.
    pub wind_rose: Option<crate::wind_rose::WindRoseData>,
    /// The density grid of a 2D kernel density plot (T116); `None` for other kinds.
    pub kde2d: Option<crate::kde2d::Kde2dData>,
    /// The samples of a Piper diagram (T117); `None` for other kinds.
    pub piper: Option<crate::piper_plot::PiperData>,
    /// The layer's Data > Analysis Markers settings (T135).
    pub marker_display: argos_core::data_markers::MarkerDisplay,
    /// The lines and axes of a layer's parallel plots, held by the first of them; `None` for other plots.
    pub parallel: Option<Box<crate::parallel::ParallelData>>,
    /// What a treemap plot draws; `None` for other kinds.
    pub treemap: Option<Box<crate::treemap::TreemapData>>,
    /// What a sunburst plot draws; `None` for other kinds.
    pub sunburst: Option<Box<crate::sunburst::SunburstData>>,
    /// What a Sankey diagram draws (T379); `None` for other kinds.
    pub sankey: Option<Box<crate::sankey::SankeyData>>,
    /// What a network plot draws (T383); `None` for other kinds.
    pub network: Option<Box<crate::network::NetworkData>>,
    /// What a chord diagram draws (T402); `None` for other kinds.
    pub chord: Option<Box<crate::chord::ChordData>>,
    /// What an UpSet plot draws (T403); `None` for other kinds.
    pub upset: Option<Box<crate::upset::UpSetData>>,
    /// The colour mapping of a waterfall curve; `None` when the layer has none.
    pub wf: Option<WaterfallColors>,
    /// The rows of a 3D ribbon (T161); `None` for other plots.
    pub ribbon: Option<Vec<crate::space3d::RibbonRow>>,
    /// The triangles of a 3D surface (T166); `None` for other plots.
    pub surface: Option<crate::space3d::SurfaceData>,
    /// The points of the distribution curve of a histogram (T746); `None` without one.
    pub distribution: Option<Vec<(f64, f64)>>,
    /// The height the Y range reaches for the curve (`histogram::range_top`); `None` without one (T806).
    pub distribution_top: Option<f64>,
    /// The parameters of that curve, for the parameter table.
    pub curve_note: Option<String>,
    /// Both ends of every bar of a histogram with logarithmic bins (T806), which are not equally wide.
    pub hist_edges: Option<Vec<(f64, f64)>>,
}

/// How one curve of a colour mapped waterfall is coloured: `lo` and `hi` are the ends of the colour scale (over
/// the whole layer) and `z` the curve's own value for Z mapping.
#[derive(Copy, Clone, Debug, PartialEq)]
pub(crate) struct WaterfallColors {
    pub mode: argos_core::graph::WaterfallColor,
    pub lo: f64,
    pub hi: f64,
    pub z: f64,
}

impl WaterfallColors {
    /// Where `v` is on the scale, 0..1 (0.5 when the scale has no width).
    pub fn fraction(&self, v: f64) -> f64 {
        if self.hi > self.lo { ((v - self.lo) / (self.hi - self.lo)).clamp(0.0, 1.0) } else { 0.5 }
    }
}

/// The numbers of one box of a box chart. With Origin's defaults the box runs from the 25th to the 75th percentile, the
/// whiskers to the furthest values within 1.5 times the box height, and the other values are outliers; the ranges can be
/// chosen (graphing spec 14.36).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct BoxStats {
    /// Where the box stands on the X axis (1, 2, 3, ...).
    pub pos: f64,
    /// The tick label under the box.
    pub label: String,
    pub q1: f64,
    pub median: f64,
    pub q3: f64,
    pub mean: f64,
    /// The lower and upper end of the box; `None` when the values do not have the chosen range.
    pub range: Option<(f64, f64)>,
    /// The ends of the whiskers, NaN without whiskers.
    pub whisker_low: f64,
    pub whisker_high: f64,
    /// The values outside the whiskers.
    pub outliers: Vec<f64>,
    /// The ends of the notch of a notched box.
    pub notch: Option<(f64, f64)>,
    /// The height of the bar drawn in place of the box.
    pub bar: Option<f64>,
    /// The finite values in increasing order.
    pub values: Vec<f64>,
    /// The width of the box in X axis units ([`BOX_WIDTH`], less in a grouped box chart).
    pub width: f64,
}

/// The slices of a pie chart plot.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PieData {
    /// The value of each slice (rows that are not positive numbers are left out).
    pub values: Vec<f64>,
    /// The legend text of each slice: the X column's cell, or the row number.
    pub names: Vec<String>,
    /// The text of each slice's value: the Y column's cell, with its number format (T837).
    pub value_texts: Vec<String>,
    pub colors: Vec<argos_core::Color>,
    /// The font of the percentages and of the legend.
    pub label_font: argos_core::graph::Font,
    pub legend_font: argos_core::graph::Font,
    /// The pie settings of the plot (T837: geometry and exploded slices).
    pub style: argos_core::graph::PieStyle,
    /// The worksheet row of each slice (`values` has one entry per row).
    pub rows: Vec<usize>,
}

/// Width of a box, in X axis units (measured: 0.8 of the spacing of the boxes).
pub(crate) const BOX_WIDTH: f64 = 0.8;

/// The statistics of one box from the finite values of a column, `None` without any, with Origin's default ranges.
pub(crate) fn box_stats(values: &[f64], pos: f64, label: String) -> Option<BoxStats> {
    box_stats_with(values, pos, label, &BoxForm::default())
}

/// [`box_stats`] with the ranges of `form`.
pub(crate) fn box_stats_with(values: &[f64], pos: f64, label: String, form: &BoxForm) -> Option<BoxStats> {
    use argos_calc::boxstats::{error_bar, limits, median_notch, summary};
    use argos_core::box_form::{BoxRange, BoxStyle, RangeKind};
    let mut v: Vec<f64> = values.iter().copied().filter(|x| x.is_finite()).collect();
    if v.is_empty() {
        return None;
    }
    v.sort_by(|a, b| a.total_cmp(b));
    let q = |p: f64| argos_calc::stats::quantile_origin(&v, p);
    let (q1, median, q3) = (q(0.25), q(0.5), q(0.75));
    let ends = |r: &BoxRange| r.spread().and_then(|s| limits(&v, s));
    let whiskers = match &form.bar {
        None => ends(&form.whisker),
        Some(bar) => bar.error.spread().and_then(|s| error_bar(&v, s, bar.value.summary())),
    };
    let (whisker_low, whisker_high) = whiskers.unwrap_or((f64::NAN, f64::NAN));
    // The values cannot stand beside a count, a sum or a standard deviation.
    let comparable = form.bar.is_none_or(|bar| bar.value.is_location());
    let outliers = v.iter().copied().filter(|x| comparable && (*x < whisker_low || *x > whisker_high)).collect();
    // A notched box always stands on the quartiles.
    let range = if form.style == BoxStyle::Notched { &RangeKind::Perc25To75.into() } else { &form.range };
    let range = ends(range);
    let notch = median_notch(&v).filter(|_| form.style == BoxStyle::Notched);
    let bar = form.bar.and_then(|b| summary(&v, b.value.summary()));
    // Not beyond the values: the sum of equal ones is rounded.
    let mean = (v.iter().sum::<f64>() / v.len() as f64).clamp(v[0], v[v.len() - 1]);
    Some(BoxStats {
        pos,
        label,
        q1,
        median,
        q3,
        mean,
        range,
        whisker_low,
        whisker_high,
        outliers,
        notch,
        bar,
        values: v,
        width: BOX_WIDTH,
    })
}

/// Reads the rows of an indexed plot (T76) as its bars or boxes: the Y values of the rows are split by the levels
/// of the main group column (the categories 1, 2, ... of the X axis, in sorted order, over every row with a data
/// value so that all subgroup plots share the positions) and, when the plot has a subset, by a level of the second
/// group column. A column plot gets the mean of each category (a category without rows in its subset has no bar)
/// and error values; a box plot gets the boxes of the categories of its subset, dodged next to those of the other
/// subgroup plots (`slot` of `slots`). `sliced` is the filter of a Graph Slicer that reaches this plot but not every
/// subgroup plot (T467): it leaves out values, while the levels keep the positions of the other plots. Returns false
/// when nothing can be drawn.
fn indexed_data(
    project: &Project,
    pd: &mut PlotData,
    slot: usize,
    slots: usize,
    sliced: Option<&argos_core::rowfilter::RowFilter>,
) -> bool {
    use argos_core::indexed::{level_text, sort_levels};
    let Some(ix) = pd.plot.indexed.as_ref() else { return false };
    let Some(group) = project.column(ix.group) else { return false };
    let subset = ix.subset.as_ref().and_then(|(c, l)| project.column(*c).map(|c| (c, l.as_str())));
    if ix.subset.is_some() && subset.is_none() {
        return false;
    }
    // Every shown row with a data value and a level, with its level and whether it is in the subset.
    let rows: Vec<(String, f64, bool)> = pd
        .rows()
        .filter_map(|r| {
            let v = pd.y.get(r).copied().filter(|v| v.is_finite())?;
            let level = level_text(group, r)?;
            let inside = subset.is_none_or(|(c, l)| level_text(c, r).as_deref() == Some(l))
                && sliced.is_none_or(|f| f.passes(r));
            Some((level, v, inside))
        })
        .collect();
    let mut names: Vec<String> = Vec::new();
    for (l, _, _) in &rows {
        if !names.contains(l) {
            names.push(l.clone());
        }
    }
    sort_levels(&mut names);
    if names.is_empty() || (sliced.is_some() && !rows.iter().any(|(_, _, inside)| *inside)) {
        return false;
    }
    let values_of = |k: usize| -> Vec<f64> {
        rows.iter().filter(|(l, _, inside)| *inside && *l == names[k]).map(|(_, v, _)| *v).collect()
    };
    pd.mask = None;
    pd.filters.clear();
    pd.xerr = None;
    pd.base = None;
    pd.start = 0;
    pd.x_format = None;
    if pd.plot.kind == PlotKind::Box {
        let band = BOX_WIDTH / slots as f64;
        let mut boxes = Vec::new();
        for (k, name) in names.iter().enumerate() {
            let centre = (k + 1) as f64 - BOX_WIDTH / 2.0 + (slot as f64 + 0.5) * band;
            let form = &pd.plot.decor.boxes.form;
            if let Some(mut b) = box_stats_with(&values_of(k), centre, name.clone(), form) {
                b.width = band;
                boxes.push(b);
            }
        }
        if boxes.is_empty() {
            return false;
        }
        pd.x = Some(Cow::Owned(boxes.iter().map(|b| b.pos).collect()));
        pd.y = Cow::Owned(boxes.iter().map(|b| b.median).collect());
        pd.end = boxes.len();
        pd.err = None;
        pd.gboxes = boxes;
    } else {
        let mut means = Vec::new();
        let mut errs = Vec::new();
        for k in 0..names.len() {
            let v = values_of(k);
            let n = v.len() as f64;
            let mean = v.iter().sum::<f64>() / n;
            let sd = if v.len() > 1 {
                (v.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>() / (n - 1.0)).sqrt()
            } else {
                f64::NAN
            };
            means.push(if v.is_empty() { f64::NAN } else { mean });
            errs.push(match ix_error(pd.plot) {
                argos_core::graph::IndexedError::None => f64::NAN,
                argos_core::graph::IndexedError::Sd => sd,
                argos_core::graph::IndexedError::Se => sd / n.sqrt(),
            });
        }
        pd.x = Some(Cow::Owned((1..=names.len()).map(|k| k as f64).collect()));
        pd.end = means.len();
        pd.y = Cow::Owned(means);
        pd.err = (ix_error(pd.plot) != argos_core::graph::IndexedError::None).then_some(Cow::Owned(errs));
    }
    pd.categories = Some(names);
    true
}

/// The points of an interval plot or Pareto chart (T83). An interval plot point is the mean of the plot's visible
/// numbers at position `slot` (1, 2, ... in plot order) with the half width of its error bar as `err` (NaN for
/// fewer than two numbers). A Pareto plot is read from the cells of its column: its categories are the distinct
/// values, most frequent first, at 1, 2, ...; the bars are the counts, the curve the running percent.
fn stat_data(project: &Project, pd: &mut PlotData, slot: usize) -> bool {
    use argos_core::graph::{IntervalError, StatPlot};
    let Some(stat) = pd.plot.stat.clone() else { return false };
    match stat {
        StatPlot::Interval { error, level } => {
            let values: Vec<f64> = pd.visible_values().iter().copied().filter(|v| v.is_finite()).collect();
            if values.is_empty() {
                return false;
            }
            let st = argos_calc::stats::stats(&values);
            let half = match error {
                IntervalError::Sd => st.sd,
                IntervalError::Se => st.sem,
                IntervalError::Ci => argos_calc::stats::mean_confidence_limits(&st, level / 100.0).1 - st.mean,
            };
            pd.x = Some(Cow::Owned(vec![slot as f64]));
            pd.y = Cow::Owned(vec![st.mean]);
            pd.err = Some(Cow::Owned(vec![half]));
            pd.slot_label = Some(project.plot_label(pd.plot));
            pd.end = 1;
        }
        StatPlot::HistogramCumulative => {
            // One cumulative percentage at each bin centre, as in Origin's probability layer.
            let values = pd.visible_values();
            let Some((xs, ys)) = crate::histogram::cumulative(&values, &pd.plot.hist) else { return false };
            pd.end = xs.len();
            pd.x = Some(Cow::Owned(xs));
            pd.y = Cow::Owned(ys);
            pd.err = None;
        }
        StatPlot::Pareto | StatPlot::ParetoCumulative => {
            let Some(col) = project.column(pd.plot.y) else { return false };
            let counts = argos_core::indexed::counts_descending(col);
            let total: usize = counts.iter().map(|(_, n)| *n).sum();
            if total == 0 {
                return false;
            }
            let values: Vec<f64> = if stat == StatPlot::Pareto {
                counts.iter().map(|(_, n)| *n as f64).collect()
            } else {
                let mut sum = 0usize;
                counts
                    .iter()
                    .map(|(_, n)| {
                        sum += n;
                        100.0 * sum as f64 / total as f64
                    })
                    .collect()
            };
            pd.x = Some(Cow::Owned((1..=values.len()).map(|k| k as f64).collect()));
            pd.end = values.len();
            pd.y = Cow::Owned(values);
            pd.err = None;
            pd.categories = Some(counts.into_iter().map(|(l, _)| l).collect());
        }
    }
    pd.mask = None;
    pd.filters.clear();
    pd.xerr = None;
    pd.base = None;
    pd.start = 0;
    pd.x_format = None;
    true
}

fn ix_error(plot: &Plot) -> argos_core::graph::IndexedError {
    plot.indexed.as_ref().map_or(argos_core::graph::IndexedError::None, |i| i.error)
}

impl PlotData<'_> {
    pub fn row_shown(&self, row: usize) -> bool {
        let row = if row == self.end.saturating_sub(1) { self.closing.unwrap_or(row) } else { row };
        self.filters.iter().all(|f| f.passes(row))
    }

    /// Plotted source rows, skipping filtered rows without turning them into missing data.
    /// A real missing value still breaks a line; a filtered row simply joins its neighbours.
    pub fn rows(&self) -> impl DoubleEndedIterator<Item = usize> + Clone + '_ {
        (self.start..self.end).filter(|&r| self.row_shown(r))
    }

    /// Rows in the order the line connects them: worksheet order, or with the plot's `sort_x`
    /// flag (line and line-symbol plots only) increasing drawn X. The sort is stable, so ties keep
    /// worksheet order; rows whose X is not a finite number are left out of the path altogether
    /// (they neither connect nor break it). A row with a missing Y stays in its sorted place and
    /// breaks the line there, as in worksheet order.
    pub fn line_rows(&self) -> Box<dyn DoubleEndedIterator<Item = usize> + '_> {
        if !(self.plot.line.sort_x && matches!(self.plot.kind, PlotKind::Line | PlotKind::LineSymbol)) {
            return Box::new(self.rows());
        }
        let mut rows: Vec<(f64, usize)> =
            self.rows().map(|r| (self.x_at(r), r)).filter(|(x, _)| x.is_finite()).collect();
        rows.sort_by(|a, b| a.0.total_cmp(&b.0));
        Box::new(rows.into_iter().map(|(_, r)| r))
    }

    /// Display frequency for point decorations. Lines, ranges and analysis still read every row.
    pub fn point_interval(&self) -> usize {
        if self.plot.kind.supports_skip_points() { self.plot.symbol.every.max(1) as usize } else { 1 }
    }

    /// Points selected by Drop Lines > Skip Points, retaining original worksheet row indices.
    /// Missing values count toward the frequency; filtered rows retain the existing compacted
    /// display order. A synthetic radar closing point has no extra symbol, error or label.
    pub fn point_rows(&self) -> impl Iterator<Item = usize> + Clone + '_ {
        let end = self.end - usize::from(self.closing.is_some());
        self.rows().take_while(move |&row| row < end).step_by(self.point_interval())
    }

    fn visible_values(&self) -> Cow<'_, [f64]> {
        if self.filters.is_empty() {
            Cow::Borrowed(&self.y[self.start..self.end])
        } else {
            Cow::Owned(self.rows().map(|r| self.y[r]).collect())
        }
    }

    /// True for horizontal bars: the horizontal axis shows the values and the vertical axis the
    /// bar positions.
    pub fn transposed(&self) -> bool {
        self.plot.kind.is_horizontal()
    }

    /// X value of row `i` as drawn, with the stack offset (NaN when the X column is shorter than
    /// the Y column). For horizontal bars this is the bar's value.
    pub fn x_at(&self, i: usize) -> f64 {
        if self.transposed() { self.val_at(i) } else { self.cat_at(i) }
    }

    /// Y value of row `i` as drawn, with the stack offset. For horizontal bars this is the bar's
    /// position.
    pub fn y_at(&self, i: usize) -> f64 {
        if self.transposed() { self.cat_at(i) } else { self.val_at(i) }
    }

    /// The original Y value of row `i`, before display scaling and offsets (NaN past the end).
    pub fn source_y_at(&self, i: usize) -> f64 {
        self.y.get(i).copied().unwrap_or(f64::NAN)
    }

    /// The original X value (or row number), before display scaling and offsets.
    pub fn source_x_at(&self, i: usize) -> f64 {
        match &self.x {
            None => (i + 1) as f64,
            Some(x) => x.get(i).copied().unwrap_or(f64::NAN),
        }
    }

    /// The position of row `i` along the X column, with its multiplier and offset.
    pub fn cat_at(&self, i: usize) -> f64 {
        self.display_x(self.source_x_at(i))
    }

    pub fn display_x(&self, x: f64) -> f64 {
        let x = if self.mx == 1.0 { x } else { x * self.mx };
        // Adding 0 would turn -0 into +0; leave identity placements exactly as they are.
        if self.ox == 0.0 { x } else { x + self.ox }
    }

    pub fn display_y(&self, y: f64) -> f64 {
        let y = if self.my == 1.0 { y } else { y * self.my };
        if self.oy == 0.0 { y } else { y + self.oy }
    }

    /// The value of row `i` as drawn: the Y value with the stack offset, or the top of a stacked bar.
    pub fn val_at(&self, i: usize) -> f64 {
        if let Some((_, hi)) = &self.stack {
            return self.display_y(hi.get(i).copied().unwrap_or(f64::NAN));
        }
        self.display_y(self.y[i])
    }

    /// The lower end of a bar of a stacked or floating column plot at row `i`, when it has one.
    pub fn base_at(&self, i: usize) -> Option<f64> {
        if let Some((lo, _)) = &self.stack {
            return lo.get(i).map(|&v| self.display_y(v));
        }
        let b = self.base?.get(i).copied()?;
        Some(self.display_y(b))
    }

    pub fn xerr_at(&self, i: usize) -> f64 {
        self.xerr.and_then(|e| e.get(i)).copied().unwrap_or(f64::NAN)
    }

    /// The reach of an error bar below and above its point, as non-negative numbers (0 on the
    /// side the direction leaves out); `None` when the error value is not finite.
    pub fn reach(&self, e: f64, direction: ErrorDirection) -> Option<(f64, f64)> {
        if !e.is_finite() {
            return None;
        }
        let e = e.abs();
        Some(match direction {
            ErrorDirection::Both => (e, e),
            ErrorDirection::Plus => (0.0, e),
            ErrorDirection::Minus => (e, 0.0),
        })
    }

    /// The reach of the Y error of row `i` below and above its value, `None` when it has none.
    pub fn err_reach(&self, i: usize) -> Option<(f64, f64)> {
        let Some(minus) = self.err_minus else { return self.reach(self.err_at(i), self.plot.error.direction) };
        let above = self.reach(self.err_at(i), ErrorDirection::Plus).map(|r| r.1);
        let below = self.reach(minus.get(i).copied().unwrap_or(f64::NAN), ErrorDirection::Minus).map(|r| r.0);
        (above.is_some() || below.is_some()).then(|| (below.unwrap_or(0.0), above.unwrap_or(0.0)))
    }

    /// True when the points of the plot do not all look the same: sizes or colours from a column, a colour list, or
    /// points with a style of their own.
    pub fn varied(&self) -> bool {
        self.size_z.is_some()
            || self.color_z.is_some()
            || self.list_colors.is_some()
            || !self.plot.decor.points.is_empty()
    }

    /// The style of its own that the point of row `i` has.
    pub fn point_style(&self, i: usize) -> Option<&argos_core::point_style::PointStyle> {
        self.plot.decor.points.iter().rev().find(|p| p.row == i)
    }

    /// The colour of row `i`: its own, else the one of the colour list, else none.
    pub fn point_color(&self, i: usize) -> Option<argos_core::Color> {
        let listed = || self.list_colors.as_ref().and_then(|c| c.get(i)).copied().flatten();
        self.point_style(i).and_then(|p| p.color).or_else(listed)
    }

    pub fn err_at(&self, i: usize) -> f64 {
        self.err.as_deref().and_then(|e| e.get(i)).copied().unwrap_or(f64::NAN)
    }
}

/// The plots of a layer as they are drawn.
pub(crate) struct LayerData<'a> {
    /// The visible plots whose Y column holds numbers, in plot order.
    pub plots: Vec<PlotData<'a>>,
    /// The number of members of the layer's stack, hidden plots included.
    pub members: usize,
    /// The least level step of the layer's significance brackets in the transformed space of its Y axis that
    /// the label height asks for at the scale last laid out (0 at first; the layout raises it until it settles).
    pub bracket_step: std::cell::Cell<f64>,
    /// The heat map or contour plot of the layer, with its numbers (T192).
    pub field: Option<crate::field::FieldGrid>,
}

pub(crate) use argos_core::stack::row_range;

/// [`collect`] for every layer of a graph, with the hexbin plots binned for the nominal frame of their layer.
/// Graph Slicer (T406, T444): each layer's plots are computed from the rows the slicer shows.
pub(crate) fn collect_graph<'a>(project: &'a Project, g: &'a argos_core::graph::Graph) -> Vec<LayerData<'a>> {
    let mut all: Vec<LayerData> = (0..g.layers.len()).map(|li| collect_layer(project, g, li)).collect();
    for (layer, d) in g.layers.iter().zip(&mut all) {
        let aspect = crate::hexbin::nominal_aspect(layer, g.page.width_pt, g.page.height_pt);
        for pd in &mut d.plots {
            let style = pd.plot.hexbin;
            if let Some(h) = &mut pd.hex {
                h.refit(&style, aspect);
            }
        }
    }
    all
}

/// Gives the curves of a colour mapped waterfall layer (graphing spec 13.17) the ends of the colour scale and their
/// Z value. The Y scale runs over the shown, finite Y values of every curve in the layer; the Z scale over the Z
/// values of the curves.
fn attach_waterfall_colors(project: &Project, layer: &Layer, plots: &mut [PlotData]) {
    use argos_core::graph::{Stack, WaterfallColor};
    let mode = layer.waterfall_color;
    if mode == WaterfallColor::None || !matches!(layer.stack, Stack::Waterfall { .. }) {
        return;
    }
    let zs: Vec<f64> =
        plots.iter().map(|pd| argos_core::stack::waterfall_z(project, pd.plot, pd.member.unwrap_or(0))).collect();
    let values: Vec<f64> = match mode {
        WaterfallColor::Z => zs.clone(),
        _ => plots
            .iter()
            .filter(|pd| pd.plot.kind.has_line())
            .flat_map(|pd| pd.rows().map(|r| pd.y[r]).collect::<Vec<_>>())
            .filter(|v| v.is_finite())
            .collect(),
    };
    let (lo, hi) = values.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(*v), b.max(*v)));
    if !(lo.is_finite() && hi.is_finite()) {
        return;
    }
    for (pd, z) in plots.iter_mut().zip(zs) {
        pd.wf = Some(WaterfallColors { mode, lo, hi, z });
    }
}

/// The `k`-th number of a fixed sequence that fills the range -0.5..0.5 evenly.
pub(crate) fn spread(k: usize) -> f64 {
    ((k as f64 + 1.0) * 0.618_033_988_749_894_9).fract() - 0.5
}

/// The X value of the `k`-th row of the column scatter plot at position `g + 1` (0-based `g`): the position
/// plus a fixed pseudo-random shift of up to 0.15 either way (the golden-ratio sequence, so the picture is the
/// same every time). Origin's points stayed within about +-0.15 of their column (measured); its jitter rule
/// itself was not measured, so the sequence is Argos's choice.
fn column_jitter(g: usize, k: usize) -> f64 {
    (g + 1) as f64 + spread(k) * 0.30
}

/// The drawable plots of a layer, in plot order, with their stack offsets. A plot that is hidden
/// or whose Y column is missing or not numeric is skipped (a hidden plot still keeps its place in
/// the stack).
pub(crate) fn collect<'a>(project: &'a Project, layer: &'a Layer) -> LayerData<'a> {
    collect_with(project, layer, &|_, _| None)
}

/// Layer `li` of graph `g` as [`collect_graph`] makes it: its plots read the rows the Graph Slicer shows (T444).
pub(crate) fn collect_layer<'a>(project: &'a Project, g: &'a argos_core::graph::Graph, li: usize) -> LayerData<'a> {
    collect_with(project, &g.layers[li], &|index, y| g.slicer_filter_in(project, li, index, y))
}

/// [`collect`] with the Graph Slicer's filter of a plot (its index in the layer, hidden plots counted, and its Y
/// column) added to the plot's filters from the start (T444): the histogram, box, statistics and other computed
/// plots are made from the rows the slicer shows, as the line and symbol plots are drawn.
pub(crate) fn collect_with<'a>(
    project: &'a Project,
    layer: &'a Layer,
    slicer: &dyn Fn(usize, argos_core::ColumnId) -> Option<&'a argos_core::rowfilter::RowFilter>,
) -> LayerData<'a> {
    let (places, members) = stack::places(project, layer);
    let mut cumulative = argos_core::stack::cumulative_add(project, layer);
    let piled = argos_core::stack::cumulative_piles(project, layer);
    let several_piled = piled.iter().flatten().count() > 1;
    let mut plots = Vec::new();
    let mut boxes = 0usize;
    let mut scatter_columns = 0usize;
    let mut ridges = 0usize;
    let mut intervals = 0usize;
    // The visible grouped box plots of indexed data share the width of a box; each has its slot.
    let indexed_boxes: Vec<usize> = layer
        .plots
        .iter()
        .enumerate()
        .filter(|(_, p)| p.visible && p.kind == PlotKind::Box && p.indexed.is_some())
        .map(|(i, _)| i)
        .collect();
    for (index, (plot, place)) in layer.plots.iter().zip(places).enumerate().filter(|(_, (p, _))| p.visible) {
        // A Pareto chart counts the cells of any column, text included.
        // So does an alluvial diagram without a weight column (T381): its Y column is a stage of text.
        let counted = matches!(plot.stat, Some(StatPlot::Pareto | StatPlot::ParetoCumulative))
            || (plot.kind == PlotKind::Sankey && !plot.sankey.stages.is_empty())
            || matches!(plot.kind, PlotKind::Network | PlotKind::Chord | PlotKind::UpSet)
            || (matches!(plot.kind, PlotKind::Treemap | PlotKind::Sunburst) && project.numeric(plot.y).is_none());
        let Some(y) = project.numeric(plot.y).or_else(|| counted.then_some(&[][..])) else { continue };
        // A Y column with a sampling interval stands at its own X (T84), even beside an X column:
        // Origin writes such a column as belonging to no X column (T303, T304).
        let sampled = project.column(plot.y).and_then(|c| c.sampling.as_ref());
        let x: Option<Cow<'_, [f64]>> = match (sampled, plot.x) {
            (Some(s), _) => Some(Cow::Owned(s.values(y.len()))),
            (None, Some(id)) => project.numeric(id).map(Cow::Borrowed),
            (None, None) => None,
        };
        let x_format = plot.x.filter(|_| sampled.is_none()).and_then(|id| project.column(id)).map(|c| c.format);
        let err = plot.y_error.and_then(|id| project.numeric(id));
        let xerr = plot.x_error.and_then(|id| project.numeric(id));
        let base = plot.y_base.and_then(|id| project.numeric(id));
        let (start, end) = row_range(plot, y.len());
        // Set As Begin / Set As End: the rows outside the column's data range are left out (T87).
        let (start, end) = match project.column(plot.y).and_then(|c| c.data_range) {
            Some(r) => r.clip(start, end),
            None => (start, end),
        };
        let active_mask = project.column(plot.y).and_then(|c| c.active_mask());
        // Hide Masked Points: masked rows become gaps, like missing values, and nothing is drawn red.
        let (y_plot, mask): (Cow<'_, [f64]>, _) = match active_mask {
            Some(m) if project.hide_masked => {
                let mut owned = y.to_vec();
                for &r in m.range(..owned.len()) {
                    owned[r] = f64::NAN;
                }
                (Cow::Owned(owned), None)
            }
            _ => (Cow::Borrowed(y), active_mask),
        };
        // Cumulative stacking: each row is drawn at its Y plus the Y of the plots before it.
        // Only where the plot keeps the column's rows and values: other coordinates and statistics replace them.
        let keeps_values = plot.stat.is_none() && matches!(layer.coords, Coords::Cartesian);
        let stacked_raw = (keeps_values && several_piled && piled[index].is_some()).then(|| y_plot.clone());
        let y_plot = match cumulative[index].take() {
            Some(add) => Cow::Owned(y_plot.iter().zip(&add).map(|(v, a)| v + a).collect()),
            None => y_plot,
        };
        let mut filters = project.plot_row_filters(plot);
        let slicer_filter = slicer(index, plot.y);
        // A slicer on some of the subgroup plots of indexed data only (T467) leaves their shared positions alone.
        let from_levels = |p: &argos_core::graph::Plot| {
            let made = p.visible && p.stat.is_none() && matches!(p.kind, PlotKind::Column | PlotKind::Box);
            p.indexed.as_ref().filter(|_| made).map(|ix| ix.group)
        };
        let sliced_alone = slicer_filter.filter(|_| {
            from_levels(plot).is_some_and(|group| {
                let mut others = layer.plots.iter().enumerate().filter(|(_, p)| from_levels(p) == Some(group));
                others.any(|(i, p)| slicer(i, p.y).is_none())
            })
        });
        if sliced_alone.is_none() {
            filters.extend(slicer_filter);
        }
        let mut pd = PlotData {
            plot,
            x,
            x_format,
            y: y_plot,
            stacked_raw,
            mask,
            mask_color: project.mask_color_rgb(),
            x_mask: plot
                .x
                .filter(|_| sampled.is_none())
                .and_then(|id| project.column(id))
                .and_then(|c| c.active_mask()),
            filters,
            err: err.map(Cow::Borrowed),
            xerr,
            err_minus: plot.error.minus_column.and_then(|id| project.numeric(id)),
            list_colors: plot.decor.colors.as_ref().map(|c| c.of_rows(y.len(), c.by.and_then(|id| project.column(id)))),
            base,
            stack: None,
            start,
            end,
            ox: place.ox,
            oy: place.oy,
            mx: place.mx,
            my: place.my,
            member: place.member,
            bar: None,
            boxed: None,
            column_at: None,
            gboxes: Vec::new(),
            categories: None,
            slot_label: None,
            violin: None,
            ridge: None,
            pie: None,
            size_z: plot.size_from.and_then(|id| project.numeric(id)),
            color_z: plot.color_from.and_then(|id| project.numeric(id)),
            spokes: None,
            closing: None,
            hist_raw: None,
            hex: None,
            vector: None,
            by_category: false,
            stock: None,
            marginal: None,
            wind_rose: None,
            kde2d: None,
            piper: None,
            marker_display: Default::default(),
            parallel: None,
            treemap: None,
            sunburst: None,
            sankey: None,
            network: None,
            chord: None,
            upset: None,
            wf: None,
            ribbon: None,
            surface: None,
            distribution: None,
            distribution_top: None,
            curve_note: None,
            hist_edges: None,
            label_format: project.column(plot.y).map_or_else(Default::default, |c| c.format),
            label_texts: match plot.decor.labels.form {
                LabelForm::Column { column } if plot.decor.labels.enable => project.column(column).map(cell_texts),
                _ => None,
            },
        };
        match plot.kind {
            _ if plot.stat.is_some() => {
                if !stat_data(project, &mut pd, intervals + 1) {
                    continue;
                }
                if matches!(plot.stat, Some(StatPlot::Interval { .. })) {
                    intervals += 1;
                }
            }
            PlotKind::Column | PlotKind::Box if plot.indexed.is_some() => {
                let slot = indexed_boxes.iter().position(|&i| i == index).unwrap_or(0);
                if !indexed_data(project, &mut pd, slot, indexed_boxes.len().max(1), sliced_alone) {
                    continue;
                }
            }
            PlotKind::Histogram => {
                // The plot shows the counts of the bins of its Y values: one point per bin.
                let values = pd.visible_values();
                let Some(bars) = crate::histogram::bars(&values, &plot.hist) else { continue };
                if let Some(look) = &plot.decor.distribution_curve
                    && let Some(curve) = crate::histogram::curve(look, &values, &plot.hist)
                {
                    pd.distribution_top = crate::histogram::range_top(&curve, &bars.y);
                    pd.distribution = Some(curve.points);
                    pd.curve_note = Some(curve.parameters);
                }
                pd.hist_edges = bars.edges;
                pd.hist_raw =
                    Some(pd.rows().filter(|r| !pd.mask.is_some_and(|m| m.contains(r))).map(|r| pd.y[r]).collect());
                pd.start = 0;
                pd.end = bars.y.len();
                pd.x = Some(Cow::Owned(bars.x));
                pd.y = Cow::Owned(bars.y);
                pd.mask = None;
                pd.filters.clear();
                pd.err = None;
                pd.xerr = None;
                pd.base = None;
            }
            PlotKind::Pie | PlotKind::Pie3D | PlotKind::PieBw => {
                let labels = plot.x.and_then(|id| project.column(id));
                // The plotted values: with Hide Masked Points a masked row is a gap, so it is no slice.
                let rows: Vec<usize> =
                    pd.rows().filter(|&r| pd.y.get(r).is_some_and(|v| v.is_finite() && *v > 0.0)).collect();
                pd.pie = Some(PieData {
                    values: rows.iter().map(|&r| pd.y[r]).collect(),
                    names: rows
                        .iter()
                        .map(|&r| labels.map_or_else(|| (r + 1).to_string(), |c| c.cell_text(r)))
                        .collect(),
                    value_texts: rows
                        .iter()
                        .map(|&r| project.column(plot.y).map_or_else(String::new, |c| c.cell_text(r)))
                        .collect(),
                    colors: (0..rows.len()).map(|i| layer.palette.color(i, rows.len())).collect(),
                    label_font: layer.x_axis.tick_font.clone(),
                    legend_font: layer.legend.font.clone(),
                    style: plot.pie.clone(),
                    rows: rows.clone(),
                });
                // A pie has no points on any axis.
                pd.end = pd.start;
                pd.mask = None;
                pd.err = None;
                pd.xerr = None;
                pd.base = None;
            }
            PlotKind::Treemap => {
                pd.treemap = crate::treemap::TreemapData::new(project, layer, &pd).map(Box::new);
                // A treemap has no points on any axis.
                pd.end = pd.start;
                pd.mask = None;
                pd.err = None;
                pd.xerr = None;
                pd.base = None;
            }
            PlotKind::UpSet => {
                pd.upset = crate::upset::UpSetData::new(project, layer, &pd).map(Box::new);
                // An UpSet plot has no points on any axis.
                pd.end = pd.start;
                pd.mask = None;
                pd.err = None;
                pd.xerr = None;
                pd.base = None;
            }
            PlotKind::Chord => {
                pd.chord = crate::chord::ChordData::new(project, layer, &pd).map(Box::new);
                // A chord diagram has no points on any axis.
                pd.end = pd.start;
                pd.mask = None;
                pd.err = None;
                pd.xerr = None;
                pd.base = None;
            }
            PlotKind::Network => {
                pd.network = crate::network::NetworkData::new(project, layer, &pd).map(Box::new);
                // A network plot has no points on any axis.
                pd.end = pd.start;
                pd.mask = None;
                pd.err = None;
                pd.xerr = None;
                pd.base = None;
            }
            PlotKind::Sankey => {
                pd.sankey = crate::sankey::SankeyData::new(project, layer, &pd).map(Box::new);
                // A Sankey diagram has no points on any axis.
                pd.end = pd.start;
                pd.mask = None;
                pd.err = None;
                pd.xerr = None;
                pd.base = None;
            }
            PlotKind::Sunburst => {
                pd.sunburst = crate::sunburst::SunburstData::new(project, layer, &pd).map(Box::new);
                // A sunburst has no points on any axis.
                pd.end = pd.start;
                pd.mask = None;
                pd.err = None;
                pd.xerr = None;
                pd.base = None;
            }
            PlotKind::Box
            | PlotKind::Violin
            | PlotKind::ViolinBox
            | PlotKind::ViolinPoint
            | PlotKind::ViolinQuartile
            | PlotKind::ViolinStick
            | PlotKind::HalfViolin => {
                boxes += 1;
                let label = project.plot_label(plot);
                // A violin leaves out masked rows (Origin's masked data are excluded from the plot);
                // the box chart takes every visible row as it always did.
                let values: Cow<[f64]> = if plot.kind.is_violin() && pd.mask.is_some() {
                    Cow::Owned(pd.rows().filter(|r| !pd.mask.is_some_and(|m| m.contains(r))).map(|r| pd.y[r]).collect())
                } else {
                    pd.visible_values()
                };
                // A split violin draws the rows that have one of the two values of its split column.
                let halves = plot.kind.is_violin().then(|| crate::violin::halves(project, &pd)).flatten();
                let values: Cow<[f64]> = match &halves {
                    Some(h) => Cow::Owned(h.iter().flat_map(|h| h.1.iter().copied()).collect()),
                    None => values,
                };
                let stats = if plot.kind == PlotKind::Box {
                    box_stats_with(&values, boxes as f64, label, &plot.decor.boxes.form)
                } else {
                    box_stats(&values, boxes as f64, label)
                };
                let Some(stats) = stats else { continue };
                if plot.kind.is_violin() {
                    let style = &plot.decor.violin;
                    let v = crate::violin::ViolinData::of_plot(&values, halves, style, stats.pos, &stats.label);
                    pd.violin = Some(v);
                }
                // The plot is the one point at the middle of its box.
                pd.x = Some(Cow::Owned(vec![stats.pos]));
                pd.y = Cow::Owned(vec![stats.median]);
                pd.start = 0;
                pd.end = 1;
                pd.mask = None;
                pd.filters.clear();
                pd.err = None;
                pd.xerr = None;
                pd.base = None;
                pd.boxed = Some(stats);
            }
            PlotKind::ColumnScatter => {
                scatter_columns += 1;
                // Every row stands at the plot's position, spread by Argos's own deterministic jitter
                // (Origin's rule was not measured; its points stayed within about +-0.15).
                let pos = scatter_columns as f64;
                pd.x = Some(Cow::Owned((0..pd.y.len()).map(|k| column_jitter(scatter_columns - 1, k)).collect()));
                pd.column_at = Some((pos, project.plot_label(plot)));
            }
            PlotKind::Ridgeline => {
                // Masked rows are left out, as in a violin; filtered rows too.
                let values: Vec<f64> =
                    pd.rows().filter(|r| !pd.mask.is_some_and(|m| m.contains(r))).map(|r| pd.y[r]).collect();
                ridges += 1;
                let ridge = crate::ridgeline::RidgeData::new(
                    &values,
                    ridges as f64,
                    project.plot_label(plot),
                    &plot.ridge,
                    &plot.hist,
                    layer.x_axis.scale,
                );
                // The plot is the one point at the left end of its curve, on its baseline.
                pd.x = Some(Cow::Owned(vec![ridge.x_extent().map_or(0.0, |e| e.0)]));
                pd.y = Cow::Owned(vec![ridge.pos]);
                pd.start = 0;
                pd.end = 1;
                pd.mask = None;
                pd.filters.clear();
                pd.err = None;
                pd.xerr = None;
                pd.base = None;
                pd.ridge = Some(ridge);
            }
            PlotKind::Piper => {
                pd.piper = plot.decor.piper.map(|s| crate::piper_plot::PiperData::new(project, &pd, s));
                // The diagram's axes are fixed; the samples are not points of the axes.
                pd.end = pd.start;
                pd.mask = None;
                pd.err = None;
                pd.xerr = None;
                pd.base = None;
            }
            PlotKind::Kde2d => {
                pd.kde2d = crate::kde2d::Kde2dData::new(&pd);
                pd.end = pd.start;
                pd.mask = None;
                pd.err = None;
                pd.xerr = None;
                pd.base = None;
            }
            PlotKind::WindRose => {
                pd.wind_rose = plot.decor.wind_rose.map(|s| crate::wind_rose::WindRoseData::new(project, &pd, s));
                // The wedges are not points; their extent counts through `wind_rose`.
                pd.end = pd.start;
                pd.mask = None;
                pd.err = None;
                pd.xerr = None;
                pd.base = None;
            }
            PlotKind::MarginalHistogram | PlotKind::MarginalBox => {
                let values = pd.visible_values().into_owned();
                let side = plot.decor.marginal.unwrap_or(argos_core::marginal::MarginalSide::Top);
                let bins = plot.kind == PlotKind::MarginalHistogram;
                let slot = f64::from(plot.decor.marginal_slot.unwrap_or(1));
                pd.marginal = crate::marginal_plot::MarginalData::new(&values, side, &plot.hist, bins, slot);
                // The bars or box are not points on the axes; their extent counts through `marginal`.
                pd.end = pd.start;
                pd.mask = None;
                pd.err = None;
                pd.xerr = None;
                pd.base = None;
            }
            PlotKind::HighLowClose | PlotKind::Candlestick | PlotKind::OhlcBar => {
                let stock = plot.decor.stock.map(|s| crate::stock_plot::StockData::new(project, &pd, s, pd.y.len()));
                pd.stock = stock;
            }
            PlotKind::VectorXyam | PlotKind::VectorXyxy => {
                pd.vector = plot.decor.vector.map(|s| {
                    crate::vector_plot::VectorData::new(project, s, plot.kind == PlotKind::VectorXyam, pd.y.len())
                });
            }
            PlotKind::Hexbin => {
                // The nominal frame is not known here (`collect_graph` refits it); a square one for now.
                pd.hex =
                    Some(crate::hexbin::HexData::new(&pd, &plot.hexbin, 1.0, layer.x_axis.scale, layer.y_axis.scale));
            }
            _ => {}
        }
        if let Some(polar) = layer.coords.polar() {
            polar_columns(&mut pd, polar.radius);
        }
        if let Some(s) = layer.coords.smith() {
            crate::smith::columns(&mut pd, s.z0);
        }
        if layer.coords.ternary().is_some() {
            crate::ternary::columns(&mut pd, plot.size_from.and_then(|id| project.numeric(id)));
        }
        if let Some(c) = layer.coords.space3d()
            && let Some(b) = crate::space3d::data_box(project, layer)
        {
            crate::space3d::columns(&mut pd, project, layer, c, &b, slicer_filter);
        }
        pd.marker_display = layer.markers;
        plots.push(pd);
    }
    if layer.coords.polar().is_some_and(|p| p.radar) {
        radar_columns(project, &mut plots);
    }
    crate::parallel::attach(project, layer, &mut plots);
    crate::ridgeline::set_scales(&mut plots);
    crate::wind_rose::pile(&mut plots);
    crate::box_plot::set_widths(&mut plots);
    stack_bars(&mut plots);
    if layer.x_axis.tick_label_source == TickLabelSource::Categories {
        for pd in &mut plots {
            place_by_category(project, pd);
        }
    }
    place_bars(&mut plots, &layer.bars);
    attach_waterfall_colors(project, layer, &mut plots);
    // A polar contour closes round the circle, as Origin 2016's does (T399); Extract Contour Lines reads the same grid.
    let field = layer.field.as_ref().and_then(|f| crate::field::drawn_grid(project, f, layer));
    // The violins of a layer are scaled against each other.
    crate::violin::scale_layer(&mut plots);
    LayerData { plots, members, bracket_step: std::cell::Cell::new(0.0), field }
}

/// Reads the two columns of a plot of a polar layer as `(angle, radius)`: `x` becomes the angle
/// and `y` the radius, whichever column the layer takes the radius from (a missing X column is
/// the row number). Error bars are not drawn in polar layers.
fn polar_columns(pd: &mut PlotData, radius: argos_core::graph::RadiusColumn) {
    pd.err = None;
    pd.xerr = None;
    pd.x_format = None;
    if radius == argos_core::graph::RadiusColumn::X {
        let angle = std::mem::replace(&mut pd.y, Cow::Owned(Vec::new()));
        let r = pd.x.take().unwrap_or_else(|| Cow::Owned((1..=angle.len()).map(|i| i as f64).collect()));
        pd.end = pd.end.min(r.len());
        pd.x = Some(angle);
        pd.y = r;
    }
}

/// Reads the plots of a radar layer (graphing spec 14.19) as `(angle, value)` pairs: row `i` of `n`
/// is the spoke at `360 i / n` degrees, `n` the number of rows of the longest plot, and every plot
/// ends with its first visible point again one turn later, which closes the polygon. The spokes are named
/// by the cells of the first plot's X column, or by the row numbers.
fn radar_columns(project: &Project, plots: &mut [PlotData]) {
    let n = plots.iter().map(|pd| pd.end.saturating_sub(pd.start)).max().unwrap_or(0);
    if n == 0 {
        return;
    }
    let first = &plots[0];
    let labels = first.plot.x.and_then(|id| project.column(id));
    let names: Vec<String> = (0..n)
        .map(|i| {
            let row = first.start + i;
            // An empty cell of the X column leaves the spoke with its row number.
            labels.map(|c| c.cell_text(row)).filter(|t| !t.is_empty()).unwrap_or_else(|| (row + 1).to_string())
        })
        .collect();
    let angle = |i: usize| 360.0 * i as f64 / n as f64;
    for pd in plots.iter_mut() {
        // Rows keep their place (the mask counts rows of the column); the first drawn row is
        // repeated once after the last, one turn later, to close the polygon.
        let (start, end) = (pd.start, pd.end.min(pd.y.len()));
        if start >= end {
            continue;
        }
        let mut ys: Vec<f64> = pd.y[..end].to_vec();
        let mut xs: Vec<f64> = (0..end).map(|r| angle(r.saturating_sub(start))).collect();
        let first_visible = pd.rows().next();
        if let Some(first) = first_visible {
            ys.push(ys[first]);
            xs.push(360.0 + angle(first - start));
        }
        pd.end = ys.len();
        pd.x = Some(Cow::Owned(xs));
        pd.y = Cow::Owned(ys);
        pd.closing = first_visible;
        pd.err = None;
        pd.xerr = None;
        pd.x_format = None;
        pd.spokes = Some(names.clone());
    }
}

/// A percentage of the model clamped to `lo..=hi`; a value that is not finite takes `default`.
fn percent(v: f64, lo: f64, hi: f64, default: f64) -> f64 {
    if v.is_finite() { v.clamp(lo, hi) } else { default }
}

/// Gives every column plot of a layer its place in the group of bars (graphing spec 14.4): the bars
/// at one X position together take `(1 - gap) * s` and stand side by side in plot order, each
/// `w` wide and `w * (1 - overlap)` from the one before it.
fn place_bars(plots: &mut [PlotData], bars: &BarSpacing) {
    let mut columns: Vec<usize> = (0..plots.len()).filter(|&i| plots[i].plot.kind.is_bar()).collect();
    if !bars.by_group {
        return place_bar_group(plots, bars, &columns);
    }
    // stacked and floating plots share their place whether they are in a group or not
    let own_place =
        |pd: &PlotData| pd.plot.group.is_none() && !pd.plot.kind.is_stacked_column() && !pd.plot.kind.is_floating();
    while let Some(&first) = columns.first() {
        let group = plots[first].plot.group;
        let (together, rest) = if own_place(&plots[first]) {
            (vec![first], columns[1..].to_vec())
        } else {
            columns.iter().partition(|&&i| plots[i].plot.group == group && !own_place(&plots[i]))
        };
        place_bar_group(plots, bars, &together);
        columns = rest;
    }
}

fn place_bar_group(plots: &mut [PlotData], bars: &BarSpacing, columns: &[usize]) {
    let Some(&first) = columns.first() else { return };
    let s = bar_spacing(&plots[first]);
    // Histogram bars touch unless they have a gap of their own.
    let gap = if plots[first].plot.kind == PlotKind::Histogram {
        percent(plots[first].plot.hist.gap_pct.unwrap_or(0.0), 0.0, 100.0, 0.0) / 100.0
    } else if let Some(w) = bars.width_pct {
        // Width (in %) replaces the gap: the bars together take that share of the spacing.
        1.0 - percent(w, 0.0, 100.0, 100.0 - argos_core::graph::DEFAULT_BAR_GAP_PCT) / 100.0
    } else {
        percent(bars.gap_pct, 0.0, 100.0, argos_core::graph::DEFAULT_BAR_GAP_PCT) / 100.0
    };
    let overlap = percent(bars.overlap_pct, -100.0, 100.0, 0.0) / 100.0;
    // Stacked plots share one slot, which stands where the first of them stands; so do floating ones.
    let mut slot_of = vec![0usize; plots.len()];
    let mut slots = 0usize;
    let mut stacked_slot = None;
    for &i in columns {
        if plots[i].plot.kind.is_stacked_column() || plots[i].plot.kind.is_floating() {
            slot_of[i] = *stacked_slot.get_or_insert_with(|| {
                slots += 1;
                slots - 1
            });
        } else {
            slot_of[i] = slots;
            slots += 1;
        }
    }
    let n = slots as f64;
    let group = (1.0 - gap) * s;
    let width = group / (1.0 + (n - 1.0) * (1.0 - overlap));
    let step = width * (1.0 - overlap);
    for &i in columns {
        plots[i].bar = Some(BarSlot { left: -group / 2.0 + slot_of[i] as f64 * step, width, spacing: s });
    }
}

/// Piles the stacked plots of a layer: the bar or area of each plot starts where those of the
/// plots before it (of the same family, columns or areas) end, row by row (a missing value counts
/// as 0). With a 100 % plot among them every pile is scaled to a total of 100.
fn stack_bars(plots: &mut [PlotData]) {
    for areas in [false, true] {
        let idx: Vec<usize> = (0..plots.len())
            .filter(|&i| {
                let k = plots[i].plot.kind;
                if areas { k.is_stacked_area() } else { k.is_stacked_column() }
            })
            .collect();
        pile(plots, &idx);
    }
}

fn pile(plots: &mut [PlotData], idx: &[usize]) {
    if idx.is_empty() {
        return;
    }
    let rows = idx.iter().map(|&i| plots[i].y.len()).max().unwrap_or(0);
    let percent = idx.iter().any(|&i| plots[i].plot.kind.is_percent_stacked());
    let value = |pd: &PlotData, r: usize| {
        if pd.row_shown(r) { pd.y.get(r).copied().filter(|v| v.is_finite()).unwrap_or(0.0) } else { 0.0 }
    };
    let totals: Vec<f64> = (0..rows).map(|r| idx.iter().map(|&i| value(&plots[i], r)).sum()).collect();
    let mut run = vec![0.0; rows];
    for &i in idx {
        let (mut lo, mut hi) = (vec![f64::NAN; rows], vec![f64::NAN; rows]);
        for r in 0..rows {
            let scale = if !percent {
                1.0
            } else if totals[r] != 0.0 {
                100.0 / totals[r]
            } else {
                0.0
            };
            let shown = plots[i].row_shown(r) && plots[i].y.get(r).is_some_and(|v| v.is_finite());
            lo[r] = run[r] * scale;
            run[r] += value(&plots[i], r);
            if shown {
                hi[r] = run[r] * scale;
            }
        }
        plots[i].stack = Some((lo, hi));
    }
}

/// The X spacing s of a column plot: 1 without an X column of numbers (the bars stand at row numbers),
/// otherwise the mean distance between X values, `(largest X - smallest X) / (n - 1)`, where the X
/// values are those of the drawn rows and n counts the rows of the row range that have a Y value (an
/// empty row between two groups of bars does not count, a row with only its X missing does); 1 when
/// that is not a number above 0.
fn bar_spacing(pd: &PlotData) -> f64 {
    // Indexed plots stand at the categories 1, 2, ..., whichever of them this subgroup lacks.
    if pd.x.is_none() || pd.plot.indexed.is_some() || pd.by_category {
        return 1.0;
    }
    let rows = pd.rows().filter(|&i| pd.val_at(i).is_finite()).count();
    let xs = pd.rows().filter(|&i| pd.val_at(i).is_finite()).map(|i| pd.cat_at(i)).filter(|x| x.is_finite());
    let (lo, hi) = xs.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), x| (lo.min(x), hi.max(x)));
    let s = (hi - lo) / (rows as f64 - 1.0);
    if rows >= 2 && s.is_finite() && s > 0.0 { s } else { 1.0 }
}

/// The X column of a plot when it holds text (sample names).
fn text_x_column<'a>(project: &'a Project, pd: &PlotData) -> Option<&'a Column> {
    pd.plot.x.and_then(|id| project.column(id)).filter(|c| !c.data.is_numeric())
}

/// The different texts of a column in the order they appear in, without empty ones.
pub(crate) fn category_texts(column: &Column) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for text in cell_texts(column) {
        if !text.is_empty() && !found.contains(&text) {
            found.push(text);
        }
    }
    found
}

/// The numbers of the categories of the first `rows` cells of a text column (NaN for an empty cell).
pub(crate) fn category_places(column: &Column, rows: usize) -> Vec<f64> {
    let categories = category_texts(column);
    let at = |text: String| categories.iter().position(|c| *c == text).map_or(f64::NAN, |k| (k + 1) as f64);
    (0..rows).map(|row| at(column.cell_text(row))).collect()
}

/// Puts the rows of a plot with text as X at the numbers of their categories.
fn place_by_category(project: &Project, pd: &mut PlotData) {
    let Some(column) = text_x_column(project, pd) else { return };
    pd.x = Some(Cow::Owned(category_places(column, pd.y.len())));
    pd.by_category = true;
}

/// The column whose cells label the major ticks of an axis (graphing spec 14.3), if any. `first`
/// is the first plot the axis shows.
pub(crate) fn label_column<'a>(
    project: &'a Project,
    axis: &Axis,
    dim: Dim,
    first: Option<&PlotData>,
) -> Option<&'a Column> {
    match axis.tick_label_source {
        TickLabelSource::Numbers => None,
        TickLabelSource::Column { column } => project.column(column),
        TickLabelSource::Auto | TickLabelSource::Categories if dim == Dim::X => text_x_column(project, first?),
        TickLabelSource::Auto | TickLabelSource::Categories => None,
    }
}

/// Whether a linear X axis is a category axis (graphing spec 14.3): its first plot has no X column
/// of numbers, and that plot's X column holds text or the labels come from a chosen column. Its
/// rows then stand at the row numbers 1, 2, 3, ... and the axis gets half a step of room at each end.
pub(crate) fn is_category(project: &Project, axis: &Axis, first: Option<&PlotData>) -> bool {
    let Some(pd) = first else { return false };
    if axis.scale != ScaleKind::Linear || (pd.x.is_some() && !pd.by_category) {
        return false;
    }
    text_x_column(project, pd).is_some()
        || matches!(axis.tick_label_source, TickLabelSource::Column { column } if project.column(column).is_some())
}

/// The cells of a label column as they show in the worksheet.
pub(crate) fn cell_texts(column: &Column) -> Vec<String> {
    (0..column.len()).map(|row| column.cell_text(row)).collect()
}

/// Which coordinate of the plots an axis shows.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum Dim {
    X,
    Y,
}

/// Finite data range of one coordinate, as drawn (with the stack offsets), over all rows where
/// both X and Y are finite. The ends of error bars and the lower ends of floating and stacked
/// bars count too (Origin's automatic range reaches the ends of the error bars). On a log axis
/// only positive values count.
///
/// A cumulative layer of two or more plots follows Origin (graphing spec 13.15): its range takes in
/// each plot's own Y values as well as the drawn ones, leaves out those that are exactly 0, and while
/// the plots so far have only one value, that value counts with the range of a constant axis. A plot
/// with error values reaches the ends of its error bars about its own values, not the drawn ones, and
/// keeps its zeros there. A layer of one plot is ranged like any other.
pub(crate) fn axis_range<'p, 'a: 'p>(
    pds: impl IntoIterator<Item = &'p PlotData<'a>>,
    dim: Dim,
    scale: ScaleKind,
) -> Option<(f64, f64)> {
    let pds: Vec<&PlotData<'a>> = pds.into_iter().collect();
    // A cumulative layer of zeros alone still has a range.
    range_of(&pds, dim, scale, true).or_else(|| range_of(&pds, dim, scale, false))
}

/// [`axis_range`], with or without the zeros that a cumulative layer leaves out.
fn range_of(pds: &[&PlotData<'_>], dim: Dim, scale: ScaleKind, skip_zeros: bool) -> Option<(f64, f64)> {
    let r: Cell<Option<(f64, f64)>> = Cell::new(None);
    // What the error bars of cumulative plots reach. It is kept apart from `r`: it does not count when asking
    // whether the plots so far have only one value.
    let ends: Cell<Option<(f64, f64)>> = Cell::new(None);
    let widen = |cell: &Cell<Option<(f64, f64)>>, v: f64| {
        if scale.accepts(v) {
            cell.set(Some(match cell.get() {
                None => (v, v),
                Some((lo, hi)) => (lo.min(v), hi.max(v)),
            }));
        }
    };
    let add = |v: f64| widen(&r, v);
    let add_end = |v: f64| widen(&ends, v);
    for pd in pds {
        let before = r.get();
        if let Some(k) = &pd.kde2d {
            let (a, b) = k.extent(dim == Dim::X, pd.plot.decor.kde2d.as_ref());
            add(a);
            add(b);
            continue;
        }
        if let Some(w) = &pd.wind_rose {
            let (a, b) = w.extent(dim == Dim::X);
            add(a);
            add(b);
            continue;
        }
        if let Some(m) = &pd.marginal {
            let (a, b) = m.extent(dim == Dim::X);
            add(a);
            add(b);
            continue;
        }
        // Stock plots: every row's high and low (and open and close) count for the Y axis.
        if let Some(s) = &pd.stock
            && dim == Dim::Y
        {
            s.values(pd.start, pd.end).for_each(add);
        }
        if let Some(hex) = &pd.hex {
            if let Some((x0, x1, y0, y1)) = hex.extent() {
                if dim == Dim::X {
                    add(x0);
                    add(x1);
                } else {
                    add(y0);
                    add(y1);
                }
            }
            continue;
        }
        if let Some(rd) = &pd.ridge {
            if dim == Dim::X {
                if let Some((lo, hi)) = rd.x_extent() {
                    add(pd.display_x(lo));
                    add(pd.display_x(hi));
                }
                // The data themselves keep the range valid where the curve's ends cannot be placed.
                if let (Some(&first), Some(&last)) = (rd.values.first(), rd.values.last()) {
                    add(pd.display_x(first));
                    add(pd.display_x(last));
                }
            } else {
                add(pd.display_y(rd.pos - rd.rug_reach(&pd.plot.ridge)));
                add(pd.display_y(rd.pos + rd.peak() * rd.scale));
            }
            continue;
        }
        if let (Some(b), Some(v)) = (&pd.boxed, &pd.violin) {
            if dim == Dim::X {
                // "Scale to Maximum" above 100 reaches past the box width.
                let half = (crate::violin::VIOLIN_WIDTH / 2.0).max(v.max_half_width());
                add(pd.display_x(b.pos - half));
                add(pd.display_x(b.pos + half));
            } else if let Some((lo, hi)) = v.y_extent() {
                add(pd.display_y(lo));
                add(pd.display_y(hi));
                // The curve ends reach below the smallest value and can be <= 0 where the data are not,
                // which a log axis cannot show: the data and the box marks keep the range valid.
                if let (Some(&first), Some(&last)) = (v.values.first(), v.values.last()) {
                    add(pd.display_y(first));
                    add(pd.display_y(last));
                }
                for y in [b.whisker_low, b.q1, b.median, b.q3, b.whisker_high] {
                    add(pd.display_y(y));
                }
            }
            continue;
        }
        for b in &pd.gboxes {
            if dim == Dim::X {
                add(pd.display_x(b.pos - b.width / 2.0));
                add(pd.display_x(b.pos + b.width / 2.0));
            } else {
                crate::box_plot::extent(b, &pd.plot.decor.boxes).for_each(|v| add(pd.display_y(v)));
            }
        }
        if !pd.gboxes.is_empty() {
            continue;
        }
        if let Some(b) = &pd.boxed {
            if dim == Dim::X {
                add(pd.display_x(b.pos - BOX_WIDTH / 2.0));
                add(pd.display_x(b.pos + BOX_WIDTH / 2.0));
            } else {
                crate::box_plot::extent(b, &pd.plot.decor.boxes).for_each(|v| add(pd.display_y(v)));
            }
            continue;
        }
        if dim == Dim::X
            && let Some(edges) = &pd.hist_edges
        {
            edges.iter().for_each(|&(a, b)| {
                add(pd.display_x(a));
                add(pd.display_x(b));
            });
        }
        // A distribution curve over the bars reaches its highest sampled point, the bars do not hide it (T806).
        if dim == Dim::Y
            && let Some(top) = pd.distribution_top
        {
            add(pd.display_y(top));
        }
        let dir = pd.plot.error.direction;
        let transposed = pd.transposed();
        let value_dim = if transposed { Dim::X } else { Dim::Y };
        for i in pd.rows() {
            let (x, y) = (pd.x_at(i), pd.y_at(i));
            if !(x.is_finite() && y.is_finite()) {
                continue;
            }
            // Vector plots: a row that lacks a number for its arrow is left out whole, as Origin does.
            if let Some(v) = &pd.vector {
                if !v.complete(i) {
                    continue;
                }
                // Vector XYXY: the arrow's end point counts for the axes too.
                if let Some(&(ex, ey)) = v.ends().get(i) {
                    add(if dim == Dim::X { pd.display_x(ex) } else { pd.display_y(ey) });
                }
            }
            let raw = pd.stacked_raw.as_ref().and_then(|raw| raw.get(i).copied());
            match raw {
                Some(raw) if skip_zeros => {
                    if dim == Dim::Y {
                        [y, raw].into_iter().filter(|&v| v != 0.0).for_each(add);
                    } else if y != 0.0 || raw != 0.0 {
                        add(x);
                    }
                }
                _ => add(if dim == Dim::X { x } else { y }),
            }
            if let Some(ends) = pd.vector.as_ref().and_then(|v| v.world_endpoints(pd, i))
                && ends.iter().all(|(x, y)| x.is_finite() && y.is_finite())
            {
                for (x, y) in ends {
                    add(if dim == Dim::X { x } else { y });
                }
            }
            // A plot of a cumulative layer with error values: the point counts even where it is 0, and its bars
            // reach from its own value.
            if let Some(raw) = raw
                && (pd.err.is_some() || pd.err_minus.is_some() || pd.xerr.is_some())
            {
                let (v, reach) = match dim {
                    Dim::X => (x, pd.reach(pd.xerr_at(i), dir)),
                    Dim::Y => (raw, pd.err_reach(i)),
                };
                let (below, above) = reach.unwrap_or((0.0, 0.0));
                add_end(v - below);
                add_end(v + above);
                continue;
            }
            if dim == value_dim {
                let v = if transposed { x } else { y };
                if let Some((below, above)) = pd.err_reach(i) {
                    add(v - below);
                    add(v + above);
                }
                if let Some(b) = pd.base_at(i) {
                    add(b);
                }
            }
            if dim == Dim::X
                && !pd.plot.kind.is_bar()
                && let Some((below, above)) = pd.reach(pd.xerr_at(i), dir)
            {
                add(x - below);
                add(x + above);
            }
        }
        // While a cumulative layer has one value only, it counts with the range of a constant axis.
        if let Some((a, b)) = before
            && a == b
            && (r.get() != before || ends.get().is_some_and(|e| e != (a, a)))
            && scale == ScaleKind::Linear
            && pd.stacked_raw.is_some()
            && let Some((from, to, _)) = argos_core::autorange::constant_range(a)
        {
            add(from);
            add(to);
        }
    }
    if let Some((lo, hi)) = ends.get() {
        // Error bars do not hide that the plots have only one value.
        if let Some((a, b)) = r.get()
            && a == b
            && scale == ScaleKind::Linear
            && let Some((from, to, _)) = argos_core::autorange::constant_range(a)
        {
            add(from);
            add(to);
        }
        add(lo);
        add(hi);
    }
    r.get()
}

/// A frame given as fractions of the page, in points.
pub(crate) fn page_frame(f: &Frame, page: &Page) -> Rect {
    Rect {
        x: f.left * page.width_pt,
        y: f.top * page.height_pt,
        w: f.width * page.width_pt,
        h: f.height * page.height_pt,
    }
}

/// A frame given as fractions of the parent layer's frame `parent` (a linked layer), in points.
pub(crate) fn linked_frame(f: &Frame, parent: Rect) -> Rect {
    Rect {
        x: parent.x + f.left * parent.w,
        y: parent.y + f.top * parent.h,
        w: f.width * parent.w,
        h: f.height * parent.h,
    }
}

/// The X axis as it is drawn when it differs from the stored one: an X column in a date, time or
/// date-time format gives date tick labels, unless the axis has a tick format of its own. A custom
/// date or time format is used as it is written, so the labels read as the column does; where it cannot tell the ticks
/// apart, the labels show more (`TickFormat::Column`).
pub(crate) fn date_axis<'p, 'a: 'p>(axis: &Axis, pds: impl IntoIterator<Item = &'p PlotData<'a>>) -> Option<Axis> {
    if axis.tick_format != TickFormat::Auto {
        return None;
    }
    let format = pds.into_iter().find_map(|pd| match pd.x_format {
        Some(NumberFormat::Date(d) | NumberFormat::DateTime(d, _)) => Some(TickFormat::DateTime(d)),
        Some(NumberFormat::Time(_)) => Some(TickFormat::DateTime(DatePattern::default())),
        Some(NumberFormat::Custom(code)) if code.is_date_time() => Some(TickFormat::Column(code)),
        _ => None,
    })?;
    let mut drawn = axis.clone();
    drawn.tick_format = format;
    Some(drawn)
}
