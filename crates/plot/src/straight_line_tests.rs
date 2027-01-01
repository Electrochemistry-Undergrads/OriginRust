//! Straight lines at an axis value (T67, graphing spec "Straight lines").

use super::*;
use argos_core::graph::{Dash, ScaleKind, TickFormat};
use argos_core::straight_line::{StraightLine, StraightLineLabel};
use argos_core::template::Template;
use argos_core::{Color, ColumnData, Designation};

const INK: Color = Color::rgb(9, 8, 7);

/// A scatter graph with both axes fixed to 0..10.
fn graph() -> (Project, WindowId) {
    let mut p = Project::new();
    let b = p.add_workbook("data");
    let x = p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![1.0, 9.0])).unwrap();
    let y = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0, 9.0])).unwrap();
    let g = p.add_graph(Template::Scatter);
    p.add_plot_xy(g, 0, Some(x), y, None).unwrap();
    let l = &mut p.graph_mut(g).unwrap().layers[0];
    for a in [&mut l.x_axis, &mut l.y_axis] {
        a.min = Some(0.0);
        a.max = Some(10.0);
    }
    (p, g)
}

fn line(p: &mut Project, g: WindowId, vertical: bool, value: f64, location: StraightLineLabel) {
    let l = StraightLine { color: INK, location, ..StraightLine::new(vertical, value) };
    p.graph_mut(g).unwrap().layers[0].straight_lines.push(l);
}

fn scene(p: &Project, g: WindowId) -> scene::Scene {
    layout::build_scene(p, g, &FixedMetrics).unwrap()
}

fn paths(p: &Project, g: WindowId) -> Vec<(String, bool)> {
    scene(p, g).layers[0]
        .overlay
        .iter()
        .filter_map(|i| match i {
            scene::Item::Path { d, stroke: Some(s), .. } if s.color == INK => Some((d.clone(), !s.dash.is_empty())),
            _ => None,
        })
        .collect()
}

fn texts(p: &Project, g: WindowId) -> Vec<scene::TextItem> {
    scene(p, g).layers[0]
        .overlay
        .iter()
        .filter_map(|i| match i {
            scene::Item::Text(t) if t.color == INK => Some(t.clone()),
            _ => None,
        })
        .collect()
}

fn frame(p: &Project, g: WindowId) -> Rect {
    layout_geometry(p, g).unwrap()[0].frame
}

/// The label's centre: x of its middle, y from its baseline lifted by a third of the size.
fn centre(t: &scene::TextItem) -> (f64, f64) {
    (t.x, t.y - 0.35 * t.size)
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 2e-3, "{a} vs {b}");
}

#[test]
fn a_vertical_line_runs_across_the_frame_with_its_value_above() {
    let (mut p, g) = graph();
    line(&mut p, g, true, 4.0, StraightLineLabel::Top);
    let f = frame(&p, g);
    let ps = paths(&p, g);
    assert_eq!(ps.len(), 1);
    assert!(!ps[0].1, "solid");
    let pts = hit::path_points(&ps[0].0);
    near(pts[0].0, f.x + 0.4 * f.w);
    near(pts[1].0, f.x + 0.4 * f.w);
    near(pts[0].1.min(pts[1].1), f.y);
    near(pts[0].1.max(pts[1].1), f.y + f.h);
    let t = texts(&p, g);
    assert_eq!(t.len(), 1);
    assert_eq!(t[0].text, "4");
    let c = centre(&t[0]);
    near(c.0, f.x + 0.4 * f.w);
    near(c.1, f.y - 0.05 * f.h);
}

#[test]
fn a_vertical_line_has_four_label_places() {
    for (loc, want) in [
        (StraightLineLabel::Bottom, (0.4, 1.05)),
        (StraightLineLabel::Left, (0.35, 0.5)),
        (StraightLineLabel::Right, (0.45, 0.5)),
    ] {
        let (mut p, g) = graph();
        line(&mut p, g, true, 4.0, loc);
        let f = frame(&p, g);
        let c = centre(&texts(&p, g)[0]);
        near(c.0, f.x + want.0 * f.w);
        near(c.1, f.y + want.1 * f.h);
    }
}

#[test]
fn a_horizontal_line_has_four_label_places() {
    // Y = 7 stands at 30 % of the frame's height from the top.
    for (loc, want) in [
        (StraightLineLabel::Top, (0.5, 0.25)),
        (StraightLineLabel::Bottom, (0.5, 0.35)),
        (StraightLineLabel::Left, (-0.05, 0.3)),
        (StraightLineLabel::Right, (1.05, 0.3)),
    ] {
        let (mut p, g) = graph();
        line(&mut p, g, false, 7.0, loc);
        let f = frame(&p, g);
        let ps = paths(&p, g);
        let pts = hit::path_points(&ps[0].0);
        near(pts[0].1, f.y + 0.3 * f.h);
        near(pts[1].1, f.y + 0.3 * f.h);
        near(pts[0].0.min(pts[1].0), f.x);
        near(pts[0].0.max(pts[1].0), f.x + f.w);
        let t = texts(&p, g);
        assert_eq!(t[0].text, "7");
        let c = centre(&t[0]);
        near(c.0, f.x + want.0 * f.w);
        near(c.1, f.y + want.1 * f.h);
    }
}

#[test]
fn the_span_is_the_stored_range_clipped_to_the_frame() {
    let (mut p, g) = graph();
    line(&mut p, g, true, 5.0, StraightLineLabel::Top);
    p.graph_mut(g).unwrap().layers[0].straight_lines[0].span = Some((2.0, 20.0));
    let f = frame(&p, g);
    let pts = hit::path_points(&paths(&p, g)[0].0);
    near(pts[0].1.min(pts[1].1), f.y);
    near(pts[0].1.max(pts[1].1), f.y + 0.8 * f.h);
    // The ends stay where they were made when the axis changes afterwards.
    p.graph_mut(g).unwrap().layers[0].y_axis.max = Some(40.0);
    let f = frame(&p, g);
    let pts = hit::path_points(&paths(&p, g)[0].0);
    near(pts[0].1.max(pts[1].1), f.y + f.h * (1.0 - 2.0 / 40.0));
    near(pts[0].1.min(pts[1].1), f.y + f.h * (1.0 - 20.0 / 40.0));
}

#[test]
fn a_value_outside_the_axis_range_draws_nothing() {
    let (mut p, g) = graph();
    line(&mut p, g, true, 11.0, StraightLineLabel::Top);
    line(&mut p, g, false, -1.0, StraightLineLabel::Top);
    assert!(paths(&p, g).is_empty());
    assert!(texts(&p, g).is_empty());
    assert!(scene(&p, g).layers[0].objects.iter().all(|o| !matches!(o.kind, scene::ObjectKind::StraightLine(_))));
    // On the edge counts as inside.
    line(&mut p, g, true, 10.0, StraightLineLabel::Top);
    assert_eq!(paths(&p, g).len(), 1);
}

#[test]
fn a_log_axis_places_the_line_by_decade() {
    let (mut p, g) = graph();
    {
        let l = &mut p.graph_mut(g).unwrap().layers[0];
        l.x_axis.scale = ScaleKind::Log10;
        l.x_axis.min = Some(1.0);
        l.x_axis.max = Some(1000.0);
    }
    line(&mut p, g, true, 10.0, StraightLineLabel::Top);
    let f = frame(&p, g);
    let pts = hit::path_points(&paths(&p, g)[0].0);
    near(pts[0].0, f.x + f.w / 3.0);
    assert_eq!(texts(&p, g)[0].text, "10");
    line(&mut p, g, true, 0.5, StraightLineLabel::Top);
    assert_eq!(paths(&p, g).len(), 1, "below a log axis' range, not drawn");
}

#[test]
fn automatic_precision_is_independent_of_the_major_step_and_axis_decimals() {
    let (mut p, g) = graph();
    line(&mut p, g, true, 2.345678, StraightLineLabel::Top);
    line(&mut p, g, false, 3.456789, StraightLineLabel::Right);
    let captions = |p: &Project| texts(p, g).into_iter().map(|t| t.text).collect::<Vec<_>>();
    assert_eq!(captions(&p), ["2.34568", "3.45679"]);

    let layer = &mut p.graph_mut(g).unwrap().layers[0];
    layer.x_axis.major_step = Some(0.25);
    layer.y_axis.major_step = Some(0.5);
    assert_eq!(captions(&p), ["2.34568", "3.45679"]);

    let layer = &mut p.graph_mut(g).unwrap().layers[0];
    layer.x_axis.tick_format = TickFormat::Decimal(3);
    layer.y_axis.tick_format = TickFormat::Decimal(4);
    assert_eq!(captions(&p), ["2.34568", "3.45679"]);
}

#[test]
fn automatic_small_large_and_scientific_values_follow_origin() {
    let (mut p, g) = graph();
    let axis = &mut p.graph_mut(g).unwrap().layers[0].x_axis;
    axis.scale = ScaleKind::Log10;
    axis.min = Some(1e-5);
    axis.max = Some(1e7);
    let resolved = ticks::resolve_axis(axis, None);
    for (value, label) in [
        (0.0000345678, "3.45678E-5"),
        (0.00123456789, "0.00123"),
        (-1.999995, "−2"),
        (999999.9, "999999.9"),
        (1e6, "1000000"),
        (1234567.89, "1.23457E6"),
    ] {
        assert_eq!(straight_line::value_text(&StraightLine::new(true, value), axis, &resolved), label);
    }

    axis.tick_format = TickFormat::Scientific(3);
    for (value, label) in [(2.345678, r"2.34568×10\+(0)"), (0.01, r"10\+(−2)"), (10.000001, r"1×10\+(1)")] {
        assert_eq!(straight_line::value_text(&StraightLine::new(true, value), axis, &resolved), label);
    }
}

#[test]
fn explicit_line_decimals_override_automatic_precision() {
    let (mut p, g) = graph();
    line(&mut p, g, true, 2.0, StraightLineLabel::Top);
    let layer = &mut p.graph_mut(g).unwrap().layers[0];
    layer.x_axis.tick_format = TickFormat::Scientific(3);
    layer.straight_lines[0].format = Some(".2".into());
    assert_eq!(texts(&p, g)[0].text, "2.00");
    p.graph_mut(g).unwrap().layers[0].straight_lines[0].value = 2.345;
    assert_eq!(texts(&p, g)[0].text, "2.35");
    p.graph_mut(g).unwrap().layers[0].straight_lines[0].show_label = false;
    assert!(texts(&p, g).is_empty());
}

#[test]
fn style_and_width_are_drawn() {
    let (mut p, g) = graph();
    line(&mut p, g, false, 5.0, StraightLineLabel::Top);
    {
        let s = &mut p.graph_mut(g).unwrap().layers[0].straight_lines[0];
        s.dash = Dash::Dash;
        s.width_pt = 2.0;
    }
    let st = scene(&p, g).layers[0]
        .overlay
        .iter()
        .find_map(|i| match i {
            scene::Item::Path { stroke: Some(s), .. } if s.color == INK => Some(s.clone()),
            _ => None,
        })
        .unwrap();
    assert!(!st.dash.is_empty());
    near(st.width, 2.0);
}

#[test]
fn the_line_and_its_label_can_be_picked() {
    let (mut p, g) = graph();
    line(&mut p, g, true, 4.0, StraightLineLabel::Top);
    let s = scene(&p, g);
    let f = frame(&p, g);
    let want = hit::Hit::Object { layer: 0, kind: scene::ObjectKind::StraightLine(0) };
    assert_eq!(hit::hit_test(&s, (f.x + 0.4 * f.w + 1.0, f.y + f.h * 0.3), 3.0), want);
    // Away from the line, inside the frame, it is the layer.
    assert_eq!(hit::hit_test(&s, (f.x + 0.8 * f.w, f.y + f.h * 0.3), 3.0), hit::Hit::Layer(0));
    let t = texts(&p, g)[0].clone();
    assert_eq!(hit::hit_test(&s, (t.x, t.y - 0.3 * t.size), 1.0), want);
}

#[test]
fn lines_are_drawn_in_the_svg_export() {
    let (mut p, g) = graph();
    line(&mut p, g, true, 4.345678, StraightLineLabel::Top);
    let svg = render_svg(&p, g).unwrap();
    assert!(svg.contains(">4.34568<"), "{svg}");
    let line = &mut p.graph_mut(g).unwrap().layers[0].straight_lines[0];
    line.value = 4.0;
    line.format = Some(".1".into());
    let svg = render_svg(&p, g).unwrap();
    assert!(svg.contains(">4.0<"), "{svg}");
}

#[test]
fn a_custom_date_format_of_the_axis_dates_the_value() {
    let (mut p, g) = graph();
    let axis = &mut p.graph_mut(g).unwrap().layers[0].x_axis;
    let start = argos_core::datetime::date_value(2025, 1, 15).unwrap();
    axis.min = Some(start - 10.0);
    axis.max = Some(start + 10.0);
    axis.tick_format = TickFormat::Custom(argos_core::format::FormatCode::new("Dyyyy-MM-dd").unwrap());
    let resolved = ticks::resolve_axis(axis, None);
    let label = straight_line::value_text(&StraightLine::new(true, start), axis, &resolved);
    assert_eq!(label, "2025-01-15");
}

#[test]
fn a_custom_time_of_day_on_the_axis_keeps_the_seconds_of_a_line() {
    let (mut p, g) = graph();
    let axis = &mut p.graph_mut(g).unwrap().layers[0].x_axis;
    let start = argos_core::datetime::date_value(2022, 10, 6).unwrap();
    axis.min = Some(start);
    axis.max = Some(start + 60.0 / 86_400.0);
    axis.tick_format = TickFormat::Custom(argos_core::format::FormatCode::new("THH:mm:ss.##").unwrap());
    let resolved = ticks::resolve_axis(axis, None);
    // 15 s after the start is a day number of about 2.4e6: its label must still read 15 seconds.
    let label = straight_line::value_text(&StraightLine::new(true, start + 15.0 / 86_400.0), axis, &resolved);
    assert_eq!(label, "00:00:15.00");
}

#[test]
fn a_label_number_and_name_make_the_ec50_text() {
    // T398: an EC50 mark at log10 dose -1 reads the dose 0.1, and its name comes in front.
    let (p, g) = graph();
    let axis = p.graph(g).unwrap().layers[0].x_axis.clone();
    let resolved = ticks::resolve_axis(&axis, None);
    let text = |line: &StraightLine| straight_line::value_text(line, &axis, &resolved);
    let mut ec50 = StraightLine::new(true, -1.0);
    ec50.label_number = argos_core::straight_line::LabelNumber::PowerOfTen;
    ec50.label_name = "EC50".into();
    assert_eq!(text(&ec50), "EC50 = 0.1");
    // The rule stays with the line: a dragged line (another value) gives the dose at its new place.
    ec50.value = -7.69897;
    assert_eq!(text(&ec50), "EC50 = 2E-8");
    ec50.value = -1.0;
    ec50.format = Some(".2".into());
    assert_eq!(text(&ec50), "EC50 = 0.10");
    // The natural exponential, and the plain value with a name.
    let mut e = StraightLine::new(true, 2.0);
    e.label_number = argos_core::straight_line::LabelNumber::PowerOfE;
    assert_eq!(text(&e), "7.38906");
    let mut named = StraightLine::new(true, -1.0);
    named.label_name = "EC50".into();
    assert_eq!(text(&named), "EC50 = \u{2212}1");
    // A plain line keeps its label.
    assert_eq!(text(&StraightLine::new(true, -1.0)), "\u{2212}1");
}
