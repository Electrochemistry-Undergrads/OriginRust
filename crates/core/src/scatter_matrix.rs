//! Plot > Statistics > Scatter Matrix (T114), after Origin's `plot_matrix` (`docs/spec/graphing.md`, "Scatter
//! matrix"; Origin's documentation only, not measured):
//!
//! - Each selected numeric column is a variable; every column is plotted against every other one, each pair in
//!   its own layer of one graph, the layers in an n x n grid. The cell in row `r`, column `c` holds column `c` on
//!   X and column `r` on Y, so one grid column shares its X variable and one grid row its Y variable.
//! - Origin's Matrix Display: Square (every cell, the default), Upper or Lower Triangular (the cells above or
//!   below the diagonal, and the diagonal itself).
//! - Origin's Show in Diagonal Cells: None (the default) or a histogram of the variable; Variables in Diagonal
//!   Cells (on by default) writes the column's name in its diagonal cell. Gap is a percentage of the page between
//!   neighbouring cells (0 by default).
//!
//! Measured in Origin 2016 (T313, graphing 35) and copied for a square matrix: the usual landscape page, the grid
//! 8 % from the left and 5 % from the top with cells 87 / n % in size; tick labels on every outer side except in the
//! diagonal cells; the names as axis titles along the bottom and the left; blue squares of size 9; a tick step of a
//! quarter of the range to two significant digits. Argos's own choices: the triangular layouts, the automatic axis
//! limits (Origin's rule was not found), inward ticks and a closed frame in every cell, tick labels and names
//! shrinking with the number of variables.

use crate::autorange::linear_range;
use crate::graph::{
    AxisSide, Dash, EllipseLine, Frame, HistogramStyle, PlotKind, TextLabel, TickDirection, TrendKind, Trendline,
};
use crate::ids::{ColumnId, WindowId};
use crate::panels::{PanelLayout, PanelOrder, PanelPage};
use crate::project::{Project, ProjectError, Window};
use crate::template::Template;
use serde::{Deserialize, Serialize};

/// The most variables a scatter matrix takes: 8 x 8 cells is the largest grid of layers (64).
pub const MAX_VARIABLES: usize = 8;

/// The trend label's margin from the cell's top left corner, in points (as in `argos_plot`'s trend labels).
const FIT_LABEL_MARGIN_PT: f64 = 6.0;
/// The longest label line in characters ("Pearson's r = -0.1234" and "Adj. R^2 = -0.1234" are both shorter).
const FIT_LABEL_CHARS: f64 = 22.0;
/// The width of a character in the label font, in em (a generous figure for digits and letters).
const FIT_CHAR_EM: f64 = 0.6;

/// The largest share of a cell's height that the label takes, so that a low cell keeps room for its data.
const FIT_LABEL_MAX_SHARE: f64 = 0.5;

/// The height of `lines` label lines in em, with the descent of the last.
fn fit_label_em(lines: usize) -> f64 {
    1.3 * (lines.max(1) as f64 - 1.0) + 1.6
}

/// The font size of a fitted cell's label: the tick label size, or smaller when the longest line would not fit
/// the cell's width or the `lines` lines would take more than half its height (T313: the labels must stay inside
/// their cell, above the data). `cell` is the cell's width and height in points.
fn fit_label_size(cell: (f64, f64), tick_pt: f64, lines: usize) -> f64 {
    let wide = (cell.0 - 2.0 * FIT_LABEL_MARGIN_PT) / (FIT_LABEL_CHARS * FIT_CHAR_EM);
    let high = (FIT_LABEL_MAX_SHARE * cell.1 - FIT_LABEL_MARGIN_PT) / fit_label_em(lines);
    tick_pt.min(wide).min(high).max(1.0)
}

/// The share of the cell's height that the label's `lines` lines take from its top, with the descent of the last
/// and half a symbol of `symbol_pt` below them. `height_pt` is the cell's height in points.
fn fit_label_share(height_pt: f64, size: f64, lines: usize, symbol_pt: f64) -> f64 {
    let height = FIT_LABEL_MARGIN_PT + size * fit_label_em(lines) + symbol_pt / 2.0;
    (height / height_pt.max(1.0)).min(0.9)
}

/// Origin's Matrix Display.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MatrixDisplay {
    /// Every cell: each pair twice, once each way round.
    #[default]
    Square,
    /// The diagonal and the cells right of it.
    Upper,
    /// The diagonal and the cells left of it.
    Lower,
}

impl MatrixDisplay {
    pub const ALL: [MatrixDisplay; 3] = [MatrixDisplay::Square, MatrixDisplay::Upper, MatrixDisplay::Lower];

    /// The name in Origin's dialog.
    pub fn label(self) -> &'static str {
        match self {
            MatrixDisplay::Square => "Square",
            MatrixDisplay::Upper => "Upper Triangular",
            MatrixDisplay::Lower => "Lower Triangular",
        }
    }

    /// The name on the command line.
    pub fn name(self) -> &'static str {
        match self {
            MatrixDisplay::Square => "square",
            MatrixDisplay::Upper => "upper",
            MatrixDisplay::Lower => "lower",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|d| d.name().eq_ignore_ascii_case(name))
    }

    /// Whether the cell in grid row `r`, column `c` is drawn.
    pub fn shows(self, r: usize, c: usize) -> bool {
        match self {
            MatrixDisplay::Square => true,
            MatrixDisplay::Upper => c >= r,
            MatrixDisplay::Lower => c <= r,
        }
    }
}

/// Origin's Show in Diagonal Cells (the two Argos has; Origin also offers a box chart and distribution curves).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MatrixDiagonal {
    #[default]
    None,
    Histogram,
}

impl MatrixDiagonal {
    pub const ALL: [MatrixDiagonal; 2] = [MatrixDiagonal::None, MatrixDiagonal::Histogram];

    pub fn label(self) -> &'static str {
        match self {
            MatrixDiagonal::None => "None",
            MatrixDiagonal::Histogram => "Histogram",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            MatrixDiagonal::None => "none",
            MatrixDiagonal::Histogram => "histogram",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|d| d.name().eq_ignore_ascii_case(name))
    }
}

/// The settings of a scatter matrix (Origin's dialog defaults).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScatterMatrixOptions {
    pub display: MatrixDisplay,
    pub diagonal: MatrixDiagonal,
    /// Write each variable's name in its diagonal cell.
    pub names: bool,
    /// Space between neighbouring cells, in percent of the page (0 to 10).
    pub gap_pct: f64,
    /// Draw a least-squares line in every off-diagonal cell (T313; Origin's Linear Fit).
    pub linear_fit: bool,
    /// Write Pearson's r of that line in its cell (needs `linear_fit`).
    pub pearson_r: bool,
    /// Write the adjusted R-square of that line in its cell (needs `linear_fit`).
    pub adj_r2: bool,
    /// The width of the graph's page in points; `None` keeps the template's. The fit labels are sized for it.
    pub page_width_pt: Option<f64>,
    /// The height of the graph's page in points, as `page_width_pt`.
    pub page_height_pt: Option<f64>,
    /// Draw the prediction ellipse of every off-diagonal cell at this confidence level in percent (0 to 100 exclusive,
    /// 95 in Origin's dialog); `None` draws none (T114).
    pub ellipse: Option<f64>,
}

impl Default for ScatterMatrixOptions {
    fn default() -> Self {
        ScatterMatrixOptions {
            display: MatrixDisplay::Square,
            diagonal: MatrixDiagonal::None,
            names: true,
            gap_pct: 0.0,
            linear_fit: false,
            pearson_r: false,
            adj_r2: false,
            page_width_pt: None,
            page_height_pt: None,
            ellipse: None,
        }
    }
}

/// The largest gap between cells, in percent of the page.
pub const MAX_GAP_PCT: f64 = 10.0;

/// The page margins around the grid, in percent of the page: left, right, top, bottom. Origin 2016 puts the
/// grid of a square matrix 8 % from the left and 5 % from the top of its usual landscape page, the cells
/// together 87 % wide and tall (measured on 2, 3 and 4 variables, T313). An upper matrix mirrors them.
const MARGINS: (f64, f64, f64, f64) = (8.0, 5.0, 5.0, 8.0);

/// The margins of a matrix shown as `display`: left, right, top, bottom in percent of the page.
pub fn margins(display: MatrixDisplay) -> (f64, f64, f64, f64) {
    let (left, right, top, bottom) = MARGINS;
    if display == MatrixDisplay::Upper { (right, left, bottom, top) } else { (left, right, top, bottom) }
}

impl Project {
    /// Plots the scatter matrix of `columns` (two to [`MAX_VARIABLES`] numeric columns, in selection order) with
    /// `options`: one undoable change of the project when called through the document's edit. Layers are the shown
    /// cells row by row from the top left.
    pub fn plot_scatter_matrix(
        &mut self,
        columns: &[ColumnId],
        options: &ScatterMatrixOptions,
    ) -> Result<WindowId, ProjectError> {
        let n = columns.len();
        if !(2..=MAX_VARIABLES).contains(&n) {
            return Err(ProjectError::ScatterMatrixColumns(n));
        }
        if !(0.0..=MAX_GAP_PCT).contains(&options.gap_pct) {
            return Err(ProjectError::ScatterMatrixGap);
        }
        if let Some(percent) = options.ellipse
            && !(percent > 0.0 && percent < 100.0)
        {
            return Err(ProjectError::ScatterMatrixEllipse);
        }
        let mut variables: Vec<(String, Vec<f64>)> = Vec::with_capacity(n);
        for &c in columns {
            let col = self.column(c).ok_or(ProjectError::NoSuchColumn(c))?;
            let name = col.display_name().to_string();
            let values = col.numeric().ok_or(ProjectError::ScatterMatrixText(name.clone()))?.to_vec();
            variables.push((name, values));
        }
        let long_name = self.locate(columns[0]).map(|(b, _, _)| b.title_for_graph());

        let (left, right, top, bottom) = margins(options.display);
        let layout = PanelLayout {
            rows: n,
            cols: n,
            h_gap: options.gap_pct,
            v_gap: options.gap_pct,
            margin_left: left,
            margin_right: right,
            margin_top: top,
            margin_bottom: bottom,
            order: PanelOrder::TopDown,
            link_x: false,
            link_y: false,
            page: PanelPage::Keep,
        };
        let frames = layout.frames()?;
        let cells: Vec<(usize, usize)> =
            (0..n).flat_map(|r| (0..n).map(move |c| (r, c))).filter(|&(r, c)| options.display.shows(r, c)).collect();

        let mut g = Template::ScatterMatrix.new_graph(WindowId(0), "");
        let mut base = g.layers[0].clone();
        let scale = (2.0 / n as f64).min(1.0);
        for axis in [&mut base.x_axis, &mut base.y_axis] {
            axis.tick_font.size_pt = (axis.tick_font.size_pt * scale).max(9.0);
            axis.major_tick_len_pt *= scale.max(0.5);
            axis.minor_tick_len_pt *= scale.max(0.5);
        }
        // The names on the diagonal are sized for the template's page, the fit labels for the page asked for.
        let name_page_w = g.page.width_pt;
        g.page.width_pt = options.page_width_pt.unwrap_or(g.page.width_pt);
        g.page.height_pt = options.page_height_pt.unwrap_or(g.page.height_pt);
        let (page_w, page_h) = (g.page.width_pt, g.page.height_pt);
        // The ellipses reach beyond the points, so a variable's range takes in their reach in both its roles.
        let off_cells: Vec<(usize, usize)> = cells.iter().copied().filter(|(r, c)| r != c).collect();
        let mut reach: Vec<Vec<f64>> = vec![Vec::new(); n];
        if let Some(percent) = options.ellipse {
            // The ellipses leave out masked cells, the rows the worksheet filter hides and those outside the Y
            // column's data range, so the reach is worked out from the same numbers.
            let as_x: Vec<Vec<f64>> = columns.iter().map(|&c| self.ellipse_x(c)).collect();
            let as_y: Vec<Vec<f64>> = columns.iter().map(|&c| self.ellipse_y(c)).collect();
            for &(r, c) in &off_cells {
                if let Some([x0, x1, y0, y1]) = ellipse_reach(&as_x[c], &as_y[r], percent) {
                    reach[c].extend([x0, x1]);
                    reach[r].extend([y0, y1]);
                }
            }
        }
        let ranges: Vec<Option<(f64, f64, f64)>> = variables
            .iter()
            .zip(&reach)
            .map(|((_, v), extra)| variable_range_with(v, extra, base.x_axis.rescale_margin_pct))
            .collect();
        // The outer cells carry the tick labels: the bottom row (X) and the left column (Y) of a square or lower
        // matrix; the top row and the right column of an upper one, whose axes move to the opposite sides.
        let upper = options.display == MatrixDisplay::Upper;
        if upper {
            base.x_axis.side = AxisSide::Opposite;
            base.y_axis.side = AxisSide::Opposite;
        }
        let labels_x = |r: usize| if upper { r == 0 } else { r == n - 1 };
        let labels_y = |c: usize| if upper { c == n - 1 } else { c == 0 };
        let square = options.display == MatrixDisplay::Square;
        g.layers = cells
            .iter()
            .map(|&(r, c)| {
                let mut l = base.clone();
                l.frame = frames[r * n + c];
                l.x_axis.show_tick_labels = labels_x(r);
                l.y_axis.show_tick_labels = labels_y(c) && !(r == c && options.diagonal == MatrixDiagonal::Histogram);
                if square {
                    // Origin's Show Tick and Label "All" (measured): every outer side of the grid carries tick
                    // labels, the top row and right column on those sides, except in the diagonal cells; the
                    // bottom row and the left column carry the variables' names as axis titles, the diagonal
                    // cells too.
                    let off = r != c;
                    l.x_axis.show_tick_labels = off && (r == 0 || r == n - 1);
                    l.x_axis.side = if r == 0 { AxisSide::Opposite } else { AxisSide::Normal };
                    l.y_axis.show_tick_labels = off && (c == 0 || c == n - 1);
                    l.y_axis.side = if c == n - 1 { AxisSide::Opposite } else { AxisSide::Normal };
                    l.x_axis.title = Some(variables[c].0.clone());
                    l.x_axis.show_title = r == n - 1;
                    l.y_axis.title = Some(variables[r].0.clone());
                    l.y_axis.show_title = c == 0;
                }
                // Every cell of a grid column has its variable's limits and step on X, every cell of a grid row its
                // variable's on Y, so the cells line up; a diagonal histogram counts from 0 on an automatic Y.
                let histogram = r == c && options.diagonal == MatrixDiagonal::Histogram;
                if let Some((lo, hi, step)) = ranges[c] {
                    (l.x_axis.min, l.x_axis.max, l.x_axis.major_step) = (Some(lo), Some(hi), Some(step));
                }
                if histogram {
                    l.y_axis.min = Some(0.0);
                } else if let Some((lo, hi, step)) = ranges[r] {
                    (l.y_axis.min, l.y_axis.max, l.y_axis.major_step) = (Some(lo), Some(hi), Some(step));
                }
                if r == c && options.names {
                    l.labels.push(name_label(&l, &variables[r].0, name_page_w, options.diagonal));
                }
                l
            })
            .collect();

        let graph = WindowId(self.fresh_id());
        g.id = graph;
        g.name = self.unique_name("Graph");
        self.windows.push(Window::Graph(g));
        for (k, &(r, c)) in cells.iter().enumerate() {
            if r == c {
                if options.diagonal == MatrixDiagonal::Histogram {
                    self.add_plot_xy(graph, k, None, columns[r], None)?;
                    let plot = self.graph_mut(graph).and_then(|g| g.layers[k].plots.last_mut()).expect("just added");
                    plot.kind = PlotKind::Histogram;
                    plot.hist = HistogramStyle::default();
                }
            } else {
                self.add_plot_xy(graph, k, Some(columns[c]), columns[r], None)?;
                if options.linear_fit {
                    let line = Trendline {
                        show_equation: false,
                        show_r2: false,
                        show_r: options.pearson_r,
                        show_adj_r2: options.adj_r2,
                        color: Some(crate::Color::rgb(255, 0, 0)),
                        ..Trendline::new(TrendKind::Linear)
                    };
                    let layer = self.graph_mut(graph).map(|g| &mut g.layers[k]).expect("just added");
                    if let Some(plot) = layer.plots.last_mut() {
                        plot.decor.trendlines.push(line);
                    }
                }
                if let Some(percent) = options.ellipse {
                    let outline = EllipseLine {
                        level: percent / 100.0,
                        color: crate::Color::rgb(0, 0, 0),
                        width_pt: 1.0,
                        dash: Dash::Solid,
                    };
                    let layer = self.graph_mut(graph).map(|g| &mut g.layers[k]).expect("just added");
                    if let Some(plot) = layer.plots.last_mut() {
                        plot.decor.ellipse = Some(outline);
                    }
                }
            }
        }
        if let Some(g) = self.graph_mut(graph) {
            for layer in &mut g.layers {
                layer.apply_palette();
                // The points keep the template's colour (blue, measured); only the histograms take the palette's.
                let color = layer.default_symbol.color;
                for plot in layer.plots.iter_mut().filter(|p| p.kind != PlotKind::Histogram) {
                    plot.auto_color = false;
                    plot.symbol.color = color;
                    plot.line.color = color;
                }
            }
            if let Some(name) = long_name {
                g.long_name = name;
            }
        }
        if options.linear_fit {
            // A frame is a fraction of the page; the labels work in points.
            let cells = frames_in_points(self.graph(graph).map_or(&[], |g| &g.layers), page_w, page_h);
            self.fit_scatter_matrix_labels(graph, &cells);
        }
        Ok(graph)
    }

    /// Sizes the labels of the fit lines of the scatter matrix `graph` for cells of `cells` points (the width and
    /// height of each layer's frame), and makes room for them above the data. The graph is one just made by
    /// [`Self::plot_scatter_matrix`]: the upper Y limits and Y steps are set anew from the data. A renderer that draws the frames
    /// smaller than they are stored, to keep the tick labels on the page, calls it again with the drawn sizes.
    pub fn fit_scatter_matrix_labels(&mut self, graph: WindowId, cells: &[(f64, f64)]) {
        let Some(g) = self.graph(graph) else { return };
        // The label font of each fitted cell; the top edge, the upper Y limit of the data and the room of its row.
        let mut fonts: Vec<(usize, f64)> = Vec::new();
        let mut rows: Vec<(f64, f64, f64)> = Vec::new();
        for (k, (l, &cell)) in g.layers.iter().zip(cells).enumerate() {
            let Some((plot, line)) = l.plots.iter().find_map(|p| Some((p, p.decor.trendlines.first()?))) else {
                continue;
            };
            let lines = usize::from(line.show_r) + usize::from(line.show_adj_r2);
            let size = fit_label_size(cell, l.x_axis.tick_font.size_pt, lines);
            fonts.push((k, size));
            let values = self.column(plot.y).and_then(|c| c.numeric());
            let extra = self.ellipse_reach_of(g, plot.y);
            let range = values.and_then(|v| variable_range_with(v, &extra, l.y_axis.rescale_margin_pct));
            if let (Some((_, hi, _)), true) = (range, lines > 0) {
                let share = fit_label_share(cell.1, size, lines, plot.symbol.size_pt);
                match rows.iter_mut().find(|r| r.0 == l.frame.top) {
                    Some(row) => row.2 = row.2.max(share),
                    None => rows.push((l.frame.top, hi, share)),
                }
            }
        }
        let Some(g) = self.graph_mut(graph) else { return };
        for (k, size) in fonts {
            // The label is written in the layer's legend font (the legend is hidden).
            g.layers[k].legend.font.size_pt = size;
        }
        for l in &mut g.layers {
            // The label's lines sit above the data: the row's Y range gets the room they take at its top (every
            // cell of the row shares the range, so they stay level; a histogram has an automatic maximum).
            if let Some(&(_, hi, share)) = rows.iter().find(|r| r.0 == l.frame.top)
                && let (Some(lo), Some(_)) = (l.y_axis.min, l.y_axis.max)
            {
                let range = (hi - lo) / (1.0 - share);
                l.y_axis.max = Some(lo + range);
                // The tick step stays a quarter of the range, or the tick labels would crowd.
                l.y_axis.major_step = Some(two_digit_step(range / STEPS));
            }
        }
    }
}

impl Project {
    /// The numbers of a column that the ellipse of a cell reads from it as X: masked cells and the rows that the
    /// worksheet filter hides are missing, at their places. The column's data range does not count: a plot takes its
    /// rows from its Y column ([`Self::ellipse_y`]). Empty for a column without numbers.
    fn ellipse_x(&self, id: ColumnId) -> Vec<f64> {
        let Some((_, sheet, column)) = self.locate(id) else { return Vec::new() };
        sheet.values_of(column).map_or(Vec::new(), std::borrow::Cow::into_owned)
    }

    /// As [`Self::ellipse_x`] for a column on Y: the rows outside its data range (Set As Begin / Set As End) are
    /// missing too.
    fn ellipse_y(&self, id: ColumnId) -> Vec<f64> {
        let Some((_, sheet, column)) = self.locate(id) else { return Vec::new() };
        sheet.values_in_range(column).map_or(Vec::new(), std::borrow::Cow::into_owned)
    }

    /// The reach of the ellipses of `graph`'s cells on column `id`, in either role: the values
    /// [`variable_range_with`] takes in with the column's own.
    fn ellipse_reach_of(&self, graph: &crate::graph::Graph, id: ColumnId) -> Vec<f64> {
        let mut reach = Vec::new();
        for plot in graph.layers.iter().flat_map(|l| &l.plots) {
            let (Some(line), Some(x)) = (plot.decor.ellipse, plot.x) else { continue };
            let y = plot.y;
            if x != id && y != id {
                continue;
            }
            let (xs, ys) = (self.ellipse_x(x), self.ellipse_y(y));
            if let Some([x0, x1, y0, y1]) = ellipse_reach(&xs, &ys, line.level * 100.0) {
                if x == id {
                    reach.extend([x0, x1]);
                }
                if y == id {
                    reach.extend([y0, y1]);
                }
            }
        }
        reach
    }
}

/// The width and height of every layer's frame on a page of `page_w` by `page_h` points.
fn frames_in_points(layers: &[crate::graph::Layer], page_w: f64, page_h: f64) -> Vec<(f64, f64)> {
    layers.iter().map(|l| (l.frame.width * page_w, l.frame.height * page_h)).collect()
}

/// The number of steps a variable's range is cut into for its tick step (Origin 2016, measured by T313).
pub const STEPS: f64 = 4.0;

/// The limits and major step of a variable's axes: the automatic linear range of its finite values (the limits a
/// scatter of them gets; Origin's own limits follow a rule not found, see graphing 35), and Origin's step: a
/// quarter of the range rounded to two significant digits (5.25 gives 1.3, 21 gives 5.3, 1.61 gives 0.4), the ticks
/// at its multiples. `None` when the variable has no finite value; a constant variable gets one unit either side.
pub fn variable_range(values: &[f64], margin_pct: f64) -> Option<(f64, f64, f64)> {
    variable_range_with(values, &[], margin_pct)
}

/// [`variable_range`] of `values` taken together with `extra` (the reach of the ellipses of the variable): the range
/// takes in every finite number of both.
pub fn variable_range_with(values: &[f64], extra: &[f64], margin_pct: f64) -> Option<(f64, f64, f64)> {
    let finite = values.iter().chain(extra).copied().filter(|v| v.is_finite());
    let (lo, hi) = finite.fold(None, |acc: Option<(f64, f64)>, v| match acc {
        None => Some((v, v)),
        Some((lo, hi)) => Some((lo.min(v), hi.max(v))),
    })?;
    let (from, to, _) = if hi > lo { linear_range(lo, hi, margin_pct) } else { (lo - 1.0, hi + 1.0, 0.5) };
    Some((from, to, two_digit_step((to - from) / STEPS)))
}

/// The reach of the prediction ellipse of a cell whose X is `x` and whose Y is `y`, at `percent`: the lowest and
/// highest X, then the lowest and highest Y of its outline. `None` where the ellipse has none (see
/// [`argos_calc::ellipse::prediction_ellipse`]).
pub fn ellipse_reach(x: &[f64], y: &[f64], percent: f64) -> Option<[f64; 4]> {
    let e = argos_calc::ellipse::prediction_ellipse(x, y, percent / 100.0)?;
    Some([e.mean_x - e.half_x, e.mean_x + e.half_x, e.mean_y - e.half_y, e.mean_y + e.half_y])
}

/// `v` rounded to two significant digits.
fn two_digit_step(v: f64) -> f64 {
    let p = 10f64.powf(v.log10().floor() - 1.0);
    (v / p).round() * p
}

/// The variable's name in its diagonal cell: centred (in the middle, or near the top above a histogram), in a
/// size that fits the cell. Text labels are anchored at their start, so the centring uses an average glyph width of
/// 0.55 em.
fn name_label(layer: &crate::graph::Layer, name: &str, page_w: f64, diagonal: MatrixDiagonal) -> TextLabel {
    const EM: f64 = 0.55;
    let mut font = layer.new_label_font();
    let cell_w = (layer.frame.width * page_w).max(1.0);
    let chars = name.chars().count().max(1) as f64;
    // A quarter larger than the tick labels, smaller when needed to fit 80 % of the cell's width.
    font.size_pt = (1.25 * layer.x_axis.tick_font.size_pt).min(0.8 * cell_w / (chars * EM));
    let width = chars * EM * font.size_pt / cell_w;
    let y = if diagonal == MatrixDiagonal::Histogram { 0.1 } else { 0.5 };
    TextLabel::new(name, ((1.0 - width) / 2.0).max(0.0), y, font)
}

/// The template's one layer: Origin's scatter-matrix symbol (a blue square of size 9, measured) in a box with
/// inward ticks, no titles and no legend, on the usual landscape page (Origin's, measured).
pub(crate) fn template_layer(g: &mut crate::graph::Graph) {
    let layer = &mut g.layers[0];
    let (left, right, top, bottom) = MARGINS;
    layer.frame = Frame {
        left: left / 100.0,
        top: top / 100.0,
        width: (100.0 - left - right) / 100.0,
        height: (100.0 - top - bottom) / 100.0,
    };
    layer.legend.visible = false;
    layer.default_symbol.size_pt = 9.0;
    layer.default_symbol.color = crate::Color::rgb(0, 0, 255);
    for axis in [&mut layer.x_axis, &mut layer.y_axis] {
        axis.side = AxisSide::Normal;
        axis.show_title = false;
        axis.show_opposite = true;
        axis.opposite_ticks = false;
        axis.major_tick = TickDirection::In;
        axis.minor_tick = TickDirection::In;
        axis.minor_ticks = 0;
    }
}

#[cfg(test)]
mod tests;
