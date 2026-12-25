//! Colour scales and bubble scales of a layer (T80, graphing spec 27).

use super::*;
use crate::layer_scale::bubble_levels;
use crate::tests::{doc, svg_of, texts};
use argos_core::layer_scale::{LayerScale, LayerScaleKind};
use argos_core::template::Template;
use argos_core::{ColumnData, Designation};

/// A scatter graph of three points whose symbols take colour and size from a Z column "Depth" (1, 5, 9).
fn graph(color: bool, size: bool) -> (Project, WindowId) {
    let mut p = Project::new();
    let b = p.add_workbook("data");
    let x = p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![1.0, 5.0, 9.0])).unwrap();
    let y = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![2.0, 4.0, 8.0])).unwrap();
    let z = p.add_column(b, 0, Designation::Z, ColumnData::numeric(vec![1.0, 5.0, 9.0])).unwrap();
    p.column_mut(z).unwrap().long_name = "Depth".into();
    let g = p.add_graph(Template::Scatter);
    p.add_plot_xy(g, 0, Some(x), y, None).unwrap();
    let plot = &mut p.graph_mut(g).unwrap().layers[0].plots[0];
    plot.color_from = color.then_some(z);
    plot.size_from = size.then_some(z);
    (p, g)
}

fn add(p: &mut Project, g: WindowId, kind: LayerScaleKind) {
    p.graph_mut(g).unwrap().layers[0].scales.push(LayerScale::new(kind));
}

fn frame(p: &Project, g: WindowId) -> Rect {
    let gr = p.graph(g).unwrap();
    layout::graph_geometry(p, gr, &data::collect_graph(p, gr), &FixedMetrics)[0].frame
}

fn strips(scene: &scene::Scene, f: Rect) -> usize {
    scene.layers[0]
        .overlay
        .iter()
        .filter(|it| matches!(it, scene::Item::Rect { rect, fill: Some(_), .. } if rect.x >= f.x + f.w))
        .count()
}

#[test]
fn a_colour_mapped_plot_draws_no_scale_until_one_is_added() {
    let (mut p, g) = graph(true, false);
    let f = frame(&p, g);
    let before = layout::build_scene(&p, g, &FixedMetrics).unwrap();
    assert_eq!(strips(&before, f), 0);
    add(&mut p, g, LayerScaleKind::Color);
    let f2 = frame(&p, g);
    let _ = (f, &before);
    let scene = layout::build_scene(&p, g, &FixedMetrics).unwrap();
    // Origin 2016 (T80): black, eight level colours, grey; labels at the level bounds, no title.
    assert_eq!(strips(&scene, f2), 10, "ten blocks");
    let t = texts(&doc(&svg_of(&p, g)));
    assert!(!t.iter().any(|s| s == "Depth"), "no title by default: {t:?}");
    for label in ["1.000", "2.000", "5.000", "9.000"] {
        assert!(t.iter().any(|s| s == label), "{label} in {t:?}");
    }
    let obj = &scene.layers[0].objects;
    assert!(obj.iter().any(|o| o.kind == scene::ObjectKind::Scale(0)));
    let o = obj.iter().find(|o| o.kind == scene::ObjectKind::Scale(0)).unwrap();
    assert!(o.bounds.x >= f2.x + f2.w && o.bounds.x + o.bounds.w < scene.width);
}

#[test]
fn a_bubble_scale_shows_four_circles_from_the_smallest_to_the_largest_value() {
    let (mut p, g) = graph(false, true);
    add(&mut p, g, LayerScaleKind::Bubble);
    let t = texts(&doc(&svg_of(&p, g)));
    for label in ["1.00", "3.66", "6.32", "8.98", "Depth"] {
        assert!(t.iter().any(|s| s == label), "{label} in {t:?}");
    }
    let scene = layout::build_scene(&p, g, &FixedMetrics).unwrap();
    let o = scene.layers[0].objects.iter().find(|o| o.kind == scene::ObjectKind::Scale(0)).unwrap();
    let f = frame(&p, g);
    assert!(o.bounds.x >= f.x + f.w && o.bounds.x + o.bounds.w < scene.width);
}

fn assert_levels(got: &[f64], want: &[f64]) {
    assert_eq!(got.len(), want.len(), "{got:?} vs {want:?}");
    for (g, w) in got.iter().zip(want) {
        assert!((g - w).abs() < 1e-9, "{got:?} vs {want:?}");
    }
}

#[test]
fn bubble_levels_truncate_the_step_to_two_decimals_as_origin_does() {
    // Z 1..9: step 8 / 3 = 2.6667 truncates to 2.66, so 1, 3.66, 6.32, 8.98.
    assert_levels(&bubble_levels(1.0, 9.0), &[1.0, 3.66, 6.32, 8.98]);
}

#[test]
fn bubble_levels_fall_back_to_the_exact_step_when_truncation_gives_zero() {
    // 0.01 / 3 = 0.00333 truncates to 0.00, so the exact thirds are used.
    assert_levels(&bubble_levels(0.0, 0.01), &[0.0, 0.01 / 3.0, 0.02 / 3.0, 0.01]);
}

#[test]
fn bubble_levels_are_one_value_when_all_values_are_equal() {
    assert_levels(&bubble_levels(5.0, 5.0), &[5.0]);
}

#[test]
fn a_scale_without_a_mapped_plot_draws_nothing_and_takes_no_room() {
    let (mut p, g) = graph(false, false);
    let f = frame(&p, g);
    add(&mut p, g, LayerScaleKind::Color);
    add(&mut p, g, LayerScaleKind::Bubble);
    assert_eq!(frame(&p, g), f);
    let scene = layout::build_scene(&p, g, &FixedMetrics).unwrap();
    assert!(!scene.layers[0].objects.iter().any(|o| matches!(o.kind, scene::ObjectKind::Scale(_))));
}

#[test]
fn two_scales_stand_side_by_side() {
    let (mut p, g) = graph(true, true);
    add(&mut p, g, LayerScaleKind::Color);
    add(&mut p, g, LayerScaleKind::Bubble);
    let scene = layout::build_scene(&p, g, &FixedMetrics).unwrap();
    let find = |k| scene.layers[0].objects.iter().find(|o| o.kind == scene::ObjectKind::Scale(k)).unwrap().bounds;
    let (a, b) = (find(0), find(1));
    assert!(b.x >= a.x + a.w - 1e-9, "{a:?} {b:?}");
    assert!(b.x + b.w < scene.width);
}

#[test]
fn manual_scale_bounds_follow_the_layer_frame_without_shifting_its_side_slots() {
    let (mut p, g) = graph(true, true);
    add(&mut p, g, LayerScaleKind::Color);
    add(&mut p, g, LayerScaleKind::Bubble);
    let original_frame = frame(&p, g);
    let positions = [(0.2, 0.05), (0.65, 0.3)];
    for (scale, position) in p.graph_mut(g).unwrap().layers[0].scales.iter_mut().zip(positions) {
        scale.position = Some(position);
    }
    assert_eq!(frame(&p, g), original_frame);
    let check_anchor = |p: &Project, index, (x, y): (f64, f64)| {
        let f = frame(p, g);
        let scene = layout::build_scene(p, g, &FixedMetrics).unwrap();
        let scale = scene.layers[0].objects.iter().find(|o| o.kind == scene::ObjectKind::Scale(index)).unwrap();
        assert!((scale.bounds.x - f.x - x * f.w).abs() < 0.002);
        assert!((scale.bounds.y - f.y - y * f.h).abs() < 0.002);
    };
    for (index, position) in positions.into_iter().enumerate() {
        check_anchor(&p, index, position);
    }
    p.graph_mut(g).unwrap().layers[0].scales.remove(0);
    check_anchor(&p, 0, positions[1]);
}

#[test]
fn a_click_on_the_scale_picks_it() {
    let (mut p, g) = graph(true, false);
    add(&mut p, g, LayerScaleKind::Color);
    let scene = layout::build_scene(&p, g, &FixedMetrics).unwrap();
    let o = scene.layers[0].objects.iter().find(|o| o.kind == scene::ObjectKind::Scale(0)).unwrap();
    let c = (o.bounds.x + o.bounds.w / 2.0, o.bounds.y + o.bounds.h / 2.0);
    match hit::hit_test(&scene, c, 2.0) {
        hit::Hit::Object { kind, .. } => assert_eq!(kind, scene::ObjectKind::Scale(0)),
        other => panic!("{other:?}"),
    }
}

#[test]
fn equal_values_widen_the_colour_scale() {
    // Origin 2016 (T737, re-workspace/scratch/t80/cs5.out.txt): Z all 4 gave the labels 3.600 to 4.400 and green symbols.
    let (mut p, g) = graph(true, false);
    let z = p.graph(g).unwrap().layers[0].plots[0].color_from.unwrap();
    let n = p.column(z).unwrap().len();
    p.column_mut(z).unwrap().data = argos_core::ColumnData::numeric(vec![4.0; n]);
    add(&mut p, g, LayerScaleKind::Color);
    let t = texts(&doc(&svg_of(&p, g)));
    for label in ["3.600", "4.000", "4.400"] {
        assert!(t.iter().any(|s| s == label), "{label} in {t:?}");
    }
}

/// The bounds of the colour scale's blocks (all of them) and of its stroked line paths.
fn blocks_and_lines(p: &Project, g: WindowId) -> (Rect, Vec<Rect>) {
    let scene = layout::build_scene(p, g, &FixedMetrics).unwrap();
    let o = scene.layers[0].objects.iter().find(|o| o.kind == scene::ObjectKind::Scale(0)).unwrap();
    let items: Vec<&scene::Item> = scene.layers[0]
        .overlay
        .iter()
        .filter(|it| {
            hit::item_bounds(it, &FixedMetrics).is_some_and(|b| b.y >= o.bounds.y - 1.0 && b.x >= o.bounds.x - 1.0)
        })
        .collect();
    let blocks = items
        .iter()
        .filter(|it| matches!(it, scene::Item::Rect { fill: Some(_), .. }))
        .filter_map(|it| hit::item_bounds(it, &FixedMetrics))
        .reduce(hit::union)
        .unwrap();
    let lines = items
        .iter()
        .filter(|it| matches!(it, scene::Item::Path { fill: None, stroke: Some(_), .. }))
        .filter_map(|it| hit::item_bounds(it, &FixedMetrics))
        .collect();
    (blocks, lines)
}

#[test]
fn the_line_runs_along_each_ticked_side_over_the_whole_bar() {
    use argos_core::layer_scale::ScaleTickStyle;
    let (mut p, g) = graph(true, false);
    add(&mut p, g, LayerScaleKind::Color);
    let set = |p: &mut Project, f: &dyn Fn(&mut argos_core::layer_scale::ColorScaleSettings)| {
        let s = &mut p.graph_mut(g).unwrap().layers[0].scales[0].settings;
        *s = Default::default();
        s.show_border = false;
        s.tick_style = ScaleTickStyle::None;
        f(s);
    };
    // No border and no ticks: the path left is the line itself, on the right side, as long as the bar.
    let right_only: &dyn Fn(&mut argos_core::layer_scale::ColorScaleSettings) = &|_| {};
    // Separated has it too, although the dialog greys the two boxes there.
    let separated: &dyn Fn(&mut argos_core::layer_scale::ColorScaleSettings) = &|s| s.separated = true;
    for (name, f) in [("joined", right_only), ("separated", separated)] {
        set(&mut p, f);
        let (bar, lines) = blocks_and_lines(&p, g);
        assert_eq!(lines.len(), 1, "{name}");
        let line = lines[0];
        assert!((line.h - bar.h).abs() < 0.5 && line.w < 0.5, "{name}: {line:?} {bar:?}");
        assert!((line.x - (bar.x + bar.w)).abs() < 0.5, "{name}: {line:?} {bar:?}");
    }
    set(&mut p, &|s| s.ticks_left = true);
    let (bar, lines) = blocks_and_lines(&p, g);
    assert!((lines[0].w - bar.w).abs() < 0.5, "both sides: {lines:?} {bar:?}");
    for separated in [false, true] {
        set(&mut p, &|s| {
            s.ticks_right = false;
            s.separated = separated;
        });
        assert!(blocks_and_lines(&p, g).1.is_empty(), "no line when the side is off");
    }
}

#[test]
fn a_horizontal_colour_scale_of_the_side_slot_stays_on_the_page_and_takes_no_room() {
    use argos_core::layer_scale::ScaleArrangement;
    let (mut p, g) = graph(true, false);
    let bare = frame(&p, g);
    add(&mut p, g, LayerScaleKind::Color);
    p.graph_mut(g).unwrap().layers[0].scales[0].settings.arrangement = ScaleArrangement::Horizontal;
    assert_eq!(frame(&p, g), bare);
    let scene = layout::build_scene(&p, g, &FixedMetrics).unwrap();
    let o = scene.layers[0].objects.iter().find(|o| o.kind == scene::ObjectKind::Scale(0)).unwrap().bounds;
    assert!(o.x >= -0.01 && o.y >= -0.01 && o.x + o.w <= scene.width && o.y + o.h <= scene.height, "{o:?}");
    assert!(o.w > o.h, "{o:?}");
}
