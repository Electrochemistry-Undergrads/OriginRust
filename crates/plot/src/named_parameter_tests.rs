//! Named user label rows share the scalar title/legend decoder (T58).
use super::*;
use crate::scene::{Item, ObjectKind, TextItem};
use sheaf_core::{Color, template::Template};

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
fn existing_scalar_options_keep_their_text_when_user_parameters_are_present() {
    let (mut project, graph) = parameter_project();
    project.graph_mut(graph).unwrap().layers[0].y_axis.title = Some("%(1,@LL)".into());
    assert_eq!(text(&object_text(&project, graph, 0, ObjectKind::YTitle)), "Current 1");
}
