//! Literal blocks must protect automatic axis-title substitutions (T58).
use super::*;
use crate::scene::{Item, ObjectKind};
use sheaf_core::template::Template;

fn literal_title(raw: &str) -> (Project, WindowId) {
    let (mut p, g) = tests::project(Template::LineSymbol, vec![1.0, 2.0, 3.0], vec![vec![2.0, 3.0, 4.0]]);
    p.graph_mut(g).unwrap().layers[0].y_axis.title = Some(raw.into());
    (p, g)
}

fn rendered_title(p: &Project, g: WindowId) -> String {
    let scene = graph_scene(p, g).unwrap();
    let mut text = String::new();
    for layer in &scene.layers {
        for object in layer.objects.iter().filter(|object| object.kind == ObjectKind::YTitle) {
            for item in &layer.overlay[object.items.clone()] {
                if let Item::Text(item) = item {
                    text.push_str(&item.text);
                }
            }
        }
    }
    text
}

#[test]
fn verbatim_axis_title_keeps_its_automatic_token_literal() {
    let (p, g) = literal_title(r"\v(%(?Y,@LL))");
    assert_eq!(rendered_title(&p, g), "%(?Y,@LL)", "a verbatim axis title must keep its automatic token literal");
}
