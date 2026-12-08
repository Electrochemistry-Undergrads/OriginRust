//! Bounded metadata patterns in Cartesian axis-title substitutions (T58).
use super::*;
use crate::scene::{Item, ObjectKind, TextItem};
use sheaf_core::{Color, template::Template};

fn formatted_titles() -> (Project, WindowId) {
    let (mut p, g) =
        tests::project(Template::LineSymbol, vec![1.0, 2.0, 3.0], vec![vec![2.0, 3.0, 4.0], vec![4.0, 3.0, 2.0]]);
    let layer = &mut p.graph_mut(g).unwrap().layers[0];
    for (plot, color) in layer.plots.iter_mut().zip([Color::RED, Color::BLUE]) {
        plot.line.color = color;
        plot.symbol.color = color;
    }
    layer.x_axis.title = Some("%(?X,@(@LL<@LU>))".into());
    layer.y_axis.title = Some(r"\b(%(2,@(@LL<@LU>)))".into());
    for axis in [&mut layer.x_axis, &mut layer.y_axis] {
        axis.title_color_follows_plot = true;
        axis.title_font.color = Color::rgb(17, 34, 51);
        axis.title_font.bold = false;
    }
    (p, g)
}

fn title_items(p: &Project, g: WindowId, kind: ObjectKind) -> Vec<TextItem> {
    let scene = graph_scene(p, g).unwrap();
    let layer = &scene.layers[0];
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
fn metadata_patterns_combine_names_units_and_preserve_title_source_colour() {
    let (p, g) = formatted_titles();
    for (kind, expected, color) in
        [(ObjectKind::YTitle, "Current 2<mA>", Color::BLUE), (ObjectKind::XTitle, "Potential<V>", Color::RED)]
    {
        let items = title_items(&p, g, kind);
        assert_eq!(title_text(&items), expected, "a title metadata pattern combines its column values");
        assert!(!items.is_empty());
        assert!(items.iter().all(|item| item.color == color));
        if kind == ObjectKind::YTitle {
            assert!(items.iter().all(|item| item.bold));
        }
    }
}

#[test]
fn scalar_pattern_fields_keep_case_punctuation_and_unicode() {
    let (mut p, g) = formatted_titles();
    let y = p.graph(g).unwrap().layers[0].plots[1].y;
    p.column_mut(y).unwrap().short_name = "Y2".into();
    p.graph_mut(g).unwrap().layers[0].y_axis.title = Some("%(2,@(Ω @ll (@lu), @LC @LS @LA))".into());
    let items = title_items(&p, g, ObjectKind::YTitle);
    assert_eq!(title_text(&items), "Ω Current 2 (mA), Scan 2 Y2 Current 2");
    assert!(items.iter().all(|item| item.color == Color::BLUE));
}

#[test]
fn numeric_designated_qualified_and_automatic_references_share_title_patterns() {
    let (mut p, g) = formatted_titles();
    for (raw, expected, color) in [
        ("%(2X,@(@LL<@LU>))", "Potential<V>", Color::BLUE),
        ("%(2Y,@(@LL<@LU>))", "Current 2<mA>", Color::BLUE),
        ("%(1.2,@(@LL<@LU>))", "Current 2<mA>", Color::BLUE),
        ("%(1.2x,@(@ll/@lu))", "Potential/V", Color::BLUE),
        ("%(1.?Y,@(@LL<@LU>))", "Current 1<mA>", Color::RED),
        ("%(?Y,@(@LL<@LU>))", "Current 1<mA>", Color::RED),
    ] {
        p.graph_mut(g).unwrap().layers[0].y_axis.title = Some(raw.into());
        let items = title_items(&p, g, ObjectKind::YTitle);
        assert_eq!(title_text(&items), expected, "{raw}");
        assert!(items.iter().all(|item| item.color == color), "{raw}");
    }
}

#[test]
fn missing_pattern_fields_and_empty_patterns_keep_authored_punctuation() {
    let (mut p, g) = formatted_titles();
    let y = p.graph(g).unwrap().layers[0].plots[1].y;
    let column = p.column_mut(y).unwrap();
    column.long_name.clear();
    column.units.clear();
    column.comments.clear();
    column.short_name = "YY".into();
    p.graph_mut(g).unwrap().layers[0].y_axis.title = Some("%(2,@([@LL|@LU|@LC] @LA))".into());
    let items = title_items(&p, g, ObjectKind::YTitle);
    assert_eq!(title_text(&items), "[||] YY");
    assert!(items.iter().all(|item| item.color == Color::BLUE));
    p.graph_mut(g).unwrap().layers[0].y_axis.title = Some("%(2,@())".into());
    assert_eq!(title_text(&title_items(&p, g, ObjectKind::YTitle)), "");
}

#[test]
fn unsupported_and_unclosed_patterns_are_literal_as_whole_compounds() {
    let (mut p, g) = formatted_titles();
    for raw in [
        "%(2,@(@UNKNOWN))",
        "%(?Y,@(@UNKNOWN))",
        "%(2,@(@LD))",
        "%(2,@(@LC2))",
        "%(2,@(@(@LL)))",
        "%(2,@(@LL %(?Y)))",
        "%(?Y,@(@LL $(2+2)))",
        "%(2,@(@LLsuffix))",
        "%(2,@(@LL<@LU>)",
        "%(?Y,@(@LL<@LU>)",
    ] {
        p.graph_mut(g).unwrap().layers[0].y_axis.title = Some(raw.into());
        let items = title_items(&p, g, ObjectKind::YTitle);
        assert_eq!(title_text(&items), raw, "{raw}");
        assert!(items.iter().all(|item| item.color == Color::RED), "{raw}");
    }
    p.graph_mut(g).unwrap().layers[0].y_axis.title = Some("%(2,@(@UNKNOWN)) / %(2,@(@LL<@LU>))".into());
    let items = title_items(&p, g, ObjectKind::YTitle);
    assert_eq!(title_text(&items), "%(2,@(@UNKNOWN)) / Current 2<mA>");
    assert!(items.iter().all(|item| item.color == Color::BLUE));
}

#[test]
fn pattern_metadata_values_are_never_rescanned_and_the_project_is_unchanged() {
    let (mut p, g) = formatted_titles();
    let y = p.graph(g).unwrap().layers[0].plots[1].y;
    let column = p.column_mut(y).unwrap();
    column.long_name = "@LU %(1,@LL)".into();
    column.units = "@LL".into();
    p.graph_mut(g).unwrap().layers[0].y_axis.title = Some("%(2,@(@LL | @LU))".into());
    let before = p.clone();
    let items = title_items(&p, g, ObjectKind::YTitle);
    assert_eq!(title_text(&items), "@LU %(1,@LL) | @LL");
    assert!(items.iter().all(|item| item.color == Color::BLUE));
    assert_eq!(p, before);
}

#[test]
fn pattern_body_styles_and_verbatim_fields_keep_their_meaning() {
    let (mut p, g) = formatted_titles();
    p.graph_mut(g).unwrap().layers[0].y_axis.title = Some(r"%(2,@(\b(@LL) [@LU]))".into());
    let items = title_items(&p, g, ObjectKind::YTitle);
    assert_eq!(title_text(&items), "Current 2 [mA]");
    assert!(items.iter().any(|item| item.text.contains("Current 2") && item.bold));
    assert!(items.iter().any(|item| item.text.contains("mA") && !item.bold));
    p.graph_mut(g).unwrap().layers[0].y_axis.title = Some(r"%(2,@(A \v(@UNKNOWN @LL) @LU))".into());
    let items = title_items(&p, g, ObjectKind::YTitle);
    assert_eq!(title_text(&items), "A @UNKNOWN @LL mA");
    assert!(items.iter().all(|item| item.color == Color::BLUE));
}

#[test]
fn literal_outer_patterns_and_escaped_inner_markers_are_preserved() {
    let (mut p, g) = formatted_titles();
    for raw in [r"\v(%(2,@(@LL<@LU>))) / %(?Y,@LL)", r"\h(%(2,@(@LL<@LU>))) / %(?Y,@LL)"] {
        p.graph_mut(g).unwrap().layers[0].y_axis.title = Some(raw.into());
        let items = title_items(&p, g, ObjectKind::YTitle);
        let text = title_text(&items);
        assert!(text.contains("%(2,@(@LL<@LU>))"), "{raw}: {text}");
        assert!(text.ends_with("/ Current 1"), "{raw}: {text}");
        assert!(items.iter().all(|item| item.color == Color::RED), "{raw}");
    }
    for (raw, expected) in [(r"%(2,@(\\v(@LL)))", "Current 2"), (r"%(2,@(\\\v(@LL)))", "@LL")] {
        p.graph_mut(g).unwrap().layers[0].y_axis.title = Some(raw.into());
        let items = title_items(&p, g, ObjectKind::YTitle);
        assert!(title_text(&items).contains(expected), "{raw}: {}", title_text(&items));
        assert!(items.iter().all(|item| item.color == Color::BLUE), "{raw}");
    }
}

#[test]
fn paired_and_inward_formatted_titles_keep_text_and_colour() {
    for inward in [false, true] {
        let (mut p, g) = formatted_titles();
        let layer = &mut p.graph_mut(g).unwrap().layers[0];
        for axis in [&mut layer.x_axis, &mut layer.y_axis] {
            axis.show_opposite = true;
            axis.opposite_ticks = true;
            axis.opposite_offset_pct = Some(5.0);
            axis.opposite_style.show_title = Some(true);
            axis.offset_pct = if inward { -25.0 } else { 0.0 };
        }
        for (kind, expected, color) in
            [(ObjectKind::XTitle, "Potential<V>", Color::RED), (ObjectKind::YTitle, "Current 2<mA>", Color::BLUE)]
        {
            let items = title_items(&p, g, kind);
            assert_eq!(title_text(&items), format!("{expected}{expected}"));
            assert!(items.iter().all(|item| item.color == color));
        }
    }
}

#[test]
fn non_column_automatic_fallbacks_keep_the_existing_text() {
    let (mut p, g) = formatted_titles();
    p.graph_mut(g).unwrap().layers[0].plots[0].x = None;
    assert_eq!(title_text(&title_items(&p, g, ObjectKind::XTitle)), "Row");
    p.graph_mut(g).unwrap().layers[0].plots[0].kind = sheaf_core::graph::PlotKind::Histogram;
    p.graph_mut(g).unwrap().layers[0].y_axis.title = Some("%(?Y,@(@LL<@LU>)) / %(2,@(@LL<@LU>))".into());
    let items = title_items(&p, g, ObjectKind::YTitle);
    assert_eq!(title_text(&items), "Count / Current 2<mA>");
    assert!(items.iter().all(|item| item.color == Color::BLUE));
}

#[test]
fn formatted_titles_keep_fixed_rgb_and_the_axes_keep_their_colour_source() {
    let (mut p, g) = formatted_titles();
    let layer = &mut p.graph_mut(g).unwrap().layers[0];
    layer.x_axis.color_follows_plot = true;
    layer.y_axis.color_follows_plot = true;
    for kind in [ObjectKind::XAxis, ObjectKind::YAxis] {
        let items = title_items(&p, g, kind);
        assert!(!items.is_empty());
        assert!(items.iter().all(|item| item.color == Color::RED));
    }
    p.graph_mut(g).unwrap().layers[0].y_axis.title_color_follows_plot = false;
    let items = title_items(&p, g, ObjectKind::YTitle);
    assert_eq!(title_text(&items), "Current 2<mA>");
    assert!(items.iter().all(|item| item.color == Color::rgb(17, 34, 51)));
}
