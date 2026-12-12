//! Layer-qualified title references stay within their owning graph (T58).
use super::*;
use crate::scene::{Item, ObjectKind, TextItem};
use sheaf_core::{Color, template::Template};

fn qualified_titles() -> (Project, WindowId) {
    let (mut p, g) =
        tests::project(Template::LineSymbol, vec![1.0, 2.0, 3.0], vec![vec![2.0, 3.0, 4.0], vec![4.0, 3.0, 2.0]]);
    let graph = p.graph_mut(g).unwrap();
    let first = &mut graph.layers[0];
    for (plot, color) in first.plots.iter_mut().zip([Color::RED, Color::BLACK]) {
        plot.line.color = color;
        plot.symbol.color = color;
    }
    first.x_axis.title = Some(r"\b(%(2.1X,@LL))".into());
    first.y_axis.title = Some("%(2.2,@LG)".into());
    for axis in [&mut first.x_axis, &mut first.y_axis] {
        axis.title_color_follows_plot = true;
        axis.title_font.color = Color::rgb(17, 34, 51);
    }
    let mut second = first.clone();
    second.plots[0].x = Some(first.plots[0].y);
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
fn qualified_titles_use_the_specified_layer_plot_metadata_and_colour() {
    let (p, g) = qualified_titles();
    for (kind, expected, color) in
        [(ObjectKind::XTitle, "Current 1", Color::rgb(0, 128, 0)), (ObjectKind::YTitle, "Current 2 (mA)", Color::BLUE)]
    {
        let items = title_items(&p, g, 0, kind);
        assert_eq!(title_text(&items), expected, "a qualified title reads its specified layer's source");
        assert!(!items.is_empty());
        assert!(items.iter().all(|item| item.color == color));
        if kind == ObjectKind::XTitle {
            assert!(items.iter().all(|item| item.bold));
        }
    }
}

#[test]
fn local_indices_are_relative_to_each_title_layer() {
    let (mut p, g) = qualified_titles();
    for layer in &mut p.graph_mut(g).unwrap().layers {
        layer.y_axis.title = Some("%(2,@LL)".into());
    }
    for (layer, color) in [(0, Color::BLACK), (1, Color::BLUE)] {
        let items = title_items(&p, g, layer, ObjectKind::YTitle);
        assert_eq!(title_text(&items), "Current 2");
        assert!(items.iter().all(|item| item.color == color));
    }
}

#[test]
fn qualified_defaults_options_and_first_valid_reference_reuse_existing_rules() {
    let (mut p, g) = qualified_titles();
    for (raw, expected, color) in [
        ("%(2.1)", "Scan 1", Color::rgb(0, 128, 0)),
        ("%( 2 . 1x , @LU ) / %(2.2y,@LC)", "mA / Scan 2", Color::rgb(0, 128, 0)),
        ("%(2.2X,@LL) / %(2.2Y,@LL)", "Potential / Current 2", Color::BLUE),
        ("%(1.2,@LL) / %(2.1,@LL)", "Current 2 / Current 1", Color::BLACK),
    ] {
        p.graph_mut(g).unwrap().layers[0].y_axis.title = Some(raw.into());
        let items = title_items(&p, g, 0, ObjectKind::YTitle);
        assert_eq!(title_text(&items), expected, "{raw}");
        assert!(items.iter().all(|item| item.color == color), "{raw}");
    }
}

#[test]
fn invalid_layers_plots_and_unsupported_qualified_forms_remain_literal() {
    let (mut p, g) = qualified_titles();
    for raw in [
        "%(0.1,@LL)",
        "%(999.1,@LL)",
        "%(184467440737095516160.1,@LL)",
        "%(2.0,@LL)",
        "%(2.999,@LL)",
        "%(2.184467440737095516160,@LL)",
        "%(2.1.1,@LL)",
        "%(3.?Y,@LL)",
        "%(2.1Z,@LL)",
        "%(2.1,@(@UNKNOWN))",
        "%(99,%(2.1,@LL))",
    ] {
        p.graph_mut(g).unwrap().layers[0].y_axis.title = Some(raw.into());
        let items = title_items(&p, g, 0, ObjectKind::YTitle);
        assert_eq!(title_text(&items), raw, "{raw}");
        assert!(items.iter().all(|item| item.color == Color::RED), "{raw}");
    }
    p.graph_mut(g).unwrap().layers[0].y_axis.title = Some("%(999.1,@LL) / %(2.2,@LL)".into());
    let items = title_items(&p, g, 0, ObjectKind::YTitle);
    assert_eq!(title_text(&items), "%(999.1,@LL) / Current 2");
    assert!(items.iter().all(|item| item.color == Color::BLUE));
}

#[test]
fn missing_x_and_hidden_target_plots_keep_their_saved_slots() {
    let (mut p, g) = qualified_titles();
    let graph = p.graph_mut(g).unwrap();
    graph.layers[1].plots[0].x = None;
    graph.layers[1].plots[0].visible = false;
    graph.layers[1].display.show_data = false;
    graph.layers[0].y_axis.title = Some("%(2.1X,@LL) / %(2.2Y,@LL)".into());
    let items = title_items(&p, g, 0, ObjectKind::YTitle);
    assert_eq!(title_text(&items), "%(2.1X,@LL) / Current 2");
    assert!(items.iter().all(|item| item.color == Color::BLUE));
    p.graph_mut(g).unwrap().layers[0].y_axis.title = Some("%(2.1Y,@LL)".into());
    let items = title_items(&p, g, 0, ObjectKind::YTitle);
    assert_eq!(title_text(&items), "Current 1");
    assert!(items.iter().all(|item| item.color == Color::rgb(0, 128, 0)));
}

#[test]
fn protected_qualified_references_and_escaped_markers_retain_their_rules() {
    let (mut p, g) = qualified_titles();
    for raw in [r"\v(%(2.2,@LL)) / %(1.1,@LL)", r"\h(%(2.2,@LL)) / %(1.1,@LL)", r"\\\v(%(2.2,@LL)) / %(1.1,@LL)"] {
        p.graph_mut(g).unwrap().layers[0].y_axis.title = Some(raw.into());
        let items = title_items(&p, g, 0, ObjectKind::YTitle);
        let text = title_text(&items);
        assert!(text.contains("%(2.2,@LL)"), "{raw}: {text}");
        assert!(text.ends_with("/ Current 1"), "{raw}: {text}");
        assert!(items.iter().all(|item| item.color == Color::RED), "{raw}");
    }
    for raw in [r"\\v(%(2.2,@LL))", r"\\h(%(2.2,@LL))"] {
        p.graph_mut(g).unwrap().layers[0].y_axis.title = Some(raw.into());
        let items = title_items(&p, g, 0, ObjectKind::YTitle);
        let text = title_text(&items);
        assert!(text.contains("Current 2"), "{raw}: {text}");
        assert!(!text.contains("%(2.2,@LL)"), "{raw}: {text}");
        assert!(items.iter().all(|item| item.color == Color::BLUE), "{raw}");
    }
}

#[test]
fn qualified_metadata_is_not_rescanned_and_rendering_leaves_the_project_unchanged() {
    let (mut p, g) = qualified_titles();
    let y = p.graph(g).unwrap().layers[1].plots[1].y;
    p.column_mut(y).unwrap().long_name = "Raw %(1.1,@LL) %(?Y,@LL)".into();
    p.graph_mut(g).unwrap().layers[0].y_axis.title = Some("%(2.2,@LL)".into());
    let before = p.clone();
    let items = title_items(&p, g, 0, ObjectKind::YTitle);
    assert_eq!(title_text(&items), "Raw %(1.1,@LL) %(?Y,@LL)");
    assert!(items.iter().all(|item| item.color == Color::BLUE));
    assert_eq!(p, before);
}

#[test]
fn paired_and_inward_titles_keep_the_graph_context() {
    for inward in [false, true] {
        let (mut p, g) = qualified_titles();
        let layer = &mut p.graph_mut(g).unwrap().layers[0];
        for axis in [&mut layer.x_axis, &mut layer.y_axis] {
            axis.show_opposite = true;
            axis.opposite_ticks = true;
            axis.opposite_offset_pct = Some(5.0);
            axis.opposite_style.show_title = Some(true);
            axis.offset_pct = if inward { -25.0 } else { 0.0 };
        }
        for (kind, expected, color) in [
            (ObjectKind::XTitle, "Current 1", Color::rgb(0, 128, 0)),
            (ObjectKind::YTitle, "Current 2 (mA)", Color::BLUE),
        ] {
            let items = title_items(&p, g, 0, kind);
            assert_eq!(title_text(&items), format!("{expected}{expected}"));
            assert!(items.iter().all(|item| item.color == color));
        }
    }
}

#[test]
fn qualified_title_colours_keep_fixed_rgb_and_leave_tick_colours_unchanged() {
    let (mut p, g) = qualified_titles();
    let layer = &mut p.graph_mut(g).unwrap().layers[0];
    layer.x_axis.color_follows_plot = true;
    layer.y_axis.color_follows_plot = true;
    for kind in [ObjectKind::XAxis, ObjectKind::YAxis] {
        let items = title_items(&p, g, 0, kind);
        assert!(!items.is_empty());
        assert!(items.iter().all(|item| item.color == Color::RED));
    }
    let layer = &mut p.graph_mut(g).unwrap().layers[0];
    layer.x_axis.title_color_follows_plot = false;
    layer.y_axis.title_color_follows_plot = false;
    for (kind, expected) in [(ObjectKind::XTitle, "Current 1"), (ObjectKind::YTitle, "Current 2 (mA)")] {
        let items = title_items(&p, g, 0, kind);
        assert_eq!(title_text(&items), expected);
        assert!(items.iter().all(|item| item.color == Color::rgb(17, 34, 51)));
    }
}
