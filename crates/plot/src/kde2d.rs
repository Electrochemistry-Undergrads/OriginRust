//! 2D kernel density plots (T116, T782; graphing spec 38): the bivariate Gaussian density of the plot's X and Y columns
//! (`argos_calc::kde2d`) as filled contours or as an image, a colour scale beside the frame, and the points of lowest
//! density on top. The levels and colours are those of the picture of OriginLab's page "2D Kernel Density".

use crate::LayerGeometry;
use crate::Rect;
use crate::data::PlotData;
use crate::field::{self, FieldGrid};
use crate::fonts::TextMeasurer;
use crate::scene::Item;
use argos_calc::kde2d::{Density2d, density_2d, density_at_points, lowest_densities};
use argos_core::graph::{
    ColorScale, FieldKind, FieldLevels, FieldPalette, FieldPlot, FieldSource, Font, Graph, LevelTable, LineStyle, Page,
    ScaleLabels, ScalePlace,
};
use argos_core::kde2d::{Kde2dPoints, Kde2dStyle};
use argos_core::matrix::MatrixSheet;
use argos_core::project::ProjectError;
use argos_core::{Color, Project, WindowId};

/// The colours of the lowest and the highest level, and the number of levels of a contour plot, five to a label of the
/// scale (read from Origin's published picture).
const LOWEST: (f64, f64, f64) = (246.0, 246.0, 252.0);
const HIGHEST: (f64, f64, f64) = (124.0, 121.0, 179.0);
const CONTOUR_LEVELS: usize = 40;
/// An image has enough levels to look continuous.
const IMAGE_LEVELS: usize = 256;
/// The labels of the colour scale, from bottom to top.
const SCALE_STEPS: usize = 8;
/// The distance of the colour scale from the frame and its width, in widths of the frame (the same picture).
const SCALE_GAP: f64 = 0.04;
const SCALE_WIDTH: f64 = 0.076;
const SCALE_FONT_PT: f64 = 12.0;
/// With more points than this the density at the points is always read from the grid: the exact sum would take seconds.
pub const EXACT_POINTS_MAX: usize = 10_000;

pub(crate) struct Kde2dData {
    pub d: Density2d,
    pub max: f64,
    /// The points to draw, with their rows.
    points: Vec<(f64, f64, usize)>,
}

impl Kde2dData {
    pub(crate) fn new(pd: &PlotData) -> Option<Kde2dData> {
        let mut rows: Vec<usize> = pd.rows().collect();
        rows.retain(|&r| pd.x_at(r).is_finite() && pd.y_at(r).is_finite());
        let xs: Vec<f64> = rows.iter().map(|&r| pd.x_at(r)).collect();
        let ys: Vec<f64> = rows.iter().map(|&r| pd.y_at(r)).collect();
        let style = pd.plot.decor.kde2d;
        let d = density_2d(&xs, &ys, &style.map_or_else(Default::default, |s| s.options())).ok()?;
        let max = d.z.iter().copied().fold(0.0, f64::max);
        let points = style.map_or_else(Vec::new, |s| {
            shown_points(&s, &d, &xs, &ys).into_iter().map(|i| (xs[i], ys[i], rows[i])).collect()
        });
        Some(Kde2dData { d, max, points })
    }

    /// The grid's span on X (`x`) or Y; the cells of an image reach half a step beyond it.
    pub(crate) fn extent(&self, x: bool, style: Option<&Kde2dStyle>) -> (f64, f64) {
        let v = if x { &self.d.x } else { &self.d.y };
        let half = if style.is_some_and(|s| s.kind == FieldKind::Cells) { (v[1] - v[0]) / 2.0 } else { 0.0 };
        (v[0] - half, v[v.len() - 1] + half)
    }

    /// The density as a contour or image plot. Grid points that a log axis cannot show have no value.
    fn field(&self, style: &Kde2dStyle, geom: &LayerGeometry) -> Option<(FieldPlot, FieldGrid)> {
        let table = level_table(style, self.max)?;
        let d = &self.d;
        let (nx, ny) = (d.x.len(), d.y.len());
        let shown = |i: usize, j: usize| {
            let p = geom.data_to_page(d.x[i], d.y[j]);
            p.0.is_finite() && p.1.is_finite()
        };
        let z = (0..nx * ny).map(|k| if shown(k % nx, k / nx) { d.z[k] } else { f64::NAN }).collect();
        let grid = FieldGrid {
            rows: ny,
            cols: nx,
            x_from: d.x[0],
            x_to: d.x[nx - 1],
            y_from: d.y[0],
            y_to: d.y[ny - 1],
            z,
            x_label: String::new(),
            y_label: String::new(),
            z_label: String::new(),
            cells: style.kind == FieldKind::Cells,
            mesh: None,
            wrapped: None,
        };
        let font = Font::new("Arial", SCALE_FONT_PT);
        let step = table.colors.len() / SCALE_STEPS;
        let field = FieldPlot {
            // Not read: the grid is here already.
            source: FieldSource::Cells { columns: Vec::new(), first_row: 0, end_row: 0, rows_along_x: false },
            kind: style.kind,
            fill: true,
            lines: false,
            labels: false,
            palette: FieldPalette::default(),
            levels: FieldLevels { min: None, max: None, major: 8, minor: 5 },
            line: LineStyle::solid(Color::BLACK, 0.5),
            label_font: font.clone(),
            scale: ColorScale {
                visible: true,
                title: None,
                font: font.clone(),
                title_font: font,
                place: Some(ScalePlace {
                    x: 1.0 + SCALE_GAP,
                    y: 0.0,
                    height: 1.0,
                    width_pt: SCALE_WIDTH * geom.frame.w,
                    ends: false,
                    ticks: true,
                    labels: ScaleLabels::Every { step },
                }),
            },
            above_color: None,
            table: Some(table),
            xyz: Default::default(),
            border: None,
        };
        Some((field, grid))
    }
}

/// The levels from 0 to the highest density rounded up as for Origin's contour plots: even steps of the density, or of
/// its 4th root. `None` where the density is 0 everywhere (a grid range far from the data).
fn level_table(style: &Kde2dStyle, max: f64) -> Option<LevelTable> {
    if max <= 0.0 {
        return None;
    }
    let n = if style.kind == FieldKind::Cells { IMAGE_LEVELS } else { CONTOUR_LEVELS };
    let top = field::auto_range(0.0, max).1;
    let power = if style.fourth_root { 4 } else { 1 };
    let mix = |a: f64, b: f64, t: f64| (a + (b - a) * t).round() as u8;
    let table = LevelTable {
        values: (0..=n).map(|k| if k == n { top } else { top * (k as f64 / n as f64).powi(power) }).collect(),
        colors: (0..n)
            .map(|k| {
                let t = k as f64 / (n - 1) as f64;
                Color::rgb(mix(LOWEST.0, HIGHEST.0, t), mix(LOWEST.1, HIGHEST.1, t), mix(LOWEST.2, HIGHEST.2, t))
            })
            .collect(),
        below: None,
        above: None,
        missing: None,
        lines: Vec::new(),
        labels: Vec::new(),
    };
    table.is_valid().then_some(table)
}

/// The indices of the points to draw: all inside the grid, or the N of lowest density among them.
fn shown_points(style: &Kde2dStyle, d: &Density2d, xs: &[f64], ys: &[f64]) -> Vec<usize> {
    let inside = |i: usize| d.contains(xs[i], ys[i]);
    match style.points {
        Kde2dPoints::Lowest(0) => Vec::new(),
        Kde2dPoints::All => (0..xs.len()).filter(|&i| inside(i)).collect(),
        Kde2dPoints::Lowest(n) => {
            let density: Vec<f64> = if style.interpolate || xs.len() > EXACT_POINTS_MAX {
                xs.iter().zip(ys).map(|(x, y)| d.at(*x, *y).unwrap_or(f64::NAN)).collect()
            } else {
                let mut at = density_at_points(xs, ys, d.wx, d.wy);
                (0..xs.len()).filter(|&i| !inside(i)).for_each(|i| at[i] = f64::NAN);
                at
            };
            lowest_densities(&density, n as usize)
        }
    }
}

/// Draws the density and the points.
pub(crate) fn draw(out: &mut Vec<Item>, pd: &PlotData, geom: &LayerGeometry) {
    let Some(k) = &pd.kde2d else { return };
    let Some(style) = &pd.plot.decor.kde2d else { return draw_old(out, k, geom) };
    if let Some((field, grid)) = k.field(style, geom) {
        field::draw_fill(out, &field, &grid, geom);
    }
    let shown: Vec<((f64, f64), usize)> =
        k.points.iter().filter_map(|(x, y, row)| Some((geom.checked_data_to_page(*x, *y)?, *row))).collect();
    let (centres, rows): (Vec<_>, Vec<_>) = shown.into_iter().unzip();
    crate::plots::push_symbols(out, &pd.plot.symbol, &centres, &rows);
}

/// The first plot of the layer that has a colour scale; a density of 0 everywhere has none.
fn with_scale<'p, 'a>(pds: &'p [PlotData<'a>]) -> Option<(&'p Kde2dData, &'p Kde2dStyle)> {
    let shown = |pd: &'p PlotData<'a>| pd.kde2d.as_ref().filter(|k| k.max > 0.0);
    pds.iter().find_map(|pd| Some((shown(pd)?, pd.plot.decor.kde2d.as_ref().filter(|s| s.scale)?)))
}

/// Draws the colour scale beside the frame.
pub(crate) fn draw_scale(
    out: &mut Vec<Item>,
    pds: &[PlotData],
    geom: &LayerGeometry,
    page: &Page,
    measurer: &dyn TextMeasurer,
) {
    if let Some((k, style)) = with_scale(pds)
        && let Some((field, grid)) = k.field(style, geom)
    {
        field::draw_scale_of(out, &field, &grid, geom, &field::Env { page, measurer });
    }
}

/// The room the colour scale takes right of a frame `width` pt wide.
pub(crate) fn scale_reserve(pds: &[PlotData], width: f64) -> f64 {
    // Labels of up to nine characters ("1.234E-05").
    if with_scale(pds).is_some() { (SCALE_GAP + SCALE_WIDTH) * width + (1.1 + 0.56 * 9.0) * SCALE_FONT_PT } else { 0.0 }
}

/// The density that plot `plot` of a layer shows; `None` when it is no 2D kernel density or has none.
pub fn kde2d_density(project: &Project, g: &Graph, layer: usize, plot: usize) -> Option<Density2d> {
    let wanted = g.layers.get(layer)?.plots.get(plot)?;
    // The density the graph shows: of the rows its Graph Slicer shows (T444).
    let data = crate::data::collect_layer(project, g, layer);
    let pd = data.plots.into_iter().find(|pd| std::ptr::eq(pd.plot, wanted))?;
    Some(pd.kde2d?.d)
}

/// Origin's Density Estimation Data: puts the density of a plot into a new matrix book, row 1 at the lowest Y.
pub fn kde2d_matrix(
    project: &mut Project,
    graph: WindowId,
    layer: usize,
    plot: usize,
) -> Result<WindowId, ProjectError> {
    let g = project.graph(graph).ok_or(ProjectError::NoSuchWindow(graph))?;
    g.layers.get(layer).ok_or(ProjectError::NoSuchLayer(layer))?;
    let d = kde2d_density(project, g, layer, plot)
        .ok_or_else(|| ProjectError::Kde2d("the plot shows no 2D kernel density".to_string()))?;
    let (nx, ny) = (d.x.len(), d.y.len());
    let mut sheet = MatrixSheet::from_values("MSheet1", 0, ny, nx, d.z, (d.x[0], d.x[nx - 1]), (d.y[0], d.y[ny - 1]))?;
    sheet.z.long_name = "Density".to_string();
    Ok(project.adopt_matrix_book("2D Kernel Density", vec![sheet]))
}

/// The drawing of files saved before the plot had settings (T782): cells in the shared colour map, each reaching
/// halfway to its neighbours.
fn draw_old(out: &mut Vec<Item>, k: &Kde2dData, geom: &LayerGeometry) {
    let edges = |v: &[f64]| -> Vec<f64> {
        let n = v.len();
        (0..=n)
            .map(|i| match i {
                0 => v[0] - (v[1] - v[0]) / 2.0,
                i if i == n => v[n - 1] + (v[n - 1] - v[n - 2]) / 2.0,
                i => (v[i - 1] + v[i]) / 2.0,
            })
            .collect()
    };
    let (ex, ey) = (edges(&k.d.x), edges(&k.d.y));
    let nx = k.d.x.len();
    for (j, w) in ey.windows(2).enumerate() {
        for (i, u) in ex.windows(2).enumerate() {
            let z = k.d.z[j * nx + i];
            let (x0, y0) = geom.data_to_page(u[0], w[1]);
            let (x1, y1) = geom.data_to_page(u[1], w[0]);
            let fill = crate::plots::map_color(if k.max > 0.0 { z / k.max } else { 0.0 });
            out.push(Item::Rect {
                rect: Rect { x: x0.min(x1), y: y0.min(y1), w: (x1 - x0).abs(), h: (y1 - y0).abs() },
                fill: Some(fill),
                stroke: None,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::*;
    use argos_core::graph::FieldKind;
    use argos_core::kde2d::{Kde2dPoints, Kde2dStyle};
    use argos_core::{Color, ColumnData, Designation, Project, WindowId};

    /// A round cluster of 60 points and one point far from it, in the last row.
    fn cluster() -> (Project, argos_core::ColumnId) {
        let angle = |i: usize| i as f64 * 2.399_963_229_728_653;
        let mut xs: Vec<f64> = (0..60).map(|i| (i as f64 / 60.0).sqrt() * angle(i).cos()).collect();
        let mut ys: Vec<f64> = (0..60).map(|i| (i as f64 / 60.0).sqrt() * angle(i).sin()).collect();
        xs.push(4.0);
        ys.push(4.0);
        let mut p = Project::new();
        let b = p.add_workbook("");
        p.add_column(b, 0, Designation::X, ColumnData::numeric(xs)).unwrap();
        let y = p.add_column(b, 0, Designation::Y, ColumnData::numeric(ys)).unwrap();
        (p, y)
    }

    fn scene(p: &Project, g: WindowId) -> scene::LayerScene {
        layout::build_scene(p, g, &FixedMetrics).unwrap().layers.remove(0)
    }

    fn fills(items: &[scene::Item]) -> Vec<Color> {
        items
            .iter()
            .filter_map(|it| match it {
                scene::Item::Path { fill, stroke: None, .. } | scene::Item::Rect { fill, stroke: None, .. } => *fill,
                _ => None,
            })
            .collect()
    }

    fn texts(items: &[scene::Item]) -> Vec<String> {
        items.iter().filter_map(|it| if let scene::Item::Text(t) = it { Some(t.text.clone()) } else { None }).collect()
    }

    #[test]
    fn the_density_of_a_sliced_graph_is_that_of_the_rows_it_shows() {
        // T444: the density the graph shows, and so its extracted matrix, count the rows of the Graph Slicer only:
        // the far point of group b changes the grid's extent, so the sliced grid matches the one without it.
        let angle = |i: usize| i as f64 * 2.399_963_229_728_653;
        let mut xs: Vec<f64> = (0..60).map(|i| (i as f64 / 60.0).sqrt() * angle(i).cos()).collect();
        let mut ys: Vec<f64> = (0..60).map(|i| (i as f64 / 60.0).sqrt() * angle(i).sin()).collect();
        xs.push(4.0);
        ys.push(4.0);
        let plain_density = {
            let mut p = Project::new();
            let b = p.add_workbook("");
            p.add_column(b, 0, Designation::X, ColumnData::numeric(xs.clone())).unwrap();
            let y = p.add_column(b, 0, Designation::Y, ColumnData::numeric(ys.clone())).unwrap();
            let g = p.plot_kde2d(&[y]).unwrap();
            kde2d_density(&p, p.graph(g).unwrap(), 0, 0).unwrap()
        };
        let mut p = Project::new();
        let b = p.add_workbook("");
        xs.push(50.0);
        ys.push(-50.0);
        p.add_column(b, 0, Designation::X, ColumnData::numeric(xs)).unwrap();
        let y = p.add_column(b, 0, Designation::Y, ColumnData::numeric(ys)).unwrap();
        let mut groups = vec!["a".to_string(); 61];
        groups.push("b".to_string());
        let group = p.add_column(b, 0, Designation::Y, ColumnData::text(groups)).unwrap();
        let g = p.plot_kde2d(&[y]).unwrap();
        let unsliced = kde2d_density(&p, p.graph(g).unwrap(), 0, 0).unwrap();
        assert_ne!(unsliced.x, plain_density.x, "the far point widens the grid");
        p.set_graph_slicer(g, group, vec!["a".into()]).unwrap();
        let sliced = kde2d_density(&p, p.graph(g).unwrap(), 0, 0).unwrap();
        assert_eq!(sliced.x, plain_density.x);
        assert_eq!(sliced.y, plain_density.y);
        assert!(sliced.z.iter().zip(&plain_density.z).all(|(a, b)| (a - b).abs() < 1e-12));
    }

    #[test]
    fn the_contour_has_the_levels_colours_and_scale_of_origins_picture() {
        let (mut p, y) = cluster();
        let g = p.plot_kde2d(&[y]).unwrap();
        let s = scene(&p, g);
        let colors = fills(&s.plots);
        assert!(colors.len() <= 40, "one path per level: {}", colors.len());
        assert_eq!(colors[0], Color::rgb(246, 246, 252));
        // The rounded top of the scale is at most half a percent above the peak: the last or last but one level.
        assert!(colors.contains(&Color::rgb(127, 124, 181)), "{:?}", colors.last());
        // The scale: 40 levels, a label at every fifth, from 0.
        let scale = fills(&s.overlay);
        assert_eq!(scale.iter().filter(|c| c.b >= 179 && c.r <= 246).count(), 40);
        assert!(texts(&s.overlay).iter().any(|t| t == "0.000"));
        let d = kde2d_density(&p, p.graph(g).unwrap(), 0, 0).unwrap();
        let top = d.z.iter().copied().fold(0.0, f64::max);
        let labels: Vec<f64> = texts(&s.overlay).iter().filter_map(|t| t.parse().ok()).collect();
        assert!(labels.iter().any(|v| *v >= top && *v < 1.01 * top), "{labels:?} for {top}");
        // The grid fills the frame.
        let geom = &layout_geometry(&p, g).unwrap()[0];
        assert!((geom.x.min - d.x[0]).abs() < 1e-9 && (geom.x.max - d.x[31]).abs() < 1e-9);
        assert!((geom.y.min - d.y[0]).abs() < 1e-9 && (geom.y.max - d.y[31]).abs() < 1e-9);
        // Without the scale the frame is wider.
        p.graph_mut(g).unwrap().layers[0].plots[0].decor.kde2d.as_mut().unwrap().scale = false;
        assert!(layout_geometry(&p, g).unwrap()[0].frame.w > geom.frame.w);
        assert!(!texts(&scene(&p, g).overlay).iter().any(|t| t == "0.000"));
    }

    #[test]
    fn an_image_is_cells_coloured_by_the_fourth_root() {
        let (mut p, y) = cluster();
        let mut style = Kde2dStyle { grid: 20, ..Kde2dStyle::default() };
        style.set_kind(FieldKind::Cells);
        let g = p.plot_kde2d_with(&[y], style).unwrap();
        let light = |p: &Project| {
            let c = fills(&scene(p, g).plots);
            c.iter().filter(|c| c.r > 200).count() as f64 / c.len() as f64
        };
        let rooted = light(&p);
        let geom = &layout_geometry(&p, g).unwrap()[0];
        let d = kde2d_density(&p, p.graph(g).unwrap(), 0, 0).unwrap();
        let half = (d.x[1] - d.x[0]) / 2.0;
        assert!((geom.x.min - (d.x[0] - half)).abs() < 1e-9, "whole cells at the edge");
        p.graph_mut(g).unwrap().layers[0].plots[0].decor.kde2d.as_mut().unwrap().fourth_root = false;
        assert!(light(&p) > rooted, "the root brings out the low densities");
    }

    #[test]
    fn the_lowest_density_points_are_drawn_and_masked_ones_are_not_counted() {
        let (mut p, y) = cluster();
        let count = |p: &mut Project, points: Kde2dPoints, interpolate: bool| -> (usize, (f64, f64)) {
            let style = Kde2dStyle { points, interpolate, ..Kde2dStyle::default() };
            let g = p.plot_kde2d_with(&[y], style).unwrap();
            let geom = layout_geometry(p, g).unwrap().remove(0);
            let s = scene(p, g);
            let red = |it: &scene::Item| match it {
                scene::Item::Path { d, fill: Some(c), .. } if *c == Color::rgb(255, 0, 0) => d.matches('M').count(),
                _ => 0,
            };
            (s.plots.iter().map(red).sum(), geom.data_to_page(4.0, 4.0))
        };
        assert_eq!(count(&mut p, Kde2dPoints::Lowest(0), false).0, 0);
        assert_eq!(count(&mut p, Kde2dPoints::Lowest(7), false).0, 7);
        assert_eq!(count(&mut p, Kde2dPoints::Lowest(7), true).0, 7);
        assert_eq!(count(&mut p, Kde2dPoints::All, false).0, 61);
        assert_eq!(count(&mut p, Kde2dPoints::Lowest(1000), false).0, 61);
        // The point far from the cluster is the lowest.
        let style = Kde2dStyle { points: Kde2dPoints::Lowest(1), ..Kde2dStyle::default() };
        let g = p.plot_kde2d_with(&[y], style).unwrap();
        let layer = &p.graph(g).unwrap().layers[0];
        let data = crate::data::collect(&p, layer);
        assert_eq!(data.plots[0].kde2d.as_ref().unwrap().points, [(4.0, 4.0, 60)]);
    }

    #[test]
    fn a_log_axis_leaves_out_what_it_cannot_show() {
        let (mut p, y) = cluster();
        let g = p.plot_kde2d(&[y]).unwrap();
        p.graph_mut(g).unwrap().layers[0].x_axis.scale = argos_core::graph::ScaleKind::Log10;
        let s = scene(&p, g);
        for it in &s.plots {
            if let scene::Item::Path { d, .. } = it {
                assert!(!d.contains("NaN") && !d.contains("inf"), "{d}");
            }
        }
    }

    /// The data can move out of a grid range that was set.
    #[test]
    fn a_density_of_0_everywhere_has_no_colours_and_no_scale() {
        let (mut p, y) = cluster();
        let g = p.plot_kde2d(&[y]).unwrap();
        let with_scale = layout_geometry(&p, g).unwrap()[0].frame.w;
        let style = p.graph_mut(g).unwrap().layers[0].plots[0].decor.kde2d.as_mut().unwrap();
        (style.x_min, style.x_max) = (Some(1000.0), Some(2000.0));
        let s = scene(&p, g);
        assert!(fills(&s.plots).is_empty());
        assert!(!texts(&s.overlay).iter().any(|t| t == "0.000"), "{:?}", texts(&s.overlay));
        assert!(layout_geometry(&p, g).unwrap()[0].frame.w > with_scale, "no room for a scale");
    }

    #[test]
    fn the_density_goes_into_a_matrix() {
        let (mut p, y) = cluster();
        let g = p.plot_kde2d_with(&[y], Kde2dStyle { grid: 12, ..Kde2dStyle::default() }).unwrap();
        let d = kde2d_density(&p, p.graph(g).unwrap(), 0, 0).unwrap();
        let m = kde2d_matrix(&mut p, g, 0, 0).unwrap();
        let sheet = p.matrix_sheet(m, 0).unwrap();
        assert_eq!((sheet.rows, sheet.cols), (12, 12));
        assert_eq!((sheet.values()[3], sheet.values()[5 * 12 + 7]), (d.z[3], d.z[5 * 12 + 7]));
        assert!(kde2d_matrix(&mut p, g, 0, 1).is_err());
    }

    #[test]
    fn a_file_saved_before_keeps_its_cells_and_its_points() {
        let (mut p, y) = cluster();
        let g = p.plot_kde2d(&[y]).unwrap();
        let plot = &mut p.graph_mut(g).unwrap().layers[0].plots[0];
        plot.decor.kde2d = None;
        let s = scene(&p, g);
        let n = argos_calc::kde2d::GRID_2D;
        assert_eq!(s.plots.iter().filter(|it| matches!(it, scene::Item::Rect { stroke: None, .. })).count(), n * n);
        assert!(!texts(&s.overlay).iter().any(|t| t == "0.000"), "no colour scale");
    }
}
