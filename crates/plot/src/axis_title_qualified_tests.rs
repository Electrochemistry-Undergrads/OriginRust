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
