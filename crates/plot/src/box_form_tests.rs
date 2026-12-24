//! The ranges and shapes of box charts (T783; graphing spec 14.36): what is drawn is read back from the scene in axis
//! units and compared with the numbers of `argos_calc::boxstats`, which `boxstats_reference.rs` checks against scipy.

use super::*;
use crate::scene::Item;
use argos_calc::boxstats::{Spread, limits, median_notch};
use argos_core::box_form::*;
use argos_core::column::ColumnData;
use argos_core::distribution_look::BoxLook;
use argos_core::graph::*;
use argos_core::template::Template;
use argos_core::{Color, ColumnId, Designation};

/// Sorted, with ties, one value beyond 1.5 and one beyond 3 interquartile ranges.
const VALUES: [f64; 16] =
    [12.0, 15.0, 15.0, 15.0, 17.0, 18.0, 18.0, 19.0, 21.0, 22.0, 22.0, 24.0, 25.0, 31.5, 38.0, 58.0];
const RED: Color = Color::RED;

fn graph(columns: &[&[f64]]) -> (Project, WindowId) {
    let mut p = Project::new();
    let book = p.add_workbook("Data");
    let ids: Vec<ColumnId> = columns
        .iter()
        .map(|y| p.add_column(book, 0, Designation::Y, ColumnData::numeric(y.to_vec())).unwrap())
        .collect();
    let g = p.plot_columns(Template::BoxChart, &ids).unwrap();
    layer(&mut p, g).legend.visible = false;
    (p, g)
}

fn layer(p: &mut Project, g: WindowId) -> &mut Layer {
    &mut p.graph_mut(g).unwrap().layers[0]
}

fn with_form(p: &mut Project, g: WindowId, change: impl Fn(&mut BoxForm)) {
    let l = layer(p, g);
    let mut form = l.plots[0].decor.boxes.form.clone();
    change(&mut form);
    set_form(l, &form);
}

/// The form with nothing but the shape and the whiskers.
fn bare() -> BoxForm {
    let outliers = OutlierLook { show: false, ..Default::default() };
    BoxForm { outliers, end_marks: false, median_line: false, mean_symbol: false, ..Default::default() }
}

fn items(p: &Project, g: WindowId) -> Vec<Item> {
    graph_scene(p, g).unwrap().layers.remove(0).plots
}

type Point = (f64, f64);

/// The points of the path data of an item, in axis units; a rectangle gives its corners.
fn points(p: &Project, g: WindowId, item: &Item) -> Vec<Point> {
    let geom = layout_geometry(p, g).unwrap().remove(0);
    let ((x0, y0), (x1, y1)) = (geom.data_to_page(0.0, 0.0), geom.data_to_page(1.0, 1.0));
    let page: Vec<Point> = match item {
        Item::Rect { rect: r, .. } => vec![(r.x, r.y), (r.x + r.w, r.y + r.h)],
        Item::Path { d, .. } => {
            let numbers: Vec<f64> = d
                .split(|c: char| c.is_ascii_alphabetic() || c == ' ' || c == ',')
                .filter(|t| !t.is_empty())
                .map(|t| t.parse().unwrap())
                .collect();
            numbers.chunks(2).map(|c| (c[0], c[1])).collect()
        }
        _ => panic!("not a shape"),
    };
    page.iter().map(|q| ((q.0 - x0) / (x1 - x0), (q.1 - y0) / (y1 - y0))).collect()
}

fn near(got: Point, want: Point) {
    assert!((got.0 - want.0).abs() < 0.01 && (got.1 - want.1).abs() < 0.15, "{got:?} is not {want:?}");
}

/// The shape and the lines of the one box of the form.
fn shape_and_lines(form: BoxForm) -> (Vec<Point>, Vec<Point>) {
    let (mut p, g) = graph(&[&VALUES]);
    with_form(&mut p, g, |f| *f = form.clone());
    let drawn = items(&p, g);
    assert_eq!(drawn.len(), 2, "the shape and the lines");
    (points(&p, g, &drawn[0]), points(&p, g, &drawn[1]))
}

#[test]
fn the_box_and_the_whiskers_reach_over_the_chosen_ranges() {
    for (kind, spread) in [
        (RangeKind::Se, Spread::Se(2.0)),
        (RangeKind::Sd, Spread::Sd(2.0)),
        (RangeKind::Constant, Spread::Constant(2.0)),
        (RangeKind::Custom, Spread::Percentiles(30.0)),
        (RangeKind::Perc25To75, Spread::Percentiles(25.0)),
    ] {
        let range = BoxRange { coef: 2.0, p: 30.0, ..kind.into() };
        let whisker = RangeKind::MinMax.into();
        let (shape, lines) = shape_and_lines(BoxForm { range, whisker, ..bare() });
        let (low, high) = limits(&VALUES, spread).unwrap();
        near(shape[0], (0.6, high));
        near(shape[1], (1.4, low));
        // up from the box and down from it, unless the box reaches further than the whisker
        if high < 58.0 {
            near(lines[0], (1.0, high));
        }
        near(lines[1], (1.0, 58.0));
        near(lines[3], (1.0, 12.0));
    }
    for (kind, spread) in [
        (RangeKind::Perc10To90, Spread::Percentiles(10.0)),
        (RangeKind::Perc5To95, Spread::Percentiles(5.0)),
        (RangeKind::Perc1To99, Spread::Percentiles(1.0)),
        (RangeKind::Outlier, Spread::Outlier(3.0)),
        (RangeKind::Sd, Spread::Sd(3.0)),
        (RangeKind::Confidence, Spread::Confidence(99.0)),
    ] {
        let whisker = BoxRange { coef: 3.0, level: 99.0, ..kind.into() };
        let (_, lines) = shape_and_lines(BoxForm { whisker, ..bare() });
        let (low, high) = limits(&VALUES, spread).unwrap();
        near(lines[1], (1.0, high));
        near(lines[3], (1.0, low));
        // the caps, low and high
        near(lines[4], (0.95, low));
        near(lines[7], (1.05, high));
    }
}

#[test]
fn a_notched_box_has_the_interval_of_the_median() {
    // the range of the box is not used
    let form = BoxForm { style: BoxStyle::Notched, range: RangeKind::Sd.into(), median_line: true, ..bare() };
    let (shape, lines) = shape_and_lines(form);
    let (low, high) = median_notch(&VALUES).unwrap();
    let want = [
        (0.6, 24.5),
        (1.4, 24.5),
        (1.4, high),
        (1.1, 20.0),
        (1.4, low),
        (1.4, 16.0),
        (0.6, 16.0),
        (0.6, low),
        (0.9, 20.0),
        (0.6, high),
    ];
    assert_eq!(shape.len(), want.len());
    shape.iter().zip(want).for_each(|(a, b)| near(*a, b));
    assert_eq!(lines.len(), 8, "two whiskers and two caps, no line at the median");
}

#[test]
fn a_diamond_is_widest_in_the_middle_and_its_median_line_ends_at_its_edge() {
    let (shape, lines) = shape_and_lines(BoxForm { style: BoxStyle::Diamond, median_line: true, ..bare() });
    let want = [(1.0, 24.5), (1.4, 20.25), (1.0, 16.0), (0.6, 20.25)];
    shape.iter().zip(want).for_each(|(a, b)| near(*a, b));
    let half = 0.4 * (1.0 - 0.25 / 4.25);
    near(lines[0], (1.0 - half, 20.0));
    near(lines[1], (1.0 + half, 20.0));
}

#[test]
fn an_i_shaped_box_is_three_lines_on_the_whisker() {
    let (mut p, g) = graph(&[&VALUES]);
    with_form(&mut p, g, |f| *f = BoxForm { style: BoxStyle::IShaped, median_line: true, ..bare() });
    let drawn = items(&p, g);
    assert_eq!(drawn.len(), 1, "no outline");
    let lines = points(&p, g, &drawn[0]);
    for (k, y) in [16.0, 24.5, 20.0].into_iter().enumerate() {
        near(lines[2 * k], (0.6, y));
        near(lines[2 * k + 1], (1.4, y));
    }
    // the whisker goes through the box: both halves start in the middle
    near(lines[6], (1.0, 20.0));
    near(lines[8], (1.0, 20.0));
}

#[test]
fn without_a_box_one_side_of_the_whisker_can_be_left_out() {
    let (mut p, g) = graph(&[&VALUES]);
    let form = BoxForm { style: BoxStyle::NoBox, whisker: RangeKind::Se.into(), ..bare() };
    let (low, high) = limits(&VALUES, Spread::Se(1.0)).unwrap();
    let mean = VALUES.iter().sum::<f64>() / 16.0;
    for (direction, ends) in [
        (ErrorDirection::Both, vec![high, low]),
        (ErrorDirection::Plus, vec![high]),
        (ErrorDirection::Minus, vec![low]),
    ] {
        with_form(&mut p, g, |f| *f = BoxForm { direction, ..form.clone() });
        let drawn = items(&p, g);
        let lines = points(&p, g, &drawn[0]);
        assert_eq!((drawn.len(), lines.len()), (1, 4 * ends.len()));
        for (k, end) in ends.iter().enumerate() {
            near(lines[2 * k], (1.0, mean));
            near(lines[2 * k + 1], (1.0, *end));
        }
    }
    // beside a box the direction is not used
    with_form(&mut p, g, |f| *f = BoxForm { style: BoxStyle::Box, direction: ErrorDirection::Plus, ..form.clone() });
    assert_eq!(points(&p, g, &items(&p, g)[1]).len(), 8);
}

#[test]
fn a_box_from_the_10th_to_the_90th_percentile_has_lines_at_the_quartiles() {
    let form = BoxForm { range: RangeKind::Perc10_25_75_90.into(), whisker: RangeKind::None.into(), ..bare() };
    let (shape, lines) = shape_and_lines(form);
    near(shape[0], (0.6, 38.0));
    near(shape[1], (1.4, 15.0));
    assert_eq!(lines.len(), 4, "no whiskers and no caps");
    near(lines[0], (0.6, 16.0));
    near(lines[3], (1.4, 24.5));
}

fn stroke_count(p: &Project, g: WindowId, color: Color) -> usize {
    let has = |i: &&Item| matches!(i, Item::Path { stroke: Some(s), .. } if s.color == color);
    items(p, g).iter().filter(has).count()
}

#[test]
fn outliers_and_extreme_values_have_symbols_of_their_own() {
    let (mut p, g) = graph(&[&VALUES]);
    let (gold, green) = (Color::rgb(250, 200, 10), Color::rgb(0, 200, 0));
    with_form(&mut p, g, |f| f.outliers.color = Some(gold));
    // the whiskers end at 31.5: 38 is an outlier and 58 an extreme value
    let own = |p: &Project, color| {
        let drawn = items(p, g);
        let find = |i: &&Item| matches!(i, Item::Path { stroke: Some(s), .. } if s.color == color);
        drawn.iter().find(find).map(|i| points(p, g, i))
    };
    let centre = |v: Vec<Point>| v.chunks(4).map(|c| c.iter().map(|q| q.1).sum::<f64>() / 4.0).collect::<Vec<_>>();
    let both = centre(own(&p, gold).unwrap());
    assert!(both.len() == 2 && (both[0] - 38.0).abs() < 0.2 && (both[1] - 58.0).abs() < 0.2, "{both:?}");
    with_form(&mut p, g, |f| f.outliers.extreme_color = Some(green));
    assert!((centre(own(&p, gold).unwrap())[0] - 38.0).abs() < 0.2);
    assert!((centre(own(&p, green).unwrap())[0] - 58.0).abs() < 0.2);
    // without them the axis ends above the whisker
    let top = |p: &Project| layout_geometry(p, g).unwrap()[0].y.max;
    assert!(top(&p) >= 58.0);
    with_form(&mut p, g, |f| f.outliers.show = false);
    assert!(own(&p, gold).is_none() && (31.5..40.0).contains(&top(&p)));
}

#[test]
fn symbols_at_percentiles_and_the_mean_line() {
    let (mut p, g) = graph(&[&VALUES]);
    with_form(&mut p, g, |f| {
        *f = BoxForm { whisker: RangeKind::None.into(), mean_line: true, ..bare() };
        f.marks = PercentileMarks {
            max: Some(SymbolShape::Square),
            min: Some(SymbolShape::Square),
            custom: Some(SymbolShape::Square),
            custom_p: 10.0,
            color: Some(Color::BLUE),
            ..Default::default()
        };
    });
    let drawn = items(&p, g);
    near(points(&p, g, &drawn[1])[1], (1.4, VALUES.iter().sum::<f64>() / 16.0));
    let marks: Vec<f64> =
        points(&p, g, &drawn[2]).chunks(4).map(|c| c.iter().map(|q| q.1).sum::<f64>() / 4.0).collect();
    assert_eq!(marks.len(), 4);
    for (got, want) in marks.iter().zip([58.0, 12.0, 38.0, 15.0]) {
        assert!((got - want).abs() < 0.15, "{marks:?}");
    }
    assert_eq!(stroke_count(&p, g, Color::BLUE), 1);
    assert!(layout_geometry(&p, g).unwrap()[0].y.max >= 58.0, "the axis reaches the marks");
}

#[test]
fn lines_join_the_boxes_of_a_layer() {
    let shifted: Vec<f64> = VALUES.iter().map(|v| v + 10.0).collect();
    let (mut p, g) = graph(&[&VALUES, &shifted]);
    let before = items(&p, g).len();
    with_form(&mut p, g, |f| {
        f.connect.mean = Some(ConnectLine { color: Some(Color::BLUE), dash: Dash::Dash, ..Default::default() });
        f.connect.percentiles = Some(ConnectLine::default());
    });
    let drawn = items(&p, g);
    assert_eq!(drawn.len(), before + 3, "the mean, 25 % and 75 %");
    let mean = VALUES.iter().sum::<f64>() / 16.0;
    let line = points(&p, g, &drawn[before]);
    near(line[0], (1.0, mean));
    near(line[1], (2.0, mean + 10.0));
    assert!(
        matches!(&drawn[before], Item::Path { stroke: Some(s), .. } if s.color == Color::BLUE && !s.dash.is_empty())
    );
    assert!(matches!(&drawn[before + 1], Item::Path { stroke: Some(s), .. } if s.color == RED), "the first box");
    near(points(&p, g, &drawn[before + 2])[1], (2.0, 34.5));
}

#[test]
fn the_boxes_of_a_grouped_chart_are_joined_within_their_subgroup() {
    let mut p = Project::new();
    let b = p.add_workbook("data");
    let text = |f: &dyn Fn(usize) -> &'static str| ColumnData::text((0..12).map(|i| f(i).to_string()).collect());
    let group = p.add_column(b, 0, Designation::X, text(&|i| ["a", "b"][i % 2])).unwrap();
    let sub = p.add_column(b, 0, Designation::X, text(&|i| ["u", "v"][(i / 2) % 2])).unwrap();
    let y = ColumnData::numeric((0..12).map(|i| i as f64).collect());
    let y = p.add_column(b, 0, Designation::Y, y).unwrap();
    let g = p.plot_indexed(Template::GroupedBox, &[group, sub], y).unwrap();
    layer(&mut p, g).legend.visible = false;
    let lines = |p: &Project| {
        let drawn = items(p, g);
        let blue = |i: &&Item| matches!(i, Item::Path { stroke: Some(s), .. } if s.color == Color::BLUE);
        drawn.iter().filter(blue).map(|i| points(p, g, i).len()).collect::<Vec<_>>()
    };
    with_form(&mut p, g, |f| {
        f.connect.median = Some(ConnectLine { color: Some(Color::BLUE), ..Default::default() });
    });
    assert_eq!(lines(&p), [2, 2]);
    with_form(&mut p, g, |f| f.connect.within_subgroup = false);
    assert_eq!(lines(&p), [4]);
}

#[test]
fn the_width_can_follow_the_number_of_values() {
    let (mut p, g) = graph(&[&VALUES, &VALUES[..4]]);
    let widths = |p: &Project| -> Vec<f64> {
        let drawn = items(p, g);
        let rects = drawn.iter().filter(|i| matches!(i, Item::Rect { .. }));
        rects.map(|i| points(p, g, i)).map(|q| q[1].0 - q[0].0).collect()
    };
    let check = |p: &Project, want: [f64; 2]| {
        let got = widths(p);
        assert!(got.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-3), "{got:?} is not {want:?}");
    };
    check(&p, [0.8, 0.8]);
    with_form(&mut p, g, |f| f.width_pct = 50.0);
    check(&p, [0.4, 0.4]);
    with_form(&mut p, g, |f| f.width_by_size = Some(SizeWidth { factor: None }));
    check(&p, [0.8, 0.2]);
    with_form(&mut p, g, |f| f.width_by_size = Some(SizeWidth { factor: Some(5.0) }));
    check(&p, [0.64, 0.16]);
}

#[test]
fn bars_stand_on_zero_with_an_error_bar_on_their_top() {
    let (mut p, g) = graph(&[&VALUES]);
    let bar = BoxBar { value: BarValue::Median, error: RangeKind::Sd.into(), ..Default::default() };
    with_form(&mut p, g, |f| f.bar = Some(bar));
    let geom = layout_geometry(&p, g).unwrap().remove(0);
    assert_eq!(geom.y.min, 0.0);
    let drawn = items(&p, g);
    assert_eq!(drawn.len(), 2, "no mean symbol, no outliers");
    let shape = points(&p, g, &drawn[0]);
    near(shape[0], (0.6, 20.0));
    near(shape[1], (1.4, 0.0));
    let (low, high) = limits(&VALUES, Spread::Sd(1.0)).unwrap();
    let sd = (high - low) / 2.0;
    let lines = points(&p, g, &drawn[1]);
    near(lines[0], (1.0, 20.0));
    near(lines[1], (1.0, 20.0 + sd));
    near(lines[3], (1.0, 20.0 - sd));
    // only the upper half, and the outliers when they are asked for
    let direction = ErrorDirection::Plus;
    with_form(&mut p, g, |f| f.bar = Some(BoxBar { direction, outliers: true, ..bar }));
    let drawn = items(&p, g);
    assert_eq!((drawn.len(), points(&p, g, &drawn[1]).len()), (3, 4));
    // a count is on a scale of its own: no percentiles, no outliers, no lines through the means of the data
    let mut count = BoxBar { value: BarValue::Count, outliers: true, error: RangeKind::Perc10To90.into(), ..bar };
    with_form(&mut p, g, |f| {
        f.bar = Some(count);
        f.connect.mean = Some(ConnectLine::default());
    });
    let drawn = items(&p, g);
    assert_eq!(drawn.len(), 1);
    near(points(&p, g, &drawn[0])[0], (0.6, 16.0));
    assert!(layout_geometry(&p, g).unwrap()[0].y.max < 20.0);
    count.error = BoxRange { coef: 2.0, ..RangeKind::Constant.into() };
    with_form(&mut p, g, |f| f.bar = Some(count));
    let drawn = items(&p, g);
    assert_eq!(drawn.len(), 2, "still no outliers");
    near(points(&p, g, &drawn[1])[1], (1.0, 18.0));
}

#[test]
fn the_upper_half_of_an_error_bar_is_above_the_bar() {
    let (mut p, g) = graph(&[&VALUES]);
    let mut lines = |value, error: RangeKind, direction| {
        with_form(&mut p, g, |f| f.bar = Some(BoxBar { value, error: error.into(), direction, outliers: false }));
        let drawn = items(&p, g);
        drawn.get(1).map(|i| points(&p, g, i)).unwrap_or_default()
    };
    let (low, high) = limits(&VALUES, Spread::Sd(1.0)).unwrap();
    let sd = (high - low) / 2.0;
    // from the top of the highest bar up, from that of the lowest down
    let up = lines(BarValue::Max, RangeKind::Sd, ErrorDirection::Plus);
    assert_eq!(up.len(), 4);
    near(up[1], (1.0, 58.0 + sd));
    let down = lines(BarValue::Min, RangeKind::Sd, ErrorDirection::Minus);
    assert_eq!(down.len(), 4);
    near(down[1], (1.0, 12.0 - sd));
    // percentiles stay where they are, and the 90th is below the highest value
    assert!(lines(BarValue::Max, RangeKind::Perc10To90, ErrorDirection::Plus).is_empty());
    let below = lines(BarValue::Max, RangeKind::Perc10To90, ErrorDirection::Both);
    assert_eq!(below.len(), 4);
    near(below[1], (1.0, 15.0));
}

#[test]
fn equal_values_have_the_axis_of_one_value() {
    for column in [vec![0.1; 3], vec![0.7; 7]] {
        let (mut p, g) = graph(&[&column]);
        let axis = |p: &Project| {
            let geom = layout_geometry(p, g).unwrap().remove(0);
            (geom.y.min, geom.y.max)
        };
        let want = {
            let (p, g) = graph(&[&column[..1]]);
            let geom = layout_geometry(&p, g).unwrap().remove(0);
            (geom.y.min, geom.y.max)
        };
        assert_eq!(axis(&p), want);
        for kind in [RangeKind::Sd, RangeKind::Se, RangeKind::Confidence, RangeKind::Perc5To95] {
            with_form(&mut p, g, |f| {
                *f = BoxForm { style: BoxStyle::NoBox, whisker: kind.into(), ..Default::default() };
                f.connect.mean = Some(ConnectLine::default());
            });
            assert_eq!(axis(&p), want, "{kind:?}");
        }
    }
}

#[test]
fn the_axis_reaches_the_lines_from_box_to_box() {
    let shifted: Vec<f64> = VALUES.iter().map(|v| v + 1.0).collect();
    let (mut p, g) = graph(&[&VALUES, &shifted]);
    with_form(&mut p, g, |f| {
        *f = BoxForm { range: RangeKind::Se.into(), whisker: RangeKind::None.into(), ..bare() };
    });
    let axis = |p: &Project| layout_geometry(p, g).unwrap().remove(0).y;
    assert!(axis(&p).max < 38.0);
    with_form(&mut p, g, |f| {
        f.connect.percentiles = Some(ConnectLine::default());
        f.connect.at = vec![0.0, 100.0];
    });
    assert!(axis(&p).min <= 12.0 && axis(&p).max >= 59.0);
}

#[test]
fn what_the_data_do_not_have_is_not_drawn() {
    // one value has no standard deviation, a value below zero no geometric mean
    let (mut p, g) = graph(&[&[5.0], &[-1.0, 2.0, 4.0]]);
    let range = RangeKind::Sd.into();
    with_form(&mut p, g, |f| *f = BoxForm { range, whisker: range, ..bare() });
    let shapes = |p: &Project| items(p, g).iter().filter(|i| matches!(i, Item::Rect { .. })).count();
    assert_eq!(shapes(&p), 1);
    let bar = BoxBar { value: BarValue::GeometricMean, ..Default::default() };
    with_form(&mut p, g, |f| f.bar = Some(bar));
    assert_eq!(shapes(&p), 1);
}

#[test]
fn on_a_logarithmic_axis_a_box_below_zero_is_cut_at_the_axis() {
    let (mut p, g) = graph(&[&[0.1, 0.2, 0.3, 50.0]]);
    layer(&mut p, g).y_axis.scale = ScaleKind::Log10;
    with_form(&mut p, g, |f| *f = BoxForm { range: RangeKind::Sd.into(), whisker: RangeKind::None.into(), ..bare() });
    let geom = layout_geometry(&p, g).unwrap().remove(0);
    let drawn = items(&p, g);
    let Item::Rect { rect, .. } = &drawn[0] else { panic!("no box") };
    assert!((rect.y + rect.h - (geom.frame.y + geom.frame.h)).abs() < 0.02, "the lower end is below zero");
}

#[test]
fn on_a_logarithmic_axis_values_that_it_cannot_show_are_left_out_as_ever() {
    let on_log = |column: &[f64]| {
        let (mut p, g) = graph(&[column]);
        layer(&mut p, g).y_axis.scale = ScaleKind::Log10;
        let y = layout_geometry(&p, g).unwrap().remove(0).y;
        (items(&p, g), y.min, y.max)
    };
    let boxes = |drawn: &[Item]| drawn.iter().filter(|i| matches!(i, Item::Rect { .. })).count();
    // the first quartile is -1: no box, as before the ranges could be chosen
    assert_eq!(boxes(&on_log(&[-3.0, -1.0, 5.0, 40.0, 200.0]).0), 0);
    // the box starts at 0.5, and the whisker to -1 is not drawn: median, upper whisker and its cap
    let (drawn, ..) = on_log(&[-1.0, 0.5, 3.0, 40.0, 200.0]);
    assert_eq!(boxes(&drawn), 1);
    let Item::Path { d, .. } = &drawn[1] else { panic!("no lines") };
    assert_eq!(d.matches('M').count(), 3, "{d}");
    // the mean of 20 is no end of the axis, which has the one value it can show
    let (drawn, low, high) = on_log(&[0.0, 0.0, 0.0, 0.0, 100.0]);
    let (_, one_low, one_high) = on_log(&[100.0]);
    assert_eq!((boxes(&drawn), low, high), (0, one_low, one_high));
}

#[test]
fn the_usual_form_draws_what_it_always_drew() {
    let (mut p, g) = graph(&[&VALUES, &VALUES[..5]]);
    let before = render_svg(&p, g).unwrap();
    for plot in &mut layer(&mut p, g).plots {
        // the ranges written out give the same picture as the default
        plot.decor.boxes =
            BoxLook { form: BoxForm { caps_pct: Some(12.5), ..Default::default() }, ..BoxLook::default() };
    }
    assert_eq!(render_svg(&p, g).unwrap(), before);
}
