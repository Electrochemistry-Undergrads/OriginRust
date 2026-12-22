//! Legend > Add Legend Title (T747).

use super::*;

fn title(h: &Harness<'static, ArgosApp>) -> Option<String> {
    graph(h).layers[0].legend.title.clone()
}

#[test]
fn a_legend_gets_a_title_from_both_menus_and_keeps_it() {
    let mut h = start(vec![data_file("legend-title")]);
    menu(&mut h, "Graph", "Legend");
    menu_path(&mut h, &["Add Legend Title"]);
    assert_eq!(title(&h).as_deref(), Some("Legend Title"));
    assert_eq!(graph(&h).layers[0].legend.text, None, "the entries stay automatic");
    menu(&mut h, "Edit", "Undo Add legend title");
    assert_eq!(title(&h), None);
    let at = on(&h, 0, ObjectKind::Legend);
    right_click_at(&mut h, at);
    menu_path(&mut h, &["Legend", "Add Legend Title"]);
    assert_eq!(title(&h).as_deref(), Some("Legend Title"));
    let at = on(&h, 0, ObjectKind::Legend);
    right_click_at(&mut h, at);
    menu_path(&mut h, &["Legend", "Reconstruct Legend"]);
    assert_eq!(title(&h).as_deref(), Some("Legend Title"));
}

#[test]
fn the_title_is_edited_and_removed_in_plot_details() {
    let mut h = start(vec![data_file("legend-title-edit")]);
    h.state_mut().doc.apply("Title", |p| {
        let g = p.graphs().next().unwrap().id;
        p.graph_mut(g).unwrap().layers[0].legend.title = Some("Old".into());
    });
    open_props(&mut h, 0, PropsTab::Legend, None);
    let mut replace = |text: &str| {
        h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Title").click();
        settle(&mut h);
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        settle(&mut h);
        if text.is_empty() {
            h.key_press(egui::Key::Delete);
        } else {
            h.event(egui::Event::Text(text.into()));
        }
        settle(&mut h);
        click(&mut h, "Apply");
        title(&h)
    };
    assert_eq!(replace("New").as_deref(), Some("New"));
    assert_eq!(replace(""), None);
}
