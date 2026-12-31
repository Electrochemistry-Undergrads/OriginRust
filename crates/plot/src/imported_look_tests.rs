//! What the graphs of imported projects need beyond Argos's own templates (T744).

use super::*;
use crate::scene::{Item, Stroke};
use argos_core::column::ColumnData;
use argos_core::graph::*;
use argos_core::point_style::{PointColors, PointStyle};
use argos_core::shape::{Shape, ShapeKind};
use argos_core::template::{FieldTemplate, Template};
use argos_core::{Color, ColumnId, Designation};

const GREEN: Color = Color { r: 0, g: 200, b: 0, a: 255 };
const GOLD: Color = Color { r: 250, g: 200, b: 10, a: 255 };

/// A graph of columns on x = 1, 2, 3 without a legend.
fn graph(template: Template, ys: &[&[f64]]) -> (Project, WindowId, Vec<ColumnId>) {
    let mut p = Project::new();
    let book = p.add_workbook("Data");
    let x = (1..=ys[0].len()).map(|i| i as f64).collect();
    p.add_column(book, 0, Designation::X, ColumnData::numeric(x)).unwrap();
    let ids: Vec<ColumnId> =
        ys.iter().map(|y| p.add_column(book, 0, Designation::Y, ColumnData::numeric(y.to_vec())).unwrap()).collect();
    let g = p.plot_columns(template, &ids).unwrap();
    layer(&mut p, g).legend.visible = false;
    (p, g, ids)
}

fn layer(p: &mut Project, g: WindowId) -> &mut Layer {
    &mut p.graph_mut(g).unwrap().layers[0]
}

fn drawn(p: &Project, g: WindowId) -> Vec<Item> {
    graph_scene(p, g).unwrap().layers.remove(0).plots
}

fn rects(items: &[Item]) -> Vec<(Rect, Color, Option<Stroke>)> {
    items
        .iter()
        .filter_map(|i| match i {
            Item::Rect { rect, fill: Some(c), stroke } => Some((*rect, *c, stroke.clone())),
            _ => None,
        })
        .collect()
}

fn texts(p: &Project, g: WindowId) -> Vec<String> {
    let svg = render_svg(p, g).unwrap();
    let d = roxmltree::Document::parse(&svg).unwrap();
    d.descendants().filter(|n| n.has_tag_name("text")).filter_map(|n| n.text()).map(String::from).collect()
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 0.02, "{a} is not {b}");
}

// ----- bars -----------------------------------------------------------------------------------

#[test]
fn a_bar_can_have_a_style_of_its_own_over_the_colour_list() {
    let (mut p, g, _) = graph(Template::Column, &[&[1.0, 2.0, 3.0]]);
    let plot = &mut layer(&mut p, g).plots[0];
    plot.decor.colors = Some(PointColors { colors: vec![Color::RED, Color::BLUE], by: None, levels: None });
    let own = PointStyle { row: 1, color: Some(GREEN), border: Some(GOLD), ..Default::default() };
    plot.decor.points = vec![own];
    let bars = rects(&drawn(&p, g));
    assert_eq!(bars.iter().map(|b| b.1).collect::<Vec<_>>(), [Color::RED, GREEN, Color::RED]);
    assert_eq!(bars[1].2.as_ref().map(|s| s.color), Some(GOLD));
    assert_ne!(bars[0].2.as_ref().map(|s| s.color), Some(GOLD));
}

#[test]
fn columns_outside_a_group_take_the_whole_room() {
    let (mut p, g, _) = graph(Template::Column, &[&[1.0, 2.0], &[3.0, 1.0]]);
    layer(&mut p, g).plots.iter_mut().for_each(|p| p.group = None);
    let side_by_side = rects(&drawn(&p, g));
    layer(&mut p, g).bars.by_group = true;
    let over = rects(&drawn(&p, g));
    near(over[0].0.x, over[2].0.x);
    near(over[0].0.w, 2.0 * side_by_side[0].0.w);
    // the members of one group still share it
    layer(&mut p, g).plots.iter_mut().for_each(|p| p.group = Some(1));
    assert_eq!(rects(&drawn(&p, g)), side_by_side);
}

#[test]
fn bars_on_a_logarithmic_axis_are_equally_wide() {
    let (mut p, g, ids) = graph(Template::Column, &[&[1.0, 2.0, 3.0]]);
    let x = layer(&mut p, g).plots[0].x.unwrap();
    p.column_mut(x).unwrap().data = ColumnData::numeric(vec![1.0, 10.0, 100.0]);
    let l = layer(&mut p, g);
    l.bars.gap_pct = 50.0;
    (l.x_axis.scale, l.x_axis.min, l.x_axis.max) = (ScaleKind::Log10, Some(0.1), Some(1000.0));
    let bars = rects(&drawn(&p, g));
    // bars of 50 % touch
    near(bars[0].0.w, bars[2].0.w);
    near(bars[0].0.x + bars[0].0.w, bars[1].0.x);
    assert_eq!(ids.len(), 1);
}

#[test]
fn histogram_bars_can_have_a_gap() {
    let (mut p, g, _) = graph(Template::Histogram, &[&[1.0, 1.2, 2.1, 2.2, 2.3, 3.4]]);
    layer(&mut p, g).plots[0].hist =
        HistogramStyle { bin_size: Some(1.0), begin: Some(1.0), end: Some(4.0), gap_pct: None, ..Default::default() };
    let bars = |p: &Project| {
        let bar = |i: &Item| if let Item::Rect { rect, .. } = i { Some(*rect) } else { None };
        drawn(p, g).iter().filter_map(bar).collect::<Vec<_>>()
    };
    let touching = bars(&p);
    near(touching[0].x + touching[0].w, touching[1].x);
    layer(&mut p, g).plots[0].hist.gap_pct = Some(20.0);
    near(bars(&p)[0].w, 0.8 * touching[0].w);
}

// ----- symbols and errors ---------------------------------------------------------------------

#[test]
fn symbol_sizes_follow_a_column_by_a_factor() {
    let (mut p, g, ids) = graph(Template::Scatter, &[&[1.0, 2.0, 3.0], &[2.0, 4.0, 8.0]]);
    let l = layer(&mut p, g);
    l.plots.truncate(1);
    l.plots[0].size_from = Some(ids[1]);
    l.plots[0].decor.size_per_value = Some(2.0);
    l.plots[0].symbol.shape = SymbolShape::Square;
    l.plots[0].symbol.edge_width_pt = 0.0;
    let widths: Vec<f64> = drawn(&p, g)
        .iter()
        .filter_map(|i| match i {
            Item::Path { d, fill: Some(_), .. } => {
                let x: Vec<f64> = hit::path_points(d).iter().map(|q| q.0).collect();
                Some(x.iter().fold(f64::MIN, |a, b| a.max(*b)) - x.iter().fold(f64::MAX, |a, b| a.min(*b)))
            }
            _ => None,
        })
        .collect();
    assert_eq!(widths.len(), 3);
    near(widths[1] / widths[0], 2.0);
    near(widths[2] / widths[0], 4.0);
}

#[test]
fn the_lower_half_of_an_error_can_have_its_own_column_and_errors_can_be_a_band() {
    let (mut p, g, ids) = graph(Template::Line, &[&[5.0, 5.0, 5.0], &[1.0; 3], &[2.0; 3]]);
    let l = layer(&mut p, g);
    l.plots.truncate(1);
    l.plots[0].y_error = Some(ids[1]);
    l.plots[0].error.minus_column = Some(ids[2]);
    l.plots[0].error.color = Some(GREEN);
    let reach = |p: &Project, c: Color| {
        let geometry = &layout_geometry(p, g).unwrap()[0];
        let ys: Vec<f64> = drawn(p, g)
            .iter()
            .filter_map(|i| match i {
                Item::Path { d, fill, stroke } if *fill == Some(c) || stroke.as_ref().is_some_and(|s| s.color == c) => {
                    Some(hit::path_points(d))
                }
                _ => None,
            })
            .flatten()
            .map(|q| q.1)
            .collect();
        let (top, low) = (geometry.data_to_page(1.0, 6.0).1, geometry.data_to_page(1.0, 3.0).1);
        near(ys.iter().fold(f64::MAX, |a, b| a.min(*b)), top);
        near(ys.iter().fold(f64::MIN, |a, b| a.max(*b)), low);
    };
    reach(&p, GREEN);
    layer(&mut p, g).plots[0].error.band = Some(GOLD);
    reach(&p, GOLD);
    assert!(!format!("{:?}", drawn(&p, g)).contains(&format!("{GREEN:?}")), "a band replaces the bars");
}

#[test]
fn data_labels_have_the_format_of_the_worksheet() {
    let (mut p, g, ids) = graph(Template::Column, &[&[1.0, 2.5]]);
    p.column_mut(ids[0]).unwrap().format = argos_core::format::NumberFormat::Decimal(2);
    layer(&mut p, g).plots[0].decor.labels.enable = true;
    let t = texts(&p, g);
    assert!(t.contains(&"1.00".to_string()) && t.contains(&"2.50".to_string()), "{t:?}");
}

// ----- axes -----------------------------------------------------------------------------------

#[test]
fn a_text_column_can_be_an_axis_of_categories() {
    let (mut p, g, _) = graph(Template::Scatter, &[&[1.0, 2.0, 3.0, 4.0]]);
    let x = layer(&mut p, g).plots[0].x.unwrap();
    p.column_mut(x).unwrap().data = ColumnData::text(["b", "a", "b", "c"].map(String::from).to_vec());
    layer(&mut p, g).x_axis.tick_label_source = TickLabelSource::Categories;
    let labels: Vec<String> = texts(&p, g).into_iter().filter(|t| ["a", "b", "c"].contains(&t.as_str())).collect();
    assert_eq!(labels, ["b", "a", "c"]);
    let geometry = &layout_geometry(&p, g).unwrap()[0];
    assert!(geometry.x.min > 0.0 && geometry.x.max < 4.0, "three places, not four rows");
}

#[test]
fn a_break_can_be_followed_by_a_logarithmic_part() {
    let mut a = ticks::tests_axis();
    (a.min, a.max, a.major_step, a.minor_ticks) = (Some(0.0), Some(1000.0), Some(1.0), 0);
    let cut = AxisBreak::new(2.0, 10.0);
    a.axis_breaks = vec![AxisBreak { auto_position: false, log_after: true, minor_after: Some(1), ..cut }];
    let r = ticks::resolve_axis(&a, None);
    let after: Vec<f64> = r.major.iter().copied().filter(|v| *v >= 10.0).collect();
    assert_eq!(after, [10.0, 100.0, 1000.0]);
    let at = |v: f64| r.to_unit(v);
    near(at(100.0) - at(10.0), at(1000.0) - at(100.0));
    // one minor tick stands in the middle of the values of a decade
    assert!(r.minor.contains(&55.0) && r.minor.contains(&550.0), "{:?}", r.minor);
}

#[test]
fn log_labels_can_be_divided_and_ticks_set_apart_in_decades() {
    let mut a = ticks::tests_axis();
    (a.scale, a.min, a.max) = (ScaleKind::Log10, Some(1.0), Some(1e6));
    a.tick_label_divisor = 1000.0;
    a.tick_format = TickFormat::Scientific(0);
    a.major_step = Some(3.0);
    let r = ticks::resolve_axis(&a, None);
    assert_eq!(r.major, [1.0, 1e3, 1e6]);
    assert_eq!(r.labels.len(), 3);
    assert!(r.labels[1].starts_with("10\\+(0"), "{:?}", r.labels);
}

#[test]
fn a_step_longer_than_the_axis_marks_its_ends() {
    let mut a = ticks::tests_axis();
    (a.min, a.max, a.major_step) = (Some(2.0), Some(5.0), Some(10.0));
    assert_eq!(ticks::resolve_axis(&a, None).major, [2.0, 5.0]);
}

#[test]
fn automatic_scientific_labels_have_as_many_digits_as_they_need() {
    let mut a = ticks::tests_axis();
    (a.min, a.max, a.major_step, a.tick_format) = (Some(0.0), Some(3000.0), Some(1500.0), TickFormat::ScientificAuto);
    let labels = ticks::resolve_axis(&a, None).labels;
    assert!(labels[1].starts_with("1.5") && labels[2].starts_with("3.0"), "{labels:?}");
}

#[test]
fn a_title_put_somewhere_by_hand_stays_there() {
    let (mut p, g, _) = graph(Template::Line, &[&[1.0, 2.0]]);
    let l = layer(&mut p, g);
    (l.x_axis.title, l.x_axis.title_distance_pt) = (Some("Here".into()), Some(80.0));
    p.graph_mut(g).unwrap().page.style.keep_frames = true;
    let place = |p: &Project| {
        let svg = render_svg(p, g).unwrap();
        let d = roxmltree::Document::parse(&svg).unwrap();
        let t = d.descendants().find(|n| n.text() == Some("Here") && n.has_tag_name("text")).unwrap();
        t.attribute("y").and_then(|y| y.parse::<f64>().ok()).unwrap()
    };
    let first = place(&p);
    layer(&mut p, g).x_axis.title_distance_pt = Some(90.0);
    near(place(&p) - first, 10.0);
}

// ----- legends and shapes ---------------------------------------------------------------------

#[test]
fn a_legend_can_show_a_line_that_belongs_to_no_plot_and_have_its_own_spacing() {
    let (mut p, g, _) = graph(Template::Line, &[&[1.0, 2.0]]);
    let legend = &mut layer(&mut p, g).legend;
    legend.visible = true;
    legend.text = Some("\\l(1) one\n\\l(O LineStyle:1,LineColor:#FAC80A,LineWidth:3) other".into());
    legend.frame = true;
    (legend.frame_line, legend.row_step) = (Some((GREEN, 2.0)), Some(1.5));
    let overlay = |p: &Project| graph_scene(p, g).unwrap().layers.remove(0).overlay;
    let sample = overlay(&p).into_iter().find_map(|i| match i {
        Item::Path { stroke: Some(s), .. } if s.color == GOLD => Some(s.width),
        _ => None,
    });
    assert_eq!(sample, Some(3.0));
    let boxed = |p: &Project| {
        overlay(p).into_iter().find_map(|i| match i {
            Item::Rect { rect, stroke: Some(s), .. } if s.color == GREEN && s.width == 2.0 => Some(rect.h),
            _ => None,
        })
    };
    let tall = boxed(&p).expect("a frame");
    let size = layer(&mut p, g).legend.font.size_pt;
    layer(&mut p, g).legend.row_step = Some(1.0);
    near(tall - boxed(&p).expect("a frame"), 2.0 * 0.5 * size);
}

#[test]
fn a_shape_can_lie_behind_the_data() {
    let (mut p, g, _) = graph(Template::Line, &[&[1.0, 2.0]]);
    let mut shape = Shape::new(ShapeKind::Rectangle, (0.2, 0.2), (0.8, 0.8));
    (shape.fill, shape.behind_data) = (Some(GOLD), true);
    layer(&mut p, g).shapes = vec![shape];
    let is_gold =
        |i: &Item| matches!(i, Item::Rect { fill: Some(c), .. } | Item::Path { fill: Some(c), .. } if *c == GOLD);
    let scene = graph_scene(&p, g).unwrap();
    assert_eq!(scene.layers[0].plots.iter().position(is_gold), Some(0));
    assert!(!scene.layers[0].overlay.iter().any(is_gold));
    layer(&mut p, g).shapes[0].behind_data = false;
    let scene = graph_scene(&p, g).unwrap();
    assert!(!scene.layers[0].plots.iter().any(is_gold) && scene.layers[0].overlay.iter().any(is_gold));
}

// ----- heat maps of worksheet cells -----------------------------------------------------------

/// A heat map of the 3 rows below the first one of two columns, with levels 0, 1, 2 and 4.
fn cells() -> (Project, WindowId) {
    let (mut p, g, ids) = graph(Template::Line, &[&[9.0, 0.5, 1.5, 3.0], &[9.0, 5.0, f64::NAN, 1.0]]);
    let mut other = Project::new();
    let m = other.add_matrix_book("m");
    let made = other.plot_matrix(FieldTemplate::HeatMap, m, 0).unwrap();
    let mut field = other.graph(made).unwrap().layers[0].field.clone().unwrap();
    field.source = FieldSource::Cells { columns: ids, first_row: 1, end_row: 4, rows_along_x: false };
    field.table = Some(LevelTable {
        values: vec![0.0, 1.0, 2.0, 4.0],
        colors: vec![Color::RED, GREEN, Color::BLUE],
        below: None,
        above: Some(GOLD),
        missing: None,
        lines: Vec::new(),
        labels: Vec::new(),
    });
    let l = layer(&mut p, g);
    l.plots.clear();
    l.field = Some(field);
    (p, g)
}

#[test]
fn cells_stand_at_whole_numbers_with_the_colours_of_their_levels() {
    let (mut p, g) = cells();
    let geometry = layout_geometry(&p, g).unwrap().remove(0);
    // half a cell beyond the outer ones, and the margin that the axis asks for
    assert!((0.3..=0.5).contains(&geometry.x.min) && (2.5..=2.7).contains(&geometry.x.max));
    assert_eq!((geometry.y.min, geometry.y.max), (0.5, 3.5));
    let at = |p: &Project, x: f64, y: f64| {
        let q = layout_geometry(p, g).unwrap()[0].data_to_page(x, y);
        rects(&drawn(p, g))
            .into_iter()
            .find(|(r, ..)| q.0 > r.x && q.0 < r.x + r.w && q.1 > r.y && q.1 < r.y + r.h)
            .map(|r| r.1)
    };
    let all = [(1.0, 1.0), (1.0, 2.0), (1.0, 3.0), (2.0, 1.0), (2.0, 2.0), (2.0, 3.0)];
    let colors = |p: &Project, turned: bool| all.map(|(x, y)| if turned { at(p, y, x) } else { at(p, x, y) });
    let expected = [Some(Color::RED), Some(GREEN), Some(Color::BLUE), Some(GOLD), None, Some(GREEN)];
    assert_eq!(colors(&p, false), expected);
    if let Some(FieldSource::Cells { rows_along_x, .. }) = layer(&mut p, g).field.as_mut().map(|f| &mut f.source) {
        *rows_along_x = true;
    }
    assert_eq!(colors(&p, true), expected);
}

#[test]
fn a_colour_scale_can_be_placed_and_labelled() {
    let (mut p, g) = cells();
    let place = ScalePlace {
        x: 1.1,
        y: 0.25,
        height: 0.5,
        width_pt: 12.0,
        ends: false,
        ticks: true,
        labels: ScaleLabels::Every { step: 2 },
    };
    layer(&mut p, g).field.as_mut().unwrap().scale.place = Some(place);
    let frame = layout_geometry(&p, g).unwrap()[0].frame;
    let scene = graph_scene(&p, g).unwrap().layers.remove(0);
    let bar: Vec<_> = rects(&scene.overlay).into_iter().filter(|r| r.1 != Color::WHITE).collect();
    assert_eq!(bar.len(), 3, "one cell for each band");
    let top = bar.iter().map(|b| b.0.y).fold(f64::MAX, f64::min);
    near(top, frame.y + 0.25 * frame.h);
    let low = bar.iter().map(|b| b.0.y + b.0.h).fold(f64::MIN, f64::max);
    // the cells reach a little over each other
    assert!((low - top - 0.5 * frame.h).abs() < 1.0);
    near(bar[0].0.x, frame.x + 1.1 * frame.w);
    near(bar[0].0.w, 12.0);
    let numbers = |p: &Project| {
        let right = |i: &Item| match i {
            Item::Text(t) if t.x > frame.x + frame.w => Some(t.text.clone()),
            _ => None,
        };
        let items = graph_scene(p, g).unwrap().layers.remove(0).overlay;
        items.iter().filter_map(right).filter_map(|t| t.parse::<f64>().ok()).collect::<Vec<_>>()
    };
    // every second level, and always the highest
    assert_eq!(numbers(&p), [0.0, 2.0, 4.0]);
    layer(&mut p, g).field.as_mut().unwrap().scale.place = Some(ScalePlace { labels: ScaleLabels::Round, ..place });
    assert_eq!(numbers(&p).first(), Some(&0.0));
    assert!(numbers(&p).contains(&0.5));
}

#[test]
fn symbols_can_take_their_colours_from_levels() {
    let (mut p, g, ids) = graph(Template::Scatter, &[&[1.0, 2.0, 3.0], &[0.5, 9.0, -1.0]]);
    let table = LevelTable {
        values: vec![0.0, 1.0],
        colors: vec![GREEN],
        below: Some(GOLD),
        above: None,
        missing: None,
        lines: Vec::new(),
        labels: Vec::new(),
    };
    let l = layer(&mut p, g);
    l.plots.truncate(1);
    let own = l.plots[0].symbol.color;
    l.plots[0].decor.colors = Some(PointColors { colors: Vec::new(), by: Some(ids[1]), levels: Some(table) });
    let fills: Vec<Color> = drawn(&p, g)
        .iter()
        .filter_map(|i| match i {
            Item::Path { fill: Some(c), .. } => Some(*c),
            _ => None,
        })
        .collect();
    assert_eq!(fills, [GREEN, own, GOLD]);
}

/// The corners of a path of straight lines.
fn corners(i: &Item) -> Vec<(f64, f64)> {
    match i {
        Item::Path { d, .. } => crate::hit::path_points(d),
        _ => Vec::new(),
    }
}

#[test]
fn a_plot_is_filled_down_to_the_next_one() {
    let (mut p, g, _) = graph(Template::Line, &[&[5.0, 6.0, 5.0], &[1.0, 2.0, 1.0]]);
    for plot in &mut layer(&mut p, g).plots {
        plot.decor.fill_under = Some(GREEN);
        plot.decor.fill_under_mode = FillUnderMode::ToNextPlot;
    }
    let items = drawn(&p, g);
    let filled: Vec<_> =
        items.iter().filter(|i| matches!(i, Item::Path { fill: Some(c), .. } if *c == GREEN)).collect();
    assert_eq!(filled.len(), 1, "the last plot has nothing to be filled to");
    let geom = layout_geometry(&p, g).unwrap().remove(0);
    let want =
        [(1.0, 5.0), (2.0, 6.0), (3.0, 5.0), (3.0, 1.0), (2.0, 2.0), (1.0, 1.0)].map(|(x, y)| geom.data_to_page(x, y));
    let got = corners(filled[0]);
    assert!(want.iter().all(|w| got.iter().any(|g| (g.0 - w.0).abs() < 0.02 && (g.1 - w.1).abs() < 0.02)), "{got:?}");
    assert!(got.iter().all(|q| want.iter().any(|w| (q.0 - w.0).abs() < 0.02)), "nothing beyond the curves");
}

#[test]
fn a_box_chart_draws_the_parts_that_are_on() {
    let (mut p, g, _) = graph(Template::BoxChart, &[&[1.0, 2.0, 3.0, 4.0, 5.0]]);
    let boxes = |p: &Project| drawn(p, g).iter().filter(|i| matches!(i, Item::Rect { .. })).count();
    let paths = |p: &Project| drawn(p, g).iter().filter(|i| matches!(i, Item::Path { .. })).count();
    let (box_only, usual) = (boxes(&p), paths(&p));
    assert_eq!(box_only, 1);
    let look = |p: &mut Project, f: &dyn Fn(&mut argos_core::distribution_look::BoxLook)| {
        f(&mut layer(p, g).plots[0].decor.boxes);
    };
    look(&mut p, &|b| b.show_points = true);
    assert_eq!((boxes(&p), paths(&p)), (1, usual + 1), "the points are one more path");
    look(&mut p, &|b| b.fill = Some(GOLD));
    assert_eq!(rects(&drawn(&p, g))[0].1, GOLD);
    look(&mut p, &|b| {
        (b.show_box, b.show_points, b.mean_filled, b.mean_color) = (false, false, true, Some(GREEN));
    });
    assert_eq!((boxes(&p), paths(&p)), (0, 1), "only the mean is left");
    assert!(matches!(&drawn(&p, g)[0], Item::Path { fill: Some(c), .. } if *c == GREEN));
}

#[test]
fn the_curve_over_a_histogram_counts_like_its_bars() {
    use argos_core::distribution_look::{DistributionCurve, HistogramCurve};
    let values: Vec<f64> = (1..=200).map(|i| 50.0 + 10.0 * (i as f64 * 0.7).sin() + (i % 7) as f64).collect();
    let (mut p, g, _) = graph(Template::Histogram, &[&values]);
    let plot = &mut layer(&mut p, g).plots[0];
    plot.hist =
        HistogramStyle { bin_size: Some(4.4), begin: Some(28.0), end: Some(76.4), gap_pct: None, ..Default::default() };
    plot.decor.distribution_curve = Some(HistogramCurve { color: Some(GOLD), ..DistributionCurve::Normal.into() });
    let area = |p: &Project| {
        let geom = layout_geometry(p, g).unwrap().remove(0);
        let items = drawn(p, g);
        let curve = items.iter().find(|i| matches!(i, Item::Path { stroke: Some(s), .. } if s.color == GOLD)).unwrap();
        let ((x0, y0), (x1, y1)) = (geom.data_to_page(0.0, 0.0), geom.data_to_page(1.0, 1.0));
        let points: Vec<_> = corners(curve).iter().map(|q| ((q.0 - x0) / (x1 - x0), (q.1 - y0) / (y1 - y0))).collect();
        points.windows(2).map(|w| (w[1].0 - w[0].0) * (w[0].1 + w[1].1) / 2.0).sum::<f64>()
    };
    let near = |a: f64, b: f64| assert!((a / b - 1.0).abs() < 0.02, "{a} {b}");
    near(area(&p), 200.0 * 4.4);
    // Origin counts with the bins it would choose itself when their number was given
    layer(&mut p, g).plots[0].decor.distribution_curve.as_mut().unwrap().automatic_bin_size = true;
    near(area(&p), 200.0 * 5.0);
}

/// A curve far below the bars (a typed mean of 50 over values 1 to 10) must not pull the bottom of a logarithmic
/// Y axis down: its sampled points inside the bars are tiny, and the range only reaches higher (T806, 14.37).
#[test]
fn a_curve_far_below_the_bars_leaves_the_logarithmic_y_range_as_without_it() {
    use argos_core::distribution_look::{DistributionCurve, HistogramCurve};
    let values: Vec<f64> = (1..=10).map(|i| i as f64).collect();
    let (mut p, g, _) = graph(Template::Histogram, &[&values]);
    layer(&mut p, g).y_axis.scale = ScaleKind::Log10;
    let range = |p: &Project| {
        let l = &p.graph(g).unwrap().layers[0];
        crate::data::axis_range(crate::data::collect(p, l).plots.iter(), crate::data::Dim::Y, l.y_axis.scale)
    };
    let without = range(&p);
    assert!(without.is_some());
    let normal = HistogramCurve { p1: Some(50.0), p2: Some(2.0), ..DistributionCurve::Normal.into() };
    layer(&mut p, g).plots[0].decor.distribution_curve = Some(normal);
    let curve_points = crate::data::collect(&p, &p.graph(g).unwrap().layers[0]).plots[0].distribution.clone();
    assert!(curve_points.is_some_and(|c| c.iter().any(|&(x, y)| (1.0..=10.0).contains(&x) && y > 0.0 && y < 1e-20)));
    assert_eq!(range(&p), without);
}
