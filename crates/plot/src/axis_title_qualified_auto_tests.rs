//! Qualified automatic titles reuse the target layer's existing automatic-title rules (T58).
use super::*;
use crate::scene::{Item, ObjectKind, TextItem};
use argos_core::{Color, template::Template};

fn automatic_titles() -> (Project, WindowId) {
    let (mut p, g) =
        tests::project(Template::LineSymbol, vec![1.0, 2.0, 3.0], vec![vec![2.0, 3.0, 4.0], vec![4.0, 3.0, 2.0]]);
    let graph = p.graph_mut(g).unwrap();
    let first = &mut graph.layers[0];
    for (plot, color) in first.plots.iter_mut().zip([Color::RED, Color::BLACK]) {
        plot.line.color = color;
        plot.symbol.color = color;
    }
    first.x_axis.title = Some(r"\b(%(2.?X,@LL))".into());
    first.y_axis.title = Some("%(2.?Y)".into());
    for axis in [&mut first.x_axis, &mut first.y_axis] {
        axis.title_color_follows_plot = true;
        axis.title_font.color = Color::rgb(17, 34, 51);
    }
    let mut second = first.clone();
    second.plots[0].x = Some(first.plots[0].y);
    second.plots[0].visible = false;
    for (plot, color) in second.plots.iter_mut().zip([Color::rgb(0, 128, 0), Color::BLUE]) {
        plot.line.color = color;
        plot.symbol.color = color;
    }
    second.x_axis.title = None;
    second.y_axis.title = None;
    graph.layers.push(second);
    (p, g)
}

fn title_items(p: &Project, g: WindowId, layer: usize, kind: ObjectKind) -> Vec<TextItem> {
    let scene = graph_scene(p, g).unwrap();
    let layer = &scene.layers[layer];
    let mut items = Vec::new();
    for object in layer.objects.iter().filter(|object| object.kind == kind) {
        for item in &layer.overlay[object.items.clone()] {
            if let Item::Text(text) = item {
                items.push(text.clone());
            }
        }
    }
    items
}

fn title_text(items: &[TextItem]) -> String {
    items.iter().map(|item| item.text.as_str()).collect()
}

#[test]
fn qualified_automatic_titles_use_the_target_layers_first_drawable_plot() {
    let (p, g) = automatic_titles();
    for (kind, expected) in [(ObjectKind::YTitle, "Current 2 (mA)"), (ObjectKind::XTitle, "Potential")] {
        let items = title_items(&p, g, 0, kind);
        assert_eq!(title_text(&items), expected, "a qualified automatic title uses its target layer");
        assert!(!items.is_empty());
        assert!(items.iter().all(|item| item.color == Color::BLUE));
        if kind == ObjectKind::XTitle {
            assert!(items.iter().all(|item| item.bold));
        }
    }
}

#[test]
fn qualified_automatic_options_and_local_tokens_keep_their_existing_defaults() {
    let (mut p, g) = automatic_titles();
    for (raw, expected, color) in [
        ("%(?Y,@LL) / %(2.?Y,@LL)", "Current 1 / Current 2", Color::BLUE),
        ("%(1.?Y,@LL)", "Current 1", Color::RED),
        ("%( 2 . ?y , @LC )", "Scan 2", Color::BLUE),
        ("%(2.?X)", "Potential (V)", Color::BLUE),
    ] {
        p.graph_mut(g).unwrap().layers[0].y_axis.title = Some(raw.into());
        let items = title_items(&p, g, 0, ObjectKind::YTitle);
        assert_eq!(title_text(&items), expected, "{raw}");
        assert!(items.iter().all(|item| item.color == color), "{raw}");
    }
}

#[test]
fn invalid_qualified_automatic_forms_remain_literal() {
    let (mut p, g) = automatic_titles();
    for raw in [
        "%(0.?Y)",
        "%(999.?X)",
        "%(184467440737095516160.?Y)",
        "%(2.?)",
        "%(2.?XY)",
        "%(2.?Z)",
        "%(2.? y)",
        "%(2.?Y,@(@UNKNOWN))",
        "%(999,%(2.?Y))",
    ] {
        p.graph_mut(g).unwrap().layers[0].y_axis.title = Some(raw.into());
        let items = title_items(&p, g, 0, ObjectKind::YTitle);
        assert_eq!(title_text(&items), raw, "{raw}");
        assert!(items.iter().all(|item| item.color == Color::RED), "{raw}");
    }
}

#[test]
fn an_existing_empty_target_layer_uses_the_existing_blank_title_fallback() {
    let (mut p, g) = automatic_titles();
    p.graph_mut(g).unwrap().layers[1].plots.clear();
    assert_eq!(title_text(&title_items(&p, g, 0, ObjectKind::YTitle)), "");
    p.graph_mut(g).unwrap().layers[0].y_axis.title = Some("empty %(2.?Y)".into());
    let items = title_items(&p, g, 0, ObjectKind::YTitle);
    assert_eq!(title_text(&items), "empty ");
    assert!(items.iter().all(|item| item.color == Color::RED));
}

#[test]
fn automatic_x_without_a_column_keeps_the_existing_row_fallback() {
    let (mut p, g) = automatic_titles();
    p.graph_mut(g).unwrap().layers[1].plots[1].x = None;
    let items = title_items(&p, g, 0, ObjectKind::XTitle);
    assert_eq!(title_text(&items), "Row");
    assert!(items.iter().all(|item| item.color == Color::BLUE));
}

#[test]
fn qualified_automatic_histogram_titles_reuse_the_count_and_data_column_rules() {
    let (mut p, g) = automatic_titles();
    p.graph_mut(g).unwrap().layers[1].plots[1].kind = argos_core::graph::PlotKind::Histogram;
    for (kind, expected) in [(ObjectKind::XTitle, "Current 2"), (ObjectKind::YTitle, "Count")] {
        let items = title_items(&p, g, 0, kind);
        assert_eq!(title_text(&items), expected);
        assert!(items.iter().all(|item| item.color == Color::BLUE));
    }
}

#[test]
fn literal_qualified_automatic_tokens_and_escaped_markers_keep_their_rules() {
    let (mut p, g) = automatic_titles();
    for raw in [r"\v(%(2.?Y)) / %(?Y,@LL)", r"\h(%(2.?Y)) / %(?Y,@LL)", r"\\\v(%(2.?Y)) / %(?Y,@LL)"] {
        p.graph_mut(g).unwrap().layers[0].y_axis.title = Some(raw.into());
        let items = title_items(&p, g, 0, ObjectKind::YTitle);
        let text = title_text(&items);
        assert!(text.contains("%(2.?Y)"), "{raw}: {text}");
        assert!(text.ends_with("/ Current 1"), "{raw}: {text}");
        assert!(items.iter().all(|item| item.color == Color::RED), "{raw}");
    }
    for raw in [r"\\v(%(2.?Y))", r"\\h(%(2.?Y))"] {
        p.graph_mut(g).unwrap().layers[0].y_axis.title = Some(raw.into());
        let items = title_items(&p, g, 0, ObjectKind::YTitle);
        let text = title_text(&items);
        assert!(text.contains("Current 2 (mA)"), "{raw}: {text}");
        assert!(!text.contains("%(2.?Y)"), "{raw}: {text}");
        assert!(items.iter().all(|item| item.color == Color::BLUE), "{raw}");
    }
}

#[test]
fn qualified_automatic_metadata_is_not_rescanned_or_saved_back_to_the_project() {
    let (mut p, g) = automatic_titles();
    let y = p.graph(g).unwrap().layers[1].plots[1].y;
    p.column_mut(y).unwrap().long_name = "Raw %(1.?Y) %(?X)".into();
    p.graph_mut(g).unwrap().layers[0].y_axis.title = Some("%(2.?Y,@LL)".into());
    let before = p.clone();
    let items = title_items(&p, g, 0, ObjectKind::YTitle);
    assert_eq!(title_text(&items), "Raw %(1.?Y) %(?X)");
    assert!(items.iter().all(|item| item.color == Color::BLUE));
    assert_eq!(p, before);
}

#[test]
fn qualified_automatic_reference_priority_fixed_rgb_and_tick_colours_are_preserved() {
    let (mut p, g) = automatic_titles();
    for (raw, expected, color) in [
        ("%(2.?Y) / %(1.1,@LL)", "Current 2 (mA) / Current 1", Color::BLUE),
        ("%(1.1,@LL) / %(2.?Y)", "Current 1 / Current 2 (mA)", Color::RED),
    ] {
        p.graph_mut(g).unwrap().layers[0].y_axis.title = Some(raw.into());
        let items = title_items(&p, g, 0, ObjectKind::YTitle);
        assert_eq!(title_text(&items), expected);
        assert!(items.iter().all(|item| item.color == color));
    }
    let layer = &mut p.graph_mut(g).unwrap().layers[0];
    layer.y_axis.title = Some("%(2.?Y)".into());
    layer.y_axis.color_follows_plot = true;
    let ticks = title_items(&p, g, 0, ObjectKind::YAxis);
    assert!(!ticks.is_empty());
    assert!(ticks.iter().all(|item| item.color == Color::RED));
    p.graph_mut(g).unwrap().layers[0].y_axis.title_color_follows_plot = false;
    let items = title_items(&p, g, 0, ObjectKind::YTitle);
    assert_eq!(title_text(&items), "Current 2 (mA)");
    assert!(items.iter().all(|item| item.color == Color::rgb(17, 34, 51)));
}

#[test]
fn paired_and_inward_qualified_automatic_titles_use_the_same_target_layer() {
    for inward in [false, true] {
        let (mut p, g) = automatic_titles();
        let layer = &mut p.graph_mut(g).unwrap().layers[0];
        for axis in [&mut layer.x_axis, &mut layer.y_axis] {
            axis.show_opposite = true;
            axis.opposite_ticks = true;
            axis.opposite_offset_pct = Some(5.0);
            axis.opposite_style.show_title = Some(true);
            axis.offset_pct = if inward { -25.0 } else { 0.0 };
        }
        for (kind, expected) in [(ObjectKind::XTitle, "Potential"), (ObjectKind::YTitle, "Current 2 (mA)")] {
            let items = title_items(&p, g, 0, kind);
            assert_eq!(title_text(&items), format!("{expected}{expected}"));
            assert!(items.iter().all(|item| item.color == Color::BLUE));
        }
    }
}
