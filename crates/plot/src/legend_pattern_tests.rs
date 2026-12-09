//! Bounded combined metadata in authored legends and ordinary plot-name substitutions (T58).
use super::*;
use crate::scene::{Item, ObjectKind, TextItem};
use sheaf_core::{Color, template::Template};

fn project() -> (Project, WindowId) {
    let (mut p, g) =
        tests::project(Template::LineSymbol, vec![1.0, 2.0, 3.0], vec![vec![2.0, 3.0, 4.0], vec![4.0, 3.0, 2.0]]);
    let plots = p.graph(g).unwrap().layers[0].plots.clone();
    for (i, plot) in plots.iter().enumerate() {
        let column = p.column_mut(plot.y).unwrap();
        column.params.insert("RunNo".into(), format!("scan-{}", 17 + i * 12));
        column.params.insert("温度 @LU".into(), "298 K".into());
    }
    (p, g)
}

fn legend(p: &mut Project, g: WindowId, raw: &str) -> Vec<TextItem> {
    p.graph_mut(g).unwrap().layers[0].legend.text = Some(raw.into());
    let scene = graph_scene(p, g).unwrap();
    let layer = &scene.layers[0];
    layer
        .objects
        .iter()
        .filter(|object| object.kind == ObjectKind::Legend)
        .flat_map(|object| &layer.overlay[object.items.clone()])
        .filter_map(|item| if let Item::Text(text) = item { Some(text.clone()) } else { None })
        .collect()
}

fn text(items: &[TextItem]) -> String {
    items.iter().map(|item| item.text.as_str()).collect()
}

#[test]
fn baseline_legend_pattern_combines_column_fields_and_named_rows() {
    let (mut p, g) = project();
    assert_eq!(text(&legend(&mut p, g, r#"\l(1) %(1,@(Run @LD"RunNo" / @LL<@LU>))"#)), "Run scan-17 / Current 1<mA>");
}

#[test]
fn baseline_scalar_legend_control_stays_unchanged() {
    let (mut p, g) = project();
    assert_eq!(text(&legend(&mut p, g, r"\l(1) %(1,@LL)")), "Current 1");
}

#[test]
fn legend_patterns_keep_balanced_punctuation_unicode_and_exact_named_keys() {
    let (mut p, g) = project();
    for (raw, expected) in [
        (r"%(1,@(@ll(@lu)))", "Current 1(mA)"),
        (r#"%(2,@(温度:@ld"温度 @LU";@LD"RunNo"))"#, "温度:298 K;scan-29"),
        (r#"%(1,@([@LD"Missing"]/@LP))"#, "[]/"),
        (r"a%(1,@())b", "ab"),
    ] {
        assert_eq!(text(&legend(&mut p, g, raw)), expected, "{raw}");
    }
}

#[test]
fn invalid_legend_patterns_remain_whole_and_do_not_expand_nested_references() {
    let (mut p, g) = project();
    for raw in [
        r"%(1,@(@LL @UNKNOWN))",
        r"%(1,@(@LD1))",
        r"%(1,@(@LP1))",
        r"%(1,@(@(@LL)))",
        r"%(1,@(@LL %(2,@LL)))",
        r"%(1,@(@LL $(1+2)))",
        r"%(1,@(@LL %(CRLF)))",
        r"%(1,@(@LL %(TAB)))",
        r#"%(1,@(@LL @LD""))"#,
        r#"%(1,@(@LL @LD"bad,key"))"#,
        r"%(1,@(@LL)trailing)",
        r"%(1,@(@LL %(2,@LL)",
    ] {
        assert_eq!(text(&legend(&mut p, g, raw)), raw, "{raw}");
        assert_eq!(legend::substitute_plot_names(&p, p.graph(g).unwrap(), raw), raw, "plain {raw}");
    }
}

#[test]
fn invalid_outer_legend_compounds_cannot_expand_inner_plot_references() {
    let (mut p, g) = project();
    for raw in [r"%(bad,@(%(2,@LL)))", r"%(99,@(@LL %(2,@LL)))"] {
        assert_eq!(text(&legend(&mut p, g, raw)), raw);
    }
}

#[test]
fn legend_pattern_metadata_is_inserted_once_and_rendering_keeps_the_project() {
    let (mut p, g) = project();
    let y = p.graph(g).unwrap().layers[0].plots[0].y;
    let value = r"raw @LL %(2,@LL) %(CRLF)";
    p.column_mut(y).unwrap().params.insert("RunNo".into(), value.into());
    let raw = r#"%(1,@([@LD"RunNo"]))"#;
    p.graph_mut(g).unwrap().layers[0].legend.text = Some(raw.into());
    let before = p.clone();
    assert_eq!(text(&legend(&mut p, g, raw)), format!("[{value}]"));
    assert_eq!(legend::substitute_plot_names(&p, p.graph(g).unwrap(), raw), format!("[{value}]"));
    assert_eq!(p, before);
}

#[test]
fn legend_patterns_keep_protected_bodies_literal_and_outer_styles() {
    let (mut p, g) = project();
    assert_eq!(text(&legend(&mut p, g, r"\v(%(2,@(@LL))) / %(1,@(@LL))")), "%(2,@(@LL)) / Current 1");
    assert_eq!(text(&legend(&mut p, g, r"%(1,@(\v(@LL)/@LU))")), "@LL/mA");
    let items = legend(&mut p, g, r"\b(%(2,@(@LL<@LU>)))");
    assert_eq!(text(&items), "Current 2<mA>");
    assert!(items.iter().all(|item| item.bold && item.color == Color::BLACK));
}

#[test]
fn plain_plot_name_patterns_keep_global_and_layer_qualified_sources() {
    let (mut p, g) = project();
    let layers = &mut p.graph_mut(g).unwrap().layers;
    let mut second = layers[0].clone();
    second.plots.rotate_left(1);
    second.display.hidden = true;
    layers.push(second);
    assert_eq!(
        legend::substitute_plot_names(&p, p.graph(g).unwrap(), r"%(2.1,@(@LL<@LU>))/%(3,@(@LL))"),
        "Current 2<mA>/Current 2"
    );
}

#[test]
fn legend_patterns_preserve_plot_sample_geometry_and_base_font() {
    let (mut p, g) = project();
    let before = p.graph(g).unwrap().layers[0].legend.font.clone();
    let scene = |p: &Project| graph_scene(p, g).unwrap().layers[0].overlay.clone();
    legend(&mut p, g, r"\l(1) %(1,@LL)");
    let scalar = scene(&p);
    legend(&mut p, g, r"\l(1) %(1,@(@LL))");
    assert_eq!(scene(&p), scalar);
    assert_eq!(p.graph(g).unwrap().layers[0].legend.font, before);
}

#[test]
fn legend_patterns_leave_axis_title_patterns_and_legacy_scalar_fallbacks_intact() {
    let (mut p, g) = project();
    p.graph_mut(g).unwrap().layers[0].y_axis.title = Some(r#"%(?Y,@(Run @LD"RunNo" / @LL))"#.into());
    let plot = p.graph(g).unwrap().layers[0].plots[0].clone();
    for (option, expected) in [("@LM", "Scan 1"), ("@UNKNOWN", "###"), ("@LD1", "###")] {
        assert_eq!(layout::legend_name(&p, &plot, option), expected);
    }
    assert!(render_svg(&p, g).unwrap().contains("Run scan-17 / Current 1"));
}
