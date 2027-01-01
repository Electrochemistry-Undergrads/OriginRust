//! Making a graph from a request, and styling it.
//!
//! The text of the errors names the command-line options (`--y2`, `--x-min`, ...): the options of
//! the command line and the fields of [`PlotSpec`] and [`Style`] have the same names.

use crate::pick::*;
use anyhow::{Result, anyhow, bail};
use argos_core::graph::{
    Graph, LineStyle, PieStyle, PlotKind, Stack, TextLabel, TickDirection, TickLabelSource, TrendKind, Trendline,
};
use argos_core::panels::{MAX_PANELS, PanelLayout, PanelOrder};
use argos_core::straight_line::{StraightLine, StraightLineLabel};
use argos_core::template::{STACK_AUTO_DEFAULT, Template};
use argos_core::{Color, ColumnId, Project, WindowId};
use serde::{Deserialize, Serialize};

mod color_scale;

/// Whether the axis colors follow the plots.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AxisColors {
    Plot,
    Fixed,
}

/// The order of the panels of a multi-panel graph.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PanelOrderSetting {
    BottomUp,
    TopDown,
}

/// Which axes of a multi-panel graph are linked.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PanelLinkSetting {
    X,
    Y,
    Xy,
    None,
}

/// Axis, size, color, label and drawing settings applied to a graph.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Style {
    pub x_title: Option<String>,
    pub y_title: Option<String>,
    pub x_min: Option<f64>,
    pub x_max: Option<f64>,
    pub y_min: Option<f64>,
    pub y_max: Option<f64>,
    pub x_step: Option<f64>,
    pub y_step: Option<f64>,
    pub y2_title: Option<String>,
    pub y2_min: Option<f64>,
    pub y2_max: Option<f64>,
    pub y2_step: Option<f64>,
    pub axis_colors: Option<AxisColors>,
    /// Page width in inches.
    pub width: Option<f64>,
    /// Page height in inches.
    pub height: Option<f64>,
    /// Line width in points.
    pub line_width: Option<f64>,
    /// Connect the points of line and line+symbol plots in increasing X order (the worksheet is
    /// not sorted).
    pub sort_x: bool,
    /// Trendlines for every curve: linear, poly:N, power, log, exp or ma:N (replaces the curve's own).
    pub trendline: Vec<String>,
    /// Leave the equation and R-squared label off the trendlines.
    pub no_trendline_label: bool,
    pub colors: Vec<String>,
    /// One of Origin's named colour lists (`Q03 Rainbow7`, `Q03`, `Default`; graphing 1.5) for the
    /// automatic colours of the plots, applied before `colors`.
    pub color_list: Option<String>,
    pub labels: Vec<String>,
    pub no_legend: bool,
    /// none, auto, auto:GAP or step:STEP.
    pub stack: Option<String>,
    pub offsets: Vec<f64>,
    pub waterfall: Vec<f64>,
    pub no_y_tick_labels: bool,
    pub no_y_ticks: bool,
    /// auto, numbers or a column name.
    pub x_labels: Option<String>,
    pub x_label_angle: Option<f64>,
    pub bar_gap: Option<f64>,
    pub bar_overlap: Option<f64>,
    /// Hexbin plots: the number of bins along X (and, for Derive X from Y, along Y).
    pub hex_bins: Option<usize>,
    /// Histograms: what a bar's height stands for, count, relative or density.
    pub hist_height: Option<String>,
    /// Histograms: the number of bins, or their size.
    pub hist_bins: Option<u32>,
    pub hist_bin_size: Option<f64>,
    pub hist_begin: Option<f64>,
    pub hist_end: Option<f64>,
    /// Histograms: the scale the bins are equal on, linear, log10, log2 or ln.
    pub hist_scale: Option<String>,
    /// Histograms: the distribution curve over the bars, or none.
    pub hist_curve: Option<String>,
    /// The curve's parameters in place of the estimates.
    pub hist_params: Vec<f64>,
    /// Kernel Smooth: scott, silverman, sd:K or a number; and the extension in percent of it.
    pub hist_bandwidth: Option<String>,
    pub hist_extend: Option<f64>,
    /// Fill the area under the curve.
    pub hist_fill: bool,
    /// Write the curve's parameters in the layer.
    pub hist_table: bool,
    /// Draw the curve without the bars.
    pub hist_hide_bins: bool,
    /// Violins (Distribution tab, graphing spec 14.22): the bandwidth rule, the extension in percent, the scale,
    /// the amplitude in percent, the split column and whether the halves are scaled between themselves.
    pub violin_bandwidth: Option<String>,
    pub violin_extend: Option<f64>,
    pub violin_scale: Option<String>,
    pub violin_scale_max: Option<f64>,
    pub violin_split: Option<String>,
    pub violin_scale_within: Option<bool>,
    /// 2D kernel density: the bandwidth method, bivariate (default) or thumb.
    pub kde_method: Option<String>,
    /// 2D kernel density: exact (default) or binned.
    pub kde_density: Option<String>,
    /// 2D kernel density: the grid points along each axis.
    pub kde_grid: Option<u32>,
    /// 2D kernel density: the number of lowest-density points drawn (default 0), or all.
    pub kde_points: Option<String>,
    /// 2D kernel density: rank the points by the density read from the grid.
    pub kde_interpolate: Option<bool>,
    /// 2D kernel density: contour (default) or image.
    pub kde_type: Option<String>,
    /// 2D kernel density: the grid range.
    pub kde_x_min: Option<f64>,
    pub kde_x_max: Option<f64>,
    pub kde_y_min: Option<f64>,
    pub kde_y_max: Option<f64>,
    /// 2D kernel density: also put the density into a new matrix book.
    pub kde_matrix: bool,
    /// Wind Rose - Raw Data: the number of direction sectors (default 16).
    pub wind_sectors: Option<usize>,
    /// Wind roses: 4, 8 or 16 compass names (default 16).
    pub wind_labels: Option<u8>,
    /// Wind roses: sector (default) or paddle.
    pub wind_spoke: Option<String>,
    /// Wind roses: the minimum speed (default 0).
    pub wind_min: Option<f64>,
    /// Wind roses: the maximum speed, where the open band starts.
    pub wind_max: Option<f64>,
    /// Wind roses: the width of the speed bands.
    pub wind_increment: Option<f64>,
    /// Wind roses: the upper ends of the speed bands, such as "2 5 10".
    pub wind_ends: Option<String>,
    /// Wind roses: the calm circle in the middle.
    pub wind_calm_circle: Option<bool>,
    /// Wind roses: the directions are where the wind blows to.
    pub wind_to: Option<bool>,
    /// Wind roses: percent of the records instead of counts.
    pub wind_percent: Option<bool>,
    /// Wind roses: list each speed band's total in the WindRose sheet.
    pub wind_subtotal: Option<bool>,
    /// Treemaps: the layout (squarified, squarified-plus, split, pivot-size, pivot-middle, pivot-split-size).
    pub treemap_layout: Option<String>,
    /// Treemaps: the order of the rectangles (categorical, alphabetical, size, or column:NAME).
    pub treemap_order: Option<String>,
    /// Treemaps: the levels shown (default: all).
    pub treemap_depth: Option<usize>,
    /// Treemaps: the gap between rectangles in pt (default 1.5).
    pub treemap_gap: Option<f64>,
    /// Grouped columns: the error bars, none (default), sd or se.
    pub group_error: Option<String>,
    /// Box charts: none, box, i, diamond or notched.
    pub box_style: Option<String>,
    /// Box charts: what the box reaches over, such as 25-75 (default), sd:2 or perc:20.
    pub box_range: Option<String>,
    /// Box charts: what the whiskers reach over, such as outlier:1.5 (default), 5-95 or ci:95.
    pub whisker_range: Option<String>,
    /// Box charts: the width in percent, or size, by the number of values.
    pub box_width: Option<String>,
    /// Box charts: bars in place of the boxes, their height mean, n, median, ...
    pub box_bar: Option<String>,
    /// Box charts with bars: the error bar, such as sd (default) or +se.
    pub box_error: Option<String>,
    /// Box charts: the percentiles with a symbol, such as max,99,1,min.
    pub box_percentiles: Option<String>,
    /// Box charts: none, all (default) or extreme.
    pub box_outliers: Option<String>,
    /// Box charts: lines from box to box at the mean, the median or percentiles.
    pub box_connect: Option<String>,
    /// Interval plots: the error bar, ci (default), sd or se.
    pub interval_error: Option<String>,
    /// Interval plots: the confidence level in percent for ci, above 0 and below 100 (default 95).
    pub interval_level: Option<f64>,
    /// Scatter matrices: the cells shown, square (default), upper or lower.
    pub matrix_display: Option<String>,
    /// Scatter matrices: what the diagonal cells show, none (default) or histogram.
    pub matrix_diagonal: Option<String>,
    /// Scatter matrices: the gap between cells in percent of the page, 0 to 10 (default 0).
    pub matrix_gap: Option<f64>,
    /// Scatter matrices: false leaves the column names out of the diagonal cells (default true).
    pub matrix_names: Option<bool>,
    /// Scatter matrices: true draws a least-squares line in every off-diagonal cell (T313).
    pub matrix_fit: Option<bool>,
    /// Scatter matrices: true writes Pearson's r of those lines (needs matrix_fit).
    pub matrix_r: Option<bool>,
    /// Scatter matrices: true writes the adjusted R-square of those lines (needs matrix_fit).
    pub matrix_adj_r2: Option<bool>,
    /// Scatter matrices: the prediction ellipse of every cell at this confidence level in percent, above 0 and below 100.
    pub matrix_ellipse: Option<f64>,
    /// Sunburst plots: the start angle in degrees counter-clockwise from 3 o'clock (default 90).
    pub sunburst_start: Option<f64>,
    /// Sunburst plots: the hole as a percentage of the radius, 0 to 90 (default 30).
    pub sunburst_hole: Option<f64>,
    /// Sunburst plots: the gap between rings in pt, 0 to 20 (default 0).
    pub sunburst_gap: Option<f64>,
    /// Sunburst plots: names, values, both or none.
    pub sunburst_labels: Option<String>,
    /// Sunburst plots: worksheet or size.
    pub sunburst_order: Option<String>,
    /// Pie plots: where the first slice starts, in degrees clockwise from 3 o'clock on the page (T837; 270 = 12 o'clock).
    pub pie_start: Option<f64>,
    /// Pie plots: the slices run counter-clockwise.
    pub pie_ccw: bool,
    /// Pie plots: the view angle in degrees, 10 to 90 (90 = flat).
    pub pie_view: Option<f64>,
    /// Pie plots: the thickness of the side band in % of the radius, 0 to 100.
    pub pie_thickness: Option<f64>,
    /// Pie plots: the exploded slices, as 1-based worksheet rows.
    pub pie_explode: Vec<usize>,
    /// Pie plots: how far an exploded slice moves, in % of the radius, 0 to 100 (default 25).
    pub pie_displacement: Option<f64>,
    /// Pie plots: what each slice label shows, a list of value, percent and category, or none.
    pub pie_labels: Option<String>,
    /// Text labels, each "TEXT@X,Y".
    pub label: Vec<String>,
    /// Shapes, each "KIND@X1,Y1,X2,Y2".
    pub draw: Vec<String>,
    /// Slope annotations on the first plot of the first layer, each "ROW_A,ROW_B" (worksheet rows from 1).
    pub slope: Vec<String>,
    /// Vertical straight lines on the first layer, each "VALUE" or "VALUE,LOCATION".
    pub vline: Vec<String>,
    /// Horizontal straight lines on the first layer, each "VALUE" or "VALUE,LOCATION".
    pub hline: Vec<String>,
}

/// A graph with several panels.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PanelsSpec {
    /// `stack` or ROWSxCOLUMNS such as `2x2`.
    pub shape: String,
    pub panel_y: Vec<String>,
    pub per_panel: Vec<usize>,
    pub gap: Vec<f64>,
    pub margins: Vec<f64>,
    pub order: Option<PanelOrderSetting>,
    pub link: Option<PanelLinkSetting>,
}

/// What to plot and how it looks.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlotSpec {
    /// A template name; the file's suggested one when absent.
    pub template: Option<String>,
    /// Ensure a colour scale on each eligible layer, keeping existing scales.
    pub color_scale: bool,
    pub y: Vec<String>,
    pub y2: Vec<String>,
    pub book: Option<String>,
    pub sheet: Option<String>,
    /// Style an existing graph instead of making one.
    pub graph: Option<String>,
    pub panels: Option<PanelsSpec>,
    /// The project holds one workbook per input file, drawn together in one graph.
    pub overlay: bool,
    /// With `overlay`: draw only these workbooks (by name). Empty: every workbook of the project.
    pub overlay_books: Vec<String>,
    /// Parallel plots: a parallel index's group column (default: the first text column of the sheet) or a parallel
    /// plot's numeric colour column (default: the last Y column); `none` colours every line in the plot colour.
    /// A Piper diagram's text column of sample names (T389).
    pub group: Option<String>,
    /// A cause-and-effect diagram's effect text (T375; default "Effect").
    pub effect: Option<String>,
    /// A chord diagram from a flow matrix (T506): `group` the source names, `y` the target columns.
    pub matrix: bool,
    /// An UpSet plot's order and number of intersections (T507).
    pub upset_sort: argos_core::graph::UpSetSort,
    pub upset_limit: usize,
    /// A network plot's directed arrows (T510); a chord diagram's arrow tips (T600).
    pub directed: bool,
    /// An UpSet plot coloured by degree (T511) or by set (T512).
    pub upset_by_degree: bool,
    pub upset_by_set: bool,
    /// An UpSet plot without the count axes of its bars (T403).
    pub upset_no_axes: bool,
    /// An UpSet plot's input (T403): `Some(true)` the set columns list their members, `Some(false)` they hold flags;
    /// `None` reads the columns (see `are_set_lists`).
    pub upset_input: Option<bool>,
    /// A chord diagram without ticks and values round the ring (T598).
    pub chord_no_ticks: bool,
    /// A chord diagram's names along the radius (T599).
    pub chord_radial_names: bool,
    /// A Sankey or alluvial diagram's node totals after the names (T379).
    pub flow_values: bool,
    pub style: Style,
    /// The folder of the user graph templates (T56) that a template name not among the built-in ones
    /// is looked up in. `None` (MCP, and requests that do not ask) uses no user template; the command
    /// line fills it from `--templates-dir`, `$ARGOS_TEMPLATES_DIR` or the settings folder.
    #[serde(skip)]
    pub templates_dir: Option<std::path::PathBuf>,
}

/// The variable that names the folder of the user graph templates for the command line.
pub const TEMPLATES_DIR_ENV: &str = "ARGOS_TEMPLATES_DIR";

/// The folder of the user graph templates: the flag, else `$ARGOS_TEMPLATES_DIR`, else `templates` in
/// the settings folder; `None` when there is no settings folder.
pub fn templates_dir(flag: Option<&std::path::Path>) -> Option<std::path::PathBuf> {
    if let Some(dir) = flag {
        return Some(dir.to_path_buf());
    }
    if let Some(dir) = std::env::var_os(TEMPLATES_DIR_ENV).filter(|v| !v.is_empty()) {
        return Some(std::path::PathBuf::from(dir));
    }
    argos_io::user_templates::default_dir()
}

/// The saved user template a `-t` name stands for: only a name that is not a built-in template, and
/// only with a template folder.
fn user_template_for(a: &PlotSpec) -> Result<Option<argos_core::UserTemplate>> {
    let (Some(name), Some(dir)) = (a.template.as_deref(), a.templates_dir.as_deref()) else { return Ok(None) };
    if Template::from_name(name).is_some() || !argos_io::user_templates::exists(dir, name) {
        return Ok(None);
    }
    Ok(Some(argos_io::user_templates::load(dir, name)?))
}

impl PlotSpec {
    /// Refuses the combinations that the command line refuses with its option conflicts.
    pub fn validate(&self) -> Result<()> {
        if self.graph.is_some() && !self.y2.is_empty() {
            bail!("--graph cannot be combined with --y2");
        }
        if let Some(p) = &self.panels {
            if self.graph.is_some() || !self.y2.is_empty() {
                bail!("--panels cannot be combined with --graph or --y2");
            }
            if !p.panel_y.is_empty() && (!self.y.is_empty() || !p.per_panel.is_empty()) {
                bail!("--panel-y cannot be combined with --y or --per-panel");
            }
        }
        if !self.y2.is_empty() && self.template.as_deref().and_then(Template::from_name) == Some(Template::Lollipop) {
            bail!("a lollipop plot cannot have a right Y axis; leave out --y2 or choose another template");
        }
        if !self.y2.is_empty()
            && self
                .template
                .as_deref()
                .and_then(Template::from_name)
                .is_some_and(|t| t.is_violin() || t.is_split_violin())
        {
            bail!("a violin plot cannot have a right Y axis; leave out --y2 or choose another template");
        }
        if self.template.as_deref().and_then(Template::from_name) == Some(Template::LineSeries) {
            if !self.y2.is_empty() {
                bail!("a Line Series cannot have a right Y axis; leave out --y2 or choose another template");
            }
            // Grouping packs each group's rows to the top, which would join cells of different rows into one line.
            if self.group.is_some() {
                bail!("a Line Series cannot be split by a group column; leave out --group or choose another template");
            }
            if self.panels.is_some() || self.graph.is_some() || self.overlay {
                bail!(
                    "a Line Series cannot be made in panels, as an overlay or by styling a graph; leave those options out"
                );
            }
        }
        if !self.y2.is_empty() && self.template.as_deref().and_then(Template::from_name) == Some(Template::Piper) {
            bail!("a Piper diagram cannot have a right Y axis; leave out --y2 and name all six columns with -y");
        }
        if !self.y2.is_empty() && self.template.as_deref().and_then(Template::from_name) == Some(Template::Ridgeline) {
            bail!("a ridgeline chart cannot have a right Y axis; leave out --y2 or choose another template");
        }
        if self.template.as_deref().and_then(Template::from_name) == Some(Template::Hexbin) {
            if !self.y2.is_empty() {
                bail!("a hexbin plot cannot have a right Y axis; leave out --y2 or choose another template");
            }
            if self.panels.is_some() {
                bail!("a hexbin plot cannot be made in panels; leave out --panels or choose another template");
            }
        }
        crate::plot_kde2d::validate(self)?;
        crate::plot_windrose::validate(self)?;
        crate::plot_box::validate(self)?;
        if self.template.as_deref().and_then(Template::from_name).is_some_and(|t| t.is_parallel()) {
            if !self.y2.is_empty() {
                bail!("a parallel plot cannot have a right Y axis; leave out --y2 or choose another template");
            }
            if self.panels.is_some() {
                bail!("a parallel plot cannot be made in panels; leave out --panels or choose another template");
            }
        }
        let st = &self.style;
        let treemap_option = st.treemap_layout.is_some()
            || st.treemap_order.is_some()
            || st.treemap_depth.is_some()
            || st.treemap_gap.is_some();
        let is_treemap = self.template.as_deref().and_then(Template::from_name) == Some(Template::Treemap);
        if is_treemap {
            if !self.y2.is_empty() {
                bail!("a treemap cannot have a right Y axis; leave out --y2 or choose another template");
            }
            if self.panels.is_some() || self.graph.is_some() || self.overlay {
                bail!(
                    "a treemap cannot be made in panels, as an overlay or by styling a graph; leave those options out"
                );
            }
        } else if treemap_option {
            bail!("--treemap-layout, --treemap-order, --treemap-depth and --treemap-gap need -t treemap");
        }
        let is_grouped = matches!(
            self.template.as_deref().and_then(Template::from_name),
            Some(Template::GroupedColumns | Template::GroupedBox)
        );
        if is_grouped {
            if !self.y2.is_empty() {
                bail!(
                    "a grouped plot of indexed data cannot have a right Y axis; leave out --y2 or choose another template"
                );
            }
            if self.panels.is_some() || self.graph.is_some() || self.overlay {
                bail!(
                    "a grouped plot of indexed data cannot be made in panels, as an overlay or by styling a graph; leave those options out"
                );
            }
            if self.group.is_none() {
                bail!("-t grouped-columns and -t grouped-box need --group with one or two group columns");
            }
        }
        if st.group_error.is_some()
            && self.template.as_deref().and_then(Template::from_name) != Some(Template::GroupedColumns)
        {
            bail!("--group-error needs -t grouped-columns");
        }
        let special = self.template.as_deref().and_then(Template::from_name);
        if matches!(special, Some(Template::IntervalPlot | Template::Pareto)) {
            if !self.y2.is_empty() {
                bail!("an interval plot or Pareto chart cannot have a --y2 axis; leave it out");
            }
            if self.panels.is_some() || self.graph.is_some() || self.overlay {
                bail!(
                    "an interval plot or Pareto chart cannot be made in panels, as an overlay or by styling a graph; leave those options out"
                );
            }
        }
        if (st.interval_error.is_some() || st.interval_level.is_some()) && special != Some(Template::IntervalPlot) {
            bail!("--interval-error and --interval-level need -t interval-plot");
        }
        let matrix_option = st.matrix_display.is_some()
            || st.matrix_diagonal.is_some()
            || st.matrix_gap.is_some()
            || st.matrix_names.is_some()
            || st.matrix_fit.is_some()
            || st.matrix_r.is_some()
            || st.matrix_adj_r2.is_some()
            || st.matrix_ellipse.is_some();
        if special == Some(Template::ScatterMatrix) {
            if !self.y2.is_empty() {
                bail!("a scatter matrix cannot have a --y2 axis; leave it out");
            }
            if self.panels.is_some() || self.graph.is_some() || self.overlay {
                bail!(
                    "a scatter matrix cannot be made in panels, as an overlay or by styling a graph; leave those options out"
                );
            }
        } else if matrix_option {
            bail!(
                "--matrix-display, --matrix-diagonal, --matrix-gap, --matrix-no-names, --matrix-fit, --matrix-r and --matrix-adj-r2 need -t scatter-matrix (--matrix-ellipse too)"
            );
        }
        let sunburst_option = st.sunburst_start.is_some()
            || st.sunburst_hole.is_some()
            || st.sunburst_gap.is_some()
            || st.sunburst_labels.is_some()
            || st.sunburst_order.is_some();
        if self.template.as_deref().and_then(Template::from_name) == Some(Template::Sunburst) {
            if !self.y2.is_empty() {
                bail!("a sunburst plot cannot have a right Y axis; leave out --y2 or choose another template");
            }
            if self.panels.is_some() || self.graph.is_some() || self.overlay {
                bail!(
                    "a sunburst plot cannot be made in panels, as an overlay or by styling a graph; leave those options out"
                );
            }
        } else if sunburst_option {
            bail!(
                "--sunburst-start, --sunburst-hole, --sunburst-gap, --sunburst-labels and --sunburst-order need -t sunburst"
            );
        }
        let pie_option = st.pie_start.is_some()
            || st.pie_ccw
            || st.pie_view.is_some()
            || st.pie_thickness.is_some()
            || !st.pie_explode.is_empty()
            || st.pie_displacement.is_some()
            || st.pie_labels.is_some();
        let is_pie = matches!(
            self.template.as_deref().and_then(Template::from_name),
            Some(Template::Pie | Template::Pie3D | Template::PieBw)
        );
        if pie_option && !is_pie {
            bail!(
                "--pie-start, --pie-ccw, --pie-view, --pie-thickness, --pie-explode, --pie-displacement and --pie-labels need -t pie, pie-3d or pie-bw"
            );
        }
        if pie_option && (self.panels.is_some() || self.graph.is_some() || self.overlay) {
            bail!(
                "the --pie-* options cannot be used with --panels, an overlay or --graph; leave them out or make the pie as a new graph"
            );
        }
        if self.group.is_some() && (self.graph.is_some() || self.panels.is_some()) {
            bail!("--group cannot be combined with --graph or --panels");
        }
        if !self.y2.is_empty()
            && matches!(
                self.template.as_deref().and_then(Template::from_name),
                Some(Template::Waterfall | Template::WaterfallY | Template::WaterfallZ)
            )
        {
            bail!("a waterfall cannot have a right Y axis; leave out --y2 or choose another template");
        }
        if !self.y2.is_empty()
            && self.template.as_deref().and_then(Template::from_name) == Some(Template::StackedHistograms)
        {
            bail!("stacked histograms cannot have a right Y axis; leave out --y2 or choose another template");
        }
        Ok(())
    }
}

/// Makes the graph a request asks for, or finds the existing one it names, and styles it.
/// `suggested` is the template the data suggests, used when the request names none.
pub fn build_graph(project: &mut Project, a: &PlotSpec, suggested: Template) -> Result<WindowId> {
    if !a.color_scale {
        return build_graph_inner(project, a, suggested);
    }
    // Eligibility is known only after building the graph. An unsupported request or a later
    // styling error must not leave a new graph, allocated IDs or partial scale changes behind.
    let mut candidate = project.clone();
    let graph = build_graph_inner(&mut candidate, a, suggested)?;
    *project = candidate;
    Ok(graph)
}

fn build_graph_inner(project: &mut Project, a: &PlotSpec, suggested: Template) -> Result<WindowId> {
    a.validate()?;
    // The pie settings of the general branch, applied once its graph exists (T837).
    let mut pie_settings: Option<PieStyle> = None;
    let graph = if let Some(name) = &a.graph {
        let graph = pick_graph(project, Some(name))?;
        crate::plot_kde2d::restyle(project, graph, &a.style)?;
        graph
    } else if let Some(user) = user_template_for(a)? {
        if a.panels.is_some() || a.overlay || !a.y2.is_empty() || a.group.is_some() {
            bail!(
                "a user template plots one sheet's Y columns; leave out --panels, --y2, --group and extra input files"
            );
        }
        let book = pick_book(project, a.book.as_deref())?;
        let sheet = pick_sheet(project, book, a.sheet.as_deref())?;
        let (left, _) = axis_columns(project, book, sheet, Template::Line, a)?;
        if left.is_empty() {
            bail!("there are no numeric Y columns to plot");
        }
        require_numbers(project, &left)?;
        project.plot_with_user_template(&user, &left)?
    } else if let Some(p) = &a.panels {
        panel_graph(project, template_from(a.template.as_deref(), suggested)?, p, a)?
    } else if a.overlay {
        overlay_files(project, template_from(a.template.as_deref(), suggested)?, a)?
    } else if template_from(a.template.as_deref(), suggested)? == Template::UpSet {
        // An UpSet plot (T403): -y names the set columns (default: every column of the sheet holding only 0 and 1).
        let book = pick_book(project, a.book.as_deref())?;
        let sheet = pick_sheet(project, book, a.sheet.as_deref())?;
        let sets: Vec<ColumnId> = if a.y.is_empty() {
            project.workbook(book).map(|b| argos_core::project::flag_columns(&b.sheets[sheet])).unwrap_or_default()
        } else {
            named_columns(project, book, sheet, &a.y)?
        };
        if sets.len() < 2 {
            bail!(
                "an UpSet plot needs two or more set columns: -y A -y B ... (or columns of only 0 and 1, or columns that list the members of each set)"
            );
        }
        let g = project.plot_upset(&sets)?;
        // T507: the order and number of the intersections.
        if let Some(pl) = project.graph_mut(g).and_then(|gr| gr.layers.first_mut()).and_then(|l| l.plots.first_mut()) {
            pl.sankey.upset_sort = a.upset_sort;
            pl.sankey.upset_limit = a.upset_limit;
            pl.sankey.upset_by_degree = a.upset_by_degree;
            pl.sankey.upset_by_set = a.upset_by_set;
            pl.sankey.upset_axes = !a.upset_no_axes;
            if let Some(lists) = a.upset_input {
                pl.sankey.upset_lists = lists;
            }
        }
        g
    } else if matches!(template_from(a.template.as_deref(), suggested)?, Template::Network | Template::Chord) {
        // A network plot (T383) or a chord diagram (T402): --group names the source and target columns (default:
        // the sheet's first two text columns), -y the weight column (default: none, every row counts 1).
        let template = template_from(a.template.as_deref(), suggested)?;
        let what = if template == Template::Chord { "a chord diagram" } else { "a network plot" };
        let book = pick_book(project, a.book.as_deref())?;
        let sheet = pick_sheet(project, book, a.sheet.as_deref())?;
        if a.matrix {
            // T506: a flow matrix, sources down a text column and one numeric column per target.
            if template != Template::Chord {
                bail!("--matrix is for chord diagrams");
            }
            let columns = &project.workbook(book).expect("picked").sheets[sheet].columns;
            let labels = match a.group.as_deref() {
                Some(g) => named_columns(project, book, sheet, &[g.trim().to_string()])?[0],
                None => columns
                    .iter()
                    .find(|c| !c.data.is_numeric())
                    .map(|c| c.id)
                    .ok_or_else(|| anyhow::anyhow!("--matrix needs a text column of source names (--group)"))?,
            };
            let flows: Vec<ColumnId> = if a.y.is_empty() {
                columns.iter().filter(|c| c.data.is_numeric() && c.id != labels).map(|c| c.id).collect()
            } else {
                named_columns(project, book, sheet, &a.y)?
            };
            let g = project.plot_chord_matrix(labels, &flows)?;
            set_chord_options(project, g, a);
            g
        } else {
            let ends: Vec<ColumnId> = match a.group.as_deref() {
                Some(g) => {
                    let names: Vec<String> =
                        g.split(',').map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).collect();
                    named_columns(project, book, sheet, &names)?
                }
                None => project
                    .workbook(book)
                    .map(|b| b.sheets[sheet].columns.iter().filter(|c| !c.data.is_numeric()).map(|c| c.id).collect())
                    .unwrap_or_default(),
            };
            let [source, target, ..] = ends[..] else {
                bail!("{what} needs a source and a target column: --group SOURCE,TARGET (or two text columns)")
            };
            let weight = match a.y.as_slice() {
                [] => None,
                [one] => Some(named_columns(project, book, sheet, std::slice::from_ref(one))?[0]),
                _ => bail!("{what} takes one -y column (the weight of each row)"),
            };
            if template == Template::Chord {
                let g = project.plot_chord(source, target, weight)?;
                set_chord_options(project, g, a);
                g
            } else {
                let g = project.plot_network(source, target, weight)?;
                // T510: arrows from source to target.
                let first = project.graph_mut(g).and_then(|gr| gr.layers.first_mut()).and_then(|l| l.plots.first_mut());
                if let Some(pl) = first {
                    pl.sankey.directed = a.directed;
                }
                g
            }
        }
    } else if template_from(a.template.as_deref(), suggested)? == Template::Alluvial {
        // An alluvial diagram (T381): --group names the stage columns (default: every text column of the
        // sheet), -y the weight column (default: none, every row counts 1).
        let book = pick_book(project, a.book.as_deref())?;
        let sheet = pick_sheet(project, book, a.sheet.as_deref())?;
        let stages: Vec<ColumnId> = match a.group.as_deref() {
            Some(g) => {
                let names: Vec<String> = g.split(',').map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).collect();
                named_columns(project, book, sheet, &names)?
            }
            None => project
                .workbook(book)
                .map(|b| b.sheets[sheet].columns.iter().filter(|c| !c.data.is_numeric()).map(|c| c.id).collect())
                .unwrap_or_default(),
        };
        if stages.len() < 2 {
            bail!("an alluvial diagram needs two or more stage columns: --group A,B,... (or two text columns)");
        }
        let value = match a.y.as_slice() {
            [] => None,
            [one] => Some(named_columns(project, book, sheet, std::slice::from_ref(one))?[0]),
            _ => bail!("an alluvial diagram takes one -y column (the weight of each row)"),
        };
        let g = project.plot_alluvial(&stages, value)?;
        set_flow_values(project, g, a);
        g
    } else if template_from(a.template.as_deref(), suggested)? == Template::Fishbone {
        // A cause-and-effect diagram (T375): the -y columns (any kind) are the categories, else every
        // column of the sheet.
        let book = pick_book(project, a.book.as_deref())?;
        let sheet = pick_sheet(project, book, a.sheet.as_deref())?;
        let columns = if a.y.is_empty() {
            project.workbook(book).map(|b| b.sheets[sheet].columns.iter().map(|c| c.id).collect()).unwrap_or_default()
        } else {
            named_columns(project, book, sheet, &a.y)?
        };
        let effect = a.effect.as_deref().unwrap_or(argos_core::fishbone::DEFAULT_EFFECT);
        project.plot_fishbone(&columns, effect)?
    } else {
        if a.effect.is_some() {
            bail!("--effect is for -t fishbone (a cause-and-effect diagram)");
        }
        let template = template_from(a.template.as_deref(), suggested)?;
        let book = pick_book(project, a.book.as_deref())?;
        let sheet = pick_sheet(project, book, a.sheet.as_deref())?;
        let (left, right) = axis_columns(project, book, sheet, template, a)?;
        let ys: Vec<ColumnId> = left.iter().chain(&right).copied().collect();
        if matches!(template, Template::Pie | Template::Pie3D | Template::PieBw) {
            pie_settings = Some(pie_style(&a.style)?);
        }
        // A treemap or sunburst plot without a numeric column counts its rows (T392).
        if ys.is_empty() && !matches!(template, Template::Treemap | Template::Sunburst) {
            bail!("there are no numeric Y columns to plot");
        }
        if template.is_parallel() {
            parallel_graph(project, book, sheet, template, &ys, a.group.as_deref())?
        } else if template == Template::Treemap {
            treemap_graph(project, book, sheet, &ys, a.group.as_deref(), &a.style)?
        } else if template == Template::Sunburst {
            sunburst_graph(project, book, sheet, &ys, a.group.as_deref(), &a.style)?
        } else if template == Template::Sankey {
            let g = sankey_graph(project, book, sheet, &ys, a.group.as_deref(), !a.y2.is_empty())?;
            set_flow_values(project, g, a);
            g
        } else if matches!(template, Template::GroupedColumns | Template::GroupedBox) {
            grouped_graph(project, book, sheet, template, &ys, a.group.as_deref(), &a.style)?
        } else if template == Template::IntervalPlot {
            interval_graph(project, &ys, &a.style)?
        } else if template == Template::Piper {
            piper_graph(project, book, sheet, &ys, a.group.as_deref())?
        } else if template == Template::ScatterMatrix {
            scatter_matrix_graph(project, &ys, &a.style)?
        } else if template == Template::Kde2d {
            crate::plot_kde2d::graph(project, &ys, &a.style)?
        } else if template == Template::WindRoseRaw {
            crate::plot_windrose::graph(project, &ys, &a.style)?
        } else if let Some(name) = a.group.as_deref() {
            // Plot by group (Origin's plotgroup, T224): one curve per value of the group column.
            if !a.y2.is_empty() || template == Template::DoubleY {
                bail!("--group with an XY template cannot have a right Y axis; leave out --y2");
            }
            let key = named_columns(project, book, sheet, &[name.to_string()])?[0];
            let ys: Vec<ColumnId> = ys.into_iter().filter(|y| *y != key).collect();
            if ys.is_empty() {
                bail!("--group {name}: there are no Y columns left to plot besides the group column");
            }
            if !matches!(template, Template::Pareto | Template::StackedHistograms) {
                require_numbers(project, &ys)?;
            }
            let marginal = template.is_marginal();
            if marginal && let [y] = ys.as_slice() {
                // Grouped marginal plots (T373, T110): a scatter and a histogram or box per group; the Y axis is
                // named after the Y column itself.
                project.plot_marginal_by_group(template, *y, key)?
            } else {
                let (_, grouped) = project.group_columns(book, sheet, &ys, key)?;
                let graph = if marginal {
                    project.plot_marginal_groups(template, &grouped)?
                } else {
                    project.plot_columns(template, &grouped)?
                };
                // The grouped columns are named after the group values; the Y axis is named after the Y
                // column itself (T373; the automatic title would show the first group's value).
                if let [y] = ys.as_slice()
                    && let Some(c) = project.column(*y)
                {
                    let base = if c.long_name.is_empty() { c.short_name.clone() } else { c.long_name.clone() };
                    let title = if c.units.is_empty() { base } else { format!("{base} ({})", c.units) };
                    if let Some(layer) = project.graph_mut(graph).and_then(|g| g.layers.first_mut()) {
                        layer.y_axis.title = Some(title);
                    }
                }
                graph
            }
        } else if a.y2.is_empty() && template != Template::DoubleY {
            if !matches!(template, Template::Pareto | Template::StackedHistograms) {
                require_numbers(project, &ys)?;
            }
            project.plot_columns(template, &ys)?
        } else {
            require_two_axes(&left, &right)?;
            require_numbers(project, &ys)?;
            project.plot_columns_double_y(template, &left, &right)?
        }
    };
    if a.color_scale {
        color_scale::ensure(project.graph_mut(graph).ok_or_else(|| anyhow!("graph not found"))?)?;
    }
    if let Some(pie) = &pie_settings {
        check_pie_explode(project, graph, pie)?;
    }
    if let Some(pie) = pie_settings
        && let Some(g) = project.graph_mut(graph)
    {
        for layer in &mut g.layers {
            for p in &mut layer.plots {
                if matches!(p.kind, PlotKind::Pie | PlotKind::Pie3D | PlotKind::PieBw) {
                    p.pie = pie.clone();
                }
            }
        }
    }
    apply_style(project, graph, &a.style, a.panels.is_some())?;
    crate::plot_kde2d::matrices(project, graph, &a.style)?;
    argos_plot::place_zoom_regions(project, graph);
    Ok(graph)
}

/// A Parallel Plot or Parallel Index of the numeric columns among `ys`; `group` names the group column of a parallel
/// index or the colour column of a parallel plot (`none`: the plot colour), see [`PlotSpec::group`].
/// A chord diagram's options: no ticks and values round the ring (T598), names along the radius (T599), arrow tips
/// (T600).
fn set_chord_options(project: &mut Project, graph: WindowId, a: &PlotSpec) {
    if let Some(pl) = project.graph_mut(graph).and_then(|g| g.layers.first_mut()).and_then(|l| l.plots.first_mut()) {
        pl.sankey.chord_no_ticks = a.chord_no_ticks;
        pl.sankey.chord_radial_names = a.chord_radial_names;
        pl.sankey.directed = a.directed;
    }
}

/// A Sankey or alluvial diagram's node totals after the names (T379), on its first plot.
fn set_flow_values(project: &mut Project, graph: WindowId, a: &PlotSpec) {
    if let Some(pl) = project.graph_mut(graph).and_then(|g| g.layers.first_mut()).and_then(|l| l.plots.first_mut()) {
        pl.sankey.flow_values = a.flow_values;
    }
}

/// A Piper diagram (T389): `--group NAME` names the samples in the legend by a text column; it must not be one of
/// the six composition columns.
fn piper_graph(
    project: &mut Project,
    book: WindowId,
    sheet: usize,
    ys: &[ColumnId],
    group: Option<&str>,
) -> Result<WindowId> {
    require_numbers(project, ys)?;
    let Some(name) = group else {
        return Ok(project.plot_columns(Template::Piper, ys)?);
    };
    let id = named_columns(project, book, sheet, &[name.to_string()])?[0];
    if !project.column(id).is_some_and(|c| c.data.is_names()) {
        bail!("--group {name}: the sample names of a Piper diagram are a text column");
    }
    if ys.contains(&id) {
        bail!("--group {name}: the sample names cannot be one of the six composition columns");
    }
    Ok(project.plot_piper_named(ys, Some(id))?)
}

fn parallel_graph(
    project: &mut Project,
    book: WindowId,
    sheet: usize,
    template: Template,
    ys: &[ColumnId],
    group: Option<&str>,
) -> Result<WindowId> {
    let Some(name) = group else {
        return Ok(project.plot_columns(template, ys)?);
    };
    let axes: Vec<ColumnId> = ys.iter().copied().filter(|y| project.numeric(*y).is_some()).collect();
    let color = if name.trim().eq_ignore_ascii_case("none") {
        None
    } else {
        let id = named_columns(project, book, sheet, &[name.to_string()])?[0];
        if template == Template::Parallel && project.numeric(id).is_none() {
            bail!(
                "--group {name}: the colour column of a parallel plot must be numeric (it colours the lines through a \
                 colour ramp); to group by a text column use -t parallel-index"
            );
        }
        Some(id)
    };
    Ok(project.plot_parallel(template, &axes, color)?)
}

/// A treemap: the last numeric column among `ys` is the value, the category columns (first = top level) are those
/// named by `group` (comma-separated), else the text columns among `ys`, else every text column of the sheet.
fn treemap_graph(
    project: &mut Project,
    book: WindowId,
    sheet: usize,
    ys: &[ColumnId],
    group: Option<&str>,
    style: &Style,
) -> Result<WindowId> {
    use argos_core::graph::{TreemapLayout, TreemapOrder};
    let numeric_value = ys.iter().rev().copied().find(|y| project.numeric(*y).is_some());
    let mut categories: Vec<ColumnId> = match group {
        Some(g) => {
            let names: Vec<String> = g.split(',').map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).collect();
            if names.is_empty() {
                bail!("--group needs one or more category column names, comma-separated");
            }
            named_columns(project, book, sheet, &names)?
        }
        None => ys.iter().copied().filter(|y| project.numeric(*y).is_none()).collect(),
    };
    // Without a numeric column the rows are counted (nested frequencies, T392): the categories are the
    // --group columns, else every text column of the sheet, and the value is the first of them.
    let value = match numeric_value {
        Some(v) => {
            if categories.is_empty() {
                categories = project.treemap_default_categories(v);
            }
            if categories.contains(&v) {
                bail!("the value column of a treemap cannot also be a category column");
            }
            v
        }
        None => {
            if categories.is_empty() {
                categories = project
                    .workbook(book)
                    .map(|b| b.sheets[sheet].columns.iter().filter(|c| !c.data.is_numeric()).map(|c| c.id).collect())
                    .unwrap_or_default();
            }
            *categories.first().ok_or_else(|| anyhow!("a treemap needs category columns (text) to count"))?
        }
    };
    let layout = match &style.treemap_layout {
        Some(name) => Some(TreemapLayout::from_name(name).ok_or_else(|| {
            let all: Vec<&str> = TreemapLayout::ALL.iter().map(|l| l.name()).collect();
            anyhow!("--treemap-layout {name}: not a layout (choose one of {})", all.join(", "))
        })?),
        None => None,
    };
    let (order, order_column) = match style.treemap_order.as_deref().map(str::trim) {
        None => (None, None),
        Some(o) if o.eq_ignore_ascii_case("categorical") => (Some(TreemapOrder::Categorical), None),
        Some(o) if o.eq_ignore_ascii_case("alphabetical") => (Some(TreemapOrder::Alphabetical), None),
        Some(o) if o.eq_ignore_ascii_case("size") => (Some(TreemapOrder::BySize), None),
        Some(o) => match o.strip_prefix("column:") {
            Some(name) => {
                (Some(TreemapOrder::ByColumn), Some(named_columns(project, book, sheet, &[name.to_string()])?[0]))
            }
            None => bail!("--treemap-order {o}: choose categorical, alphabetical, size or column:NAME"),
        },
    };
    if let Some(d) = style.treemap_depth
        && d == 0
    {
        bail!("--treemap-depth must be 1 or more (leave it out to show every level)");
    }
    if let Some(g) = style.treemap_gap
        && !(g.is_finite() && (0.0..=20.0).contains(&g))
    {
        bail!("--treemap-gap must be between 0 and 20 pt (got {g})");
    }
    let graph = project.plot_treemap(&categories, value)?;
    if let Some(p) = project.graph_mut(graph).and_then(|g| g.layers.first_mut()).and_then(|l| l.plots.first_mut()) {
        let t = &mut p.treemap;
        t.layout = layout.unwrap_or(t.layout);
        t.order = order.unwrap_or(t.order);
        t.order_column = order_column.or(t.order_column);
        t.depth = style.treemap_depth.map(|d| d as u32).or(t.depth);
        t.gap_pt = style.treemap_gap.unwrap_or(t.gap_pt);
    }
    Ok(graph)
}

/// An interval plot of the columns `ys`, with the error bar the style names.
fn interval_graph(project: &mut Project, ys: &[ColumnId], style: &Style) -> Result<WindowId> {
    use argos_core::graph::{IntervalError, StatPlot};
    let error = match style.interval_error.as_deref().map(str::trim) {
        None => IntervalError::Ci,
        Some(e) if e.eq_ignore_ascii_case("ci") => IntervalError::Ci,
        Some(e) if e.eq_ignore_ascii_case("sd") => IntervalError::Sd,
        Some(e) if e.eq_ignore_ascii_case("se") => IntervalError::Se,
        Some(e) => bail!("--interval-error {e}: choose ci, sd or se"),
    };
    let level = style.interval_level.unwrap_or(95.0);
    if !(level > 0.0 && level < 100.0) {
        bail!("--interval-level {level}: the confidence level is a percent above 0 and below 100");
    }
    let graph = project.plot_interval(ys)?;
    if let Some(l) = project.graph_mut(graph).and_then(|g| g.layers.first_mut()) {
        for p in &mut l.plots {
            p.stat = Some(StatPlot::Interval { error, level });
        }
    }
    Ok(graph)
}

/// A scatter matrix of the columns `ys`, with the display, diagonal, names and gap the style names.
fn scatter_matrix_graph(project: &mut Project, ys: &[ColumnId], style: &Style) -> Result<WindowId> {
    use argos_core::scatter_matrix::{MatrixDiagonal, MatrixDisplay, ScatterMatrixOptions};
    let mut options = ScatterMatrixOptions::default();
    if let Some(d) = style.matrix_display.as_deref().map(str::trim) {
        options.display = MatrixDisplay::from_name(d)
            .ok_or_else(|| anyhow!("--matrix-display {d}: choose square, upper or lower"))?;
    }
    if let Some(d) = style.matrix_diagonal.as_deref().map(str::trim) {
        options.diagonal =
            MatrixDiagonal::from_name(d).ok_or_else(|| anyhow!("--matrix-diagonal {d}: choose none or histogram"))?;
    }
    if let Some(g) = style.matrix_gap {
        if !(0.0..=argos_core::scatter_matrix::MAX_GAP_PCT).contains(&g) {
            bail!("--matrix-gap {g}: the gap is 0 to 10 percent of the page");
        }
        options.gap_pct = g;
    }
    options.names = style.matrix_names.unwrap_or(true);
    let fit = style.matrix_fit.unwrap_or(false);
    if !fit && (style.matrix_r == Some(true) || style.matrix_adj_r2 == Some(true)) {
        bail!("--matrix-r and --matrix-adj-r2 need --matrix-fit");
    }
    options.linear_fit = fit;
    options.pearson_r = style.matrix_r.unwrap_or(false);
    options.adj_r2 = style.matrix_adj_r2.unwrap_or(false);
    if let Some(level) = style.matrix_ellipse {
        if !(level > 0.0 && level < 100.0) {
            bail!("--matrix-ellipse {level}: the confidence level is above 0 and below 100 percent");
        }
        options.ellipse = Some(level);
    }
    // The fit labels are sized for the page the graph ends up with.
    options.page_width_pt = style.width.map(|w| w * 72.0);
    options.page_height_pt = style.height.map(|h| h * 72.0);
    let graph = project.plot_scatter_matrix(ys, &options)?;
    argos_plot::fit_scatter_matrix_labels(project, graph);
    Ok(graph)
}

/// Grouped columns or grouped box charts of indexed data: the last numeric column among `ys` is the data, the one or
/// two columns named by `group` (comma-separated, the first on the X axis) split its rows.
fn grouped_graph(
    project: &mut Project,
    book: WindowId,
    sheet: usize,
    template: Template,
    ys: &[ColumnId],
    group: Option<&str>,
    style: &Style,
) -> Result<WindowId> {
    use argos_core::graph::IndexedError;
    let value = ys.iter().rev().copied().find(|y| project.numeric(*y).is_some()).ok_or_else(|| {
        anyhow!("a grouped plot needs a numeric data column (the last numeric --y column; default: the last Y column)")
    })?;
    let names: Vec<String> =
        group.unwrap_or("").split(',').map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).collect();
    if names.is_empty() {
        bail!("--group needs one or two group columns for a grouped plot");
    }
    let groups = named_columns(project, book, sheet, &names)?;
    if groups.contains(&value) {
        bail!("the data column of a grouped plot cannot also be a group column");
    }
    let error = match style.group_error.as_deref().map(str::trim) {
        None => IndexedError::None,
        Some(e) if e.eq_ignore_ascii_case("none") => IndexedError::None,
        Some(e) if e.eq_ignore_ascii_case("sd") => IndexedError::Sd,
        Some(e) if e.eq_ignore_ascii_case("se") => IndexedError::Se,
        Some(e) => bail!("--group-error {e}: choose none, sd or se"),
    };
    let graph = project.plot_indexed(template, &groups, value)?;
    if let Some(l) = project.graph_mut(graph).and_then(|g| g.layers.first_mut()) {
        for p in &mut l.plots {
            if let Some(i) = p.indexed.as_mut() {
                i.error = error;
            }
        }
    }
    Ok(graph)
}

/// The pie settings of `--pie-*` (T837, graphing spec 14.21): the ranges are checked here; the exploded rows are
/// checked against the made plot by [`check_pie_explode`].
fn pie_style(s: &Style) -> Result<PieStyle> {
    if let Some(a) = s.pie_start
        && !(a.is_finite() && (-360.0..=360.0).contains(&a))
    {
        bail!("--pie-start must be between -360 and 360 degrees (got {a})");
    }
    if let Some(v) = s.pie_view
        && !(10.0..=90.0).contains(&v)
    {
        bail!("--pie-view must be between 10 and 90 degrees (got {v})");
    }
    if let Some(t) = s.pie_thickness
        && !(0.0..=100.0).contains(&t)
    {
        bail!("--pie-thickness must be between 0 and 100 percent (got {t})");
    }
    if let Some(d) = s.pie_displacement
        && !(0.0..=100.0).contains(&d)
    {
        bail!("--pie-displacement must be between 0 and 100 percent (got {d})");
    }
    let mut explode = Vec::new();
    for &row in &s.pie_explode {
        if row == 0 {
            bail!("--pie-explode: rows are 1-based; row 0 is not a slice of the pie");
        }
        explode.push(row - 1);
    }
    // The labels (T837): the ticks of the Labels tab; the percentage is on unless the list leaves it out.
    let (label_value, label_percent, label_category) = match s.pie_labels.as_deref().map(str::trim) {
        None => (false, true, false),
        Some(l) if l.eq_ignore_ascii_case("none") => (false, false, false),
        Some(l) => {
            let (mut value, mut percent, mut category) = (false, false, false);
            for word in l.split(',') {
                match word.trim().to_ascii_lowercase().as_str() {
                    "value" => value = true,
                    "percent" => percent = true,
                    "category" => category = true,
                    _ => bail!("--pie-labels {l}: choose value, percent and category, comma-separated, or none"),
                }
            }
            (value, percent, category)
        }
    };
    Ok(PieStyle {
        start_azimuth_deg: s.pie_start,
        counter_clockwise: s.pie_ccw,
        view_angle_deg: s.pie_view,
        thickness_pct: s.pie_thickness,
        explode,
        displacement_pct: s.pie_displacement.unwrap_or(25.0),
        label_value,
        label_percent,
        label_category,
    })
}

/// Every exploded row must be a slice of the plot made: a row in its range and filters, with a positive number that
/// Hide Masked Points does not hide (the rows the drawing uses, see `Project::pie_rows`).
fn check_pie_explode(project: &Project, graph: WindowId, style: &PieStyle) -> Result<()> {
    let plots: Vec<argos_core::graph::Plot> = project
        .graph(graph)
        .map(|g| {
            g.layers
                .iter()
                .flat_map(|l| l.plots.iter())
                .filter(|p| matches!(p.kind, PlotKind::Pie | PlotKind::Pie3D | PlotKind::PieBw))
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    for plot in &plots {
        let rows = project.pie_rows(plot);
        for &row in &style.explode {
            if !rows.contains(&row) {
                bail!(
                    "--pie-explode: row {} is not a slice of the pie (a slice is a row of the plot's range and filters with a positive number, not hidden as masked)",
                    row + 1
                );
            }
        }
    }
    Ok(())
}

/// A sunburst plot: the last numeric column among `ys` is the value, the category columns (first = innermost ring)
/// are those named by `group` (comma-separated), else the text columns among `ys`, else every text column of the sheet.
/// A Sankey diagram (T379): the flow is the last numeric Y column; `group` names the source and target columns
/// ("Source,Target"), else they are the first two text columns of the sheet.
fn sankey_graph(
    project: &mut Project,
    book: WindowId,
    sheet: usize,
    ys: &[ColumnId],
    group: Option<&str>,
    right_axis: bool,
) -> Result<WindowId> {
    if right_axis {
        bail!("a Sankey diagram cannot have a right Y axis; leave out --y2");
    }
    let value = ys
        .iter()
        .rev()
        .copied()
        .find(|y| project.numeric(*y).is_some())
        .ok_or_else(|| anyhow!("a Sankey diagram needs a numeric flow column (the last --y column)"))?;
    let ends: Vec<ColumnId> = match group {
        Some(g) => {
            let names: Vec<String> = g.split(',').map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).collect();
            named_columns(project, book, sheet, &names)?
        }
        None => project
            .workbook(book)
            .map(|b| b.sheets[sheet].columns.iter().filter(|c| !c.data.is_numeric()).map(|c| c.id).collect())
            .unwrap_or_default(),
    };
    let [source, target, ..] = ends[..] else {
        bail!("a Sankey diagram needs a source and a target column: --group SOURCE,TARGET (or two text columns)")
    };
    Ok(project.plot_sankey(source, target, value)?)
}

fn sunburst_graph(
    project: &mut Project,
    book: WindowId,
    sheet: usize,
    ys: &[ColumnId],
    group: Option<&str>,
    style: &Style,
) -> Result<WindowId> {
    use argos_core::graph::SunburstOrder;
    let numeric_value = ys.iter().rev().copied().find(|y| project.numeric(*y).is_some());
    let mut categories: Vec<ColumnId> = match group {
        Some(g) => {
            let names: Vec<String> = g.split(',').map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).collect();
            if names.is_empty() {
                bail!("--group needs one or more category column names, comma-separated");
            }
            named_columns(project, book, sheet, &names)?
        }
        None => ys.iter().copied().filter(|y| project.numeric(*y).is_none()).collect(),
    };
    // Without a numeric column the rows are counted (nested frequencies, T392): the categories are the
    // --group columns, else every text column of the sheet, and the value is the first of them.
    let value = match numeric_value {
        Some(v) => {
            if categories.is_empty() {
                categories = project.treemap_default_categories(v);
            }
            if categories.contains(&v) {
                bail!("the value column of a sunburst plot cannot also be a category column");
            }
            v
        }
        None => {
            if categories.is_empty() {
                categories = project
                    .workbook(book)
                    .map(|b| b.sheets[sheet].columns.iter().filter(|c| !c.data.is_numeric()).map(|c| c.id).collect())
                    .unwrap_or_default();
            }
            *categories.first().ok_or_else(|| anyhow!("a sunburst plot needs category columns (text) to count"))?
        }
    };
    if let Some(s) = style.sunburst_start
        && !s.is_finite()
    {
        bail!("--sunburst-start must be a number of degrees");
    }
    if let Some(h) = style.sunburst_hole
        && !(h.is_finite() && (0.0..=90.0).contains(&h))
    {
        bail!("--sunburst-hole must be between 0 and 90 percent (got {h})");
    }
    if let Some(g) = style.sunburst_gap
        && !(g.is_finite() && (0.0..=20.0).contains(&g))
    {
        bail!("--sunburst-gap must be between 0 and 20 pt (got {g})");
    }
    let (names, values) = match style.sunburst_labels.as_deref().map(str::trim) {
        None => (None, None),
        Some(l) if l.eq_ignore_ascii_case("names") => (Some(true), Some(false)),
        Some(l) if l.eq_ignore_ascii_case("values") => (Some(false), Some(true)),
        Some(l) if l.eq_ignore_ascii_case("both") => (Some(true), Some(true)),
        Some(l) if l.eq_ignore_ascii_case("none") => (Some(false), Some(false)),
        Some(l) => bail!("--sunburst-labels {l}: choose names, values, both or none"),
    };
    let order = match style.sunburst_order.as_deref().map(str::trim) {
        None => None,
        Some(o) if o.eq_ignore_ascii_case("worksheet") => Some(SunburstOrder::Worksheet),
        Some(o) if o.eq_ignore_ascii_case("size") => Some(SunburstOrder::BySize),
        Some(o) => bail!("--sunburst-order {o}: choose worksheet or size"),
    };
    let graph = project.plot_sunburst(&categories, value)?;
    if let Some(p) = project.graph_mut(graph).and_then(|g| g.layers.first_mut()).and_then(|l| l.plots.first_mut()) {
        let s = &mut p.sunburst;
        s.start_angle_deg = style.sunburst_start.unwrap_or(s.start_angle_deg);
        s.hole = style.sunburst_hole.map_or(s.hole, |h| h / 100.0);
        s.ring_gap_pt = style.sunburst_gap.unwrap_or(s.ring_gap_pt);
        s.show_names = names.unwrap_or(s.show_names);
        s.show_values = values.unwrap_or(s.show_values);
        s.order = order.unwrap_or(s.order);
    }
    Ok(graph)
}

/// Smallest and largest page side the program accepts, in inches (0.1 in is 7.2 pt).
const PAGE_SIDE_RANGE_IN: (f64, f64) = (0.1, 100.0);

/// Like [`require_positive`] for a page side, which must also lie within `PAGE_SIDE_RANGE_IN`,
/// so that a tiny or huge value is refused here and not later by the renderer.
fn require_page_size(option: &str, value: Option<f64>) -> Result<()> {
    require_positive(option, value)?;
    let (lo, hi) = PAGE_SIDE_RANGE_IN;
    match value {
        Some(v) if v < lo || v > hi => {
            bail!("{option} must be between {lo} and {hi} inches (got {v})")
        }
        _ => Ok(()),
    }
}

/// Fails when the two limits of an axis are the same number, which has no width to draw.
/// A lower limit above the upper one is allowed: it draws a reversed axis.
fn check_limits(axis: &str, min: Option<f64>, max: Option<f64>) -> Result<()> {
    for (name, v) in [("min", min), ("max", max)] {
        if matches!(v, Some(v) if !v.is_finite()) {
            bail!("--{axis}-{name} must be a finite number");
        }
    }
    if let (Some(a), Some(b)) = (min, max)
        && a == b
    {
        bail!("--{axis}-min and --{axis}-max are both {a}; the axis would have no length");
    }
    if let (Some(a), Some(b)) = (min, max)
        && !(b - a).is_finite()
    {
        bail!("--{axis}-min and --{axis}-max are too far apart ({a} and {b}); use limits closer together");
    }
    Ok(())
}

/// Applies the style options of the command line to a graph.
///
/// The options act on the first layer and the layers linked to it (its right Y axis, or the other
/// panels of a stack); with `every_panel` (a graph just made with `--panels`) they act on every
/// layer. Among those layers, the panels ([`Graph::panels`]) take `--x-*` and `--y-*` (with
/// `--x-labels`, `--x-label-angle`, `--stack`, `--no-y-tick-labels` and `--no-y-ticks`); a linked
/// X axis follows the first panel's. `--y2-*` set the first panel's right Y axis; `--bar-gap` and
/// `--bar-overlap` set every layer; colors, labels and line widths count the plots in legend order,
/// layer by layer. `--offsets` and `--waterfall` need a graph of one panel. Further layers of a
/// graph read from an Origin project are left alone.
pub fn apply_style(project: &mut Project, graph: WindowId, s: &Style, every_panel: bool) -> Result<()> {
    require_page_size("--width", s.width)?;
    require_page_size("--height", s.height)?;
    require_positive("--line-width", s.line_width)?;
    check_limits("x", s.x_min, s.x_max)?;
    check_limits("y", s.y_min, s.y_max)?;
    check_limits("y2", s.y2_min, s.y2_max)?;
    let colors: Vec<Color> =
        s.colors.iter().map(|c| c.parse::<Color>().map_err(|e| anyhow!("{e}"))).collect::<Result<_>>()?;
    let color_list = match &s.color_list {
        Some(n) => Some(argos_core::template::color_list(n).ok_or_else(|| {
            let names: Vec<&str> = argos_core::template::ORIGIN_COLOR_LISTS.iter().map(|(n, _)| *n).collect();
            anyhow!("--color-list: no colour list {n:?}; the lists are Default, {}", names.join(", "))
        })?),
        None => None,
    };
    let stack = stack_option(s)?;
    let trends: Vec<TrendKind> = s
        .trendline
        .iter()
        .map(|t| TrendKind::parse(t).map_err(|e| anyhow!("--trendline: {e}")))
        .collect::<Result<_>>()?;
    require_range("--x-label-angle", s.x_label_angle, -90.0, 90.0)?;
    require_range("--bar-gap", s.bar_gap, 0.0, 100.0)?;
    require_range("--bar-overlap", s.bar_overlap, -100.0, 100.0)?;
    if let Some(n) = s.hex_bins
        && !(2..=1000).contains(&n)
    {
        bail!("--hex-bins must be between 2 and 1000 (got {n})");
    }
    let labels: Vec<(String, f64, f64)> = s.label.iter().map(|v| parse_label(v)).collect::<Result<_>>()?;
    let shapes: Vec<argos_core::shape::Shape> = s.draw.iter().map(|v| parse_draw(v)).collect::<Result<_>>()?;
    let slopes: Vec<(usize, usize)> = s.slope.iter().map(|v| parse_slope(v)).collect::<Result<_>>()?;
    let mut straight: Vec<StraightLine> = Vec::new();
    for (option, vertical, values) in [("--vline", true, &s.vline), ("--hline", false, &s.hline)] {
        for v in values {
            straight.push(parse_straight_line(option, v, vertical)?);
        }
    }
    let slope_plot = project.graph(graph).and_then(|g| g.layers.first()).and_then(|l| l.plots.first()).cloned();
    if !slopes.is_empty() {
        let Some(plot) = &slope_plot else { bail!("--slope needs a plot in the first layer to mark the slope on") };
        let rows = project.column(plot.y).map_or(0, |c| c.len());
        for (v, &(a, b)) in s.slope.iter().zip(&slopes) {
            if a >= rows || b >= rows {
                bail!("--slope \"{v}\": the first plot has only {rows} rows");
            }
            for row in [a, b] {
                if let Err(why) = argos_plot::slope_check_point(project, graph, 0, 0, Some(row)) {
                    bail!("--slope \"{v}\": {why}");
                }
            }
        }
    }
    let x_labels = s.x_labels.as_deref().map(|text| x_label_source(project, graph, text)).transpose()?;
    crate::plot_box::restyle(project, graph, s)?;
    crate::plot_hist::restyle(project, graph, s)?;
    crate::plot_violin::restyle(project, graph, s)?;
    let g = project.graph_mut(graph).ok_or_else(|| anyhow!("graph not found"))?;
    // The layers the options act on, in legend order, and the panels among them.
    let roots: Vec<usize> =
        if every_panel { (0..g.layers.len()).filter(|&i| g.root_of(i) == i).collect() } else { vec![0] };
    let styled: Vec<usize> = roots.iter().flat_map(|&r| g.group(r)).collect();
    let panels = g.panels();
    let mains: Vec<usize> = styled.iter().copied().filter(|i| panels.contains(i)).collect();
    check_stack_fits(g, s, mains.len())?;
    let right = g.right_y_member(0);
    let wants_y2 = s.y2_title.is_some() || s.y2_min.is_some() || s.y2_max.is_some() || s.y2_step.is_some();
    if wants_y2 && right.is_none() {
        bail!(
            "the graph has no right Y axis for --y2-title, --y2-min, --y2-max or --y2-step; \
             make one with --y2 COLUMNS or -t double-y"
        );
    }
    if let Some(w) = s.width {
        g.page.width_pt = w * 72.0;
    }
    if let Some(h) = s.height {
        g.page.height_pt = h * 72.0;
    }
    if let Some(r) = right {
        let y2 = &mut g.layers[r].y_axis;
        if let Some(t) = &s.y2_title {
            y2.title = Some(t.clone());
        }
        y2.min = s.y2_min.or(y2.min);
        y2.max = s.y2_max.or(y2.max);
        y2.major_step = s.y2_step.or(y2.major_step);
    }
    if let Some(mode) = s.axis_colors {
        for &i in &styled {
            g.layers[i].y_axis.color_follows_plot = mode == AxisColors::Plot;
        }
    }
    for &i in &styled {
        let bars = &mut g.layers[i].bars;
        bars.gap_pct = s.bar_gap.unwrap_or(bars.gap_pct);
        bars.overlap_pct = s.bar_overlap.unwrap_or(bars.overlap_pct);
    }
    if let Some(n) = s.hex_bins {
        for &i in &styled {
            for p in g.layers[i].plots.iter_mut().filter(|p| p.kind.is_hexbin()) {
                p.hexbin.x.by = argos_core::graph::HexbinBy::Bins(n as u32);
                p.hexbin.y.by = argos_core::graph::HexbinBy::Bins(n as u32);
            }
        }
    }
    if let Some((name, list)) = &color_list {
        for &i in &styled {
            let layer = &mut g.layers[i];
            layer.palette.colors = list.clone();
            layer.palette.list = (*name != "Default").then(|| name.to_string());
            layer.apply_palette();
        }
    }
    style_plots(g, &styled, s, &colors, &trends);
    for &i in &mains {
        let layer = &mut g.layers[i];
        if let Some(t) = &s.x_title {
            layer.x_axis.title = Some(t.clone());
        }
        if let Some(t) = &s.y_title {
            layer.y_axis.title = Some(t.clone());
        }
        layer.x_axis.min = s.x_min.or(layer.x_axis.min);
        layer.x_axis.max = s.x_max.or(layer.x_axis.max);
        layer.y_axis.min = s.y_min.or(layer.y_axis.min);
        layer.y_axis.max = s.y_max.or(layer.y_axis.max);
        layer.x_axis.major_step = s.x_step.or(layer.x_axis.major_step);
        layer.y_axis.major_step = s.y_step.or(layer.y_axis.major_step);
        if let Some(stack) = stack {
            layer.stack = stack;
        }
        if s.no_y_tick_labels {
            layer.y_axis.show_tick_labels = false;
        }
        if s.no_y_ticks {
            layer.y_axis.major_tick = TickDirection::None;
            layer.y_axis.minor_tick = TickDirection::None;
        }
        if let Some(source) = x_labels {
            layer.x_axis.tick_label_source = source;
        }
        layer.x_axis.tick_label_angle_deg = s.x_label_angle.unwrap_or(layer.x_axis.tick_label_angle_deg);
    }
    if !s.offsets.is_empty()
        && let Some(layer) = g.layers.first_mut()
    {
        layer.stack = Stack::Individual;
        for (column, y) in stack_members(layer).into_iter().zip(&s.offsets) {
            layer.plot_offset_mut(column).y = *y;
        }
    }
    if let Some(layer) = g.layers.first_mut() {
        layer.shapes.extend(shapes);
        for mut line in straight {
            line.name = StraightLine::next_name(&layer.straight_lines, line.vertical);
            layer.straight_lines.push(line);
        }
        if let Some(plot) = &slope_plot {
            layer.slopes.extend(slopes.iter().map(|&(a, b)| argos_core::graph::SlopeAnnotation::for_plot(plot, a, b)));
        }
        for (text, x, y) in labels {
            let font = layer.new_label_font();
            layer.labels.push(TextLabel::new(text, x, y, font));
        }
    }
    Ok(())
}

/// Reads one `--draw` value, "KIND@X1,Y1,X2,Y2".
pub fn parse_draw(value: &str) -> Result<argos_core::shape::Shape> {
    use argos_core::shape::{Shape, ShapeKind};
    let usage = "--draw must look like \"KIND@X1,Y1,X2,Y2\" with KIND line, arrow, rectangle or ellipse and four fractions of the layer frame, for example \"arrow@0.2,0.2,0.5,0.4\"";
    let Some((kind, at)) = value.split_once('@') else {
        bail!("--draw \"{value}\": there is no @ after the kind; {usage}");
    };
    let kind = match kind.trim().to_ascii_lowercase().as_str() {
        "line" => ShapeKind::Line,
        "arrow" => ShapeKind::Arrow,
        "rectangle" | "rect" => ShapeKind::Rectangle,
        "ellipse" | "circle" => ShapeKind::Ellipse,
        other => bail!("--draw \"{value}\": \"{other}\" is not a kind; {usage}"),
    };
    let n: Vec<f64> = at.split(',').filter_map(|v| v.trim().parse::<f64>().ok().filter(|v| v.is_finite())).collect();
    if n.len() != 4 || at.split(',').count() != 4 {
        bail!("--draw \"{value}\": \"{at}\" is not four numbers X1,Y1,X2,Y2; {usage}");
    }
    Ok(Shape::new(kind, (n[0], n[1]), (n[2], n[3])))
}

/// Reads one `--vline` or `--hline` value, "VALUE" or "VALUE,LOCATION" (top, bottom, left or right).
pub fn parse_straight_line(option: &str, value: &str, vertical: bool) -> Result<StraightLine> {
    let usage = format!(
        "{option} must look like \"VALUE\" or \"VALUE,LOCATION\" with LOCATION top, bottom, left or right, for example {option} 0.5,bottom"
    );
    let (number, location) = match value.split_once(',') {
        Some((n, l)) => (n, Some(l)),
        None => (value, None),
    };
    let Some(at) = number.trim().parse::<f64>().ok().filter(|v| v.is_finite()) else {
        bail!("{option} \"{value}\": \"{}\" is not a number; {usage}", number.trim());
    };
    let mut line = StraightLine::new(vertical, at);
    if let Some(l) = location {
        let Some(loc) = StraightLineLabel::parse(l) else {
            bail!("{option} \"{value}\": \"{}\" is not a label location; {usage}", l.trim());
        };
        line.location = loc;
    }
    Ok(line)
}

/// Reads one `--slope` value, "ROW_A,ROW_B": two different row numbers as the worksheet shows them (from 1);
/// the result counts from 0.
pub fn parse_slope(value: &str) -> Result<(usize, usize)> {
    let usage = "--slope must look like \"ROW_A,ROW_B\" with two different worksheet row numbers (counted from 1), for example --slope 3,8";
    let row = |s: &str| s.trim().parse::<usize>().ok().filter(|&r| r >= 1);
    let Some((a, b)) = value.split_once(',').and_then(|(a, b)| Some((row(a)?, row(b)?))) else {
        bail!("--slope \"{value}\": not two row numbers; {usage}");
    };
    if a == b {
        bail!("--slope \"{value}\": the two rows are the same; {usage}");
    }
    Ok((a - 1, b - 1))
}

/// Reads one `--label` value, "TEXT@X,Y": the text up to the last `@`, then two fractions of the
/// layer frame.
pub fn parse_label(value: &str) -> Result<(String, f64, f64)> {
    let usage = "--label must look like \"TEXT@X,Y\", with X and Y fractions of the layer frame (0,0 is the top left corner), for example \"Zn-LMO@0.85,0.1\"";
    let Some((text, at)) = value.rsplit_once('@') else {
        bail!("--label \"{value}\": there is no @ before the position; {usage}");
    };
    if text.is_empty() {
        bail!("--label \"{value}\": the text is empty; {usage}");
    }
    let number = |s: &str| s.trim().parse::<f64>().ok().filter(|v| v.is_finite());
    let Some((x, y)) = at.split_once(',').and_then(|(x, y)| Some((number(x)?, number(y)?))) else {
        bail!("--label \"{value}\": the position \"{at}\" is not two numbers X,Y; {usage}");
    };
    Ok((text.to_string(), x, y))
}

/// Fails with a clear message unless `value` (when given) is a number from `lo` to `hi`.
fn require_range(option: &str, value: Option<f64>, lo: f64, hi: f64) -> Result<()> {
    match value {
        Some(v) if !(v.is_finite() && (lo..=hi).contains(&v)) => {
            bail!("{option} must be between {lo} and {hi} (got {v})")
        }
        _ => Ok(()),
    }
}

/// Reads the value of `--x-labels`: `auto`, `numbers`, or the short or long name of a column in the
/// sheet that holds the Y column of the graph's first curve.
fn x_label_source(project: &Project, graph: WindowId, text: &str) -> Result<TickLabelSource> {
    let name = text.trim();
    if name.eq_ignore_ascii_case("auto") {
        return Ok(TickLabelSource::Auto);
    }
    if name.eq_ignore_ascii_case("numbers") {
        return Ok(TickLabelSource::Numbers);
    }
    let first = project
        .graph(graph)
        .and_then(|g| g.layers.first())
        .and_then(|l| l.plots.first())
        .ok_or_else(|| anyhow!("--x-labels {name}: the graph has no curve whose sheet holds the column"))?;
    let (_, sheet, _) = project
        .locate(first.y)
        .ok_or_else(|| anyhow!("--x-labels {name}: the first curve's column is missing from the project"))?;
    match sheet.column_by_name(name) {
        Some(c) => Ok(TickLabelSource::Column { column: c.id }),
        None => {
            let have: Vec<&str> = sheet.columns.iter().map(|c| c.short_name.as_str()).collect();
            bail!(
                "--x-labels: no column named '{name}' in sheet '{}' (columns: {}); use auto, numbers or a column name",
                sheet.name,
                have.join(", ")
            )
        }
    }
}

/// The stack mode asked for with `--stack` or `--waterfall`, checked (`--offsets` is applied
/// separately because it also sets offsets).
fn stack_option(s: &Style) -> Result<Option<Stack>> {
    if let Some(text) = &s.stack {
        return parse_stack(text).map(Some);
    }
    if s.waterfall.is_empty() {
        return Ok(None);
    }
    let [dx, dy] = s.waterfall[..] else {
        bail!("--waterfall needs two numbers, DX,DY in percent (got {} number(s))", s.waterfall.len());
    };
    for v in [dx, dy] {
        if !(v.is_finite() && (-100.0..=100.0).contains(&v)) {
            bail!("--waterfall takes percentages from -100 to 100 (got {v})");
        }
    }
    Ok(Some(Stack::Waterfall { dx_percent: dx, dy_percent: dy }))
}

/// Reads the value of `--stack`: `none`, `cumulative`, `auto`, `auto:GAP` or `step:STEP`.
pub fn parse_stack(text: &str) -> Result<Stack> {
    let t = text.trim().to_ascii_lowercase();
    let number = |v: &str| v.trim().parse::<f64>().ok().filter(|v| v.is_finite());
    if t == "none" {
        return Ok(Stack::None);
    }
    if t == "cumulative" {
        return Ok(Stack::Cumulative);
    }
    if t == "auto" {
        return Ok(STACK_AUTO_DEFAULT);
    }
    if let Some(gap) = t.strip_prefix("auto:") {
        return match number(gap) {
            Some(g) if g >= 0.0 => Ok(Stack::Auto { gap_percent: g }),
            _ => bail!("--stack auto:GAP needs a gap in percent that is a number of at least 0 (got '{gap}')"),
        };
    }
    if let Some(step) = t.strip_prefix("step:") {
        return match number(step) {
            Some(v) => Ok(Stack::Constant { step: v }),
            None => bail!("--stack step:STEP needs a step that is a number (got '{step}')"),
        };
    }
    bail!("--stack must be none, cumulative, auto, auto:GAP or step:STEP (got '{text}')")
}

/// The Y columns that have a place of their own in a layer's stack, in plot order: every plotted
/// column once, except curves that follow another one (a fitted curve drawn over its data).
/// `--offsets` gives its values to these, so a fit curve does not take one.
fn stack_members(layer: &argos_core::graph::Layer) -> Vec<ColumnId> {
    let mut out: Vec<ColumnId> = Vec::new();
    for p in &layer.plots {
        if layer.follows(p.y).is_none() && !out.contains(&p.y) {
            out.push(p.y);
        }
    }
    out
}

/// Refuses stack options that do not fit the graph: `--offsets` or `--waterfall` on a graph of
/// several panels (`panels` is the number of panels the options act on), more `--offsets` than
/// the first layer has curves, and a waterfall in a graph with a right Y axis (a waterfall is drawn
/// only for a layer on its own).
fn check_stack_fits(g: &Graph, s: &Style, panels: usize) -> Result<()> {
    if panels > 1 && (!s.offsets.is_empty() || !s.waterfall.is_empty()) {
        bail!("--offsets and --waterfall work on a graph of one panel; this graph has {panels} panels");
    }
    let plots = g.layers.first().map_or(0, |l| stack_members(l).len());
    if s.offsets.len() > plots {
        bail!("--offsets gives {} values but the graph has {} curve(s)", s.offsets.len(), plots);
    }
    if !s.waterfall.is_empty() && g.group(0).len() > 1 {
        bail!("--waterfall cannot be used on a graph with a right Y axis");
    }
    Ok(())
}

/// Line widths, colors, labels and `--no-legend` for the plots of the layers in `group`, counted
/// in legend order (layer by layer, plots in order).
fn style_plots(g: &mut Graph, group: &[usize], s: &Style, colors: &[Color], trends: &[TrendKind]) {
    let mut i = 0;
    for &li in group {
        let layer = &mut g.layers[li];
        if s.no_legend {
            layer.legend.visible = false;
        }
        let followers: Vec<bool> = layer.plots.iter().map(|p| layer.follows(p.y).is_some()).collect();
        for (k, plot) in layer.plots.iter_mut().enumerate() {
            // A fitted curve drawn over its data gets no trendline of its own.
            if !trends.is_empty() && !followers[k] {
                plot.decor.trendlines = trends
                    .iter()
                    .map(|&kind| {
                        let mut t = Trendline::new(kind);
                        t.show_equation = !s.no_trendline_label;
                        t.show_r2 = !s.no_trendline_label;
                        t
                    })
                    .collect();
            }
            if let Some(w) = s.line_width {
                plot.line = LineStyle { width_pt: w, ..plot.line.clone() };
            }
            if s.sort_x {
                plot.line.sort_x = true;
            }
            if let Some(c) = colors.get(i) {
                // A column plot's color is its fill; its outline keeps its own color.
                if !plot.kind.is_bar() {
                    plot.line.color = *c;
                }
                plot.symbol.color = *c;
            }
            if let Some(l) = s.labels.get(i) {
                plot.label = Some(l.clone());
            }
            i += 1;
        }
    }
}
pub fn template_from(name: Option<&str>, fallback: Template) -> Result<Template> {
    match name {
        None => Ok(fallback),
        Some(n) => Template::from_name(n).ok_or_else(|| {
            let names: Vec<&str> = Template::ALL.iter().map(Template::name).collect();
            anyhow!(
                "unknown template '{}'; choose one of: {} (or a user template saved with File > Save Template As)",
                n,
                names.join(", ")
            )
        }),
    }
}
/// The shape asked for with `--panels`.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum PanelShape {
    Stack,
    Grid { rows: usize, cols: usize },
}

/// Reads the value of `--panels`: `stack`, or ROWSxCOLUMNS such as `2x2`.
pub fn parse_panels(text: &str) -> Result<PanelShape> {
    let t = text.trim().to_ascii_lowercase();
    if t == "stack" {
        return Ok(PanelShape::Stack);
    }
    let bad = || anyhow!("--panels must be 'stack' or ROWSxCOLUMNS such as 2x2 (got '{text}')");
    let (r, c) = t.split_once('x').ok_or_else(bad)?;
    let rows: usize = r.trim().parse().map_err(|_| bad())?;
    let cols: usize = c.trim().parse().map_err(|_| bad())?;
    if rows == 0 || cols == 0 || rows.saturating_mul(cols) > MAX_PANELS {
        bail!("--panels {text}: rows x columns must be from 1 to {MAX_PANELS} panels (got {rows} x {cols})");
    }
    Ok(PanelShape::Grid { rows, cols })
}

/// The curves of each panel, before `--per-panel`, and the legend text of the curves that need
/// one (several files: the file name).
///
/// With several files, each file is one group (its `-y` or default columns), or with `--panel-y`
/// each group takes the named columns of every file. With one input, each plotted Y column (`-y`
/// or the default columns) is a group, or `--panel-y` names the columns of each group.
fn panel_groups(
    project: &Project,
    template: Template,
    p: &PanelsSpec,
    a: &PlotSpec,
) -> Result<(Vec<Vec<ColumnId>>, Vec<(ColumnId, String)>)> {
    let split = |spec: &String| -> Vec<String> { spec.split(',').map(|n| n.trim().to_string()).collect() };
    let mut labels = Vec::new();
    if a.overlay {
        let books = overlay_book_ids(project, a);
        let mut sheets = Vec::new();
        for &book in &books {
            sheets.push((book, pick_sheet(project, book, a.sheet.as_deref())?));
        }
        let mut groups = Vec::new();
        if p.panel_y.is_empty() {
            for &(book, sheet) in &sheets {
                let ys = if a.y.is_empty() {
                    project.default_plot_columns(book, sheet, template)
                } else {
                    named_columns(project, book, sheet, &a.y)?
                };
                labels.extend(ys.iter().copied().zip(overlay_labels(project, book, &ys)));
                groups.push(ys);
            }
        } else {
            for spec in &p.panel_y {
                let mut group = Vec::new();
                for &(book, sheet) in &sheets {
                    let ys = named_columns(project, book, sheet, &split(spec))?;
                    labels.extend(ys.iter().copied().zip(overlay_labels(project, book, &ys)));
                    group.extend(ys);
                }
                groups.push(group);
            }
        }
        return Ok((groups, labels));
    }
    let book = pick_book(project, a.book.as_deref())?;
    let sheet = pick_sheet(project, book, a.sheet.as_deref())?;
    if !p.panel_y.is_empty() {
        let groups =
            p.panel_y.iter().map(|spec| named_columns(project, book, sheet, &split(spec))).collect::<Result<_>>()?;
        return Ok((groups, labels));
    }
    let ys = if a.y.is_empty() {
        project.default_plot_columns(book, sheet, template)
    } else {
        named_columns(project, book, sheet, &a.y)?
    };
    Ok((ys.into_iter().map(|y| vec![y]).collect(), labels))
}

/// Puts the curves of `groups`, in order, into panels of `--per-panel` curves each.
fn regroup(groups: Vec<Vec<ColumnId>>, per_panel: &[usize]) -> Result<Vec<Vec<ColumnId>>> {
    if per_panel.is_empty() {
        return Ok(groups);
    }
    if per_panel.contains(&0) {
        bail!("--per-panel counts must be 1 or more");
    }
    let curves: Vec<ColumnId> = groups.into_iter().flatten().collect();
    let sum: usize = per_panel.iter().sum();
    if sum != curves.len() {
        bail!("--per-panel counts add up to {sum} but there are {} curves", curves.len());
    }
    let mut rest = &curves[..];
    Ok(per_panel
        .iter()
        .map(|&n| {
            let (head, tail) = rest.split_at(n);
            rest = tail;
            head.to_vec()
        })
        .collect())
}

/// The layout of `--panels` with the `--panel-*` options applied.
fn panel_layout(shape: PanelShape, panels: usize, template: Template, p: &PanelsSpec) -> Result<PanelLayout> {
    let mut layout = match shape {
        PanelShape::Stack => {
            if panels > MAX_PANELS {
                bail!("--panels stack can hold at most {MAX_PANELS} panels, but there are {panels} to stack");
            }
            PanelLayout::stack(panels)
        }
        PanelShape::Grid { rows, cols } => {
            PanelLayout::grid(rows, cols, &template.new_graph(WindowId(0), "").layers[0].frame)
        }
    };
    let check = |option: &str, v: f64, hi: f64| -> Result<f64> {
        if v.is_finite() && (0.0..=hi).contains(&v) {
            Ok(v)
        } else {
            bail!("{option} must be from 0 to {hi} percent of the page (got {v})")
        }
    };
    match p.gap[..] {
        [] => {}
        [both] => {
            layout.h_gap = check("--panel-gap", both, 50.0)?;
            layout.v_gap = layout.h_gap;
        }
        [h, v] => {
            layout.h_gap = check("--panel-gap", h, 50.0)?;
            layout.v_gap = check("--panel-gap", v, 50.0)?;
        }
        _ => bail!("--panel-gap takes one number, or two as H,V (got {} numbers)", p.gap.len()),
    }
    match p.margins[..] {
        [] => {}
        [l, r, t, b] => {
            layout.margin_left = check("--panel-margins", l, 90.0)?;
            layout.margin_right = check("--panel-margins", r, 90.0)?;
            layout.margin_top = check("--panel-margins", t, 90.0)?;
            layout.margin_bottom = check("--panel-margins", b, 90.0)?;
        }
        _ => bail!("--panel-margins takes four numbers, L,R,T,B (got {} numbers)", p.margins.len()),
    }
    if let Some(order) = p.order {
        layout.order = match order {
            PanelOrderSetting::BottomUp => PanelOrder::BottomUp,
            PanelOrderSetting::TopDown => PanelOrder::TopDown,
        };
    }
    if let Some(link) = p.link {
        (layout.link_x, layout.link_y) = match link {
            PanelLinkSetting::X => (true, false),
            PanelLinkSetting::Y => (false, true),
            PanelLinkSetting::Xy => (true, true),
            PanelLinkSetting::None => (false, false),
        };
    }
    Ok(layout)
}

/// One graph with several panels (`--panels`), graphing spec section 15.6.
fn panel_graph(project: &mut Project, template: Template, p: &PanelsSpec, a: &PlotSpec) -> Result<WindowId> {
    let shape = parse_panels(&p.shape)?;
    if template.multi_y().is_some()
        || matches!(
            template,
            Template::DoubleY
                | Template::Waterfall
                | Template::WaterfallY
                | Template::WaterfallZ
                | Template::Lollipop
                | Template::LineSeries
                | Template::StackedHistograms
        )
    {
        bail!("the {} template cannot be used with --panels; choose another template", template.name());
    }
    let (groups, labels) = panel_groups(project, template, p, a)?;
    if groups.iter().all(|g| g.is_empty()) {
        bail!("there are no numeric Y columns to plot");
    }
    if !matches!(template, Template::Pareto | Template::StackedHistograms) {
        let all: Vec<ColumnId> = groups.iter().flatten().copied().collect();
        require_numbers(project, &all)?;
    }
    let groups = regroup(groups, &p.per_panel)?;
    let layout = panel_layout(shape, groups.len(), template, p)?;
    let graph = project.plot_panels(template, &groups, &layout)?;
    if let Some(g) = project.graph_mut(graph) {
        for plot in g.layers.iter_mut().flat_map(|l| l.plots.iter_mut()) {
            if let Some((_, label)) = labels.iter().find(|(c, _)| *c == plot.y) {
                plot.label = Some(label.clone());
            }
        }
    }
    Ok(graph)
}

/// The Y columns of one sheet for the left and the right axis.
///
/// With `--y2`, the right axis gets those columns and the left axis the `-y` columns (or the
/// default columns without the `--y2` ones). With the double-y template and no `--y2`, the
/// columns (`-y`, or every numeric Y column) alternate: 1st, 3rd, ... left; 2nd, 4th, ... right.
/// Otherwise every column is on the left axis.
fn axis_columns(
    project: &Project,
    book: WindowId,
    sheet: usize,
    template: Template,
    a: &PlotSpec,
) -> Result<(Vec<ColumnId>, Vec<ColumnId>)> {
    let named = |names: &[String]| named_columns(project, book, sheet, names);
    if a.y2.is_empty() {
        let ys = if a.y.is_empty() { project.default_plot_columns(book, sheet, template) } else { named(&a.y)? };
        if template == Template::DoubleY {
            return Ok(alternate(&ys));
        }
        return Ok((ys, Vec::new()));
    }
    let right = named(&a.y2)?;
    let left = if a.y.is_empty() {
        let mut ys = project.default_plot_columns(book, sheet, template);
        ys.retain(|c| !right.contains(c));
        ys
    } else {
        named(&a.y)?
    };
    if left.iter().any(|c| right.contains(c)) {
        bail!("a column cannot be on both axes; a column named with --y2 must not be named with -y");
    }
    Ok((left, right))
}

/// Splits columns as Origin's Double-Y command does: 1st, 3rd, ... left; 2nd, 4th, ... right.
fn alternate(ys: &[ColumnId]) -> (Vec<ColumnId>, Vec<ColumnId>) {
    (ys.iter().step_by(2).copied().collect(), ys.iter().skip(1).step_by(2).copied().collect())
}

/// A plot needs at least one of its columns to hold numbers (T806): without one it would be
/// drawn as empty axes, and the command would report success. No columns pass the check.
fn require_numbers(project: &Project, ys: &[ColumnId]) -> Result<()> {
    let has_numbers = |id: &ColumnId| project.numeric(*id).is_some_and(|v| v.iter().any(|x| x.is_finite()));
    if ys.is_empty() || ys.iter().any(has_numbers) {
        return Ok(());
    }
    let mut names: Vec<String> =
        ys.iter().take(5).filter_map(|id| project.column(*id)).map(|c| format!("'{}'", c.display_name())).collect();
    if ys.len() > 5 {
        names.push("...".to_string());
    }
    let list = names.join(", ");
    if ys.len() == 1 {
        bail!("the column {list} has no numbers to plot");
    }
    bail!("the columns {list} have no numbers to plot")
}

/// A double-Y graph needs a curve for each axis.
fn require_two_axes(left: &[ColumnId], right: &[ColumnId]) -> Result<()> {
    if left.is_empty() || right.is_empty() {
        bail!(
            "a double-Y graph needs at least two Y columns, one for each axis (left: {}, right: {})",
            left.len(),
            right.len()
        );
    }
    Ok(())
}

/// The legend text of each column of one file in an overlay: the file name, plus the column when
/// the file gives several curves.
fn overlay_labels(project: &Project, book: WindowId, columns: &[ColumnId]) -> Vec<String> {
    let file = project.workbook(book).map(|b| b.title_for_graph()).unwrap_or_default();
    columns
        .iter()
        .map(|y| {
            let column = project
                .column(*y)
                .map(|c| c.comments.lines().next().filter(|l| !l.is_empty()).unwrap_or(c.display_name()).to_string());
            match (columns.len(), column) {
                (1, _) | (_, None) => file.clone(),
                (_, Some(c)) => format!("{file} {c}"),
            }
        })
        .collect()
}

/// One graph with the chosen (or default) Y columns of every imported file.
/// Legend entries name the file, plus the column when a file gives several curves.
/// With `--y2` (or the double-y template) each file's columns are split between the axes as for a
/// single file, and the right axis lists its curves after the left axis' curves.
/// The workbooks an overlay draws: the ones named in `overlay_books`, else all.
fn overlay_book_ids(project: &Project, a: &PlotSpec) -> Vec<WindowId> {
    project
        .workbooks()
        .filter(|b| a.overlay_books.is_empty() || a.overlay_books.iter().any(|n| n.eq_ignore_ascii_case(&b.name)))
        .map(|b| b.id)
        .collect()
}

fn overlay_files(project: &mut Project, template: Template, a: &PlotSpec) -> Result<WindowId> {
    let books = overlay_book_ids(project, a);
    let (mut left, mut right) = (Vec::new(), Vec::new());
    let (mut left_labels, mut right_labels) = (Vec::new(), Vec::new());
    for book in books {
        let sheet = pick_sheet(project, book, a.sheet.as_deref())?;
        let (l, r) = axis_columns(project, book, sheet, template, a)?;
        // Labels are made over the file's columns together, so that a file with one curve per
        // axis still names the column.
        let all: Vec<ColumnId> = l.iter().chain(&r).copied().collect();
        let labels = overlay_labels(project, book, &all);
        left_labels.extend_from_slice(&labels[..l.len()]);
        right_labels.extend_from_slice(&labels[l.len()..]);
        left.extend(l);
        right.extend(r);
    }
    if left.is_empty() && right.is_empty() {
        bail!("there are no numeric Y columns to plot");
    }
    if !matches!(template, Template::Pareto | Template::StackedHistograms) {
        let all: Vec<ColumnId> = left.iter().chain(&right).copied().collect();
        require_numbers(project, &all)?;
    }
    let two_axes = !a.y2.is_empty() || template == Template::DoubleY;
    let graph = if two_axes {
        require_two_axes(&left, &right)?;
        project.plot_columns_double_y(template, &left, &right)?
    } else {
        project.plot_columns(template, &left)?
    };
    if let Some(g) = project.graph_mut(graph) {
        let right_layer = g.right_y_member(0);
        let mut set = |layer: Option<usize>, labels: Vec<String>| {
            if let Some(layer) = layer.and_then(|i| g.layers.get_mut(i)) {
                for (plot, label) in layer.plots.iter_mut().zip(labels) {
                    plot.label = Some(label);
                }
            }
        };
        set(Some(0), left_labels);
        set(right_layer.filter(|_| two_axes), right_labels);
    }
    Ok(graph)
}

#[cfg(test)]
mod pie_tests {
    use super::*;
    use argos_core::{ColumnData, Designation, Project};

    /// Rows 1 to 4 with the values 3, 5, 2, 7 in column B; `mask` masks one row (0-based) and hides it.
    fn pie_project(mask: Option<usize>) -> Project {
        let mut p = Project::new();
        let book = p.add_workbook("data");
        p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0, 3.0, 4.0])).unwrap();
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![3.0, 5.0, 2.0, 7.0])).unwrap();
        if let Some(r) = mask {
            p.column_mut(y).unwrap().mask.insert(r);
            p.hide_masked = true;
        }
        p
    }

    fn spec(explode: Vec<usize>) -> PlotSpec {
        PlotSpec {
            template: Some("pie".into()),
            y: vec!["B".into()],
            style: Style { pie_explode: explode, ..Default::default() },
            ..Default::default()
        }
    }

    #[test]
    fn an_exploded_row_that_is_masked_away_is_refused_and_a_slice_is_not() {
        let mut p = pie_project(Some(1));
        let err = build_graph(&mut p, &spec(vec![2]), Template::Pie).unwrap_err();
        assert!(err.to_string().contains("row 2 is not a slice"), "{err}");
        let mut p = pie_project(Some(1));
        assert!(build_graph(&mut p, &spec(vec![3]), Template::Pie).is_ok());
        let mut p = pie_project(None);
        assert!(build_graph(&mut p, &spec(vec![2]), Template::Pie).is_ok());
    }
}

#[cfg(test)]
mod scatter_matrix_fit_tests {
    use super::*;
    use argos_core::{ColumnData, Designation, Project};

    /// An X column and two Y columns of five rows, for a 2 x 2 scatter matrix.
    fn matrix_project() -> Project {
        let mut p = Project::new();
        let book = p.add_workbook("data");
        p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0, 3.0, 4.0, 5.0])).unwrap();
        p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![2.0, 4.1, 5.9, 8.2, 9.9])).unwrap();
        p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![5.0, 3.0, 4.0, 1.0, 2.0])).unwrap();
        p
    }

    fn spec(style: Style) -> PlotSpec {
        PlotSpec {
            template: Some("scatter-matrix".into()),
            y: vec!["B".into(), "C".into()],
            style,
            ..Default::default()
        }
    }

    #[test]
    fn explicit_false_r_switches_need_no_matrix_fit() {
        let style = Style { matrix_r: Some(false), matrix_adj_r2: Some(false), ..Default::default() };
        let mut p = matrix_project();
        assert!(build_graph(&mut p, &spec(style), Template::ScatterMatrix).is_ok());
    }

    #[test]
    fn fit_labels_are_sized_for_the_page_that_width_and_height_ask_for() {
        // The font and the top of the Y range of cell (0, 1), and the page, of a matrix with both values written.
        let cell = |width: Option<f64>, height: Option<f64>| {
            let mut p = matrix_project();
            let style = Style {
                matrix_fit: Some(true),
                matrix_r: Some(true),
                matrix_adj_r2: Some(true),
                width,
                height,
                ..Default::default()
            };
            let g = build_graph(&mut p, &spec(style), Template::ScatterMatrix).unwrap();
            let g = p.graph(g).unwrap();
            let l = &g.layers[1];
            (l.legend.font.size_pt, l.y_axis.max.unwrap(), g.page.width_pt, g.page.height_pt, l.frame.width)
        };
        let usual = cell(None, None);
        let small = cell(Some(5.0), Some(4.0));
        assert_eq!((small.2, small.3), (360.0, 288.0));
        // The longest line, 22 characters of 0.6 em, fits the cell between margins of 6 pt (the drawn cell is
        // no wider than its frame).
        assert!(22.0 * 0.6 * small.0 <= small.4 * 360.0 - 12.0 + 1e-9, "font {} pt", small.0);
        assert!(small.0 < usual.0, "a smaller page has a smaller label: {} and {}", small.0, usual.0);
        // One side alone counts too: a lower page needs a larger share of the range for the same lines.
        let low = cell(None, Some(4.0));
        assert_eq!((low.2, low.3), (usual.2, 288.0));
        assert!(low.1 > usual.1, "the room above the data: {} and {}", low.1, usual.1);
    }

    #[test]
    fn fit_labels_are_sized_for_the_cells_as_drawn_beside_long_tick_labels() {
        // Tick labels such as 1234570 take so much of a 5 x 4 in page that the left column's cells are drawn
        // narrower than they are stored; the label must fit the drawn cell.
        let mut p = Project::new();
        let book = p.add_workbook("data");
        for slope in [1.0, -2.0, 0.5] {
            let v = (0..30).map(|i| 1234567.0 + slope * i as f64 + ((i * 7) % 5) as f64).collect();
            p.add_column(book, 0, Designation::Y, ColumnData::numeric(v)).unwrap();
        }
        let style = Style {
            matrix_fit: Some(true),
            matrix_r: Some(true),
            matrix_adj_r2: Some(true),
            width: Some(5.0),
            height: Some(4.0),
            ..Default::default()
        };
        let s = PlotSpec { y: vec!["A".into(), "B".into(), "C".into()], ..spec(style) };
        let g = build_graph(&mut p, &s, Template::ScatterMatrix).unwrap();
        let drawn = argos_plot::layout_geometry(&p, g).unwrap();
        let graph = p.graph(g).unwrap();
        // Cells (1, 0) and (2, 0): the left column off the diagonal.
        for k in [3, 6] {
            let (l, width) = (&graph.layers[k], drawn[k].frame.w);
            let stored = l.frame.width * graph.page.width_pt;
            assert!(width < stored - 1.0, "cell {k} is drawn narrower than stored: {width} and {stored} pt");
            let size = l.legend.font.size_pt;
            assert!(22.0 * 0.6 * size <= width - 12.0 + 1e-6, "cell {k}: font {size} pt in {width} pt");
        }
    }

    #[test]
    fn a_true_r_switch_without_matrix_fit_is_refused() {
        let style = Style { matrix_r: Some(true), ..Default::default() };
        let mut p = matrix_project();
        let err = build_graph(&mut p, &spec(style), Template::ScatterMatrix).unwrap_err();
        assert!(err.to_string().contains("need --matrix-fit"), "{err}");
    }

    #[test]
    fn the_matrix_options_are_named_in_the_refusal_for_another_template() {
        let mut p = matrix_project();
        let s = PlotSpec {
            template: Some("scatter".into()),
            y: vec!["B".into()],
            style: Style { matrix_fit: Some(true), ..Default::default() },
            ..Default::default()
        };
        let err = build_graph(&mut p, &s, Template::Scatter).unwrap_err();
        let text = err.to_string();
        assert!(text.contains("--matrix-fit") && text.contains("need -t scatter-matrix"), "{text}");
    }

    #[test]
    fn the_ellipse_level_is_set_on_every_off_diagonal_cell_and_refused_outside_0_to_100() {
        let mut p = matrix_project();
        let style = Style { matrix_ellipse: Some(90.0), ..Default::default() };
        let g = build_graph(&mut p, &spec(style), Template::ScatterMatrix).unwrap();
        let graph = p.graph(g).unwrap();
        let levels: Vec<f64> =
            graph.layers.iter().flat_map(|l| &l.plots).filter_map(|pl| pl.decor.ellipse).map(|e| e.level).collect();
        let off = graph.layers.iter().filter(|l| !l.plots.is_empty()).count();
        assert_eq!(levels.len(), off, "one ellipse in every off-diagonal cell");
        assert!(off > 0);
        assert!(levels.iter().all(|&l| (l - 0.9).abs() < 1e-12));
        for bad in [0.0, 100.0] {
            let style = Style { matrix_ellipse: Some(bad), ..Default::default() };
            let err = build_graph(&mut matrix_project(), &spec(style), Template::ScatterMatrix).unwrap_err();
            assert!(err.to_string().contains("above 0 and below 100 percent"), "{err}");
        }
    }
}
