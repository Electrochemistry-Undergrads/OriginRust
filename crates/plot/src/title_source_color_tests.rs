//! Indexed axis-title text and its followed plot colour (T58).
use super::*;
use crate::scene::{Item, ObjectKind, TextItem};
use sheaf_core::{Color, template::Template};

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
