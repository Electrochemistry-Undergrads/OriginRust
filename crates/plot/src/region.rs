//! The data points inside a drawn rectangle, ellipse or freeform Region (T355, T479; Origin 2024b's "extract data
//! from regions on a graph", not in Origin 2016, so the rules are Argos's own; graphing spec 17.12).
//!
//! A drawn object's corners are fractions of its layer's frame. A plot's point is inside when its place on the page
//! (through the layer's axis scales, so log and reciprocal axes and reversed limits count) falls inside the
//! rectangle, or inside the ellipse inscribed in it. Every plot of the layer is searched over the rows it shows;
//! rows with a missing X or Y are left out. Only what the layer draws is found: nothing outside the rectangle the data
//! is clipped to, inside an axis break or in a layer that is hidden or shows no data. Offsets of stacked plots are not
//! applied.

use crate::{LayerGeometry, PlotError, Rect, layout_geometry};
use argos_core::graph::{Graph, Layer, Plot, TickLabelSource};
use argos_core::shape::ShapeKind;
use argos_core::{Column, Project, WindowId};

/// The points of one plot inside the region.
#[derive(Debug, Clone, PartialEq)]
pub struct RegionPoints {
    /// The plot's index in the layer.
    pub plot: usize,
    /// The source rows (0-based) of the points, in row order.
    pub rows: Vec<usize>,
    pub x: Vec<f64>,
    pub y: Vec<f64>,
}

/// Whether the frame fraction `(u, v)` is inside a box with corners `(x1, y1)` and `(x2, y2)`, or the ellipse
/// inscribed in it.
fn inside(kind: ShapeKind, (x1, y1, x2, y2): (f64, f64, f64, f64), (u, v): (f64, f64)) -> bool {
    let (lo_x, hi_x, lo_y, hi_y) = (x1.min(x2), x1.max(x2), y1.min(y2), y1.max(y2));
    match kind {
        ShapeKind::Ellipse => {
            let (rx, ry) = ((hi_x - lo_x) / 2.0, (hi_y - lo_y) / 2.0);
            if rx <= 0.0 || ry <= 0.0 {
                return false;
            }
            let (dx, dy) = ((u - (lo_x + rx)) / rx, (v - (lo_y + ry)) / ry);
            dx * dx + dy * dy <= 1.0
        }
        _ => u >= lo_x && u <= hi_x && v >= lo_y && v <= hi_y,
    }
}

/// Whether the page point `(x, y)` is in the clip rectangle `r`; a point on its edge is, whatever the rounding.
fn in_clip(r: Rect, (x, y): (f64, f64)) -> bool {
    const EDGE: f64 = 1e-6;
    x >= r.x - EDGE && x <= r.x + r.w + EDGE && y >= r.y - EDGE && y <= r.y + r.h + EDGE
}

/// What a layer draws of its data, for the tools that find points by their place on the page.
pub struct DrawnArea<'a> {
    geom: &'a LayerGeometry,
    clip: Rect,
}

impl<'a> DrawnArea<'a> {
    /// The area of layer `layer` of `g`, whose geometry is `geom`. `None` when the layer draws no data point: it is
    /// hidden, or its Show Elements: Data is off.
    pub fn new(g: &Graph, layer: usize, geom: &'a LayerGeometry) -> Option<Self> {
        let l = g.layers.get(layer).filter(|l| !l.display.hidden && l.display.show_data)?;
        Some(DrawnArea { geom, clip: crate::layout::data_clip(l, &g.page, geom) })
    }

    /// Where the point `(x, y)` is drawn on the page, moved by `shift` (see [`crate::waterfall_shift`]). `None` when
    /// it is not drawn: inside an axis break, a value the scale does not have (0 on a log axis), or outside the clip.
    pub fn place(&self, (x, y): (f64, f64), shift: (f64, f64)) -> Option<(f64, f64)> {
        let (px, py) = self.geom.checked_data_to_page(x, y)?;
        let at = (px + shift.0, py + shift.1);
        in_clip(self.clip, at).then_some(at)
    }
}

/// The data points of every plot of layer `layer` inside drawn object `shape` of that layer (a rectangle or an
/// ellipse); plots without a point inside are left out. `None` for another kind of object or one that is missing.
pub fn points_in_shape(
    project: &Project,
    graph: WindowId,
    layer: usize,
    shape: usize,
) -> Result<Option<Vec<RegionPoints>>, PlotError> {
    points_in_shapes(project, graph, layer, &[shape])
}

/// Whether a drawn object marks a region: a rectangle, an ellipse or a freeform Region (T479).
pub fn is_region(kind: ShapeKind) -> bool {
    matches!(kind, ShapeKind::Rectangle | ShapeKind::Ellipse | ShapeKind::Region)
}

/// The drawn rectangles, ellipses and Regions of layer `layer` (T422), in drawing order.
pub fn region_shapes(project: &Project, graph: WindowId, layer: usize) -> Vec<usize> {
    let Some(l) = project.graph(graph).and_then(|g| g.layers.get(layer)) else { return Vec::new() };
    l.shapes.iter().enumerate().filter(|(_, s)| is_region(s.kind)).map(|(k, _)| k).collect()
}

/// The X values the first `rows` rows of plot `p` are drawn at, by the rules of `data::collect_with`: text X with the
/// tick labels Categories at the numbers of the categories, then the sampling interval of the Y column `y` (even
/// beside an X column), then the X column, then the row numbers.
fn drawn_x(project: &Project, layer: &Layer, p: &Plot, y: &Column, rows: usize) -> Vec<f64> {
    let x = p.x.and_then(|id| project.column(id));
    if layer.x_axis.tick_label_source == TickLabelSource::Categories
        && let Some(text) = x.filter(|c| !c.data.is_numeric())
    {
        return crate::data::category_places(text, rows);
    }
    if let Some(s) = &y.sampling {
        return s.values(rows);
    }
    match x.and_then(|c| c.numeric()) {
        Some(x) => x.to_vec(),
        None => (1..=rows).map(|i| i as f64).collect(),
    }
}

/// The data points inside any of the drawn objects `shapes` of layer `layer` (T422), each point once, in row order.
/// `None` when one of them is not a rectangle or an ellipse, or when there are none.
pub fn points_in_shapes(
    project: &Project,
    graph: WindowId,
    layer: usize,
    shapes: &[usize],
) -> Result<Option<Vec<RegionPoints>>, PlotError> {
    let g = project.graph(graph).ok_or(PlotError::NoSuchGraph(graph))?;
    let l = g.layers.get(layer).ok_or(PlotError::NoSuchLayer(layer))?;
    let regions: Option<Vec<&argos_core::shape::Shape>> =
        shapes.iter().map(|k| l.shapes.get(*k).filter(|s| is_region(s.kind))).collect();
    let Some(regions) = regions.filter(|r| !r.is_empty()) else {
        return Ok(None);
    };
    let geometry = layout_geometry(project, graph)?;
    let geom = geometry.get(layer).ok_or(PlotError::NoSuchLayer(layer))?;
    let f = geom.frame;
    if f.w <= 0.0 || f.h <= 0.0 {
        return Ok(Some(Vec::new()));
    }

    let Some(area) = DrawnArea::new(g, layer, geom) else { return Ok(Some(Vec::new())) };

    let mut out = Vec::new();
    for (k, p) in l.plots.iter().enumerate() {
        // Only what the plot shows (T422): a hidden plot is not searched, and neither are the rows a sheet filter,
        // the slicer or the Set As Begin / Set As End of the Y column leave out.
        if !p.visible {
            continue;
        }
        let Some(col) = project.column(p.y) else { continue };
        let Some(ys) = col.numeric() else { continue };
        let xs = drawn_x(project, l, p, col, ys.len());
        let (start, end) = argos_core::stack::row_range(p, xs.len().min(ys.len()));
        let (start, end) = col.data_range.map_or((start, end), |r| r.clip(start, end));
        let filters = project.plot_row_filters(p);
        let slicer = g.slicer_filter_in(project, layer, k, p.y);
        let mut found = RegionPoints { plot: k, rows: Vec::new(), x: Vec::new(), y: Vec::new() };
        for r in start..end {
            if !filters.iter().all(|f| f.passes(r)) || slicer.is_some_and(|f| !f.passes(r)) {
                continue;
            }
            let (x, y) = (xs[r], ys[r]);
            if !(x.is_finite() && y.is_finite()) {
                continue;
            }
            let Some((px, py)) = area.place((x, y), (0.0, 0.0)) else { continue };
            let at = ((px - f.x) / f.w, (py - f.y) / f.h);
            let within = |s: &&argos_core::shape::Shape| match s.kind {
                ShapeKind::Region => s.outline_contains(at),
                kind => inside(kind, (s.x1, s.y1, s.x2, s.y2), at),
            };
            if regions.iter().any(within) {
                found.rows.push(r);
                found.x.push(x);
                found.y.push(y);
            }
        }
        if !found.rows.is_empty() {
            out.push(found);
        }
    }
    Ok(Some(out))
}

/// The X value at which each row of plot `plot` is drawn, before the offsets of a stacked layer: the numbers of the
/// categories, the sampling interval of the Y column, the X column or the row numbers. `None` when the Y column holds
/// no numbers. For tools that pick points by their place on the screen (the Cluster gadget, T146).
pub fn plot_drawn_x(project: &Project, layer: &Layer, plot: &Plot) -> Option<Vec<f64>> {
    let y = project.column(plot.y)?;
    Some(drawn_x(project, layer, plot, y, y.numeric()?.len()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use argos_core::graph::ScaleKind;
    use argos_core::shape::Shape;
    use argos_core::template::Template;
    use argos_core::{ColumnData, Designation};

    #[test]
    fn a_freeform_region_takes_the_points_inside_its_outline() {
        // T479: an outline below the frame line v = u - 0.05 (frame fractions, v down) holds the points of y = x
        // up to x = 5: the point k sits at (k / 10, 1 - k / 10).
        let (mut p, g) = project();
        let tri = Shape::region(&[(-0.01, -0.06), (-0.01, 1.01), (1.01, 1.01), (1.01, 0.96)]).unwrap();
        p.graph_mut(g).unwrap().layers[0].shapes.push(tri);
        assert_eq!(region_shapes(&p, g, 0), [0]);
        let found = points_in_shape(&p, g, 0, 0).unwrap().unwrap();
        assert_eq!(found[0].x, [0.0, 1.0, 2.0, 3.0, 4.0, 5.0]);
    }

    /// y = x for x = 0..10, axes 0..10 on both sides.
    fn project() -> (Project, WindowId) {
        let mut p = Project::new();
        let b = p.add_workbook("d");
        let v: Vec<f64> = (0..=10).map(f64::from).collect();
        p.add_column(b, 0, Designation::X, ColumnData::numeric(v.clone())).unwrap();
        let y = p.add_column(b, 0, Designation::Y, ColumnData::numeric(v)).unwrap();
        let g = p.add_graph(Template::Scatter);
        p.add_plot(g, 0, y).unwrap();
        let l = &mut p.graph_mut(g).unwrap().layers[0];
        (l.x_axis.min, l.x_axis.max, l.y_axis.min, l.y_axis.max) = (Some(0.0), Some(10.0), Some(0.0), Some(10.0));
        (p, g)
    }

    fn add(p: &mut Project, g: WindowId, kind: ShapeKind, c: (f64, f64, f64, f64)) -> usize {
        let l = &mut p.graph_mut(g).unwrap().layers[0];
        l.shapes.push(Shape::new(kind, (c.0, c.1), (c.2, c.3)));
        l.shapes.len() - 1
    }

    #[test]
    fn a_rectangle_takes_the_points_inside_it_through_the_axes() {
        let (mut p, g) = project();
        // Fractions: x 0.25..0.65 is data 2.5..6.5; y from the top 0.3..0.8 is data 7..2.
        let r = add(&mut p, g, ShapeKind::Rectangle, (0.65, 0.8, 0.25, 0.3));
        let found = points_in_shape(&p, g, 0, r).unwrap().unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].rows, [3, 4, 5, 6]);
        assert_eq!(found[0].y, [3.0, 4.0, 5.0, 6.0]);
        // On a log X axis the same box covers other data.
        p.graph_mut(g).unwrap().layers[0].x_axis.scale = ScaleKind::Log10;
        p.graph_mut(g).unwrap().layers[0].x_axis.min = Some(1.0);
        let found = points_in_shape(&p, g, 0, r).unwrap().unwrap();
        assert!(found[0].rows != [3, 4, 5, 6], "{:?}", found[0].rows);
    }

    #[test]
    fn a_region_searches_only_the_rows_the_plot_shows() {
        // T422: a hidden plot, a row a worksheet filter hides and rows outside Set As Begin / End are not found.
        let (mut p, g) = project();
        let whole = add(&mut p, g, ShapeKind::Rectangle, (0.0, 0.0, 1.0, 1.0));
        assert_eq!(points_in_shape(&p, g, 0, whole).unwrap().unwrap()[0].rows, (0..=10).collect::<Vec<_>>());
        // Set As Begin 2 and End 5 of the Y column: rows 2 to 5, both included.
        let y = p.graph(g).unwrap().layers[0].plots[0].y;
        p.column_mut(y).unwrap().data_range = Some(argos_core::data_range::DataRange { begin: 2, end: Some(5) });
        assert_eq!(points_in_shape(&p, g, 0, whole).unwrap().unwrap()[0].rows, [2, 3, 4, 5]);
        p.column_mut(y).unwrap().data_range = None;
        // A worksheet filter that hides x < 3 leaves rows 3 to 10.
        let book = p.locate(y).unwrap().0.id;
        p.set_row_filter(book, 0, "col(A) >= 3").unwrap();
        assert_eq!(points_in_shape(&p, g, 0, whole).unwrap().unwrap()[0].rows, (3..=10).collect::<Vec<_>>());
        p.set_row_filter(book, 0, "col(A) >= 0").unwrap();
        // A hidden plot is not searched at all.
        p.graph_mut(g).unwrap().layers[0].plots[0].visible = false;
        assert_eq!(points_in_shape(&p, g, 0, whole).unwrap(), Some(Vec::new()));
    }

    /// The rows of the first plot found in shape `k`.
    fn rows_in(p: &Project, g: WindowId, k: usize) -> Vec<usize> {
        points_in_shape(p, g, 0, k).unwrap().unwrap().first().map_or(Vec::new(), |f| f.rows.clone())
    }

    #[test]
    fn points_clipped_at_the_frame_are_not_found() {
        let (mut p, g) = project();
        // The box begins in the middle of the frame and ends right of it. X axis 0 to 5: the points 6 and 7 are in the
        // box but not drawn; 5 stands on the frame.
        let r = add(&mut p, g, ShapeKind::Rectangle, (0.5, 0.0, 1.4, 1.0));
        p.graph_mut(g).unwrap().layers[0].x_axis.max = Some(5.0);
        assert_eq!(rows_in(&p, g, r), [3, 4, 5]);
        // Without the clip the data runs on to the edge of the page: 8 is in the box but off the page.
        let graph = p.graph_mut(g).unwrap();
        graph.layers[0].display.clip_data = false;
        graph.layers[0].x_axis.max = Some(6.0);
        assert_eq!(rows_in(&p, g, r), [3, 4, 5, 6, 7]);
    }

    #[test]
    fn points_without_a_place_on_an_axis_are_not_found() {
        let (mut p, g) = project();
        let r = add(&mut p, g, ShapeKind::Rectangle, (-0.5, -0.5, 1.5, 1.5));
        // A break from 3.5 to 6.5 hides the points 4, 5 and 6.
        p.graph_mut(g).unwrap().layers[0].x_axis.axis_breaks = vec![argos_core::graph::AxisBreak::new(3.5, 6.5)];
        assert_eq!(rows_in(&p, g, r), [0, 1, 2, 3, 7, 8, 9, 10]);
        // On a log axis from 2 the points 0 (no logarithm) and 1 (left of the frame) are not drawn.
        let x = &mut p.graph_mut(g).unwrap().layers[0].x_axis;
        (x.axis_breaks, x.scale, x.min) = (Vec::new(), ScaleKind::Log10, Some(2.0));
        assert_eq!(rows_in(&p, g, r), (2..=10).collect::<Vec<_>>());
    }

    #[test]
    fn a_layer_that_draws_no_data_has_no_points_in_a_region() {
        let (mut p, g) = project();
        let r = add(&mut p, g, ShapeKind::Rectangle, (0.0, 0.0, 1.0, 1.0));
        p.graph_mut(g).unwrap().layers[0].display.show_data = false;
        assert!(rows_in(&p, g, r).is_empty(), "Show Elements: Data is off");
        let display = &mut p.graph_mut(g).unwrap().layers[0].display;
        (display.show_data, display.hidden) = (true, true);
        assert!(rows_in(&p, g, r).is_empty(), "the layer is hidden");
    }

    #[test]
    fn skip_points_thins_the_symbols_but_not_the_points_found() {
        let (mut p, g) = project();
        let r = add(&mut p, g, ShapeKind::Rectangle, (0.25, 0.0, 0.65, 1.0));
        p.graph_mut(g).unwrap().layers[0].plots[0].symbol.every = 3;
        assert_eq!(rows_in(&p, g, r), [3, 4, 5, 6]);
    }

    #[test]
    fn a_sampled_column_is_searched_at_the_x_it_is_drawn_at() {
        // 100 values from X = 0 in steps of 0.1, beside an X column 1, 2, 3, ... that the drawing does not use.
        let mut p = Project::new();
        let b = p.add_workbook("d");
        p.add_column(b, 0, Designation::X, ColumnData::numeric((1..=100).map(f64::from).collect())).unwrap();
        let y = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![5.0; 100])).unwrap();
        let g = p.add_graph(Template::Line);
        p.add_plot(g, 0, y).unwrap();
        assert!(p.graph(g).unwrap().layers[0].plots[0].x.is_some());
        p.column_mut(y).unwrap().sampling = Some(argos_core::sampling::SamplingInterval {
            x0: 0.0,
            inc: 0.1,
            long_name: String::new(),
            units: String::new(),
        });
        let l = &mut p.graph_mut(g).unwrap().layers[0];
        (l.x_axis.min, l.x_axis.max, l.y_axis.min, l.y_axis.max) = (Some(0.0), Some(10.0), Some(0.0), Some(10.0));
        // X 1.95 to 3.05 over the full height.
        let r = add(&mut p, g, ShapeKind::Rectangle, (0.195, 0.0, 0.305, 1.0));
        let rows = |p: &Project| points_in_shape(p, g, 0, r).unwrap().unwrap()[0].rows.clone();
        assert_eq!(rows(&p), (20..=30).collect::<Vec<_>>());
        // The same for a plot without an X column.
        p.graph_mut(g).unwrap().layers[0].plots[0].x = None;
        assert_eq!(rows(&p), (20..=30).collect::<Vec<_>>());
    }

    #[test]
    fn repeated_text_x_is_searched_at_its_categories() {
        // a, b, a, b with the tick labels Categories is drawn at 1, 2, 1, 2.
        let mut p = Project::new();
        let b = p.add_workbook("d");
        let text = ["a", "b", "a", "b"].map(String::from).to_vec();
        p.add_column(b, 0, Designation::X, ColumnData::text(text)).unwrap();
        let y = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![5.0; 4])).unwrap();
        let g = p.add_graph(Template::Line);
        p.add_plot(g, 0, y).unwrap();
        let l = &mut p.graph_mut(g).unwrap().layers[0];
        (l.x_axis.min, l.x_axis.max, l.y_axis.min, l.y_axis.max) = (Some(0.0), Some(10.0), Some(0.0), Some(10.0));
        // X 1.5 to 2.5 over the full height.
        let r = add(&mut p, g, ShapeKind::Rectangle, (0.15, 0.0, 0.25, 1.0));
        let rows = |p: &Project| points_in_shape(p, g, 0, r).unwrap().unwrap()[0].rows.clone();
        assert_eq!(rows(&p), [1], "without Categories the rows stand at their numbers");
        p.graph_mut(g).unwrap().layers[0].x_axis.tick_label_source = TickLabelSource::Categories;
        assert_eq!(rows(&p), [1, 3]);
    }

    #[test]
    fn an_ellipse_leaves_out_the_corners_and_lines_are_not_regions() {
        let (mut p, g) = project();
        // The box of data 0..10 x 0..10 (the whole frame): its ellipse leaves out the ends of y = x.
        let e = add(&mut p, g, ShapeKind::Ellipse, (0.0, 0.0, 1.0, 1.0));
        let found = points_in_shape(&p, g, 0, e).unwrap().unwrap();
        // On the diagonal the ellipse reaches |k - 5| <= 5 / sqrt 2.
        assert_eq!(found[0].rows, [2, 3, 4, 5, 6, 7, 8]);
        let line = add(&mut p, g, ShapeKind::Line, (0.0, 0.0, 1.0, 1.0));
        assert_eq!(points_in_shape(&p, g, 0, line).unwrap(), None);
        let empty = add(&mut p, g, ShapeKind::Rectangle, (0.9, 0.9, 0.95, 0.95));
        assert_eq!(points_in_shape(&p, g, 0, empty).unwrap(), Some(Vec::new()));
    }

    #[test]
    fn points_inside_any_of_several_regions_are_counted_once() {
        let (mut p, g) = project();
        let l = &mut p.graph_mut(g).unwrap().layers[0];
        // Two overlapping boxes around x = 2..4 and x = 3..6 (frame fractions of axes 0..10), and a line.
        l.shapes.push(Shape::new(ShapeKind::Rectangle, (0.15, 0.95), (0.45, 0.05)));
        l.shapes.push(Shape::new(ShapeKind::Line, (0.0, 0.0), (1.0, 1.0)));
        l.shapes.push(Shape::new(ShapeKind::Rectangle, (0.25, 0.95), (0.65, 0.05)));
        assert_eq!(region_shapes(&p, g, 0), [0, 2]);
        let one = points_in_shapes(&p, g, 0, &[0]).unwrap().unwrap();
        let both = points_in_shapes(&p, g, 0, &[0, 2]).unwrap().unwrap();
        assert_eq!(one[0].rows, [2, 3, 4]);
        assert_eq!(both[0].rows, [2, 3, 4, 5, 6], "the overlap once");
        assert!(points_in_shapes(&p, g, 0, &[0, 1]).unwrap().is_none(), "a line is not a region");
        assert!(points_in_shapes(&p, g, 0, &[]).unwrap().is_none());
    }
}
