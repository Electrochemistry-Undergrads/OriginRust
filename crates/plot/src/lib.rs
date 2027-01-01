//! Turns an Argos graph plus the project's column data into figures.
//!
//! The graph is laid out once into a scene (lines, polygons and positioned
//! text in points, see the `scene` module) and the scene is written as SVG.
//! PNG is that SVG rasterised, PDF is that SVG converted, and the screen
//! shows the same raster, so a figure looks the same everywhere. The rules
//! are in `docs/spec/figure-rendering.md`.
//!
//! The functions to start with are [`render_svg`], [`render_png`],
//! [`render_pdf`], [`export_file`] and, for an interactive view,
//! [`render_raster`] together with [`layout_geometry`].

mod axis_offset;
mod axis_title_format;
mod axis_title_refs;
mod brackets;
mod break_cut;
mod dash;
mod data;
mod ellipse;
mod emf;
mod eps;
mod field;
mod layout_render;
pub use field::{ContourLevel, contour_columns, contour_lines, contour_scale_range, field_cells, is_contour_layer};
pub use layout_render::{
    layout_item_aspect, layout_picture_raster, layout_shape_svg, layout_shown_text, layout_table_svg, layout_text_svg,
    picture_emf, render_layout_emf, render_layout_image, render_layout_item, render_layout_item_on_screen,
    render_layout_raster, render_layout_svg,
};
pub use plots::color_map_range;
mod color_scale;
mod fill;
mod fonts;
mod hexbin;
mod histogram;
#[cfg(test)]
mod histogram_tests;
pub mod hit;
pub mod latex;
mod layer_scale;
mod layout;
mod legend;
pub use legend::{LegendPlots, legend_plot_refs, legend_refs, legend_split_title, substitute_plot_names};
mod legend_anchor;
mod legend_translation;
mod margin;
pub mod markup;
mod multipage;
mod parallel;
mod pie;
pub use pie::PIE_THICKNESS_3D_SHOWN;
mod plots;
mod polar;
mod psd;
mod raster;
pub mod region;
mod ridgeline;
mod rug;
pub mod scene;
mod shapes;
mod sheet;
mod worksheet_font;
pub use worksheet_font::{WorksheetFont, worksheet_font};
mod slope;
mod straight_line;
pub use slope::{NOT_USABLE as SLOPE_NOT_USABLE, check_point as slope_check_point};
mod box_plot;
mod kde2d;
mod marginal_plot;
mod piper_plot;
mod qc_plot;
pub mod smith;
mod space3d;
pub use space3d::{space3d_box_edges, space3d_scales, space3d_titles};
mod chord;
mod network;
mod sankey;
mod stack;
mod stock_plot;
mod sunburst;
mod svg;
mod symbol_gaps;
mod table;
mod ternary;
mod text;
pub mod ticks;
mod ticks_scales;
mod treemap;
pub(crate) mod trend;
mod upset;
mod vector;
mod vector_plot;
mod violin;
mod wind_rose;

#[cfg(test)]
mod axis_title_designation_tests;
#[cfg(test)]
mod axis_title_format_tests;
#[cfg(test)]
mod axis_title_literal_tests;
#[cfg(test)]
mod axis_title_qualified_auto_tests;
#[cfg(test)]
mod axis_title_qualified_tests;
#[cfg(test)]
mod box_form_tests;
#[cfg(test)]
mod column_scatter_tests;
#[cfg(test)]
mod cumulative_range_tests;
#[cfg(test)]
mod dash_tests;
#[cfg(test)]
mod data_range_tests;
#[cfg(test)]
mod detail_tests;
#[cfg(test)]
mod ellipse_tests;
#[cfg(test)]
mod explorer_rescale_tests;
#[cfg(test)]
mod export_tests;
#[cfg(test)]
mod field_tests;
#[cfg(test)]
mod fill_inclusive_tests;
#[cfg(test)]
mod fill_sideline_tests;
#[cfg(test)]
mod grouped_tests;
#[cfg(test)]
mod hexbin_tests;
#[cfg(test)]
mod imported_look_tests;
#[cfg(test)]
mod label_frame_tests;
#[cfg(test)]
mod label_whiteout_tests;
#[cfg(test)]
mod layer_scale_tests;
#[cfg(test)]
mod layer_visibility_tests;
#[cfg(test)]
mod layers_tests;
#[cfg(test)]
mod legend_option_tests;
#[cfg(test)]
mod legend_pattern_tests;
#[cfg(test)]
mod legend_tests;
#[cfg(test)]
mod lollipop_tests;
#[cfg(test)]
mod margin_tests;
#[cfg(test)]
mod marginal_plot_tests;
#[cfg(test)]
mod multi_y_legend_tests;
#[cfg(test)]
mod multi_y_tests;
#[cfg(test)]
mod multipage_tests;
#[cfg(test)]
mod named_parameter_tests;
#[cfg(test)]
mod offset_axis_tests;
#[cfg(test)]
mod offset_multiplier_tests;
#[cfg(test)]
mod parallel_tests;
#[cfg(test)]
mod ridgeline_tests;
#[cfg(test)]
mod rug_tests;
#[cfg(test)]
mod sampling_tests;
#[cfg(test)]
mod skip_tests;
#[cfg(test)]
mod slope_tests;
#[cfg(test)]
mod sort_x_tests;
#[cfg(test)]
mod stock_plot_tests;
#[cfg(test)]
mod straight_line_tests;
#[cfg(test)]
mod sunburst_tests;
#[cfg(test)]
mod symbol_gap_tests;
#[cfg(test)]
mod symbol_line_order_tests;
#[cfg(test)]
mod symbol_shape_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod text_color_tests;
#[cfg(test)]
mod text_decoration_tests;
#[cfg(test)]
mod text_font_tests;
#[cfg(test)]
mod text_fraction_tests;
#[cfg(test)]
mod text_prime_tests;
#[cfg(test)]
mod text_rgb_tests;
#[cfg(test)]
mod text_script_pair_tests;
#[cfg(test)]
mod title_source_color_tests;
#[cfg(test)]
mod treemap_tests;
#[cfg(test)]
mod trend_tests;
#[cfg(test)]
mod user_template_tests;
#[cfg(test)]
mod vector_plot_tests;
#[cfg(test)]
mod violin_scale_tests;
#[cfg(test)]
mod violin_tests;
#[cfg(test)]
mod wind_rose_tests;
#[cfg(test)]
mod zoom_tests;

pub use eps::EpsOutput;
pub use fonts::{FALLBACK_FAMILIES, FixedMetrics, SystemFonts, TextLineMetrics, TextMeasurer};
pub use kde2d::{EXACT_POINTS_MAX as KDE2D_EXACT_POINTS_MAX, kde2d_density, kde2d_matrix};
pub use margin::{DEFAULT_BORDER_PT, ExportLayout, Margin, drawn_bounds};
pub use raster::{ColorDepth, RasterOptions, TiffCompression};
pub use sheet::{
    SheetImageSettings, SheetImageSize, SheetPages, render_sheet_emf_pages, render_sheet_pdf, render_sheet_raster,
    sheet_image_bytes, sheet_image_bytes_with, sheet_image_pdf, sheet_image_png, sheet_image_size, sheet_image_svg,
    sheet_page_breaks, sheet_pages, sheet_picture_size, sheet_selection_image_bytes, sheet_selection_image_size,
};

use argos_core::graph::ScaleKind;
use argos_core::{Project, WindowId};
use std::path::{Path, PathBuf};

/// Why a figure could not be produced.
#[derive(Debug, thiserror::Error)]
pub enum PlotError {
    /// The project has no graph with this id.
    #[error("there is no graph with id {0:?} in the project")]
    NoSuchGraph(WindowId),
    /// The graph has no layer with this index.
    #[error("the graph has no layer {0}")]
    NoSuchLayer(usize),
    /// The scene could not be written as SVG.
    #[error("could not build the SVG: {0}")]
    Svg(String),
    /// Rasterising or encoding the PNG failed.
    #[error("could not make the image: {0}")]
    Png(String),
    /// Converting to PDF failed.
    #[error("could not make the PDF: {0}")]
    Pdf(String),
    /// Encoding the TIFF failed.
    #[error("could not make the TIFF: {0}")]
    Tiff(String),
    /// Encoding a JPEG, BMP or GIF failed.
    #[error("could not make the image: {0}")]
    Image(String),
    /// The export size is not usable (not positive, or far from the page size).
    #[error("{0}")]
    Size(String),
    /// Reading or writing a file failed.
    #[error("cannot write '{path}': {source}")]
    Io {
        /// The file that was being written.
        path: PathBuf,
        /// The operating system's error.
        #[source]
        source: std::io::Error,
    },
    /// The file name has an unsupported figure extension.
    #[error(
        "cannot export to '.{0}' files; use .svg, .png, .tif, .jpg, .bmp, .gif, .tga, .pcx, .psd, .pdf, .eps or .emf"
    )]
    UnknownFormat(String),
}

/// The unit of an export size in Origin's export settings (spec graphing.md 9.3).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum SizeUnit {
    #[default]
    Inch,
    Cm,
    /// Pixels of the raster export: inches x DPI.
    Pixel,
    /// Percent of the page size (100 is the size the page has).
    PageRatio,
}

impl SizeUnit {
    /// A length of `v` in this unit as inches. `dpi` is the pixel resolution; `area_in` is the
    /// width (or height) of the exported area in inches that 100 % stands for.
    pub fn to_inches(self, v: f64, dpi: f64, area_in: f64) -> f64 {
        match self {
            SizeUnit::Inch => v,
            SizeUnit::Cm => v / 2.54,
            SizeUnit::Pixel => v / dpi,
            SizeUnit::PageRatio => v / 100.0 * area_in,
        }
    }

    /// The inverse of [`SizeUnit::to_inches`].
    pub fn from_inches(self, inches: f64, dpi: f64, area_in: f64) -> f64 {
        match self {
            SizeUnit::Inch => inches,
            SizeUnit::Cm => inches * 2.54,
            SizeUnit::Pixel => inches * dpi,
            SizeUnit::PageRatio => inches / area_in * 100.0,
        }
    }

    /// Parses `in`, `cm`, `px` or `%` (also the words inch, pixel, percent, ratio).
    pub fn parse(s: &str) -> Option<SizeUnit> {
        match s.trim().to_ascii_lowercase().as_str() {
            "in" | "inch" | "inches" => Some(SizeUnit::Inch),
            "cm" => Some(SizeUnit::Cm),
            "px" | "pixel" | "pixels" => Some(SizeUnit::Pixel),
            "%" | "percent" | "ratio" | "page-ratio" => Some(SizeUnit::PageRatio),
            _ => None,
        }
    }
}

/// The size of an exported figure, that of the exported area (the page, or less with a margin
/// mode other than page). With neither width nor height the figure has the size of that area.
/// With one of them the whole figure is scaled to it, text and lines included, as Origin's export
/// size does with "keep aspect ratio"; with both, it is scaled to fit inside both.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct ExportSize {
    /// Width in inches.
    pub width_in: Option<f64>,
    /// Height in inches.
    pub height_in: Option<f64>,
    /// Scale factor against the area at its own size (1.0 is 100 %); wins over width and height.
    pub ratio: Option<f64>,
}

impl ExportSize {
    /// A size given in `unit`. `dpi` turns pixels into inches. A page ratio is a percentage and
    /// rescales by width or by height alike, the aspect ratio being kept; width wins.
    pub fn from_unit(width: Option<f64>, height: Option<f64>, unit: SizeUnit, dpi: f64) -> ExportSize {
        let conv = |v: f64| match unit {
            SizeUnit::Inch => v,
            SizeUnit::Cm => v / 2.54,
            SizeUnit::Pixel => v / dpi,
            SizeUnit::PageRatio => v,
        };
        if unit == SizeUnit::PageRatio {
            return ExportSize { ratio: width.or(height).map(|p| p / 100.0), ..ExportSize::default() };
        }
        ExportSize { width_in: width.map(conv), height_in: height.map(conv), ratio: None }
    }

    /// The factor by which an area of `page_w` x `page_h` points is scaled.
    pub fn scale(&self, page_w: f64, page_h: f64) -> Result<f64, PlotError> {
        let mut scale: Option<f64> = self.ratio;
        if let Some(r) = self.ratio
            && !(r.is_finite() && r > 0.0)
        {
            return Err(PlotError::Size(format!("the page ratio must be a positive percentage, not {} %", r * 100.0)));
        }
        let (width, height) = if self.ratio.is_some() { (None, None) } else { (self.width_in, self.height_in) };
        for (want, have, what) in [(width, page_w, "width"), (height, page_h, "height")] {
            let Some(inches) = want else { continue };
            if !(inches.is_finite() && inches > 0.0) {
                return Err(PlotError::Size(format!("the export {what} must be a positive length, not {inches} in")));
            }
            let s = inches * 72.0 / have;
            scale = Some(scale.map_or(s, |t: f64| t.min(s)));
        }
        let s = scale.unwrap_or(1.0);
        if !(0.01..=100.0).contains(&s) {
            return Err(PlotError::Size(format!(
                "an export size of {:.3} x {:.3} in is too far from the page size ({:.2} x {:.2} in)",
                page_w * s / 72.0,
                page_h * s / 72.0,
                page_w / 72.0,
                page_h / 72.0
            )));
        }
        Ok(s)
    }
}

/// A rectangle in page points; `(x, y)` is the top-left corner, y grows downwards.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// Where one layer's frame is on the page and how data maps into it.
/// The GUI uses this for read-outs, zooming and hit testing.
#[derive(Clone, Debug, PartialEq)]
pub struct LayerGeometry {
    /// The rectangle the axes are drawn on and data is mapped into, in page points.
    pub frame: Rect,
    /// The rectangle data is clipped to. It is `frame`, except in a waterfall, where `frame` is
    /// the smaller front frame and later curves are drawn moved into the rest of this rectangle.
    pub clip: Rect,
    /// The resolved X axis.
    pub x: ticks::ResolvedAxis,
    /// The resolved Y axis.
    pub y: ticks::ResolvedAxis,
    /// The circle of a polar layer. Then `x` is the angle axis (degrees) and `y` the radius axis,
    /// and the data are placed on the circle (graphing spec section 14.18).
    pub polar: Option<polar::PolarMap>,
    /// The triangle of a ternary layer. Then the data are the normalised X and Y fractions of the
    /// rows (graphing spec section 14.20).
    pub ternary: Option<ternary::TernaryMap>,
    /// The page's "Connect line across Axis Break": lines are drawn through the bands of axis breaks
    /// instead of being cut there (graphing spec 3.6).
    pub connect_across_breaks: bool,
    /// The page's "Connect line across Missing Data": rows with a missing X or Y value do not break a
    /// connecting line (graphing spec 18.7b).
    pub connect_across_missing: bool,
}

impl LayerGeometry {
    /// The fraction of the circle's radius at which radius value `r` stands in a polar layer. With the
    /// centre at zero (Origin's default for polar graphs) it is `|r|` over the upper limit, so the lower
    /// limit leaves a hole round the centre; otherwise the lower limit is the centre.
    pub(crate) fn radius_unit(&self, r: f64) -> f64 {
        match &self.polar {
            Some(map) if map.zero_centred && self.y.scale == ScaleKind::Linear && self.y.max > 0.0 => {
                map.hole + (1.0 - map.hole) * r.abs() / self.y.max
            }
            _ => self.y.to_unit(r),
        }
    }

    /// Page position (points) of a data point. Values that cannot be placed
    /// (non-positive on a log axis) give NaN.
    pub fn data_to_page(&self, x: f64, y: f64) -> (f64, f64) {
        if let Some(map) = &self.polar {
            // A negative radius of a polar graph is drawn on the opposite side of the centre.
            let (theta, r) = if map.zero_centred && y < 0.0 { (x + map.circle / 2.0, -y) } else { (x, y) };
            return map.point(theta, self.radius_unit(r));
        }
        if let Some(map) = &self.ternary {
            return map.point(x, y);
        }
        let f = self.frame;
        (f.x + self.x.to_unit(x) * f.w, f.y + (1.0 - self.y.to_unit(y)) * f.h)
    }

    /// Data value under a page position (points). Inverse of [`LayerGeometry::data_to_page`].
    pub fn page_to_data(&self, px: f64, py: f64) -> (f64, f64) {
        if let Some(map) = &self.polar {
            let (theta, u) = map.angle_and_unit(px, py);
            let r = if map.zero_centred && self.y.scale == ScaleKind::Linear {
                (u - map.hole).max(0.0) / (1.0 - map.hole) * self.y.max
            } else {
                self.y.from_unit(u)
            };
            return (theta, r);
        }
        if let Some(map) = &self.ternary {
            return map.fractions(px, py);
        }
        let f = self.frame;
        (self.x.from_unit((px - f.x) / f.w), self.y.from_unit(1.0 - (py - f.y) / f.h))
    }

    /// Like [`LayerGeometry::data_to_page`], but `None` when the point is not
    /// finite or cannot be placed. Used to break lines at gaps.
    pub(crate) fn checked_data_to_page(&self, x: f64, y: f64) -> Option<(f64, f64)> {
        let p = self.data_to_page(x, y);
        if let Some(map) = &self.polar {
            // A radius outside the axis range is not drawn (it would leave the circle or cross the
            // centre; with the centre at zero the hole below the lower limit stays empty too).
            let inside = if map.zero_centred && self.y.scale == ScaleKind::Linear {
                (self.y.min - 1e-9..=self.y.max + 1e-9).contains(&y.abs())
            } else {
                (-1e-9..=1.0 + 1e-9).contains(&self.y.to_unit(y))
            };
            if !inside {
                return None;
            }
        }
        (x.is_finite() && y.is_finite() && p.0.is_finite() && p.1.is_finite()).then_some(p)
    }
}

/// An image as straight (non-premultiplied) RGBA8, rows from the top.
#[derive(Clone, Debug, PartialEq)]
pub struct Raster {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// `width * height * 4` bytes: red, green, blue, alpha per pixel.
    pub rgba: Vec<u8>,
}

/// Frame rectangles and resolved axes of every layer of a graph, in layer order. A layer linked
/// to another one has its frame placed relative to its parent's (the same frame for the right Y
/// axis of a double-Y graph, its own place for a panel of a stack) and, when its X scale is
/// linked, its parent's X axis.
/// Centres the region rectangle of each zoom layer (T112, `Layer::zoom`) of `graph` on the first point of the
/// root layer's first plot, on the root's resolved axes, as Origin places it when it makes the graph. Graphs
/// without zoom layers are left as they are.
pub fn place_zoom_regions(project: &mut Project, graph: WindowId) {
    let Some(g) = project.graph(graph) else { return };
    let regions: Vec<usize> = g.layers.iter().filter_map(|l| l.zoom).collect();
    if regions.is_empty() {
        return;
    }
    let Ok(geoms) = layout_geometry(project, graph) else { return };
    let pds = data::collect_graph(project, g);
    let first = pds
        .first()
        .and_then(|l| l.plots.first())
        .and_then(|pd| pd.rows().map(|r| (pd.x_at(r), pd.y_at(r))).find(|(x, y)| x.is_finite() && y.is_finite()));
    let (Some((x, y)), Some(geom)) = (first, geoms.first()) else { return };
    let (fx, fy) = (geom.x.to_unit(x), 1.0 - geom.y.to_unit(y));
    if !(fx.is_finite() && fy.is_finite()) {
        return;
    }
    let Some(g) = project.graph_mut(graph) else { return };
    for k in regions {
        if let Some(r) = g.layers[0].shapes.get_mut(k) {
            let (w, h) = ((r.x2 - r.x1).abs(), (r.y2 - r.y1).abs());
            r.x1 = fx - w / 2.0;
            r.x2 = fx + w / 2.0;
            r.y1 = fy - h / 2.0;
            r.y2 = fy + h / 2.0;
        }
    }
}

/// Fits the labels of a scatter matrix's fit lines (T313) to the cells as they are drawn: the frames are drawn smaller
/// than stored where the tick labels and titles would leave the page. For a matrix just made; without fit lines, or
/// when the graph cannot be laid out, nothing changes.
pub fn fit_scatter_matrix_labels(project: &mut Project, graph: WindowId) {
    let fitted =
        |g: &argos_core::graph::Graph| g.layers.iter().flat_map(|l| &l.plots).any(|p| !p.decor.trendlines.is_empty());
    if !project.graph(graph).is_some_and(fitted) {
        return;
    }
    // A new Y range can change the tick labels and with them the frames: a few rounds settle it.
    for _ in 0..3 {
        let Ok(geometry) = layout_geometry(project, graph) else { return };
        let cells: Vec<(f64, f64)> = geometry.iter().map(|l| (l.frame.w, l.frame.h)).collect();
        project.fit_scatter_matrix_labels(graph, &cells);
    }
}

pub fn layout_geometry(project: &Project, graph: WindowId) -> Result<Vec<LayerGeometry>, PlotError> {
    let styled = project.graph(graph).ok_or(PlotError::NoSuchGraph(graph))?.scaled_layer_elements();
    let g = styled.as_ref();
    let pds = data::collect_graph(project, g);
    Ok(layout::graph_geometry(project, g, &pds, SystemFonts::shared()))
}

/// The offsets `(x, y)`, in axis units, at which each plot of a layer is drawn, one pair per plot
/// in plot order (graphing spec section 13). They are `(0, 0)` unless the layer stacks its curves;
/// in automatic mode they are computed from the current data. The desktop app copies them into
/// the layer when the user switches to individual offsets, so that the picture does not jump.
pub fn stack_offsets(project: &Project, graph: WindowId, layer: usize) -> Result<Vec<(f64, f64)>, PlotError> {
    Ok(stack_places(project, graph, layer)?.into_iter().map(|p| (p.ox, p.oy)).collect())
}

/// Display multipliers, offsets and stack membership, in plot order. Reader tools and overlays
/// use these placements to follow the drawing while retaining the original worksheet values.
pub fn stack_places(
    project: &Project,
    graph: WindowId,
    layer: usize,
) -> Result<Vec<argos_core::stack::Place>, PlotError> {
    let g = project.graph(graph).ok_or(PlotError::NoSuchGraph(graph))?;
    let layer = g.layers.get(layer).ok_or(PlotError::NoSuchLayer(layer))?;
    Ok(stack::places(project, layer).0)
}

/// How far a plot of a waterfall layer is moved on the page from the front frame, `(dx, dy)` in
/// page points, for the plot placed by `place` in layer `layer` with geometry `geometry`. Member `k`
/// is drawn `k` shifts right of and above the front frame (spec 13.6); `(0, 0)` for every plot of a
/// layer that is not drawn as a waterfall. Add it to `LayerGeometry::data_to_page`.
pub fn waterfall_shift(
    project: &Project,
    graph: WindowId,
    layer: usize,
    place: &argos_core::stack::Place,
    geometry: &LayerGeometry,
) -> (f64, f64) {
    let Some((sx, sy)) = project.graph(graph).and_then(|g| stack::waterfall(g, layer)) else { return (0.0, 0.0) };
    let k = place.member.unwrap_or(0) as f64;
    (k * sx * geometry.frame.w, -k * sy * geometry.frame.h)
}

/// Renders a graph as SVG text, measuring text with the installed fonts.
pub fn render_svg(project: &Project, graph: WindowId) -> Result<String, PlotError> {
    render_svg_with(project, graph, SystemFonts::shared())
}

/// Renders a graph as SVG text with a chosen text measurer. With
/// [`FixedMetrics`] the output does not depend on installed fonts.
pub fn render_svg_with(project: &Project, graph: WindowId, measurer: &dyn TextMeasurer) -> Result<String, PlotError> {
    let scene = layout::build_scene(project, graph, measurer)?;
    Ok(svg::write_svg(&scene))
}

/// The raw title of an axis, including markup from column metadata when it is automatic.
/// Uses the same plot-kind and category rules as the graph renderer.
pub fn axis_title(project: &Project, graph: WindowId, layer: usize, vertical: bool) -> Result<String, PlotError> {
    let g = project.graph(graph).ok_or(PlotError::NoSuchGraph(graph))?;
    let l = g.layers.get(layer).ok_or(PlotError::NoSuchLayer(layer))?;
    let axis = if vertical { &l.y_axis } else { &l.x_axis };
    Ok(axis.title.clone().unwrap_or_else(|| {
        let plots = data::collect_layer(project, g, layer);
        match layout::side_title_source(project, l, axis, &plots.plots, vertical) {
            layout::TitleSource::Column(c) => c.axis_title(),
            layout::TitleSource::Text(s) => s,
        }
    }))
}

/// The text of the legend of layer `layer`, without its title: its own text when it has one, otherwise the
/// automatic text with one `\l(n) %(n)` line per plot the legend lists (see
/// [`argos_core::graph::Legend::text`]). `Legend::titled` puts the title on top.
pub fn legend_text(project: &Project, graph: WindowId, layer: usize) -> Result<String, PlotError> {
    let g = project.graph(graph).ok_or(PlotError::NoSuchGraph(graph))?;
    let l = g.layers.get(layer).ok_or(PlotError::NoSuchLayer(layer))?;
    Ok(l.legend.text.clone().unwrap_or(legend_automatic_text(project, graph, layer)?))
}

/// The automatic text of the legend of layer `layer`, which "Refresh legend" goes back to.
pub fn legend_automatic_text(project: &Project, graph: WindowId, layer: usize) -> Result<String, PlotError> {
    let g = project.graph(graph).ok_or(PlotError::NoSuchGraph(graph))?;
    let l = g.layers.get(layer).ok_or(PlotError::NoSuchLayer(layer))?;
    let plots = std::cell::RefCell::new(Vec::new());
    let ids = g.legend_ids_by_slot(layer, |j| {
        let member = &g.layers[j];
        let data = data::collect_layer(project, g, j);
        plots.borrow_mut().extend(data.plots.iter().map(|p| p.plot));
        legend::plot_slots(member, &data.plots, l.legend.stock_multi_y)
    });
    Ok(l.legend.drawn_text(project, layer, &ids, &plots.into_inner()))
}

/// The scene of a graph, with the pickable objects that [`hit::hit_test`] looks at, measured
/// with the installed fonts. Draw it with [`render_scene_raster`].
pub fn graph_scene(project: &Project, graph: WindowId) -> Result<scene::Scene, PlotError> {
    layout::build_scene(project, graph, SystemFonts::shared())
}

/// Scene for a graph window, with master annotations controlled by its View switch.
pub fn graph_screen_scene(project: &Project, graph: WindowId) -> Result<scene::Scene, PlotError> {
    let g = project.graph(graph).ok_or(PlotError::NoSuchGraph(graph))?;
    let master = if g.page.style.master_items_on_screen { project.master_graph_for(g) } else { None };
    Ok(layout::build_scene_with_master(project, g, master, SystemFonts::shared()))
}

#[cfg(test)]
#[test]
fn master_annotations_stay_behind_the_graph_and_follow_the_screen_switch() {
    use argos_core::graph::{Font, TextLabel};
    use argos_core::template::Template;

    let mut project = Project::new();
    let target = project.add_graph(Template::Line);
    let master = project.add_graph(Template::Line);
    project.rename_window(master, "Master").unwrap();
    let source = &mut project.graph_mut(master).unwrap().layers[0];
    source.x_axis.title = Some("Master axis title".into());
    source.labels.push(TextLabel::new("Shared label", 0.3, 0.4, Font::new("Arial", 12.0)));
    let hidden = graph_screen_scene(&project, target).unwrap();
    let output = graph_scene(&project, target).unwrap();
    assert!(!svg::write_svg(&hidden).contains("Shared label"));
    let svg = svg::write_svg(&output);
    assert!(svg.find("Shared label").unwrap() < svg.find("class=\"plots\"").unwrap());
    assert!(!svg.contains("Master axis title"));
    assert_eq!(output.layers[0].objects, hidden.layers[0].objects);

    project.graph_mut(target).unwrap().page.style.master_items_on_screen = true;
    assert_eq!(graph_screen_scene(&project, target).unwrap(), output);
    project.graph_mut(target).unwrap().page.height_pt *= 2.0;
    let stretched = graph_screen_scene(&project, target).unwrap();
    assert_eq!(stretched.layers[0].grid, output.layers[0].grid);
    assert_eq!(stretched, graph_scene(&project, target).unwrap());
}

/// The box Origin's Fit Page to Layers fits the page to (graphing spec 15.7d), as `(x, y, width,
/// height)` in page points: the frames of the layers and the boxes of the page's objects (legends,
/// text labels, drawn shapes and slope annotations), but not the tick labels or axis titles, as
/// measured in Origin 2016. `None` when the graph has no layer.
pub fn fit_content_bounds(project: &Project, graph: WindowId) -> Result<Option<(f64, f64, f64, f64)>, PlotError> {
    use scene::ObjectKind;
    let g = project.graph(graph).ok_or(PlotError::NoSuchGraph(graph))?;
    let scene = graph_scene(project, graph)?;
    let (pw, ph) = (g.page.width_pt, g.page.height_pt);
    let mut boxes: Vec<(f64, f64, f64, f64)> = (0..g.layers.len())
        .map(|i| {
            let f = g.page_frame(i);
            (f.left * pw, f.top * ph, (f.left + f.width) * pw, (f.top + f.height) * ph)
        })
        .collect();
    for layer in &scene.layers {
        for o in &layer.objects {
            if matches!(
                o.kind,
                ObjectKind::Legend
                    | ObjectKind::Label(_)
                    | ObjectKind::TrendlineLabel { .. }
                    | ObjectKind::Shape(_)
                    | ObjectKind::Slope(_)
                    | ObjectKind::StraightLine(_)
                    | ObjectKind::Scale(_)
            ) && o.bounds.w.is_finite()
                && o.bounds.h.is_finite()
            {
                boxes.push((o.bounds.x, o.bounds.y, o.bounds.x + o.bounds.w, o.bounds.y + o.bounds.h));
            }
        }
    }
    let Some(first) = boxes.first().copied() else { return Ok(None) };
    let (x0, y0, x1, y1) = boxes.iter().fold(first, |a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)));
    Ok(Some((x0, y0, x1 - x0, y1 - y0)))
}

/// Renders a scene from [`graph_scene`] to pixels at `pixels_per_point` (1 = 72 dpi). The
/// picture is the same as [`render_raster`] of the graph the scene was made from.
pub fn render_scene_raster(scene: &scene::Scene, pixels_per_point: f64) -> Result<Raster, PlotError> {
    raster::rasterise(&svg::write_svg(scene), pixels_per_point, SystemFonts::shared())
}

/// Renders a region of a scene, including objects outside the graph page.
/// The region uses page points; drawing and fonts follow the normal scene renderer.
pub fn render_scene_raster_region(
    scene: &scene::Scene,
    region: Rect,
    pixels_per_point: f64,
) -> Result<Raster, PlotError> {
    if ![region.x, region.y, region.w, region.h, pixels_per_point].iter().all(|v| v.is_finite())
        || region.w <= 0.0
        || region.h <= 0.0
        || pixels_per_point <= 0.0
    {
        return Err(PlotError::Size("the scene region must be finite with positive size and pixel scale".into()));
    }
    raster::rasterise(&svg::write_svg_view(scene, region, 1.0), pixels_per_point, SystemFonts::shared())
}

/// [`render_scene_raster`] for Draft View: the same drawing with unsmoothed (crisp, not
/// anti-aliased) edges and text, as Origin's Draft View shows plain text (graphing spec 22.2).
pub fn render_scene_raster_draft(scene: &scene::Scene, pixels_per_point: f64) -> Result<Raster, PlotError> {
    let svg = svg::write_svg(scene).replacen("<svg ", "<svg text-rendering=\"optimizeSpeed\" ", 1);
    raster::rasterise(&svg, pixels_per_point, SystemFonts::shared())
}

/// Renders a graph to pixels at `pixels_per_point` (1 = 72 dpi), for showing on screen.
pub fn render_raster(project: &Project, graph: WindowId, pixels_per_point: f64) -> Result<Raster, PlotError> {
    let svg = render_svg(project, graph)?;
    raster::rasterise(&svg, pixels_per_point, SystemFonts::shared())
}

/// Renders a graph as an encoded PNG at `dpi` dots per inch; the resolution
/// is recorded in the file.
pub fn render_png(project: &Project, graph: WindowId, dpi: f64) -> Result<Vec<u8>, PlotError> {
    let svg = render_svg(project, graph)?;
    let r = raster::rasterise(&svg, dpi / 72.0, SystemFonts::shared())?;
    raster::encode_png(&r, dpi)
}

/// Renders a graph as a one-page PDF (vector, text kept as text).
pub fn render_pdf(project: &Project, graph: WindowId) -> Result<Vec<u8>, PlotError> {
    let svg = render_svg(project, graph)?;
    raster::to_pdf(&svg, SystemFonts::shared())
}

/// The project with `graph`'s page made the size of the paper it prints on, and that size. As
/// Origin 2016 prints a graph (graphing.md 19.4): every position on the page, a fraction of the
/// page, goes to the same fraction of the paper, stretched each way on its own, while text, lines
/// and symbols keep their size in points. The paper lies landscape for a page wider than tall
/// unless Page Setup says otherwise; its margins play no part.
pub fn graph_on_paper(project: &Project, graph: WindowId) -> Result<(Project, (f64, f64)), PlotError> {
    let g = project.graph(graph).ok_or(PlotError::NoSuchGraph(graph))?;
    let (w, h) = (g.page.width_pt, g.page.height_pt);
    if ![w, h].iter().all(|x| x.is_finite() && *x > 0.0) {
        return Err(PlotError::Size("invalid print page size".into()));
    }
    let paper = project.page_setup.paper_pt(w, h);
    let mut printed = project.clone();
    if let Some(g) = printed.graph_mut(graph) {
        g.resize_page(paper.0, paper.1, false);
    }
    Ok((printed, paper))
}

/// Renders the graph on the project's paper ([`graph_on_paper`]) as a vector PDF.
/// The paper is treated as fully printable, as in Print Preview.
pub fn render_print_pdf(project: &Project, graph: WindowId) -> Result<Vec<u8>, PlotError> {
    let svg = print_svg(project, graph)?;
    raster::to_pdf(&svg, SystemFonts::shared())
}

/// Renders several graphs into one PDF, one page per graph in the order given (Origin's
/// Export Graphs `multipage`, graphing.md 9.7). Each page is what [`export_bytes_with`] writes
/// as a one-page PDF of that graph with the same size and margin settings: the page is the
/// exported area of the graph, vector, with text kept as text. A graph may appear twice.
pub fn render_multipage_pdf(
    project: &Project,
    graphs: &[WindowId],
    size: ExportSize,
    layout: ExportLayout,
) -> Result<Vec<u8>, PlotError> {
    multipage::svgs_to_pdf(graphs.iter().map(|&g| export_svg(project, g, size, layout)), SystemFonts::shared())
}

/// [`render_multipage_pdf`] written to `path`.
pub fn export_multipage_pdf_file(
    project: &Project,
    graphs: &[WindowId],
    path: &Path,
    size: ExportSize,
    layout: ExportLayout,
) -> Result<(), PlotError> {
    let bytes = render_multipage_pdf(project, graphs, size, layout)?;
    std::fs::write(path, bytes).map_err(|source| PlotError::Io { path: path.to_path_buf(), source })
}

/// Several graphs on the project's paper, one sheet per graph, each placed by the saved Page
/// Setup as [`render_print_pdf`] places one graph.
pub fn render_print_multipage_pdf(project: &Project, graphs: &[WindowId]) -> Result<Vec<u8>, PlotError> {
    multipage::svgs_to_pdf(graphs.iter().map(|&g| print_svg(project, g)), SystemFonts::shared())
}

fn print_svg(project: &Project, graph: WindowId) -> Result<String, PlotError> {
    let (printed, _) = graph_on_paper(project, graph)?;
    render_svg(&printed, graph)
}

/// Renders a graph as Encapsulated PostScript (level 2): vector paths, text in the standard
/// Helvetica, Times or Courier fonts with ISO Latin-1 encoding, clipping per layer. PostScript
/// has no transparency, so translucent colours are blended onto the page background.
pub fn render_eps(project: &Project, graph: WindowId) -> Result<Vec<u8>, PlotError> {
    Ok(render_eps_with_warnings(project, graph)?.bytes)
}

/// [`render_eps`] together with the warnings about characters that had to be replaced.
pub fn render_eps_with_warnings(project: &Project, graph: WindowId) -> Result<EpsOutput, PlotError> {
    let scene = layout::build_scene(project, graph, SystemFonts::shared())?;
    Ok(eps::write_eps(&scene, 1.0))
}

/// Renders a graph as a Windows Enhanced Metafile (vector; text stays text in the graph's
/// font). The format has no transparency, so translucent colours are blended onto the page
/// background.
pub fn render_emf(project: &Project, graph: WindowId) -> Result<Vec<u8>, PlotError> {
    let fonts = SystemFonts::shared();
    let scene = layout::build_scene(project, graph, fonts)?;
    Ok(emf::write_emf(&scene, 1.0, fonts))
}

/// Renders a graph as an LZW-compressed RGB TIFF at `dpi` dots per inch; the resolution is
/// recorded in the file.
pub fn render_tiff(project: &Project, graph: WindowId, dpi: f64) -> Result<Vec<u8>, PlotError> {
    export_bytes(project, graph, "tif", dpi, ExportSize::default())
}

/// Writes a graph to `path`; the format follows the extension (`.svg`,
/// `.png`, `.tif`/`.tiff`, `.pdf`, `.eps` or `.emf`, any case). `dpi` applies to PNG and TIFF only.
pub fn export_file(project: &Project, graph: WindowId, path: &Path, dpi: f64) -> Result<(), PlotError> {
    export_file_sized(project, graph, path, dpi, ExportSize::default())
}

/// [`export_file`] with an export size other than the page size (see [`ExportSize`]).
pub fn export_file_sized(
    project: &Project,
    graph: WindowId,
    path: &Path,
    dpi: f64,
    size: ExportSize,
) -> Result<(), PlotError> {
    export_file_with(project, graph, path, dpi, size, ExportLayout::default())
}

/// [`export_file_sized`] with a margin mode (see [`ExportLayout`]).
pub fn export_file_with(
    project: &Project,
    graph: WindowId,
    path: &Path,
    dpi: f64,
    size: ExportSize,
    layout: ExportLayout,
) -> Result<(), PlotError> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let bytes = export_bytes_with(project, graph, &ext, dpi, size, layout)?;
    std::fs::write(path, bytes).map_err(|source| PlotError::Io { path: path.to_path_buf(), source })
}

/// The bytes of an exported figure in the format named by `ext` (`svg`, `png`, `tif`, `tiff`,
/// `pdf`, `eps`, `emf`).
pub fn export_bytes(
    project: &Project,
    graph: WindowId,
    ext: &str,
    dpi: f64,
    size: ExportSize,
) -> Result<Vec<u8>, PlotError> {
    export_bytes_with(project, graph, ext, dpi, size, ExportLayout::default())
}

/// The picture an export to a raster format would have, as straight RGBA pixels (what the
/// clipboard copy of a page needs).
pub fn export_raster(
    project: &Project,
    graph: WindowId,
    dpi: f64,
    size: ExportSize,
    layout: ExportLayout,
) -> Result<Raster, PlotError> {
    let fonts = SystemFonts::shared();
    let scene = layout::build_scene(project, graph, fonts)?;
    let view = layout.view(&scene, fonts, Some(dpi));
    let scale = size.scale(view.w, view.h)?;
    let svg = raster::hairlines(svg::write_svg_view(&scene, view, scale), 72.0 / (dpi * scale));
    raster::rasterise(&svg, dpi / 72.0, fonts)
}

/// The area of the page an export with `layout` shows, in page points (the page itself with
/// margin mode page). `raster_dpi` is the resolution of a raster export; it gives the border
/// width its unit.
pub fn export_area(
    project: &Project,
    graph: WindowId,
    layout: ExportLayout,
    raster_dpi: Option<f64>,
) -> Result<Rect, PlotError> {
    let scene = layout::build_scene(project, graph, SystemFonts::shared())?;
    Ok(layout.view(&scene, SystemFonts::shared(), raster_dpi))
}

/// [`export_bytes`] with a margin mode: the figure shows the area chosen by `layout` and `size`
/// is the size of that area.
pub fn export_bytes_with(
    project: &Project,
    graph: WindowId,
    ext: &str,
    dpi: f64,
    size: ExportSize,
    layout: ExportLayout,
) -> Result<Vec<u8>, PlotError> {
    export_bytes_opts(project, graph, ext, dpi, size, layout, &RasterOptions::default())
}

/// [`export_file_with`] with raster options (colour depth, TIFF compression, JPEG quality).
pub fn export_file_opts(
    project: &Project,
    graph: WindowId,
    path: &Path,
    dpi: f64,
    size: ExportSize,
    layout: ExportLayout,
    opts: &RasterOptions,
) -> Result<(), PlotError> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let bytes = export_bytes_opts(project, graph, &ext, dpi, size, layout, opts)?;
    std::fs::write(path, bytes).map_err(|source| PlotError::Io { path: path.to_path_buf(), source })
}

/// [`export_bytes_with`] with raster options.
pub fn export_bytes_opts(
    project: &Project,
    graph: WindowId,
    ext: &str,
    dpi: f64,
    size: ExportSize,
    layout: ExportLayout,
    opts: &RasterOptions,
) -> Result<Vec<u8>, PlotError> {
    let fonts = SystemFonts::shared();
    let scene = layout::build_scene(project, graph, fonts)?;
    let raster_dpi = raster::is_raster_ext(ext).then_some(dpi);
    let view = layout.view(&scene, fonts, raster_dpi);
    let scale = size.scale(view.w, view.h)?;
    if matches!(ext, "eps" | "emf") {
        return Ok(if ext == "eps" {
            eps::write_eps_view(&scene, scale, view).bytes
        } else {
            emf::write_emf_view(&scene, scale, fonts, view)
        });
    }
    let svg = svg::write_svg_view(&scene, view, scale);
    match ext {
        "svg" => Ok(svg.into_bytes()),
        e if raster::is_raster_ext(e) => {
            let max_side = (e == "psd").then_some(psd::MAX_DIMENSION);
            let svg = raster::hairlines(svg, 72.0 / (dpi * scale));
            let image = raster::rasterise_with_limit(&svg, dpi / 72.0, fonts, max_side)?;
            raster::encode_raster(&image, e, dpi, opts)
        }
        "pdf" => raster::to_pdf(&svg, fonts),
        _ => Err(PlotError::UnknownFormat(ext.to_string())),
    }
}

/// The SVG a vector export of `graph` draws (what `.svg` and `.pdf` export write).
fn export_svg(project: &Project, graph: WindowId, size: ExportSize, layout: ExportLayout) -> Result<String, PlotError> {
    let fonts = SystemFonts::shared();
    let scene = layout::build_scene(project, graph, fonts)?;
    let view = layout.view(&scene, fonts, None);
    let scale = size.scale(view.w, view.h)?;
    Ok(svg::write_svg_view(&scene, view, scale))
}
