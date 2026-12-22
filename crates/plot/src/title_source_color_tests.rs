//! Indexed axis-title text and its followed plot colour (T58).
use super::*;
use crate::scene::{Item, ObjectKind, TextItem};
use argos_core::{Color, template::Template};

fn indexed_titles() -> (Project, WindowId) {
    let (mut p, g) =
        tests::project(Template::LineSymbol, vec![1.0, 2.0, 3.0], vec![vec![2.0, 3.0, 4.0], vec![4.0, 3.0, 2.0]]);
    let layer = &mut p.graph_mut(g).unwrap().layers[0];
    for (plot, color) in layer.plots.iter_mut().zip([Color::RED, Color::BLUE]) {
        plot.line.color = color;
        plot.symbol.color = color;
    }
    layer.x_axis.title = Some(r"\b(%(2,@LL))".into());
    layer.y_axis.title = Some("%(2,@LG)".into());
    for axis in [&mut layer.x_axis, &mut layer.y_axis] {
        axis.title_color_follows_plot = true;
        axis.color_follows_plot = true;
        axis.title_font.color = Color::rgb(17, 34, 51);
    }
    (p, g)
}

fn title_items(p: &Project, g: WindowId, kind: ObjectKind) -> Vec<TextItem> {
    let scene = graph_scene(p, g).unwrap();
    let mut out = Vec::new();
    for layer in &scene.layers {
        for object in layer.objects.iter().filter(|object| object.kind == kind) {
            out.extend(layer.overlay[object.items.clone()].iter().filter_map(|item| match item {
                Item::Text(text) => Some(text.clone()),
                _ => None,
            }));
        }
    }
    out
}

#[test]
fn indexed_axis_titles_use_the_referenced_plot_text_and_colour() {
    let (p, g) = indexed_titles();
    for (kind, expected) in [(ObjectKind::XTitle, "Current 2"), (ObjectKind::YTitle, "Current 2 (mA)")] {
        let items = title_items(&p, g, kind);
        assert!(!items.is_empty(), "an indexed axis title is drawn");
        assert!(
            items.iter().all(|item| item.color == Color::BLUE),
            "indexed title follows the referenced plot colour: {items:?}"
        );
        assert_eq!(items.iter().map(|item| item.text.as_str()).collect::<String>(), expected);
        if kind == ObjectKind::XTitle {
            assert!(items.iter().all(|item| item.bold), "surrounding title markup stays intact");
        }
    }
}

fn resolved_y_title(p: &Project, g: WindowId) -> String {
    let graph = p.graph(g).unwrap();
    let layer = &graph.layers[0];
    let drawn = data::collect_graph(p, graph);
    layout::resolved_title(p, graph, &drawn, layer, &layer.y_axis, &drawn[0].plots, true)
}

#[test]
fn hidden_plots_do_not_renumber_indexed_title_sources() {
    let (mut p, g) = indexed_titles();
    p.graph_mut(g).unwrap().layers[0].plots[0].visible = false;
    assert_eq!(resolved_y_title(&p, g), "Current 2 (mA)");
    let items = title_items(&p, g, ObjectKind::YTitle);
    assert!(!items.is_empty());
    assert!(items.iter().all(|item| item.color == Color::BLUE));
}

#[test]
fn bare_indexed_title_uses_the_existing_plot_label_default() {
    let (mut p, g) = indexed_titles();
    p.graph_mut(g).unwrap().layers[0].y_axis.title = Some("Plot %(2)".into());
    assert_eq!(resolved_y_title(&p, g), "Plot Scan 2");
    let items = title_items(&p, g, ObjectKind::YTitle);
    assert_eq!(items.iter().map(|item| item.text.as_str()).collect::<String>(), "Plot Scan 2");
    assert!(items.iter().all(|item| item.color == Color::BLUE));
}

#[test]
fn indexed_titles_keep_fixed_rgb_when_follow_plot_is_off() {
    let (mut p, g) = indexed_titles();
    let layer = &mut p.graph_mut(g).unwrap().layers[0];
    layer.x_axis.title_color_follows_plot = false;
    layer.y_axis.title_color_follows_plot = false;
    for kind in [ObjectKind::XTitle, ObjectKind::YTitle] {
        let items = title_items(&p, g, kind);
        assert!(!items.is_empty());
        assert!(items.iter().all(|item| item.color == Color::rgb(17, 34, 51)));
    }
    assert_eq!(resolved_y_title(&p, g), "Current 2 (mA)");
}

#[test]
fn protected_invalid_and_unsupported_title_references_keep_their_raw_text() {
    let (mut p, g) = indexed_titles();
    for raw in [
        "%( 0 , @LL )",
        "%(999,@LL)",
        "%(184467440737095516160,@LL)",
        "%(2.1,@LL)",
        "%(2Z,@LL)",
        "%(2,@(@UNKNOWN))",
        "%(99,%(2,@LL))",
        "%(0,@(%(2,@LL)",
        r"\v(%(2,@LL))",
        r"\h(%(2,@LL))",
        r"\ww(%(2,@LL))",
    ] {
        p.graph_mut(g).unwrap().layers[0].y_axis.title = Some(raw.into());
        assert_eq!(resolved_y_title(&p, g), raw, "{raw}");
        let items = title_items(&p, g, ObjectKind::YTitle);
        assert!(!items.is_empty(), "{raw}");
        assert!(items.iter().all(|item| item.color == Color::RED), "{raw}: {items:?}");
    }
}

#[test]
fn inserted_title_metadata_is_not_substituted_again_or_used_as_a_colour_reference() {
    let (mut p, g) = indexed_titles();
    let plots = p.graph(g).unwrap().layers[0].plots.clone();
    p.column_mut(plots[0].y).unwrap().long_name = "Raw %(2,@LL)".into();
    p.column_mut(plots[1].y).unwrap().long_name = "Other %(1,@LL) %(?Y,@LL)".into();
    for (raw, expected, color) in
        [("%(?Y,@LL)", "Raw %(2,@LL)", Color::RED), ("%(2,@LL)", "Other %(1,@LL) %(?Y,@LL)", Color::BLUE)]
    {
        p.graph_mut(g).unwrap().layers[0].y_axis.title = Some(raw.into());
        let before = p.clone();
        assert_eq!(resolved_y_title(&p, g), expected);
        let items = title_items(&p, g, ObjectKind::YTitle);
        assert_eq!(items.iter().map(|item| item.text.as_str()).collect::<String>(), expected);
        assert!(items.iter().all(|item| item.color == color));
        assert_eq!(p, before, "drawing leaves raw titles and source metadata unchanged");
    }
}

#[test]
fn referenced_scatter_title_uses_its_symbol_colour() {
    let (mut p, g) = indexed_titles();
    let plot = &mut p.graph_mut(g).unwrap().layers[0].plots[1];
    plot.kind = argos_core::graph::PlotKind::Scatter;
    plot.line.color = Color::RED;
    plot.symbol.color = Color::BLUE;
    let items = title_items(&p, g, ObjectKind::YTitle);
    assert!(!items.is_empty());
    assert!(items.iter().all(|item| item.color == Color::BLUE));
}

#[test]
fn indexed_title_colour_does_not_redirect_axis_or_tick_colours() {
    let (p, g) = indexed_titles();
    for kind in [ObjectKind::XAxis, ObjectKind::YAxis] {
        let ticks = title_items(&p, g, kind);
        assert!(!ticks.is_empty());
        assert!(ticks.iter().all(|item| item.color == Color::RED));
    }
    assert!(title_items(&p, g, ObjectKind::YTitle).iter().all(|item| item.color == Color::BLUE));
}

#[test]
fn automatic_tokens_mix_with_indexed_titles_and_the_first_valid_explicit_source_sets_colour() {
    let (mut p, g) = indexed_titles();
    p.graph_mut(g).unwrap().layers[0].y_axis.title = Some("%(?X,@LL) / %(999,@LL) / %(2,@LL) / %(1,@LL)".into());
    assert_eq!(resolved_y_title(&p, g), "Potential / %(999,@LL) / Current 2 / Current 1");
    let items = title_items(&p, g, ObjectKind::YTitle);
    assert!(!items.is_empty());
    assert!(items.iter().all(|item| item.color == Color::BLUE));
}

fn title_groups(p: &Project, g: WindowId, layer: usize, kind: ObjectKind) -> Vec<Vec<TextItem>> {
    let scene = graph_scene(p, g).unwrap();
    let layer = &scene.layers[layer];
    layer
        .objects
        .iter()
        .filter(|object| object.kind == kind)
        .map(|object| {
            layer.overlay[object.items.clone()]
                .iter()
                .filter_map(|item| match item {
                    Item::Text(text) => Some(text.clone()),
                    _ => None,
                })
                .collect::<Vec<_>>()
        })
        .filter(|items| !items.is_empty())
        .collect()
}

#[test]
fn paired_and_inward_titles_inherit_the_same_indexed_source_and_colour() {
    for inward in [false, true] {
        let (mut p, g) = indexed_titles();
        let layer = &mut p.graph_mut(g).unwrap().layers[0];
        for axis in [&mut layer.x_axis, &mut layer.y_axis] {
            axis.show_opposite = true;
            axis.opposite_ticks = true;
            axis.opposite_offset_pct = Some(5.0);
            axis.opposite_style.show_title = Some(true);
            axis.opposite_style.show_tick_labels = Some(true);
            axis.offset_pct = if inward { -25.0 } else { 0.0 };
        }
        for (kind, expected, primary_angle, facing_angle) in [
            (ObjectKind::XTitle, "Current 2", if inward { 90.0 } else { 0.0 }, 0.0),
            (ObjectKind::YTitle, "Current 2 (mA)", if inward { 0.0 } else { 90.0 }, 90.0),
        ] {
            let groups = title_groups(&p, g, 0, kind);
            assert_eq!(groups.len(), 2, "both supported edges draw a title");
            for (items, angle) in groups.iter().zip([primary_angle, facing_angle]) {
                assert_eq!(items.iter().map(|item| item.text.as_str()).collect::<String>(), expected);
                assert!(items.iter().all(|item| item.color == Color::BLUE));
                assert!(items.iter().all(|item| (item.rotate_ccw - angle).abs() < 1e-8));
            }
        }
    }
}

#[test]
fn a_facing_title_keeps_its_source_when_the_primary_title_is_hidden() {
    let (mut p, g) = indexed_titles();
    let layer = &mut p.graph_mut(g).unwrap().layers[0];
    for axis in [&mut layer.x_axis, &mut layer.y_axis] {
        axis.show_title = false;
        axis.show_opposite = true;
        axis.opposite_offset_pct = Some(5.0);
        axis.opposite_style.show_title = Some(true);
    }
    for (kind, expected) in [(ObjectKind::XTitle, "Current 2"), (ObjectKind::YTitle, "Current 2 (mA)")] {
        let groups = title_groups(&p, g, 0, kind);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].iter().map(|item| item.text.as_str()).collect::<String>(), expected);
        assert!(groups[0].iter().all(|item| item.color == Color::BLUE));
    }
}

#[test]
fn separate_opposed_layers_resolve_their_own_different_title_sources() {
    let (mut p, g) = indexed_titles();
    let mut facing = p.graph(g).unwrap().layers[0].clone();
    facing.x_axis.side = argos_core::graph::AxisSide::Opposite;
    facing.y_axis.side = argos_core::graph::AxisSide::Opposite;
    facing.x_axis.title = Some("%(1,@LL)".into());
    facing.y_axis.title = Some("%(1,@LG)".into());
    p.graph_mut(g).unwrap().layers.push(facing);
    for (layer, kind, expected, color) in [
        (0, ObjectKind::XTitle, "Current 2", Color::BLUE),
        (0, ObjectKind::YTitle, "Current 2 (mA)", Color::BLUE),
        (1, ObjectKind::XTitle, "Current 1", Color::RED),
        (1, ObjectKind::YTitle, "Current 1 (mA)", Color::RED),
    ] {
        let groups = title_groups(&p, g, layer, kind);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].iter().map(|item| item.text.as_str()).collect::<String>(), expected);
        assert!(groups[0].iter().all(|item| item.color == color));
    }
}
