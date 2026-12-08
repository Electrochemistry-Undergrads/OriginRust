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
