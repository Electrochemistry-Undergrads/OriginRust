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
