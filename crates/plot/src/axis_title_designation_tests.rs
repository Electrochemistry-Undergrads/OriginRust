//! X/Y-designated plot references choose metadata independently of the title axis (T58).
use super::*;
use crate::scene::{Item, ObjectKind, TextItem};
use sheaf_core::{Color, template::Template};

fn designated_titles() -> (Project, WindowId) {
    let (mut p, g) =
        tests::project(Template::LineSymbol, vec![1.0, 2.0, 3.0], vec![vec![2.0, 3.0, 4.0], vec![4.0, 3.0, 2.0]]);
    let layer = &mut p.graph_mut(g).unwrap().layers[0];
    layer.plots[1].x = Some(layer.plots[0].y);
    for (plot, color) in layer.plots.iter_mut().zip([Color::RED, Color::BLUE]) {
        plot.line.color = color;
        plot.symbol.color = color;
    }
    layer.x_axis.title = Some(r"\b(%(2X,@LL))".into());
    layer.y_axis.title = Some("%(2Y,@LG)".into());
    for axis in [&mut layer.x_axis, &mut layer.y_axis] {
        axis.title_color_follows_plot = true;
        axis.title_font.color = Color::rgb(17, 34, 51);
    }
    (p, g)
}

fn title_items(p: &Project, g: WindowId, kind: ObjectKind) -> Vec<TextItem> {
    let scene = graph_scene(p, g).unwrap();
    scene
        .layers
        .iter()
        .flat_map(|layer| {
            layer.objects.iter().filter(move |object| object.kind == kind).flat_map(|object| {
                layer.overlay[object.items.clone()].iter().filter_map(|item| match item {
                    Item::Text(text) => Some(text.clone()),
                    _ => None,
                })
            })
        })
        .collect()
}

fn title_text(items: &[TextItem]) -> String {
    items.iter().map(|item| item.text.as_str()).collect()
}

#[test]
fn designated_titles_read_the_selected_column_and_follow_its_plot_colour() {
    let (p, g) = designated_titles();
    for (kind, expected) in [(ObjectKind::XTitle, "Current 1"), (ObjectKind::YTitle, "Current 2 (mA)")] {
        let items = title_items(&p, g, kind);
        assert_eq!(title_text(&items), expected, "a designated title reads its selected source column");
        assert!(!items.is_empty());
        assert!(items.iter().all(|item| item.color == Color::BLUE));
        if kind == ObjectKind::XTitle {
            assert!(items.iter().all(|item| item.bold));
        }
    }
}

#[test]
fn designation_selects_metadata_independently_of_the_title_axis() {
    let (mut p, g) = designated_titles();
    let layer = &mut p.graph_mut(g).unwrap().layers[0];
    layer.x_axis.title = Some("%(2Y,@LG)".into());
    layer.y_axis.title = Some("%(2X,@LG)".into());
    for (kind, expected) in [(ObjectKind::XTitle, "Current 2 (mA)"), (ObjectKind::YTitle, "Current 1 (mA)")] {
        let items = title_items(&p, g, kind);
        assert_eq!(title_text(&items), expected);
        assert!(items.iter().all(|item| item.color == Color::BLUE));
    }
}

#[test]
fn designated_options_bare_defaults_and_letter_case_reuse_existing_metadata_rules() {
    let (mut p, g) = designated_titles();
    for (raw, expected) in [
        ("%(2X)", "Scan 1"),
        ("%(2Y)", "Scan 2"),
        ("%( 2x , @LU ) / %(2y,@LC)", "mA / Scan 2"),
        ("%(2X,@LL) / %(2Y,@LL) / %(2,@LL)", "Current 1 / Current 2 / Current 2"),
    ] {
        p.graph_mut(g).unwrap().layers[0].y_axis.title = Some(raw.into());
        let items = title_items(&p, g, ObjectKind::YTitle);
        assert_eq!(title_text(&items), expected, "{raw}");
        assert!(items.iter().all(|item| item.color == Color::BLUE), "{raw}");
    }
}

#[test]
fn missing_x_sources_remain_literal_and_do_not_select_the_plot_colour() {
    let (mut p, g) = designated_titles();
    let layer = &mut p.graph_mut(g).unwrap().layers[0];
    layer.plots[1].x = None;
    layer.y_axis.title = Some("%(2X,@LL) / %(1Y,@LL)".into());
    let items = title_items(&p, g, ObjectKind::YTitle);
    assert_eq!(title_text(&items), "%(2X,@LL) / Current 1");
    assert!(items.iter().all(|item| item.color == Color::RED));
    p.graph_mut(g).unwrap().layers[0].y_axis.title = Some("%(2X,@LL) / %(2Y,@LL)".into());
    let items = title_items(&p, g, ObjectKind::YTitle);
    assert_eq!(title_text(&items), "%(2X,@LL) / Current 2");
    assert!(items.iter().all(|item| item.color == Color::BLUE));
}

#[test]
fn malformed_and_unsupported_designations_stay_literal() {
    let (mut p, g) = designated_titles();
    for raw in [
        "%(2Z,@LL)",
        "%(2Q,@LL)",
        "%(2 X,@LL)",
        "%(2.1X,@LL)",
        "%(0X,@LL)",
        "%(999Y,@LL)",
        "%(2X,@(@UNKNOWN))",
        "%(99,%(2X,@LL))",
    ] {
        p.graph_mut(g).unwrap().layers[0].y_axis.title = Some(raw.into());
        let items = title_items(&p, g, ObjectKind::YTitle);
        assert_eq!(title_text(&items), raw, "{raw}");
        assert!(items.iter().all(|item| item.color == Color::RED), "{raw}");
    }
}

#[test]
fn literal_blocks_and_escaped_markers_keep_their_title_reference_rules() {
    let (mut p, g) = designated_titles();
    for raw in [
        r"\v(%(2X,@LL)) / %(1Y,@LL)",
        r"\h(%(2X,@LL)) / %(1Y,@LL)",
        r"\\\v(%(2X,@LL)) / %(1Y,@LL)",
        r"\\\h(%(2X,@LL)) / %(1Y,@LL)",
    ] {
        p.graph_mut(g).unwrap().layers[0].y_axis.title = Some(raw.into());
        let items = title_items(&p, g, ObjectKind::YTitle);
        let text = title_text(&items);
        assert!(text.contains("%(2X,@LL)"), "{raw}: {text}");
        assert!(text.ends_with("/ Current 1"), "{raw}: {text}");
        assert!(items.iter().all(|item| item.color == Color::RED), "{raw}");
    }
    for raw in [r"\\v(%(2X,@LL))", r"\\h(%(2X,@LL))"] {
        p.graph_mut(g).unwrap().layers[0].y_axis.title = Some(raw.into());
        let items = title_items(&p, g, ObjectKind::YTitle);
        let text = title_text(&items);
        assert!(text.contains("Current 1"), "{raw}: {text}");
        assert!(!text.contains("%(2X,@LL)"), "{raw}: {text}");
        assert!(items.iter().all(|item| item.color == Color::BLUE), "{raw}");
    }
}

#[test]
fn selected_x_metadata_is_not_rescanned_and_rendering_keeps_the_project_unchanged() {
    let (mut p, g) = designated_titles();
    let x = p.graph(g).unwrap().layers[0].plots[1].x.unwrap();
    p.column_mut(x).unwrap().long_name = "Raw %(1Y,@LL) %(?Y,@LL)".into();
    p.graph_mut(g).unwrap().layers[0].y_axis.title = Some("%(2X,@LL)".into());
    let before = p.clone();
    let items = title_items(&p, g, ObjectKind::YTitle);
    assert_eq!(title_text(&items), "Raw %(1Y,@LL) %(?Y,@LL)");
    assert!(items.iter().all(|item| item.color == Color::BLUE));
    assert_eq!(p, before);
}

#[test]
fn hidden_slots_and_fixed_rgb_are_preserved_for_designated_titles() {
    let (mut p, g) = designated_titles();
    p.graph_mut(g).unwrap().layers[0].plots[0].visible = false;
    let items = title_items(&p, g, ObjectKind::XTitle);
    assert_eq!(title_text(&items), "Current 1");
    assert!(items.iter().all(|item| item.color == Color::BLUE));
    p.graph_mut(g).unwrap().layers[0].x_axis.title_color_follows_plot = false;
    let items = title_items(&p, g, ObjectKind::XTitle);
    assert_eq!(title_text(&items), "Current 1");
    assert!(items.iter().all(|item| item.color == Color::rgb(17, 34, 51)));
}
