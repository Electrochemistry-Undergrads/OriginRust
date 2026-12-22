//! Named user label rows share the scalar title/legend decoder (T58).
use super::*;
use crate::scene::{Item, ObjectKind, TextItem};
use argos_core::{Color, template::Template};

fn parameter_project() -> (Project, WindowId) {
    let (mut project, graph) =
        tests::project(Template::LineSymbol, vec![1.0, 2.0, 3.0], vec![vec![2.0, 3.0, 4.0], vec![4.0, 3.0, 2.0]]);
    let plots = project.graph(graph).unwrap().layers[0].plots.clone();
    let x = plots[0].x.unwrap();
    project.column_mut(x).unwrap().params.insert("RunNo".into(), "x-01".into());
    for (index, plot) in plots.iter().enumerate() {
        let column = project.column_mut(plot.y).unwrap();
        column.params.insert("RunNo".into(), format!("scan-{}", 17 + index * 12));
        column.params.insert("温度 / K".into(), format!("{} K", 298 + index));
    }
    let layer = &mut project.graph_mut(graph).unwrap().layers[0];
    for (plot, color) in layer.plots.iter_mut().zip([Color::RED, Color::BLUE]) {
        plot.line.color = color;
        plot.symbol.color = color;
    }
    for axis in [&mut layer.x_axis, &mut layer.y_axis] {
        axis.title_color_follows_plot = true;
        axis.title_font.color = Color::rgb(17, 34, 51);
    }
    (project, graph)
}

fn object_text(project: &Project, graph: WindowId, layer: usize, kind: ObjectKind) -> Vec<TextItem> {
    let scene = graph_scene(project, graph).unwrap();
    let source = &scene.layers[layer];
    source
        .objects
        .iter()
        .filter(|object| object.kind == kind)
        .flat_map(|object| source.overlay[object.items.clone()].iter())
        .filter_map(|item| if let Item::Text(text) = item { Some(text.clone()) } else { None })
        .collect()
}

fn text(items: &[TextItem]) -> String {
    items.iter().map(|item| item.text.as_str()).collect()
}

#[test]
fn numeric_titles_read_the_named_user_parameter_of_the_selected_column() {
    let (mut project, graph) = parameter_project();
    project.graph_mut(graph).unwrap().layers[0].y_axis.title = Some(r#"%(1,@LD"RunNo")"#.into());
    let items = object_text(&project, graph, 0, ObjectKind::YTitle);
    assert_eq!(text(&items), "scan-17");
    assert!(!items.is_empty() && items.iter().all(|item| item.color == Color::RED));
}

#[test]
fn named_pattern_baseline_numeric_title_reads_the_user_row_inside_literals() {
    let (mut project, graph) = parameter_project();
    project.graph_mut(graph).unwrap().layers[0].y_axis.title = Some(r#"%(1,@(Run @LD"RunNo" / @LL))"#.into());
    let items = object_text(&project, graph, 0, ObjectKind::YTitle);
    assert_eq!(text(&items), "Run scan-17 / Current 1");
    assert!(!items.is_empty() && items.iter().all(|item| item.color == Color::RED));
}

#[test]
fn named_pattern_baseline_existing_scalar_pattern_keeps_its_caption() {
    let (mut project, graph) = parameter_project();
    project.graph_mut(graph).unwrap().layers[0].y_axis.title = Some("%(1,@(Run @LL))".into());
    assert_eq!(text(&object_text(&project, graph, 0, ObjectKind::YTitle)), "Run Current 1");
}

#[test]
fn existing_scalar_options_keep_their_text_when_user_parameters_are_present() {
    let (mut project, graph) = parameter_project();
    project.graph_mut(graph).unwrap().layers[0].y_axis.title = Some("%(1,@LL)".into());
    assert_eq!(text(&object_text(&project, graph, 0, ObjectKind::YTitle)), "Current 1");
}

#[test]
fn named_options_ignore_code_case_and_keep_exact_unicode_row_names_and_missing_fields() {
    let (mut project, graph) = parameter_project();
    for (raw, expected, color) in [
        (r#"%(2, @ld"RunNo")"#, "scan-29", Color::BLUE),
        (r#"%(1,@Ld"温度 / K")"#, "298 K", Color::RED),
        (r#"a%(2,@LD"Missing")b"#, "ab", Color::BLUE),
        (r#"a%(2,@LD"runno")b"#, "ab", Color::BLUE),
    ] {
        project.graph_mut(graph).unwrap().layers[0].y_axis.title = Some(raw.into());
        let items = object_text(&project, graph, 0, ObjectKind::YTitle);
        assert_eq!(text(&items), expected, "{raw}");
        assert!(items.iter().all(|item| item.color == color));
    }
}

#[test]
fn x_designations_and_local_automatic_titles_read_their_own_named_parameters() {
    let (mut project, graph) = parameter_project();
    for (raw, expected, color) in [
        (r#"%(2X,@LD"RunNo")"#, "x-01", Color::BLUE),
        (r#"%(1Y,@LD"RunNo")"#, "scan-17", Color::RED),
        (r#"%(?X,@LD"RunNo")"#, "x-01", Color::RED),
        (r#"%(?Y,@LD"RunNo")"#, "scan-17", Color::RED),
    ] {
        project.graph_mut(graph).unwrap().layers[0].x_axis.title = Some(raw.into());
        let items = object_text(&project, graph, 0, ObjectKind::XTitle);
        assert_eq!(text(&items), expected, "{raw}");
        assert!(items.iter().all(|item| item.color == color));
    }
}

#[test]
fn qualified_named_parameters_keep_saved_slots_and_automatic_drawable_selection() {
    let (mut project, graph) = parameter_project();
    let layers = &mut project.graph_mut(graph).unwrap().layers;
    let mut second = layers[0].clone();
    second.plots.rotate_left(1);
    second.x_axis.title = None;
    second.y_axis.title = None;
    second.display.hidden = true;
    layers.push(second);
    for (raw, expected, color) in [
        (r#"%(2.1,@LD"RunNo")"#, "scan-29", Color::BLUE),
        (r#"%(2.?Y,@LD"RunNo")"#, "scan-29", Color::BLUE),
        (r#"%(2.?X,@LD"RunNo")"#, "x-01", Color::BLUE),
    ] {
        project.graph_mut(graph).unwrap().layers[0].y_axis.title = Some(raw.into());
        let items = object_text(&project, graph, 0, ObjectKind::YTitle);
        assert_eq!(text(&items), expected, "{raw}");
        assert!(items.iter().all(|item| item.color == color));
    }
    project.graph_mut(graph).unwrap().layers[1].plots[0].visible = false;
    for (raw, expected, color) in
        [(r#"%(2.1,@LD"RunNo")"#, "scan-29", Color::BLUE), (r#"%(2.?Y,@LD"RunNo")"#, "scan-17", Color::RED)]
    {
        project.graph_mut(graph).unwrap().layers[0].y_axis.title = Some(raw.into());
        let items = object_text(&project, graph, 0, ObjectKind::YTitle);
        assert_eq!(text(&items), expected, "{raw}");
        assert!(items.iter().all(|item| item.color == color));
    }
}

#[test]
fn legends_use_named_user_rows_without_changing_samples_or_base_fonts() {
    let (mut project, graph) = parameter_project();
    let layer = &mut project.graph_mut(graph).unwrap().layers[0];
    let before = layer.legend.font.clone();
    layer.legend.text = Some("\\l(1) %(1,@LD\"RunNo\")\n\\l(2) %(2,@LD\"温度 / K\")".into());
    let items = object_text(&project, graph, 0, ObjectKind::Legend);
    assert_eq!(text(&items), "scan-17299 K");
    assert!(!items.is_empty() && items.iter().all(|item| item.color == before.color));
    assert_eq!(project.graph(graph).unwrap().layers[0].legend.font, before);
    let svg = render_svg(&project, graph).unwrap();
    assert!(svg.contains("scan-17") && svg.contains("299 K"));
}

#[test]
fn protected_and_styled_named_parameters_keep_existing_title_colour_rules() {
    let (mut project, graph) = parameter_project();
    project.graph_mut(graph).unwrap().layers[0].y_axis.title = Some(r#"\v(%(2,@LD"RunNo")) / %(1,@LD"RunNo")"#.into());
    let items = object_text(&project, graph, 0, ObjectKind::YTitle);
    assert_eq!(text(&items), r#"%(2,@LD"RunNo") / scan-17"#);
    assert!(items.iter().all(|item| item.color == Color::RED));
    project.graph_mut(graph).unwrap().layers[0].y_axis.title = Some(r#"\b(%(2,@LD"RunNo"))"#.into());
    let items = object_text(&project, graph, 0, ObjectKind::YTitle);
    assert_eq!(text(&items), "scan-29");
    assert!(items.iter().all(|item| item.bold && item.color == Color::BLUE));
    project.graph_mut(graph).unwrap().layers[0].y_axis.title_color_follows_plot = false;
    let items = object_text(&project, graph, 0, ObjectKind::YTitle);
    assert!(items.iter().all(|item| item.bold && item.color == Color::rgb(17, 34, 51)));
}

#[test]
fn parameter_values_are_never_rescanned_and_rendering_does_not_mutate_metadata() {
    let (mut project, graph) = parameter_project();
    let y = project.graph(graph).unwrap().layers[0].plots[0].y;
    let value = r#"Raw %(2,@LL) %(?Y,@LL)"#;
    project.column_mut(y).unwrap().params.insert("RunNo".into(), value.into());
    let layer = &mut project.graph_mut(graph).unwrap().layers[0];
    layer.x_axis.title = Some(r#"%(1,@LD"RunNo")"#.into());
    layer.y_axis.title = Some(r#"%(?Y,@LD"RunNo")"#.into());
    layer.legend.text = Some(r#"\l(1) %(1,@LD"RunNo")"#.into());
    let before = project.clone();
    for kind in [ObjectKind::XTitle, ObjectKind::YTitle, ObjectKind::Legend] {
        assert_eq!(text(&object_text(&project, graph, 0, kind)), value, "{kind:?}");
    }
    assert_eq!(project, before);
}

#[test]
fn unsupported_parameter_forms_keep_their_previous_scalar_fallbacks() {
    let (mut project, graph) = parameter_project();
    for raw in [r#"%(1,@LD"")"#, r#"%(1,@LD"RunNo)"#, r#"%(1,@LD1)"#, r#"%(1,@LD)"#, r#"%(1,@LD"a\b")"#] {
        project.graph_mut(graph).unwrap().layers[0].y_axis.title = Some(raw.into());
        assert_eq!(text(&object_text(&project, graph, 0, ObjectKind::YTitle)), "###", "{raw}");
    }
    project.graph_mut(graph).unwrap().layers[0].y_axis.title = Some("%(1,@LP) end".into());
    assert_eq!(text(&object_text(&project, graph, 0, ObjectKind::YTitle)), " end");
}

#[test]
fn bounded_names_and_public_exports_share_the_named_parameter_decoder() {
    let (mut project, graph) = parameter_project();
    let y = project.graph(graph).unwrap().layers[0].plots[0].y;
    for (length, expected) in [(256, "limit"), (257, "###")] {
        let name = "n".repeat(length);
        project.column_mut(y).unwrap().params.insert(name.clone(), "limit".into());
        project.graph_mut(graph).unwrap().layers[0].y_axis.title = Some(format!("%(1,@LD\"{name}\")"));
        assert_eq!(text(&object_text(&project, graph, 0, ObjectKind::YTitle)), expected);
    }
    let layer = &mut project.graph_mut(graph).unwrap().layers[0];
    layer.y_axis.title = Some(r#"%(1,@LD"RunNo")"#.into());
    layer.legend.text = Some(r#"\l(2) %(2,@LD"RunNo")"#.into());
    let before = project.clone();
    let svg = render_svg(&project, graph).unwrap();
    assert!(svg.contains("scan-17") && svg.contains("scan-29"));
    let png = render_png(&project, graph, 72.0).unwrap();
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
    assert_eq!(project, before);
}

#[test]
fn named_patterns_use_numeric_designations_and_local_and_qualified_automatic_sources() {
    let (mut project, graph) = parameter_project();
    let layers = &mut project.graph_mut(graph).unwrap().layers;
    let mut second = layers[0].clone();
    second.plots.rotate_left(1);
    second.x_axis.title = None;
    second.y_axis.title = None;
    second.display.hidden = true;
    layers.push(second);
    for (raw, expected, color) in [
        (r#"%(2X,@(X @LD"RunNo"))"#, "X x-01", Color::BLUE),
        (r#"%(1Y,@(Y @LD"RunNo"))"#, "Y scan-17", Color::RED),
        (r#"%(?X,@(X @LD"RunNo"))"#, "X x-01", Color::RED),
        (r#"%(?Y,@(Y @LD"RunNo"))"#, "Y scan-17", Color::RED),
        (r#"%(2.1,@(Y @LD"RunNo"))"#, "Y scan-29", Color::BLUE),
        (r#"%(2.?X,@(X @LD"RunNo"))"#, "X x-01", Color::BLUE),
        (r#"%(2.?Y,@(Y @LD"RunNo"))"#, "Y scan-29", Color::BLUE),
    ] {
        project.graph_mut(graph).unwrap().layers[0].y_axis.title = Some(raw.into());
        let items = object_text(&project, graph, 0, ObjectKind::YTitle);
        assert_eq!(text(&items), expected, "{raw}");
        assert!(!items.is_empty() && items.iter().all(|item| item.color == color));
    }
}

#[test]
fn named_pattern_hidden_plot_slots_and_drawable_automatic_source_remain_distinct() {
    let (mut project, graph) = parameter_project();
    let layer = &mut project.graph_mut(graph).unwrap().layers[0];
    layer.plots[0].visible = false;
    for (raw, expected, color) in
        [(r#"%(1,@(@LD"RunNo"))"#, "scan-17", Color::RED), (r#"%(?Y,@(@LD"RunNo"))"#, "scan-29", Color::BLUE)]
    {
        project.graph_mut(graph).unwrap().layers[0].y_axis.title = Some(raw.into());
        let items = object_text(&project, graph, 0, ObjectKind::YTitle);
        assert_eq!(text(&items), expected);
        assert!(items.iter().all(|item| item.color == color));
    }
}

#[test]
fn named_patterns_keep_exact_unicode_keys_missing_values_and_field_like_names() {
    let (mut project, graph) = parameter_project();
    let y = project.graph(graph).unwrap().layers[0].plots[0].y;
    project.column_mut(y).unwrap().params.insert("slot @LU".into(), "literal-key".into());
    for (raw, expected) in [
        (r#"%(1,@(@lD"温度 / K" / @ld"RunNo"))"#, "298 K / scan-17"),
        (r#"%(1,@([@LD"Missing"] [@LD"runno"]))"#, "[] []"),
        (r#"%(1,@(@LD"slot @LU" / @LL))"#, "literal-key / Current 1"),
    ] {
        project.graph_mut(graph).unwrap().layers[0].y_axis.title = Some(raw.into());
        assert_eq!(text(&object_text(&project, graph, 0, ObjectKind::YTitle)), expected, "{raw}");
    }
}

#[test]
fn named_patterns_preserve_protected_bodies_styles_and_fixed_title_rgb() {
    let (mut project, graph) = parameter_project();
    project.graph_mut(graph).unwrap().layers[0].y_axis.title =
        Some(r#"\b(%(2,@(\v(@LD"RunNo") / @LD"RunNo")))"#.into());
    let items = object_text(&project, graph, 0, ObjectKind::YTitle);
    assert_eq!(text(&items), r#"@LD"RunNo" / scan-29"#);
    assert!(items.iter().all(|item| item.bold && item.color == Color::BLUE));
    project.graph_mut(graph).unwrap().layers[0].y_axis.title_color_follows_plot = false;
    let items = object_text(&project, graph, 0, ObjectKind::YTitle);
    assert!(items.iter().all(|item| item.bold && item.color == Color::rgb(17, 34, 51)));
}

#[test]
fn named_pattern_values_are_not_rescanned_as_fields_patterns_or_plot_references() {
    let (mut project, graph) = parameter_project();
    let y = project.graph(graph).unwrap().layers[0].plots[0].y;
    let value = r#"Raw @LU @LD"RunNo" %(2,@LL) %(?Y,@LL)"#;
    project.column_mut(y).unwrap().params.insert("RunNo".into(), value.into());
    let raw = r#"%(1,@(Run @LD"RunNo"))"#;
    project.graph_mut(graph).unwrap().layers[0].x_axis.title = Some(raw.into());
    project.graph_mut(graph).unwrap().layers[0].y_axis.title = Some(raw.replace("1,", "?Y,"));
    let before = project.clone();
    for kind in [ObjectKind::XTitle, ObjectKind::YTitle] {
        let items = object_text(&project, graph, 0, kind);
        assert_eq!(text(&items), format!("Run {value}"));
        assert!(items.iter().all(|item| item.color == Color::RED));
    }
    assert_eq!(project, before);
}

#[test]
fn malformed_named_pattern_fields_preserve_the_entire_token_without_partial_lookup() {
    let (mut project, graph) = parameter_project();
    for option in [
        r#"@(@LL @LD"")"#,
        r#"@(@LL @LD"RunNo)"#,
        r#"@(@LL @LD1)"#,
        r#"@(@LL @LD"a\b")"#,
        r#"@(@LL @LD"a,b")"#,
        r#"@(@LL @LD"a(b)")"#,
        r#"@(@LL @LD"RunNo" @Unknown)"#,
        r#"@(@LL @LD"RunNo" %(2,@LL))"#,
        r#"@(@LL @LD"RunNo" $(1+2))"#,
        r#"@(@LL @LD"RunNo" @(@LU))"#,
    ] {
        assert!(crate::axis_title_format::render(option, |_| panic!("partial lookup for {option}")).is_none());
        let raw = format!("%(1,{option})");
        project.graph_mut(graph).unwrap().layers[0].y_axis.title = Some(raw.clone());
        // Backslashes retain the existing text-markup handling; compare raw substitution here.
        let g = project.graph(graph).unwrap();
        let data = crate::data::collect_graph(&project, g);
        assert_eq!(
            crate::layout::resolved_title(&project, g, &data, &g.layers[0], &g.layers[0].y_axis, &data[0].plots, true),
            raw,
            "{option}"
        );
    }
}

#[test]
fn named_pattern_name_bounds_match_scalar_unicode_character_bounds() {
    let (mut project, graph) = parameter_project();
    let y = project.graph(graph).unwrap().layers[0].plots[0].y;
    for length in [256, 257] {
        let key = "温".repeat(length);
        project.column_mut(y).unwrap().params.insert(key.clone(), "limit".into());
        let raw = format!("%(1,@(Key @LD\"{key}\"))");
        project.graph_mut(graph).unwrap().layers[0].y_axis.title = Some(raw.clone());
        let expected = if length == 256 { "Key limit" } else { &raw };
        assert_eq!(text(&object_text(&project, graph, 0, ObjectKind::YTitle)), expected);
    }
}

#[test]
fn named_pattern_public_exports_preserve_legend_scalars_and_the_complete_project() {
    let (mut project, graph) = parameter_project();
    let layer = &mut project.graph_mut(graph).unwrap().layers[0];
    layer.x_axis.title = Some(r#"%(?X,@(X @LD"RunNo"))"#.into());
    layer.y_axis.title = Some(r#"%(2,@(Run @LD"RunNo"))"#.into());
    layer.legend.text = Some(r#"\l(1) %(1,@LD"RunNo")"#.into());
    let before = project.clone();
    assert_eq!(text(&object_text(&project, graph, 0, ObjectKind::Legend)), "scan-17");
    let svg = render_svg(&project, graph).unwrap();
    for expected in ["X x-01", "Run scan-29", "scan-17"] {
        assert!(svg.contains(expected), "{expected}");
    }
    assert!(render_png(&project, graph, 72.0).unwrap().starts_with(b"\x89PNG\r\n\x1a\n"));
    assert_eq!(project, before);
}
