//! Heat maps and contour plots: golden images and what the pictures must contain.

use super::*;
use crate::scene::Item;
use argos_core::graph::LineStyle;
use argos_core::template::FieldTemplate;
use argos_core::{Color, ColumnData, Designation};

/// A project with a 14 x 11 matrix whose values use only plain arithmetic (so that the golden
/// images do not depend on the platform's math library).
fn matrix_project() -> (Project, WindowId) {
    let mut p = Project::new();
    let m = p.add_matrix_book("field");
    {
        let s = &mut p.matrix_book_mut(m).unwrap().sheets[0];
        s.set_dimensions(11, 14, Some((-1.0, 2.0, 0.0, 5.0))).unwrap();
        s.set_values("x*x/4 - y*y/3 + x*y/8").unwrap();
        s.x.long_name = "Potential".into();
        s.x.units = "V".into();
        s.y.long_name = "Time".into();
        s.y.units = "s".into();
        s.z.long_name = "Current".into();
        s.z.units = "mA".into();
    }
    (p, m)
}

fn graph_of(template: FieldTemplate) -> (Project, WindowId) {
    let (mut p, m) = matrix_project();
    let g = p.plot_matrix(template, m, 0).unwrap();
    (p, g)
}

fn svg(p: &Project, g: WindowId) -> String {
    render_svg_with(p, g, &FixedMetrics).unwrap()
}

fn texts(svg: &str) -> Vec<String> {
    let d = roxmltree::Document::parse(svg).expect("well-formed XML");
    d.descendants().filter(|n| n.has_tag_name("text")).map(|n| n.text().unwrap_or("").to_string()).collect()
}

fn plots_group(svg: &str) -> Vec<(String, String)> {
    // (tag, fill or stroke) of the children of the clipped plots group
    let d = roxmltree::Document::parse(svg).expect("well-formed XML");
    let g = d.descendants().find(|n| n.attribute("class") == Some("plots")).expect("plots group");
    g.children()
        .filter(|c| c.is_element())
        .map(|c| (c.tag_name().name().to_string(), c.attribute("fill").unwrap_or("").to_string()))
        .collect()
}

#[test]
fn golden_contour_fill_of_a_matrix() {
    let (p, g) = graph_of(FieldTemplate::ContourFill);
    crate::tests::compare_golden("matrix-contour", &svg(&p, g));
}

#[test]
fn golden_contour_lines_of_a_matrix() {
    let (p, g) = graph_of(FieldTemplate::ContourLines);
    crate::tests::compare_golden("matrix-contour-lines", &svg(&p, g));
}

#[test]
fn golden_heat_map_of_a_matrix() {
    let (p, g) = graph_of(FieldTemplate::HeatMap);
    crate::tests::compare_golden("matrix-heatmap", &svg(&p, g));
}

#[test]
fn golden_gray_scale_map_of_a_matrix() {
    let (p, g) = graph_of(FieldTemplate::GrayScale);
    let svg = svg(&p, g);
    // Black for the lowest band, white for the highest (Origin's 32 grays); the colour scale has
    // Origin's blue box for values above it and red for values below.
    assert!(svg.contains("#000000") && svg.contains("#FFFFFF"), "gray ramp");
    assert!(svg.contains("#0000FF") && svg.contains("#FF0000"), "out-of-range boxes");
    // 8 major steps of 6 bands, X tick labels upright (measured).
    let f = p.graph(g).unwrap().layers[0].field.as_ref().unwrap().clone();
    assert_eq!((f.levels.major, f.levels.minor), (8, 6));
    assert_eq!(p.graph(g).unwrap().layers[0].x_axis.tick_label_angle_deg, 0.0);
    crate::tests::compare_golden("matrix-grayscale", &svg);
}

#[test]
fn golden_contour_of_scattered_xyz_columns() {
    // 25 points off a grid, on a smooth surface of plain arithmetic.
    let mut p = Project::new();
    let book = p.add_workbook("scatter");
    let pts: Vec<(f64, f64)> = (0..25)
        .map(|i| {
            let (a, b) = ((i * 7 % 25) as f64, (i * 11 % 25) as f64);
            (a / 5.0 + (b % 3.0) * 0.07, b / 5.0 + (a % 4.0) * 0.05)
        })
        .collect();
    let col = |p: &mut Project, d, v: Vec<f64>| p.add_column(book, 0, d, ColumnData::numeric(v)).unwrap();
    let x = col(&mut p, Designation::X, pts.iter().map(|q| q.0).collect());
    let y = col(&mut p, Designation::Y, pts.iter().map(|q| q.1).collect());
    let z = col(&mut p, Designation::Z, pts.iter().map(|q| q.0 * q.0 - q.1 * q.0 / 2.0 + q.1).collect());
    let g = p.plot_xyz(FieldTemplate::ContourFill, x, y, z).unwrap();
    crate::tests::compare_golden("xyz-contour-scattered", &svg(&p, g));
}

#[test]
fn the_colour_scale_has_a_label_at_every_major_level_and_a_cell_beyond_each_end() {
    let (p, g) = graph_of(FieldTemplate::ContourFill);
    let s = svg(&p, g);
    let t = texts(&s);
    // 8 major steps: 9 labels, written with four significant digits.
    let labels: Vec<&String> =
        t.iter().filter(|x| x.parse::<f64>().is_ok() && x.contains('.') && x.len() >= 5).collect();
    assert!(labels.len() >= 9, "{t:?}");
    // The scale title is the Z label of the matrix.
    assert!(t.contains(&"Current (mA)".to_string()), "{t:?}");
    // Axis titles come from the matrix too.
    assert!(t.contains(&"Potential (V)".to_string()) && t.contains(&"Time (s)".to_string()), "{t:?}");
}

/// Cells that lie in one band as a whole are one block with their neighbours: a large smooth map would otherwise be
/// hundreds of megabytes of small squares.
#[test]
fn a_smooth_contour_is_not_drawn_cell_by_cell() {
    let n = 300;
    let mut p = Project::new();
    let m = p.add_matrix_book("smooth");
    let s = &mut p.matrix_book_mut(m).unwrap().sheets[0];
    s.set_dimensions(n, n, Some((0.0, 2.0, 0.0, 2.0))).unwrap();
    s.set_values("x*x - y").unwrap();
    let g = p.plot_matrix(FieldTemplate::ContourFill, m, 0).unwrap();
    let text = svg(&p, g);
    assert!(text.len() < n * n * 40, "{} bytes", text.len());
}

/// The first column, at X = 0, has no place on a logarithmic axis: its cells stay on their own and spoil no block.
#[test]
fn a_column_without_a_place_on_the_axis_is_not_part_of_a_block() {
    let polygons = |scale| {
        let mut p = Project::new();
        let m = p.add_matrix_book("log");
        let s = &mut p.matrix_book_mut(m).unwrap().sheets[0];
        s.set_dimensions(100, 20, Some((0.0, 2.0, 0.0, 2.0))).unwrap();
        s.set_values("y").unwrap();
        let g = p.plot_matrix(FieldTemplate::ContourFill, m, 0).unwrap();
        let x = &mut p.graph_mut(g).unwrap().layers[0].x_axis;
        (x.scale, x.min, x.max) = (scale, Some(0.1), Some(2.0));
        svg(&p, g).matches('Z').count()
    };
    let (linear, log) = (polygons(argos_core::graph::ScaleKind::Linear), polygons(argos_core::graph::ScaleKind::Log10));
    assert!(log > linear + 50, "{log} polygons, {linear} on a linear axis");
}

#[test]
fn contour_fill_paints_one_path_per_band_and_one_path_of_lines() {
    let (p, g) = graph_of(FieldTemplate::ContourFill);
    let items = plots_group(&svg(&p, g));
    let filled = items.iter().filter(|(tag, fill)| tag == "path" && !fill.is_empty() && fill != "none").count();
    assert!(filled > 10 && filled <= 40, "at most one path per band (8 x 5 = 40): {filled}");
    let lines = items.iter().filter(|(tag, fill)| tag == "path" && (fill.is_empty() || fill == "none")).count();
    assert_eq!(lines, 1, "all level lines are one path");
}

#[test]
fn contour_lines_have_labels_but_no_fill_and_no_scale() {
    let (p, g) = graph_of(FieldTemplate::ContourLines);
    let s = svg(&p, g);
    let items = plots_group(&s);
    assert!(items.iter().all(|(tag, fill)| tag != "path" || fill.is_empty() || fill == "none"));
    assert!(items.iter().any(|(tag, _)| tag == "rect"), "label backgrounds");
    let t = texts(&s);
    assert!(t.iter().any(|x| x.starts_with('-') && x.len() <= 5), "levels on the lines: {t:?}");
}

#[test]
fn a_heat_map_has_blocks_and_extends_the_axes_by_half_a_cell() {
    let (p, g) = graph_of(FieldTemplate::HeatMap);
    let items = plots_group(&svg(&p, g));
    let blocks = items.iter().filter(|(tag, _)| tag == "rect").count();
    assert!(blocks > 0 && blocks <= 14 * 11, "{blocks}");
    let geoms = layout_geometry(&p, g).unwrap();
    // 14 columns over 3 units: the step is 3/13, so the axis reaches 1/26 beyond both ends.
    let (lo, hi) = (geoms[0].x.min, geoms[0].x.max);
    assert!((lo - (-1.0 - 3.0 / 26.0)).abs() < 1e-9 && (hi - (2.0 + 3.0 / 26.0)).abs() < 1e-9, "{lo} {hi}");
    // A contour plot keeps the axes exactly on the first and last column.
    let (p, g) = graph_of(FieldTemplate::ContourFill);
    let geoms = layout_geometry(&p, g).unwrap();
    assert_eq!((geoms[0].x.min, geoms[0].x.max, geoms[0].y.min, geoms[0].y.max), (-1.0, 2.0, 0.0, 5.0));
}

/// A heat map of more blocks than a picture file can hold as shapes is one picture; every cell keeps its colour and place.
#[test]
fn a_heat_map_of_very_many_blocks_is_one_picture_with_every_cell_in_its_place() {
    use argos_core::graph::ScaleKind;
    let n = 460;
    for scale in [ScaleKind::Linear, ScaleKind::Log10] {
        let mut p = Project::new();
        let m = p.add_matrix_book("noisy");
        let s = &mut p.matrix_book_mut(m).unwrap().sheets[0];
        s.set_dimensions(n, n, Some((1.0, 9.0, 1.0, 9.0))).unwrap();
        for r in 0..n {
            for c in 0..n {
                s.set_value(r, c, ((r + c) % 2) as f64).unwrap();
            }
        }
        // A block without numbers (royal blue) near the lower left corner shows which way round the picture is.
        for (r, c) in (20..30).flat_map(|r| (40..50).map(move |c| (r, c))) {
            s.set_value(r, c, f64::NAN).unwrap();
        }
        let g = p.plot_matrix(FieldTemplate::HeatMap, m, 0).unwrap();
        let axis = &mut p.graph_mut(g).unwrap().layers[0].x_axis;
        (axis.scale, axis.min, axis.max) = (scale, Some(0.98), Some(9.02));
        let text = svg(&p, g);
        assert_eq!(text.matches("<image").count(), 1);
        assert!(text.len() < 2_000_000 && !plots_group(&text).iter().any(|(tag, _)| tag == "rect"));

        let dots = 8.0;
        let image = render_raster(&p, g, dots).unwrap();
        let geom = &layout_geometry(&p, g).unwrap()[0];
        let at = |r: usize, c: usize| {
            let value = |i: usize| 1.0 + 8.0 * i as f64 / (n - 1) as f64;
            let (x, y) = geom.data_to_page(value(c), value(r));
            let i = ((y * dots) as usize * image.width as usize + (x * dots) as usize) * 4;
            <[u8; 4]>::try_from(&image.rgba[i..i + 4]).unwrap()
        };
        let (even, odd) = (at(2, 2), at(2, 3));
        assert!(even != odd && even != [0, 0, 160, 255]);
        for (r, c) in (1..n - 1).flat_map(|r| (1..n - 1).map(move |c| (r, c))) {
            let hole = (20..30).contains(&r) && (40..50).contains(&c);
            let want = if hole { [0, 0, 160, 255] } else { [even, odd][(r + c) % 2] };
            assert_eq!(at(r, c), want, "row {r}, column {c}, {scale:?}");
        }
        let scene = crate::layout::build_scene(&p, g, &FixedMetrics).unwrap();
        let eps = String::from_utf8(crate::eps::write_eps(&scene, 1.0).bytes).unwrap();
        assert_eq!(eps.matches("colorimage").count(), 1);
        let dots = eps.split("colorimage\n").nth(1).unwrap().split("Q\n").next().unwrap();
        let side = if scale == ScaleKind::Linear { n } else { 4096 };
        assert_eq!(dots.bytes().filter(u8::is_ascii_hexdigit).count(), side * n * 6);
        let pdf = render_pdf(&p, g).unwrap();
        assert!(pdf.len() < 3_000_000, "{} bytes", pdf.len());
    }
}

/// Bitmaps in EPS and EMF have no clear dots: a picture with some is written as rectangles there, and the clear dots are
/// left out.
#[test]
fn clear_dots_of_a_picture_stay_clear_in_eps() {
    let rect = Rect { x: 10.0, y: 20.0, w: 40.0, h: 10.0 };
    let (red, blue, clear) = ([255, 0, 0, 255], [0, 0, 255, 255], [0; 4]);
    let dots = [red, red, clear, blue, blue, clear, clear, red].concat();
    let items = crate::vector::painted_dots(rect, 4, 2, &dots).unwrap();
    let places: Vec<[f64; 4]> = items
        .iter()
        .map(|i| match i {
            Item::Rect { rect: r, .. } => [r.x, r.y, r.w, r.h],
            _ => panic!("{i:?}"),
        })
        .collect();
    assert_eq!(
        places,
        [[10.0, 20.0, 20.0, 5.0], [40.0, 20.0, 10.0, 5.0], [10.0, 25.0, 10.0, 5.0], [40.0, 25.0, 10.0, 5.0]]
    );
    assert_eq!(crate::vector::painted_dots(rect, 1, 1, &red), None);
}

#[test]
fn a_missing_matrix_value_leaves_a_hole() {
    let (mut p, g) = graph_of(FieldTemplate::HeatMap);
    let full = plots_group(&svg(&p, g)).len();
    let m = p.matrix_books().next().unwrap().id;
    p.matrix_sheet_mut(m, 0).unwrap().set_value(5, 5, f64::NAN).unwrap();
    let with_hole = plots_group(&svg(&p, g)).len();
    assert!(with_hole >= full, "the row is cut in two pieces at the hole");
    let sheet = p.matrix_sheet(m, 0).unwrap();
    assert!(sheet.value(5, 5).is_nan());
}

#[test]
fn a_graph_of_a_matrix_that_is_gone_draws_the_axes_only() {
    let (mut p, g) = graph_of(FieldTemplate::ContourFill);
    let m = p.matrix_books().next().unwrap().id;
    p.remove_window(m);
    let s = svg(&p, g);
    assert!(roxmltree::Document::parse(&s).is_ok());
    assert!(plots_group(&s).is_empty());
}

#[test]
fn xyz_on_a_regular_grid_plots_like_the_matrix() {
    let (pm, gm) = graph_of(FieldTemplate::ContourFill);
    let m = pm.matrix_books().next().unwrap().id;
    let s = pm.matrix_sheet(m, 0).unwrap();
    let mut p = Project::new();
    let book = p.add_workbook("xyz");
    let (mut xs, mut ys, mut zs) = (vec![], vec![], vec![]);
    for r in 0..s.rows {
        for c in 0..s.cols {
            xs.push(s.x_at(c));
            ys.push(s.y_at(r));
            zs.push(s.value(r, c));
        }
    }
    let col = |p: &mut Project, d, v: Vec<f64>| p.add_column(book, 0, d, ColumnData::numeric(v)).unwrap();
    let (x, y, z) = (col(&mut p, Designation::X, xs), col(&mut p, Designation::Y, ys), col(&mut p, Designation::Z, zs));
    let g = p.plot_xyz(FieldTemplate::ContourFill, x, y, z).unwrap();
    // The same colours and lines; only the axis titles differ (the columns have no labels).
    let a = plots_group(&svg(&pm, gm));
    let b = plots_group(&svg(&p, g));
    assert_eq!(a.len(), b.len());
}

#[test]
fn the_levels_can_be_set_by_hand() {
    let (mut p, g) = graph_of(FieldTemplate::ContourFill);
    {
        let f = p.graph_mut(g).unwrap().layers[0].field.as_mut().unwrap();
        f.levels.min = Some(-1.0);
        f.levels.max = Some(3.0);
        f.levels.major = 4;
        f.levels.minor = 1;
    }
    let t = texts(&svg(&p, g));
    for want in ["-1.000", "0.000", "1.000", "2.000", "3.000"] {
        assert!(t.contains(&want.to_string()), "{want} in {t:?}");
    }
}

#[test]
fn a_polar_contour_is_drawn_inside_the_circle() {
    // z = r over a grid of angles 0..330 and radii 1..4: the contour bands are rings.
    let mut p = Project::new();
    let book = p.add_workbook("polar");
    let (mut th, mut r, mut z) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..12 {
        for k in 1..=4 {
            th.push(f64::from(i) * 30.0);
            r.push(f64::from(k));
            z.push(f64::from(k));
        }
    }
    let t = p.add_column(book, 0, Designation::X, ColumnData::numeric(th)).unwrap();
    let rc = p.add_column(book, 0, Designation::Y, ColumnData::numeric(r)).unwrap();
    let zc = p.add_column(book, 0, Designation::Z, ColumnData::numeric(z)).unwrap();
    let g = p.plot_xyz_polar(t, rc, zc).unwrap();
    let graph = p.graph(g).unwrap();
    assert!(graph.layers[0].coords.polar().is_some(), "a polar layer");
    assert!(graph.layers[0].field.is_some(), "with a contour field");
    // Origin 2016's Polar Contour (T399): north up and clockwise, no level lines, the rainbow reversed, the
    // radius axis from the smallest radius, and the grid closed round the circle (330 + 30 = 360).
    let l = &graph.layers[0];
    let polar = l.coords.polar().unwrap();
    assert!(polar.zero_deg == 90.0 && polar.clockwise);
    let field = l.field.as_ref().unwrap();
    assert!(!field.lines && field.palette == argos_core::graph::FieldPalette::RainbowReversed);
    assert_eq!(l.y_axis.min, Some(1.0));
    let grid = data::collect(&p, l).field.unwrap();
    assert_eq!((grid.cols, grid.x_from, grid.x_to), (13, 0.0, 360.0));
    assert_eq!(grid.at(0, 12), grid.at(0, 0), "the 360 column repeats 0");
    let geom = crate::layout_geometry(&p, g).unwrap();
    let f = geom[0].frame;
    let (cx, cy, radius) = (f.x + f.w / 2.0, f.y + f.h / 2.0, f.w.min(f.h) / 2.0);
    let scene = layout::build_scene(&p, g, &FixedMetrics).unwrap();
    let filled: Vec<&crate::scene::Item> =
        scene.layers[0].plots.iter().filter(|i| matches!(i, crate::scene::Item::Path { fill: Some(_), .. })).collect();
    assert!(!filled.is_empty(), "the contour bands are drawn");
    for item in filled {
        if let crate::scene::Item::Path { d, .. } = item {
            for (x, y) in crate::hit::path_points(d) {
                assert!((x - cx).hypot(y - cy) <= radius * 1.02, "({x}, {y}) lies outside the circle");
            }
        }
    }
}

/// The colour of the polar template's grid lines (T399).
fn is_polar_grid_grey(c: argos_core::Color) -> bool {
    (c.r, c.g, c.b) == (204, 204, 204)
}

/// The polar grid's lines (rings and spokes, no fill, the template's grey) of a scene layer's items.
fn polar_grid_line_count(items: &[Item]) -> usize {
    items
        .iter()
        .filter(|i| matches!(i, Item::Path { fill: None, stroke: Some(s), .. } if is_polar_grid_grey(s.color)))
        .count()
}

/// The polar contour of the test above, with its grid over the colours (T399).
fn polar_contour_scene(grid_on_top: Option<bool>) -> (Project, WindowId) {
    let mut p = Project::new();
    let book = p.add_workbook("polar");
    let (mut th, mut r, mut z) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..12 {
        for k in 1..=4 {
            th.push(f64::from(i) * 30.0);
            r.push(f64::from(k));
            z.push(f64::from(k));
        }
    }
    let t = p.add_column(book, 0, Designation::X, ColumnData::numeric(th)).unwrap();
    let rc = p.add_column(book, 0, Designation::Y, ColumnData::numeric(r)).unwrap();
    let zc = p.add_column(book, 0, Designation::Z, ColumnData::numeric(z)).unwrap();
    let g = p.plot_xyz_polar(t, rc, zc).unwrap();
    if let Some(on_top) = grid_on_top {
        p.graph_mut(g).unwrap().layers[0].display.grid_on_top = on_top;
    }
    (p, g)
}

#[test]
fn a_polar_contour_grid_is_drawn_over_the_colours() {
    // T399: the rings and spokes of the polar grid lie over the filled bands, so they can be read inside the circle.
    let (p, g) = polar_contour_scene(None);
    assert!(p.graph(g).unwrap().layers[0].display.grid_on_top, "a new polar contour has its grid on top");
    let scene = layout::build_scene(&p, g, &FixedMetrics).unwrap();
    let layer = &scene.layers[0];
    let last_fill = layer
        .plots
        .iter()
        .rposition(|i| matches!(i, Item::Path { fill: Some(_), .. }))
        .expect("the contour bands are drawn");
    let lines_over = layer.plots[last_fill + 1..].iter().filter(|i| matches!(i, Item::Path { fill: None, .. })).count();
    assert_eq!(polar_grid_line_count(&layer.plots), 2, "rings and spokes are drawn with the plots");
    assert!(lines_over >= 2, "the grid lines come after the last band");
    assert_eq!(polar_grid_line_count(&layer.grid), 0, "no grid line is left under the colours");
}

#[test]
fn a_polar_contour_with_the_grid_under_the_data_keeps_it_under() {
    // A saved graph that has Grid on Top of Data off keeps its grid behind the bands.
    let (p, g) = polar_contour_scene(Some(false));
    let scene = layout::build_scene(&p, g, &FixedMetrics).unwrap();
    let layer = &scene.layers[0];
    assert_eq!(polar_grid_line_count(&layer.grid), 2, "rings and spokes stay in the grid");
    assert_eq!(polar_grid_line_count(&layer.plots), 0, "no grid line is drawn over the colours");
}

#[test]
fn a_new_polar_line_graph_keeps_its_grid_under_the_data() {
    // T399 changes only the polar contour.
    let mut p = Project::new();
    use argos_core::template::Template;
    for template in [Template::Polar, Template::PolarRTheta] {
        let g = p.add_graph(template);
        assert!(!p.graph(g).unwrap().layers[0].display.grid_on_top, "{template:?}");
    }
}

/// A ternary contour of a grid over the triangle, the parts A, B and C divided by `divide` (100 for
/// fractions) and the value Z. The columns are named Sand, Silt and Clay.
fn ternary_grid(divide: f64) -> (Project, WindowId) {
    let mut p = Project::new();
    let book = p.add_workbook("ternary");
    let (mut a, mut b, mut c, mut z) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for i in 0..=10 {
        for j in 0..=(10 - i) {
            a.push(f64::from(i) * 10.0 / divide);
            b.push(f64::from(j) * 10.0 / divide);
            c.push(f64::from(10 - i - j) * 10.0 / divide);
            z.push(f64::from(i));
        }
    }
    let cols: Vec<_> = [a, b, c, z]
        .into_iter()
        .zip([Designation::X, Designation::Y, Designation::Z, Designation::Z])
        .map(|(v, d)| p.add_column(book, 0, d, ColumnData::numeric(v)).unwrap())
        .collect();
    for (id, name) in cols.iter().zip(["Sand", "Silt", "Clay", "Yield"]) {
        p.column_mut(*id).unwrap().long_name = name.into();
    }
    let g = p.plot_ternary_contour(cols[0], cols[1], cols[2], cols[3]).unwrap();
    (p, g)
}

#[test]
fn a_ternary_contour_is_drawn_inside_the_triangle() {
    // A grid over the triangle in percent; the value is the share of A.
    let (p, g) = ternary_grid(1.0);
    let graph = p.graph(g).unwrap();
    assert!(graph.layers[0].coords.ternary().is_some() && graph.layers[0].field.is_some());
    // Origin 2016 (T401): values above the scale light gray; the scale's top box shows it.
    let field = graph.layers[0].field.as_ref().unwrap();
    assert_eq!(field.above_color, Some(argos_core::Color::rgb(192, 192, 192)));
    let svg = crate::tests::svg_of(&p, g);
    assert!(svg.contains("#C0C0C0"), "the light gray box above the scale");
    // Origin (T401, measured): percent data are labelled 0 to 100 every 25 and titled with A, B and C.
    let texts = crate::tests::texts(&crate::tests::doc(&svg));
    assert!(texts.iter().filter(|t| *t == "25").count() == 3, "{texts:?}");
    assert!(texts.iter().filter(|t| *t == "75").count() == 3, "{texts:?}");
    assert!(texts.contains(&"100".to_string()), "{texts:?}");
    assert!(!texts.iter().any(|t| t == "0.25"), "percent data are not fractions: {texts:?}");
    for name in ["Sand", "Silt", "Clay"] {
        assert_eq!(texts.iter().filter(|t| t.as_str() == name).count(), 1, "{name}: {texts:?}");
    }
    let geom = crate::layout_geometry(&p, g).unwrap();
    let map = geom[0].ternary.as_ref().expect("a ternary map");
    let scene = layout::build_scene(&p, g, &FixedMetrics).unwrap();
    let filled: Vec<&crate::scene::Item> =
        scene.layers[0].plots.iter().filter(|i| matches!(i, crate::scene::Item::Path { fill: Some(_), .. })).collect();
    assert!(!filled.is_empty(), "the contour bands are drawn");
    for item in filled {
        if let crate::scene::Item::Path { d, .. } = item {
            for (x, y) in crate::hit::path_points(d) {
                let (fa, fb) = map.fractions(x, y);
                assert!(fa >= -0.02 && fb >= -0.02 && fa + fb <= 1.02, "({x}, {y}) lies outside the triangle");
            }
        }
    }
}

#[test]
fn a_ternary_contour_of_fractions_reads_0_to_1() {
    // The same grid as fractions (rows sum to 1): the automatic scale stays in fractions.
    let (p, g) = ternary_grid(100.0);
    let svg = crate::tests::svg_of(&p, g);
    let texts = crate::tests::texts(&crate::tests::doc(&svg));
    assert!(texts.iter().filter(|t| *t == "0.25").count() == 3, "{texts:?}");
    assert!(!texts.iter().any(|t| t == "25"), "{texts:?}");
    for name in ["Sand", "Silt", "Clay"] {
        assert_eq!(texts.iter().filter(|t| t.as_str() == name).count(), 1, "{name}: {texts:?}");
    }
}

#[test]
fn a_ternary_contour_with_a_fraction_scale_reads_0_to_1_on_percent_data() {
    use argos_core::graph::{Coords, TernaryCoords, TernaryScale};
    // The layer's setting wins over the automatic rule: percent data on a Fraction scale.
    let (mut p, g) = ternary_grid(1.0);
    p.graph_mut(g).unwrap().layers[0].coords = Coords::Ternary(TernaryCoords { scale: TernaryScale::Fraction });
    let svg = crate::tests::svg_of(&p, g);
    let texts = crate::tests::texts(&crate::tests::doc(&svg));
    assert!(texts.iter().filter(|t| *t == "0.25").count() == 3, "{texts:?}");
    assert!(!texts.iter().any(|t| t == "25"), "{texts:?}");
}

#[test]
fn the_sides_of_a_ternary_contour_are_named_by_its_columns_a_and_b() {
    // Find in Project, the axis title window and %(?X) / %(?Y) read the titles that are drawn: A and B.
    let (mut p, g) = ternary_grid(1.0);
    assert_eq!(crate::axis_title(&p, g, 0, false).unwrap(), "Sand");
    assert_eq!(crate::axis_title(&p, g, 0, true).unwrap(), "Silt");
    let font = p.graph(g).unwrap().layers[0].x_axis.title_font.clone();
    p.graph_mut(g).unwrap().layers[0].labels.push(argos_core::graph::TextLabel::new("%(?X) and %(?Y)", 0.5, 0.5, font));
    let svg = crate::tests::svg_of(&p, g);
    let texts = crate::tests::texts(&crate::tests::doc(&svg));
    assert!(texts.iter().any(|t| t == "Sand and Silt"), "{texts:?}");
}

/// The area of the filled paths of one colour, in square points.
fn filled_area(p: &Project, g: WindowId, color: argos_core::Color) -> f64 {
    let scene = layout::build_scene(p, g, &FixedMetrics).unwrap();
    let mut area = 0.0;
    for item in &scene.layers[0].plots {
        let crate::scene::Item::Path { d, fill: Some(c), .. } = item else { continue };
        if *c != color {
            continue;
        }
        for part in d.split_inclusive('Z') {
            let q = crate::hit::path_points(part);
            let twice: f64 =
                (0..q.len()).map(|i| (q[i], q[(i + 1) % q.len()])).map(|(a, b)| a.0 * b.1 - b.0 * a.1).sum();
            area += twice.abs() / 2.0;
        }
    }
    area
}

#[test]
fn a_contour_fills_what_is_beyond_its_levels_and_what_is_missing() {
    use argos_core::Color;
    use argos_core::graph::LevelTable;
    // z = x from 0 to 4, with one missing number in a corner
    let mut p = Project::new();
    let m = p.add_matrix_book("m");
    {
        let s = &mut p.matrix_book_mut(m).unwrap().sheets[0];
        s.set_dimensions(5, 5, Some((0.0, 4.0, 0.0, 4.0))).unwrap();
        s.set_values("x").unwrap();
        s.values_mut()[0] = f64::NAN;
    }
    let g = p.plot_matrix(FieldTemplate::ContourFill, m, 0).unwrap();
    let [below, band, above, hole] = [10, 20, 30, 40].map(|k| Color::rgb(k, k, k));
    p.graph_mut(g).unwrap().layers[0].field.as_mut().unwrap().table = Some(LevelTable {
        values: vec![1.0, 3.0],
        colors: vec![band],
        below: Some(below),
        above: Some(above),
        missing: Some(hole),
        lines: Vec::new(),
        labels: Vec::new(),
    });
    let frame = crate::layout_geometry(&p, g).unwrap()[0].frame;
    // one sixteenth of the frame is one cell
    let cells = |color| filled_area(&p, g, color) / (frame.w * frame.h / 16.0);
    // the cell with the missing corner: half of it is a hole, the other half is below the levels
    assert!((cells(hole) - 0.5).abs() < 0.01, "{}", cells(hole));
    assert!((cells(above) - 4.0).abs() < 0.01, "{}", cells(above));
    // the band reaches 0.1 over the upper level, where the colour above is painted over it
    assert!((cells(below) - 3.5).abs() < 0.01, "{}", cells(below));
    assert!((cells(band) - 8.4).abs() < 0.01, "{}", cells(band));
    // without colours beyond the levels these places stay empty
    let t = p.graph_mut(g).unwrap().layers[0].field.as_mut().unwrap().table.as_mut().unwrap();
    (t.below, t.above, t.missing) = (None, None, None);
    for color in [below, above, hole] {
        assert_eq!(filled_area(&p, g, color), 0.0);
    }
    assert!((filled_area(&p, g, band) / (frame.w * frame.h / 16.0) - 8.0).abs() < 0.01);
}

/// A contour of scattered points on a smooth surface: the project, the graph and the points.
fn scattered(template: FieldTemplate) -> (Project, WindowId, Vec<[f64; 3]>) {
    let mut p = Project::new();
    let book = p.add_workbook("scatter");
    let pts: Vec<[f64; 3]> = (0..60)
        .map(|i| {
            let (a, b) = (f64::from(i * 17 % 60) / 60.0, f64::from(i * 23 % 59) / 59.0);
            let (x, y) = (a * 4.0 + b * 0.03, b * 3.0 + a * a * 0.05);
            [x, y, x * x / 4.0 - y * y / 3.0 + x * y / 8.0]
        })
        .collect();
    let col = |p: &mut Project, d, k: usize| {
        p.add_column(book, 0, d, ColumnData::numeric(pts.iter().map(|q| q[k]).collect()))
    };
    let (x, y, z) = (col(&mut p, Designation::X, 0), col(&mut p, Designation::Y, 1), col(&mut p, Designation::Z, 2));
    let g = p.plot_xyz(template, x.unwrap(), y.unwrap(), z.unwrap()).unwrap();
    (p, g, pts)
}

/// The filled paths and the stroked paths of the plots group, as page points of each closed or open piece.
fn drawn(p: &Project, g: WindowId) -> (Vec<Vec<(f64, f64)>>, Vec<String>) {
    let scene = layout::build_scene(p, g, &FixedMetrics).unwrap();
    let (mut fills, mut lines) = (Vec::new(), Vec::new());
    for item in &scene.layers[0].plots {
        match item {
            crate::scene::Item::Path { d, fill: Some(_), .. } => {
                fills.extend(d.split('Z').filter(|s| !s.is_empty()).map(crate::hit::path_points));
            }
            // The polar grid's rings and spokes (T399) now lie over the bands; they are not level lines.
            crate::scene::Item::Path { stroke: Some(s), .. } if is_polar_grid_grey(s.color) => {}
            crate::scene::Item::Path { d, .. } => lines.push(d.clone()),
            _ => {}
        }
    }
    (fills, lines)
}

fn field_of(p: &mut Project, g: WindowId) -> &mut argos_core::graph::FieldPlot {
    p.graph_mut(g).unwrap().layers[0].field.as_mut().unwrap()
}

/// Twice the area is the cross product summed round the polygon.
fn polygon_area(p: &[(f64, f64)]) -> f64 {
    let turn = |a: (f64, f64), b: (f64, f64)| (a.0 - p[0].0) * (b.1 - p[0].1) - (b.0 - p[0].0) * (a.1 - p[0].1);
    p.windows(2).map(|w| turn(w[0], w[1])).sum::<f64>() / 2.0
}

fn hull(mut p: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    p.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let half = |points: Vec<(f64, f64)>| {
        let mut h: Vec<(f64, f64)> = Vec::new();
        for q in points {
            while let [.., a, b] = h[..] {
                if (b.0 - a.0) * (q.1 - a.1) - (b.1 - a.1) * (q.0 - a.0) > 0.0 {
                    break;
                }
                h.pop();
            }
            h.push(q);
        }
        h.pop();
        h
    };
    let mut out = half(p.clone());
    p.reverse();
    out.extend(half(p));
    out
}

#[test]
fn scattered_points_are_filled_up_to_their_hull() {
    let (p, g, pts) = scattered(FieldTemplate::ContourFill);
    let geom = &crate::layout_geometry(&p, g).unwrap()[0];
    let on_page: Vec<(f64, f64)> = pts.iter().map(|q| geom.data_to_page(q[0], q[1])).collect();
    let want = polygon_area(&hull(on_page.clone())).abs();
    let (fills, lines) = drawn(&p, g);
    assert!(fills.iter().all(|f| polygon_area(f) >= 0.0), "all pieces run the same way round");
    // The bands reach 5 % into the next one, so together they are a little more than the hull.
    let filled: f64 = fills.iter().map(|f| polygon_area(f)).sum();
    assert!(filled > want * 0.9999 && filled < want * 1.06, "{filled} of {want}");
    // Every data point on the hull is a corner of what is filled.
    for h in hull(on_page) {
        assert!(fills.iter().flatten().any(|q| (q.0 - h.0).hypot(q.1 - h.1) < 0.01), "{h:?}");
    }
    // The end of the scale comes from the highest and the lowest point.
    assert_eq!(lines.len(), 1, "the level lines only");
}

#[test]
fn triangles_and_data_points_are_drawn_when_asked_for() {
    let (mut p, g, pts) = scattered(FieldTemplate::ContourFill);
    let (before, _) = drawn(&p, g);
    field_of(&mut p, g).xyz.show_triangles = true;
    let (_, lines) = drawn(&p, g);
    assert_eq!(lines.len(), 2);
    // Euler: n points with h on the hull have 3n - 3 - h sides.
    let h = hull(pts.iter().map(|q| (q[0], q[1])).collect()).len();
    assert_eq!(lines[1].matches('M').count(), 3 * pts.len() - 3 - h);
    field_of(&mut p, g).xyz.show_points = true;
    let (fills, _) = drawn(&p, g);
    assert_eq!(fills.len(), before.len() + pts.len());
}

#[test]
fn a_custom_boundary_cuts_the_fill_the_lines_and_the_triangles() {
    let (mut p, g, _) = scattered(FieldTemplate::ContourFill);
    let book = p.workbooks().next().unwrap().id;
    // A chevron inside the hull; its area in data units is 3.
    let (bx, by) = (vec![0.5, 2.0, 3.5, 3.5, 2.0, 0.5], vec![1.5, 0.5, 1.5, 2.5, 1.5, 2.5]);
    let col =
        |p: &mut Project, v: &[f64]| p.add_column(book, 0, Designation::Y, ColumnData::numeric(v.to_vec())).unwrap();
    let (x, y) = (col(&mut p, &bx), col(&mut p, &by));
    let boundary = argos_core::graph::ContourBoundary { x: Some(x), y: None, z: None };
    field_of(&mut p, g).xyz.boundary = Some(boundary);
    field_of(&mut p, g).xyz.show_triangles = true;
    // Half chosen, the boundary does nothing yet.
    let (whole, _) = drawn(&p, g);
    field_of(&mut p, g).xyz.boundary = Some(argos_core::graph::ContourBoundary { y: Some(y), ..boundary });
    assert!(p.graph(g).unwrap().referenced_columns().ends_with(&[x, y]));
    let (fills, lines) = drawn(&p, g);
    let area = |f: &[Vec<(f64, f64)>]| f.iter().map(|f| polygon_area(f)).sum::<f64>();
    let geom = &crate::layout_geometry(&p, g).unwrap()[0];
    let corners: Vec<(f64, f64)> = bx.iter().zip(&by).map(|(x, y)| geom.data_to_page(*x, *y)).collect();
    let want = polygon_area(&corners).abs();
    assert!(area(&fills) > want * 0.9999 && area(&fills) < want * 1.06, "{} of {want}", area(&fills));
    assert!(area(&whole) > 2.0 * want);
    assert_eq!(lines.len(), 2);
    for (x, y) in lines.iter().flat_map(|d| crate::hit::path_points(d)) {
        let (x, y) = geom.page_to_data(x, y);
        let low = 0.5 + (x - 2.0).abs() * 2.0 / 3.0;
        assert!((0.499..=3.501).contains(&x) && y > low - 0.001 && y < low + 1.001, "({x}, {y})");
    }
    // The axes and the colour scale still show all the data.
    let without = {
        field_of(&mut p, g).xyz = Default::default();
        crate::layout_geometry(&p, g).unwrap()[0].clone()
    };
    assert_eq!((without.x.min, without.x.max, without.y.min), (geom.x.min, geom.x.max, geom.y.min));
}

#[test]
fn a_grid_with_a_gap_is_drawn_on_triangles_and_a_full_one_is_not() {
    let grid = |skip: usize| {
        let mut p = Project::new();
        let book = p.add_workbook("xyz");
        let rows: Vec<usize> = (0..30).filter(|k| *k != skip).collect();
        let mut col = |d, f: &dyn Fn(usize) -> f64| {
            p.add_column(book, 0, d, ColumnData::numeric(rows.iter().map(|k| f(*k)).collect())).unwrap()
        };
        let x = col(Designation::X, &|k| (k % 6) as f64);
        let y = col(Designation::Y, &|k| (k / 6) as f64);
        let z = col(Designation::Z, &|k| ((k % 6) * (k / 6)) as f64);
        let g = p.plot_xyz(FieldTemplate::ContourFill, x, y, z).unwrap();
        (p, g)
    };
    let mesh = |p: &Project, g| data::collect(p, &p.graph(g).unwrap().layers[0]).field.unwrap().mesh;
    let (mut p, g) = grid(99);
    assert!(mesh(&p, g).is_none());
    // Its points can be shown without a change of the plot; showing triangles draws on them.
    let (before, _) = drawn(&p, g);
    field_of(&mut p, g).xyz.show_points = true;
    let (after, _) = drawn(&p, g);
    assert_eq!((after.len(), &after[..before.len()]), (before.len() + 30, &before[..]));
    field_of(&mut p, g).xyz.show_triangles = true;
    assert_eq!(mesh(&p, g).unwrap().mesh.triangles.len(), 40);
    // Without the point in the middle the hole is filled from its neighbours.
    let (p, g) = grid(14);
    assert_eq!(mesh(&p, g).unwrap().mesh.points.len(), 29);
    let geom = &crate::layout_geometry(&p, g).unwrap()[0];
    let hole = geom.data_to_page(2.0, 2.0);
    let near = |f: &Vec<(f64, f64)>| f.iter().any(|q| (q.0 - hole.0).hypot(q.1 - hole.1) < 40.0);
    assert!(drawn(&p, g).0.iter().any(near));
}

#[test]
fn values_beyond_the_levels_get_the_colours_of_the_ends_of_the_scale() {
    let (mut p, g, _) = scattered(FieldTemplate::ContourFill);
    let f = field_of(&mut p, g);
    (f.levels.min, f.levels.max, f.scale.visible) = (Some(-1.0), Some(2.0), false);
    let fills: Vec<String> = plots_group(&svg(&p, g)).into_iter().map(|(_, fill)| fill).collect();
    assert_eq!((fills.first().unwrap().as_str(), fills[fills.len() - 2].as_str()), ("#000000", "#FFFFFF"), "{fills:?}");
}

#[test]
fn a_surface_that_does_not_exist_is_refused() {
    let mut p = Project::new();
    let book = p.add_workbook("line");
    let mut col = |v: Vec<f64>| p.add_column(book, 0, Designation::Y, ColumnData::numeric(v)).unwrap();
    let (a, b, two) = (col(vec![1.0, 2.0, 4.0]), col(vec![2.0, 4.0, 8.0]), col(vec![1.0, 3.0]));
    let windows = p.graphs().count();
    let e = p.plot_xyz(FieldTemplate::ContourFill, a, b, a).unwrap_err().to_string();
    assert!(e.contains("line"), "{e}");
    let e = p.plot_xyz(FieldTemplate::ContourLines, two, a, a).unwrap_err().to_string();
    assert!(e.contains("at least three"), "{e}");
    assert_eq!(p.graphs().count(), windows);
}

#[test]
fn scattered_angles_and_radii_are_joined_where_they_stand_on_the_circle() {
    // Points all round the circle, none on a grid; the value is the distance to the right.
    let mut p = Project::new();
    let book = p.add_workbook("polar");
    let pts: Vec<(f64, f64)> =
        (0..80).map(|i| (f64::from(i * 37 % 360) + f64::from(i) * 0.1, 0.5 + f64::from(i * 7 % 80) / 20.0)).collect();
    let mut col = |v: Vec<f64>| p.add_column(book, 0, Designation::Y, ColumnData::numeric(v)).unwrap();
    let t = col(pts.iter().map(|q| q.0).collect());
    let r = col(pts.iter().map(|q| q.1).collect());
    let z = col(pts.iter().map(|q| q.1 * q.0.to_radians().cos()).collect());
    let g = p.plot_xyz_polar(t, r, z).unwrap();
    field_of(&mut p, g).lines = true;
    let geom = &crate::layout_geometry(&p, g).unwrap()[0];
    let (fills, lines) = drawn(&p, g);
    let on_page: Vec<(f64, f64)> = pts.iter().map(|q| geom.data_to_page(q.0, q.1)).collect();
    let want = polygon_area(&hull(on_page)).abs();
    let filled: f64 = fills.iter().map(|f| polygon_area(f)).sum();
    assert!(filled > want * 0.9999 && filled < want * 1.06, "no wedge is left open: {filled} of {want}");
    // The value is linear on the page (0 degrees is up), so the level lines are level.
    for piece in lines[0].split('M').filter(|s| !s.is_empty()) {
        let q = crate::hit::path_points(&format!("M{piece}"));
        assert!(q.iter().all(|a| (a.1 - q[0].1).abs() < 0.05), "{q:?}");
    }
}

#[test]
fn a_ternary_boundary_takes_three_columns() {
    let mut p = Project::new();
    let book = p.add_workbook("ternary");
    let mut col = |v: &[f64]| p.add_column(book, 0, Designation::Y, ColumnData::numeric(v.to_vec())).unwrap();
    let a = col(&[100.0, 0.0, 0.0, 60.0, 20.0]);
    let b = col(&[0.0, 100.0, 0.0, 20.0, 50.0]);
    let c = col(&[0.0, 0.0, 100.0, 20.0, 30.0]);
    let z = col(&[1.0, 2.0, 3.0, 4.0, 5.0]);
    // The triangle between the middles of the sides holds a quarter of the area.
    let (ba, bb, bc) = (col(&[1.0, 0.0, 1.0]), col(&[1.0, 1.0, 0.0]), col(&[0.0, 1.0, 1.0]));
    let g = p.plot_ternary_contour(a, b, c, z).unwrap();
    let area = |p: &Project| drawn(p, g).0.iter().map(|f| polygon_area(f)).sum::<f64>();
    let whole = area(&p);
    field_of(&mut p, g).xyz.boundary =
        Some(argos_core::graph::ContourBoundary { x: Some(ba), y: Some(bb), z: Some(bc) });
    assert!((area(&p) / whole - 0.25).abs() < 0.01, "{} of {whole}", area(&p));
}

/// A contour of three columns: the project and the graph.
fn contour_of(x: &[f64], y: &[f64], z: &[f64], polar: bool) -> (Project, WindowId) {
    let mut p = Project::new();
    let book = p.add_workbook("data");
    let mut col = |v: &[f64]| p.add_column(book, 0, Designation::Y, ColumnData::numeric(v.to_vec())).unwrap();
    let (x, y, z) = (col(x), col(y), col(z));
    let g = if polar { p.plot_xyz_polar(x, y, z) } else { p.plot_xyz(FieldTemplate::ContourFill, x, y, z) };
    (p, g.unwrap())
}

/// The automatic lower end for values from 1.7 to 15 is 34 times 0.05, which is a little more than 1.7.
#[test]
fn a_plateau_at_the_lowest_value_has_the_lowest_colour() {
    let pts: Vec<(f64, f64)> = (0..120).map(|i| (f64::from(i * 17 % 40) / 10.0, f64::from(i * 23 % 97))).collect();
    let (x, y): (Vec<f64>, Vec<f64>) = pts.into_iter().unzip();
    let z: Vec<f64> = x.iter().map(|x| if *x < 2.0 { 1.7 } else { 1.7 + 13.3 * (x - 2.0) / 1.9 }).collect();
    let z: Vec<f64> = z.into_iter().map(|z| if z > 14.99 { 15.0 } else { z }).collect();
    assert!(field::auto_range(1.7, 15.0).0 > 1.7);
    let (mut p, g) = contour_of(&x, &y, &z, false);
    field_of(&mut p, g).scale.visible = false;
    let fills: Vec<String> = plots_group(&svg(&p, g)).into_iter().map(|(_, fill)| fill).collect();
    assert_eq!(fills[0], "#0000FF", "{fills:?}");
    assert!(!fills.iter().any(|f| f == "#000000" || f == "#FFFFFF"), "{fills:?}");
    // The same on a heat map, whose cells take their colours one by one.
    let (x, y): (Vec<f64>, Vec<f64>) = (0..12).map(|i| (f64::from(i % 4), f64::from(i / 4))).unzip();
    let mut z = vec![1.7; 12];
    z[11] = 15.0;
    let (mut p, g) = contour_of(&x, &y, &z, false);
    field_of(&mut p, g).kind = argos_core::graph::FieldKind::Cells;
    field_of(&mut p, g).scale.visible = false;
    let picture = svg(&p, g);
    assert!(picture.contains("#0000FF"));
    assert!(!plots_group(&picture).iter().any(|(_, fill)| fill == "#000000"));
}

/// 0.2 is in band 22 of 40 between -2 and 2, whose lower edge comes out as 0.20000000000000018.
#[test]
fn a_plateau_on_a_level_is_filled() {
    let (x, y): (Vec<f64>, Vec<f64>) =
        (0..150).map(|i| (f64::from(i * 17 % 50) / 10.0, f64::from(i * 23 % 97) / 10.0)).unzip();
    let z: Vec<f64> = x
        .iter()
        .map(|&x| {
            if x < 0.2 {
                -2.0
            } else if x > 4.7 {
                2.0
            } else {
                0.2
            }
        })
        .collect();
    let (p, g) = contour_of(&x, &y, &z, false);
    let on_page: Vec<_> = {
        let geom = &crate::layout_geometry(&p, g).unwrap()[0];
        x.iter().zip(&y).map(|(x, y)| geom.data_to_page(*x, *y)).collect()
    };
    let want = polygon_area(&hull(on_page)).abs();
    let filled: f64 = drawn(&p, g).0.iter().map(|f| polygon_area(f)).sum();
    assert!(filled > want * 0.9999 && filled < want * 1.06, "{filled} of {want}");
}

/// Values with one decimal on levels in steps of 0.1: flat triangles and corners are on a level but for rounding.
#[test]
fn values_on_the_levels_leave_no_hole_with_or_without_a_boundary() {
    let pts: Vec<(f64, f64)> =
        (0..150).map(|i| (f64::from(i * 37 % 151) / 151.0 * 4.0, f64::from(i * 53 % 149) / 149.0 * 3.0)).collect();
    let (x, y): (Vec<f64>, Vec<f64>) = pts.iter().copied().unzip();
    let z: Vec<f64> = pts.iter().map(|q| ((q.0.sin() + 0.4 * q.1) * 5.0).round() / 5.0).collect();
    let (mut p, g) = contour_of(&x, &y, &z, false);
    let book = p.workbooks().next().unwrap().id;
    let mut col = |v: &[f64]| p.add_column(book, 0, Designation::Y, ColumnData::numeric(v.to_vec())).unwrap();
    let (bx, by) = (vec![0.55, 3.45, 3.45, 0.55], vec![0.45, 0.45, 2.55, 2.55]);
    let boundary = argos_core::graph::ContourBoundary { x: Some(col(&bx)), y: Some(col(&by)), z: None };
    for (levels, boundary) in [(16, None), (16, Some(boundary)), (7, None), (7, Some(boundary)), (32, Some(boundary))] {
        let f = field_of(&mut p, g);
        (f.levels.major, f.levels.minor, f.xyz.boundary) = (levels, 1, boundary);
        let geom = &crate::layout_geometry(&p, g).unwrap()[0];
        let (fills, _) = drawn(&p, g);
        // Every place inside is in a piece: the turns of the pieces round it do not cancel out.
        for (i, j) in (0..60).flat_map(|i| (0..45).map(move |j| (i, j))) {
            let q =
                geom.data_to_page(0.6 + f64::from(i) * 2.8 / 60.0 + 0.001, 0.5 + f64::from(j) * 2.0 / 45.0 + 0.0007);
            let turns: i32 = fills
                .iter()
                .flat_map(|f| (0..f.len()).map(move |k| (f[k], f[(k + 1) % f.len()])))
                .map(|(a, b)| {
                    let side = (b.0 - a.0) * (q.1 - a.1) - (b.1 - a.1) * (q.0 - a.0);
                    i32::from(a.1 <= q.1 && b.1 > q.1 && side > 0.0) - i32::from(b.1 <= q.1 && a.1 > q.1 && side < 0.0)
                })
                .sum();
            assert!(turns != 0, "a hole at {q:?} with {levels} levels, {boundary:?}");
        }
    }
}

#[test]
fn the_middle_of_a_polar_contour_below_the_radius_axis_stays_empty() {
    // Radii from 10 to 15 all round the circle, a grid with one value missing.
    let pts: Vec<(f64, f64)> =
        (0..78).filter(|i| *i != 40).map(|i| (f64::from(i % 13) * 30.0, 10.0 + f64::from(i / 13))).collect();
    let (t, r): (Vec<f64>, Vec<f64>) = pts.iter().copied().unzip();
    let z: Vec<f64> = pts.iter().map(|q| q.1 + q.0.to_radians().cos()).collect();
    let (mut p, g) = contour_of(&t, &r, &z, true);
    let f = field_of(&mut p, g);
    (f.lines, f.xyz.show_triangles, f.xyz.show_points) = (true, true, true);
    let geom = &crate::layout_geometry(&p, g).unwrap()[0];
    let map = geom.polar.unwrap();
    let hole = geom.radius_unit(geom.y.min) * map.radius;
    assert!(geom.y.min > 5.0 && hole > 30.0, "{}", geom.y.min);
    let (fills, lines) = drawn(&p, g);
    assert_eq!(lines.len(), 2);
    let drawn_points = fills.iter().flatten().copied().chain(lines.iter().flat_map(|d| crate::hit::path_points(d)));
    for (x, y) in drawn_points {
        assert!((x - map.cx).hypot(y - map.cy) > hole - 2.0, "({x}, {y})");
    }
    // The ring between the hole and the triangles' border is full.
    let filled: f64 = fills.iter().map(|f| polygon_area(f)).filter(|a| *a > 0.0).sum();
    let hull = 12.0 / 2.0 * 0.5 * map.radius.powi(2) * (15.0 / geom.y.max).powi(2);
    let want = hull - std::f64::consts::PI * hole * hole;
    assert!(filled > want * 0.999 && filled < want * 1.06, "{filled} of {want}");
    // With the axis from 0 the triangles go across the middle, as they do for X and Y.
    p.graph_mut(g).unwrap().layers[0].y_axis.min = Some(0.0);
    let filled: f64 = drawn(&p, g).0.iter().map(|f| polygon_area(f)).filter(|a| *a > 0.0).sum();
    assert!(filled > hull * 0.999, "{filled} of {hull}");
}

/// The stroked paths without a fill of the plots group: the level lines, the triangles, the points and the border.
fn strokes(p: &Project, g: WindowId) -> Vec<String> {
    let scene = layout::build_scene(p, g, &FixedMetrics).unwrap();
    scene.layers[0]
        .plots
        .iter()
        .filter_map(|item| match item {
            // The polar grid's lines lie over the colours (T399); the border is not one of them.
            crate::scene::Item::Path { stroke: Some(s), .. } if is_polar_grid_grey(s.color) => None,
            crate::scene::Item::Path { d, fill: None, stroke: Some(_) } => Some(d.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_border_of_a_triangle_mesh_is_its_three_sides_and_is_off_by_default() {
    let mut p = Project::new();
    let book = p.add_workbook("triangle");
    let col = |p: &mut Project, d, v: &[f64]| p.add_column(book, 0, d, ColumnData::numeric(v.to_vec())).unwrap();
    let x = col(&mut p, Designation::X, &[0.0, 4.0, 0.0]);
    let y = col(&mut p, Designation::Y, &[0.0, 0.0, 3.0]);
    let z = col(&mut p, Designation::Z, &[1.0, 2.0, 3.0]);
    let g = p.plot_xyz(FieldTemplate::ContourFill, x, y, z).unwrap();
    field_of(&mut p, g).lines = false;
    assert!(strokes(&p, g).is_empty(), "no border unless it is asked for");
    field_of(&mut p, g).border = Some(LineStyle::solid(Color::BLACK, 1.0));
    let drawn_border = strokes(&p, g);
    assert_eq!(drawn_border.len(), 1);
    let d = &drawn_border[0];
    // The three sides join into one closed line, so a dash runs on round the triangle.
    assert_eq!((d.matches('M').count(), d.matches('Z').count()), (1, 1), "{d}");
    let geom = &crate::layout_geometry(&p, g).unwrap()[0];
    let corners = [(0.0, 0.0), (4.0, 0.0), (0.0, 3.0)];
    for (x, y) in crate::hit::path_points(d) {
        let (x, y) = geom.page_to_data(x, y);
        assert!(corners.iter().any(|c| (c.0 - x).abs() < 1e-4 && (c.1 - y).abs() < 1e-4), "({x}, {y})");
    }
}

#[test]
fn the_border_of_a_matrix_goes_round_its_cells_and_round_a_missing_one() {
    let mut p = Project::new();
    let m = p.add_matrix_book("holes");
    {
        let s = &mut p.matrix_book_mut(m).unwrap().sheets[0];
        s.set_dimensions(3, 3, Some((0.0, 2.0, 0.0, 2.0))).unwrap();
        for r in 0..3 {
            for c in 0..3 {
                s.set_value(r, c, (r * 3 + c) as f64).unwrap();
            }
        }
        s.set_value(1, 1, f64::NAN).unwrap();
    }
    let g = p.plot_matrix(FieldTemplate::ContourFill, m, 0).unwrap();
    field_of(&mut p, g).lines = false;
    assert!(strokes(&p, g).is_empty());
    field_of(&mut p, g).border = Some(LineStyle::solid(Color::BLACK, 1.0));
    let border = strokes(&p, g);
    assert_eq!(border.len(), 1);
    // Eight sides round the outside of the four cells, and the four sides that the missing point cuts off them:
    // twelve sides in all, joined into lines.
    let d = &border[0];
    assert_eq!(d.matches('L').count() + d.matches('Z').count(), 12, "{d}");
}

/// The number of subpaths and of closed subpaths of a path.
fn subpaths(d: &str) -> (usize, usize) {
    (d.matches('M').count(), d.matches('Z').count())
}

#[test]
fn the_border_of_a_full_matrix_is_one_closed_line_so_that_a_dash_runs_on() {
    let mut p = Project::new();
    let m = p.add_matrix_book("full");
    {
        let s = &mut p.matrix_book_mut(m).unwrap().sheets[0];
        s.set_dimensions(3, 3, Some((0.0, 2.0, 0.0, 2.0))).unwrap();
        for r in 0..3 {
            for c in 0..3 {
                s.set_value(r, c, (r * 3 + c) as f64).unwrap();
            }
        }
    }
    let g = p.plot_matrix(FieldTemplate::ContourFill, m, 0).unwrap();
    field_of(&mut p, g).lines = false;
    field_of(&mut p, g).border = Some(LineStyle::solid(Color::BLACK, 1.0));
    let border = strokes(&p, g);
    assert_eq!(border.len(), 1);
    assert_eq!(subpaths(&border[0]), (1, 1), "{}", border[0]);
}

/// A full polar grid: angles 0, 30, ..., 330 and radii 1 to 6, with z = radius, so that each level is a circle.
fn full_polar_grid() -> (Project, WindowId) {
    polar_grid(12)
}

/// The same with `angles` steps of 30 degrees: 13 of them have both 0 and 360.
fn polar_grid(angles: usize) -> (Project, WindowId) {
    let (mut x, mut y, mut z) = (Vec::new(), Vec::new(), Vec::new());
    for a in 0..angles as u32 {
        for r in 1..=6 {
            x.push(f64::from(a * 30));
            y.push(f64::from(r));
            z.push(f64::from(r));
        }
    }
    contour_of(&x, &y, &z, true)
}

#[test]
fn the_lines_of_a_polar_grid_closed_round_the_circle_are_the_drawn_ones() {
    let (mut p, g) = full_polar_grid();
    field_of(&mut p, g).lines = true;
    let levels = crate::contour_lines(&p, g, 0).unwrap();
    assert!(!levels.is_empty());
    for level in &levels {
        for (line, closed) in &level.lines {
            // The circle runs through the wedge from 330 to 360 degrees: an open line goes from 0 to 360 (the same
            // place), as the drawing does.
            let (first, last) = (line[0], *line.last().unwrap());
            assert!(!closed && first.0 == 0.0 && last.0 == 360.0 && first.1 == last.1, "{line:?}");
            assert!(line.iter().all(|q| (0.0..=360.0 + 1e-9).contains(&q.0)), "{line:?}");
        }
    }
}

#[test]
fn a_polar_border_of_a_full_grid_has_the_rings_and_no_spoke_at_the_seam() {
    let (mut p, g) = full_polar_grid();
    field_of(&mut p, g).lines = false;
    field_of(&mut p, g).border = Some(LineStyle::solid(Color::BLACK, 1.0));
    let border = strokes(&p, g);
    assert_eq!(border.len(), 1);
    // The inner and the outer ring only: a spoke at 0 degrees would cut the disc.
    assert_eq!(subpaths(&border[0]), (2, 2), "{}", border[0]);
}

#[test]
fn a_polar_border_has_no_spoke_when_the_data_holds_both_0_and_360_degrees() {
    let (mut p, g) = polar_grid(13);
    field_of(&mut p, g).lines = false;
    field_of(&mut p, g).border = Some(LineStyle::solid(Color::BLACK, 1.0));
    let border = strokes(&p, g);
    assert_eq!(border.len(), 1);
    assert_eq!(subpaths(&border[0]), (2, 2), "{}", border[0]);
    assert_eq!(border[0].matches('L').count(), 2 * 11, "twelve corners a ring: {}", border[0]);
    // The same in radians.
    let (mut x, mut y, mut z) = (Vec::new(), Vec::new(), Vec::new());
    for a in 0..=8 {
        for r in 1..=3 {
            x.push(f64::from(a) * std::f64::consts::FRAC_PI_4);
            y.push(f64::from(r));
            z.push(f64::from(r));
        }
    }
    let (mut p, g) = contour_of(&x, &y, &z, true);
    if let argos_core::graph::Coords::Polar(c) = &mut p.graph_mut(g).unwrap().layers[0].coords {
        c.angle_unit = argos_core::graph::AngleUnit::Radians;
    }
    field_of(&mut p, g).lines = false;
    field_of(&mut p, g).border = Some(LineStyle::solid(Color::BLACK, 1.0));
    let border = strokes(&p, g);
    assert_eq!(subpaths(&border[0]), (2, 2), "{}", border[0]);
}

/// The same with the angles as the rows of a matrix, and with a missing value at 360 degrees only.
#[test]
fn the_seam_of_a_polar_matrix_is_border_only_where_a_cell_beside_it_is_missing() {
    let mut p = Project::new();
    let m = p.add_matrix_book("polar");
    {
        let s = &mut p.matrix_book_mut(m).unwrap().sheets[0];
        s.set_dimensions(13, 4, Some((1.0, 4.0, 0.0, 360.0))).unwrap();
        for r in 0..13 {
            for c in 0..4 {
                s.set_value(r, c, c as f64).unwrap();
            }
        }
    }
    let g = p.plot_matrix(FieldTemplate::ContourFill, m, 0).unwrap();
    let polar = argos_core::graph::PolarCoords { radius: argos_core::graph::RadiusColumn::X, ..Default::default() };
    p.graph_mut(g).unwrap().layers[0].coords = argos_core::graph::Coords::Polar(polar);
    field_of(&mut p, g).lines = false;
    field_of(&mut p, g).border = Some(LineStyle::solid(Color::BLACK, 1.0));
    assert_eq!(subpaths(&strokes(&p, g)[0]), (2, 2));
    // Without the two middle radii at 360 the cell between them before the seam is not drawn; the one after it is.
    let s = &mut p.matrix_book_mut(m).unwrap().sheets[0];
    s.set_value(12, 1, f64::NAN).unwrap();
    s.set_value(12, 2, f64::NAN).unwrap();
    let d = strokes(&p, g).remove(0);
    let geom = crate::layout_geometry(&p, g).unwrap().remove(0);
    let on_seam = |r: f64| {
        let want = geom.data_to_page(r, 0.0);
        crate::hit::path_points(&d).iter().any(|q| (q.0 - want.0).hypot(q.1 - want.1) < 0.01)
    };
    assert!(on_seam(2.0) && on_seam(3.0), "{d}");
}

#[test]
fn the_border_of_a_custom_boundary_is_one_closed_line_inside_the_triangles_and_across_their_edge() {
    let border = |bx: &[f64], by: &[f64]| {
        let mut p = Project::new();
        let book = p.add_workbook("boundary");
        let mut col = |v: &[f64], d| p.add_column(book, 0, d, ColumnData::numeric(v.to_vec())).unwrap();
        let x = col(&[0.0, 1.0, 1.0, 0.0, 0.45], Designation::X);
        let y = col(&[0.0, 0.0, 1.0, 1.0, 0.55], Designation::Y);
        let z = col(&[1.0, 2.0, 3.0, 4.0, 5.0], Designation::Z);
        let (bx, by) = (col(bx, Designation::Y), col(by, Designation::Y));
        let g = p.plot_xyz(FieldTemplate::ContourFill, x, y, z).unwrap();
        let field = field_of(&mut p, g);
        field.lines = false;
        field.border = Some(LineStyle::solid(Color::BLACK, 1.0));
        field.xyz.boundary = Some(argos_core::graph::ContourBoundary { x: Some(bx), y: Some(by), z: None });
        let mut border = strokes(&p, g);
        assert_eq!(border.len(), 1);
        border.remove(0)
    };
    // 0.1 + (0.7 - 0.1) is not 0.7 in binary numbers: the sides meet at their corners all the same.
    for (left, right) in [(0.1, 0.7), (0.13, 0.7), (0.17, 0.83), (0.21, 0.77), (0.3, 0.9)] {
        let d = border(&[left, right, right, left], &[0.1, 0.13, 0.9, 0.87]);
        assert_eq!(subpaths(&d), (1, 1), "{left} to {right}: {d}");
        assert_eq!(d.matches('L').count(), 3, "{left} to {right}: {d}");
    }
    // A boundary that leaves the triangles goes on along their edge from where it crosses it.
    let d = border(&[0.1, 1.7, 1.3, 0.1], &[0.1, 0.3, 0.7, 0.9]);
    assert_eq!(subpaths(&d), (1, 1), "{d}");
}

/// The border of a contour of the points with a custom boundary.
fn border_with_boundary(points: &[(f64, f64)], boundary: &[(f64, f64)]) -> String {
    let mut p = Project::new();
    let book = p.add_workbook("boundary");
    let mut col = |v: Vec<f64>, d| p.add_column(book, 0, d, ColumnData::numeric(v)).unwrap();
    let x = col(points.iter().map(|q| q.0).collect(), Designation::X);
    let y = col(points.iter().map(|q| q.1).collect(), Designation::Y);
    let z = col((0..points.len()).map(|i| i as f64).collect(), Designation::Z);
    let bx = col(boundary.iter().map(|q| q.0).collect(), Designation::Y);
    let by = col(boundary.iter().map(|q| q.1).collect(), Designation::Y);
    let g = p.plot_xyz(FieldTemplate::ContourFill, x, y, z).unwrap();
    let field = field_of(&mut p, g);
    field.lines = false;
    field.border = Some(LineStyle::solid(Color::BLACK, 1.0));
    field.xyz.boundary = Some(argos_core::graph::ContourBoundary { x: Some(bx), y: Some(by), z: None });
    let mut border = strokes(&p, g);
    assert_eq!(border.len(), 1);
    border.remove(0)
}

#[test]
fn a_custom_boundary_on_the_edge_of_the_data_is_drawn_once() {
    let square = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
    let inner = [(0.45, 0.55), (0.3, 0.2)];
    let middles = [(0.5, 0.0), (0.2, 0.0), (1.0, 0.7), (0.3, 1.0), (0.0, 0.6)];
    let corners = [&square[..], &inner].concat();
    let split = [&corners[..], &middles].concat();
    // As it is, and turned and moved, where the points in the middle of a side are beside it by a rounding error.
    for angle in [0.0f64, 0.3, 0.7, 1.1, 2.0] {
        let (sin, cos) = angle.sin_cos();
        let turn = |p: &[(f64, f64)]| -> Vec<(f64, f64)> {
            p.iter().map(|q| (3.0 + q.0 * cos - q.1 * sin, 2.0 + q.0 * sin + q.1 * cos)).collect()
        };
        let mut reversed = square;
        reversed.reverse();
        for points in [&corners, &split] {
            for boundary in [square, reversed] {
                let d = border_with_boundary(&turn(points), &turn(&boundary));
                assert_eq!(subpaths(&d), (1, 1), "{angle}: {d}");
                assert_eq!(d.matches('L').count(), 3, "{angle}: {d}");
            }
        }
        // Corners of the boundary in the middle of a side of the data.
        let d = border_with_boundary(&turn(&corners), &turn(&[&square[..1], &[(0.4, 0.0)], &square[1..]].concat()));
        assert_eq!((subpaths(&d), d.matches('L').count()), ((1, 1), 4), "{angle}: {d}");
        // A boundary along a part of the lower side, and one that is longer than it.
        for part in
            [[(0.2, 0.0), (0.7, 0.0), (0.7, 0.6), (0.2, 0.6)], [(-0.5, 0.0), (1.5, 0.0), (1.5, 0.6), (-0.5, 0.6)]]
        {
            let d = border_with_boundary(&turn(&split), &turn(&part));
            assert_eq!(subpaths(&d), (1, 1), "{angle}: {d}");
        }
    }
}

#[test]
fn a_custom_boundary_on_the_edge_of_the_data_is_drawn_once_when_the_ranges_differ_much() {
    let square = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
    let scaled = |p: &[(f64, f64)]| -> Vec<(f64, f64)> { p.iter().map(|q| (q.0 * 1e6, q.1 * 1e-6)).collect() };
    let points = [&square[..], &[(0.45, 0.55), (0.5, 0.0), (0.0, 0.3)]].concat();
    let d = border_with_boundary(&scaled(&points), &scaled(&square));
    assert_eq!((subpaths(&d), d.matches('L').count()), ((1, 1), 3), "{d}");
}

#[test]
fn lines_with_a_point_that_has_no_place_on_a_log_axis_are_neither_drawn_nor_extracted() {
    // X from 0 to 10. The level lines of z = y all start at x = 0; those of z = x are at x = level.
    let graph = |along_x: bool| {
        let mut p = Project::new();
        let m = p.add_matrix_book("log");
        let s = &mut p.matrix_book_mut(m).unwrap().sheets[0];
        s.set_dimensions(11, 11, Some((0.0, 10.0, 0.0, 10.0))).unwrap();
        for r in 0..11 {
            for c in 0..11 {
                s.set_value(r, c, if along_x { c } else { r } as f64).unwrap();
            }
        }
        let g = p.plot_matrix(FieldTemplate::ContourFill, m, 0).unwrap();
        (p, g)
    };
    let count = |p: &Project, g| crate::contour_lines(p, g, 0).unwrap().iter().map(|l| l.lines.len()).sum::<usize>();
    let drawn = |p: &Project, g| strokes(p, g).iter().map(|d| subpaths(d).0).sum::<usize>();
    for along_x in [false, true] {
        let (mut p, g) = graph(along_x);
        let linear = count(&p, g);
        assert!(linear > 3 && drawn(&p, g) == linear);
        let axis = &mut p.graph_mut(g).unwrap().layers[0].x_axis;
        axis.scale = argos_core::graph::ScaleKind::Log10;
        (axis.min, axis.max) = (Some(0.1), Some(10.0));
        assert_eq!(count(&p, g), if along_x { linear } else { 0 });
        assert_eq!(drawn(&p, g), count(&p, g));
    }
}

#[test]
fn angles_of_scattered_polar_points_are_read_from_their_range_and_not_turned_below_zero() {
    let mut p = Project::new();
    let book = p.add_workbook("polar scatter");
    let n = 40;
    let angles: Vec<f64> = (0..n).map(|i| f64::from(i * 37 % 360)).collect();
    let radii: Vec<f64> = (0..n).map(|i| f64::from(1 + i * 7 % 5)).collect();
    let mut col = |v: &[f64], d| p.add_column(book, 0, d, ColumnData::numeric(v.to_vec())).unwrap();
    let (x, y, z) = (col(&angles, Designation::X), col(&radii, Designation::Y), col(&radii, Designation::Z));
    let g = p.plot_xyz_polar(x, y, z).unwrap();
    field_of(&mut p, g).lines = true;
    let levels = crate::contour_lines(&p, g, 0).unwrap();
    let mut widest = 0.0f64;
    for level in &levels {
        for (line, _) in &level.lines {
            // The first angle is in the data's range; the following ones continue the line by whole turns past it.
            assert!((0.0..360.0).contains(&line[0].0), "{line:?}");
            for w in line.windows(2) {
                // No step is longer than half a turn: a line round the circle is not cut into pieces.
                assert!((w[1].0 - w[0].0).abs() <= 180.0 + 1e-9, "{w:?}");
            }
            widest = line.iter().fold(widest, |m, q| m.max(q.0));
        }
    }
    assert!(widest > 180.0, "a point above half a turn is read as such: {widest}");
}

#[test]
fn extracted_lines_are_refused_for_a_contour_without_lines_and_for_a_3d_surface() {
    let (mut p, g) = full_polar_grid();
    field_of(&mut p, g).lines = false;
    let err = crate::contour_lines(&p, g, 0).unwrap_err();
    assert!(err.contains("lines"), "{err}");
    field_of(&mut p, g).lines = true;
    assert!(crate::contour_lines(&p, g, 0).is_ok());
    p.graph_mut(g).unwrap().layers[0].coords = argos_core::graph::Coords::Space3d(Default::default());
    let err = crate::contour_lines(&p, g, 0).unwrap_err();
    assert!(err.contains("Only a contour plot"), "{err}");
}

#[test]
fn extracted_lines_of_a_plane_are_vertical_at_their_levels() {
    let mut p = Project::new();
    let book = p.add_workbook("plane");
    let pts: Vec<[f64; 2]> = (0..40).map(|i| [f64::from(i * 37 % 101) / 10.0, f64::from(i * 53 % 97) / 10.0]).collect();
    let col = |p: &mut Project, d, k: usize| {
        p.add_column(book, 0, d, ColumnData::numeric(pts.iter().map(|q| if k == 2 { q[0] } else { q[k] }).collect()))
    };
    let (x, y, z) = (col(&mut p, Designation::X, 0), col(&mut p, Designation::Y, 1), col(&mut p, Designation::Z, 2));
    let g = p.plot_xyz(FieldTemplate::ContourFill, x.unwrap(), y.unwrap(), z.unwrap()).unwrap();
    let levels = crate::contour_lines(&p, g, 0).unwrap();
    assert!(levels.len() >= 3, "{}", levels.len());
    for level in &levels {
        assert!(!level.lines.is_empty(), "level {}", level.level);
        for (line, _) in &level.lines {
            for q in line {
                assert!((q.0 - level.level).abs() < 1e-9, "({}, {}) at level {}", q.0, q.1, level.level);
            }
        }
    }
}

#[test]
fn extracted_columns_separate_lines_of_one_level_by_an_empty_row_and_close_a_loop() {
    let levels = vec![
        ContourLevel {
            level: 2.5,
            lines: vec![(vec![(0.0, 0.0), (1.0, 0.0)], false), (vec![(5.0, 5.0), (6.0, 5.0), (6.0, 6.0)], true)],
        },
        ContourLevel { level: 3.0, lines: Vec::new() },
    ];
    let columns = crate::contour_columns(&levels);
    assert_eq!(columns.len(), 1, "a level without lines has no columns");
    let (level, xs, ys) = &columns[0];
    assert_eq!(*level, 2.5);
    assert_eq!(xs.len(), 2 + 1 + 4);
    assert!(xs[2].is_nan() && ys[2].is_nan(), "the empty row");
    assert_eq!(xs[..2], [0.0, 1.0]);
    assert_eq!(ys[..2], [0.0, 0.0]);
    assert_eq!((xs[6], ys[6]), (5.0, 5.0), "the closed line returns to its first point");
}
